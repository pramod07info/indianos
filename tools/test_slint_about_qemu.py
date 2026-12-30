#!/usr/bin/env python3
"""Verify the opt-in PID4 Settings cards with normal Files and Terminal in a guest."""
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
from test_m1_terminal_persistence_qemu import ACK, COMMITTED, PERSISTED, SHUTDOWN, acknowledged_key
from test_normal_desktop_qemu import (
    COMPOSITOR, READY, STOPPED, capture_boot_failure, close,
    end_session_with_confirmation, move_pointer, spawn, verify_boot_stack, verify_text_pixels,
    transient_service_boot, verify_transient_restart, pointer_button, verify_pointer_ack, verify_frame_publication, NAMED_COMMIT,
)
from test_r029_desktop_qemu import color_at

HEAP_EVENT = rb"desktop PID4 Slint (About|Shortcuts|Display) +(open|closed|fallback) +heap=0x([0-9a-f]{4}) peak=0x([0-9a-f]{4})"
# Separate from ordinary card-frame peak telemetry so deliberate
# allocator stress is not misreported as ordinary working-set usage.
PRESSURE_PREFIX = b"desktop PID4 allocator pressure"
PRESSURE_EVENT = rb"IndianOS user: " + PRESSURE_PREFIX + rb" used=0x([0-9a-f]{4}) reclaimed=0x([0-9a-f]{4}) ordinary=0x([0-9a-f]{4}) pressure=0x([0-9a-f]{4})"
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


def verify_shortcuts_card(frame: tuple[int, int, bytes]) -> None:
    verify_text_pixels(frame, "settings-title", "SHORTCUTS")
    for name, label in (("tab", "TAB NEXT"), ("enter", "ENTER GO"), ("exit", "A CLOSE")):
        verify_text_pixels(frame, "help-shortcuts-key-" + name, label)
    # Match the software renderer's channel truncation and RGB565 expansion.
    for x, rgb in ((39, (197, 230, 236)), (147, (208, 228, 248)),
                   (310, (242, 233, 207))):
        packed = tuple(channel >> loss for channel, loss in zip(rgb, (3, 2, 3)))
        expected = bytes((n << loss) | (n >> (8 - 2 * loss))
                         for n, loss in zip(packed, (3, 2, 3)))
        actual = color_at(frame, x, frame[1] - 251)
        if actual != expected:
            raise AssertionError(f"Slint Shortcuts chip at {x}: {list(actual)} != {list(expected)}")


def verify_display(frame: tuple[int, int, bytes]) -> None:
    width, height = frame[:2]
    verify_text_pixels(frame, "settings-title", "DISPLAY AND WINDOWS")
    verify_text_pixels(frame, "settings-title", f"{width} X {height}", (6, 36))
    verify_text_pixels(frame, "settings-title", "CRYSTAL LIGHT", (6, 52))
    for x, y, rgb in ((34, 4, (49, 117, 90)), (324, 4, (239, 247, 239)),
                      (324, 31, (222, 239, 231))):
        actual = color_at(frame, x, height - 254 + y)
        if actual != bytes(rgb):
            raise AssertionError(f"unexpected Slint Display pixel at {x},{y}: {list(actual)}")


FRAME_PRESENTED_LINE = b"IndianOS: G4 complete PID4 frame presented"
FRAME_PUBLISHED_LINE = b"IndianOS user: desktop PID4 full frame published"
FRAME_METRICS_LINE = rb"IndianOS user: desktop PID4 frame metrics cycles=0x([0-9a-f]{16}) calls=0x([0-9a-f]{16}) pixels=0x([0-9a-f]{16})"


