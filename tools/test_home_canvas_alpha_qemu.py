#!/usr/bin/env python3
"""Exercise the Home Canvas alpha user journey in two cold QEMU boots.

Run against an exact checkout with the default desktop-image and its selected
GPT fixture. The evidence identifies the checkout and hashes the supplied
inputs; CI must build the ISO from that checkout, not reuse a prior artifact.
Only a private disk copy receives writes. This is not hardware qualification.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from test_m1_terminal_persistence_qemu import (
    ACK,
    COMMITTED,
    DISPLAYED,
    PERSISTED,
    SHUTDOWN,
    acknowledged_key,
    exact_terminal_line,
    type_command,
)
from test_normal_desktop_qemu import (
    COMPOSITOR,
    NAMED_COMMIT,
    READY,
    STOPPED,
    capture_boot_failure,
    close,
    end_session_with_confirmation,
    settled_frame,
    spawn,
    verify_boot_stack,
    verify_crystal_light,
    verify_guard,
    verify_runtime,
    verify_text_pixels,
    verify_files_browser_spacing,
)
from test_r029_desktop_qemu import QemuSession, check_two_windows, color_at, parse_ppm

FIXTURE_NOTE = "HELLO INDIANOS"
ALPHA_NOTE = "alpha note"
READBACK = "IndianOS user: R051 Terminal readback: " + ALPHA_NOTE
FILES_ACTION = "desktop Files browser action acknowledged"
FOCUS_MOVED = "desktop Apps keyboard focus advanced"
SELECTION = "desktop Apps keyboard selection acknowledged"
VIEWPORTS = {"1280x800": (1280, 800), "640x480": (640, 480)}
SCREENSHOTS = (
    "01-cold-boot.ppm",
    "02-files-reader.ppm",
    "03-settings.ppm",
    "04-note-saved.ppm",
    "05-cold-files-readback.ppm",
    "06-cold-terminal-readback.ppm",
    "07-settings-keyboard-focus.ppm",
    "08-settings-restored-focus.ppm",
    "09-layout-guide.ppm",
    "10-layout-action.ppm",
    "11-screen-check-tones.ppm",
    "12-screen-check-labels.ppm",
    "13-screen-check-focus.ppm",
)
JOURNEY = (
    "Default four-service desktop booted from explicitly selected GPT storage",
    "Files Reader opened the fixture readme and rendered exact contents",
    "Keyboard opened Settings and accessibility, verified contrast and focus, then restored Terminal without forwarding Q",
    "Native Layout Guide reported live window status, handled viewport-specific tiling, and returned to Display",
    "Screen Check rendered tone steps, theme labels and visible focus without changing settings",
    "Terminal saved the synthetic readme and Files rendered the update",
    "Desktop synchronized storage and reclaimed services before power cycle",
    "A separate QEMU process cold-booted and Files Reader rendered the saved note",
    "Terminal CAT returned the exact saved note in both serial and display",
    "Read-only second boot and shutdown did not modify selected media",
)


def sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def picture(session: QemuSession, folder: Path, name: str) -> tuple[int, int, bytes]:
    # Keep settling samples out of the six canonical files. Publish exactly
    # the pixel bytes checked by the oracle, not the potentially stale first
    # screendump requested after an input acknowledgment.
    with tempfile.TemporaryDirectory(prefix="home-canvas-frame-") as temporary:
        width, height, pixels = settled_frame(session, Path(temporary) / "sample.ppm")
    (folder / name).write_bytes(f"P6\n{width} {height}\n255\n".encode() + pixels)
    return width, height, pixels


def verify_boot_windows(frame: tuple[int, int, bytes]) -> None:
    width, height = frame[:2]
    verify_text_pixels(frame, "desktop-resolution", f"{width} X {height}")
    if (width, height) == VIEWPORTS["640x480"]:
        # At this viewport the centered sample positions used by the full
        # desktop can land in one window. Require both real client swatches
        # plus distinct chrome on the visible side of each window instead.
        for x, y, rgb in (
            (80, 85, (215, 224, 255)), (125, 245, (69, 150, 124)),
            (545, 135, (232, 237, 248)), (430, 356, (62, 88, 159)),
        ):
            if color_at(frame, x, y) != bytes(rgb):
                raise AssertionError(f"compact desktop window color mismatch at {x}, {y}")
    else:
        check_two_windows(frame)


def verify_read_only_input(session: QemuSession, since: int) -> None:
    if any(mark.encode() in session.output[since:]
           for mark in (ACK, COMMITTED, PERSISTED, NAMED_COMMIT, SHUTDOWN)):
        raise AssertionError("Files or Settings forwarded input or mutated storage")


def files_reader(session: QemuSession, folder: Path, name: str, note: str) -> None:
    acknowledged_key(session, "1", "R031.1 user switched to Files app")
    since = acknowledged_key(session, "v", "desktop Files browser opened")
    acknowledged_key(session, "o", FILES_ACTION)
    frame = picture(session, folder, name)
    for row, expected in enumerate(("READER TEXT     F FIND", "README", "> " + note)):
        verify_text_pixels(frame, f"files-browser-{row}", expected)
    acknowledged_key(session, "tab", FILES_ACTION)
    acknowledged_key(session, "v", "desktop Files browser closed")
    verify_read_only_input(session, since)


def settings(session: QemuSession, folder: Path) -> None:
    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
    since = acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "g", "desktop Settings opened")
    frame = picture(session, folder, SCREENSHOTS[2])
    verify_text_pixels(frame, "settings-title", "SETTINGS")
    session.hmp("sendkey q 80")
    session.drain_serial(0.2)
    acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    for _ in range(3):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # High Contrast
    acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Strong Focus
    focused = picture(session, folder, SCREENSHOTS[6])
    width, height = focused[:2]
    verify_text_pixels(focused, "settings-accessibility-contrast-title", "ACCESSIBILITY")
    if color_at(focused, width - 6, 4) != bytes((10, 12, 18)):
        raise AssertionError("keyboard High Contrast did not change the top bar")
    for x in (32, 200, 347):
        for dy, expected in enumerate(((10, 12, 18),) + ((247, 159, 60),) * 5
                                      + ((16, 19, 28),) * 2):
            if color_at(focused, x, height - 142 + dy) != bytes(expected):
                raise AssertionError("keyboard focus is missing from the Strong Focus row")
    # Restore the users' previous foreground window and the default colors.
    acknowledged_key(session, "ret", SELECTION)  # Strong Focus off
    acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # High Contrast off
    for _ in range(3):
        acknowledged_key(session, "tab", FOCUS_MOVED)  # Strong Focus, Flat Wallpaper, Back
    acknowledged_key(session, "ret", SELECTION)
    acknowledged_key(session, "a", "desktop Settings closed")
    restored = picture(session, folder, SCREENSHOTS[7])
    verify_text_pixels(restored, "desktop-active-app", "TERMINAL ACTIVE")
    verify_crystal_light(restored)
    verify_read_only_input(session, since)

def layout_guide(session: QemuSession, folder: Path) -> None:
    since = acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "g", "desktop Settings opened")
    for _ in range(2):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Display
    display = picture(session, folder, "layout-display-check.ppm")
    # Native theme text used to overlap the first action on this screen.
    verify_text_pixels(display, "settings-title", "DISPLAY AND WINDOWS")
    verify_text_pixels(display, "settings-title", "CRYSTAL LIGHT", (6, 52))
    (folder / "layout-display-check.ppm").unlink()

    for _ in range(2):  # Back then Guide; forward counts differ by viewport.
        acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    guide = picture(session, folder, SCREENSHOTS[8])
    verify_text_pixels(guide, "settings-title", "DESKTOP LAYOUT GUIDE")
    verify_text_pixels(guide, "settings-title", "FILES    VISIBLE", (6, 29))
    verify_text_pixels(guide, "settings-title", "TERMINAL ACTIVE", (6, 47))
    compact = guide[0] == 640
    state = "TILING NEEDS MORE SPACE" if compact else "TILING AVAILABLE"
    # Layout has a 23-character message; the title's field is 21 characters.
    verify_text_pixels(guide, "layout-guide-mode", state)
    acknowledged_key(session, "tab", FOCUS_MOVED)
    if not compact:
        acknowledged_key(session, "ret", SELECTION)
        tiled = picture(session, folder, SCREENSHOTS[9])
        verify_text_pixels(tiled, "layout-guide-mode", "WINDOWS TILED")
        acknowledged_key(session, "ret", SELECTION)  # Restore the original layout.
    else:
        compact_focus = picture(session, folder, SCREENSHOTS[9])
        verify_text_pixels(compact_focus, "layout-guide-mode", state)
        _, height = compact_focus[:2]
        if color_at(compact_focus, 32, height - 164) == color_at(guide, 32, height - 164):
            raise AssertionError("compact guide did not skip disabled Tile")
    acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Guide Back preserves return focus.
    acknowledged_key(session, "ret", SELECTION)  # The focused Guide opens again.
    after = picture(session, folder, "layout-return-check.ppm")
    verify_text_pixels(after, "settings-title", "DESKTOP LAYOUT GUIDE")
    verify_text_pixels(after, "layout-guide-mode", state)
    (folder / "layout-return-check.ppm").unlink()
    acknowledged_key(session, "a", "desktop Settings closed")
    verify_read_only_input(session, since)


def screen_check(session: QemuSession, folder: Path) -> None:
    since = acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "g", "desktop Settings opened")
    for _ in range(2):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    for _ in range(3):
        acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    tones = picture(session, folder, "11-screen-check-tones.ppm")
    verify_text_pixels(tones, "settings-title", "SCREEN CHECK")
    verify_text_pixels(tones, "settings-title", "SIX TONE STEPS", (6, 29))
    height = tones[1]
    for i, value in enumerate((0, 32, 80, 144, 208, 255)):
        if color_at(tones, 56 + 50*i, height - 220) != bytes([value]*3):
            raise AssertionError(f"screen check tone {i+1} misrendered")
    acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    labels = picture(session, folder, "12-screen-check-labels.ppm")
    verify_text_pixels(labels, "settings-title", "READ IN CURRENT THEME", (6, 29))
    verify_text_pixels(labels, "settings-title", "PANEL LABEL 012345", (17, 61))
    if color_at(labels, 44, height-220) == color_at(labels, 44, height-185):
        raise AssertionError("screen check label samples use identical fills")
    acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    focus = picture(session, folder, "13-screen-check-focus.ppm")
    verify_text_pixels(focus, "settings-title", "TAB TO CHECK FOCUS", (6, 29))
    verify_text_pixels(focus, "settings-title", "STANDARD FOCUS BAND", (6, 73))
    acknowledged_key(session, "tab", FOCUS_MOVED)
    back = picture(session, folder, "screen-check-back-temporary.ppm")
    if color_at(back, 32, height-100) == color_at(focus, 32, height-100):
        raise AssertionError("screen check Back did not receive visible focus")
    (folder / "screen-check-back-temporary.ppm").unlink()
    acknowledged_key(session, "ret", SELECTION)
    acknowledged_key(session, "ret", SELECTION)
    reopened = picture(session, folder, "screen-check-return-temporary.ppm")
    verify_text_pixels(reopened, "settings-title", "SIX TONE STEPS", (6, 29))
    (folder / "screen-check-return-temporary.ppm").unlink()
    acknowledged_key(session, "a", "desktop Settings closed")
    verify_read_only_input(session, since)


def display_tools(session: QemuSession, folder: Path) -> None:
    """Exercise the display tools and restore all optional overlays to off."""
    def frame(label: str) -> tuple[int, int, bytes]:
        path = folder / ("display-tools-" + label + "-temporary.ppm")
        result = picture(session, folder, path.name)
        path.unlink()
        return result

    since = acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "g", "desktop Settings opened")
    for _ in range(2):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Display and Windows.
    acknowledged_key(session, "up", FOCUS_MOVED)  # Back remains the reverse starting point.
    acknowledged_key(session, "down", FOCUS_MOVED)  # Display Tools.
    acknowledged_key(session, "ret", SELECTION)
    verify_text_pixels(frame("home"), "settings-title", "DISPLAY TOOLS")
    acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Workspace Grid.
    off = frame("grid-off")
    verify_text_pixels(off, "settings-title", "WORKSPACE GRID")
    for _ in range(2):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # 32-pixel spacing.
    grid = frame("grid-on")
    verify_text_pixels(grid, "settings-title", "GRID EVERY 32 PIXELS", (6, 37))
    x = grid[0] - 32
    if color_at(grid, x, 49) == color_at(off, x, 49):
        raise AssertionError("Workspace Grid did not draw the selected 32-pixel line")
    if color_at(grid, x + 1, 49) != color_at(off, x + 1, 49):
        raise AssertionError("Workspace Grid altered a pixel outside its lines")
    acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Grid off.
    acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Back to Display Tools.
    for _ in range(2):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Window Spotlight.
    off = frame("spotlight-off")
    verify_text_pixels(off, "settings-title", "WINDOW SPOTLIGHT")
    for _ in range(2):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    spot = frame("spotlight-on")
    verify_text_pixels(spot, "settings-title", "SPOTLIGHT ON", (6, 37))
    before = color_at(off, 80, 85)
    if not any(before) or color_at(spot, 80, 85) != bytes(value * 3 // 4 for value in before):
        raise AssertionError("Window Spotlight did not dim the inactive Files window")
    acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Spotlight off.
    acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Back to Display Tools.
    for _ in range(3):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Work Area Guide.
    off = frame("work-area-off")
    verify_text_pixels(off, "settings-title", "WORK AREA GUIDE")
    for _ in range(2):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    guide = frame("work-area-on")
    verify_text_pixels(guide, "settings-title", "WORK AREA GUIDE ON", (6, 37))
    x = guide[0] - 17
    if color_at(guide, x, 65) == color_at(off, x, 65):
        raise AssertionError("Work Area Guide did not mark the inner work area edge")
    if color_at(guide, x + 1, 65) != color_at(off, x + 1, 65):
        raise AssertionError("Work Area Guide changed a pixel outside the marked edge")
    acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Work Area Guide off.
    restored = frame("work-area-restored")
    if color_at(restored, x, 65) != color_at(off, x, 65):
        raise AssertionError("Work Area Guide off did not restore the workspace pixel")
    acknowledged_key(session, "up", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Back to Display Tools.
    for _ in range(4):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # Window Overlap.
    # On the native desktop the previous bounds-only status is now a live
    # arrangement map. Preserve the failed frame if any assertion fails.
    overview_path = "display-tools-window-overlap-temporary.ppm"
    overview = picture(session, folder, overview_path)
    verify_text_pixels(overview, "settings-title", "WINDOW OVERLAP")
    verify_text_pixels(overview, "settings-title", "FRONT SOLID REAR DASH", (6, 89))
    height = overview[1]
    for y in (height - 175, height - 110):
        if any(color_at(overview, x, y) != bytes((38, 53, 80)) for x in range(42, 336)):
            raise AssertionError("Window arrangement map outline is not intact")
    (folder / overview_path).unlink()
    acknowledged_key(session, "a", "desktop Settings closed")
    verify_text_pixels(frame("restored"), "desktop-active-app", "TERMINAL ACTIVE")
    verify_read_only_input(session, since)


def files_notes_high_contrast(session: QemuSession, folder: Path, note: str) -> None:
    """Read a saved fixture at the configured resolution without changing it."""
    acknowledged_key(session, "a", "R031.1 application launcher OPEN")
    acknowledged_key(session, "g", "desktop Settings opened")
    acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)
    for _ in range(3):
        acknowledged_key(session, "tab", FOCUS_MOVED)
    acknowledged_key(session, "ret", SELECTION)  # High Contrast
    acknowledged_key(session, "a", "desktop Settings closed")
    start = acknowledged_key(session, "1", "R031.1 user switched to Files app")
    acknowledged_key(session, "v", "desktop Files browser opened")
    # Save the unfiltered view, then preview it while a zero-match filter is active.
    acknowledged_key(session, "w", FILES_ACTION)
    acknowledged_key(session, "s", FILES_ACTION)
    for key in ("n", "w", "o", "r", "k", "ret", "n", "x", "tab"):
        acknowledged_key(session, key, FILES_ACTION)
    labeled = picture(session, folder, "files-saved-view-labeled.ppm")
    verify_text_pixels(labeled, "files-browser-1", "> 1 work")
    acknowledged_key(session, "tab", FILES_ACTION)
    for key in ("f", "z", "ret", "w", "p"):
        acknowledged_key(session, key, FILES_ACTION)
    view = picture(session, folder, "files-saved-view-preview.ppm")
    verify_text_pixels(view, "files-browser-0", "SAVED VIEW PREVIEW")
    verify_text_pixels(view, "files-browser-1", "SLOT 1 MATCHES 1")
    verify_text_pixels(view, "files-browser-5", "readme")
    acknowledged_key(session, "i", FILES_ACTION)
    impact = picture(session, folder, "files-saved-view-impact.ppm")
    verify_text_pixels(impact, "files-browser-0", "FILES VIEW IMPACT")
    verify_text_pixels(impact, "files-browser-1", "CURRENT MATCHES 0")
    verify_text_pixels(impact, "files-browser-2", "SAVED MATCHES 1")
    verify_text_pixels(impact, "files-browser-3", "WOULD SHOW 1")
    verify_text_pixels(impact, "files-browser-4", "WOULD HIDE 0")
    # The compact slot row also exposes the new explicit Rules action.
    verify_text_pixels(impact, "files-browser-5", "SLOT 1 work C RULES")
    for key in ("c", "ret"):
        acknowledged_key(session, key, FILES_ACTION)
    rules = picture(session, folder, "files-view-rule-differences.ppm")
    verify_text_pixels(rules, "files-browser-0", "VIEW RULE DIFFERENCES")
    verify_text_pixels(rules, "files-browser-1", "SLOT 1 work")
    verify_text_pixels(rules, "files-browser-2", "NAME FILTER DIFFERS")
    verify_text_pixels(rules, "files-browser-3", "MATCH RULE SAME")
    verify_text_pixels(rules, "files-browser-4", "EXT FILTER SAME")
    verify_text_pixels(rules, "files-browser-5", "SCOPE SORT SAME")
    for key in ("tab", "s", "down", "ret"):
        acknowledged_key(session, key, FILES_ACTION)
    shown = picture(session, folder, "files-saved-view-shown-entries.ppm")
    verify_text_pixels(shown, "files-browser-0", "WOULD SHOW ENTRIES")
    verify_text_pixels(shown, "files-browser-1", "ENTRY 1 OF 1")
    verify_text_pixels(shown, "files-browser-2", "readme")
    acknowledged_key(session, "h", FILES_ACTION)
    hidden = picture(session, folder, "files-saved-view-hidden-entries.ppm")
    verify_text_pixels(hidden, "files-browser-0", "WOULD HIDE ENTRIES")
    verify_text_pixels(hidden, "files-browser-1", "NO ENTRIES")
    for key in ("tab", "tab", "tab", "tab"):
        acknowledged_key(session, key, FILES_ACTION)
    canceled = picture(session, folder, "files-saved-view-preview-canceled.ppm")
    verify_text_pixels(canceled, "files-browser-2", "NO MATCH")
    # Save the zero-match filter to slot 2. Apply slot 1 separately, then
    # inspect slot 2 against the restored listing so Would Hide has a real row.
    for key in ("w", "down", "s", "up", "p", "ret"):
        acknowledged_key(session, key, FILES_ACTION)
    applied = picture(session, folder, "files-saved-view-preview-applied.ppm")
    verify_text_pixels(applied, "files-browser-2", "> FILE readme")
    verify_text_pixels(applied, "files-browser-5", "VIEW APPLIED")
    for key in ("w", "o", "r"):
        acknowledged_key(session, key, FILES_ACTION)
    recovery = picture(session, folder, "files-view-list-recovery.ppm")
    verify_files_browser_spacing(recovery)
    verify_text_pixels(recovery, "files-browser-0", "VIEW RECOVERY")
    verify_text_pixels(recovery, "files-browser-1", "J RETURN LAST LIST")
    acknowledged_key(session, "j", FILES_ACTION)
    previous = picture(session, folder, "files-view-list-returned.ppm")
    verify_text_pixels(previous, "files-browser-2", "NO MATCH")
    verify_text_pixels(previous, "files-browser-5", "PREVIOUS VIEW RETURNED")
    for key in ("w", "p", "ret", "w", "down", "p", "i", "h"):
        acknowledged_key(session, key, FILES_ACTION)
    populated = picture(session, folder, "files-saved-view-hidden-populated.ppm")
    verify_text_pixels(populated, "files-browser-0", "WOULD HIDE ENTRIES")
    verify_text_pixels(populated, "files-browser-2", "readme")
    verify_text_pixels(populated, "files-browser-4", "SLOT 2")
    for key in ("s", "h", "l"):
        acknowledged_key(session, key, FILES_ACTION)
    returned = picture(session, folder, "files-saved-view-direct-return.ppm")
    verify_text_pixels(returned, "files-browser-2", "> FILE readme")
    # Slot 2 still contains the zero-match filter; the active list shows README.
    for key in ("w", "s", "s"):
        acknowledged_key(session, key, FILES_ACTION)
    update = picture(session, folder, "files-view-update-confirm.ppm")
    verify_text_pixels(update, "files-browser-0", "CONFIRM VIEW UPDATE")
    verify_text_pixels(update, "files-browser-1", "SLOT 2")
    for key in ("i", "ret"):
        acknowledged_key(session, key, FILES_ACTION)
    review = picture(session, folder, "files-view-update-review.ppm")
    verify_text_pixels(review, "files-browser-0", "UPDATE RULE CHANGES")
    verify_text_pixels(review, "files-browser-2", "NAME FILTER DIFFERS")
    for key in ("tab", "tab", "p"):
        acknowledged_key(session, key, FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-update-canceled.ppm"),
                       "files-browser-1", "SLOT 2 MATCHES 0")
    for key in ("tab", "s", "ret", "ret"):
        acknowledged_key(session, key, FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-updated.ppm"),
                       "files-browser-0", "VIEW UPDATED")
    for key in ("r", "u"):
        acknowledged_key(session, key, FILES_ACTION)
    recovered = picture(session, folder, "files-view-preset-restored.ppm")
    verify_files_browser_spacing(recovered)
    verify_text_pixels(recovered, "files-browser-2", "NO SLOT TO RESTORE")
    verify_text_pixels(recovered, "files-browser-5", "PRESET RESTORED")
    for key in ("tab", "tab", "p"):
        acknowledged_key(session, key, FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-restored-old-filter.ppm"),
                       "files-browser-1", "SLOT 2 MATCHES 0")
    for key in ("tab", "s", "ret", "tab", "u"):
        acknowledged_key(session, key, FILES_ACTION)
    clear = picture(session, folder, "files-view-clear-confirm.ppm")
    verify_text_pixels(clear, "files-browser-0", "CONFIRM VIEW CLEAR")
    verify_text_pixels(clear, "files-browser-2", "NO FILES DELETED")
    for key in ("tab", "p"):
        acknowledged_key(session, key, FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-clear-canceled.ppm"),
                       "files-browser-1", "SLOT 2 MATCHES 1")
    for key in ("tab", "u", "ret", "ret"):
        acknowledged_key(session, key, FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-cleared.ppm"),
                       "files-browser-0", "VIEW CLEARED")
    for key in ("tab", "p"):
        acknowledged_key(session, key, FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-empty-after-clear.ppm"),
                       "files-browser-2", "EMPTY VIEW SLOT")
    for key in ("tab", "o", "r", "u", "tab", "tab", "p"):
        acknowledged_key(session, key, FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-restored-cleared-slot.ppm"),
                       "files-browser-1", "SLOT 2 MATCHES 1")
    for key in ("tab", "u", "ret", "tab", "o"):
        acknowledged_key(session, key, FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-options.ppm"),
                       "files-browser-0", "SAVED VIEW OPTIONS")
    acknowledged_key(session, "c", FILES_ACTION)
    current = picture(session, folder, "files-view-current.ppm")
    verify_text_pixels(current, "files-browser-0", "CURRENT FILES VIEW")
    verify_text_pixels(current, "files-browser-1", "MATCHES 1")
    for key in ("tab", "up", "o", "k"):
        acknowledged_key(session, key, FILES_ACTION)
    copied = picture(session, folder, "files-view-copied.ppm")
    verify_text_pixels(copied, "files-browser-5", "VIEW COPIED")
    acknowledged_key(session, "down", FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-copy-destination.ppm"),
                       "files-browser-2", "> 2 work")
    acknowledged_key(session, "k", FILES_ACTION)
    verify_text_pixels(picture(session, folder, "files-view-copy-blocked.ppm"),
                       "files-browser-5", "NO EMPTY VIEW SLOT")
    for key in ("n", "p", "ret", "o", "x"):
        acknowledged_key(session, key, FILES_ACTION)
    swapped = picture(session, folder, "files-view-swapped.ppm")
    verify_text_pixels(swapped, "files-browser-1", "> 1 workp")
    verify_text_pixels(swapped, "files-browser-2", "  2 work")
    verify_text_pixels(swapped, "files-browser-5", "VIEWS SWAPPED")
    acknowledged_key(session, "tab", FILES_ACTION)
    visible = picture(session, folder, "files-notes-high-contrast-action.ppm")
    if color_at(visible, visible[0] - 6, 4) != bytes((10, 12, 18)):
        raise AssertionError("Files handoff did not run in High Contrast")
    verify_text_pixels(visible, "files-browser-6", "D OPEN IN NOTES O READ")
    acknowledged_key(session, "d", "desktop Files selected name presented for Notes confirmation")
    confirm = picture(session, folder, "files-notes-high-contrast-confirm.ppm")
    verify_text_pixels(confirm, "terminal", "OPEN FILE IN NOTES", (0, -58))
    verify_text_pixels(confirm, "terminal", "README", (0, -38))
    marker = "desktop broker read named selected-volume file"
    if marker.encode() in session.output[start:]:
        raise AssertionError("High Contrast confirmation read a file before Enter")
    confirmed = acknowledged_key(session, "ret")
    session.until(marker, 20, since=confirmed)
    result = picture(session, folder, "files-notes-high-contrast-reopened.ppm")
    verify_text_pixels(result, "terminal", note, (0, -38))
    acknowledged_key(session, "tab", "desktop Notes returned to Files")
    acknowledged_key(session, "v", "desktop Files browser closed")
    if any(mark.encode() in session.output[start:] for mark in (COMMITTED, PERSISTED, NAMED_COMMIT, SHUTDOWN)):
        raise AssertionError("Read-only Files to Notes journey committed a mutation")


def boot(args: argparse.Namespace, disk: Path, folder: Path, first: bool) -> None:
    name = "cold-boot" if first else "cold-reboot"
    process, sock, session = spawn(args.qemu, args.iso, args.ovmf, disk, folder, name)
    try:
        session.until("IndianOS normal desktop: selected storage admitted", 45)
        session.until(COMPOSITOR, 20)
        session.until(READY, 20)
        verify_boot_stack(bytes(session.output))
        session.until("R031.9 real file and directory contents rendered into Files window", 20)
        note = FIXTURE_NOTE if first else ALPHA_NOTE
        if first:
            frame = picture(session, folder, SCREENSHOTS[0])
            verify_boot_windows(frame)
            verify_crystal_light(frame)
            verify_text_pixels(frame, "files-note", note, require_clear_files_canvas=True)
        files_reader(session, folder, SCREENSHOTS[1 if first else 4], note)
        if first:
            settings(session, folder)
            layout_guide(session, folder)
            screen_check(session, folder)
            display_tools(session, folder)
        acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
        acknowledged_key(session, "ret")
        type_command(session, "write " + ALPHA_NOTE if first else "cat")
        submitted = acknowledged_key(session, "ret")
        if first:
            session.until(COMMITTED, 20, since=submitted)
            session.until(PERSISTED, 20, since=submitted)
        else:
            session.until(DISPLAYED, 20, since=submitted)
            session.until(READBACK, 20, since=submitted)
        frame = picture(session, folder, SCREENSHOTS[3 if first else 5])
        verify_text_pixels(frame, "terminal", "SAVED" if first else ALPHA_NOTE)
        verify_text_pixels(frame, "files-note", ALPHA_NOTE)
        if not first:
            exact_terminal_line(bytes(session.output), submitted, READBACK)
        acknowledged_key(session, "tab")
        if not first:
            files_notes_high_contrast(session, folder, ALPHA_NOTE)
        shutdown = end_session_with_confirmation(session)
        session.until(STOPPED, 30, since=shutdown)
        session.drain_serial(0.1)
        verify_runtime(bytes(session.output), shutdown)
    except Exception as error:
        capture_boot_failure(session, folder, name, error)
        raise
    finally:
        close(process, sock, session, folder / f"{name}.serial.log")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iso", type=Path, required=True)
    parser.add_argument("--disk", type=Path, required=True, help="golden fixture, copied read-only")
    parser.add_argument("--ovmf", type=Path, required=True)
    parser.add_argument("--artifact-dir", type=Path, required=True)
    parser.add_argument("--revision", required=True, help="full SHA built by CI")
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--expected-viewport", choices=VIEWPORTS, default="1280x800")
    args = parser.parse_args()
    repository = Path(__file__).resolve().parent.parent
    if not re.fullmatch(r"[0-9a-f]{40}", args.revision):
        parser.error("--revision must be a full lowercase Git SHA")
    try:
        head = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=repository, text=True
        ).strip()
        clean = subprocess.run(
            ["git", "diff", "--quiet", "HEAD", "--"], cwd=repository, check=False
        ).returncode == 0
    except (OSError, subprocess.CalledProcessError) as error:
        parser.error(f"cannot identify exact checkout: {error}")
    if head != args.revision or not clean:
        parser.error("evidence requires the exact checkout revision and no tracked changes")

    input_paths = {}
    for key in ("iso", "disk", "ovmf"):
        path = getattr(args, key).resolve()
        if not path.is_file():
            parser.error(f"missing {key}: {path}")
        setattr(args, key, path)
        input_paths[key] = path
    executable = shutil.which(args.qemu)
    if executable is None:
        parser.error(f"QEMU executable not found: {args.qemu}")
    args.qemu = executable
    qemu_version = subprocess.check_output([executable, "--version"], text=True).splitlines()[0]

    hashes = {key: sha256(path) for key, path in input_paths.items()}
    golden = args.disk.read_bytes()
    verify_guard(golden, golden)
    args.artifact_dir.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="run-", dir=args.artifact_dir)).resolve()
    print(f"Retaining Home Canvas QEMU evidence in {folder}", flush=True)
    with tempfile.TemporaryDirectory(prefix="home-canvas-alpha-disk-") as temporary:
        disk = Path(temporary) / "selected.raw"
        disk.write_bytes(golden)
        boot(args, disk, folder, first=True)
        saved = disk.read_bytes()
        verify_guard(golden, saved)
        if saved == golden:
            raise AssertionError("successful save did not modify the disposable disk")
        boot(args, disk, folder, first=False)
        if disk.read_bytes() != saved:
            raise AssertionError("cold readback or synchronized shutdown modified the disposable disk")
    if hashes != {key: sha256(path) for key, path in input_paths.items()}:
        raise AssertionError("an input changed during the alpha run")

    viewport = VIEWPORTS[args.expected_viewport]
    for name in SCREENSHOTS:
        actual = parse_ppm(folder / name)[:2]
        if actual != viewport:
            raise AssertionError(f"{name}: expected viewport {viewport}, observed {actual}")
    evidence_files = (*SCREENSHOTS, "cold-boot.serial.log", "cold-reboot.serial.log")
    (folder / "receipt.json").write_text(json.dumps({
        "result": "pass",
        "revision": args.revision,
        "profile": "default desktop-image",
        "scope": "QEMU only; no physical hardware qualification",
        "qemu_version": qemu_version,
        "viewport": args.expected_viewport,
        "journey": JOURNEY,
        "screenshots": SCREENSHOTS,
        "inputs_sha256": hashes,
        "sha256": {name: sha256(folder / name) for name in evidence_files},
    }, indent=2) + "\n", encoding="utf-8")
    print("PASS: Home Canvas alpha default desktop, Files, Settings, durable note and cold readback")


if __name__ == "__main__":
    main()
