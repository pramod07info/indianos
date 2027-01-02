#!/usr/bin/env python3
"""Independently validate native longer Notes cold-boot evidence."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re

from verify_home_canvas_alpha_receipt import unique_object, HEX_SHA256
from test_normal_desktop_qemu import (NAMED_COMMIT, READY, STOPPED, verify_text_pixels, verify_document_text_pixels,
                                      LONGER_NOTE_FIRST, LONGER_NOTE_SECOND, LONGER_NOTE_COPY,
                                      LARGER_NOTE_BODY, LARGER_COMMIT, LARGER_READ, verify_document_selection)
from test_r029_desktop_qemu import parse_ppm

VIEWPORTS = {"640x480": (640, 480), "1280x800": (1280, 800)}
FIRST,SECOND,COPY=LONGER_NOTE_FIRST,LONGER_NOTE_SECOND,LONGER_NOTE_COPY
# Third field distinguishes the new private document face from unchanged
# legacy labels. Exact mixed-case name/body pixels are mandatory evidence.
PIXELS = {
    "longer-document-cold-1-multiline-draft.ppm": (
        (" "+FIRST[:20].decode(), -38, True), (">"+FIRST[21:].decode(), -19, True)),
    "longer-document-cold-1-save-preview.ppm": (("SAVE longdoc", -58, True),),
    "longer-document-cold-1-saved.ppm": (("SAVED longdoc", -58, True),),
    "longer-document-cold-1-copy-saved.ppm": (("COPIED longcopy", -58, True),),
    "longer-document-cold-1-copy-returned-original.ppm": (
        ("EDIT longdoc C02", -58, True), (">"+COPY[:20].decode(), -38, True)),
    "longer-document-cold-1-duplicate-refused.ppm": (("NOT SAVED DRAFT KEPT", 0, False),),
    "longer-document-cold-2-original-opened.ppm": (
        ("EDIT longdoc C01", -58, True), (">"+FIRST[:20].decode(), -38, True), (" "+FIRST[21:].decode(), -19, True)),
    "longer-document-cold-2-first-row-cursor-tools.ppm": (("TOOLS R01 C06 C COPY", -58, False),),
    "longer-document-cold-2-second-row-end-caret-after.ppm": ((">"+FIRST[21:].decode(), -19, True),),
    "longer-document-cold-2-cursor-tools.ppm": (("TOOLS R02 C20 C COPY", -58, False),),
    "longer-document-cold-2-preview-text-cell-inert-after.ppm": (
        ("SAVE longdoc", -58, True), ("ENT WRITE TAB L01/01R", 0, False)),
    "longer-document-cold-2-pointer-save-preview-after.ppm": (("SAVE longdoc", -58, True),),
    "longer-document-cold-2-pointer-write-inert-after.ppm": (("SAVE longdoc", -58, True),),
    "longer-document-cold-2-pointer-save-cancel-after.ppm": (("EDIT longdoc C20", -58, True),),
    "longer-document-cold-2-first-row-caret-after.ppm": (("EDIT longdoc C06", -58, True),),
    "longer-document-cold-2-review-page-next-after.ppm": (("ENT WRITE TAB L01/01R", 0, False),),
    "longer-document-cold-2-review-page-prev-after.ppm": (("ENT WRITE TAB L01/01R", 0, False),),
    "longer-document-cold-2-saved.ppm": (("SAVED longdoc", -58, True),),
    "longer-document-cold-3-original-opened.ppm": (
        ("EDIT longdoc C01", -58, True), (">"+SECOND[:20].decode(), -38, True), (" "+SECOND[21:].decode(), -19, True)),
    "longer-document-cold-3-copy-opened.ppm": (
        ("EDIT longcopy C01", -58, True), (">"+COPY[:20].decode(), -38, True), (" "+COPY[21:].decode(), -19, True)),
}


# The Files viewer inspects the copy's three actual trailing spaces on the
# third cold boot. These requirements are independent of the guest journey.
FILE_RUN_PIXELS={
    "longer-document-cold-3-byte-run-file.ppm": ((2,"> FILE LONGCOPY"),),
    "longer-document-cold-3-byte-run-reader.ppm": ((1,"LONGCOPY"),),
    "longer-document-cold-3-byte-run-single.ppm": ((1,"BYTE 20 AT 39"),(4,"NEW 39 TO 39")),
    "longer-document-cold-3-byte-run-preview.ppm": tuple(enumerate((
        "MARK BYTE RUN","BYTE 20 AT 39","OLD START NONE","OLD END NONE",
        "NEW 37 TO 39","3B UP/DN NO WRITE","MARK   B BYTE   BACK"))),
    "longer-document-cold-3-byte-run-cancel.ppm": ((0,"BYTE OCCURRENCES"),(3,"OFFSET 39")),
    "longer-document-cold-3-byte-run-prior.ppm": ((1,"BYTE 20 AT 32"),(4,"NEW 32 TO 32")),
    "longer-document-cold-3-byte-run-first-clamped.ppm": ((1,"BYTE 20 AT 27"),(4,"NEW 27 TO 27")),
    "longer-document-cold-3-byte-run-last-clamped.ppm": ((1,"BYTE 20 AT 37"),(2,"OLD START NONE"),(4,"NEW 37 TO 39")),
    "longer-document-cold-3-byte-run-marked.ppm": ((0,"READER BYTE RANGE"),(1,"START 37 END 39"),
        (2,"BYTES 3 PRINTABLE 3"),(4,"BYTE RANGE SELECTED")),
}


LARGE_PIXELS={
    "larger-document-cold-1-mode.ppm": (("UP 256 BYTE EDITOR",-19,False),),
    "larger-document-cold-1-full-draft.ppm": (("EDIT longdoc C16",-58,True),
        (">"+LARGER_NOTE_BODY[-15:].decode(),-38,True)),
    "larger-document-cold-1-limit.ppm": (("256 BYTE LIMIT",0,False),),
    "larger-document-cold-1-select-all-keyboard.ppm": (("SEL 000-256 C COPY ALL",-58,False),
        (">"+LARGER_NOTE_BODY[-15:].decode(),-38,True)),
    "larger-document-cold-1-selected-tail.ppm": (("SEL 251-256 C COPY ALL",-58,False),
        (">"+LARGER_NOTE_BODY[-15:].decode(),-38,True)),
    "larger-document-cold-1-cut-local.ppm": (("RANGE CUT LOCAL",0,False),),
    "larger-document-cold-1-pasted-local.ppm": (("PASTED LOCAL TEXT",0,False),),
    "larger-document-cold-1-selected-paste-range.ppm": (("SEL 246-256 C COPY ALL",-58,False),
        (">"+LARGER_NOTE_BODY[-15:].decode(),-38,True)),
    "larger-document-cold-1-selected-paste-local.ppm": (("RANGE PASTED LOCAL",0,False),),
    "larger-document-cold-1-clipboard-restored.ppm": (("EDIT longdoc C16",-58,True),
        (">"+LARGER_NOTE_BODY[-15:].decode(),-38,True)),
    "larger-document-cold-1-preview.ppm": (("SAVE longdoc",-58,True),
        ("ENT SAVE TAB L007/007R",0,False)),
    "larger-document-cold-1-cancelled.ppm": (("EDIT longdoc C16",-58,True),),
    "larger-document-cold-1-saved.ppm": (("SAVED longdoc",-58,True),
        (" "+LARGER_NOTE_BODY[:20].decode(),-38,True)),
    "larger-document-cold-2-confirm.ppm": (("OPEN 256 BYTE NOTE",-58,False),
        ("longdoc",-38,True)),
    "larger-document-cold-2-opened.ppm": (("EDIT longdoc C01",-58,True),
        (">"+LARGER_NOTE_BODY[:20].decode(),-38,True)),
    "larger-document-cold-2-last-row-tools.ppm": (("TOOLS R013 C01 C COPY",-58,False),),
    "larger-document-cold-2-goto-word-controls.ppm": (("TYPE BYTE B/W WORD",-19,False),),
    "larger-document-cold-2-goto-previous-word-preview.ppm": (("BYTE 241 H HOME E END",-38,False),
        ("ROW 013 COL 01 B/W",-19,False),("GO BYTE 256/256",-58,False)),
    "larger-document-cold-2-goto-next-word-preview.ppm": (("BYTE 256 H HOME E END",-38,False),
        ("GO BYTE 256/256",-58,False)),
    "larger-document-cold-2-goto-word-cancel.ppm": (("TOOLS R013 C16 C COPY",-58,False),),
    "larger-document-cold-2-last-row.ppm": ((">"+LARGER_NOTE_BODY[-15:].decode(),-38,True),),
    "larger-document-cold-2-find-full-query.ppm": ((LARGER_NOTE_BODY[:20].decode(),-38,True),
        ("MATCHES 001",-19,False)),
    "larger-document-cold-2-find-overflow.ppm": (("FIND IN DRAFT",-58,False),
        ("MAX 20 USE BACKSPACE",-19,False),("NO REVIEW  TAB BACK",0,False)),
    "larger-document-cold-2-find-overflow-enter.ppm": (("MAX 20 USE BACKSPACE",-19,False),),
    "larger-document-cold-2-find-overflow-pointer.ppm": (("MAX 20 USE BACKSPACE",-19,False),),
    "larger-document-cold-2-find-overflow-recovered.ppm": ((LARGER_NOTE_BODY[:20].decode(),-38,True),
        ("MATCHES 001",-19,False)),
    "larger-document-cold-2-find-overflow-cancelled.ppm": (("TOOLS R013 C01 C COPY",-58,False),),
    "larger-document-cold-2-find-review.ppm": (("FIND 001/001",-58,False),
        ("fifteenletters",-38,True),("AT 241 C OFF W OFF",-19,False)),
    "larger-document-cold-2-select-all-pointer.ppm": (("SEL 000-256 C COPY ALL",-58,False),
        (">"+LARGER_NOTE_BODY[-15:].decode(),-38,True)),
    "larger-document-cold-2-find-selected.ppm": (("SEL 241-255 C COPY ALL",-58,False),
        (">"+LARGER_NOTE_BODY[-15:].decode(),-38,True)),
    "larger-document-cold-2-find-cancelled.ppm": ((">"+LARGER_NOTE_BODY[-15:].decode(),-38,True),),
    "larger-document-cold-2-unchanged.ppm": (("NO CHANGES TO SAVE",0,False),),
}


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def load(path: Path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_object)


def verify_index(manifest,result,geometry,prefix,pixels):
    files = result.get("artifacts")
    if not isinstance(files, list):
        raise ValueError("missing artifacts")
    indexed = {}
    for entry in files:
        if not isinstance(entry, dict) or set(entry) != {"name", "sha256"}:
            raise ValueError("invalid artifact entry")
        name, sha = entry["name"], entry["sha256"]
        if (not isinstance(name, str) or Path(name).name != name
                or not name.startswith(prefix) or name in indexed
                or not isinstance(sha, str) or not HEX_SHA256.fullmatch(sha)):
            raise ValueError("noncanonical artifact")
        path = manifest.parent / name
        if path.is_symlink() or not path.is_file() or digest(path.read_bytes()) != sha:
            raise ValueError(f"missing or changed artifact: {name}")
        indexed[name] = path
        if name.endswith(".ppm") and parse_ppm(path)[:2] != geometry:
            raise ValueError(f"wrong screenshot viewport: {name}")
    actual = {p.name for p in manifest.parent.iterdir() if p.is_file() and p.name.startswith(prefix)}
    if set(indexed) != actual or not set(pixels).issubset(indexed):
        raise ValueError("incomplete artifact set")
    for name, fields in pixels.items():
        frame = parse_ppm(indexed[name])
        for label,dy,document in fields:
            if document:verify_document_text_pixels(frame,label,(0,dy))
            else:verify_text_pixels(frame,"terminal",label,(0,dy))
    return indexed


def verify(manifest: Path, revision: str, viewport: str) -> None:
    result = load(manifest)
    geometry = VIEWPORTS[viewport]
    if (not re.fullmatch(r"[0-9a-f]{40}", revision) or result.get("revision") != revision
            or result.get("viewport") != list(geometry) or result.get("boots") != 3):
        raise ValueError("incorrect revision, viewport or boot count")
    if not HEX_SHA256.fullmatch(str(result.get("iso_sha256", ""))):
        raise ValueError("missing ISO digest")
    indexed = verify_index(manifest,result,geometry,"longer-document-cold-",PIXELS)
    if not set(FILE_RUN_PIXELS).issubset(indexed):
        raise ValueError("missing independent Files byte-run evidence")
    for name,fields in FILE_RUN_PIXELS.items():
        frame=parse_ppm(indexed[name])
        for row,label in fields:
            verify_text_pixels(frame,f"files-browser-{row}",label)
    disks = []
    for i, body in enumerate((FIRST, SECOND, SECOND), start=1):
        prefix = f"longer-document-cold-{i}"
        try:
            boot = load(indexed[prefix + "-exact-readback.json"])
            serial = indexed[prefix + ".serial.log"].read_bytes().replace(b"\r", b"")
        except KeyError as exc:
            raise ValueError("missing explicit cold boot evidence") from exc
        if (boot.get("revision") != revision or boot.get("viewport") != list(geometry)
                or boot.get("boot") != i or boot.get("bytes") != 40
                or boot.get("body_sha256") != digest(body)
                or boot.get("copy_sha256") != digest(COPY)
                or boot.get("exact_selected_volume_readback") is not True
                or boot.get("read_only_boot") is not (i == 3)
                or not HEX_SHA256.fullmatch(str(boot.get("fixture_sha256", "")))):
            raise ValueError(f"invalid exact readback receipt: {i}")
        disks.append(boot["fixture_sha256"])
        lines = serial.splitlines()
        if (lines.count(READY.encode()) != 1 or lines.count(STOPPED.encode()) != 1
                or serial.count(NAMED_COMMIT.encode()) != (2 if i == 1 else 1 if i == 2 else 0)
                or b"FATAL" in serial or b"FAULTED" in serial):
            raise ValueError(f"incomplete or contradictory guest log: {i}")
        if serial.count(b"desktop Notes longer local pointer acknowledged") != (6 if i == 2 else 0):
            raise ValueError(f"missing or unexpected longer Notes local pointer acknowledgement: {i}")
    if disks[0] == disks[1] or disks[1] != disks[2]:
        raise ValueError("incorrect replace or read-only fixture digest")


def verify_larger(manifest:Path,revision:str,viewport:str,iso_sha256:str)->None:
    result=load(manifest);geometry=VIEWPORTS[viewport]
    if (not re.fullmatch(r"[0-9a-f]{40}",revision) or result.get("revision")!=revision
            or result.get("viewport")!=list(geometry) or result.get("boots")!=2
            or result.get("iso_sha256")!=iso_sha256 or not HEX_SHA256.fullmatch(iso_sha256)):
        raise ValueError("incorrect larger revision, viewport, ISO or boot count")
    indexed=verify_index(manifest,result,geometry,"larger-document-cold-",LARGE_PIXELS)
    for boot,label,mask in ((1,"select-all-keyboard",(1<<16)-2),
                            (1,"selected-tail",31<<11),(1,"selected-paste-range",((1<<16)-2)^((1<<6)-2)),
                            (1,"clipboard-restored",0),
                            (2,"find-selected",(1<<15)-2),(2,"select-all-pointer",(1<<16)-2),
                            (2,"find-cancelled",0)):
        frame=parse_ppm(indexed[f"larger-document-cold-{boot}-{label}.ppm"])
        verify_document_selection(frame,">"+LARGER_NOTE_BODY[-15:].decode(),(0,-38),mask)

    disks=[]
    for i in (1,2):
        prefix=f"larger-document-cold-{i}"
        try:
            boot=load(indexed[prefix+"-exact-readback.json"])
            serial=indexed[prefix+".serial.log"].read_bytes().replace(b"\r",b"")
        except KeyError as exc:
            raise ValueError("missing larger cold boot evidence") from exc
        if (boot.get("revision")!=revision or boot.get("viewport")!=list(geometry)
                or boot.get("boot")!=i or boot.get("bytes")!=256
                or boot.get("body_sha256")!=digest(LARGER_NOTE_BODY)
                or boot.get("exact_selected_volume_readback") is not True
                or boot.get("read_only_boot") is not (i==2)
                or not HEX_SHA256.fullmatch(str(boot.get("fixture_sha256","")))):
            raise ValueError(f"invalid larger exact readback receipt: {i}")
        disks.append(boot["fixture_sha256"])
        lines=serial.splitlines()
        if (lines.count(READY.encode())!=1 or lines.count(STOPPED.encode())!=1
                or serial.count(LARGER_COMMIT.encode())!=(1 if i==1 else 0)
                or serial.count(LARGER_READ.encode())!=(0 if i==1 else 1)
                or NAMED_COMMIT.encode() in serial or b"FATAL" in serial or b"FAULTED" in serial):
            raise ValueError(f"invalid larger guest storage evidence: {i}")
    if disks[0]!=disks[1]:raise ValueError("larger read-only fixture changed")

def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--larger-manifest", type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--expected-viewport", required=True, choices=VIEWPORTS)
    args = parser.parse_args()
    try:
        verify(args.manifest, args.revision, args.expected_viewport)
        if args.larger_manifest:
            verify_larger(args.larger_manifest,args.revision,args.expected_viewport,load(args.manifest)["iso_sha256"])
    except (OSError, ValueError, AssertionError) as error:
        parser.exit(1, f"Invalid longer Notes evidence: {error}\n")
    print(f"Verified exact longer Notes cold boot evidence: {args.revision} {args.expected_viewport}")


if __name__ == "__main__":
    main()
