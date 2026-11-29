#!/usr/bin/env python3
"""Prove the guest detects private ATA writes that falsely report success."""
import argparse
from pathlib import Path
import re
import shutil
import tempfile

from test_blocking_locks_qemu import metadata_head
from test_g6_flush_qemu import (
    NEW, OLD, bank_start, cold_readback, observe_failed_edit,
    prime_unreferenced_banks, readme_layout, run_phase, verify_flush_media,
    verify_silent_failure,
)
from test_g6_torn_qemu import SECTOR, tear_backend, verified_old_bytes
from test_normal_desktop_qemu import READY, START, verify_guard, verify_text_pixels
from test_r029_desktop_qemu import parse_ppm

PHASES = ("drop-data-1", "drop-data-2", "drop-data-3", "drop-data-4",
          "drop-head", "stale-head", "loss-on-flush")
RECEIPT = re.compile(
    r"G6_(PERSISTED_WRITE|DROPPED_WRITE|STALE_READ|BEFORE_BARRIER_READ|LOST_ON_FLUSH) lba=(\d+) size=(\d+)$",
    re.MULTILINE,
)


def publication_sequence(original, full):
    if verify_flush_media(original, full, "metadata") != NEW:
        raise AssertionError("reference does not show a complete published replacement")
    _, active, slot = readme_layout(original)
    _, entries, _ = metadata_head(full, 1 - active)
    data = bank_start(slot, entries[slot][0][32])
    return (*range(data, data + 4), START + 1 - active), active, slot


def fault_plan(phase, sequence):
    if phase in PHASES[:4]:
        return "drop", sequence[:PHASES.index(phase) + 1], OLD
    if phase == "drop-head":
        return "drop", sequence, OLD
    if phase == "stale-head":
        return "stale", sequence, NEW
    if phase == "loss-on-flush":
        return "volatile", sequence[:4], OLD
    raise ValueError("unknown silent ATA fault")


def verify_backend_log(log, mode, sequence):
    events = [(name, int(lba), int(size)) for name, lba, size in RECEIPT.findall(log)]
    expected = [("PERSISTED_WRITE", lba, SECTOR) for lba in sequence[:-1]]
    if mode == "drop":
        expected.append(("DROPPED_WRITE", sequence[-1], SECTOR))
    elif mode == "stale":
        expected.extend((("PERSISTED_WRITE", sequence[-1], SECTOR),
                         ("STALE_READ", sequence[-1], SECTOR)))
    elif mode == "volatile":
        expected.extend((("PERSISTED_WRITE", sequence[-1], SECTOR),
                         ("BEFORE_BARRIER_READ", sequence[-1], SECTOR),
                         ("LOST_ON_FLUSH", sequence[0], SECTOR)))
    else:
        raise ValueError("unknown backend fault")
    if events != expected or "unexpected write outside" in log:
        raise AssertionError("silent ATA device events were missing, out of order, or unexpected")


def verify_media(before, full, observed, cold, mode, sequence):
    verify_guard(before, observed)
    if observed != cold:
        raise AssertionError("cold readback changed the faulted media")
    expected = bytearray(before)
    persisted = {"drop": sequence[:-1], "stale": sequence, "volatile": sequence[1:]}[mode]
    for lba in persisted:
        at = lba * SECTOR
        expected[at:at + SECTOR] = full[at:at + SECTOR]
    at = sequence[0 if mode == "volatile" else -1] * SECTOR
    if before[at:at + SECTOR] == full[at:at + SECTOR]:
        raise AssertionError("fault sector cannot distinguish old bytes from intended bytes")
    if observed != expected:
        raise AssertionError("unexpected bytes persisted at the silent ATA fault cut")


