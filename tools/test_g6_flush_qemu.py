#!/usr/bin/env python3
"""Exercise ATA publication failures on a disposable selected QEMU GPT image."""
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

# Four COW bank writes precede the head. The metadata-write fault is
# armed after these four writes and intercepts the next write, not its flush.
PHASES = {"data": 1, "data-tail": 4, "metadata-write": 4, "metadata": 5}
OLD, NEW = b"HELLO INDIANOS", b"xELLO INDIANOS"
FLUSH_ERROR = b"IndianOS: R015 ATA phase=flush-done status="
WRITE_ERROR = b"IndianOS: R015 ATA phase=write-done status="
POSITIONED_COMMIT = b"desktop broker positioned write committed"


def fault_config(phase):
    """Key EIO to the number of sector submissions, not the flush ordinal.

    A flush ordinal is insufficient: ATA flushes after each PIO sector as
    well as on explicit sync. The guest error phase *and* on-media sector
    changes below are required to corroborate where the fault landed.
    """
    writes = PHASES[phase]
    states = "".join(
        f'[set-state]\nevent = "write_aio"\nstate = "{state}"\nnew_state = "{state+1}"\n\n'
        for state in range(1, writes + 1)
    )
    event = "write_aio" if phase == "metadata-write" else "flush_to_disk"
    return states + (f'[inject-error]\nevent = "{event}"\nstate = "{writes+1}"\n'
                     'errno = "5"\nonce = "on"\n')


def fault_marker(phase):
    return WRITE_ERROR if phase in ("metadata-write", "tear-data", "tear-head") else FLUSH_ERROR


def verify_fault_receipt(output, since, phase="data"):
    verify_failed_write(output, since)
    tail = output[since:].replace(b"\r", b"")
    marker = fault_marker(phase)
    lines = [line for line in tail.split(b"\n") if line.startswith((FLUSH_ERROR, WRITE_ERROR))]
    if len(lines) != 1 or not lines[0].startswith(marker):
        raise AssertionError("missing unique phase-specific native ATA completion error")
    # ATA ERR must be set; do not mistake a timeout or unrelated I/O for EIO.
    status = int(lines[0][len(marker):].split()[0], 16)
    if not status & 1 or status & 0x80:
        raise AssertionError("native ATA status did not report the expected command error")
    if any(marker in tail for marker in (DESCRIPTOR_SYNC, POSITIONED_COMMIT, NAMED_COMMIT.encode())):
        raise AssertionError("failed positioned edit was advertised as durable")


def readme_layout(image):
    heads = [metadata_head(image, i) for i in (0, 1)]
    active = max(range(2), key=lambda i: heads[i][0])
    _, entries, _ = heads[active]
    matches = [i for i,e in enumerate(entries)
               if e and e[0][:24].split(b"\0", 1)[0] == b"~fshared~readme"]
    if len(matches) != 1:
        raise AssertionError("G6 requires exactly one seeded /shared/readme")
    slot = matches[0]
    return heads, active, slot


def bank_start(slot, bank):
    return START + 2 + (slot * 3 + bank) * 4


def prime_unreferenced_banks(image):
    """Make zero-padding writes observable without changing either old checkpoint."""
    heads, _, slot = readme_layout(image)
    used = {entries[slot][0][32] for _, entries, _ in heads if entries[slot]}
    raw = bytearray(image)
    for bank in range(3):
        if bank not in used:
            for ordinal in range(4):
                at = (bank_start(slot, bank) + ordinal) * 512
                raw[at:at+512] = bytes([0xa1 + ordinal]) * 512
    if raw == image:
        raise AssertionError("fixture did not seed unused COW banks")
    return bytes(raw)


