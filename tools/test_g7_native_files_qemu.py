#!/usr/bin/env python3
"""Native file ABI on two cold boots of one selected GPT image (G7 and optional G6)."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import tempfile
import zlib

from test_blocking_locks_qemu import metadata_head
from test_g6_flush_qemu import bank_start
from test_normal_desktop_qemu import READY, close, spawn, verify_guard
from test_r029_desktop_qemu import parse_ppm


def receipt(message):
    return b"IndianOS user: G7 " + message


DENIALS = receipt(b"PID2 write/create/rename/private-read denied; exact bytes intact")
MUTATION = (
    receipt(b"PID1 direct create"),
    receipt(b"PID2 independent read after create"),
    receipt(b"PID1 direct edit and descriptor fsync"),
    receipt(b"PID1 direct rename and exact target read"),
    receipt(b"PID2 independent read after rename"),
    DENIALS,
    receipt(b"PID1 final volume sync"),
)
COLD = (
    receipt(b"PID1 cold exact read and source absent"),
    receipt(b"PID2 cold independent exact read"),
    DENIALS,
)


G6_PREFIX = b"IndianOS user: G6 "
G6_MUTATION = tuple(G6_PREFIX + line for line in (
    b"PID1 write refused while PID2 held exact read lease",
    b"PID2 leased bytes intact; writable open denied",
    b"PID1 earlier handle won; stale rejected; reopened write synced",
    b"PID1 later handle won; stale rejected; reopened write synced",
    b"PID2 independent exact overlap bytes",
))
G6_COLD = tuple(G6_PREFIX + line for line in (
    b"PID1 cold exact overlap bytes",
    b"PID2 cold exact overlap bytes; writable open denied",
))


ACL_MUTATION = tuple(G6_PREFIX + b"ACL " + line for line in (
    b"PID2 mode-only negative and positive controls",
    b"PID1 edited and renamed exact payloads; old paths absent",
    b"PID2 named read, explicit deny and old paths absent",
    b"PID1 volume sync",
))
ACL_COLD = tuple(G6_PREFIX + b"ACL " + line for line in (
    b"PID1 cold exact payloads and old paths absent",
    b"PID2 cold named read, explicit deny and old paths absent",
))
ACL_FILES = {
    b"~fshared~acl-grant": (0o640, 4, b"acl-new"),
    b"~fshared~acl-deny": (0o644, 0, b"acl-deny-data"),
}
ACL_OLD = {b"~fshared~acl-g-old", b"~fshared~acl-d-old"}


def verify_acl_media(image, populated):
    heads = [metadata_head(image, i) for i in (0, 1)]
    _, entries, _ = max(heads, key=lambda head: head[0])
    files = [(slot, e[0][:24].split(b"\0", 1)[0], e)
             for slot, e in enumerate(entries) if e]
    if any(name in ACL_OLD for _, name, _ in files):
        raise AssertionError("obsolete ACL file path still present in the active catalog")
    selected = [(slot, name, e) for slot, name, e in files if name in ACL_FILES]
    if not populated:
        if selected:
            raise AssertionError("ACL test paths were already present on the original disk")
        return
    if sorted(name for _, name, _ in selected) != sorted(ACL_FILES):
        raise AssertionError("missing or duplicated ACL file in the active catalog")
    for slot, name, (entry, permissions, acl) in selected:
        mode, rights, payload = ACL_FILES[name]
        if permissions != (0, 0, mode) or acl != ((1000, rights), (0, 0)):
            raise AssertionError(f"wrong persisted owner, mode or UID 1000 ACL for {name!r}")
        length, checksum = struct.unpack_from("<II", entry, 24)
        at = bank_start(slot, entry[32]) * 512
        if (length, checksum, image[at:at+2048]) != (
                len(payload), zlib.crc32(payload), payload.ljust(2048, b"\0")):
            raise AssertionError(f"wrong persisted payload, length or checksum for {name!r}")


def verify_boot(output, expected, prefix=receipt(b"")):
    lines = output.replace(b"\r", b"").split(b"\n")[:-1]
    actual = tuple(line for line in lines if line.startswith(prefix))
    if actual != expected or lines.count(READY.encode()) != 1:
        raise AssertionError(f"missing, duplicated or out-of-order {prefix!r} actor receipts")
    if lines.index(READY.encode()) <= lines.index(expected[-1]) or b"IndianOS: FATAL" in output:
        raise AssertionError(f"{prefix!r} receipts did not precede a healthy desktop startup")


def verify_phase(output, phase, expected, writer_overlap):
    verify_boot(output, expected)
    if writer_overlap:
        expected_g6 = G6_MUTATION + ACL_MUTATION if phase == "mutate" else G6_COLD + ACL_COLD
        verify_boot(output, expected_g6, G6_PREFIX)


def verify_retained(folder, writer_overlap=False):
    for phase, expected in (("mutate", MUTATION), ("cold", COLD)):
        verify_phase((folder / (phase + ".serial.log")).read_bytes(), phase, expected, writer_overlap)
        if writer_overlap:
            parse_ppm(folder / (phase + "-ready.ppm"))
    data = json.loads((folder / "media.json").read_text())
    original, mutation, cold = (data[key] for key in ("original", "after_mutation", "after_cold_readback"))
    if any(len(value) != 64 or any(char not in "0123456789abcdef" for char in value)
           for value in (original, mutation, cold)):
        raise AssertionError("invalid G7 media digests")
    if original == mutation or mutation != cold:
        raise AssertionError("mutation must change media; the cold verification must not")
    print("PASS: independent PID1/PID2 native role matrix and same-media cold reboot")
    if writer_overlap:
        previous = None
        for key in ("original", "after_mutation", "after_cold_readback"):
            image = (folder / (key + ".raw")).read_bytes()
            if hashlib.sha256(image).hexdigest() != data[key]:
                raise AssertionError(f"raw ACL snapshot digest mismatch: {key}")
            verify_acl_media(image, populated=key != "original")
            if previous is None:
                previous = image
            else:
                verify_guard(previous, image)
        print("PASS: selected-volume PID1 overlapping handles, PID2 read lease and cold exact bytes")
        print("PASS: live per-user named grant and explicit deny persisted across cold selected-media boot")


def collect(args):
    folder = args.artifact_dir
    folder.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="g7-native-gpt-") as temporary:
        disk = Path(temporary) / "selected.raw"
        shutil.copyfile(args.disk, disk)
        original = disk.read_bytes()
        digests = {"original": hashlib.sha256(original).hexdigest()}
        if args.writer_overlap:
            verify_acl_media(original, populated=False)
            (folder / "original.raw").write_bytes(original)
        after_mutation = None
        for phase, markers, key in (("mutate", MUTATION, "after_mutation"),
                                    ("cold", COLD, "after_cold_readback")):
            process, sock, session = spawn(args.qemu, args.iso.resolve(), args.ovmf.resolve(),
                                           disk, folder, phase)
            try:
                session.until(READY, 60)
                session.shot(folder / (phase + "-ready.ppm"))
            finally:
                close(process, sock, session, folder / (phase + ".serial.log"))
            verify_phase(bytes(session.output), phase, markers, args.writer_overlap)
            media = disk.read_bytes()
            verify_guard(original, media)
            if phase == "mutate":
                if media == original:
                    raise AssertionError("native durability sequence did not change selected media")
                after_mutation = media
            elif media != after_mutation:
                raise AssertionError("cold readback changed media instead of verifying the same commit")
            if args.writer_overlap:
                verify_acl_media(media, populated=True)
                (folder / (key + ".raw")).write_bytes(media)
            digests[key] = hashlib.sha256(media).hexdigest()
    (folder / "media.json").write_text(json.dumps(digests, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifact-dir", type=Path, required=True)
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--writer-overlap", action="store_true",
                        help="also require the separate G6 opt-in userland receipts")
    for name in ("iso", "disk", "ovmf"):
        parser.add_argument("--" + name, type=Path)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    args = parser.parse_args()
    if args.verify:
        verify_retained(args.artifact_dir, args.writer_overlap)
        return
    if not (args.iso and args.disk and args.ovmf):
        parser.error("--iso, --disk and --ovmf are required to collect evidence")
    collect(args)


if __name__ == "__main__":
    main()
