#!/usr/bin/env python3
"""Verify equal length-prefixed native desktop field receipts from two builds.

These are exact host text fields, not framebuffer captures or guest evidence.
"""
import argparse
import hashlib
import json
from pathlib import Path

FIELD_COUNT = 7
FIELD_WIDTH = 22


def parse_receipt(data: bytes, field_count: int = FIELD_COUNT) -> int:
    if field_count not in (4, FIELD_COUNT):
        raise ValueError("unsupported native field count")
    offset = count = 0
    while offset < len(data):
        size = data[offset]
        offset += 1
        if not 1 <= size <= FIELD_WIDTH or offset + size > len(data):
            raise ValueError("invalid field length or incomplete receipt")
        body = data[offset:offset + size]
        if any(not 32 <= ch <= 126 for ch in body):
            raise ValueError("non-printable native field")
        offset += size
        count += 1
    if count == 0 or count % field_count:
        raise ValueError("empty or partial native field set")
    return count // field_count


def compare(left: bytes, right: bytes, expected_count: int | None = None, field_count: int = FIELD_COUNT) -> dict:
    count = parse_receipt(left, field_count)
    if expected_count is not None and count != expected_count:
        raise ValueError(f"expected {expected_count} complete native field sets, got {count}")
    if parse_receipt(right, field_count) != count or left != right:
        raise ValueError("native field receipts differ")
    return {"field_sets": count, "bytes": len(left),
            "sha256": hashlib.sha256(left).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--expected-field-sets", type=int, help="reject equal but incomplete coverage")
    parser.add_argument("--fields-per-set", type=int, choices=(4, FIELD_COUNT), default=FIELD_COUNT)
    args = parser.parse_args()
    try:
        print(json.dumps(compare(args.baseline.read_bytes(), args.candidate.read_bytes(), args.expected_field_sets, args.fields_per_set), sort_keys=True))
    except (OSError, ValueError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
