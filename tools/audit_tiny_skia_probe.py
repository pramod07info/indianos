#!/usr/bin/env python3
"""Validate local candidate observations, not an ELF, guest or release receipt."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import statistics
import tomllib

METHODS = ("scalar_rect", "candidate_rect", "candidate_rounded")
FRAMES = 300
ROUNDS = 5
CALLER_BYTES = 320 * 240 * 4
BENCH = re.compile(r"round=(\d+) method=(\w+) frames=(\d+) elapsed_ns=(\d+) scope=host_clear_and_draw")
HEAP = re.compile(r"method=(\w+) frames=(\d+) caller_buffer_bytes=(\d+) temporary_peak_requested_bytes=(\d+) alloc_calls=(\d+) free_calls=(\d+) retained_requested_bytes=(\d+)")


def audit(lock: bytes, tree: str, benchmark: str, heap: str, archive: bytes) -> dict:
    packages = tomllib.loads(lock.decode("utf-8"))["package"]
    if [(p["name"], p["version"]) for p in packages if p["name"] == "tiny-skia"] != [("tiny-skia", "0.12.0")]:
        raise ValueError("candidate version is not pinned")
    if any(p["name"] == "png" for p in packages):
        raise ValueError("PNG dependency unexpectedly present")
    if 'tiny-skia feature "no-std-float"' not in tree or 'tiny-skia-path feature "no-std-float"' not in tree:
        raise ValueError("missing no-std-float closure")
    if re.search(r'tiny-skia(?:-path)? feature "(?:std|simd|png-format|default)"', tree):
        raise ValueError("unexpected candidate default host feature")
    if not archive.startswith(b"!<arch>\n"):
        raise ValueError("target input is not an rlib archive")

    samples = {}
    for line in benchmark.splitlines():
        if not line.startswith("round="):
            continue
        match = BENCH.fullmatch(line)
        if not match:
            raise ValueError("invalid benchmark observation")
        round_id, method, frames, elapsed = match.groups()
        key = (int(round_id), method)
        if key in samples or method not in METHODS or int(frames) != FRAMES or int(elapsed) <= 0:
            raise ValueError("duplicate or invalid timing")
        samples[key] = int(elapsed)
    if set(samples) != {(i, method) for i in range(ROUNDS) for method in METHODS}:
        raise ValueError("incomplete benchmark matrix")

    heaps = {}
    for line in heap.splitlines():
        if not line.startswith("method="):
            continue
        match = HEAP.fullmatch(line)
        if not match:
            raise ValueError("invalid requested-byte observation")
        method, *values = match.groups()
        frames, caller, peak, allocs, frees, retained = map(int, values)
        if method in heaps or method not in METHODS or frames != FRAMES or caller != CALLER_BYTES or allocs != frees or retained != 0:
            raise ValueError("incorrect heap accounting")
        if method == "candidate_rounded" and not (peak > 0 and allocs > 0):
            raise ValueError("missing rounded-path allocations")
        if method != "candidate_rounded" and (peak != 0 or allocs != 0):
            raise ValueError("integer rectangle allocation changed")
        heaps[method] = {"peak_temporary_requested_bytes":peak, "alloc_calls":allocs,
                         "free_calls":frees, "retained_requested_bytes":retained}
    if set(heaps) != set(METHODS):
        raise ValueError("incomplete heap matrix")

    return {
        "scope":"local host observations and target rlib archive; not linked ELF, guest execution, physical latency, or release qualification",
        "candidate":"tiny-skia 0.12.0; no-std-float",
        "lock_sha256":hashlib.sha256(lock).hexdigest(),
        "target_archive_sha256":hashlib.sha256(archive).hexdigest(),
        "target_archive_bytes":len(archive),
        "caller_buffer_bytes":CALLER_BYTES,
        "methods":{method:{
            "host_clear_and_draw_ns": [samples[i,method] for i in range(ROUNDS)],
            "median_ns": int(statistics.median(samples[i,method] for i in range(ROUNDS))),
            **heaps[method],
        } for method in METHODS},
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("lock", "tree", "benchmark", "heap", "target"):
        parser.add_argument("--"+option, required=True, type=Path)
    args = parser.parse_args()
    result = audit(args.lock.read_bytes(), args.tree.read_text(), args.benchmark.read_text(),
                   args.heap.read_text(), args.target.read_bytes())
    print(json.dumps(result, indent=2, sort_keys=True))

if __name__ == "__main__":
    main()