def card_frame_work(data: bytes, geometry: tuple[int, int]) -> list[dict]:
    """Bind each real card transition to its own completed full-frame work."""
    width, height = geometry
    if geometry not in VIEWPORTS.values():
        raise AssertionError("unknown Settings card viewport")
    presented = False
    metrics = None
    events = []
    observations = []
    for line in data.splitlines():
        if line == FRAME_PRESENTED_LINE:
            if events:
                raise AssertionError("Settings card transition without completed publication")
            presented, metrics = True, None
        elif match := re.fullmatch(FRAME_METRICS_LINE, line):
            if events or metrics is not None:
                raise AssertionError("ambiguous Settings frame metrics")
            if not presented:
                raise AssertionError("frame metrics without a fresh presented frame")
            metrics = dict(zip(("cycles", "calls", "pixels"), (int(v, 16) for v in match.groups())))
        elif match := re.fullmatch(rb"IndianOS user: " + HEAP_EVENT, line):
            if not presented or metrics is None or events:
                raise AssertionError("card transition without its own fresh frame work")
            card, state, used, peak = match.groups()
            if (metrics["cycles"] <= 0 or metrics["calls"] < height + 5
                    or metrics["pixels"] != width * height):
                raise AssertionError("invalid full-frame Settings card work")
            events.append({"card": card.decode(), "state": state.decode(),
                           "heap_bytes": int(used, 16), "peak_bytes": int(peak, 16)})
        elif line == FRAME_PUBLISHED_LINE:
            if events:
                observations.extend({**event, **metrics} for event in events)
            presented, metrics, events = False, None, []
    if events:
        raise AssertionError("unfinished Settings card frame publication")
    return observations


def verify_pressure_receipt(data: bytes, *, required: bool = False) -> dict | None:
    """Bind one fallible pressure/reclaim proof to the first real card frame."""
    lines = data.splitlines()
    positions = [i for i, line in enumerate(lines) if PRESSURE_PREFIX in line]
    if not positions and not required:
        return None
    if len(positions) != 1:
        raise AssertionError("missing or duplicate PID4 pressure receipt")
    index = positions[0]
    match = re.fullmatch(PRESSURE_EVENT, lines[index])
    if not match:
        raise AssertionError("malformed PID4 pressure receipt")
    used, reclaimed, ordinary, pressure = (int(v, 16) for v in match.groups())
    if not 0 < used == reclaimed <= ordinary < pressure <= 32 * 1024 or pressure - ordinary < 4096:
        raise AssertionError("PID4 pressure did not reclaim the exact live occupancy")
    events = [i for i, line in enumerate(lines) if re.fullmatch(rb"IndianOS user: " + HEAP_EVENT, line)]
    if not events or index >= events[0]:
        raise AssertionError("pressure receipt was not in the first card frame")
    presented = [i for i, line in enumerate(lines[:index]) if line == FRAME_PRESENTED_LINE]
    if not presented:
        raise AssertionError("pressure receipt lacks fresh frame presentation")
    frame_start = presented[-1]
    if not any(re.fullmatch(FRAME_METRICS_LINE, line) for line in lines[frame_start+1:index]) or FRAME_PUBLISHED_LINE in lines[frame_start+1:events[0]]:
        raise AssertionError("pressure receipt is not bound to the opening frame")
    first = re.fullmatch(rb"IndianOS user: " + HEAP_EVENT, lines[events[0]])
    if first[2] != b"open" or int(first[4],16) < ordinary:
        raise AssertionError("pressure receipt is inconsistent with ordinary card heap")
    return {"used_before": used, "used_after": reclaimed,
            "ordinary_peak_before": ordinary, "pressure_peak": pressure}


def verify_recovery_pressure(output: bytes, boundary: int, *, required: bool = False) -> dict | None:
    if not 0 < boundary < len(output):
        raise AssertionError("invalid PID4 recovery fault boundary")
    before = verify_pressure_receipt(output[:boundary], required=required)
    after = verify_pressure_receipt(output[boundary:], required=required)
    if before is None and after is None:
        return None
    if before is None or after is None or before != after:
        raise AssertionError("replacement PID4 pressure evidence is absent or differs")
    return {"before": before, "after": after}


