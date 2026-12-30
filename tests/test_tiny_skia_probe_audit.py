import sys
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"tools"))
from audit_tiny_skia_probe import audit, METHODS, ROUNDS

class TinySkiaProbeAudit(unittest.TestCase):
    def fixture(self):
        lock=(ROOT/"experiments/tiny-skia-probe/Cargo.lock").read_bytes()
        tree='tiny-skia feature "no-std-float"\ntiny-skia-path feature "no-std-float"'
        bench="\n".join(f"round={i} method={m} frames=300 elapsed_ns={10+i} scope=host_clear_and_draw" for i in range(ROUNDS) for m in METHODS)
        heap="\n".join(f"method={m} frames=300 caller_buffer_bytes=307200 temporary_peak_requested_bytes={9 if m==METHODS[2] else 0} alloc_calls={3 if m==METHODS[2] else 0} free_calls={3 if m==METHODS[2] else 0} retained_requested_bytes=0" for m in METHODS)
        return lock,tree,bench,heap,b"!<arch>\nfixture"

    def test_complete_matrix_is_scoped_not_guest_evidence(self):
        result=audit(*self.fixture())
        self.assertIn("not linked ELF, guest execution",result["scope"])
        self.assertEqual(result["methods"]["candidate_rect"]["median_ns"],12)
        self.assertEqual(result["methods"]["candidate_rounded"]["peak_temporary_requested_bytes"],9)

    def test_rejects_missing_duplicate_bad_feature_and_leak(self):
        lock,tree,bench,heap,target=self.fixture()
        with self.assertRaises(ValueError): audit(lock,tree,bench.rsplit("\n",1)[0],heap,target)
        with self.assertRaises(ValueError): audit(lock,tree,bench+"\n"+bench.splitlines()[0],heap,target)
        with self.assertRaises(ValueError): audit(lock,tree+'\ntiny-skia feature "std"',bench,heap,target)
        with self.assertRaises(ValueError): audit(lock,tree,bench,heap.replace("retained_requested_bytes=0","retained_requested_bytes=1"),target)
        with self.assertRaises(ValueError): audit(lock,tree,bench,heap,b"not archive")

    def test_candidate_not_linked_into_existing_profiles(self):
        for path in ("userland/rust/Cargo.toml","experiments/slint-panel/Cargo.toml","Makefile"):
            self.assertNotIn("tiny-skia-probe",(ROOT/path).read_text(),path)

if __name__=="__main__":
    unittest.main()
