#!/usr/bin/env python3
"""Check that the Home Canvas evidence set is complete and revision-linked."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
from pathlib import Path

from test_home_canvas_alpha_qemu import ALPHA_NOTE, JOURNEY, SCREENSHOTS, VIEWPORTS
from test_r029_desktop_qemu import parse_ppm
from test_m1_terminal_persistence_qemu import COMMITTED, PERSISTED
from test_normal_desktop_qemu import READY, STOPPED

LOGS = ("cold-boot.serial.log", "cold-reboot.serial.log")
HEX_SHA256 = re.compile(r"[0-9a-f]{64}")


def unique_object(pairs):
    values = {}
    for name, value in pairs:
        if name in values:
            raise ValueError(f"duplicate receipt key: {name}")
        values[name] = value
    return values


def verify(receipt: Path, revision: str, viewport: str | None = None) -> None:
    result = json.loads(receipt.read_text(encoding="utf-8"), object_pairs_hook=unique_object)
    if not re.fullmatch(r"[0-9a-f]{40}", revision) or result.get("revision") != revision:
        raise ValueError("wrong evidence revision")
    if result.get("result") != "pass" or result.get("profile") != "default desktop-image":
        raise ValueError("missing verified default desktop result")
    if result.get("journey") != list(JOURNEY) or result.get("screenshots") != list(SCREENSHOTS):
        raise ValueError("required user journey or screenshot missing")
    mode = result.get("viewport")
    if not isinstance(mode, str) or mode not in VIEWPORTS or (viewport is not None and mode != viewport):
        raise ValueError("unexpected emulator viewport")
    inputs = result.get("inputs_sha256")
    if not isinstance(inputs, dict) or set(inputs) != {"iso", "disk", "ovmf"}:
        raise ValueError("incomplete build/fixture/firmware provenance")
    files = result.get("sha256")
    if not isinstance(files, dict) or set(files) != set((*SCREENSHOTS, *LOGS)):
        raise ValueError("missing or unexpected evidence file")
    if any(not isinstance(digest, str) or not HEX_SHA256.fullmatch(digest)
           for digest in (*inputs.values(), *files.values())):
        raise ValueError("malformed SHA256 digest")
    for name, expected in files.items():
        path = receipt.parent / name
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"missing or linked artifact: {name}")
        with path.open("rb") as stream:
            actual = hashlib.file_digest(stream, "sha256").hexdigest()
        if actual != expected:
            raise ValueError(f"artifact digest differs: {name}")
        if name in SCREENSHOTS:
            try:
                dimensions = parse_ppm(path)[:2]
            except (AssertionError, ValueError) as error:
                raise ValueError(f"invalid screenshot: {name}") from error
            if dimensions != VIEWPORTS[mode]:
                raise ValueError(f"artifact has a mismatched viewport: {name}")
    first, reboot = [(receipt.parent / name).read_bytes().replace(b"\r", b"")
                     for name in LOGS]
    for log in (first, reboot):
        lines = log.splitlines()
        if lines.count(READY.encode()) != 1 or lines.count(STOPPED.encode()) != 1:
            raise ValueError("missing exact desktop startup or clean service stop")
    if COMMITTED.encode() not in first or PERSISTED.encode() not in first:
        raise ValueError("missing saved synthetic note evidence")
    readback = f"IndianOS user: R051 Terminal readback: {ALPHA_NOTE}".encode()
    if reboot.splitlines().count(readback) != 1:
        raise ValueError("missing exact cold-reboot readback")
    # The live QEMU harness, not this manifest verifier, validates each frame's pixels.


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--receipt", required=True, type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--expected-viewport", choices=VIEWPORTS)
    args = parser.parse_args()
    try:
        verify(args.receipt, args.revision, args.expected_viewport)
    except (OSError, ValueError) as error:
        parser.exit(1, f"Invalid Home Canvas evidence: {error}\n")
    print("Verified Home Canvas receipt and all native artifacts for " + args.revision)


if __name__ == "__main__":
    main()
