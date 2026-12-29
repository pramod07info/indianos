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
    ACK, COMMITTED, COMPOSITOR, NAMED_COMMIT, READBACK, READY, SHUTDOWN, STOPPED,
    acknowledged_key, close, exercise_window_switcher, move_pointer, pointer_button, spawn,
    utility_keys, verify_hindi_title, verify_hindi_switcher, verify_text_pixels, verify_switcher_geometry,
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


def verify_pointer(session, folder: Path, size: tuple[int, int]) -> tuple[int, int]:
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
    return terminal_card


def verify_native_pilot(session, folder: Path, size: tuple[int, int],
                        pointer: tuple[int, int]) -> dict:
    """Early, read-only native proof on the same exact normal desktop image.

    Keep the full combined reliability journey mandatory. This short route
    publishes genuine screenshots of the new title and calculator controls
    without another image build or pretending to qualify the complete UI.
    """
    width,height=size
    park=(width-8,height//2)
    move_pointer(session,pointer,park)
    since=len(session.output)
    captures=[]

    def shot(name):
        name="pilot-"+name+".ppm"
        frame=session.shot(folder/name)
        if frame[:2]!=size:
            raise AssertionError("native pilot screenshot viewport changed")
        captures.append(name)
        return frame

    def click(x,y):
        target=(x,y)
        move_pointer(session,park,target)
        pointer_button(session,target,1)
        pointer_button(session,target,0)
        move_pointer(session,target,park)

    def view(query):
        acknowledged_key(session,"a","R031.1 application launcher OPEN")
        acknowledged_key(session,"s","desktop Apps search opened")
        click(260,height-240)
        for char in query:
            acknowledged_key(session,char,"desktop Apps search query acknowledged")
        acknowledged_key(session,"ret","desktop Apps keyboard selection acknowledged")

    acknowledged_key(session,"1","R031.1 user switched to Files app")
    view("hindi")
    verify_text_pixels(shot("language-settings"),"settings-title","HINDI LABEL PILOT")
    click(180,height-181)
    acknowledged_key(session,"a","desktop Settings closed")
    verify_hindi_title(shot("files-title"),"FILES",enabled=True)
    acknowledged_key(session,"tab","desktop Window Switcher opened")
    verify_hindi_switcher(shot("window-switcher"),enabled=True)
    acknowledged_key(session,"a","desktop Window Switcher canceled")
    acknowledged_key(session,"2","R031.1 user switched to Terminal app")
    verify_hindi_title(shot("terminal-title"),"TERMINAL",enabled=True)
    acknowledged_key(session,"1","R031.1 user switched to Files app")
    view("hindi")
    click(180,height-181)
    acknowledged_key(session,"a","desktop Settings closed")
    verify_hindi_title(shot("english-restored"),"FILES",enabled=False)

    view("calc")
    utility_keys(session,"1","2","shift-equal","9","e")
    entry=shot("calculator-clear-entry")
    for field,value in (("first","12"),("operator","ADD"),("value","0"),("status","ENTER SECOND NUMBER")):
        verify_text_pixels(entry,"calculator-"+field,value)
    utility_keys(session,"8")
    click(310,height-213)
    pointer_entry=shot("calculator-clear-pointer")
    for field,value in (("first","12"),("value","0"),("status","ENTER SECOND NUMBER")):
        verify_text_pixels(pointer_entry,"calculator-"+field,value)
    utility_keys(session,"3","equal")
    verify_text_pixels(shot("calculator-result"),"calculator-value","15")
    acknowledged_key(session,"a","desktop Settings closed")
    verify_text_pixels(shot("files-return"),"desktop-active-app","FILES ACTIVE")
    end=len(session.output)
    serial=bytes(session.output[since:end])
    if any(mark.encode() in serial for mark in (ACK,COMMITTED,NAMED_COMMIT,READBACK,SHUTDOWN)):
        raise AssertionError("native pilot forwarded app input, mutated storage or submitted power")
    if not serial:
        raise AssertionError("native pilot has no retained physical input acknowledgements")
    return {"captures":captures,"serial_range":[since,end],"serial_sha256":hashlib.sha256(serial).hexdigest()}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("iso", "disk", "ovmf", "artifact-dir"):
        parser.add_argument("--" + label, type=Path, required=True)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--native-pilot-proof",action="store_true",help="retain an additional read-only native title and utility journey")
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
            pointer=verify_pointer(session, folder, frame[:2])
            pilot=verify_native_pilot(session,folder,frame[:2],pointer) if args.native_pilot_proof else None
            acknowledged_key(session, "q", "desktop selected volume synchronized")
            session.until(STOPPED, 45)
        finally:
            close(proc, sock, session, folder / "switcher.serial.log")
        after=hashlib.sha256(disk.read_bytes()).digest()
        if after != original or hashlib.sha256(args.disk.read_bytes()).digest()!=original:
            raise AssertionError("switcher changed disposable or golden storage")
    hashes = {path.name: hashlib.sha256(path.read_bytes()).hexdigest()
              for path in sorted(folder.iterdir()) if path.suffix in (".ppm", ".log")}
    receipt={
        "revision": args.revision, "framebuffer_size": frame[:2],
        "scope": "normal-desktop window switcher keyboard and pointer",
        "sha256": hashes,
    }
    if pilot:
        captures=pilot["captures"]
        if len(captures)!=len(set(captures)) or not set(captures)<=hashes.keys():
            raise AssertionError("missing distinct native pilot frame evidence")
        serial=(folder/"switcher.serial.log").read_bytes()
        start,end=pilot["serial_range"]
        if not 0<=start<end<=len(serial) or hashlib.sha256(serial[start:end]).hexdigest()!=pilot["serial_sha256"]:
            raise AssertionError("retained serial range differs from native pilot observations")
        receipt["native_pilot"]={
            "scope":"bounded Hindi window titles and Calculator Clear Entry; no total UI or hardware qualification",
            **pilot,"storage_unchanged":True,
            "selected_media_before_sha256":original.hex(),"selected_media_after_sha256":after.hex(),
        }
    (folder / "receipt.json").write_text(json.dumps(receipt,indent=2)+"\n")
    print(f"Verified real window switcher input, restore and cancellation at {args.revision}")


if __name__ == "__main__":
    main()
