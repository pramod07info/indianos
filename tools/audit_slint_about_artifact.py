#!/usr/bin/env python3
"""Replay downloaded Settings-card QEMU receipts without starting a new guest."""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import tempfile
import zipfile

from audit_slint_panel_artifact import HEX64, checked_frame, exact_hash_map, sha256
from test_normal_desktop_qemu import retained_service, executable_bytes, unique_symbol
from test_slint_about_qemu import (
    OPENS, VIEWPORTS, verify_card, verify_display, verify_shortcuts_card,
    verify_samples, recovery_card_frame_work, verify_transient_restart, verify_recovery_pressure,
    verify_boot_windows, verify_text_pixels, color_at, ABOUT_POINTER_CAPTURES, verify_about_pointer_journey,
)

RECOVERY = "pid4-recovery/"
HEALTHY = {
    "01-native-desktop.ppm", "02-slint-about.ppm", "03-slint-about-reopened.ppm",
    "04-native-about-high-contrast.ppm", "05-native-desktop-restored.ppm",
    "06-slint-shortcuts.ppm", "07-native-input-practice.ppm",
    "08-slint-shortcuts-returned.ppm", "11-native-shortcuts-high-contrast.ppm",
    "12-slint-display-cold.ppm", "13-display-back-to-settings.ppm",
    "15-native-display-high-contrast.ppm", "slint-about.serial.log",
} | {f"{prefix}{i}{suffix}.ppm" for i in range(2) for prefix, suffix in
     (("09-switch-", "-about"), ("10-switch-", "-shortcuts"), ("14-display-reopened-", ""))}
REQUIRED_RECOVERY = {RECOVERY + name for name in (
    "native-files-before-replacement.ppm", "native-files-after-replacement.ppm",
    "slint-about-before-replacement.ppm", "slint-about-after-replacement.ppm",
    "transient-compositor.serial.log", "transient-compositor-debugger.log",
    "transient-compositor-before-fault.ppm", "transient-compositor-restarted.ppm",
    "transient-compositor-saved-readback.ppm",
)}
SOURCE_ROOT = RECOVERY + "transient-compositor-sources/"
SOURCE_FILES = {SOURCE_ROOT + name for name in ("kernel.elf", "initramfs.img", "compositor.elf")}


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise AssertionError("duplicate receipt key")
        result[key] = value
    return result


def portable_content_digest(hashes: dict[str, str]) -> str:
    """Hash the exact ordered filename/member-byte identities, not ZIP encoding."""
    if not hashes or any(not isinstance(name,str) or not isinstance(value,str)
                         or not HEX64.fullmatch(value) for name,value in hashes.items()):
        raise AssertionError("invalid portable source content hash map")
    return sha256(json.dumps(sorted(hashes.items()),separators=(",",":"),
                             ensure_ascii=True).encode("ascii"))


def recovery_source_identity(receipt: dict, source: dict[str, bytes], debugger: bytes) -> tuple[dict, bool]:
    """Bind retained debugger evidence to the actual archived ELF and initramfs."""
    if set(source) != SOURCE_FILES or any(not value for value in source.values()):
        raise AssertionError("missing exact recovery source bundle")
    hashes = {name: sha256(raw) for name, raw in source.items()}
    indexed = "pid4_recovery_source_sha256" in receipt
    if indexed and exact_hash_map(receipt["pid4_recovery_source_sha256"], SOURCE_FILES) != hashes:
        raise AssertionError("recovery source digest mismatch")
    compositor = source[SOURCE_ROOT + "compositor.elf"]
    if retained_service(source[SOURCE_ROOT + "initramfs.img"], b"/bin/compositor") != compositor:
        raise AssertionError("retained compositor differs from initramfs service")
    addresses = re.findall(rb"^kernel ACTIVE_PROCESS=(0x[0-9a-f]+); compositor ROW=(0x[0-9a-f]+)$", debugger, re.M)
    codes = re.findall(rb"^expected code=([0-9a-f]{16}); injection RIP=(0x[0-9a-f]+)$", debugger, re.M)
    if len(addresses) != 1 or len(codes) != 1:
        raise AssertionError("ambiguous debugger source addresses or code")
    active, target = (int(value, 16) for value in addresses[0])
    if executable_bytes(compositor, target, 8).hex().encode() != codes[0][0]:
        raise AssertionError("debugger code differs from retained compositor")
    with tempfile.TemporaryDirectory(prefix="indianos-source-audit-") as temp:
        kernel_path, compositor_path = Path(temp) / "kernel.elf", Path(temp) / "compositor.elf"
        kernel_path.write_bytes(source[SOURCE_ROOT + "kernel.elf"])
        compositor_path.write_bytes(compositor)
        if (unique_symbol("nm", kernel_path, ("user_runtime::ACTIVE_PROCESS",)) != active
                or unique_symbol("nm", compositor_path, ("indianos_desktop_frame_row",)) != target):
            raise AssertionError("debugger addresses differ from retained ELF symbols")
    return {"sha256": hashes, "kernel_active_process": hex(active), "compositor_frame_row": hex(target),
            "expected_executable_bytes": codes[0][0].decode()}, indexed


