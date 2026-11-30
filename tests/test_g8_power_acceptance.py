import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g8_power_qemu import ACPI, ARMED, AVAILABLE, CLEAN, DATA, OFF, READY, REFUSED, RESTART, UPDATED, validate, validate_refusal
from test_normal_desktop_qemu import BOOT_STACK


class PowerAcceptance(unittest.TestCase):
    def setUp(self):
        reaps = tuple(f"IndianOS: PID {pid} REAPED".encode() for pid in range(1, 5))
        self.serial = b"\n".join((BOOT_STACK, ACPI, AVAILABLE, READY, UPDATED,
                                 ARMED, *reaps, CLEAN, RESTART, BOOT_STACK, ACPI, AVAILABLE,
                                 DATA, READY, ARMED, *reaps, CLEAN, OFF, b""))
        self.events = [
            {"event": "RESET", "data": {"guest": True, "reason": "guest-reset"}},
            {"event": "SHUTDOWN", "data": {"guest": True, "reason": "guest-shutdown"}},
        ]

    def test_guest_and_durable_clean_transitions(self):
        validate(self.serial, self.events)

    def test_each_critical_receipt_is_required(self):
        for marker in (ACPI, AVAILABLE, ARMED, CLEAN, DATA, OFF, READY, RESTART, UPDATED):
            with self.subTest(marker=marker), self.assertRaises(AssertionError):
                validate(self.serial.replace(marker, b"missing", 1), self.events)

    def test_host_reset_panic_shutdown_conversion_and_stop_only_cannot_pass(self):
        for edit in ("host", "panic", "converted", "stop"):
            with self.subTest(edit=edit), self.assertRaises(AssertionError):
                bad = copy.deepcopy(self.events)
                if edit == "host":
                    bad[0]["data"]["guest"] = False
                elif edit == "panic":
                    bad.insert(0, {"event": "GUEST_PANICKED"})
                elif edit == "converted":
                    bad[1]["data"]["reason"] = "guest-reset"
                else:
                    bad[1] = {"event": "STOP"}
                validate(self.serial, bad)

    def test_clean_stop_cannot_be_replaced_by_recovery(self):
        with self.assertRaises(AssertionError):
            validate(self.serial + b"firmware returned; entering read-only recovery\n", self.events)

    def test_unsupported_profile_refuses_both_without_stop(self):
        serial = b"\n".join((BOOT_STACK, ACPI, READY, REFUSED, REFUSED, b""))
        validate_refusal(serial, [])
        with self.assertRaises(AssertionError):
            validate_refusal(serial + ARMED, [])
