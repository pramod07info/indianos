#!/usr/bin/env python3
"""Verify selected primary native QEMU captures against a known artifact.

This checks exact archive identity, the G4 receipt, selected raw frames and
their boot's lifecycle. It does not rerun QEMU or claim new gate acceptance.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import tempfile
import zipfile

from test_normal_desktop_qemu import READY, STOPPED, DURABLE_SHUTDOWN, verify_runtime

HEX64 = re.compile(r"[0-9a-f]{64}")
CAPTURE = re.compile(r"desktop-([01])-[A-Za-z0-9][A-Za-z0-9_.-]*\.ppm")
ROOT = re.compile(r"normal-desktop-artifacts/run-[A-Za-z0-9_-]+/g4-acceptance\.json")
PPM = re.compile(rb"^P6\s+([0-9]+)\s+([0-9]+)\s+255\s")
INDEX = "native-capture-index.json"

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

def receipt_evidence(raw: bytes, revision: str) -> list[str]:
    receipt=json.loads(raw,object_pairs_hook=unique_object)
    if not isinstance(receipt,dict) or receipt.get("gate")!="G4" or receipt.get("schema")!=1 or receipt.get("revision")!=revision:
        raise ValueError("wrong exact revision or G4 receipt")
    evidence=receipt.get("evidence")
    if not isinstance(evidence,list) or not all(isinstance(n,str) for n in evidence) or len(evidence)!=len(set(evidence)):
        raise ValueError("ambiguous G4 evidence index")
    return evidence


def boot_record(read, evidence: list[str], slot: str, *, indexed: bool) -> dict:
    prefix=f"desktop-{slot}"
    required={prefix+".serial.log",prefix+"-initial.ppm",prefix+"-startup-cost.json"}
    if not required<=set(evidence):
        raise ValueError("selected boot missing from G4 receipt")
    serial=read(prefix+".serial.log",8_100_000)
    ready=serial.find(READY.encode())
    stopped=serial.find(STOPPED.encode())
    armed=serial.find(DURABLE_SHUTDOWN.encode())
    if not 0<ready<armed<stopped<len(serial):
        raise ValueError("missing primary desktop lifecycle")
    boundary=serial.rfind(b"\n",0,armed)+1
    verify_runtime(serial,boundary)
    initial=read(prefix+"-initial.ppm",30_000_000)
    viewport=checked_frame(initial)[:2]
    result={"serial_sha256":hashlib.sha256(serial).hexdigest(),"viewport":list(viewport)}
    if indexed:
        result["initial_sha256"]=hashlib.sha256(initial).hexdigest()
        result["startup_sha256"]=hashlib.sha256(read(prefix+"-startup-cost.json",1_000_000)).hexdigest()
    return result


def capture_record(raw: bytes, name: str, boots: dict) -> dict:
    width,height,rgb=checked_frame(raw)
    if [width,height]!=boots[CAPTURE.fullmatch(name).group(1)]["viewport"]:
        raise ValueError("capture geometry differs from its boot")
    return {"sha256":hashlib.sha256(raw).hexdigest(),"rgb_sha256":rgb,
            "viewport":[width,height],"bytes":len(raw)}


def prepare_index(artifact_root: Path, revision: str, *, stage: Path | None=None) -> Path:
    """Index the original primary captures only, after successful G4 verification.

    Kept next to the immutable primary receipt, before unrelated gate fixtures
    run. This is scoped release evidence, not another acceptance check.
    """
    if not re.fullmatch(r"[0-9a-f]{40}",revision):
        raise ValueError("exact revision required")
    runs=[p for p in artifact_root.glob("run-*") if p.is_dir()]
    if len(runs)!=1 or runs[0].is_symlink():
        raise ValueError("expected one primary run directory")
    run,=runs
    if not ROOT.fullmatch(f"normal-desktop-artifacts/{run.name}/g4-acceptance.json"):
        raise ValueError("invalid primary run directory")
    destination=run/INDEX
    def read(name,max_size):
        path=run/name
        if path.is_symlink() or not path.is_file() or not 0<path.stat().st_size<=max_size:
            raise ValueError(f"unexpected artifact size or type: {name}")
        return path.read_bytes()
    receipt=read("g4-acceptance.json",100_000)
    evidence=receipt_evidence(receipt,revision)
    # The real G4 evidence is a flat set of retained filenames. Reject
    # paths or ambiguous names before any staging operation.
    if any(not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*",name) for name in evidence):
        raise ValueError("non-primary G4 evidence name")
    boots={slot:boot_record(read,evidence,slot,indexed=True) for slot in ("0","1")}
    names=sorted(p.name for p in run.iterdir() if CAPTURE.fullmatch(p.name))
    if len(names)>10_000 or any(not any(n.startswith(f"desktop-{slot}-") for n in names) for slot in boots):
        raise ValueError("missing or excessive primary captures")
    frames={name:capture_record(read(name,30_000_000),name,boots) for name in names}
    index={"schema":1,"revision":revision,"g4_receipt_sha256":hashlib.sha256(receipt).hexdigest(),
           "boots":boots,"captures":frames}
    # Publish a complete record atomically and never overwrite a prior
    # one. A staging or write failure cannot poison the later full artifact.
    encoded=(json.dumps(index,indent=2,sort_keys=True)+"\n").encode("utf-8")
    if len(encoded)>4_000_000:
        raise ValueError("native capture index exceeds audit size limit")
    temporary=None
    try:
        with tempfile.NamedTemporaryFile(dir=run,prefix=".native-index-",delete=False) as stream:
            temporary=Path(stream.name)
            stream.write(encoded)
        os.link(temporary,destination,follow_symlinks=False)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)
    if stage is not None:
        # Hard links avoid a multi-gigabyte duplicate of the already
        # retained framebuffer data. Only this primary run is included,
        # never the independent preview repeat or unrelated gate fixtures.
        target=stage/"normal-desktop-artifacts"/run.name
        target.mkdir(parents=True,exist_ok=False)
        for name in sorted(set(evidence)|set(names)|{"g4-acceptance.json",INDEX}):
            source=run/name
            if source.is_symlink() or not source.is_file() or source.stat().st_size<=0:
                raise ValueError(f"missing primary evidence: {name}")
            os.link(source,target/name,follow_symlinks=False)
    return destination


def audit(archive: Path, revision: str, digest: str, captures: list[str], *, require_index: bool=False) -> dict:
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
        receipt=read("g4-acceptance.json",100_000)
        evidence=receipt_evidence(receipt,revision)
        index=None
        if root+INDEX in names:
            index=json.loads(read(INDEX,4_000_000),object_pairs_hook=unique_object)
            primary={n[len(root):] for n in names if n.startswith(root) and CAPTURE.fullmatch(n[len(root):])}
            if (not isinstance(index,dict) or index.get("schema")!=1 or index.get("revision")!=revision
                    or index.get("g4_receipt_sha256")!=hashlib.sha256(receipt).hexdigest()
                    or not isinstance(index.get("captures"),dict) or set(index["captures"])!=primary
                    or not isinstance(index.get("boots"),dict) or set(index["boots"])!={"0","1"}):
                raise ValueError("wrong or incomplete native capture index")
        elif require_index:
            raise ValueError("native capture index required")
        slots=("0","1") if index is not None else sorted({CAPTURE.fullmatch(n).group(1) for n in captures})
        boots={slot:boot_record(read,evidence,slot,indexed=index is not None) for slot in slots}
        if index is not None and boots!=index["boots"]:
            raise ValueError("native capture index boot digest mismatch")
        results={}
        seen=set()
        for name in captures:
            raw=read(name,30_000_000)
            record=capture_record(raw,name,boots)
            if index is not None and record!=index["captures"].get(name):
                raise ValueError("native capture index frame digest mismatch")
            rgb=record["rgb_sha256"]
            if rgb in seen:
                raise ValueError("selected captures have identical RGB pixels")
            seen.add(rgb)
            results[name]={"member":root+name,**record}
        return {"schema":1,"revision":revision,"archive_sha256":digest,"g4_receipt":receipt_name,
                "scope":"selected primary QEMU frames and boot lifecycle; no new gate qualification",
                "indexed":index is not None,"boots":boots,"captures":results}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    mode=parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--archive",type=Path)
    mode.add_argument("--prepare-index",type=Path,metavar="ARTIFACT_ROOT")
    parser.add_argument("--revision",required=True)
    parser.add_argument("--sha256")
    parser.add_argument("--capture",action="append")
    parser.add_argument("--require-index",action="store_true")
    parser.add_argument("--stage",type=Path,help="new early-artifact directory (index preparation only)")
    args=parser.parse_args()
    try:
        if args.prepare_index is not None:
            if args.sha256 or args.capture or args.require_index:
                parser.error("index preparation does not take archive arguments")
            print(prepare_index(args.prepare_index,args.revision,stage=args.stage))
        else:
            if not args.sha256 or not args.capture or args.stage is not None:
                parser.error("archive audit requires digest and capture names")
            print(json.dumps(audit(args.archive,args.revision,args.sha256,args.capture,require_index=args.require_index),indent=2))
    except (AssertionError,ValueError,KeyError,OSError,zipfile.BadZipFile) as error:
        parser.exit(1,f"Invalid native capture evidence: {error}\n")

if __name__=="__main__":
    main()