def verify_samples(data: bytes, geometry: tuple[int, int], *, require_pressure: bool = False) -> dict:
    samples = re.findall(HEAP_EVENT, data)
    cycle = lambda card: [(card, b"open"), (card, b"closed")]
    expected = (cycle(b"Display") + cycle(b"About") * OPENS + cycle(b"Shortcuts") * OPENS +
                (cycle(b"About") + cycle(b"Shortcuts") + cycle(b"Display")) * 2)
    if [(card, state) for card, state, _, _ in samples] != expected:
        raise AssertionError(f"unexpected real card entries/exits or fallback: {samples!r}")
    measurements = {int(value, 16) for _, _, value, _ in samples}
    if len(measurements) != 1 or not 0 < min(measurements) < 32 * 1024:
        raise AssertionError(f"Shared Slint heap changed or exceeded the arena: {samples!r}")
    sample = next(iter(measurements))
    peaks = {int(value, 16) for _, _, _, value in samples}
    if len(peaks) != 1 or not sample <= min(peaks) < 32 * 1024:
        raise AssertionError(f"unexpected shared Slint high-water mark: {peaks!r}")
    work = card_frame_work(data, geometry)
    if [(item["card"].encode(), item["state"].encode(),
         item["heap_bytes"], item["peak_bytes"]) for item in work] != [
            (card, state, int(value, 16), int(peak, 16)) for card, state, value, peak in samples]:
        raise AssertionError("card-frame work does not match the required heap transitions")
    opened = [item for item in work if item["state"] == "open"]
    timings = [item["cycles"] for item in opened if item["card"] == "Display"]
    if len(timings) != 3:
        raise AssertionError("missing Display frame timing")
    result = {"About": sample, "Shortcuts": sample, "Peak": next(iter(peaks)),
              "ColdFrame": timings[0], "WarmFrame": max(timings[1:]),
              "CardFrameWork": work}
    pressure = verify_pressure_receipt(data, required=require_pressure)
    if pressure is not None:
        result["Pressure"] = pressure
    return result


def open_settings_card(session, tabs: int) -> int:
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "g", "desktop Settings opened")
    for _ in range(tabs):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    return acknowledged_key(session, "ret", SELECTION)


def close_card(session, name: str) -> None:
    left = acknowledged_key(session, "a", "desktop Settings closed")
    session.until(f"desktop PID4 Slint {name} closed", 15, since=left)


ABOUT_POINTER_CAPTURES = (
    "16-about-pointer-held.ppm",
    "17-about-pointer-released.ppm",
    "18-about-pointer-back.ppm",
)
ABOUT_POINTER_SCOPE = "physical native routing on the opt-in Slint About card; no active Slint component fault"


def about_pointer_targets(geometry: tuple[int, int]) -> tuple[tuple[int, int], tuple[int, int]]:
    if geometry not in VIEWPORTS.values():
        raise AssertionError("unknown About pointer viewport")
    height=geometry[1]
    # Blank card body, and the far right of Back (away from its text).
    return (300,height-180),(300,height-56)


