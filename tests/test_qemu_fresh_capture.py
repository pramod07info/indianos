"""Negative controls for actual guest framebuffer capture freshness."""
import pathlib
import tempfile
import unittest
from unittest.mock import patch
from tools.test_r029_desktop_qemu import QemuSession

def ppm(pixel):
    return b"P6\n640 480\n255\n" + pixel * (640 * 480)

class FreshCaptureTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.path = pathlib.Path(self.directory.name) / "frame.ppm"
        self.path.write_bytes(ppm(b"\x01\x02\x03"))
        self.session = object.__new__(QemuSession)
        self.session.drain_serial = lambda _: None

    def test_new_capture_replaces_existing_only_after_exact_validation(self):
        def hmp(command):
            target = pathlib.Path(command.removeprefix("screendump "))
            self.assertNotEqual(target, self.path)
            self.assertTrue(self.path.exists())
            self.assertFalse(target.exists())
            target.write_bytes(ppm(b"\x04\x05\x06"))
        self.session.hmp = hmp
        frame = self.session.shot(self.path)
        self.assertEqual(frame[:2], (640, 480))
        self.assertEqual(frame[2], b"\x04\x05\x06" * (640 * 480))
        self.assertEqual(self.path.read_bytes(), ppm(b"\x04\x05\x06"))
        self.assertEqual(list(self.path.parent.iterdir()), [self.path])

    def test_missing_capture_cannot_reuse_previous_frame(self):
        self.session.hmp = lambda _: None
        with patch("tools.test_r029_desktop_qemu.time.monotonic", side_effect=[0, 6]):
            with self.assertRaisesRegex(AssertionError, "did not create"):
                self.session.shot(self.path)
        self.assertEqual(self.path.read_bytes(), ppm(b"\x01\x02\x03"))

    def test_malformed_capture_and_stale_pending_never_overwrite_previous(self):
        pending = self.path.with_name(".frame.pending.ppm")
        self.session.hmp = lambda cmd: pathlib.Path(cmd.removeprefix("screendump ")).write_bytes(b"P6\n640 480\n255\n")
        with self.assertRaisesRegex(AssertionError, "invalid screenshot geometry"):
            self.session.shot(self.path)
        self.assertEqual(self.path.read_bytes(), ppm(b"\x01\x02\x03"))
        self.assertTrue(pending.exists())
        self.session.hmp = lambda _: self.fail("stale pending must fail before HMP")
        with self.assertRaisesRegex(AssertionError, "stale pending"):
            self.session.shot(self.path)
        self.assertEqual(self.path.read_bytes(), ppm(b"\x01\x02\x03"))
