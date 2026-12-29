#!/usr/bin/env python3
"""Independently audit the downloaded two-boot timed Slint QEMU artifact.

A successful audit verifies the downloaded evidence, not the CI conclusion or
a new guest execution. Supply the expected revision and GitHub artifact digest.
"""
from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
import re
import statistics
import zipfile
from pathlib import Path

from test_slint_panel_qemu import (
    REJECTED_UPDATE, TIMER_CALLBACK, interaction_observations, interaction_sample,
    verify_heap_recovery, verify_panel, verify_rejected_surface,
)
from test_normal_desktop_qemu import frame_region, text_field_bounds, verify_text_pixels

HEX64 = re.compile(r"[0-9a-f]{64}")
ACTIONS = {f"slint-{kind}-{index}.ppm" for kind in ("keyboard", "pointer") for index in range(3)}
INTERACTIONS = ACTIONS | {f"slint-{name}.ppm" for name in
                         ("canceled-gesture", "outside-gesture", "focus-loss")}
ISOLATION = {f"slint-isolation-{name}.ppm" for name in
             ("draft-before", "draft-restored", "keyboard-in-files", "pointer-in-files", "files-restored")}
TIMERS = {f"slint-timer-{name}.ppm" for name in
          ("armed", "complete", "rearmed", "cancel", "after-cancel-armed", "after-cancel-complete")}


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def checked_frame(raw: bytes, digest: str, geometry: tuple[int, int]) -> tuple[int, int, bytes]:
    if not HEX64.fullmatch(digest) or sha256(raw) != digest:
        raise AssertionError("screenshot digest mismatch")
    header = re.match(rb"^P6\s+(\d+)\s+(\d+)\s+255\s", raw)
    if not header or tuple(map(int, header.groups())) != geometry:
        raise AssertionError("screenshot viewport differs from receipt")
    pixels = raw[header.end():]
    if len(pixels) != geometry[0] * geometry[1] * 3:
        raise AssertionError("incomplete or overlong screenshot")
    return *geometry, pixels


def exact_hash_map(mapping: dict, expected: set[str]) -> dict:
    if not isinstance(mapping, dict) or set(mapping) != expected or not all(isinstance(h, str) and HEX64.fullmatch(h) for h in mapping.values()):
        raise AssertionError("missing, unexpected or invalid screenshot receipt")
    return mapping


def check_serial_lifecycle(serial: list[bytes]) -> None:
    verify_heap_recovery(serial, timed=True)
    stop = b"IndianOS: Slint opt-in clock stopped"
    shutdown = b"IndianOS normal desktop: services stopped and resources reclaimed"
    # This kernel can emit the two shutdown strings in the same serial line.
    # Accept only the exact concatenation or two exact adjacent records.
    stopped = serial.count(stop + shutdown) == 1 and stop not in serial and shutdown not in serial
    separate = (serial.count(stop) == 1 and serial.count(shutdown) == 1
                and serial.index(shutdown) == serial.index(stop) + 1
                and stop + shutdown not in serial)
    if serial.count(REJECTED_UPDATE) != 1 or serial.count(TIMER_CALLBACK) != 2 or not (stopped or separate):
        raise AssertionError("missing or repeated guest lifecycle receipt")


