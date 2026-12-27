"""Regression tests for R029 cumulative serial-marker handling."""
import unittest
from unittest.mock import Mock, patch
from tools.test_r029_desktop_qemu import QemuSession


class SerialMarkerTests(unittest.TestCase):
    def test_long_transcript_keeps_full_history_and_bounded_fatal_checks(self):
        for limit in (QemuSession.DEFAULT_SERIAL_LIMIT, 8_000_000):
            with self.subTest(limit=limit):
                session = object.__new__(QemuSession)
                session.serial_limit = limit
                session.output = bytearray(b"a" * (limit - 1))
                session.proc = Mock()
                session.proc.poll.return_value = None
                session.selector = Mock()
                session.selector.select.return_value = [(Mock(), None)]
                # One byte exactly at the bound is retained; the next is rejected.
                with patch("tools.test_r029_desktop_qemu.time.monotonic",
                           side_effect=[0.0, 0.0, 2.0]), patch(
                           "tools.test_r029_desktop_qemu.os.read", return_value=b"b"):
                    session.drain_serial(1)
                self.assertEqual(len(session.output), limit)
                self.assertEqual(session.output[:1], b"a")
                self.assertEqual(session.output[-1:], b"b")
                with patch("tools.test_r029_desktop_qemu.time.monotonic",
                           side_effect=[0.0, 0.0]), patch(
                           "tools.test_r029_desktop_qemu.os.read", return_value=b"c"):
                    with self.assertRaisesRegex(AssertionError, "serial output larger"):
                        session.drain_serial(1)
                # Fatal detection still takes precedence, even after the old limit.
                with patch("tools.test_r029_desktop_qemu.time.monotonic",
                           side_effect=[0.0, 0.0]), patch(
                           "tools.test_r029_desktop_qemu.os.read",
                           return_value=b"IndianOS: FATAL"):
                    with self.assertRaisesRegex(AssertionError, "QEMU kernel fatal"):
                        session.drain_serial(1)
                self.assertIn(b"IndianOS: FATAL", session.output)

    def test_repeated_focus_ack_waits_for_new_guest_output(self):
        marker = "IndianOS: R029 keyboard focused Terminal window"
        session = object.__new__(QemuSession)
        session.output = bytearray(marker.encode())
        since = len(session.output)
        calls = []

        def drain(_duration):
            calls.append(True)
            if len(calls) == 2:
                session.output.extend(b"\\n" + marker.encode())

        session.drain_serial = drain
        session.until(marker, deadline=1, since=since)
        self.assertEqual(len(calls), 2)

    def test_stale_ack_alone_does_not_satisfy_new_event(self):
        session = object.__new__(QemuSession)
        session.output = bytearray(b"ready")
        session.drain_serial = lambda _duration: None
        with self.assertRaisesRegex(AssertionError, "missing serial marker"):
            session.until("ready", deadline=0.001, since=len(session.output))

    def test_initial_boot_marker_can_use_existing_output(self):
        session = object.__new__(QemuSession)
        session.output = bytearray(b"ready")
        session.drain_serial = lambda _duration: self.fail("unexpected wait")
        session.until("ready", deadline=0.1)


if __name__ == "__main__":
    unittest.main()
