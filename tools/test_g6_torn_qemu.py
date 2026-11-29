#!/usr/bin/env python3
"""Persist a genuine partial QEMU ATA sector on a disposable selected GPT."""
import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import time
import zlib

from test_blocking_locks_qemu import metadata_head
from test_g6_flush_qemu import (
    NEW, OLD, bank_start, cold_readback, observe_failed_edit,
    prime_unreferenced_banks, readme_layout, run_phase, verify_flush_media,
)
from test_normal_desktop_qemu import FORBIDDEN, READY, RECOVERY, START, denied_boot, verify_guard, verify_text_pixels
from test_r029_desktop_qemu import parse_ppm

SECTOR = 512


def endpoint(root):
    sock = root / "storage.sock"
    return ["-U", str(sock)], f"nbd+unix:///?socket={sock}", sock.exists


@contextmanager
def tear_backend(nbdkit, plugin, disk, sequence, split, log, *, mode=None):
    with tempfile.TemporaryDirectory(prefix="indianos-nbd-", dir="/tmp") as root, log.open("wb") as out:
        args, uri, listening = endpoint(Path(root))
        process = subprocess.Popen(
            [nbdkit, "-f", "-v", "--exit-with-parent", "--tls=off", *args,
             str(plugin), f"image={disk}", f"mode={mode}" if mode else f"split={split}",
             "lbas=" + ",".join(map(str, sequence))],
            stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT,
        )
        try:
            limit = time.monotonic() + 5
            while not listening():
                if process.poll() is not None or time.monotonic() >= limit:
                    raise AssertionError(f"nbdkit did not start; see {log}")
                time.sleep(0.05)
            yield uri
        finally:
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=3)


def verified_old_bytes(image, active, slot):
    _, entries, _ = metadata_head(image, active)
    entry = entries[slot][0]
    size, crc = struct.unpack_from("<II", entry, 24)
    where = bank_start(slot, entry[32]) * SECTOR
    payload = image[where:where+size]
    if payload != OLD or zlib.crc32(payload) != crc:
        raise AssertionError("surviving checkpoint does not identify the exact old file")
    return payload


def verify_torn_image(before, completed, observed, sequence, split):
    """Check every byte and require the torn sector to differ from both inputs."""
    verify_guard(before, observed)
    lba = sequence[-1]
    at = lba * SECTOR
    old, full, torn = (image[at:at+SECTOR] for image in (before, completed, observed))
    if not 0 < split < SECTOR or torn in (old, full) or torn != full[:split] + old[split:]:
        raise AssertionError("sector is not the exact requested partial persistence")
    expected = bytearray(before)
    for done in sequence[:-1]:
        offset = done * SECTOR
        expected[offset:offset+SECTOR] = completed[offset:offset+SECTOR]
    expected[at:at+SECTOR] = torn
    if observed != expected:
        raise AssertionError("an unrelated byte changed during torn ATA write")
    return old, full, torn


def case_plan(original, full, phase):
    _, active, slot = readme_layout(original)
    _, entries, _ = metadata_head(full, 1-active)
    data_lba = bank_start(slot, entries[slot][0][32])
    if phase == "tear-data":
        return prime_unreferenced_banks(original), (data_lba,), 256, active, slot
    if phase == "tear-head":
        return original, (*range(data_lba, data_lba+4), START + 1 - active), 28, active, slot
    raise AssertionError("unknown torn-write case")


def verify_case(folder, original, full, phase):
    before, sequence, split, active, slot = case_plan(original, full, phase)
    observed, cold = ((folder / f"{phase}-{stage}.raw").read_bytes()
                      for stage in ("torn", "cold"))
    if observed != cold:
        raise AssertionError("cold boot attempted to alter faulted media")
    _, _, actual = verify_torn_image(before, full, observed, sequence, split)
    expected = verified_old_bytes(observed, active, slot)
    receipt = f"G6_TORN_WRITE lba={sequence[-1]} size=512 prefix={split}"
    if (folder / (phase + "-nbd.log")).read_text(errors="replace").count(receipt) != 1:
        raise AssertionError("expected exactly one successful backend prefix write")
    serial = (folder / (phase + "-cold.serial.log")).read_bytes()
    if phase == "tear-data":
        line = b"IndianOS user: R051 Terminal readback: " + expected
        if serial.splitlines().count(line) != 1 or READY.encode() not in serial:
            raise AssertionError("torn data bank lacks exact old desktop readback")
        verify_text_pixels(parse_ppm(folder / f"{phase}-cold.ppm"), "terminal", expected.decode("ascii"))
    else:
        checksum = struct.unpack_from("<I", actual, 24)[0]
        if checksum == zlib.crc32(actual[:24] + bytes(4) + actual[28:]):
            raise AssertionError("torn inactive head retained a valid checksum")
        if (RECOVERY.encode() not in serial or b"read-only serial console ready" not in serial
                or READY.encode() in serial or b"starting four ring3 services" in serial
                or any(marker in serial for marker in FORBIDDEN)):
            raise AssertionError("torn metadata did not fail closed into recovery")
    return sequence[-1], split, expected


