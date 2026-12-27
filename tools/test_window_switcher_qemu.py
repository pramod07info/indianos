#!/usr/bin/env python3
"""Boot an ordinary desktop on a disposable copy and exercise the native switcher."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

from test_normal_desktop_qemu import (
    COMPOSITOR, READY, STOPPED, acknowledged_key, close, exercise_window_switcher,
    move_pointer, pointer_button, spawn, verify_text_pixels, verify_switcher_geometry,
)


def verify_moved_geometry(session, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    original, moved = (100, 90), (140, 110)
    park = (width // 2, height - 12)
    def drag(pointer, start, end):
        move_pointer(session, pointer, start)
        pointer_button(session, start, 1)
        move_pointer(session, start, end, 1)
        pointer_button(session, end, 0)
        # Never cover the exact geometry glyphs with the guest cursor.
        move_pointer(session, end, park)
    drag(center, original, moved)
    acknowledged_key(session, "tab", "desktop Window Switcher opened")
    shot = session.shot(folder / "switcher-moved-live-geometry.ppm")
    verify_switcher_geometry(shot, 1, (85, 95))
    verify_text_pixels(shot, "desktop-active-app", "FILES ACTIVE")
    acknowledged_key(session, "a", "desktop Window Switcher canceled")
    drag(park, moved, original)
    acknowledged_key(session, "tab", "desktop Window Switcher opened")
    shot = session.shot(folder / "switcher-restored-live-geometry.ppm")
    verify_switcher_geometry(shot, 1)
    verify_text_pixels(shot, "desktop-active-app", "FILES ACTIVE")
    acknowledged_key(session, "a", "desktop Window Switcher canceled")
    move_pointer(session, park, center)


def verify_pointer(session, folder: Path, size: tuple[int, int]) -> None:
    width, height = size
    center = (width // 2, height // 2)
    outside = (width - 60, height - 160)  # Lower-right Terminal, outside the dialog.
    terminal_card = ((width - 432) // 2 + 120, (height - 176) // 2 + 109)
    closed = "desktop Window Switcher pointer closed"
    acknowledged_key(session, "tab", "desktop Window Switcher opened")
    move_pointer(session, center, outside)
    at = len(session.output)
    pointer_button(session, outside, 1)
    pointer_button(session, outside, 0)
    session.until(closed, 20, since=at)
    verify_text_pixels(session.shot(folder / "switcher-pointer-backdrop.ppm"),
                       "desktop-active-app", "FILES ACTIVE")

    acknowledged_key(session, "tab", "desktop Window Switcher opened")
    acknowledged_key(session, "1", "desktop Window Switcher selection changed")
    verify_text_pixels(session.shot(folder / "switcher-pointer-before-select.ppm"),
                       "switcher-footer", "TAB MOVE  ENTER RETURN  A CANCEL")
    move_pointer(session, outside, terminal_card)
    at = len(session.output)
    pointer_button(session, terminal_card, 1)
    shot = session.shot(folder / "switcher-pointer-pressed.ppm")
    verify_text_pixels(shot, "switcher-title", "WINDOW SWITCHER")
    verify_text_pixels(shot, "switcher-footer", "TAB MOVE  ENTER SWITCH  A CANCEL")
    verify_text_pixels(shot, "desktop-active-app", "FILES ACTIVE")
    pointer_button(session, terminal_card, 0)
    session.until(closed, 20, since=at)
    verify_text_pixels(session.shot(folder / "switcher-pointer-released.ppm"),
                       "desktop-active-app", "TERMINAL ACTIVE")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("iso", "disk", "ovmf", "artifact-dir"):
        parser.add_argument("--" + label, type=Path, required=True)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    args = parser.parse_args()
    if (not re.fullmatch(r"[0-9a-f]{40}", args.revision)
            or subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != args.revision):
        parser.error("the exact checkout revision is required")
    for path in (args.iso, args.ovmf, args.disk):
        if not path.is_file():
            parser.error(f"missing fixture {path}")
    evidence = args.artifact_dir.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="native-", dir=evidence))
    with tempfile.TemporaryDirectory(prefix="switcher-media-") as tmp:
        disk = Path(tmp) / "disposable.raw"
        shutil.copyfile(args.disk, disk)
        original = hashlib.sha256(args.disk.read_bytes()).digest()
        proc, sock, session = spawn(args.qemu, args.iso.resolve(), args.ovmf.resolve(),
                                    disk, folder, "switcher", no_network=True)
        try:
            session.until(COMPOSITOR, 60)
            session.until(READY, 90)
            frame = session.shot(folder / "switcher-initial.ppm")
            verify_text_pixels(frame, "desktop-active-app", "FILES ACTIVE")
            exercise_window_switcher(session, folder, frame[:2])
            verify_moved_geometry(session, folder, frame[:2])
            verify_pointer(session, folder, frame[:2])
            acknowledged_key(session, "q", "desktop selected volume synchronized")
            session.until(STOPPED, 45)
        finally:
            close(proc, sock, session, folder / "switcher.serial.log")
        if hashlib.sha256(disk.read_bytes()).digest() != original:
            raise AssertionError("switcher changed disposable storage")
    hashes = {path.name: hashlib.sha256(path.read_bytes()).hexdigest()
              for path in sorted(folder.iterdir()) if path.suffix in (".ppm", ".log")}
    (folder / "receipt.json").write_text(json.dumps({
        "revision": args.revision, "framebuffer_size": frame[:2],
        "scope": "normal-desktop window switcher keyboard and pointer",
        "sha256": hashes,
    }, indent=2) + "\n")
    print(f"Verified real window switcher input, restore and cancellation at {args.revision}")


if __name__ == "__main__":
    main()
