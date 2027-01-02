#!/usr/bin/env python3
"""Verify exact host Notes page records, including legitimate blank rows.

A record contains four length-prefixed ASCII fields, a three-row document
face mask, and three little-endian u32 selection masks. No guest claim.
"""
import argparse
import hashlib
import json
from pathlib import Path

def parse(data: bytes) -> int:
    offset = count = 0
    while offset < len(data):
        lengths = []
        for row in range(4):
            if offset >= len(data):
                raise ValueError("incomplete native Notes page")
            length = data[offset]
            offset += 1
            if length > 22 or (row in (0, 3) and length == 0) or offset + length > len(data):
                raise ValueError("invalid native Notes field length")
            text = data[offset:offset + length]
            if any(not 32 <= byte <= 126 for byte in text):
                raise ValueError("nonprintable native Notes field")
            offset += length
            lengths.append(length)
        if offset + 13 > len(data):
            raise ValueError("incomplete native Notes mask record")
        face = data[offset]
        if face & ~7:
            raise ValueError("invalid native Notes document face")
        offset += 1
        for row in range(3):
            mask = int.from_bytes(data[offset:offset + 4], "little")
            offset += 4
            # Bit 0 is the row marker. A hard LF may occupy the next blank
            # cell, but never select another row or a non-document field.
            if (mask & 1 or mask >> 22 or
                (mask and (row == 0 or not face & (1 << row) or
                           not lengths[row] or mask >> min(22, lengths[row] + 1)))):
                raise ValueError("invalid native Notes selection mask")
        count += 1
    if count == 0:
        raise ValueError("empty native Notes page contract")
    return count

def compare(baseline: bytes, candidate: bytes, expected: int) -> dict:
    count = parse(baseline)
    if count != expected or parse(candidate) != expected:
        raise ValueError("incomplete native Notes page coverage")
    if baseline != candidate:
        raise ValueError("native Notes page records differ")
    return {"records": count, "bytes": len(baseline),
            "sha256": hashlib.sha256(baseline).hexdigest()}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--expected-records", type=int, required=True)
    args = parser.parse_args()
    try:
        print(json.dumps(compare(args.baseline.read_bytes(), args.candidate.read_bytes(),
                                 args.expected_records), sort_keys=True))
    except (OSError, ValueError) as exc:
        parser.error(str(exc))

if __name__ == "__main__":
    main()
