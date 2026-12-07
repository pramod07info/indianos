#!/usr/bin/env python3
"""Verify the opt-in PID4 About card with normal Files and Terminal in a guest."""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import shutil
import tempfile

from test_home_canvas_alpha_qemu import (
    FOCUS_MOVED, SELECTION, VIEWPORTS, picture, sha256, verify_boot_windows,
    verify_read_only_input,
)
from test_m1_terminal_persistence_qemu import acknowledged_key
from test_normal_desktop_qemu import (
    COMPOSITOR, READY, STOPPED, capture_boot_failure, close,
    end_session_with_confirmation, spawn, verify_boot_stack, verify_text_pixels,
)
from test_r029_desktop_qemu import color_at

HEAP_EVENT = rb"desktop PID4 Slint About +(open|closed|fallback) +heap=0x([0-9a-f]{4})"
OPENS = 8


def verify_card(frame: tuple[int, int, bytes]) -> None:
    width, height = frame[:2]
    verify_text_pixels(frame, "settings-title", "ABOUT INDIANOS")
    verify_text_pixels(frame, "settings-title", "INDIANOS HOME CANVAS", (6, 32))
    verify_text_pixels(frame, "settings-title", f"{width} X {height}", (102, 105))
    verify_text_pixels(frame, "settings-title", "BACK TO SETTINGS", (6, 218))
    # The full render must show both color regions: native text or a one-pixel
    # marker is not sufficient evidence of a Slint card.
    for x, dy, rgb in ((34, 4, (74, 73, 156)), (324, 4, (239, 239, 255)),
                       (324, 71, (206, 215, 247))):
        actual = color_at(frame, x, height - 254 + dy)
        if actual != bytes(rgb):
            raise AssertionError(f"Slint card pixel at {x},{dy}: {list(actual)} != {list(rgb)}")


def verify_samples(data: bytes) -> int:
    samples = re.findall(HEAP_EVENT, data)
    if [state for state, _ in samples] != [b"open", b"closed"] * OPENS:
        raise AssertionError(f"expected {OPENS} genuine Slint entries/exits: {samples!r}")
    measurements = {int(value, 16) for _, value in samples}
    if len(measurements) != 1 or not 0 < min(measurements) < 32 * 1024:
        raise AssertionError(f"Slint About retained bytes changed or exceeded the arena: {samples!r}")
    return next(iter(measurements))


