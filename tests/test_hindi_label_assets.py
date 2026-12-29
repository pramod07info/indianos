"""Static raster provenance checks with negative controls; no font install."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"tools"))
try:
    import verify_hindi_label_assets as audit
finally:
    sys.path.pop(0)


class HindiAssetsTests(unittest.TestCase):
    def setUp(self):
        self.source=audit.SOURCE.read_text()
        self.license=audit.LICENSE.read_bytes()

    def test_all_eight_words_and_sizes_match_bounded_rows(self):
        result=audit.embedded(self.source,self.license)
        self.assertEqual(len(result),8)
        self.assertEqual(sum(row["height"] for row in result.values()),149)
        self.assertEqual(max(row["width"] for row in result.values()),55)
        self.assertEqual({row["size"] for row in result.values()},{14,21})

    def test_changed_row_fails_exact_digest(self):
        with self.assertRaisesRegex(ValueError,"digest mismatch"):
            audit.embedded(self.source.replace("0x6e000000","0x6e000001",1),self.license)

    def test_high_bit_beyond_declared_width_is_rejected(self):
        with self.assertRaisesRegex(ValueError,"dimension mismatch"):
            audit.embedded(self.source.replace("0x6e000000","0x80000000",1),self.license)

    def test_missing_or_duplicate_mask_fails(self):
        duplicate=audit.ARRAY.search(self.source).group()
        with self.assertRaisesRegex(ValueError,"duplicate"):
            audit.embedded(self.source+"\n"+duplicate,self.license)

    def test_wrong_runtime_width_fails(self):
        with self.assertRaisesRegex(ValueError,"width mapping"):
            audit.embedded(self.source.replace("(&HINDI_FILES_14,31)","(&HINDI_FILES_14,30)",1),self.license)

    def test_license_bytes_and_source_font_are_checked(self):
        with self.assertRaisesRegex(ValueError,"attribution"):
            audit.embedded(self.source,self.license+b"x")
        with tempfile.TemporaryDirectory() as tmp:
            font=Path(tmp)/"wrong.ttf";font.write_bytes(b"wrong")
            with self.assertRaisesRegex(ValueError,"source Noto"):
                audit.reproduce(font)


if __name__=="__main__":
    unittest.main()