FRAME_SCOPE = "guest whole-frame counter; includes rendering and upload, not isolated Slint time or physical latency"
RECOVERY_SCOPE = "opt-in PID4 replacement and About reopen; no active Slint gesture fault"


def compare_measurements(receipt: dict, serial: bytes, geometry: tuple[int, int]) -> dict:
    actual = verify_samples(serial, geometry, require_pressure="pid4_heap_pressure" in receipt)
    for key, expected in {
        "open_close_cycles": OPENS, "shortcuts_open_close_cycles": OPENS,
        "card_round_trips": 2, "display_open_close_cycles": 3,
        "retained_heap_bytes": actual["About"],
        "shortcuts_retained_heap_bytes": actual["Shortcuts"],
        "slint_peak_heap_bytes": actual["Peak"],
        "cold_display_frame_cycles": actual["ColdFrame"],
        "max_warm_display_frame_cycles": actual["WarmFrame"],
        "settings_card_frame_work": actual["CardFrameWork"],
        "settings_card_frame_scope": FRAME_SCOPE,
        "pid4_recovery_scope": RECOVERY_SCOPE,
    }.items():
        if receipt.get(key) != expected:
            raise AssertionError(f"receipt disagrees with replayed {key}")
    if "Pressure" in actual and receipt.get("pid4_heap_pressure") != actual["Pressure"]:
        raise AssertionError("receipt disagrees with replayed PID4 heap pressure")
    return actual


def compare_recovery_measurements(receipt: dict, serial: bytes, boundary: int, geometry: tuple[int, int]) -> tuple[dict, bool]:
    actual = recovery_card_frame_work(serial, boundary, geometry)
    recorded = "pid4_recovery_frame_work" in receipt
    if recorded and receipt["pid4_recovery_frame_work"] != actual:
        raise AssertionError("receipt disagrees with replayed recovery frame work")
    pressure = verify_recovery_pressure(serial, boundary, required="pid4_recovery_heap_pressure" in receipt)
    if pressure is not None and receipt.get("pid4_recovery_heap_pressure") != pressure:
        raise AssertionError("receipt disagrees with replayed recovery heap pressure")
    return actual, recorded


def fault_boundary(debugger: bytes) -> int:
    matches = re.findall(rb"^G4 fault serial boundary: ([1-9][0-9]*)$", debugger, re.MULTILINE)
    if len(matches) != 1:
        raise AssertionError("missing unique recovery fault boundary")
    return int(matches[0])


