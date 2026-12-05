#!/usr/bin/env python3
"""Boot the explicit Slint fixture and verify guest framebuffer pixels."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from test_normal_desktop_qemu import COMPOSITOR, FRAME_PRESENTED, READY, close, spawn

PROBE = "IndianOS user: Slint probe: PID2 committed native pixels to window 1"


def verify_panel(frame: tuple[int, int, bytes]) -> None:
    width, height, rgb = frame
    # Production desktop positions window 1 at (45,75); its client insets are
    # (9,44). Fixed pixel masks, independent of the generated Slint renderer.
    left, top = 54, 119
    if width < left + 160 or height < top + 64 or len(rgb) != width * height * 3:
        raise AssertionError("missing full Files client-slot capture")
    fields = [
        (2, 2, 4, 4, b"\x00\x00\x00"),
        (52, 20, 8, 24, b"\x00\xff\xff"),
        (18, 18, 28, 28, b"\xff\x00\x00"),
        (66, 18, 28, 28, b"\x00\xff\x00"),
        (114, 18, 28, 28, b"\x00\x00\xff"),
    ]
    for x, y, w, h, expected in fields:
        for row in range(top + y, top + y + h):
            start = (row * width + left + x) * 3
            if rgb[start:start + w * 3] != expected * w:
                raise AssertionError(f"PID4 framebuffer disagrees with panel field at ({x},{y})")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("iso", "disk", "ovmf", "artifact-dir"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--revision", required=True)
    args = parser.parse_args()
    folder = args.artifact_dir.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    frame_path = folder / "slint-panel.ppm"
    receipt = folder / "receipt.json"
    # A failed rerun must not leave a previous success or screenshot behind.
    for path in (frame_path, receipt):
        path.unlink(missing_ok=True)
    process, sock, session = spawn(args.qemu, args.iso.resolve(), args.ovmf.resolve(),
                                   args.disk.resolve(), folder, "slint-panel", no_network=True)
    try:
        session.until("IndianOS normal desktop: selected storage admitted", 90)
        session.until(PROBE, 60)
        session.until(COMPOSITOR, 60)
        session.until(FRAME_PRESENTED.decode(), 120, since=session.output.index(PROBE.encode()))
        session.until(READY, 60)
        frame = session.shot(frame_path)
        verify_panel(frame)
        complete_lines = session.output.replace(b"\r", b"").split(b"\n")[:-1]
        if complete_lines.count(PROBE.encode()) != 1:
            raise AssertionError("expected one authenticated guest commit marker")
        if b"R031.9 real file and directory contents rendered into Files window" in session.output:
            raise AssertionError("ordinary Files payload ran in the isolated probe")
    finally:
        close(process, sock, session, folder / "slint-panel.serial.log")
    receipt.write_text(json.dumps({
        "revision": args.revision, "slot": {"pid": 2, "window": 1, "compositor_pid": 4},
        "framebuffer_sha256": hashlib.sha256(frame_path.read_bytes()).hexdigest(),
        "framebuffer_size": frame[:2],
    }, indent=2) + "\n")
    print(f"Verified Slint guest pixels through PID4 at {args.revision}")


if __name__ == "__main__":
    main()
