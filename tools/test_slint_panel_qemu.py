#!/usr/bin/env python3
"""Boot the explicit Slint fixture and verify guest framebuffer pixels."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from test_normal_desktop_qemu import (
    COMPOSITOR, FRAME_PRESENTED, READY, close, move_pointer, pointer_button, spawn,
    verify_frame_publication,
)

PROBE = "IndianOS user: Slint probe: PID2 committed native pixels to window 1"


def verify_panel(frame: tuple[int, int, bytes], *, active: bool = False) -> None:
    width, height, rgb = frame
    # Production desktop positions window 1 at (45,75); its client insets are
    # (9,44). Fixed pixel masks, independent of the generated Slint renderer.
    left, top = 54, 119
    if width < left + 160 or height < top + 64 or len(rgb) != width * height * 3:
        raise AssertionError("missing full Files client-slot capture")
    fields = [
        (2, 2, 4, 4, b"\x00\x00\x00"),
        (52, 20, 8, 24, b"\x00\xff\xff"),
        (18, 18, 28, 28, b"\xff\xff\x00" if active else b"\xff\x00\x00"),
        (66, 18, 28, 28, b"\x00\xff\x00"),
        (114, 18, 28, 28, b"\x00\x00\xff"),
    ]
    for x, y, w, h, expected in fields:
        for row in range(top + y, top + y + h):
            start = (row * width + left + x) * 3
            if rgb[start:start + w * 3] != expected * w:
                raise AssertionError(f"PID4 framebuffer disagrees with panel field at ({x},{y})")


ACTION = "IndianOS user: desktop Slint action committed: "


def fresh_action(session, since: int, active: bool) -> None:
    expected = ACTION + ("active" if active else "idle")
    session.until(expected, 30, since=since)
    end = session.output.index(expected.encode(), since) + len(expected)
    session.until("\n", 10, since=end)
    lines = bytes(session.output[since:]).replace(b"\r", b"").splitlines()
    if [line for line in lines if line.startswith(ACTION.encode())] != [expected.encode()]:
        raise AssertionError("exactly one Slint action must commit")
    verify_frame_publication(bytes(session.output), since)


def exercise_input(session, folder: Path, frame: tuple[int, int, bytes]) -> dict[str, str]:
    width, height, _ = frame
    position = (width // 2, height // 2)
    hit = (78, 143)  # Existing Files client origin + (24,24) in the action tile.
    park = (width - 100, 240)
    outside = (154, 151)  # Different Slint rectangle, not the action.
    hashes: dict[str, str] = {}

    def capture(name: str, active: bool) -> None:
        path = folder / f"slint-{name}.ppm"
        verify_panel(session.shot(path), active=active)
        hashes[path.name] = hashlib.sha256(path.read_bytes()).hexdigest()

    for index in range(3):
        before = len(session.output)
        session.hmp("sendkey ret 80")
        fresh_action(session, before, True)
        capture(f"keyboard-{index}", True)
        move_pointer(session, position, hit)
        pointer_button(session, hit, 1)
        before = len(session.output)
        pointer_button(session, hit, 0)
        fresh_action(session, before, False)
        move_pointer(session, hit, park)
        position = park
        capture(f"pointer-{index}", False)

    before = len(session.output)
    move_pointer(session, position, hit)
    pointer_button(session, hit, 1)
    move_pointer(session, hit, outside, 1)
    move_pointer(session, outside, hit, 1)
    pointer_button(session, hit, 0)
    move_pointer(session, hit, park)
    capture("canceled-gesture", False)
    if ACTION.encode() in session.output[before:]:
        raise AssertionError("leaving the target did not cancel the held gesture")

    before = len(session.output)
    move_pointer(session, park, outside)
    pointer_button(session, outside, 1)
    pointer_button(session, outside, 0)
    move_pointer(session, outside, park)
    capture("outside-gesture", False)
    if ACTION.encode() in session.output[before:]:
        raise AssertionError("an out-of-target gesture activated the Slint panel")
    before = len(session.output)
    move_pointer(session, park, hit)
    pointer_button(session, hit, 1)
    key_start = len(session.output)
    session.hmp("sendkey 2 80")
    session.until("R031.1 user switched to Terminal app", 20, since=key_start)
    pointer_button(session, hit, 0)
    key_start = len(session.output)
    session.hmp("sendkey 1 80")
    session.until("R031.1 user switched to Files app", 20, since=key_start)
    session.until("IndianOS user: desktop PID4 full frame published", 30, since=key_start)
    move_pointer(session, hit, park)
    capture("focus-loss", False)
    if ACTION.encode() in session.output[before:]:
        raise AssertionError("focus loss released an armed Slint gesture")
    return hashes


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
    for path in (frame_path, receipt, *folder.glob("slint-keyboard-*.ppm"),
                 *folder.glob("slint-pointer-*.ppm"), folder / "slint-canceled-gesture.ppm",
                 folder / "slint-outside-gesture.ppm", folder / "slint-focus-loss.ppm"):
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
        captures = exercise_input(session, folder, frame)
    finally:
        close(process, sock, session, folder / "slint-panel.serial.log")
    receipt.write_text(json.dumps({
        "revision": args.revision, "slot": {"pid": 2, "window": 1, "compositor_pid": 4},
        "framebuffer_sha256": hashlib.sha256(frame_path.read_bytes()).hexdigest(),
        "framebuffer_size": frame[:2],
        "interaction_frame_sha256": captures,
    }, indent=2) + "\n")
    print(f"Verified Slint guest pixels through PID4 at {args.revision}")


if __name__ == "__main__":
    main()
