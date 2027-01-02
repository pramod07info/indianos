#!/usr/bin/env python3
"""Strict exact host command-ranking receipt comparison, no guest claim."""
import argparse
import hashlib
import json
import re
from pathlib import Path

# The native route table currently contains 32 authoritative commands.
NATIVE_ROUTES = 32

def parse(data: bytes) -> int:
    text = data.decode("ascii")
    if not text.endswith("\n"):
        raise ValueError("incomplete command receipt")
    lines = iter(text.splitlines())
    seen = set()
    def take():
        try:
            return next(lines)
        except StopIteration as exc:
            raise ValueError("incomplete command receipt") from exc
    for header in lines:
        fields = header.split("|")
        if len(fields) != 8 or fields[0] != "Q" or len(fields[1]) > 16:
            raise ValueError("invalid query header")
        query, scope, matching, order, aliases, rejected, count = fields[1], *map(int, fields[2:])
        key = (query, scope, matching, order, aliases, rejected)
        if (key in seen or scope not in range(3) or matching not in range(3)
            or order not in range(3) or aliases not in (0,1) or rejected not in (0,1)
            or count not in range(NATIVE_ROUTES + 1) or (rejected and count)):
            raise ValueError("duplicate or invalid ranking state")
        seen.add(key)
        for _ in range(3):
            if not take().startswith("NEXT|"):
                raise ValueError("missing filter preview")
        if not take().startswith("RELAX|"):
            raise ValueError("missing recovery plan")
        pages = (count+3)//4
        ids = set()
        for page in range(max(1,pages)):
            status = take()
            match = re.fullmatch(r"PAGE\|(\d+) RESULTS\s+(\d)/(\d)\s*",status)
            if not match or tuple(map(int,match.groups())) != (count,page+1 if count else 0,pages):
                raise ValueError("incorrect page coverage")
            for slot in range(4):
                row = take().split("|")
                visible = page*4+slot < count
                if not visible:
                    if row != ["ROW","NONE"]:
                        raise ValueError("phantom row beyond result count")
                    continue
                if (len(row)!=6 or row[0]!="ROW" or not row[1].isdigit()
                    or int(row[1]) not in range(NATIVE_ROUTES) or row[1] in ids
                    or not row[2] or row[3] not in ("APP","VIEW") or not row[4]
                    or row[5] not in ("NO QUERY","EXACT MATCH","PREFIX MATCH","TITLE MATCH","ALIAS MATCH","TYPE MATCH","MIXED MATCH")):
                    raise ValueError("invalid, empty or duplicate route")
                ids.add(row[1])
        if len(ids)!=count or take()!="END":
            raise ValueError("incomplete ranking state")
    if not seen:
        raise ValueError("empty command-ranking receipt")
    return len(seen)

def compare(baseline: bytes, candidate: bytes, expected: int) -> dict:
    if parse(baseline)!=expected or parse(candidate)!=expected:
        raise ValueError("incomplete command-ranking coverage")
    if baseline!=candidate:
        raise ValueError("native command-ranking receipts differ")
    return {"states":expected,"bytes":len(baseline),"sha256":hashlib.sha256(baseline).hexdigest()}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline",type=Path);parser.add_argument("candidate",type=Path)
    parser.add_argument("--expected-states",required=True,type=int)
    args=parser.parse_args()
    try:
        print(json.dumps(compare(args.baseline.read_bytes(),args.candidate.read_bytes(),args.expected_states),sort_keys=True))
    except (OSError,ValueError) as exc:
        parser.error(str(exc))

if __name__=="__main__":
    main()
