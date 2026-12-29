#!/usr/bin/env python3
"""Verify selected primary native QEMU captures against a known artifact.

This checks exact archive identity, the G4 receipt, selected raw frames and
their boot's lifecycle. It does not rerun QEMU or claim new gate acceptance.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import zipfile

from test_normal_desktop_qemu import READY, STOPPED, DURABLE_SHUTDOWN, verify_runtime

HEX64 = re.compile(r"[0-9a-f]{64}")
CAPTURE = re.compile(r"desktop-([01])-[A-Za-z0-9][A-Za-z0-9_.-]*\.ppm")
ROOT = re.compile(r"normal-desktop-artifacts/run-[A-Za-z0-9_-]+/g4-acceptance\.json")
PPM = re.compile(rb"^P6\s+([0-9]+)\s+([0-9]+)\s+255\s")

def unique_object(pairs):
    result={}
    for key,value in pairs:
        if key in result:
            raise ValueError("duplicate receipt key")
        result[key]=value
    return result

def checked_frame(raw: bytes) -> tuple[int,int,str]:
    match=PPM.match(raw[:128])
    if not match:
        raise ValueError("invalid P6 capture")
    width,height=map(int,match.groups())
    pixels=raw[match.end():]
    if not 640<=width<=4096 or not 480<=height<=2160 or len(pixels)!=width*height*3:
        raise ValueError("invalid actual capture geometry")
    return width,height,hashlib.sha256(pixels).hexdigest()

def audit(archive: Path, revision: str, digest: str, captures: list[str]) -> dict:
    if not re.fullmatch(r"[0-9a-f]{40}",revision) or not HEX64.fullmatch(digest):
        raise ValueError("exact revision and trusted archive SHA256 required")
    if not captures or len(captures)>40 or len(set(captures))!=len(captures) or any(not CAPTURE.fullmatch(n) for n in captures):
        raise ValueError("supply distinct primary desktop PPM basenames")
    if archive.stat().st_size>500_000_000:
        raise ValueError("archive is too large")
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream,"sha256").hexdigest()!=digest:
            raise ValueError("archive digest mismatch")
    with zipfile.ZipFile(archive) as source:
        names=source.namelist()
        if len(names)>20_000 or len(names)!=len(set(names)):
            raise ValueError("ambiguous archive directory")
        receipts=[n for n in names if ROOT.fullmatch(n)]
        if len(receipts)!=1:
            raise ValueError("expected one primary G4 receipt")
        receipt_name,=receipts
        root=receipt_name.rsplit("/",1)[0]+"/"
        def read(name, max_size):
            info=source.getinfo(root+name)
            if info.file_size<=0 or info.file_size>max_size:
                raise ValueError(f"unexpected artifact size: {name}")
            return source.read(info)
        receipt=json.loads(read("g4-acceptance.json",100_000),object_pairs_hook=unique_object)
        if receipt.get("gate")!="G4" or receipt.get("schema")!=1 or receipt.get("revision")!=revision:
            raise ValueError("wrong exact revision or G4 receipt")
        evidence=receipt.get("evidence")
        if not isinstance(evidence,list) or not all(isinstance(n,str) for n in evidence) or len(evidence)!=len(set(evidence)):
            raise ValueError("ambiguous G4 evidence index")
        boots={}
        for slot in sorted({CAPTURE.fullmatch(n).group(1) for n in captures}):
            prefix=f"desktop-{slot}"
            required={prefix+".serial.log",prefix+"-initial.ppm",prefix+"-startup-cost.json"}
            if not required<=set(evidence):
                raise ValueError("selected boot missing from G4 receipt")
            serial=read(prefix+".serial.log",8_100_000)
            # The selected files come from the exact primary boot, not the
            # separate preview repeat or an unrelated recovery directory.
            ready=serial.find(READY.encode())
            stopped=serial.find(STOPPED.encode())
            armed=serial.find(DURABLE_SHUTDOWN.encode())
            if not 0<ready<armed<stopped<len(serial):
                raise ValueError("missing primary desktop lifecycle")
            boundary=serial.rfind(b"\n",0,armed)+1
            verify_runtime(serial,boundary)
            initial=read(prefix+"-initial.ppm",30_000_000)
            viewport=checked_frame(initial)[:2]
            boots[slot]={"serial_sha256":hashlib.sha256(serial).hexdigest(),"viewport":list(viewport)}
        results={}
        seen=set()
        for name in captures:
            raw=read(name,30_000_000)
            width,height,rgb=checked_frame(raw)
            if [width,height]!=boots[CAPTURE.fullmatch(name).group(1)]["viewport"]:
                raise ValueError("capture geometry differs from its boot")
            if rgb in seen:
                raise ValueError("selected captures have identical RGB pixels")
            seen.add(rgb)
            results[name]={"member":root+name,"sha256":hashlib.sha256(raw).hexdigest(),
                           "rgb_sha256":rgb,"viewport":[width,height],"bytes":len(raw)}
        return {"schema":1,"revision":revision,"archive_sha256":digest,"g4_receipt":receipt_name,
                "scope":"selected primary QEMU frames and boot lifecycle; no new gate qualification",
                "boots":boots,"captures":results}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive",required=True,type=Path)
    parser.add_argument("--revision",required=True)
    parser.add_argument("--sha256",required=True)
    parser.add_argument("--capture",action="append",required=True)
    args=parser.parse_args()
    try:
        print(json.dumps(audit(args.archive,args.revision,args.sha256,args.capture),indent=2))
    except (AssertionError,ValueError,KeyError,OSError,zipfile.BadZipFile) as error:
        parser.exit(1,f"Invalid native capture evidence: {error}\n")

if __name__=="__main__":
    main()
