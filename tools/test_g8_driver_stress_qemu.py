#!/usr/bin/env python3
"""Exercise a bounded mixed PS/2 and ATA workload on disposable selected media."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import tempfile
import zlib

from test_blocking_locks_qemu import metadata_head
from test_g6_flush_qemu import bank_start, readme_layout
from test_normal_desktop_qemu import (
    DESCRIPTOR_SYNC, NAMED_COMMIT, POSITIONED_WRITE, READY, SHUTDOWN, START, STOPPED,
    TOTAL, acknowledged_key, capture_boot_failure,
    close, exact_terminal_line, physical_focus, spawn, type_named_command,
    verify_guard, verify_irq_ingress, verify_runtime,
    verify_text_pixels,
)
from test_r029_desktop_qemu import parse_ppm

# One sustained boot exercises repeated reuse of the checkpoint and data banks.
WORDS = (
    "alpha", "bravo", "delta", "omega", "eagle", "frost",
    "grape", "honey", "ivory", "jewel", "lemon", "maple",
)
ORIGINAL = "HELLO INDIANOS"
FOCUS = "IndianOS user: desktop physical focus: "
READ = "IndianOS user: R051 Terminal readback: "
COMMIT_RECEIPTS = (DESCRIPTOR_SYNC, POSITIONED_WRITE, b"IndianOS user: " + NAMED_COMMIT.encode())


def content(word):
    return f"{word} INDIANOS"


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def verify_payload(original, previous, image, rounds, expected):
    verify_guard(original, image)
    before_heads, before_active, slot = readme_layout(original)
    after_heads, active, after_slot = readme_layout(image)
    generation, entries, quotas = after_heads[active]
    old_generation, old_entries, old_quotas = before_heads[before_active]
    if (after_slot != slot or generation != old_generation + rounds or quotas != old_quotas
            or any(old != new for index, (old, new) in enumerate(zip(old_entries, entries, strict=True))
                   if index != slot)):
        raise AssertionError("unrelated data or wrong number of storage publications")
    entry, *authority = entries[slot]
    old_entry, *old_authority = old_entries[slot]
    size, checksum = struct.unpack_from("<II", entry, 24)
    offset = bank_start(slot, entry[32]) * 512
    payload = image[offset:offset + size]
    if (entry[:24] != old_entry[:24] or authority != old_authority or
            payload != expected.encode("ascii") or zlib.crc32(payload) != checksum):
        raise AssertionError("persisted ATA payload or its authority does not match the live result")
    if metadata_head(image, 1 - active)[0] != generation - 1:
        raise AssertionError("inactive checkpoint is not the immediately previous generation")
    changed = {index for index in range(TOTAL)
               if previous[index*512:(index+1)*512] != image[index*512:(index+1)*512]}
    if START + active not in changed or not changed <= {START + active, *range(offset//512, offset//512+4)}:
        raise AssertionError("publication changed a sector outside its exact head and data bank")


def verify_round(output, begin, submitted, read, end, new):
    if not 0 < begin < submitted < read < end <= len(output):
        raise AssertionError("invalid fresh driver workload boundaries")
    start = output[begin:submitted]
    lines = start.replace(b"\r", b"").split(b"\n")[:-1]
    marks = tuple(line for line in lines if FOCUS.encode() in line)
    if marks != ((FOCUS + "Files").encode(), (FOCUS + "Terminal").encode()):
        raise AssertionError("driver round did not physically focus both applications")
    write = output[submitted:read].replace(b"\r", b"").split(b"\n")[:-1]
    if tuple(line for line in write if any(mark in line for mark in COMMIT_RECEIPTS)) != COMMIT_RECEIPTS:
        raise AssertionError("driver round lacks one actual descriptor sync and publication")
    lines = output[read:end].replace(b"\r", b"").split(b"\n")[:-1]
    if tuple(line for line in lines if READ.encode() in line) != ((READ + new).encode(),):
        raise AssertionError("driver round lacks one fresh exact readback")
    if any(marker in output[begin:end] for marker in
           (b"FATAL", b"FAULTED", b"selected volume sync failed",
            b"desktop Terminal filesystem request failed", b"restarting retired service session")):
        raise AssertionError("driver round did not remain healthy")


def round_read(session, payload, path):
    type_named_command(session, "cat readme")
    offset = acknowledged_key(session, "ret")
    session.until(READ + payload, 20, since=offset)
    session.drain_serial(0.1)
    exact_terminal_line(bytes(session.output), offset, READ + payload)
    frame = session.shot(path)
    verify_text_pixels(frame, "terminal", payload)
    verify_text_pixels(frame, "files-note", payload)
    return offset


def clean_stop(session):
    acknowledged_key(session, "tab")
    since = acknowledged_key(session, "q", SHUTDOWN)
    session.until(STOPPED, 20, since=since)
    session.drain_serial(0.1)
    verify_runtime(bytes(session.output), since)
    return since


def collect(args):
    if not args.disk.is_file() or args.disk.stat().st_size != TOTAL * 512:
        raise AssertionError("use the regular golden disposable GPT fixture")
    original = args.disk.read_bytes()
    directory = args.artifact_dir
    directory.mkdir(parents=True, exist_ok=False)
    (directory / "original.raw").write_bytes(original)
    receipt = {"revision": args.revision, "rounds": []}
    with tempfile.TemporaryDirectory(prefix="g8-drivers-") as temporary:
        disk = Path(temporary) / "selected.raw"
        disk.write_bytes(original)
        process, sock, session = spawn(args.qemu, args.iso, args.ovmf, disk, directory,
                                       "mixed", no_network=True)
        try:
            session.until(READY, 60)
            initial = session.shot(directory / "initial.ppm")
            verify_text_pixels(initial, "files-note", ORIGINAL)
            width, height = initial[:2]
            position = (width // 2, height // 2)
            terminal = (width - 100, height - 150)
            acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
            previous = original
            for index, word in enumerate(WORDS, 1):
                begin = len(session.output)
                position = physical_focus(session, position, (100, 90), "Files")
                position = physical_focus(session, position, terminal, "Terminal")
                acknowledged_key(session, "ret")
                type_named_command(session, f"patch readme 0={word}")
                written = acknowledged_key(session, "ret")
                session.until("desktop broker positioned write committed", 20, since=written)
                session.drain_serial(0.1)
                wanted = content(word)
                readback = round_read(session, wanted, directory / f"round-{index}.ppm")
                end = len(session.output)
                verify_round(bytes(session.output), begin, written, readback, end, wanted)
                raw = disk.read_bytes()
                (directory / f"round-{index}.raw").write_bytes(raw)
                verify_payload(original, previous, raw, index, wanted)
                previous = raw
                receipt["rounds"].append([begin, written, readback, end, digest(raw)])
                if index < len(WORDS):
                    acknowledged_key(session, "tab")
            verify_irq_ingress(bytes(session.output), 0)
            receipt["mixed_shutdown"] = clean_stop(session)
        except Exception as error:
            capture_boot_failure(session, directory, "mixed", error)
            raise
        finally:
            close(process, sock, session, directory / "mixed.serial.log")
            (directory / "mixed.raw").write_bytes(disk.read_bytes())
        process, sock, session = spawn(args.qemu, args.iso, args.ovmf, disk, directory,
                                       "cold", no_network=True)
        try:
            session.until(READY, 60)
            acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
            acknowledged_key(session, "ret")
            receipt["cold_read"] = round_read(session, content(WORDS[-1]), directory / "cold.ppm")
            receipt["cold_shutdown"] = clean_stop(session)
        except Exception as error:
            capture_boot_failure(session, directory, "cold", error)
            raise
        finally:
            close(process, sock, session, directory / "cold.serial.log")
            (directory / "cold.raw").write_bytes(disk.read_bytes())
    (directory / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")


def verify_retained(directory, revision):
    receipt = json.loads((directory / "receipt.json").read_text())
    if receipt["revision"] != revision or len(receipt["rounds"]) != len(WORDS):
        raise AssertionError("wrong source revision or incomplete driver workload")
    original = (directory / "original.raw").read_bytes()
    mixed = (directory / "mixed.serial.log").read_bytes()
    cold = (directory / "cold.serial.log").read_bytes()
    verify_text_pixels(parse_ppm(directory / "initial.ppm"), "files-note", ORIGINAL)
    verify_irq_ingress(mixed, 0)
    latest, previous = original, 0
    for index, (word, markers) in enumerate(zip(WORDS, receipt["rounds"], strict=True), 1):
        begin, written, readback, end, sha = markers
        if not previous < begin or end >= receipt["mixed_shutdown"]:
            raise AssertionError("overlapping driver workload boundaries")
        verify_round(mixed, begin, written, readback, end, content(word))
        raw = (directory / f"round-{index}.raw").read_bytes()
        if digest(raw) != sha:
            raise AssertionError("recorded driver receipt does not match retained media")
        verify_payload(original, latest, raw, index, content(word))
        latest = raw
        frame = parse_ppm(directory / f"round-{index}.ppm")
        for field in ("terminal", "files-note"):
            verify_text_pixels(frame, field, content(word))
        previous = end
    verify_runtime(mixed, receipt["mixed_shutdown"])
    verify_runtime(cold, receipt["cold_shutdown"])
    if any(mixed.count(marker) != len(WORDS) or marker in cold for marker in COMMIT_RECEIPTS):
        raise AssertionError("an unaccounted descriptor write appeared outside the measured rounds")
    exact_terminal_line(cold[:receipt["cold_shutdown"]], receipt["cold_read"], READ + content(WORDS[-1]))
    for field in ("terminal", "files-note"):
        verify_text_pixels(parse_ppm(directory / "cold.ppm"), field, content(WORDS[-1]))
    if any((directory / (name + ".raw")).read_bytes() != latest for name in ("mixed", "cold")):
        raise AssertionError("clean stop or cold readback altered the final durable checkpoint")
    print(f"G8 mixed PS/2 and selected ATA: {len(WORDS)} distinct commits, clean stop, exact cold readback PASS")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    path = lambda value: Path(value).resolve()
    cli.add_argument("--artifact-dir", type=path, required=True)
    cli.add_argument("--revision", required=True)
    for name in ("iso", "disk", "ovmf"):
        cli.add_argument("--" + name, type=path)
    cli.add_argument("--qemu", default="qemu-system-x86_64")
    cli.add_argument("--verify", action="store_true")
    args = cli.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", args.revision):
        cli.error("--revision must be an exact checkout SHA")
    if not args.verify:
        if not (args.iso and args.disk and args.ovmf):
            cli.error("--iso, --disk and --ovmf are required for collection")
        collect(args)
    verify_retained(args.artifact_dir, args.revision)


if __name__ == "__main__":
    main()
