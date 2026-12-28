"""Fast host negative controls for offline artifact verification."""
import hashlib
import sys
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
try:
    from audit_slint_panel_artifact import (
        audit, checked_frame, check_serial_lifecycle, exact_hash_map,
    )
    from test_slint_panel_qemu import HEAP_RECOVERY, PROBE, REJECTED_UPDATE, TIMER_CALLBACK
finally:
    sys.path.pop(0)


class ArtifactAudit(unittest.TestCase):
    def test_exact_frame_geometry_and_byte_integrity(self):
        raw = b"P6\n2 2\n255\n" + bytes(range(12))
        digest = hashlib.sha256(raw).hexdigest()
        self.assertEqual(checked_frame(raw, digest, (2, 2)), (2, 2, bytes(range(12))))
        for pixels, expected, geometry in ((raw[:-1], digest, (2, 2)),
                                           (raw, digest, (3, 2)),
                                           (raw[:-1], hashlib.sha256(raw[:-1]).hexdigest(), (2, 2))):
            with self.assertRaises(AssertionError):
                checked_frame(pixels, expected, geometry)

    def test_exact_capture_map_rejects_missing_extra_and_malformed_hash(self):
        valid = {"a.ppm": "a" * 64, "b.ppm": "b" * 64}
        self.assertEqual(exact_hash_map(valid, set(valid)), valid)
        for corrupt in ({"a.ppm": "a" * 64}, dict(valid, extra="c" * 64),
                        dict(valid, **{"b.ppm": "bad"})):
            with self.assertRaises(AssertionError):
                exact_hash_map(corrupt, set(valid))

    def test_serial_shutdown_exact_concatenated_or_adjacent(self):
        events = [HEAP_RECOVERY, PROBE.encode(), REJECTED_UPDATE, TIMER_CALLBACK, TIMER_CALLBACK]
        stop = b"IndianOS: Slint opt-in clock stopped"
        shutdown = b"IndianOS normal desktop: services stopped and resources reclaimed"
        check_serial_lifecycle(events + [stop + shutdown])
        check_serial_lifecycle(events + [stop, shutdown])
        for bad in ([stop], [shutdown, stop], [b"prefix " + stop + shutdown],
                    [stop + shutdown, stop + shutdown], [stop, b"other", shutdown]):
            with self.assertRaises(AssertionError):
                check_serial_lifecycle(events + bad)

    def test_wrong_archive_digest_or_duplicate_path_is_rejected_before_receipts(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "artifact.zip"
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", UserWarning)
                with zipfile.ZipFile(path, "w") as z:
                    z.writestr("receipt.json", "{}")
                    z.writestr("receipt.json", "{}")
            with self.assertRaisesRegex(AssertionError, "archive digest"):
                audit(path, "a" * 40, "b" * 64)
            with self.assertRaisesRegex(AssertionError, "ambiguous"):
                audit(path, "a" * 40, hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    unittest.main()
