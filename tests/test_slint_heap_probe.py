"""Negative controls for Slint lab heap and unrelated-draft evidence."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
try:
    from test_slint_panel_qemu import (ACK, HEAP_RECOVERY, PROBE, verify_heap_recovery,
                                       verify_rejected_surface, verify_terminal_isolation)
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


class TerminalIsolationEvidence(unittest.TestCase):
    def test_only_exact_draft_region_and_no_terminal_ack(self):
        before = (2, 2, bytes(range(12)))
        different_outside = (2, 2, before[2][:3] + b"xyz" + before[2][6:])
        verify_terminal_isolation(before, different_outside, (0, 0, 1, 1), b"Slint action")

    def test_changed_draft_byte_or_terminal_input_rejected(self):
        before = (2, 2, bytes(range(12)))
        changed = (2, 2, b"x" + before[2][1:])
        with self.assertRaises(AssertionError):
            verify_terminal_isolation(before, changed, (0, 0, 1, 1), b"Slint action")
        with self.assertRaises(AssertionError):
            verify_terminal_isolation(before, before, (0, 0, 1, 1), ACK.encode())


class RejectedSurfaceEvidence(unittest.TestCase):
    def test_full_client_region_including_unsampled_row_is_exact(self):
        width, height = 214, 183
        pixels = bytes(width * height * 3)
        before = width, height, pixels
        verify_rejected_surface(before, before)
        changed = bytearray(pixels)
        changed[(140 * width + 139) * 3 + 1] = 1
        with self.assertRaises(AssertionError):
            verify_rejected_surface(before, (width, height, bytes(changed)))

    def test_viewport_mismatch_rejected(self):
        before = (214, 183, bytes(214 * 183 * 3))
        with self.assertRaises(AssertionError):
            verify_rejected_surface(before, (215, 183, bytes(215 * 183 * 3)))


if __name__ == "__main__":
    unittest.main()
