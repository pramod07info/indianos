#!/usr/bin/env python3
"""Verify scoped independent live writers and the Terminal edit UI on one GPT disk."""
import argparse
import json
import re
from pathlib import Path
import shutil
import struct
import tempfile
import zlib

from test_blocking_locks_qemu import metadata_head
from test_g6_flush_qemu import bank_start
from test_r029_desktop_qemu import parse_ppm
from test_normal_desktop_qemu import (
    READY, acknowledged_key, close, spawn, type_named_command, verify_guard, verify_text_pixels,
)

MUTATION = (
    "PID2 remains read-only",
    "PID3 named ACL scope and extent enforced",
    "PID1 first commit and replay denied",
    "PID3 stale denied then fresh retry durable",
    "PID3 first commit durable",
    "PID1 stale denied then fresh retry durable",
)
COLD = (
    "PID1 cold exact bytes after direct Terminal UI edit",
    "PID3 retained named write authorization verified cold",
)
PREFIX = "IndianOS user: G6 dual "
UI = "IndianOS user: desktop Terminal committed direct scoped edit"


def verify_receipts(serial, expected):
    lines = serial.decode().splitlines()
    # The real keyboard driver echoes the physical trigger before the first
    # writer diagnostic; preserve strict whole-line matching for the receipt.
    if "w" + PREFIX + expected[0] in lines:
        at = lines.index("w" + PREFIX + expected[0])
        lines[at] = lines[at][1:]
    actual = tuple(line[len(PREFIX):] for line in lines if line.startswith(PREFIX))
    if actual != expected or lines.count(READY) != 1:
        raise AssertionError("missing, duplicated or out-of-order independent writer evidence")
    if lines.index(PREFIX + expected[0]) <= lines.index(READY) or "IndianOS: FATAL" in serial.decode():
        raise AssertionError("independent writer evidence was not produced in the ready desktop")


def verify_catalog(image, payload):
    _, entries, _ = max((metadata_head(image, h) for h in (0, 1)), key=lambda head: head[0])
    expected = {b"~fshared~terminal~n": (payload, ((1001, 6), (0, 0))),
                b"~fshared~terminal~no": (b"abcdef", ((0, 0), (0, 0)))}
    for slot, record in enumerate(entries):
        if record is None:
            continue
        entry, mode, acl = record
        name = entry[:24].split(b"\0", 1)[0]
        if name not in expected:
            continue
        data, expected_acl = expected.pop(name)
        at = bank_start(slot, entry[32]) * 512
        if (mode, acl, struct.unpack_from("<II", entry, 24), image[at:at+2048]) != (
                (0, 0, 0o666), expected_acl,
                (len(data), zlib.crc32(data)), data.ljust(2048, b"\0")):
            raise AssertionError("selected GPT does not hold the exact scoped data and ACL")
    if expected:
        raise AssertionError("scoped files missing from selected GPT")


def verify_retained(folder, revision):
    if json.loads((folder / "revision.json").read_text()) != {"revision": revision}:
        raise AssertionError("retained independent-writer evidence is not from the expected revision")
    logs = {phase: (folder / (phase + ".serial.log")).read_bytes()
            for phase in ("mutate", "cold")}
    for phase, expected in (("mutate", MUTATION), ("cold", COLD)):
        verify_receipts(logs[phase], expected)
    lines = logs["mutate"].decode().splitlines()
    if lines.count(UI) != 1 or lines.index(UI) <= lines.index(PREFIX + MUTATION[-1]):
        raise AssertionError("missing ordered direct Terminal UI commit receipt")
    if UI in logs["cold"].decode():
        raise AssertionError("cold boot issued a new UI commit")
    verify_text_pixels(parse_ppm(folder / "denied.ppm"), "terminal", "IO ERROR")
    verify_text_pixels(parse_ppm(folder / "invalid.ppm"), "terminal", "INVALID COMMAND")
    verify_text_pixels(parse_ppm(folder / "saved.ppm"), "terminal", "SAVED")
    original = (folder / "original.raw").read_bytes()
    contested = (folder / "contested.raw").read_bytes()
    mutate = (folder / "mutate.raw").read_bytes()
    cold = (folder / "cold.raw").read_bytes()
    if original == contested or contested == mutate or mutate != cold:
        raise AssertionError("same-disk evidence did not preserve exact cold publication")
    for image, expected_data in ((contested,b"aZZWef"),(mutate,b"qZZWef"),(cold,b"qZZWef")):
        verify_guard(original, image)
        verify_catalog(image, expected_data)
    print("PASS: independent PID1/PID3 scoped commits, stale denial, ordinary Terminal UI and cold exact readback")


def run(args):
    folder = args.artifact_dir
    folder.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="g6-two-writers-") as directory:
        disk = Path(directory) / "selected.raw"
        shutil.copyfile(args.disk, disk)
        original = disk.read_bytes()
        (folder / "original.raw").write_bytes(original)
        after = None
        for phase, expected in (("mutate", MUTATION), ("cold", COLD)):
            process, sock, session = spawn(args.qemu, args.iso.resolve(), args.ovmf.resolve(), disk, folder, phase)
            try:
                session.until(READY, 60)
                session.hmp("sendkey w 80")
                session.until(PREFIX + expected[-1], 30)
                verify_receipts(bytes(session.output), expected)
                if phase == "mutate":
                    contested = disk.read_bytes()
                    verify_catalog(contested, b"aZZWef")
                    (folder / "contested.raw").write_bytes(contested)
                    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
                    acknowledged_key(session, "ret")
                    denied_before = disk.read_bytes()
                    type_named_command(session, "edit no 0=q")
                    acknowledged_key(session, "ret")
                    verify_text_pixels(session.shot(folder / "denied.ppm"), "terminal", "IO ERROR")
                    if disk.read_bytes() != denied_before:
                        raise AssertionError("denied normal UI command changed the disk")
                    type_named_command(session, "edit longer 0=q")
                    acknowledged_key(session, "ret")
                    verify_text_pixels(session.shot(folder / "invalid.ppm"), "terminal", "INVALID COMMAND")
                    if disk.read_bytes() != denied_before:
                        raise AssertionError("invalid normal UI command changed the disk")
                    type_named_command(session, "edit n 0=q")
                    submitted = acknowledged_key(session, "ret")
                    session.until(UI, 20, since=submitted)
                    verify_text_pixels(session.shot(folder / "saved.ppm"), "terminal", "SAVED")
                    after = disk.read_bytes()
                    verify_catalog(after, b"qZZWef")
                else:
                    if disk.read_bytes() != after:
                        raise AssertionError("same-disk cold boot modified the committed image")
                    verify_catalog(disk.read_bytes(), b"qZZWef")
                verify_guard(original, disk.read_bytes())
                (folder / (phase + ".raw")).write_bytes(disk.read_bytes())
            finally:
                close(process, sock, session, folder / (phase + ".serial.log"))
    (folder / "revision.json").write_text(json.dumps({"revision": args.revision}) + "\n")
    verify_retained(folder, args.revision)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--artifact-dir", type=Path, required=True)
    for flag in ("iso", "disk", "ovmf"):
        parser.add_argument("--" + flag, type=Path)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", args.revision):
        parser.error("--revision must be the exact 40-character checkout SHA")
    if args.verify:
        verify_retained(args.artifact_dir, args.revision)
    else:
        if not (args.iso and args.disk and args.ovmf):
            parser.error("--iso, --disk and --ovmf are required to collect")
        run(args)


if __name__ == "__main__":
    main()