def verify_retained(folder, phases=PHASES):
    original, full = ((folder / (stage + ".raw")).read_bytes()
                      for stage in ("original", "full"))
    sequence, active, slot = publication_sequence(original, full)
    primed = prime_unreferenced_banks(original)
    for phase in phases:
        mode, operations, expected = fault_plan(phase, sequence)
        observed, cold = ((folder / f"{phase}-{stage}.raw").read_bytes()
                          for stage in ("fault", "cold"))
        verify_media(primed, full, observed, cold, mode, operations)
        if expected == OLD:
            verified_old_bytes(observed, active, slot)
        # The native broker and actual desktop must agree that success
        # was withheld even though the controller never reported EIO.
        fault_log = (folder / (phase + ".serial.log")).read_bytes()
        start = fault_log.find(READY.encode())
        if start < 0:
            raise AssertionError("fault run did not enter normal Desktop")
        verify_silent_failure(fault_log, start)
        for outcome in ("error", "retired"):
            verify_text_pixels(parse_ppm(folder / f"{phase}-{outcome}.ppm"), "terminal", "IO ERROR")
        serial = (folder / (phase + "-cold.serial.log")).read_bytes()
        line = b"IndianOS user: R051 Terminal readback: " + expected
        if serial.splitlines().count(line) != 1 or READY.encode() not in serial:
            raise AssertionError("cold boot did not verify exact expected bytes")
        verify_text_pixels(parse_ppm(folder / f"{phase}-cold.ppm"), "terminal", expected.decode("ascii"))
        verify_backend_log((folder / (phase + "-nbd.log")).read_text(errors="replace"),
                           mode, operations)
        print(f"G6 actual ATA {phase}: no durability acknowledgement; exact cold readback PASS")


def run_phase_case(args, disk, before, sequence, phase):
    mode, operations, expected = fault_plan(phase, sequence)
    disk.write_bytes(before)
    folder = args.artifact_dir
    with tear_backend(args.nbdkit, args.plugin, disk, operations, 0,
                      folder / (phase + "-nbd.log"), mode=mode) as backend:
        observe_failed_edit(args.qemu, args.iso, args.ovmf, disk, folder, phase,
                            silent=True, disk_backend=backend)
    (folder / f"{phase}-fault.raw").write_bytes(disk.read_bytes())
    cold_readback(args.qemu, args.iso, args.ovmf, disk, folder, phase, expected.decode("ascii"))
    (folder / f"{phase}-cold.raw").write_bytes(disk.read_bytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifact-dir", type=lambda s: Path(s).resolve(), required=True)
    for flag in ("iso", "disk", "ovmf", "plugin"):
        parser.add_argument("--" + flag, type=lambda s: Path(s).resolve())
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--reference-dir", type=lambda s: Path(s).resolve(),
                        help="reuse raw reference from the same-revision torn-write run")
    parser.add_argument("--phase", choices=PHASES, action="append")
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--nbdkit", default="nbdkit")
    args = parser.parse_args()
    phases = args.phase or PHASES
    if not args.verify:
        if not all((args.iso, args.disk, args.ovmf, args.plugin)):
            parser.error("--iso, --disk, --ovmf and --plugin are required for collection")
        args.artifact_dir.mkdir(parents=True, exist_ok=False)
        original = args.disk.read_bytes()
        with tempfile.TemporaryDirectory(prefix="g6-torn-gpt-") as tmp:
            disk = Path(tmp) / "selected.raw"
            shutil.copyfile(args.disk, disk)
            # Use this revision's full, live ATA write sequence as the
            # reference. CI can reuse the already collected torn reference.
            if args.reference_dir:
                if (args.reference_dir / "original.raw").read_bytes() != original:
                    raise AssertionError("torn reference does not use the same selected fixture")
                full = (args.reference_dir / "full.raw").read_bytes()
            else:
                run_phase(args.qemu, args.iso, args.ovmf, disk, args.artifact_dir, "metadata")
                full = disk.read_bytes()
            for stage, image in (("original", original), ("full", full)):
                (args.artifact_dir / (stage + ".raw")).write_bytes(image)
            sequence, _, _ = publication_sequence(original, full)
            before = prime_unreferenced_banks(original)
            for phase in phases:
                run_phase_case(args, disk, before, sequence, phase)
    verify_retained(args.artifact_dir, phases)


if __name__ == "__main__":
    main()
