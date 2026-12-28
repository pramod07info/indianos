#!/usr/bin/env python3
"""Boot the explicit Slint fixture and verify guest framebuffer pixels."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import time
from pathlib import Path

from test_normal_desktop_qemu import (
    ACK, COMPOSITOR, FRAME_PRESENTED, READY, acknowledged_key, close,
    frame_region, move_pointer, physical_focus, pointer_button, spawn,
    text_field_bounds, type_named_command, verify_frame_publication, verify_text_pixels,
)

PROBE = "IndianOS user: Slint probe: PID2 committed native pixels to window 1"
HEAP_RECOVERY = b"IndianOS user: Slint probe: PID2 bounded heap exhausted and recovered"


def verify_heap_recovery(complete_lines: list[bytes], *, timed: bool) -> None:
    """Require a fresh exact pressure receipt before the readiness receipt."""
    if timed:
        if (complete_lines.count(HEAP_RECOVERY) != 1 or
                complete_lines.count(PROBE.encode()) != 1 or
                complete_lines.index(HEAP_RECOVERY) >= complete_lines.index(PROBE.encode())):
            raise AssertionError("missing bounded guest heap pressure and recovery before interactions")
    elif HEAP_RECOVERY in complete_lines:
        raise AssertionError("heap pressure unexpectedly ran outside the timed lab")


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


REJECTED_UPDATE = b"IndianOS user: desktop Slint rejected update retained accepted surface"


def verify_rejected_surface(before: tuple[int, int, bytes], after: tuple[int, int, bytes]) -> None:
    if before[:2] != after[:2]:
        raise AssertionError("rejected update changed the viewport")
    # Entire 160x64 Slint client, not a color sample or changed-frame test.
    bounds = (54, 119, 54 + 160, 119 + 64)
    if frame_region(before, bounds) != frame_region(after, bounds):
        raise AssertionError("rejected partial Slint update changed accepted client pixels")


def exercise_rejected_surface(session, folder: Path, before: tuple[int, int, bytes]) -> str:
    boundary = len(session.output)
    session.hmp("sendkey x 80")
    session.until(REJECTED_UPDATE.decode(), 30, since=boundary)
    end = session.output.index(REJECTED_UPDATE, boundary) + len(REJECTED_UPDATE)
    session.until("\n", 10, since=end)
    lines = bytes(session.output[boundary:]).replace(b"\r", b"").splitlines()
    if lines.count(REJECTED_UPDATE) != 1:
        raise AssertionError("expected exactly one fresh rejected-update receipt")
    verify_frame_publication(bytes(session.output), boundary)
    path = folder / "slint-rejected-update.ppm"
    after = session.shot(path)
    verify_rejected_surface(before, after)
    verify_panel(after)
    return hashlib.sha256(path.read_bytes()).hexdigest()


ACTION = "IndianOS user: desktop Slint action committed: "


def fresh_action(session, since: int, active: bool) -> list[dict[str, int]]:
    expected = ACTION + ("active" if active else "idle")
    session.until(expected, 30, since=since)
    end = session.output.index(expected.encode(), since) + len(expected)
    session.until("\n", 10, since=end)
    lines = bytes(session.output[since:]).replace(b"\r", b"").splitlines()
    if [line for line in lines if line.startswith(ACTION.encode())] != [expected.encode()]:
        raise AssertionError("exactly one Slint action must commit")
    return verify_frame_publication(bytes(session.output), since)


def interaction_sample(name: str, started: int, published: int, captured: int,
                       metrics: list[dict[str, int]], digest: str,
                       geometry: tuple[int, int]) -> dict:
    """Retain observations, not a guest latency claim or timing threshold."""
    if not re.fullmatch(r"(keyboard|pointer)-[0-2]", name):
        raise AssertionError("unknown measured physical action")
    if not 0 <= started < published <= captured:
        raise AssertionError("invalid monotonic action observation")
    if not re.fullmatch(r"[0-9a-f]{64}", digest):
        raise AssertionError("missing exact validated frame digest")
    width, height = geometry
    if not metrics or any(record["pixels"] != width * height for record in metrics):
        raise AssertionError("frame work does not cover the captured viewport")
    return {"action": name, "frame_sha256": digest,
            "dispatch_to_verified_publication_ns": published - started,
            "dispatch_to_verified_capture_ns": captured - started,
            "parking_before_capture": name.startswith("pointer-"),
            "pid4_frame_work": metrics}


def interaction_observations(samples: list[dict], hashes: dict[str, str]) -> dict:
    expected = [f"{kind}-{index}" for index in range(3) for kind in ("keyboard", "pointer")]
    if [sample["action"] for sample in samples] != expected:
        raise AssertionError("missing, duplicate or out-of-order performance observations")
    if any(sample["frame_sha256"] != hashes.get(f"slint-{sample['action']}.ppm")
           for sample in samples):
        raise AssertionError("performance observation is not tied to its validated capture")
    return {"clock": "host-monotonic-ns",
            "scope": "QEMU monitor dispatch through observed guest publication and validated capture",
            "samples": samples}


def panel_parking_point(width: int, height: int) -> tuple[int, int]:
    """Park outside the full 160x64 oracle, near the client not the far edge."""
    # Client [54,214) x [119,183). A 26px horizontal and 35px vertical
    # margin clears the default lab cursor and all fixed panel probes.
    point = (240, 218)
    if not (width >= 640 and height >= 480):
        raise AssertionError("Slint pointer parking requires the supported viewport")
    return point


def exercise_input(session, folder: Path, frame: tuple[int, int, bytes]) -> tuple[dict[str, str], dict]:
    width, height, _ = frame
    position = (width // 2, height // 2)
    hit = (78, 143)  # Existing Files client origin + (24,24) in the action tile.
    park = panel_parking_point(width, height)
    outside = (154, 151)  # Different Slint rectangle, not the action.
    hashes: dict[str, str] = {}

    samples: list[dict] = []

    def capture(name: str, active: bool) -> int:
        path = folder / f"slint-{name}.ppm"
        verify_panel(session.shot(path), active=active)
        captured = time.monotonic_ns()
        hashes[path.name] = hashlib.sha256(path.read_bytes()).hexdigest()
        return captured

    for index in range(3):
        before = len(session.output)
        started = time.monotonic_ns()
        session.hmp("sendkey ret 80")
        metrics = fresh_action(session, before, True)
        published = time.monotonic_ns()
        name = f"keyboard-{index}"
        captured = capture(name, True)
        samples.append(interaction_sample(name, started, published, captured, metrics,
                                          hashes[f"slint-{name}.ppm"], (width, height)))
        move_pointer(session, position, hit)
        pointer_button(session, hit, 1)
        before = len(session.output)
        started = time.monotonic_ns()
        pointer_button(session, hit, 0)
        metrics = fresh_action(session, before, False)
        published = time.monotonic_ns()
        move_pointer(session, hit, park)
        position = park
        name = f"pointer-{index}"
        captured = capture(name, False)
        samples.append(interaction_sample(name, started, published, captured, metrics,
                                          hashes[f"slint-{name}.ppm"], (width, height)))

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
    observations = interaction_observations(samples, hashes)
    observations["pointer_parking_target"] = list(park)
    return hashes, observations


def verify_terminal_isolation(before: tuple[int, int, bytes], after: tuple[int, int, bytes],
                              bounds: tuple[int, int, int, int], output: bytes) -> None:
    if frame_region(before, bounds) != frame_region(after, bounds):
        raise AssertionError("Slint actions changed the unrelated unsent Terminal draft")
    if ACK.encode() in output:
        raise AssertionError("a Slint physical input leaked into the Terminal editor")


def exercise_busy_terminal_isolation(session, folder: Path, frame: tuple[int, int, bytes]) -> dict[str, str]:
    """Keep a real unsent PID3 draft live during two physical Slint actions."""
    width, height = frame[:2]
    park = panel_parking_point(width, height)  # exercise_input leaves the pointer here.
    files_dock, terminal_dock = (167, height - 25), (315, height - 25)
    hit = (78, 143)
    hashes: dict[str, str] = {}

    def capture(name: str) -> tuple[int, int, bytes]:
        path = folder / f"slint-isolation-{name}.ppm"
        picture = session.shot(path)
        hashes[path.name] = hashlib.sha256(path.read_bytes()).hexdigest()
        return picture

    physical_focus(session, park, terminal_dock, "Terminal")
    acknowledged_key(session, "ret")
    type_named_command(session, "cat a")
    before = capture("draft-before")
    verify_text_pixels(before, "terminal", "CAT A", (24, 0))
    x, y, count = text_field_bounds(before, "terminal")
    bounds = (x, y, x + count, y + 14)

    # The Terminal editor remains busy, but the native compositor transfers
    # input ownership to the PID2 probe. No Enter may execute PID3's draft.
    boundary = len(session.output)
    physical_focus(session, terminal_dock, files_dock, "Files")
    start = len(session.output)
    session.hmp("sendkey ret 80")
    fresh_action(session, start, True)
    verify_panel(capture("keyboard-in-files"), active=True)

    move_pointer(session, files_dock, hit)
    pointer_button(session, hit, 1)
    start = len(session.output)
    pointer_button(session, hit, 0)
    fresh_action(session, start, False)
    move_pointer(session, hit, park)
    verify_panel(capture("pointer-in-files"), active=False)

    physical_focus(session, park, terminal_dock, "Terminal")
    after = capture("draft-restored")
    verify_text_pixels(after, "terminal", "CAT A", (24, 0))
    verify_terminal_isolation(before, after, bounds, bytes(session.output[boundary:]))

    # Cancel, never submit the scratch draft. Return to the actual probe for
    # the unchanged timer or clean-shutdown part of this guest journey.
    acknowledged_key(session, "tab")
    acknowledged_key(session, "1", "R031.1 user switched to Files app")
    move_pointer(session, terminal_dock, park)
    verify_panel(capture("files-restored"))
    return hashes


TIMER_TICK = re.compile(rb"IndianOS user: desktop Slint clock tick=0x([0-9a-f]{16})")
TIMER_CALLBACK = b"IndianOS user: Slint native timer callback fired"


def timer_phase(session, folder: Path, name: str, rgb: bytes, since: int,
                marker: str) -> tuple[int, str]:
    target = ("IndianOS user: desktop Slint timer " + marker).encode()
    session.until(target.decode(), 50, since=since)
    end = session.output.index(target, since) + len(target)
    session.until("\n", 10, since=end)
    lines = bytes(session.output[since:]).replace(b"\r", b"").splitlines()
    i = lines.index(target)
    tick = TIMER_TICK.fullmatch(lines[i - 1]) if i else None
    if not tick or lines.count(target) != 1:
        raise AssertionError("missing exact, fresh guest clock receipt")
    verify_frame_publication(bytes(session.output), since)
    path = folder / f"slint-timer-{name}.ppm"
    width, _, pixels = session.shot(path)
    for y in range(169, 173):
        i = (y * width + 164) * 3
        if pixels[i:i + 30 * 3] != rgb * 30:
            raise AssertionError(f"timer frame {name} has the wrong status color")
    return int(tick[1], 16), hashlib.sha256(path.read_bytes()).hexdigest()


def exercise_timer(session, folder: Path) -> dict:
    session.until("IndianOS: Slint opt-in nonpreemptive 100 Hz clock armed", 10)
    session.until("IndianOS user: desktop compositor denied Slint clock capability", 10)
    boundary = len(session.output)
    hashes = {}

    def phase(name: str, rgb: bytes, marker: str, key: bool) -> int:
        start = len(session.output)
        if key:
            session.hmp("sendkey t 80")
        tick, digest = timer_phase(session, folder, name, rgb, start, marker)
        hashes[f"slint-timer-{name}.ppm"] = digest
        return tick

    armed = phase("armed", b"\xff\x00\xff", "armed", True)
    fired = phase("complete", b"\xff\xff\xff", "completed", False)
    if fired - armed < 250:
        raise AssertionError("Slint timer completed before the authenticated interval")
    phase("rearmed", b"\xff\x00\xff", "armed", True)
    session.drain_serial(0.15)
    phase("cancel", b"\x00\xff\xff", "canceled", True)
    session.drain_serial(0.15)
    rearmed = phase("after-cancel-armed", b"\xff\x00\xff", "armed", True)
    restarted = phase("after-cancel-complete", b"\xff\xff\xff", "completed", False)
    if restarted - rearmed < 250:
        raise AssertionError("canceled deadline affected a later timer")
    commits = bytes(session.output[boundary:]).replace(b"\r", b"").splitlines()
    if commits.count(TIMER_CALLBACK) != 2:
        raise AssertionError("timer callback duplicated or fired after cancellation")
    shutdown = len(session.output)
    session.hmp("sendkey q 80")
    session.until("IndianOS: Slint opt-in clock stopped", 60, since=shutdown)
    session.until("IndianOS normal desktop: services stopped and resources reclaimed", 45, since=shutdown)
    return {"clock": "guest-irq-100hz", "elapsed_ticks": [fired - armed, restarted - rearmed],
            "frame_sha256": hashes, "callbacks": 2, "clock_stopped": True}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("iso", "disk", "ovmf", "artifact-dir"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--revision", required=True)
    parser.add_argument("--timed", action="store_true")
    args = parser.parse_args()
    folder = args.artifact_dir.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    frame_path = folder / "slint-panel.ppm"
    receipt = folder / "receipt.json"
    # A failed rerun must not leave a previous success or screenshot behind.
    for path in (frame_path, receipt, folder / "slint-rejected-update.ppm", *folder.glob("slint-keyboard-*.ppm"),
                 *folder.glob("slint-pointer-*.ppm"), folder / "slint-canceled-gesture.ppm",
                 folder / "slint-outside-gesture.ppm", folder / "slint-focus-loss.ppm",
                 *folder.glob("slint-isolation-*.ppm"), *folder.glob("slint-timer-*.ppm")):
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
        verify_heap_recovery(complete_lines, timed=args.timed)
        rejected_update = exercise_rejected_surface(session, folder, frame) if args.timed else None
        captures, performance = exercise_input(session, folder, frame)
        isolation = exercise_busy_terminal_isolation(session, folder, frame)
        timing = exercise_timer(session, folder) if args.timed else None
    finally:
        close(process, sock, session, folder / "slint-panel.serial.log")
    receipt.write_text(json.dumps({
        "revision": args.revision, "slot": {"pid": 2, "window": 1, "compositor_pid": 4},
        "framebuffer_sha256": hashlib.sha256(frame_path.read_bytes()).hexdigest(),
        "framebuffer_size": frame[:2],
        "interaction_frame_sha256": captures,
        "interaction_performance": performance,
        "busy_terminal_isolation_frame_sha256": isolation,
        "rejected_update_frame_sha256": rejected_update,
        "timed_updates": timing,
        "bounded_heap_pressure_recovered": True if args.timed else None,
    }, indent=2) + "\n")
    print(f"Verified Slint guest pixels through PID4 at {args.revision}")


if __name__ == "__main__":
    main()
