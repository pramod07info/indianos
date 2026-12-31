#!/usr/bin/env python3
"""Independently validate native longer Notes cold-boot evidence."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re

from verify_home_canvas_alpha_receipt import unique_object, HEX_SHA256
from test_normal_desktop_qemu import NAMED_COMMIT, READY, STOPPED, verify_text_pixels
from test_r029_desktop_qemu import parse_ppm

VIEWPORTS = {"640x480": (640, 480), "1280x800": (1280, 800)}
FIRST = b"abcdefghijklmnopqrst\nsecond line here   "
SECOND = FIRST[:-1] + b"x"
COPY = b"z" + FIRST[1:]
PIXELS = {
    "longer-document-cold-1-save-preview.ppm": (("SAVE LONGDOC", -58),),
    "longer-document-cold-1-saved.ppm": (("SAVED LONGDOC", -58),),
    "longer-document-cold-1-copy-saved.ppm": (("COPIED LONGCOPY", -58),),
    "longer-document-cold-1-copy-returned-original.ppm": (
        ("EDIT LONGDOC C02", -58), (">ZBCDEFGHIJKLMNOPQRST", -38)),
    "longer-document-cold-1-duplicate-refused.ppm": (("NOT SAVED DRAFT KEPT", 0),),
    "longer-document-cold-2-original-opened.ppm": (
        ("EDIT LONGDOC C01", -58), (">ABCDEFGHIJKLMNOPQRST", -38), (" SECOND LINE HERE   ", -19)),
    "longer-document-cold-2-first-row-cursor-tools.ppm": (("TOOLS R01 C06 C COPY", -58),),
    "longer-document-cold-2-second-row-end-caret-after.ppm": ((">SECOND LINE HERE   ", -19),),
    "longer-document-cold-2-cursor-tools.ppm": (("TOOLS R02 C20 C COPY", -58),),
    "longer-document-cold-2-preview-text-cell-inert-after.ppm": (
        ("SAVE LONGDOC", -58), ("ENT WRITE TAB L01/01R", 0)),
    "longer-document-cold-2-pointer-save-preview-after.ppm": (("SAVE LONGDOC", -58),),
    "longer-document-cold-2-pointer-write-inert-after.ppm": (("SAVE LONGDOC", -58),),
    "longer-document-cold-2-pointer-save-cancel-after.ppm": (("EDIT LONGDOC C20", -58),),
    "longer-document-cold-2-first-row-caret-after.ppm": (("EDIT LONGDOC C06", -58),),
    "longer-document-cold-2-review-page-next-after.ppm": (("ENT WRITE TAB L01/01R", 0),),
    "longer-document-cold-2-review-page-prev-after.ppm": (("ENT WRITE TAB L01/01R", 0),),
    "longer-document-cold-2-saved.ppm": (("SAVED LONGDOC", -58),),
    "longer-document-cold-3-original-opened.ppm": (
        ("EDIT LONGDOC C01", -58), (">ABCDEFGHIJKLMNOPQRST", -38), (" SECOND LINE HERE  X", -19)),
    "longer-document-cold-3-copy-opened.ppm": (
        ("EDIT LONGCOPY C01", -58), (">ZBCDEFGHIJKLMNOPQRST", -38), (" SECOND LINE HERE   ", -19)),
}


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def load(path: Path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_object)


def verify(manifest: Path, revision: str, viewport: str) -> None:
    result = load(manifest)
    geometry = VIEWPORTS[viewport]
    if (not re.fullmatch(r"[0-9a-f]{40}", revision) or result.get("revision") != revision
            or result.get("viewport") != list(geometry) or result.get("boots") != 3):
        raise ValueError("incorrect revision, viewport or boot count")
    if not HEX_SHA256.fullmatch(str(result.get("iso_sha256", ""))):
        raise ValueError("missing ISO digest")
    files = result.get("artifacts")
    if not isinstance(files, list):
        raise ValueError("missing artifacts")
    indexed = {}
    for entry in files:
        if not isinstance(entry, dict) or set(entry) != {"name", "sha256"}:
            raise ValueError("invalid artifact entry")
        name, sha = entry["name"], entry["sha256"]
        if (not isinstance(name, str) or Path(name).name != name
                or not name.startswith("longer-document-cold-") or name in indexed
                or not isinstance(sha, str) or not HEX_SHA256.fullmatch(sha)):
            raise ValueError("noncanonical artifact")
        path = manifest.parent / name
        if path.is_symlink() or not path.is_file() or digest(path.read_bytes()) != sha:
            raise ValueError(f"missing or changed artifact: {name}")
        indexed[name] = path
        if name.endswith(".ppm") and parse_ppm(path)[:2] != geometry:
            raise ValueError(f"wrong screenshot viewport: {name}")
    actual = {p.name for p in manifest.parent.iterdir() if p.is_file() and p.name.startswith("longer-document-cold-")}
    if set(indexed) != actual or not set(PIXELS).issubset(indexed):
        raise ValueError("incomplete artifact set")
    for name, fields in PIXELS.items():
        frame = parse_ppm(indexed[name])
        for label, dy in fields:
            verify_text_pixels(frame, "terminal", label, (0, dy))
    disks = []
    for i, body in enumerate((FIRST, SECOND, SECOND), start=1):
        prefix = f"longer-document-cold-{i}"
        try:
            boot = load(indexed[prefix + "-exact-readback.json"])
            serial = indexed[prefix + ".serial.log"].read_bytes().replace(b"\r", b"")
        except KeyError as exc:
            raise ValueError("missing explicit cold boot evidence") from exc
        if (boot.get("revision") != revision or boot.get("viewport") != list(geometry)
                or boot.get("boot") != i or boot.get("bytes") != 40
                or boot.get("body_sha256") != digest(body)
                or boot.get("copy_sha256") != digest(COPY)
                or boot.get("exact_selected_volume_readback") is not True
                or boot.get("read_only_boot") is not (i == 3)
                or not HEX_SHA256.fullmatch(str(boot.get("fixture_sha256", "")))):
            raise ValueError(f"invalid exact readback receipt: {i}")
        disks.append(boot["fixture_sha256"])
        lines = serial.splitlines()
        if (lines.count(READY.encode()) != 1 or lines.count(STOPPED.encode()) != 1
                or serial.count(NAMED_COMMIT.encode()) != (2 if i == 1 else 1 if i == 2 else 0)
                or b"FATAL" in serial or b"FAULTED" in serial):
            raise ValueError(f"incomplete or contradictory guest log: {i}")
        if serial.count(b"desktop Notes longer local pointer acknowledged") != (6 if i == 2 else 0):
            raise ValueError(f"missing or unexpected longer Notes local pointer acknowledgement: {i}")
    if disks[0] == disks[1] or disks[1] != disks[2]:
        raise ValueError("incorrect replace or read-only fixture digest")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--expected-viewport", required=True, choices=VIEWPORTS)
    args = parser.parse_args()
    try:
        verify(args.manifest, args.revision, args.expected_viewport)
    except (OSError, ValueError, AssertionError) as error:
        parser.exit(1, f"Invalid longer Notes evidence: {error}\n")
    print(f"Verified exact longer Notes cold boot evidence: {args.revision} {args.expected_viewport}")


if __name__ == "__main__":
    main()
