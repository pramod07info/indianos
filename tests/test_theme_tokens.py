import importlib.util
import json
import re
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("indianos_theme_tokens", ROOT / "tools/generate_theme_tokens.py")
TOKENS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(TOKENS)


class ThemeTokensTest(unittest.TestCase):
    def setUp(self):
        self.text = (ROOT / TOKENS.SOURCE).read_text(encoding="utf-8")
        self.source = json.loads(self.text)

    def validate(self):
        return TOKENS.read_palettes(json.dumps(self.source))

    def test_all_six_palettes_have_twelve_roles(self):
        palettes = self.validate()
        self.assertEqual(len(palettes), 6)
        self.assertTrue(all(len(values) == 12 for values in palettes.values()))

    def test_duplicate_json_names_rejected_before_validation(self):
        with self.assertRaisesRegex(ValueError, "duplicate JSON key"):
            TOKENS.read_palettes(self.text.replace('"version": 1', '"version": 1, "version": 1', 1))

    def test_schema_rejects_boolean_numeric_and_future_versions(self):
        for ver in (True, "1", 1.0, 2):
            with self.subTest(version=ver):
                self.source["version"] = ver
                with self.assertRaisesRegex(ValueError, "schema version"):
                    self.validate()

    def test_missing_role_and_unknown_role_fail(self):
        theme = self.source["themes"]["crystal-light"]
        theme["wrong-name"] = theme.pop("foreground")
        with self.assertRaisesRegex(ValueError, r"missing=\['foreground'\].*unexpected=\['wrong-name'\]"):
            self.validate()

    def test_missing_theme_and_extra_theme_fail(self):
        self.source["themes"]["experimental"] = self.source["themes"].pop("prism-night")
        with self.assertRaisesRegex(ValueError, "missing=.*prism-night.*unexpected=.*experimental"):
            self.validate()

    def test_invalid_or_translucent_color_rejected(self):
        for invalid in ("#123", "#face00", "#01020340", "red", ("FF", 0, 0), 0xFFFFFF):
            with self.subTest(value=invalid):
                self.source["themes"]["crystal-light"]["divider"] = invalid
                with self.assertRaisesRegex(ValueError, r"crystal-light.divider"):
                    self.validate()

    def test_contrast_is_symmetric_and_uses_unrounded_ratio(self):
        self.assertAlmostEqual(TOKENS.contrast("#FFFFFF", "#000000"), 21.0)
        self.assertAlmostEqual(TOKENS.contrast("#777777", "#FFFFFF"), 4.478, places=3)
        self.assertEqual(TOKENS.contrast("#777777", "#FFFFFF"), TOKENS.contrast("#FFFFFF", "#777777"))
        self.source["themes"]["crystal-light"]["action-fill"] = "#777777"
        with self.assertRaisesRegex(ValueError, r"action-ink / action-fill contrast"):
            self.validate()

    def test_identical_colors_cannot_pass_foreground_policy(self):
        v = self.source["themes"]["crystal-dark"]
        v["foreground"] = v["shell-surface"]
        with self.assertRaisesRegex(ValueError, "foreground / shell-surface contrast 1.000"):
            self.validate()

    def test_outputs_are_independent_of_source_key_order(self):
        first = TOKENS.outputs(self.validate())
        self.source["themes"] = {
            x: dict(reversed(list(y.items()))) for x, y in reversed(list(self.source["themes"].items()))
        }
        self.assertEqual(first, TOKENS.outputs(self.validate()))

    def test_each_consumers_exact_opaque_rgb_matches_source(self):
        palettes = self.validate()
        rust, slint = TOKENS.native(palettes), TOKENS.slint(palettes)
        design = json.loads(TOKENS.design(palettes))
        for theme, classname in TOKENS.THEMES.items():
            with self.subTest(theme=theme):
                tag = theme.upper().replace("-", "_")
                block = re.search(rf"\b{tag}: ShellPalette = ShellPalette \{{(.*?)\n\}};", rust, re.S)[1]
                layer = re.search(rf"export global {classname} \{{(.*?)\n\}}", slint, re.S)[1]
                opaque_design = design[theme]
                self.assertEqual(opaque_design["$type"], "color")
                for role, field in TOKENS.ROLES.items():
                    source = palettes[theme][role]
                    native = re.search(rf"\b{field}: \((\d+), (\d+), (\d+)\)", block)
                    self.assertEqual(tuple(map(int, native.groups())), TOKENS.rgb(source))
                    self.assertIn(f"<color> {role}: {source};", layer)
                    out = opaque_design[role]["$value"]
                    self.assertEqual(out["colorSpace"], "srgb")
                    self.assertEqual(out["hex"].upper(), source)
                    self.assertEqual(tuple(round(c * 255) for c in out["components"]), TOKENS.rgb(source))

    def test_check_reports_missing_stale_and_does_not_write(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            src = root / TOKENS.SOURCE
            src.parent.mkdir(parents=True)
            src.write_text(self.text, encoding="utf-8")
            expected = TOKENS.outputs(self.validate())
            self.assertEqual(TOKENS.synchronize(root, check=True), list(expected))
            self.assertTrue(all(not (root / p).exists() for p in expected))
            self.assertEqual(TOKENS.synchronize(root, check=False), [])
            self.assertEqual(TOKENS.synchronize(root, check=True), [])
            p = root / next(iter(expected))
            p.write_bytes(b"edited")
            self.assertEqual(TOKENS.synchronize(root, check=True), [p.relative_to(root).as_posix()])
            self.assertEqual(p.read_bytes(), b"edited")

    def test_invalid_source_never_replaces_any_generated_files(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            src = root / TOKENS.SOURCE
            src.parent.mkdir(parents=True)
            src.write_text(self.text, encoding="utf-8")
            TOKENS.synchronize(root, check=False)
            before = {p: (root / p).read_bytes() for p in TOKENS.outputs(self.validate())}
            src.write_text('{"version":0,"themes":{}}', encoding="utf-8")
            with self.assertRaises(ValueError):
                TOKENS.synchronize(root, check=False)
            self.assertEqual(before, {name: (root / name).read_bytes() for name in before})


if __name__ == "__main__":
    unittest.main()
