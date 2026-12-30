import subprocess
import sys
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"tools"))
from audit_tiny_skia_link import validate

def receipt(image,code=0,stderr="",cap=128):
    return subprocess.CompletedProcess(["check_elf"],code,
        f"probe: 2 load segments; {image} image pages ({image*4} KiB) + 16 stack pages = {image+16}/{cap}; 0 unresolved imports\n",
        stderr)

class TinySkiaLinkAudit(unittest.TestCase):
    def test_full_only_budget_failure_and_tile_success(self):
        self.assertFalse(validate(receipt(141,1,"exceeds image plus stack page limit\n"),expect_over=True)["fits"])
        self.assertEqual(validate(receipt(80),expect_over=False)["total_pages"],96)

    def test_rejects_other_failure_and_changed_cap(self):
        for result in (receipt(141,1,"unresolved import"), receipt(141,0), receipt(141,1,"exceeds image plus stack page limit",256)):
            with self.assertRaises(ValueError):validate(result,expect_over=True)
        with self.assertRaises(ValueError):validate(receipt(80,1,"wrong architecture"),expect_over=False)
        with self.assertRaises(ValueError):validate(receipt(141),expect_over=False)

    def test_rejects_malformed_counts(self):
        invalid=receipt(80)
        invalid.stdout=invalid.stdout.replace("320 KiB","319 KiB")
        with self.assertRaises(ValueError):validate(invalid,expect_over=False)

if __name__=="__main__":
    unittest.main()
