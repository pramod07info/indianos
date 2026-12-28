"""Negative controls for the Slint lab's bounded-heap evidence receipt."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
try:
    from test_slint_panel_qemu import HEAP_RECOVERY, PROBE, verify_heap_recovery
finally:
    sys.path.pop(0)


class HeapRecoveryEvidence(unittest.TestCase):
    def test_single_exact_ordered_marker(self):
        verify_heap_recovery([b"unrelated", HEAP_RECOVERY, PROBE.encode()], timed=True)

    def test_missing_duplicate_misordered_or_partial_marker_rejected(self):
        ready = PROBE.encode()
        for lines in ([ready], [HEAP_RECOVERY] * 2 + [ready],
                      [ready, HEAP_RECOVERY], [HEAP_RECOVERY],
                      [HEAP_RECOVERY, ready, ready], [HEAP_RECOVERY[:-1], ready],
                      [b"prefix " + HEAP_RECOVERY, ready]):
            with self.subTest(lines=lines), self.assertRaises(AssertionError):
                verify_heap_recovery(lines, timed=True)

    def test_other_profile_does_not_run_pressure(self):
        verify_heap_recovery([PROBE.encode()], timed=False)
        with self.assertRaises(AssertionError):
            verify_heap_recovery([HEAP_RECOVERY, PROBE.encode()], timed=False)


if __name__ == "__main__":
    unittest.main()