def audit(path: Path, revision: str, digest: str, viewport: str) -> dict:
    if not re.fullmatch(r"[0-9a-f]{40}", revision) or not HEX64.fullmatch(digest):
        raise AssertionError("exact revision and artifact digest required")
    geometry = VIEWPORTS[viewport]
    if path.stat().st_size > 100_000_000 or sha256(path.read_bytes()) != digest:
        raise AssertionError("archive digest or size mismatch")
    with zipfile.ZipFile(path) as z:
        files = z.infolist()
        names = set(z.namelist())
        if len(files) > 100 or len(names) != len(files) or sum(f.file_size for f in files) > 200_000_000:
            raise AssertionError("unexpected or ambiguous artifact contents")
        if z.testzip() is not None:
            raise AssertionError("artifact ZIP integrity failure")
        receipt_raw = z.read("receipt.json")
        receipt = json.loads(receipt_raw, object_pairs_hook=unique_object)
        if receipt.get("revision") != revision or receipt.get("viewport") != viewport:
            raise AssertionError("receipt revision or viewport mismatch")
        for key in ("iso_sha256", "disk_sha256"):
            if not isinstance(receipt.get(key), str) or not HEX64.fullmatch(receipt[key]):
                raise AssertionError(f"invalid {key}")
        healthy = {name for name in names if "/" not in name and name.endswith((".ppm", ".log"))}
        # Older receipts lacked the final unobstructed Files capture. Do not
        # award that proof to those artifacts; require and verify it if present.
        final_files = "06-native-files-restored.ppm"
        pointer_indexed = "about_pointer_journey" in receipt
        expected_healthy = HEALTHY | {final_files} | set(ABOUT_POINTER_CAPTURES)
        if (pointer_indexed and healthy != expected_healthy) or (
            not pointer_indexed and healthy not in (HEALTHY, HEALTHY | {final_files})
        ):
            raise AssertionError("unexpected healthy capture inventory")
        recovery = {name for name in names if name.startswith(RECOVERY)
                    and "/" not in name[len(RECOVERY):] and name.endswith((".ppm", ".log"))}
        if not REQUIRED_RECOVERY <= recovery:
            raise AssertionError("missing essential recovery capture")
        # Local shutil archives include directory entries; only regular file
        # members may carry evidence. Reject any unaccounted-for payload.
        regular = {entry.filename for entry in files if not entry.is_dir()}
        if regular != healthy | recovery | SOURCE_FILES | {"receipt.json"}:
            raise AssertionError("unexpected recovery source or unindexed payload")
        hashes = {**exact_hash_map(receipt["evidence_sha256"], healthy),
                  **exact_hash_map(receipt["pid4_recovery_evidence_sha256"], recovery)}

        def evidence(name):
            raw = z.read(name)
            if sha256(raw) != hashes[name]:
                raise AssertionError(f"evidence digest mismatch: {name}")
            return raw

        def frame(name):
            return checked_frame(evidence(name), hashes[name], geometry)

        for name in hashes:
            if name.endswith(".ppm"):
                frame(name)
            else:
                evidence(name)
        verify_boot_windows(frame("01-native-desktop.ppm"))
        for name in healthy:
            if name in ("02-slint-about.ppm", "03-slint-about-reopened.ppm") or re.fullmatch(r"09-switch-[01]-about.ppm", name):
                verify_card(frame(name))
            elif name in ("06-slint-shortcuts.ppm", "08-slint-shortcuts-returned.ppm") or re.fullmatch(r"10-switch-[01]-shortcuts.ppm", name):
                verify_shortcuts_card(frame(name))
            elif name == "12-slint-display-cold.ppm" or re.fullmatch(r"14-display-reopened-[01].ppm", name):
                verify_display(frame(name))
        for name, title, dy in (
            ("04-native-about-high-contrast.ppm", "ABOUT INDIANOS", -250),
            ("11-native-shortcuts-high-contrast.ppm", "SHORTCUTS", -251),
            ("15-native-display-high-contrast.ppm", "DISPLAY AND WINDOWS", -250),
        ):
            f = frame(name)
            verify_text_pixels(f, "settings-about-contrast-title", title)
            if color_at(f, 324, geometry[1] + dy) != bytes((10, 12, 18)):
                raise AssertionError("native fallback body differs")
        verify_text_pixels(frame("11-native-shortcuts-high-contrast.ppm"),
                           "settings-shortcuts-contrast-hint", "A CLOSES THIS PANEL")
        verify_text_pixels(frame("07-native-input-practice.ppm"), "settings-title", "INPUT PRACTICE")
        verify_text_pixels(frame("13-display-back-to-settings.ppm"), "settings-title", "SETTINGS")
        verify_text_pixels(frame("05-native-desktop-restored.ppm"), "desktop-active-app", "TERMINAL ACTIVE")
        if final_files in healthy:
            f = frame(final_files)
            verify_text_pixels(f, "desktop-active-app", "FILES ACTIVE")
            verify_text_pixels(f, "files-note", "HELLO INDIANOS", require_clear_files_canvas=True)
        healthy_serial = evidence("slint-about.serial.log")
        actual = compare_measurements(receipt, healthy_serial, geometry)
        if pointer_indexed:
            pointer = verify_about_pointer_journey(healthy_serial, geometry)
            if receipt["about_pointer_journey"] != pointer:
                raise AssertionError("receipt disagrees with replayed About pointer journey")
            for name in ABOUT_POINTER_CAPTURES[:2]:
                verify_card(frame(name))
            verify_text_pixels(frame(ABOUT_POINTER_CAPTURES[2]),"settings-title","SETTINGS")
        serial = evidence(RECOVERY + "transient-compositor.serial.log")
        debugger = evidence(RECOVERY + "transient-compositor-debugger.log")
        boundary = fault_boundary(debugger)
        source_identity, source_indexed = recovery_source_identity(
            receipt, {name: z.read(name) for name in SOURCE_FILES}, debugger)
        verify_transient_restart(serial, boundary)
        recovery_work, recovery_indexed = compare_recovery_measurements(receipt, serial, boundary, geometry)
        for phase in ("before", "after"):
            verify_card(frame(RECOVERY + f"slint-about-{phase}-replacement.ppm"))
            f = frame(RECOVERY + f"native-files-{phase}-replacement.ppm")
            verify_text_pixels(f, "desktop-active-app", "FILES ACTIVE")
            verify_text_pixels(f, "files-note", "HELLO INDIANOS")
        # Every regular member is accounted for by the checked evidence,
        # source identities and the actual receipt bytes. ZIP repacking may
        # change the container hash, but not this exact portable identity.
        content = {**hashes, **source_identity["sha256"], "receipt.json": sha256(receipt_raw)}
        if set(content) != regular:
            raise AssertionError("portable content inventory differs from archive")
        result = {"revision": revision, "viewport": viewport, "artifact_sha256": digest,
                "content_sha256": portable_content_digest(content),
                "healthy_evidence_files": len(healthy), "recovery_evidence_files": len(recovery),
                "healthy_final_files_capture": final_files in healthy,
                "fault_boundary": boundary, "transition_count": len(actual["CardFrameWork"]),
                "recovery_frame_work_indexed": recovery_indexed, "recovery_frame_work": recovery_work,
                "recovery_sources_indexed": source_indexed, "recovery_source_identity": source_identity,
                "retained_heap_bytes": actual["About"], "peak_heap_bytes": actual["Peak"],
                "cold_display_frame_cycles": actual["ColdFrame"], "max_warm_display_frame_cycles": actual["WarmFrame"],
                "frame_scope": FRAME_SCOPE, "recovery_scope": RECOVERY_SCOPE}
        if pointer_indexed:
            result["about_pointer_journey"] = pointer
        if "Pressure" in actual:
            result["pid4_heap_pressure"] = actual["Pressure"]
        if "pid4_recovery_heap_pressure" in receipt:
            result["pid4_recovery_heap_pressure"] = receipt["pid4_recovery_heap_pressure"]
        return result


