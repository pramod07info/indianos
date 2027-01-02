import importlib.util
import struct
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("notes_pages", Path(__file__).resolve().parents[1] / "tools/verify_native_notes_pages.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

def record(fields=(b"SAVE DRAFT", b" abc", b"", b"BACK"), face=6, masks=(0, 2, 0)):
    return b"".join(bytes([len(f)]) + f for f in fields) + bytes([face]) + struct.pack("<III", *masks)

class NativeNotesPages(unittest.TestCase):
    def test_blank_terminal_row_is_distinct_from_space(self):
        good = record()
        self.assertEqual(module.compare(good, good, 1)["records"], 1)
        with self.assertRaisesRegex(ValueError, "differ"):
            module.compare(good, record(fields=(b"SAVE DRAFT", b" abc", b" ", b"BACK")), 1)

    def test_complete_coverage_and_mask_integrity(self):
        good = record()
        with self.assertRaisesRegex(ValueError, "coverage"):
            module.compare(good, good, 2)
        for bad in (b"", good[:-1], good + b"\x01", record(face=8),
                    record(masks=(2, 0, 0)), record(masks=(0, 1, 0)),
                    record(masks=(0, 1 << 22, 0)), record(masks=(0, 1 << 10, 0)),
                    record(masks=(0, 0, 2)), record(face=0),
                    record(fields=(b"", b" abc", b"", b"BACK")),
                    record(fields=(b"TITLE", b"a\n", b"", b"BACK"))):
            with self.subTest(bad=bad):
                with self.assertRaises(ValueError):
                    module.compare(bad, bad, 1)
        # A selected real newline uses the blank cell just after text.
        newline = record(masks=(0, 1 << 4, 0))
        self.assertEqual(module.compare(newline, newline, 1)["records"], 1)
