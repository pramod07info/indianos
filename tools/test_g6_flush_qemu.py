#!/usr/bin/env python3
"""Report real QEMU ATA sector flush failures on a disposable selected GPT image."""
import argparse
from pathlib import Path
import shutil
import struct
import tempfile
import zlib

from test_blocking_locks_qemu import metadata_head
from test_normal_desktop_qemu import (
    DESCRIPTOR_SYNC, NAMED_COMMIT, READY, START, COUNT, acknowledged_key, close,
    exact_terminal_line, spawn, type_named_command, verify_failed_write,
    verify_guard, verify_text_pixels,
)

PHASES = {"data": 1, "metadata": 5}  # Four COW bank writes precede the head.
OLD, NEW = b"HELLO INDIANOS", b"xELLO INDIANOS"
FLUSH_ERROR = b"IndianOS: R015 ATA phase=flush-done status="
POSITIONED_COMMIT = b"desktop broker positioned write committed"


def fault_config(phase):
    """Arm EIO after the phase's sector write, before its following ATA flush.

    A flush ordinal is insufficient: ATA flushes after each PIO sector as
    well as on explicit sync. The guest error phase *and* on-media sector
    changes below are required to corroborate where the fault landed.
    """
    writes = PHASES[phase]
    states = "".join(
        f'[set-state]\nevent = "write_aio"\nstate = "{state}"\nnew_state = "{state+1}"\n\n'
        for state in range(1, writes + 1)
    )
    return states + (f'[inject-error]\nevent = "flush_to_disk"\nstate = "{writes+1}"\n'
                     'errno = "5"\nonce = "on"\n')


def verify_fault_receipt(output, since):
    verify_failed_write(output, since)
    tail = output[since:].replace(b"\r", b"")
    lines = [line for line in tail.split(b"\n") if line.startswith(FLUSH_ERROR)]
    if len(lines) != 1:
        raise AssertionError("missing unique native ATA flush completion failure")
    # ATA ERR must be set; do not mistake a timeout or unrelated I/O for EIO.
    status = int(lines[0][len(FLUSH_ERROR):].split()[0], 16)
    if not status & 1 or status & 0x80:
        raise AssertionError("native ATA status did not report an error after flush")
    if any(marker in tail for marker in (DESCRIPTOR_SYNC, POSITIONED_COMMIT, NAMED_COMMIT.encode())):
        raise AssertionError("failed positioned edit was advertised as durable")


def verify_flush_media(before, after, phase):
    verify_guard(before, after)
    heads = [metadata_head(before, i) for i in (0, 1)]
    active = max(range(2), key=lambda i: heads[i][0])
    gen, entries, quotas = heads[active]
    matches = [i for i,e in enumerate(entries)
               if e and e[0][:24].split(b"\0", 1)[0] == b"~fshared~readme"]
    if len(matches) != 1:
        raise AssertionError("G6 requires exactly one seeded /shared/readme")
    slot = matches[0]
    old_entry = entries[slot][0]
    old_bank = old_entry[32]
    bank_lba = lambda b: START + 2 + (slot * 3 + b) * 4
    old_lba = bank_lba(old_bank)
    if before[old_lba*512:old_lba*512+len(OLD)] != OLD:
        raise AssertionError("G6 fixture was not seeded with the expected bytes")
    changed = [i for i in range(START, START+COUNT)
               if before[i*512:(i+1)*512] != after[i*512:(i+1)*512]]
    new_bank = next((b for b in range(3) if b != old_bank and bank_lba(b) in changed), None)
    if new_bank is None:
        raise AssertionError("flush fault did not follow a write to a fresh data bank")
    payload = bank_lba(new_bank)
    if after[payload*512:(payload+1)*512] != NEW.ljust(512, b"\0"):
        raise AssertionError("faulted transaction wrote unexpected data")
    if phase == "data":
        if changed != [payload] or old_bank == new_bank:
            raise AssertionError("data flush fault published metadata or changed additional sectors")
        return OLD
    if phase != "metadata" or changed != [START + 1 - active, payload]:
        raise AssertionError("metadata flush fault did not touch exactly the inactive head and fresh data")
    actual_gen, actual, actual_quotas = metadata_head(after, 1-active)
    expected_entry = bytearray(old_entry)
    struct.pack_into("<I", expected_entry, 28, zlib.crc32(NEW))
    expected_entry[32] = new_bank
    desired = list(entries)
    desired[slot] = (bytes(expected_entry), *entries[slot][1:])
    if (actual_gen, actual, actual_quotas) != (gen+1, tuple(desired), quotas):
        raise AssertionError("raw checkpoint is not the complete unacknowledged replacement")
    return NEW


def _terminal(session):
    session.until(READY, 45)
    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
    acknowledged_key(session, "ret")


def run_phase(qemu, iso, ovmf, disk, folder, phase):
    before = disk.read_bytes()
    path = folder / f"{phase}.blkdebug.ini"
    path.write_text(fault_config(phase))
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, phase, write_fault=path)
    try:
        _terminal(session)
        type_named_command(session, "patch readme 0=x")
        submitted = acknowledged_key(session, "ret")
        session.until(FLUSH_ERROR.decode(), 20, since=submitted)
        verify_text_pixels(session.shot(folder / f"{phase}-error.ppm"), "terminal", "IO ERROR")
        type_named_command(session, "cat readme")
        acknowledged_key(session, "ret")
        verify_text_pixels(session.shot(folder / f"{phase}-retired.ppm"), "terminal", "IO ERROR")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "q", "desktop shutdown refused: selected volume sync failed")
        session.drain_serial(0.1)
        verify_fault_receipt(bytes(session.output), submitted)
    finally:
        close(process, sock, session, folder / f"{phase}.serial.log")

    recovered = disk.read_bytes()
    expected = verify_flush_media(before, recovered, phase).decode("ascii")
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, phase+"-cold")
    try:
        _terminal(session)
        type_named_command(session, "cat readme")
        submitted = acknowledged_key(session, "ret")
        marker = "IndianOS user: R051 Terminal readback: " + expected
        session.until(marker, 20, since=submitted)
        session.drain_serial(0.1)
        exact_terminal_line(bytes(session.output), submitted, marker)
        verify_text_pixels(session.shot(folder / f"{phase}-cold.ppm"), "terminal", expected)
    finally:
        close(process, sock, session, folder / f"{phase}-cold.serial.log")
    if disk.read_bytes() != recovered:
        raise AssertionError("cold readback changed the faulted media")
    print(f"G6 actual ATA {phase} sector flush error: no commit acknowledgement; exact cold readback PASS")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("iso", "disk", "ovmf", "artifact-dir"):
        parser.add_argument("--"+flag, type=Path, required=True)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    args = parser.parse_args()
    folder = args.artifact_dir.resolve()
    folder.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="g6-flush-gpt-") as tmp:
        disk = Path(tmp) / "selected.raw"
        for phase in PHASES:
            shutil.copyfile(args.disk, disk)
            run_phase(args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk, folder, phase)


if __name__ == "__main__":
    main()