def verify_flush_media(before, after, phase):
    verify_guard(before, after)
    heads, active, slot = readme_layout(before)
    gen, entries, quotas = heads[active]
    old_entry = entries[slot][0]
    old_bank = old_entry[32]
    old_lba = bank_start(slot, old_bank)
    if before[old_lba*512:old_lba*512+len(OLD)] != OLD:
        raise AssertionError("G6 fixture was not seeded with the expected bytes")
    changed = [i for i in range(START, START+COUNT)
               if before[i*512:(i+1)*512] != after[i*512:(i+1)*512]]
    used = {items[slot][0][32] for _, items, _ in heads if items[slot]}
    new_bank = next((b for b in range(3) if b not in used and bank_start(slot, b) in changed), None)
    if new_bank is None:
        raise AssertionError("flush fault did not follow a write to a fresh data bank")
    payload = bank_start(slot, new_bank)
    if after[payload*512:(payload+1)*512] != NEW.ljust(512, b"\0"):
        raise AssertionError("faulted transaction wrote unexpected data")
    if phase in ("data", "data-tail", "metadata-write"):
        count = 1 if phase == "data" else 4
        if changed != list(range(payload, payload+count)):
            raise AssertionError("wrong data-bank extent or checkpoint touched before publication")
        if after[payload*512:(payload+count)*512] != NEW.ljust(count*512, b"\0"):
            raise AssertionError("pre-publication fault left a mixed or incomplete replacement bank")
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


def verify_silent_failure(output, submitted):
    verify_failed_write(output, submitted)
    if any(marker in output[submitted:] for marker in (
        FLUSH_ERROR, WRITE_ERROR, DESCRIPTOR_SYNC, POSITIONED_COMMIT,
    )):
        raise AssertionError("silent fault was misidentified as ATA EIO or acknowledged")


def observe_failed_edit(qemu, iso, ovmf, disk, folder, phase, *, silent=False, **backend):
    process, sock, session = spawn(qemu, iso, ovmf, disk, folder, phase, **backend)
    try:
        _terminal(session)
        type_named_command(session, "patch readme 0=x")
        submitted = acknowledged_key(session, "ret")
        if not silent:
            marker = fault_marker(phase)
            session.until(marker.decode(), 20, since=submitted)
        verify_text_pixels(session.shot(folder / f"{phase}-error.ppm"), "terminal", "IO ERROR")
        type_named_command(session, "cat readme")
        acknowledged_key(session, "ret")
        verify_text_pixels(session.shot(folder / f"{phase}-retired.ppm"), "terminal", "IO ERROR")
        acknowledged_key(session, "tab")
        acknowledged_key(session, "q", "desktop shutdown refused: selected volume sync failed")
        session.drain_serial(0.1)
        if silent:
            verify_silent_failure(bytes(session.output), submitted)
        else:
            verify_fault_receipt(bytes(session.output), submitted, phase)
    finally:
        close(process, sock, session, folder / f"{phase}.serial.log")


def cold_readback(qemu, iso, ovmf, disk, folder, phase, expected):
    recovered = disk.read_bytes()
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


def run_phase(qemu, iso, ovmf, disk, folder, phase):
    before = disk.read_bytes()
    path = folder / f"{phase}.blkdebug.ini"
    path.write_text(fault_config(phase))
    observe_failed_edit(qemu, iso, ovmf, disk, folder, phase, write_fault=path)
    expected = verify_flush_media(before, disk.read_bytes(), phase).decode("ascii")
    cold_readback(qemu, iso, ovmf, disk, folder, phase, expected)
    print(f"G6 actual ATA {phase} publication error: no commit acknowledgement; exact cold readback PASS")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("iso", "disk", "ovmf", "artifact-dir"):
        parser.add_argument("--"+flag, type=Path, required=True)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--phase", choices=tuple(PHASES), action="append")
    args = parser.parse_args()
    folder = args.artifact_dir.resolve()
    folder.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="g6-flush-gpt-") as tmp:
        disk = Path(tmp) / "selected.raw"
        for phase in args.phase or PHASES:
            shutil.copyfile(args.disk, disk)
            if phase in ("data-tail", "metadata-write"):
                disk.write_bytes(prime_unreferenced_banks(disk.read_bytes()))
            run_phase(args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk, folder, phase)


if __name__ == "__main__":
    main()
