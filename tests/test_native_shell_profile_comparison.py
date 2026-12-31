import importlib.util
from pathlib import Path
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("native_profiles", ROOT / "tools/compare_native_shell_profiles.py")
comparison = importlib.util.module_from_spec(spec)
spec.loader.exec_module(comparison)


class NativeProfileComparison(unittest.TestCase):
    def test_samples_require_every_distinct_positive_case(self):
        expected = comparison.expected_cases(("desktop",))
        self.assertEqual(comparison.parse_samples("640x480-desktop 10\n1280x800-desktop 20", expected),
                         {"640x480-desktop": 10, "1280x800-desktop": 20})
        for output in ("640x480-desktop 10", "640x480-desktop 0\n1280x800-desktop 20",
                       "640x480-desktop 10\n640x480-desktop 20",
                       "unknown 10\n1280x800-desktop 20", "640x480-desktop -1\n1280x800-desktop 20"):
            with self.subTest(output=output), self.assertRaises(ValueError):
                comparison.parse_samples(output, expected)

    def test_paired_median_is_not_a_fastest_single_run_or_unweighted_percent_average(self):
        baseline = [{"a": a, "b": b} for a, b in [(10, 200), (30, 100), (20, 300)]]
        candidate = [{"a": a, "b": b} for a, b in [(12, 180), (30, 80), (24, 280)]]
        rows, aggregate = comparison.summarize(baseline, candidate, {"a", "b"})
        self.assertEqual([(r["baseline_ns"], r["candidate_ns"]) for r in rows], [(20, 24), (200, 180)])
        self.assertAlmostEqual(aggregate, (204 / 220 - 1) * 100)
        with self.assertRaises(ValueError):
            comparison.summarize(baseline[:2], candidate[:2], {"a", "b"})
        with self.assertRaises(ValueError):
            comparison.summarize(baseline, candidate, {"a"})

    def test_full_frame_comparison_rejects_missing_and_changed_frames(self):
        with tempfile.TemporaryDirectory() as directory:
            first, second = Path(directory) / "first", Path(directory) / "second"
            first.mkdir()
            second.mkdir()
            with self.assertRaises(ValueError):
                comparison.compare_frames(first, second)
            (first / "a.ppm").write_bytes(b"P6\n1 1\n255\n\x00\x01\x02")
            with self.assertRaises(ValueError):
                comparison.compare_frames(first, second)
            (second / "a.ppm").write_bytes((first / "a.ppm").read_bytes())
            self.assertEqual(comparison.compare_frames(first, second), 1)
            (second / "a.ppm").write_bytes(b"P6\n1 1\n255\n\x00\x01\x03")
            with self.assertRaises(ValueError):
                comparison.compare_frames(first, second)
