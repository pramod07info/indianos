#!/usr/bin/env python3
"""Paired host scanline comparison; no guest latency or hardware claim."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile

DEFAULT_SCENARIOS = (
    "launcher-before", "focus-layout-switch-applied", "decimal-mode-exact",
    "calculator-large-overflow", "display-grid-fine", "app-search-large-query",
    "live-pointer-edges",
)
VIEWPORTS = ("640x480", "1280x800")


def expected_cases(scenarios: tuple[str, ...]) -> set[str]:
    if not scenarios or len(set(scenarios)) != len(scenarios):
        raise ValueError("provide distinct scenario names")
    if any(not name or "," in name or any(ch.isspace() for ch in name) for name in scenarios):
        raise ValueError("invalid scenario name")
    return {f"{size}-{scenario}" for size in VIEWPORTS for scenario in scenarios}


def parse_samples(output: str, expected: set[str]) -> dict[str, int]:
    measured: dict[str, int] = {}
    for line in output.splitlines():
        parts = line.split()
        if len(parts) != 2:
            raise ValueError(f"invalid benchmark line: {line!r}")
        name, raw = parts
        if name in measured or name not in expected:
            raise ValueError(f"duplicate or unexpected benchmark case: {name}")
        nanos = int(raw)
        if nanos <= 0:
            raise ValueError(f"nonpositive elapsed time: {name}")
        measured[name] = nanos
    if set(measured) != expected:
        raise ValueError(f"missing benchmark cases: {sorted(expected - set(measured))}")
    return measured


def summarize(baseline: list[dict[str, int]], candidate: list[dict[str, int]],
              expected: set[str]) -> tuple[list[dict[str, object]], float]:
    if len(baseline) != len(candidate) or len(baseline) < 3:
        raise ValueError("at least three complete paired runs are required")
    for sample in baseline + candidate:
        if set(sample) != expected or any(value <= 0 for value in sample.values()):
            raise ValueError("incomplete or invalid paired sample")
    rows = []
    for case in sorted(expected):
        first = statistics.median(sample[case] for sample in baseline)
        second = statistics.median(sample[case] for sample in candidate)
        rows.append({"case": case, "baseline_ns": first, "candidate_ns": second,
                     "change_pct": (second / first - 1) * 100})
    aggregate = ((sum(row["candidate_ns"] for row in rows) /
                  sum(row["baseline_ns"] for row in rows)) - 1) * 100
    return rows, aggregate


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def compare_frames(first: Path, second: Path) -> int:
    a = {p.name: p for p in first.glob("*.ppm") if p.is_file()}
    b = {p.name: p for p in second.glob("*.ppm") if p.is_file()}
    if not a or a.keys() != b.keys():
        raise ValueError("frame directories must contain the same nonempty frame set")
    for name, path in a.items():
        if sha256_file(path) != sha256_file(b[name]):
            raise ValueError(f"pixel output differs: {name}")
    return len(a)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", required=True, type=Path)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--frames", type=int, default=120)
    parser.add_argument("--pairs", type=int, default=7)
    parser.add_argument("--scenario", action="append")
    parser.add_argument("--baseline-frames", type=Path)
    parser.add_argument("--candidate-frames", type=Path)
    args = parser.parse_args()
    if not 1 <= args.frames <= 240 or not 3 <= args.pairs <= 15:
        parser.error("frames must be 1–240 and pairs must be 3–15")
    if bool(args.baseline_frames) != bool(args.candidate_frames):
        parser.error("supply both frame directories, or neither")
    scenarios = tuple(args.scenario or DEFAULT_SCENARIOS)
    expected = expected_cases(scenarios)
    files = {name: path.resolve(strict=True) for name, path in
             (("baseline", args.baseline), ("candidate", args.candidate))}
    same_frames = None
    if args.baseline_frames:
        same_frames = compare_frames(args.baseline_frames, args.candidate_frames)
    env = dict(os.environ, INDIANOS_NATIVE_BENCHMARK_FILTER=",".join(scenarios),
               INDIANOS_NATIVE_BENCHMARK_FRAMES=str(args.frames))
    samples: dict[str, list[dict[str, int]]] = {"baseline": [], "candidate": []}
    with tempfile.TemporaryDirectory() as directory:
        for pair in range(args.pairs):
            order = ("baseline", "candidate") if pair % 2 == 0 else ("candidate", "baseline")
            for name in order:
                output = subprocess.check_output([str(files[name]), directory, "--benchmark"],
                                                 env=env, text=True, timeout=180)
                samples[name].append(parse_samples(output, expected))
    rows, aggregate = summarize(samples["baseline"], samples["candidate"], expected)
    report = {
        "measurement": "host-only production shell scanline renderer; blank client surfaces",
        "host_architecture": platform.machine(),
        "binaries_sha256": {name: sha256_file(path) for name, path in files.items()},
        "frames_per_sample": args.frames, "pairs": args.pairs, "scenarios": scenarios,
        "identical_frames": same_frames, "samples": samples, "median_cases": rows,
        "aggregate_change_pct": aggregate,
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(f"{len(rows)} cases; {args.pairs} pairs; aggregate median change {aggregate:+.2f}%")
    if same_frames is not None:
        print(f"Byte-identical full host frames: {same_frames}")


if __name__ == "__main__":
    main()