def run(args: argparse.Namespace, disk: Path) -> int:
    folder = args.artifact_dir
    process, sock, session = spawn(args.qemu, args.iso, args.ovmf, disk, folder, "slint-about")
    try:
        session.until("IndianOS normal desktop: selected storage admitted", 45)
        session.until(COMPOSITOR, 20)
        session.until(READY, 20)
        verify_boot_stack(bytes(session.output))
        session.until("R031.9 real file and directory contents rendered into Files window", 20)
        before = picture(session, folder, "01-native-desktop.ppm")
        if before[:2] != VIEWPORTS[args.viewport]:
            raise AssertionError(f"unexpected viewport {before[:2]}")
        verify_boot_windows(before)
        verify_text_pixels(before, "files-note", "HELLO INDIANOS", require_clear_files_canvas=True)
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        since = acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        acknowledged_key(session, "g", "desktop Settings opened")
        for _ in range(6):
            acknowledged_key(session, "tab", FOCUS_MOVED)
        for attempt in range(OPENS):
            entered = acknowledged_key(session, "ret", SELECTION)
            session.until("desktop PID4 Slint About open", 15, since=entered)
            if attempt in (0, OPENS - 1):
                verify_card(picture(session, folder, "02-slint-about.ppm" if attempt == 0
                                    else "03-slint-about-reopened.ppm"))
            for _ in range(3):
                acknowledged_key(session, "tab", FOCUS_MOVED)
            left = acknowledged_key(session, "ret", SELECTION)
            session.until("desktop PID4 Slint About closed", 15, since=left)
            # About's native return-focus rules let Enter reopen the same row.
        acknowledged_key(session, "a", "desktop Settings closed")
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        acknowledged_key(session, "g", "desktop Settings opened")
        acknowledged_key(session, "tab", FOCUS_MOVED)
        acknowledged_key(session, "ret", SELECTION)  # Accessibility
        for _ in range(3):
            acknowledged_key(session, "tab", FOCUS_MOVED)
        acknowledged_key(session, "ret", SELECTION)  # High Contrast
        acknowledged_key(session, "a", "desktop Settings closed")
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        acknowledged_key(session, "g", "desktop Settings opened")
        for _ in range(6):
            acknowledged_key(session, "tab", FOCUS_MOVED)
        acknowledged_key(session, "ret", SELECTION)
        fallback = picture(session, folder, "04-native-about-high-contrast.ppm")
        verify_text_pixels(fallback, "settings-about-contrast-title", "ABOUT INDIANOS")
        if color_at(fallback, 324, fallback[1] - 250) != bytes((10, 12, 18)):
            raise AssertionError("High Contrast did not retain the native About body")
        acknowledged_key(session, "a", "desktop Settings closed")
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        acknowledged_key(session, "g", "desktop Settings opened")
        acknowledged_key(session, "tab", FOCUS_MOVED)
        acknowledged_key(session, "ret", SELECTION)
        for _ in range(3):
            acknowledged_key(session, "tab", FOCUS_MOVED)
        acknowledged_key(session, "ret", SELECTION)  # Restore Crystal Light
        acknowledged_key(session, "a", "desktop Settings closed")
        after = picture(session, folder, "05-native-desktop-restored.ppm")
        verify_text_pixels(after, "desktop-active-app", "TERMINAL ACTIVE")
        # At 640×480, the focused Terminal overlaps the right edge of the Files\n        # text field. Bring Files to front before demanding an unobstructed row.\n        acknowledged_key(session, "1", "R031.1 user switched to Files app")\n        files = picture(session, folder, "06-native-files-restored.ppm")\n        verify_text_pixels(files, "desktop-active-app", "FILES ACTIVE")\n        verify_text_pixels(files, "files-note", "HELLO INDIANOS", require_clear_files_canvas=True)
        verify_read_only_input(session, since)
        used = verify_samples(bytes(session.output))
        shutdown = end_session_with_confirmation(session)
        session.until(STOPPED, 30, since=shutdown)
        return used
    except Exception as error:
        capture_boot_failure(session, folder, "slint-about", error)
        raise
    finally:
        close(process, sock, session, folder / "slint-about.serial.log")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("iso", "disk", "ovmf", "artifact-dir"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--viewport", choices=VIEWPORTS, required=True)
    parser.add_argument("--revision", required=True)
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", args.revision):
        parser.error("--revision must be the exact CI checkout SHA")
    args.artifact_dir.mkdir(parents=True, exist_ok=False)
    golden = sha256(args.disk)
    with tempfile.TemporaryDirectory(prefix="indianos-slint-about-") as tmp:
        disk = Path(tmp) / "disk.raw"
        shutil.copyfile(args.disk, disk)
        used = run(args, disk)
        if sha256(disk) != golden or sha256(args.disk) != golden:
            raise AssertionError("read-only About journey changed the selected storage")
    artifacts = {item.name: sha256(item) for item in sorted(args.artifact_dir.iterdir())
                 if item.name.endswith((".ppm", ".log"))}
    (args.artifact_dir / "receipt.json").write_text(json.dumps({
        "revision": args.revision, "viewport": args.viewport, "iso_sha256": sha256(args.iso),
        "disk_sha256": golden, "open_close_cycles": OPENS, "retained_heap_bytes": used,
        "evidence_sha256": artifacts,
    }, indent=2) + "\n")


if __name__ == "__main__":
    main()
