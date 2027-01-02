"""Check the independent runner boundary while retaining the shared merge check."""
from pathlib import Path
import itertools
import os
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github/workflows/m1-reliability-integration.yml"


def job(source, name):
    match = re.search(r"^  " + re.escape(name) + r":\n(.*?)(?=^  [\w-]+:\n|\Z)", source, re.M | re.S)
    if not match:
        raise AssertionError("missing exact job " + name)
    return match.group(1)


class DesktopLaneSplit(unittest.TestCase):
    def setUp(self):
        source = WORKFLOW.read_text()
        self.primary = job(source, "normal-desktop-primary-qemu")
        self.storage = job(source, "normal-desktop-storage-qemu")
        self.preview = job(source, "normal-desktop-independent-preview-qemu")
        self.aggregate = job(source, "normal-desktop-qemu")

    def test_exact_checkout_private_media_and_retained_evidence_in_both_lanes(self):
        for lane in (self.primary, self.storage):
            for required in (
                "persist-credentials: false",
                "ref: ${{ github.event.pull_request.head.sha || github.sha }}",
                "Verify exact source revision",
                "tools/verify_ci_sha.py",
                "bash tools/ci/install-qemu-deps.sh",
                "Explicitly provision new disposable GPT media with the actual filesystem",
                '--output "$PWD/build/normal-desktop-fixture/volume.raw"',
                '--selection-output "$PWD/build/normal-desktop-fixture/volume.bin"',
                "Build the normal four-service desktop without experimental feature flags",
                'DESKTOP_VOLUME_CONFIG="$PWD/build/normal-desktop-fixture/volume.bin"',
                "Retain real screenshots and serial evidence even on failure",
                "if: always()",
                "if-no-files-found: error",
                "retention-days: 14",
                "build/normal-desktop-logs/",
                "build/normal-desktop-artifacts/",
            ):
                self.assertIn(required, lane)
            self.assertNotIn("    needs:", lane)
        self.assertIn("timeout-minutes: 355", self.primary)
        self.assertIn("timeout-minutes: 180", self.storage)
        self.assertIn("name: normal-desktop-acceptance-", self.primary)
        self.assertIn("name: normal-desktop-storage-acceptance-", self.storage)
        self.assertIn("NORMAL_DESKTOP_OVMF", self.storage)
        self.assertNotIn("download-artifact", self.storage)

    def test_shutdown_stall_fixture_uses_bounded_native_image_profile(self):
        start = self.primary.index("- name: Build the shutdown exhaustion compositor fixture")
        end = self.primary.index("- name: Actual physical input", start)
        build = self.primary[start:end]
        for required in (
            "set -euo pipefail",
            "CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1",
            'CARGO_TARGET_DIR="$PWD/build/desktop-shutdown-fixture"',
            "--target x86_64-unknown-none --release --no-default-features",
            "--features test-desktop-shutdown-stall",
            "python3 experiments/slint-panel/check_elf.py build/desktop-shutdown-fixture/x86_64-unknown-none/release/indianos-user --max-pages 128",
        ):
            self.assertIn(required, build)
        self.assertLess(build.index("--features test-desktop-shutdown-stall"),
                        build.index("check_elf.py"))
        self.assertIn("--shutdown-fixture build/desktop-shutdown-fixture/x86_64-unknown-none/release/indianos-user",
                      self.primary[end:])

    def test_all_original_named_gate_verifications_stay_in_their_own_lane(self):
        for name in (
            "Verify G2 retained partition recovery and reboot receipts",
            "Verify G3 retained normal boot and repeated unready recovery receipts",
            "Verify G4 retained ring-3 compositor and recovery evidence",
            "Verify G5 retained live PS/2 input and loss recovery",
        ):
            self.assertEqual(self.primary.count("- name: " + name + "\n"), 1)
            self.assertNotIn(name, self.storage)
        for name in (
            "Verify G7 retained native file matrix and cold reboot",
            "Verify G6 partial ATA flush-failure evidence",
            "Verify G6 partial live scoped writer and reader lease evidence",
            "Verify G6 live per-user ACL persistence across cold reboot",
            "Verify G6 partial publication-order failure evidence",
            "Verify G6 partial torn-sector recovery evidence",
            "Verify G6 partial silent ATA write-loss and stale-read evidence",
            "Verify G8 partial native IDE admission evidence",
            "Verify G8 native desktop service recovery evidence",
            "Verify G8 guest firmware restart and power-off evidence",
            "Verify G6 independent live writer evidence",
            "Verify G8 mixed PS/2 and ATA workload evidence",
            "Verify G8 sampled PID1 ATA trap-stack headroom",
            "Verify four real user x87 SSE contexts across scheduling yields",
            "Build and verify separate ownership revocation and blocking lock guest fixture",
        ):
            self.assertEqual(self.storage.count("- name: " + name + "\n"), 1)
            self.assertNotIn(name, self.primary)
        self.assertLess(self.storage.index("Collect G6 torn ATA data and metadata sectors"),
                        self.storage.index("Collect G6 silent ATA write-loss and stale-read evidence"))
        self.assertIn("steps.g6_torn_receipts.outputs.nbdkit", self.storage)
        self.assertIn("--reference-dir build/normal-desktop-artifacts/g6-torn", self.storage)

    def test_independent_preview_is_exact_private_and_has_both_completion_receipts(self):
        for required in (
            "persist-credentials: false",
            "ref: ${{ github.event.pull_request.head.sha || github.sha }}",
            "tools/verify_ci_sha.py",
            "bash tools/ci/install-qemu-deps.sh",
            '--output "$PWD/build/normal-desktop-fixture/volume.raw"',
            '--selection-output "$PWD/build/normal-desktop-fixture/volume.bin"',
            'DESKTOP_VOLUME_CONFIG="$PWD/build/normal-desktop-fixture/volume.bin"',
            '--independent-preview-revision "$EXPECTED_SHA"',
            "Independent native preview repeat PASS",
            "Independent Notes content limits PASS",
            "if: always()",
            "if-no-files-found: error",
            "normal-desktop-independent-preview-acceptance-",
            "build/normal-desktop-logs/",
            "build/normal-desktop-artifacts/",
        ):
            self.assertIn(required, self.preview)
        self.assertNotIn("download-artifact", self.preview)
        self.assertNotIn("    needs:", self.preview)
        self.assertIn('--separate-primary-revision "$EXPECTED_SHA"', self.primary)
        self.assertNotIn("--parallel-preview-repeat", self.primary)
        self.assertNotIn("--independent-preview-revision", self.primary)
        self.assertNotIn("--shutdown-fixture", self.preview)

    def test_shared_required_check_fails_closed_for_every_lane_outcome(self):
        self.assertIn("needs: [normal-desktop-primary-qemu, normal-desktop-storage-qemu, normal-desktop-independent-preview-qemu]", self.aggregate)
        self.assertIn("if: always()", self.aggregate)
        self.assertIn("PRIMARY_RESULT: ${{ needs.normal-desktop-primary-qemu.result }}", self.aggregate)
        self.assertIn("STORAGE_RESULT: ${{ needs.normal-desktop-storage-qemu.result }}", self.aggregate)
        self.assertIn("PREVIEW_RESULT: ${{ needs.normal-desktop-independent-preview-qemu.result }}", self.aggregate)
        script = self.aggregate.split("run: |\n", 1)[1]
        script = "\n".join(line[10:] for line in script.splitlines())
        for primary, storage, preview in itertools.product(("success", "failure", "cancelled", "skipped", ""), repeat=3):
            result = subprocess.run(["bash", "-c", script], env={**os.environ,
                "PRIMARY_RESULT": primary, "STORAGE_RESULT": storage, "PREVIEW_RESULT": preview}, capture_output=True)
            self.assertEqual(result.returncode == 0, primary == storage == preview == "success",
                             (primary, storage, preview, result.stderr.decode()))


if __name__ == "__main__":
    unittest.main()
