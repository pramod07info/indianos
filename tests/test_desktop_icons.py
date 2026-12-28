"""Verify that authored desktop SVGs compile to unique reproducible masks."""
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import generate_desktop_icons as icons  # noqa: E402


class DesktopIconAssets(unittest.TestCase):
    def test_runtime_table_matches_every_authored_glyph(self):
        folder = ROOT / "desktop/icons"
        result = icons.generate(folder)
        actual = ROOT / "userland/rust/src/ui/shell/desktop_icon_masks.rs"
        self.assertEqual(result.encode(), actual.read_bytes())
        authored = sorted(folder.glob("*.svg"))
        self.assertGreaterEqual(len(authored), 49)
        # Direct pixel checks are separate from the round-trip generator check.
        self.assertEqual(icons.rows(folder / "files.svg")[2], 0b0011110)
        self.assertEqual(icons.rows(folder / "terminal.svg")[2], 0b11111111110)
        # Three native utility silhouettes remain distinct and readable.
        self.assertEqual(icons.rows(folder / "calculator.svg")[1], 0x3fc)
        self.assertEqual(icons.rows(folder / "converter.svg")[3], 0x7fc)
        self.assertEqual(icons.rows(folder / "data-size.svg")[8], 0x7fe)
        self.assertEqual(len({icons.rows(folder / (name + ".svg")) for name in
                              ("calculator", "converter", "data-size", "tools")}), 4)

    def test_rejects_non_grid_overlaps_outside_pixels_and_empty_shapes(self):
        for inner in (
            '<rect x="0" y="12" width="1" height="1"/>',
            '<rect x="-1" y="1" width="1" height="1"/>',
            '<rect x="0" y="1" width="1.5" height="1"/>',
            '<rect x="0" y="1" width="2" height="1"/>'
            '<rect x="1" y="1" width="1" height="1"/>',
            '<path d="M 0 1"/>',
            '',
        ):
            with self.subTest(inner=inner), tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp) / "bad.svg"
                path.write_text(
                    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" '
                    f'shape-rendering="crispEdges">{inner}</svg>', encoding="utf-8"
                )
                with self.assertRaises(ValueError):
                    icons.rows(path)


if __name__ == "__main__":
    unittest.main()
