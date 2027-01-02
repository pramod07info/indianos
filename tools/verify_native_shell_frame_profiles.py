#!/usr/bin/env python3
"""Strict native shell host frame equivalence; never asserts guest evidence."""
from __future__ import annotations

import argparse
import json
from pathlib import Path

from compare_native_shell_profiles import VIEWPORTS, sha256_file


def frame_manifest(directory: Path, expected_per_view: int) -> dict[str, str]:
    """Require complete P6 frames and the same exact scenario set at both sizes."""
    if expected_per_view <= 0:
        raise ValueError("expected frame count must be positive")
    by_view = {view: set() for view in VIEWPORTS}
    manifest = {}
    for path in sorted(directory.glob("*.ppm")):
        if not path.is_file() or path.is_symlink():
            raise ValueError(f"not a regular frame: {path.name}")
        view, separator, scenario = path.stem.partition("-")
        if not separator or not scenario or view not in by_view:
            raise ValueError(f"unexpected frame identity: {path.name}")
        width, height = (int(part) for part in view.split("x"))
        expected_header = f"P6\n{width} {height}\n255\n".encode("ascii")
        with path.open("rb") as source:
            if source.read(len(expected_header)) != expected_header:
                raise ValueError(f"invalid PPM header: {path.name}")
        if path.stat().st_size != len(expected_header) + width * height * 3:
            raise ValueError(f"invalid PPM length: {path.name}")
        by_view[view].add(scenario)
        manifest[path.name] = sha256_file(path)
    if any(len(scenarios) != expected_per_view for scenarios in by_view.values()):
        raise ValueError("missing or extra frames for a required viewport")
    if len({frozenset(scenarios) for scenarios in by_view.values()}) != 1:
        raise ValueError("viewport scenario sets differ")
    return manifest


def compare_profiles(profiles: dict[str, Path], expected_per_view: int) -> dict:
    if len(profiles) < 2 or any(not name for name in profiles):
        raise ValueError("supply at least two distinct named profiles")
    result = None
    for profile, directory in profiles.items():
        current = frame_manifest(directory, expected_per_view)
        if result is None:
            result = current
        elif current != result:
            difference = sorted(set(result) ^ set(current) |
                                {name for name in result.keys() & current.keys()
                                 if result[name] != current[name]})
            raise ValueError(f"frame mismatch in {profile}: {difference[:5]}")
    return {"measurement": "native host framebuffer equivalence, not QEMU",
            "profiles": list(profiles), "viewports": list(VIEWPORTS),
            "expected_per_view": expected_per_view,
            "frame_count": len(result), "frames_sha256": result}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", action="append", required=True,
                        metavar="NAME=DIR")
    parser.add_argument("--expected-per-view", type=int, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    profiles = {}
    for value in args.profile:
        name, separator, path = value.partition("=")
        if not separator or not name or not path or name in profiles:
            parser.error("profile names must be distinct and specify a directory")
        profiles[name] = Path(path)
    receipt = compare_profiles(profiles, args.expected_per_view)
    args.output.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print(f"{receipt['frame_count']} exact host frames across {len(profiles)} profiles")


if __name__ == "__main__":
    main()