def audit_matrix(artifact: Path, peer_artifact: Path, revision: str,
                 digest: str, peer_digest: str, viewport: str) -> dict:
    """Independently replay both viewport archives, then bind a shared build."""
    if viewport not in VIEWPORTS or len(VIEWPORTS) != 2:
        raise AssertionError("matrix requires both supported viewports")
    peer_viewport = next(name for name in VIEWPORTS if name != viewport)
    # Never accept two copies of one receipt as independent viewport proof.
    if artifact.resolve() == peer_artifact.resolve() or digest == peer_digest:
        raise AssertionError("matrix requires distinct viewport archives")
    first = audit(artifact, revision, digest, viewport)
    peer = audit(peer_artifact, revision, peer_digest, peer_viewport)
    for result, expected_view, expected_digest in (
        (first, viewport, digest), (peer, peer_viewport, peer_digest),
    ):
        if (result["revision"] != revision or result["viewport"] != expected_view
                or result["artifact_sha256"] != expected_digest):
            raise AssertionError("matrix receipt identity mismatch")
        if not all(result[name] is True for name in (
            "healthy_final_files_capture", "recovery_frame_work_indexed", "recovery_sources_indexed",
        )):
            raise AssertionError("matrix requires indexed recovery and healthy Files proof")
    if (any(not isinstance(r.get("content_sha256"),str) or not HEX64.fullmatch(r["content_sha256"])
            for r in (first,peer)) or first["content_sha256"]==peer["content_sha256"]):
        raise AssertionError("matrix requires distinct portable viewport content")
    # Both hashes and resolved addresses/bytes must match; don't equate
    # matching text, timing values or screenshots with matching binaries.
    if first["recovery_source_identity"] != peer["recovery_source_identity"]:
        raise AssertionError("matrix recovery source identity differs across viewports")
    return {
        "revision": revision,
        "viewports": {viewport: first, peer_viewport: peer},
        "shared_recovery_source_identity": first["recovery_source_identity"],
        "scope": "two independently replayed viewport archives with the same retained recovery sources; not physical latency or active-gesture qualification",
    }


