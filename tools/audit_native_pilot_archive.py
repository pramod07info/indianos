#!/usr/bin/env python3
"""Replay the early native pilot receipt, without booting or qualifying a guest."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import stat
import zipfile

from audit_native_capture_archive import HEX64, PPM, checked_frame, unique_object
from test_normal_desktop_qemu import (
    ACK, COMMITTED, COMPOSITOR, NAMED_COMMIT, READBACK, READY, SHUTDOWN, STOPPED,
    verify_hindi_title, verify_hindi_switcher, verify_notes_help_topic, verify_text_pixels,
)

from test_window_switcher_qemu import (
    NOTES_HELP_CAPTURE_NAMES, NOTES_HELP_SCOPE, verify_notes_help_serial,
)

CAPTURES = [
    "pilot-language-settings.ppm", "pilot-files-title.ppm", "pilot-window-switcher.ppm", "pilot-terminal-title.ppm",
    "pilot-english-restored.ppm", "pilot-calculator-clear-entry.ppm",
    "pilot-calculator-clear-pointer.ppm", "pilot-calculator-result.ppm", "pilot-files-return.ppm",
]
RECEIPT_ROOT = re.compile(r"(?:window-switcher-evidence/)?native-[A-Za-z0-9_-]+/receipt\.json")
BASENAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]*\.(?:ppm|log)")
PILOT_SCOPE = "bounded Hindi window titles and Calculator Clear Entry; no total UI or hardware qualification"


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def audit_members(read, names: set[str], revision: str) -> dict:
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("exact checkout revision required")
    receipt = json.loads(read("receipt.json", 200_000), object_pairs_hook=unique_object)
    if (not isinstance(receipt, dict) or receipt.get("revision") != revision
            or receipt.get("scope") != "normal-desktop window switcher keyboard and pointer"):
        raise ValueError("wrong exact revision or native switcher scope")
    viewport=receipt.get("framebuffer_size")
    if viewport not in ([640,480],[1280,800]):
        raise ValueError("unexpected native pilot viewport")
    hashes=receipt.get("sha256")
    if (not isinstance(hashes,dict) or len(hashes)>160 or set(hashes)!=names-{"receipt.json"}
            or any(not BASENAME.fullmatch(n) or not isinstance(h,str) or not HEX64.fullmatch(h)
                   for n,h in hashes.items())):
        raise ValueError("unindexed or invalid native switcher evidence")
    if not set(CAPTURES+NOTES_HELP_CAPTURE_NAMES+["switcher.serial.log"])<=set(hashes):
        raise ValueError("missing required native pilot evidence")
    retained={}
    for name,digest in hashes.items():
        data=read(name,30_000_000 if name.endswith(".ppm") else 8_100_000)
        if sha256(data)!=digest:
            raise ValueError(f"native evidence digest mismatch: {name}")
        if name in CAPTURES or name in NOTES_HELP_CAPTURE_NAMES or name=="switcher.serial.log":
            retained[name]=data
    pilot=receipt.get("native_pilot")
    if not isinstance(pilot,dict) or pilot.get("scope")!=PILOT_SCOPE or pilot.get("captures")!=CAPTURES:
        raise ValueError("missing exact native pilot capture receipt")
    media_before=pilot.get("selected_media_before_sha256")
    if (pilot.get("storage_unchanged") is not True or not isinstance(media_before,str)
            or not HEX64.fullmatch(media_before) or media_before!=pilot.get("selected_media_after_sha256")):
        raise ValueError("receipt did not retain matching selected media digests")
    serial=retained["switcher.serial.log"]
    boundary=pilot.get("serial_range")
    if (not isinstance(boundary,list) or len(boundary)!=2 or any(type(v) is not int for v in boundary)):
        raise ValueError("invalid native pilot serial boundary")
    start,end=boundary
    compositor=serial.find(COMPOSITOR.encode()); ready=serial.find(READY.encode())
    stopped=serial.find(STOPPED.encode())
    if not 0<=compositor<ready<start<end<stopped<len(serial):
        raise ValueError("native pilot serial range not inside a complete boot")
    selected=serial[start:end]
    if sha256(selected)!=pilot.get("serial_sha256"):
        raise ValueError("native pilot serial digest mismatch")
    for mark in ("desktop Apps search query acknowledged","desktop Apps keyboard selection acknowledged",
                 "desktop Utility key acknowledged","desktop Settings closed",
                 "R031.1 user switched to Files app","R031.1 user switched to Terminal app",
                 "desktop Window Switcher opened","desktop Window Switcher canceled"):
        if mark.encode() not in selected:
            raise ValueError(f"missing native pilot physical action marker: {mark}")
    if any(mark.encode() in selected for mark in (ACK,COMMITTED,NAMED_COMMIT,READBACK,SHUTDOWN)):
        raise ValueError("native pilot serial contains forbidden app/storage/power action")
    frames={}
    for name in CAPTURES+NOTES_HELP_CAPTURE_NAMES:
        raw=retained[name]
        w,h,rgb_digest=checked_frame(raw)
        if [w,h]!=viewport:
            raise ValueError("native pilot capture geometry differs from boot")
        header=PPM.match(raw[:128])
        assert header is not None
        frame=(w,h,raw[header.end():])
        frames[name]=(frame,rgb_digest)
    def get(name):
        return frames["pilot-"+name+".ppm"][0]
    verify_text_pixels(get("language-settings"),"settings-title","HINDI LABEL PILOT")
    for name,app,enabled in (("files-title","FILES",True),("terminal-title","TERMINAL",True),
                              ("english-restored","FILES",False)):
        verify_hindi_title(get(name),app,enabled=enabled)
    verify_hindi_switcher(get("window-switcher"),enabled=True)
    for name in ("calculator-clear-entry","calculator-clear-pointer"):
        for field,value in (("first","12"),("operator","ADD"),("value","0"),("status","ENTER SECOND NUMBER")):
            verify_text_pixels(get(name),"calculator-"+field,value)
    verify_text_pixels(get("calculator-result"),"calculator-value","15")
    verify_text_pixels(get("files-return"),"desktop-active-app","FILES ACTIVE")
    notes=receipt.get("notes_help")
    if (not isinstance(notes,dict) or notes.get("scope")!=NOTES_HELP_SCOPE
            or notes.get("captures")!=NOTES_HELP_CAPTURE_NAMES
            or notes.get("storage_unchanged") is not True
            or notes.get("selected_media_before_sha256")!=media_before
            or notes.get("selected_media_after_sha256")!=media_before):
        raise ValueError("missing exact read-only Notes Help receipt")
    notes_range=notes.get("serial_range")
    if (not isinstance(notes_range,list) or len(notes_range)!=2
            or any(type(v) is not int for v in notes_range)
            or not end<=notes_range[0]<notes_range[1]<stopped):
        raise ValueError("Notes Help serial range overlaps compositor-only proof or shutdown")
    notes_serial=serial[notes_range[0]:notes_range[1]]
    if sha256(notes_serial)!=notes.get("serial_sha256"):
        raise ValueError("Notes Help serial digest mismatch")
    verify_notes_help_serial(notes_serial)
    def notes_frame(label):
        return frames["notes-early-"+label+".ppm"][0]
    for label in ("menu","help-returned"):
        verify_text_pixels(notes_frame(label),"terminal","HOME CANVAS NOTES",(0,-58))
    verify_notes_help_topic(notes_frame("help-first"),1)
    for topic in range(2,7):
        verify_notes_help_topic(notes_frame(f"help-topic-{topic}"),topic)
    verify_text_pixels(notes_frame("files-return"),"desktop-active-app","FILES ACTIVE")
    verify_text_pixels(notes_frame("files-return"),"files-note","HELLO INDIANOS",require_clear_files_canvas=True)
    return {"revision":revision,"viewport":viewport,"serial_range":[start,end],
            "serial_sha256":sha256(selected),"selected_media_receipt_sha256":media_before,
            "captures":{name:{"sha256":hashes[name],"rgb_sha256":frames[name][1]} for name in CAPTURES},
            "notes_help":{"serial_range":notes_range,"serial_sha256":sha256(notes_serial),
                          "captures":{name:{"sha256":hashes[name],"rgb_sha256":frames[name][1]} for name in NOTES_HELP_CAPTURE_NAMES}},
            "scope":"replayed archived native title, Clear Entry and separate Notes Help pixels and serial; media hashes are receipt evidence, not an independent disk retest"}


def audit_directory(root: Path, revision: str) -> dict:
    directories=[path for path in root.glob("native-*") if path.is_dir()]
    if len(directories)!=1 or directories[0].is_symlink():
        raise ValueError("expected one native switcher artifact directory")
    folder=directories[0]
    paths=list(folder.iterdir())
    if any(path.is_symlink() or not path.is_file() for path in paths):
        raise ValueError("unexpected native pilot artifact path")
    names={path.name for path in paths}
    def read(name,limit):
        path=folder/name
        if not 0<path.stat().st_size<=limit:
            raise ValueError(f"unexpected artifact size: {name}")
        return path.read_bytes()
    return audit_members(read,names,revision)


def audit_archive(archive: Path, revision: str, digest: str) -> dict:
    if not HEX64.fullmatch(digest) or not 0<archive.stat().st_size<=200_000_000:
        raise ValueError("trusted archive SHA-256 and bounded archive required")
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream,"sha256").hexdigest()!=digest:
            raise ValueError("archive digest mismatch")
    with zipfile.ZipFile(archive) as source:
        infos=source.infolist()
        names=[info.filename for info in infos]
        if len(names)>180 or len(names)!=len(set(names)):
            raise ValueError("ambiguous native pilot ZIP")
        for info in infos:
            name=PurePosixPath(info.filename)
            if name.is_absolute() or ".." in name.parts or "\\" in info.filename or stat.S_ISLNK(info.external_attr>>16):
                raise ValueError("unsafe native pilot ZIP path")
        receipts=[n for n in names if RECEIPT_ROOT.fullmatch(n)]
        if len(receipts)!=1:
            raise ValueError("expected one native switcher receipt")
        prefix=receipts[0].rsplit("/",1)[0]+"/"
        regular={info.filename for info in infos if not info.is_dir()}
        if any(not n.startswith(prefix) or "/" in n[len(prefix):] for n in regular):
            raise ValueError("unrelated native pilot ZIP member")
        def read(name,limit):
            info=source.getinfo(prefix+name)
            if not 0<info.file_size<=limit:
                raise ValueError(f"unexpected archive member size: {name}")
            return source.read(info)
        return audit_members(read,{n[len(prefix):] for n in regular},revision)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    roots=parser.add_mutually_exclusive_group(required=True)
    roots.add_argument("--directory",type=Path)
    roots.add_argument("--archive",type=Path)
    parser.add_argument("--revision",required=True)
    parser.add_argument("--sha256",help="trusted archive SHA-256 (required with --archive)")
    args=parser.parse_args()
    if args.archive and not args.sha256:
        parser.error("--sha256 is required for archive replay")
    result=audit_archive(args.archive,args.revision,args.sha256) if args.archive else audit_directory(args.directory,args.revision)
    print(json.dumps(result,indent=2))


if __name__=="__main__":
    main()
