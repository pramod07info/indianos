import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import verify_native_shell_frame_profiles as verification


def frame(directory, view, scenario="desktop", value=0):
    width, height = (int(part) for part in view.split("x"))
    path = directory / f"{view}-{scenario}.ppm"
    path.write_bytes(f"P6\n{width} {height}\n255\n".encode() +
                     bytes((value,)) * (width * height * 3))
    return path


class NativeFrameProfiles(unittest.TestCase):
    def test_two_viewports_need_identical_complete_scenario_sets_and_bytes(self):
        with tempfile.TemporaryDirectory() as temp:
            a, b = Path(temp) / "a", Path(temp) / "b"
            a.mkdir(); b.mkdir()
            for directory in (a, b):
                for view in verification.VIEWPORTS:
                    frame(directory, view)
            result = verification.compare_profiles({"baseline": a, "candidate": b}, 1)
            self.assertEqual(result["frame_count"], 2)
            self.assertEqual(len(result["frames_sha256"]), 2)
            self.assertIn("not QEMU", result["measurement"])
            changed = frame(b, "1280x800", value=1)
            with self.assertRaisesRegex(ValueError, "frame mismatch"):
                verification.compare_profiles({"baseline": a, "candidate": b}, 1)
            changed.unlink()
            with self.assertRaisesRegex(ValueError, "missing or extra"):
                verification.compare_profiles({"baseline": a, "candidate": b}, 1)
            frame(b, "1280x800", scenario="different")
            with self.assertRaisesRegex(ValueError, "scenario sets"):
                verification.frame_manifest(b, 1)

    def test_rejects_headers_lengths_unknown_viewports_and_symlink(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            for view in verification.VIEWPORTS:
                frame(directory, view)
            path = directory / "640x480-desktop.ppm"
            path.write_bytes(b"P6\n640 480\n255\n")
            with self.assertRaisesRegex(ValueError, "PPM length"):
                verification.frame_manifest(directory, 1)
            path.write_bytes(b"P3\n640 480\n255\n")
            with self.assertRaisesRegex(ValueError, "PPM header"):
                verification.frame_manifest(directory, 1)
            frame(directory, "640x480")
            wrong = directory / "800x600-desktop.ppm"
            wrong.write_bytes(b"wrong")
            with self.assertRaisesRegex(ValueError, "unexpected frame"):
                verification.frame_manifest(directory, 1)
            wrong.unlink()
            path.unlink()
            path.symlink_to(directory / "1280x800-desktop.ppm")
            with self.assertRaisesRegex(ValueError, "regular frame"):
                verification.frame_manifest(directory, 1)