def verify_matrix_summary(path: Path, digest: str, replayed: dict) -> None:
    """Compare a downloaded CI summary to a fresh replay of both archives.

    Downloaded ZIP containers differ from the runner's locally packed ZIPs.
    Require exact verified member-byte identity and all other results, while
    allowing only that known container-encoding difference.
    """
    if not HEX64.fullmatch(digest) or path.stat().st_size>1_000_000 or sha256(path.read_bytes())!=digest:
        raise AssertionError("matrix summary ZIP digest or size mismatch")
    with zipfile.ZipFile(path) as z:
        files=z.infolist()
        if (len(files)!=1 or files[0].filename!="slint-about-matrix-summary.json"
                or not 0<files[0].file_size<=250_000 or z.testzip() is not None):
            raise AssertionError("unexpected matrix summary artifact contents")
        receipt=json.loads(z.read(files[0]),object_pairs_hook=unique_object)
    def comparable(result):
        if not isinstance(result,dict) or not isinstance(result.get("viewports"),dict) or set(result["viewports"])!=set(VIEWPORTS):
            raise AssertionError("matrix summary viewport inventory mismatch")
        views={}
        for name,entry in result["viewports"].items():
            if not isinstance(entry,dict) or entry.get("viewport")!=name:
                raise AssertionError("matrix summary viewport identity mismatch")
            for key in ("artifact_sha256","content_sha256"):
                if not isinstance(entry.get(key),str) or not HEX64.fullmatch(entry[key]):
                    raise AssertionError("matrix summary requires portable member-byte and container digests")
            views[name]={k:v for k,v in entry.items() if k!="artifact_sha256"}
        return {**result,"viewports":views}
    if comparable(receipt)!=comparable(replayed):
        raise AssertionError("CI matrix summary differs from independent source replay")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifact", type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--sha256", required=True)
    parser.add_argument("--viewport", choices=VIEWPORTS, required=True)
    parser.add_argument("--require-final-files", action="store_true",
                        help="reject legacy receipts missing the final unobstructed healthy Files capture")
    parser.add_argument("--require-recovery-frame-work", action="store_true",
                        help="require indexed per-incarnation recovery frame measurements")
    parser.add_argument("--require-recovery-sources", action="store_true",
                        help="require indexed source binaries and replay their debugger symbols")
    parser.add_argument("--require-heap-pressure", action="store_true",
                        help="require exact controlled pressure/reclaim receipts in healthy and replacement PID4 sessions")
    parser.add_argument("--require-about-pointer", action="store_true",
                        help="require exact healthy About held/released/fresh native pointer evidence")
    parser.add_argument("--peer-artifact", type=Path,
                        help="replay a distinct archive for the other supported viewport")
    parser.add_argument("--peer-sha256", help="known digest of the peer archive")
    parser.add_argument("--matrix-summary",type=Path,help="downloaded CI matrix summary ZIP to compare")
    parser.add_argument("--matrix-summary-sha256",help="known digest of CI summary ZIP")
    args = parser.parse_args()
    if bool(args.matrix_summary)!=bool(args.matrix_summary_sha256) or (args.matrix_summary and not args.peer_artifact):
        parser.error("matrix summary verification requires its digest and both source artifacts")
    if bool(args.peer_artifact) != bool(args.peer_sha256):
        parser.error("matrix replay requires both peer artifact and digest")
    if args.peer_artifact is not None:
        result = audit_matrix(args.artifact, args.peer_artifact, args.revision,
                              args.sha256, args.peer_sha256, args.viewport)
        if args.require_heap_pressure and any(not view.get("pid4_heap_pressure") or not view.get("pid4_recovery_heap_pressure")
                                              for view in result["viewports"].values()):
            raise AssertionError("matrix missing healthy or replacement PID4 pressure receipt")
        if args.require_about_pointer and any(not view.get("about_pointer_journey") for view in result["viewports"].values()):
            raise AssertionError("matrix missing About pointer journey")
        if args.matrix_summary is not None:
            verify_matrix_summary(args.matrix_summary,args.matrix_summary_sha256,result)
        print(json.dumps(result, indent=2, sort_keys=True))
        return
    result = audit(args.artifact, args.revision, args.sha256, args.viewport)
    if args.require_final_files and not result["healthy_final_files_capture"]:
        raise AssertionError("missing final healthy Files proof")
    if args.require_recovery_frame_work and not result["recovery_frame_work_indexed"]:
        raise AssertionError("missing indexed recovery frame work")
    if args.require_recovery_sources and not result["recovery_sources_indexed"]:
        raise AssertionError("missing indexed recovery source bundle")
    if args.require_heap_pressure and (not result.get("pid4_heap_pressure") or not result.get("pid4_recovery_heap_pressure")):
        raise AssertionError("missing healthy or replacement PID4 pressure receipt")
    if args.require_about_pointer and not result.get("about_pointer_journey"):
        raise AssertionError("missing About pointer journey")
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