def verify_retained(folder):
    original, full = ((folder / (stage + ".raw")).read_bytes() for stage in ("original", "full"))
    if verify_flush_media(original, full, "metadata") != NEW:
        raise AssertionError("full-sector reference did not publish the replacement")
    for phase in ("tear-data", "tear-head"):
        lba, split, expected = verify_case(folder, original, full, phase)
        summary = json.loads((folder / f"{phase}-media.json").read_text())
        if summary != {"lba": lba, "prefix": split, "old_readme_hex": expected.hex()}:
            raise AssertionError("retained torn-write summary does not match media")
        print(f"G6 actual ATA {phase}: mixed sector and unchanged cold media PASS")


def run_case(args, disk, original, full, phase):
    folder = args.artifact_dir
    before, sequence, split, active, slot = case_plan(original, full, phase)
    disk.write_bytes(before)
    log = folder / (phase + "-nbd.log")
    with tear_backend(args.nbdkit, args.plugin, disk, sequence, split, log) as backend:
        observe_failed_edit(args.qemu, args.iso, args.ovmf, disk, folder, phase, disk_backend=backend)
    observed = disk.read_bytes()
    verify_torn_image(before, full, observed, sequence, split)
    expected = verified_old_bytes(observed, active, slot)
    if phase == "tear-data":
        cold_readback(args.qemu, args.iso, args.ovmf, disk, folder, phase, expected.decode("ascii"))
    else:
        # The recovery console offers status/help/halt, not file read/repair.
        denied_boot(args.qemu, args.iso, args.ovmf, disk, folder, phase+"-cold")
    (folder / f"{phase}-torn.raw").write_bytes(observed)
    (folder / f"{phase}-cold.raw").write_bytes(disk.read_bytes())
    (folder / f"{phase}-media.json").write_text(json.dumps({
        "lba": sequence[-1], "prefix": split, "old_readme_hex": expected.hex(),
    }) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    path = lambda value: Path(value).resolve()
    parser.add_argument("--artifact-dir", type=path, required=True)
    for flag in ("iso", "disk", "ovmf", "plugin"):
        parser.add_argument("--" + flag, type=path)
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--nbdkit", default="nbdkit")
    args = parser.parse_args()
    if args.verify:
        verify_retained(args.artifact_dir)
        return
    if not all((args.iso, args.disk, args.ovmf, args.plugin)):
        parser.error("--iso, --disk, --ovmf and --plugin are required to collect evidence")
    args.artifact_dir.mkdir(parents=True, exist_ok=False)
    original = args.disk.read_bytes()
    with tempfile.TemporaryDirectory(prefix="g6-torn-gpt-") as tmp:
        disk = Path(tmp) / "selected.raw"
        shutil.copyfile(args.disk, disk)
        # Independently obtain the complete sector bytes from the same real
        # ATA mutation; the metadata-flush error lands after its full write.
        run_phase(args.qemu, args.iso, args.ovmf, disk, args.artifact_dir, "metadata")
        full = disk.read_bytes()
        (args.artifact_dir / "original.raw").write_bytes(original)
        (args.artifact_dir / "full.raw").write_bytes(full)
        if verify_flush_media(original, full, "metadata") != NEW:
            raise AssertionError("full-sector reference did not publish the replacement")
        for phase in ("tear-data", "tear-head"):
            run_case(args, disk, original, full, phase)
    verify_retained(args.artifact_dir)


if __name__ == "__main__":
    main()
