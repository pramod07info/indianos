"""Reject false runtime ATA admission and fallback recovery evidence."""
from pathlib import Path
import json
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g8_ata_admission_qemu import (
    ABSENT, ATA, ATAPI, CASES, IDENTIFY_UNAVAILABLE, NO_MASTER, READ_ONLY, READBACK, READY, RECOVERY, SERVICES,
    STORAGE, TOTAL, command, digest, verify_retained, verify_serial,
)
from test_normal_desktop_qemu import BOOT_STACK


def serial(outcome):
    following = ((STORAGE, READBACK, READY.encode()) if outcome == ATA
                 else (RECOVERY.encode(), READ_ONLY))
    return b"\r\n".join((BOOT_STACK, outcome, *following, b""))


class G8AtaAdmissionAcceptance(unittest.TestCase):
    def test_controls_require_stage_specific_exact_evidence(self):
        for outcome in (ATA, ATAPI):
            verify_serial(serial(outcome), outcome)
        for receipt in NO_MASTER:
            verify_serial(serial(receipt), NO_MASTER)
        with self.assertRaises(AssertionError):
            verify_serial(serial(ATAPI), NO_MASTER)
        original = serial(ATAPI)
        for bad in (serial(ABSENT), original.replace(ATAPI, b"noise " + ATAPI),
                    original + ATAPI + b"\n", original.replace(ATAPI + b"\r\n", b""),
                    original.replace(READ_ONLY, b"console ready"),
                    original.replace(RECOVERY.encode() + b"\r\n" + READ_ONLY,
                                     READ_ONLY + b"\r\n" + RECOVERY.encode())):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                verify_serial(bad, ATAPI)

    def test_rejection_cannot_launch_desktop_or_admit_media(self):
        for marker in (STORAGE, SERVICES, READBACK, READY.encode(), b"IndianOS: FATAL"):
            with self.subTest(marker=marker), self.assertRaises(AssertionError):
                verify_serial(serial(ATAPI) + marker + b"\n", ATAPI)

    def test_negative_boots_leave_valid_media_on_real_slave_without_boot_fallback(self):
        for case, expected in (("ata-master", 0), ("ata-cold-restart", 0),
                               ("atapi-master", 1), ("no-master", 1)):
            run = command("qemu", "boot.iso", "firmware.fd", "selected.raw", "empty.iso", case)
            self.assertIn(f"ide-hd,drive=selected,bus=ide.0,unit={expected}", run)
            self.assertIn("ide-cd,drive=boot,bus=ide.1,unit=0,bootindex=0", run)
            self.assertEqual(run.count("ide-cd,drive=optical,bus=ide.0,unit=0"),
                             int(case == "atapi-master"))

    def test_raw_media_and_manifest_are_reverified_independently(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            original = bytearray(TOTAL * 512)
            media = {"golden": digest(original)}
            (folder / "original.raw").write_bytes(original)
            for case, outcome in CASES:
                (folder / (case + ".serial.log")).write_bytes(
                    serial(IDENTIFY_UNAVAILABLE if outcome == NO_MASTER else outcome))
                (folder / (case + ".raw")).write_bytes(original)
                media[case] = digest(original)
            receipt = folder / "media.json"
            receipt.write_text(json.dumps(media))
            verify_retained(folder)
            changed = original[:]
            changed[9] = 1
            (folder / "atapi-master.raw").write_bytes(changed)
            media["atapi-master"] = digest(changed)
            receipt.write_text(json.dumps(media))
            with self.assertRaises(AssertionError):
                verify_retained(folder)
