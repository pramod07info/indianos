"""Guard against using truncated, reordered or pre-READY writer receipts."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g6_two_writers_qemu import COLD, MUTATION, PREFIX, READY, verify_receipts


class TwoWriterReceipts(unittest.TestCase):
    def test_whole_line_actor_sequence_and_exact_physical_trigger_echo(self):
        for series in (MUTATION, COLD):
            marks = [PREFIX + line for line in series]

            def serial(lines):
                return ("\r\n".join(lines) + "\r\n").encode()

            verify_receipts(serial([READY, *marks]), series)
            verify_receipts(serial([READY, "w" + marks[0], *marks[1:]]), series)
            for wrong in ([*marks, READY], [READY, *marks[::-1]],
                          [READY, *marks[1:]], [READY, *marks, marks[-1]],
                          [READY, "x" + marks[0], *marks[1:]],
                          [READY, *marks, "IndianOS: FATAL unexpected"]):
                with self.subTest(wrong=wrong), self.assertRaises(AssertionError):
                    verify_receipts(serial(wrong), series)
