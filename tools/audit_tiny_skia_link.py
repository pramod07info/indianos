#!/usr/bin/env python3
"""Verify both link-only geometry candidates against the unchanged ELF cap."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

CAP = 128
CHECK = Path(__file__).resolve().parents[1] / "experiments/slint-panel/check_elf.py"
LAYOUT = re.compile(r"(?m)^.+: (\d+) load segments; (\d+) image pages \((\d+) KiB\) \+ (\d+) stack pages = (\d+)/(\d+); 0 unresolved imports$")


def validate(result: subprocess.CompletedProcess, *, expect_over: bool) -> dict:
    match = LAYOUT.search(result.stdout)
    if not match:
        raise ValueError("ELF checker did not report a valid static image")
    segments, image, kib, stack, total, cap = map(int, match.groups())
    if not segments or kib != image * 4 or stack != 16 or total != image + stack or cap != CAP:
        raise ValueError("inconsistent page accounting or changed production cap")
    over = total > CAP
    if expect_over:
        if not over or result.returncode == 0 or result.stderr.strip() != "exceeds image plus stack page limit":
            raise ValueError("full raster did not fail solely on the existing page limit")
    elif over or result.returncode != 0 or result.stderr.strip():
        raise ValueError("clipped raster did not pass the unchanged ELF checker")
    return {"load_segments":segments,"image_pages":image,"stack_pages":stack,
            "total_pages":total,"cap_pages":cap,"fits":not over,
            "unresolved_imports":0}


def inspect(path: Path, *, expect_over: bool) -> dict:
    result = subprocess.run([sys.executable, str(CHECK), str(path)],
                            capture_output=True, text=True, check=False)
    return {
        **validate(result, expect_over=expect_over),
        "sha256":hashlib.sha256(path.read_bytes()).hexdigest(),
    }


def audit(full: Path, tile: Path) -> dict:
    large = inspect(full, expect_over=True)
    clipped = inspect(tile, expect_over=False)
    if large["sha256"] == clipped["sha256"] or clipped["total_pages"] >= large["total_pages"]:
        raise ValueError("same binary or no mapped page reduction")
    return {"scope":"link-only inspection; no guest execution, hardware, or runtime qualification",
            "full_raster":large,"clipped_raster":clipped,
            "mapped_pages_saved":large["image_pages"]-clipped["image_pages"]}


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--full",type=Path,required=True)
    parser.add_argument("--tile",type=Path,required=True)
    args=parser.parse_args()
    print(json.dumps(audit(args.full,args.tile),indent=2,sort_keys=True))
