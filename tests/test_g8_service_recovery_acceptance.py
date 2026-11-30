"""Fail-closed controls for real role-specific G8 recovery receipts."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g8_ata_admission_qemu import ATA, READ_ONLY, READBACK, STORAGE, digest
from test_g8_service_recovery_qemu import (
    DESKTOP_SERVICE_PIDS, EXIT_STATUS, FAILED, FAILED_SESSION, FAULT_VECTOR,
    INVALID_OPCODE, RESTARTING_SESSION, RESTART_EXHAUSTED, ROLES, START,
    VERIFIED, verify_fault, verify_retained,
)
from test_normal_desktop_qemu import BOOT_STACK, READY, TOTAL


def serial(role):
    pid = DESKTOP_SERVICE_PIDS[role]
    one = (START, FAULT_VECTOR, INVALID_OPCODE, EXIT_STATUS,
           f"IndianOS: PID {pid} FAULTED".encode(),
           f"IndianOS: PID {pid} REAPED".encode(), FAILED, VERIFIED)
    return b"\r\n".join((BOOT_STACK, ATA, STORAGE, *one, RESTARTING_SESSION.encode(), *one,
                        RESTART_EXHAUSTED.encode(), FAILED_SESSION.encode(), READ_ONLY, b""))


class G8ServiceRecoveryAcceptance(unittest.TestCase):
    def test_each_role_requires_its_actual_fault_and_bounded_restart(self):
        for role in ROLES:
            verify_fault(serial(role), role)
        baseline = serial("terminal")
        for bad in (serial("files"), baseline.replace(FAULT_VECTOR, b"unknown vector", 1),
                    baseline.replace(VERIFIED, b"noise " + VERIFIED, 1),
                    baseline.replace(RESTARTING_SESSION.encode(), b"", 1),
                    baseline.replace(INVALID_OPCODE, b"", 1),
                    baseline.replace(b"PID 3 REAPED", b"PID 4 REAPED", 1),
                    baseline.replace(START, START + b"\n" + START, 1),
                    baseline.replace(FAILED_SESSION.encode(), b"wrong recovery", 1)):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                verify_fault(bad, "terminal")

    def test_rejects_ready_desktop_unexpected_peer_failure_and_shutdown(self):
        for marker in (READY.encode(), b"IndianOS: PID 4 FAULTED",
                       b"IndianOS: fault vector=0x000000000000000e",
                       b"IndianOS normal desktop: durable shutdown armed", b"FATAL"):
            with self.subTest(marker=marker), self.assertRaises(AssertionError):
                verify_fault(serial("files") + marker + b"\n", "files")

    def test_retained_requires_exact_revision_unchanged_media_and_cold_readback(self):
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary)
            source = bytes(TOTAL * 512)
            stale = "7" * 40
            revision = "b" * 40
            cold = b"\n".join((BOOT_STACK, ATA, STORAGE, READBACK, READY.encode(), b""))
            receipt = {"revision": revision, "original": digest(source), "cases": {}}
            (folder / "original.raw").write_bytes(source)
            for role in ROLES:
                for phase, evidence in (("fault", serial(role)), ("cold", cold)):
                    (folder / f"{role}-{phase}.serial.log").write_bytes(evidence)
                    (folder / f"{role}-{phase}.raw").write_bytes(source)
                receipt["cases"][role] = {"fault": digest(source), "cold": digest(source)}
            path = folder / "receipt.json"
            path.write_text(json.dumps(receipt))
            verify_retained(folder, revision)
            with self.assertRaises(AssertionError):
                verify_retained(folder, stale)
            (folder / "files-cold.serial.log").write_bytes(cold.replace(READBACK, b"no readback"))
            with self.assertRaises(AssertionError):
                verify_retained(folder, revision)
            (folder / "files-cold.serial.log").write_bytes(cold)
            changed = b"x" + source[1:]
            (folder / "files-cold.raw").write_bytes(changed)
            receipt["cases"]["files"]["cold"] = digest(changed)
            path.write_text(json.dumps(receipt))
            with self.assertRaises(AssertionError):
                verify_retained(folder, revision)
