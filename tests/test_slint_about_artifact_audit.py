"""Offline Settings receipt replay negative controls, independent of QEMU."""
import hashlib
import sys
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
try:
    from audit_slint_about_artifact import audit, compare_measurements, compare_recovery_measurements, fault_boundary, FRAME_SCOPE, RECOVERY_SCOPE
    from test_slint_about_qemu import FRAME_PRESENTED_LINE, FRAME_PUBLISHED_LINE, verify_samples
finally:
    sys.path.pop(0)


class AboutArtifactAudit(unittest.TestCase):
    def serial(self, geometry):
        cards = ["Display"] + ["About"] * 8 + ["Shortcuts"] * 8 + ["About", "Shortcuts", "Display"] * 2
        rows = []
        for index, card in enumerate(cards):
            for state in ("open", "closed"):
                rows.extend((FRAME_PRESENTED_LINE,
                    f"IndianOS user: desktop PID4 frame metrics cycles=0x{index+1:016x} calls=0x{geometry[1]+5:016x} pixels=0x{geometry[0]*geometry[1]:016x}".encode(),
                    f"IndianOS user: desktop PID4 Slint {card} {state} heap=0x0d18 peak=0x1250".encode(),
                    FRAME_PUBLISHED_LINE))
        return b"\n".join(rows) + b"\n"

    def receipt(self, data, geometry):
        actual = verify_samples(data, geometry)
        return {"open_close_cycles": 8, "shortcuts_open_close_cycles": 8,
                "card_round_trips": 2, "display_open_close_cycles": 3,
                "retained_heap_bytes": 3352, "shortcuts_retained_heap_bytes": 3352,
                "slint_peak_heap_bytes": 4688, "cold_display_frame_cycles": actual["ColdFrame"],
                "max_warm_display_frame_cycles": actual["WarmFrame"],
                "settings_card_frame_work": actual["CardFrameWork"],
                "settings_card_frame_scope": FRAME_SCOPE, "pid4_recovery_scope": RECOVERY_SCOPE}

    def test_replay_rejects_claims_not_supported_by_serial(self):
        for geometry in ((640, 480), (1280, 800)):
            serial = self.serial(geometry)
            receipt = self.receipt(serial, geometry)
            self.assertEqual(len(compare_measurements(receipt, serial, geometry)["CardFrameWork"]), 46)
            for key, bad in (("retained_heap_bytes", 12), ("slint_peak_heap_bytes", 1),
                             ("cold_display_frame_cycles", 0), ("settings_card_frame_work", []),
                             ("settings_card_frame_scope", "hardware latency"),
                             ("pid4_recovery_scope", "active gesture recovered")):
                with self.subTest(geometry=geometry, key=key), self.assertRaises(AssertionError):
                    compare_measurements(dict(receipt, **{key: bad}), serial, geometry)
            with self.assertRaises(AssertionError):
                compare_measurements(receipt, serial.replace(b"heap=0x0d18", b"heap=0x0d19", 1), geometry)

    def test_recovery_measurement_index_is_not_inferred_or_trusted(self):
        frame = FRAME_PRESENTED_LINE+b"\n"+(b"IndianOS user: desktop PID4 frame metrics cycles=0x000000000000000a calls=0x0000000000000300 pixels=0x000000000004b000\n")
        opened=b"IndianOS user: desktop PID4 Slint About open heap=0x0d18 peak=0x1250\n"
        closed=b"IndianOS user: desktop PID4 Slint About closed heap=0x0d18 peak=0x1250\n"
        pub=FRAME_PUBLISHED_LINE+b"\n"
        before=frame+opened+pub+frame+closed+pub
        serial=before+b"IndianOS: G4 compositor-only replacement ready\n"+before
        actual,indexed=compare_recovery_measurements({},serial,len(before),(640,480))
        self.assertFalse(indexed)
        self.assertEqual(compare_recovery_measurements({"pid4_recovery_frame_work":actual},serial,len(before),(640,480)),(actual,True))
        for invalid in (None,{},{"before":actual["after"]}):
            with self.assertRaises(AssertionError):
                compare_recovery_measurements({"pid4_recovery_frame_work":invalid},serial,len(before),(640,480))

    def test_unique_exact_boundary(self):
        self.assertEqual(fault_boundary(b"unrelated\nG4 fault serial boundary: 12345\n"), 12345)
        for bad in (b"", b"G4 fault serial boundary: 0\n", b"prefix G4 fault serial boundary: 1\n",
                    b"G4 fault serial boundary: 1\nG4 fault serial boundary: 2\n"):
            with self.assertRaises(AssertionError):
                fault_boundary(bad)

    def test_rejects_duplicate_archive_and_wrong_revision(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "evidence.zip"
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", UserWarning)
                with zipfile.ZipFile(path, "w") as z:
                    z.writestr("receipt.json", "{}")
                    z.writestr("receipt.json", "{}")
            with self.assertRaisesRegex(AssertionError, "digest"):
                audit(path, "a"*40, "b"*64, "640x480")
            with self.assertRaisesRegex(AssertionError, "ambiguous"):
                audit(path, "a"*40, hashlib.sha256(path.read_bytes()).hexdigest(), "640x480")
            with zipfile.ZipFile(path, "w") as z:
                z.writestr("receipt.json", '{"revision":"'+"b"*40+'","viewport":"640x480"}')
            with self.assertRaisesRegex(AssertionError, "revision"):
                audit(path, "a"*40, hashlib.sha256(path.read_bytes()).hexdigest(), "640x480")