def audit_boot(z: zipfile.ZipFile, prefix: str, revision: str) -> dict:
    receipt = json.loads(z.read(prefix + "receipt.json"))
    if receipt["revision"] != revision or receipt["slot"] != {"pid": 2, "window": 1, "compositor_pid": 4}:
        raise AssertionError("incorrect guest revision or slot")
    geometry = tuple(receipt["framebuffer_size"])
    if geometry not in ((640, 480), (1280, 800)):
        raise AssertionError("unsupported receipt viewport")
    if receipt["bounded_heap_pressure_recovered"] is not True:
        raise AssertionError("missing timed heap recovery receipt")
    timing = receipt["timed_updates"]
    if (timing["clock"] != "guest-irq-100hz" or timing["clock_stopped"] is not True
            or timing["callbacks"] != 2 or len(timing["elapsed_ticks"]) != 2
            or any(type(tick) is not int or tick < 250 for tick in timing["elapsed_ticks"])):
        raise AssertionError("invalid timed lifecycle receipt")
    hashes = {
        **exact_hash_map(receipt["interaction_frame_sha256"], INTERACTIONS),
        **exact_hash_map(receipt["busy_terminal_isolation_frame_sha256"], ISOLATION),
        **exact_hash_map(timing["frame_sha256"], TIMERS),
        "slint-panel.ppm": receipt["framebuffer_sha256"],
        "slint-rejected-update.ppm": receipt["rejected_update_frame_sha256"],
    }
    frames = {name: checked_frame(z.read(prefix + name), digest, geometry)
              for name, digest in hashes.items()}
    verify_panel(frames["slint-panel.ppm"])
    verify_rejected_surface(frames["slint-panel.ppm"], frames["slint-rejected-update.ppm"])
    verify_panel(frames["slint-rejected-update.ppm"])
    for name in INTERACTIONS:
        verify_panel(frames[name], active=name.startswith("slint-keyboard-"))
    verify_panel(frames["slint-isolation-keyboard-in-files.ppm"], active=True)
    verify_panel(frames["slint-isolation-pointer-in-files.ppm"])
    verify_panel(frames["slint-isolation-files-restored.ppm"])
    before, after = (frames[f"slint-isolation-draft-{state}.ppm"] for state in ("before", "restored"))
    verify_text_pixels(before, "terminal", "CAT A", (24, 0))
    verify_text_pixels(after, "terminal", "CAT A", (24, 0))
    x, y, count = text_field_bounds(before, "terminal")
    bounds = (x, y, x + count, y + 14)
    if frame_region(before, bounds) != frame_region(after, bounds):
        raise AssertionError("unrelated Terminal draft pixels changed")
    timer_colors = {"armed": b"\xff\x00\xff", "complete": b"\xff\xff\xff",
                    "rearmed": b"\xff\x00\xff", "cancel": b"\x00\xff\xff",
                    "after-cancel-armed": b"\xff\x00\xff", "after-cancel-complete": b"\xff\xff\xff"}
    for phase, color in timer_colors.items():
        if frame_region(frames[f"slint-timer-{phase}.ppm"], (164, 169, 194, 173)) != color * 120:
            raise AssertionError("timer screenshot state mismatch")
    performance = receipt["interaction_performance"]
    samples = performance["samples"]
    if performance["clock"] != "host-monotonic-ns":
        raise AssertionError("unknown action observation clock")
    interaction_observations(samples, hashes)
    for sample in samples:
        checked = interaction_sample(sample["action"], 0, sample["dispatch_to_verified_publication_ns"],
                                     sample["dispatch_to_verified_capture_ns"], sample["pid4_frame_work"],
                                     sample["frame_sha256"], geometry)
        if checked != sample:
            raise AssertionError("invalid action measurement semantics")
    serial = z.read(prefix + "slint-panel.serial.log").replace(b"\r", b"").splitlines()
    check_serial_lifecycle(serial)
    available = Counter(serial)
    for sample in samples:
        for record in sample["pid4_frame_work"]:
            if any(type(record[key]) is not int or record[key] <= 0 for key in ("cycles", "calls", "pixels")):
                raise AssertionError("invalid frame work value")
            line = ("IndianOS user: desktop PID4 frame metrics "
                    f"cycles=0x{record['cycles']:016x} calls=0x{record['calls']:016x} "
                    f"pixels=0x{record['pixels']:016x}").encode()
            if available[line] <= 0:
                raise AssertionError("action work observation missing in serial")
            available[line] -= 1
    return {"frames": len(frames), "geometry": geometry, "timer_ticks": timing["elapsed_ticks"],
            "heap_recovered": True, "rejected_client_preserved": True, "draft_pixels_preserved": True,
            "host_observations": {
                kind: {
                    key: statistics.median(s[key] for s in samples if s["action"].startswith(kind))
                    for key in ("dispatch_to_verified_publication_ns", "dispatch_to_verified_capture_ns")
                } for kind in ("keyboard", "pointer")
            }, "pointer_parking_target": performance.get("pointer_parking_target", "old far-edge path")}


def audit(path: Path, revision: str, digest: str) -> dict:
    if not re.fullmatch(r"[0-9a-f]{40}", revision) or not HEX64.fullmatch(digest):
        raise AssertionError("an exact revision and artifact SHA-256 are required")
    if sha256(path.read_bytes()) != digest:
        raise AssertionError("archive digest mismatch")
    with zipfile.ZipFile(path) as z:
        files = z.infolist()
        if len(files) > 100 or len(set(z.namelist())) != len(files) or sum(f.file_size for f in files) > 200_000_000:
            raise AssertionError("unexpected or ambiguous artifact contents")
        if z.testzip() is not None:
            raise AssertionError("artifact ZIP integrity failure")
        return {"revision": revision, "artifact_sha256": digest,
                "first_boot": audit_boot(z, "", revision),
                "repeat_boot": audit_boot(z, "repeat-boot/", revision)}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifact", type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--sha256", required=True)
    args = parser.parse_args()
    print(json.dumps(audit(args.artifact, args.revision, args.sha256), indent=2))


if __name__ == "__main__":
    main()
