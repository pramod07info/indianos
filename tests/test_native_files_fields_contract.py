from pathlib import Path
import importlib.util
import unittest

SPEC = importlib.util.spec_from_file_location(
    "files_fields", Path(__file__).resolve().parents[1] / "tools/verify_native_files_fields.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class NativeFilesFieldsContract(unittest.TestCase):
    def test_exact_complete_field_set(self):
        receipt = bytes([1]) + b"A"
        receipt *= MODULE.FIELD_COUNT
        result = MODULE.compare(receipt, receipt)
        self.assertEqual(result["field_sets"], 1)
        self.assertEqual(result["bytes"], 14)
        self.assertEqual(len(result["sha256"]), 64)

    def test_equal_partial_coverage_cannot_claim_the_expected_count(self):
        receipt = (bytes([1]) + b"A") * MODULE.FIELD_COUNT
        with self.assertRaisesRegex(ValueError, "expected 2 complete"):
            MODULE.compare(receipt, receipt, expected_count=2)
        self.assertEqual(MODULE.compare(receipt*2, receipt*2, expected_count=2)["field_sets"],2)

    def test_notes_four_field_receipts_use_same_strict_width_and_coverage(self):
        receipt=(bytes([1])+b"A")*4
        self.assertEqual(MODULE.compare(receipt,receipt,1,4)["field_sets"],1)
        with self.assertRaises(ValueError):
            MODULE.compare(receipt,receipt,field_count=7)
        with self.assertRaises(ValueError):
            MODULE.compare(receipt,receipt,2,4)
        with self.assertRaises(ValueError):
            MODULE.compare(receipt,receipt,field_count=0)

    def test_rejects_malformed_or_different_receipts(self):
        good = bytes([1]) + b"A"
        good *= MODULE.FIELD_COUNT
        for bad in (b"", good[:-1], good + b"\0", good + b"\x17" + b"A"*23,
                    good + b"\x01\n", good + b"\x01A"):
            with self.subTest(bad=bad):
                with self.assertRaises(ValueError):
                    MODULE.compare(good, bad)
        with self.assertRaisesRegex(ValueError, "differ"):
            MODULE.compare(good, good[:-1] + b"B")