def verify_about_pointer_journey(data: bytes, geometry: tuple[int,int]) -> dict:
    """Replay exact physical acknowledgments and the first card's close order."""
    body,back=about_pointer_targets(geometry)
    events=list(re.finditer(rb"^IndianOS user: "+HEAP_EVENT+rb"\r?$",data,re.M))
    about=[m for m in events if m[1]==b"About"]
    if len(about)<3 or [m[2] for m in about[:3]]!=[b"open",b"closed",b"open"]:
        raise AssertionError("missing ordered About card visits")
    opening,closing,next_open=about[:3]
    if not opening.end()<closing.start()<next_open.start():
        raise AssertionError("invalid About pointer bounds")
    # Only the first card is used: the held press and release must be
    # acknowledged before it closes; the fresh press closes it once,
    # then the release is consumed by Settings, not the Terminal.
    expected=((body,1,opening.end(),closing.start()),(back,1,opening.end(),closing.start()),
              (back,0,opening.end(),closing.start()),(back,1,closing.end(),next_open.start()),
              (back,0,closing.end(),next_open.start()))
    previous=opening.end()
    observed=[]
    for (x,y),buttons,lo,hi in expected:
        marker=(f"IndianOS user: desktop physical pointer x=0x{x:08x} "
                f"y=0x{y:08x} buttons=0x{buttons:08x}").encode()
        hits=list(re.finditer(rb"^"+re.escape(marker)+rb"\r?$",data[lo:hi],re.M))
        if len(hits)!=1 or data[lo:hi].count(marker)!=1:
            raise AssertionError("missing or duplicate About pointer state")
        begin=lo+hits[0].start();end=lo+hits[0].end()+1
        if not previous<begin or data[end-1:end]!=b"\n":
            raise AssertionError("About pointer states out of order")
        verify_pointer_ack(data[:end],previous,x,y,buttons)
        frame_start=data.rfind(FRAME_PRESENTED_LINE,previous,begin)
        if frame_start<previous:
            raise AssertionError("About pointer state lacks fresh frame work")
        verify_frame_publication(data[:begin],frame_start,geometry)
        if len(observed)==3:
            # The fresh press must be the same completed frame as the
            # Slint close, not an unrelated prior keyboard close.
            if not frame_start<closing.start()<begin:
                raise AssertionError("fresh pointer press did not publish the About close")
        observed.append({"x":x,"y":y,"buttons":buttons})
        previous=end
    if any(mark.encode() in data[opening.end():previous] for mark in
           (ACK,COMMITTED,PERSISTED,NAMED_COMMIT,SHUTDOWN)):
        raise AssertionError("About pointer input reached an unrelated client")
    return {"scope":ABOUT_POINTER_SCOPE,"states":observed}


def exercise_about_pointer(session,folder:Path,geometry:tuple[int,int],park:tuple[int,int])->None:
    """Hold in inert card area, drag onto Back, release, then click afresh."""
    body,back=about_pointer_targets(geometry)
    since=len(session.output)
    move_pointer(session,park,body)
    pointer_button(session,body,1)
    move_pointer(session,body,back,1)
    verify_card(picture(session,folder,ABOUT_POINTER_CAPTURES[0]))
    pointer_button(session,back,0)
    verify_card(picture(session,folder,ABOUT_POINTER_CAPTURES[1]))
    if b"desktop PID4 Slint About closed" in session.output[since:]:
        raise AssertionError("held pointer or release prematurely closed About")
    fresh=len(session.output)
    pointer_button(session,back,1)
    session.until("desktop PID4 Slint About closed",15,since=fresh)
    pointer_button(session,back,0)
    verify_text_pixels(picture(session,folder,ABOUT_POINTER_CAPTURES[2]),"settings-title","SETTINGS")
    verify_read_only_input(session,since)
    move_pointer(session,back,park)


def run(args: argparse.Namespace, disk: Path) -> dict:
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
        # The real cursor starts in the middle of the screen. On compact
        # desktops it would cover the rightmost hint, not a missing glyph.
        width, height = before[:2]
        move_pointer(session, (width // 2, height // 2), (width - 36, 52))
        verify_text_pixels(before, "files-note", "HELLO INDIANOS", require_clear_files_canvas=True)
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        since = len(session.output)
        entered = open_settings_card(session, 2)
        session.until("desktop PID4 Slint Display open", 15, since=entered)
        verify_display(picture(session, folder, "12-slint-display-cold.ppm"))
        # Wrap to the last enabled option (Back). Tile Windows is disabled
        # at the compact viewport, so a fixed forward count is not portable.
        acknowledged_key(session, "up", FOCUS_MOVED)
        left = acknowledged_key(session, "ret", SELECTION)
        session.until("desktop PID4 Slint Display closed", 15, since=left)
        verify_text_pixels(picture(session, folder, "13-display-back-to-settings.ppm"),
                           "settings-title", "SETTINGS")
        acknowledged_key(session, "a", "desktop Settings closed")
        acknowledged_key(session, "a", "R031.1 application launcher OPEN")
        acknowledged_key(session, "g", "desktop Settings opened")
        for _ in range(6):
            acknowledged_key(session, "tab", FOCUS_MOVED)
        for attempt in range(OPENS):
            entered = acknowledged_key(session, "ret", SELECTION)
            session.until("desktop PID4 Slint About open", 15, since=entered)
            if attempt in (0, OPENS - 1):
                verify_card(picture(session, folder, "02-slint-about.ppm" if attempt == 0
                                    else "03-slint-about-reopened.ppm"))
            if attempt == 0:
                exercise_about_pointer(session,folder,VIEWPORTS[args.viewport],(width-36,52))
            else:
                for _ in range(3):
                    acknowledged_key(session, "tab", FOCUS_MOVED)
                left = acknowledged_key(session, "ret", SELECTION)
                session.until("desktop PID4 Slint About closed", 15, since=left)
            # About's native return-focus rules let Enter reopen the same row.
        acknowledged_key(session, "a", "desktop Settings closed")
        for attempt in range(OPENS - 1):
            entered = open_settings_card(session, 3)
            session.until("desktop PID4 Slint Shortcuts open", 15, since=entered)
            if attempt == 0:
                verify_shortcuts_card(picture(session, folder, "06-slint-shortcuts.ppm"))
                for _ in range(2):
                    acknowledged_key(session, "tab", FOCUS_MOVED)
                left = acknowledged_key(session, "ret", SELECTION)
                session.until("desktop PID4 Slint Shortcuts closed", 15, since=left)
                practice = picture(session, folder, "07-native-input-practice.ppm")
                verify_text_pixels(practice, "settings-title", "INPUT PRACTICE")
                acknowledged_key(session, "up", FOCUS_MOVED)
                returned = acknowledged_key(session, "ret", SELECTION)
                session.until("desktop PID4 Slint Shortcuts open", 15, since=returned)
                verify_shortcuts_card(picture(session, folder, "08-slint-shortcuts-returned.ppm"))
            close_card(session, "Shortcuts")
        for index in range(2):
            entered = open_settings_card(session, 6)
            session.until("desktop PID4 Slint About open", 15, since=entered)
            verify_card(picture(session, folder, f"09-switch-{index}-about.ppm"))
            close_card(session, "About")
            entered = open_settings_card(session, 3)
            session.until("desktop PID4 Slint Shortcuts open", 15, since=entered)
            verify_shortcuts_card(picture(session, folder, f"10-switch-{index}-shortcuts.ppm"))
            close_card(session, "Shortcuts")
            entered = open_settings_card(session, 2)
            session.until("desktop PID4 Slint Display open", 15, since=entered)
            verify_display(picture(session, folder, f"14-display-reopened-{index}.ppm"))
            close_card(session, "Display")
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
        open_settings_card(session, 3)
        fallback = picture(session, folder, "11-native-shortcuts-high-contrast.ppm")
        verify_text_pixels(fallback, "settings-about-contrast-title", "SHORTCUTS")
        verify_text_pixels(fallback, "settings-shortcuts-contrast-hint", "A CLOSES THIS PANEL")
        if color_at(fallback, 324, fallback[1] - 251) != bytes((10, 12, 18)):
            raise AssertionError("High Contrast did not retain the native Shortcuts body")
        acknowledged_key(session, "a", "desktop Settings closed")
        open_settings_card(session, 2)
        fallback = picture(session, folder, "15-native-display-high-contrast.ppm")
        verify_text_pixels(fallback, "settings-about-contrast-title", "DISPLAY AND WINDOWS")
        if color_at(fallback, 324, fallback[1] - 250) != bytes((10, 12, 18)):
            raise AssertionError("High Contrast did not retain the native Display body")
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
        # At 640×480, the focused Terminal overlaps the right edge of the Files\n        # text field. Bring Files to front before demanding an unobstructed row.
        acknowledged_key(session, "1", "R031.1 user switched to Files app")
        files = picture(session, folder, "06-native-files-restored.ppm")
        verify_text_pixels(files, "desktop-active-app", "FILES ACTIVE")
        verify_text_pixels(files, "files-note", "HELLO INDIANOS", require_clear_files_canvas=True)
        verify_read_only_input(session, since)
        used = verify_samples(bytes(session.output), VIEWPORTS[args.viewport], require_pressure=True)
        used["AboutPointer"]=verify_about_pointer_journey(bytes(session.output),VIEWPORTS[args.viewport])
        shutdown = end_session_with_confirmation(session)
        session.until(STOPPED, 30, since=shutdown)
        return used
    except Exception as error:
        capture_boot_failure(session, folder, "slint-about", error)
        raise
    finally:
        close(process, sock, session, folder / "slint-about.serial.log")


def observe_recovery_card(session, folder: Path, size: tuple[int, int], phase: str) -> None:
    """Exercise the same real opt-in card on each incarnation of PID4."""
    width, height = size
    center = width // 2, height // 2
    park = width - 36, 52
    move_pointer(session, center, park)
    since = len(session.output)
    entered = open_settings_card(session, 6)
    session.until("desktop PID4 Slint About open", 15, since=entered)
    card = picture(session, folder, f"slint-about-{phase}-replacement.ppm")
    if card[:2] != size:
        raise AssertionError("viewport changed across the Slint recovery card")
    verify_card(card)
    close_card(session, "About")
    verify_read_only_input(session, since)
    files = picture(session, folder, f"native-files-{phase}-replacement.ppm")
    verify_text_pixels(files, "desktop-active-app", "FILES ACTIVE")
    verify_text_pixels(files, "files-note", "HELLO INDIANOS")
    move_pointer(session, park, center)


def verify_recovery_card_events(output: bytes, boundary: int) -> None:
    """Require separate genuine Slint entry/exit before and after PID4 fault."""
    if not 0 < boundary < len(output):
        raise AssertionError("invalid Slint recovery fault boundary")
    expected = [(b"About", b"open"), (b"About", b"closed")]
    measurements = []
    for section in (output[:boundary], output[boundary:]):
        events = []
        for line in section.replace(b"\r", b"").splitlines():
            if b"desktop PID4 Slint " not in line:
                continue
            match = re.fullmatch(rb"IndianOS user: " + HEAP_EVENT, line)
            if not match:
                raise AssertionError("invalid Slint recovery telemetry line")
            events.append(match.groups())
        if [(card, state) for card, state, _, _ in events] != expected:
            raise AssertionError("Slint recovery requires one fresh About open/close on each incarnation")
        retained = {int(value,16) for _,_,value,_ in events}
        peaks = {int(value,16) for _,_,_,value in events}
        if len(retained)!=1 or len(peaks)!=1 or not 0 < min(retained) <= min(peaks) < 32*1024:
            raise AssertionError("Slint recovery card heap is not bounded and stable")
        measurements.append((min(retained),min(peaks)))
    if measurements[0] != measurements[1]:
        raise AssertionError("replacement Slint heap differs from the same initial card cycle")
    # The second open must follow the independently verified replacement receipt.
    tail=output[boundary:]
    ready=b"IndianOS: G4 compositor-only replacement ready"
    if tail.count(ready)!=1 or tail.find(b"desktop PID4 Slint About open") < tail.find(ready):
        raise AssertionError("About opened before compositor replacement readiness")


def recovery_card_frame_work(output: bytes, boundary: int, geometry: tuple[int, int]) -> dict:
    """Bind open/close to distinct full frames on each PID4 incarnation."""
    verify_recovery_card_events(output, boundary)
    result = {}
    for name, section in (("before", output[:boundary]), ("after", output[boundary:])):
        samples = card_frame_work(section, geometry)
        if [(row["card"], row["state"]) for row in samples] != [("About", "open"), ("About", "closed")]:
            raise AssertionError("missing independent recovery frame publication")
        result[name] = samples
    return result


def run_recovery(args: argparse.Namespace, disk: Path) -> tuple[dict[str, str], dict, dict[str, str], dict]:
    """Use the existing real G4 fault/identity/shutdown harness on the Slint ISO.

    This is a separate disposable writable recovery fixture, not the healthy
    read-only card journey. The fault is injected after closing About, so the
    evidence establishes an opt-in PID4 recovery and re-open, not interruption
    of an active Slint gesture or Slint allocation failure.
    """
    folder = args.artifact_dir / "pid4-recovery"
    folder.mkdir()
    transient_service_boot(args.qemu, args.iso, args.ovmf, disk, folder,
                           "xorriso", card_observer=observe_recovery_card)
    serial = (folder / "transient-compositor.serial.log").read_bytes()
    debugger = (folder / "transient-compositor-debugger.log").read_text()
    boundaries = re.findall(r"^G4 fault serial boundary: ([1-9][0-9]*)$", debugger, re.MULTILINE)
    if len(boundaries) != 1:
        raise AssertionError("missing unique Slint recovery boundary")
    boundary = int(boundaries[0])
    verify_transient_restart(serial, boundary)
    work = recovery_card_frame_work(serial, boundary, VIEWPORTS[args.viewport])
    pressure = verify_recovery_pressure(serial, boundary, required=True)
    source_folder = folder / "transient-compositor-sources"
    sources = {str((source_folder / name).relative_to(args.artifact_dir)): sha256(source_folder / name)
               for name in ("kernel.elf", "initramfs.img", "compositor.elf")}
    return ({str(item.relative_to(args.artifact_dir)): sha256(item)
             for item in sorted(folder.iterdir()) if item.is_file() and item.suffix in (".ppm", ".log")}, work, sources, pressure)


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
        recovery_disk = Path(tmp) / "recovery.raw"
        shutil.copyfile(args.disk, recovery_disk)
        recovery, recovery_work, recovery_sources, recovery_pressure = run_recovery(args, recovery_disk)
        if sha256(args.disk) != golden:
            raise AssertionError("PID4 recovery modified the source fixture")
    artifacts = {item.name: sha256(item) for item in sorted(args.artifact_dir.iterdir())
                 if item.name.endswith((".ppm", ".log"))}
    (args.artifact_dir / "receipt.json").write_text(json.dumps({
        "revision": args.revision, "viewport": args.viewport, "iso_sha256": sha256(args.iso),
        "disk_sha256": golden,  "open_close_cycles": OPENS, "retained_heap_bytes": used["About"],
        "shortcuts_open_close_cycles": OPENS, "card_round_trips": 2,
        "shortcuts_retained_heap_bytes": used["Shortcuts"],
        "slint_peak_heap_bytes": used["Peak"], "pid4_heap_pressure": used["Pressure"], "display_open_close_cycles": 3,
        "cold_display_frame_cycles": used["ColdFrame"], "max_warm_display_frame_cycles": used["WarmFrame"],
        "settings_card_frame_work": used["CardFrameWork"], "about_pointer_journey": used["AboutPointer"],
        "settings_card_frame_scope": "guest whole-frame counter; includes rendering and upload, not isolated Slint time or physical latency",
        "evidence_sha256": artifacts,
        "pid4_recovery_evidence_sha256": recovery,
        "pid4_recovery_scope": "opt-in PID4 replacement and About reopen; no active Slint gesture fault",
        "pid4_recovery_frame_work": recovery_work,
        "pid4_recovery_heap_pressure": recovery_pressure,
        "pid4_recovery_source_sha256": recovery_sources,
    }, indent=2) + "\n")


if __name__ == "__main__":
    main()
