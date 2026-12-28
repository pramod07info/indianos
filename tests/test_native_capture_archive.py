"""Host-only negative controls for selected real-capture archive verification."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"tools"))
import audit_native_capture_archive as audit

ROOT="normal-desktop-artifacts/run-test/"
REV="a"*40
ONE="desktop-0-one.ppm"
TWO="desktop-0-two.ppm"

def frame(color,width=640,height=480):
    return f"P6\n{width} {height}\n255\n".encode()+bytes(color)*width*height

class NativeArchiveTest(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.path=Path(self.temp.name)/"fixture.zip"
        index={"gate":"G4","schema":1,"revision":REV,"evidence":[
            "desktop-0.serial.log","desktop-0-initial.ppm","desktop-0-startup-cost.json"]}
        self.files={ROOT+"g4-acceptance.json":json.dumps(index).encode(),
                    ROOT+"desktop-0.serial.log":b"start\n"+audit.READY.encode()+b"\n"+audit.DURABLE_SHUTDOWN.encode()+b"\n"+audit.STOPPED.encode()+b"\n",
                    ROOT+"desktop-0-initial.ppm":frame((0,0,0)),
                    ROOT+ONE:frame((1,2,3)),ROOT+TWO:frame((4,5,6)),
                    ROOT+"native-preview-repeat/"+ONE:frame((9,9,9))}
    def write(self):
        with zipfile.ZipFile(self.path,"w",zipfile.ZIP_DEFLATED) as z:
            for name,data in self.files.items():z.writestr(name,data)
        return hashlib.sha256(self.path.read_bytes()).hexdigest()
    def verify(self,names=(ONE,TWO),revision=REV):
        digest=self.write()
        with patch.object(audit,"verify_runtime") as runtime:
            result=audit.audit(self.path,revision,digest,list(names))
            runtime.assert_called_once()
            serial,boundary=runtime.call_args.args
            self.assertTrue(serial[boundary:].startswith(audit.DURABLE_SHUTDOWN.encode()))
        return result
    def test_primary_exact_selected_members_and_distinct_rgb(self):
        result=self.verify()
        self.assertEqual(result["revision"],REV)
        self.assertEqual(result["captures"][ONE]["member"],ROOT+ONE)
        self.assertEqual(result["captures"][ONE]["viewport"],[640,480])
        self.assertNotEqual(result["captures"][ONE]["rgb_sha256"],result["captures"][TWO]["rgb_sha256"])
        self.assertEqual(result["captures"][ONE]["sha256"],hashlib.sha256(self.files[ROOT+ONE]).hexdigest())
    def test_wrong_archive_revision_and_non_primary_name_rejected(self):
        self.write()
        with self.assertRaisesRegex(ValueError,"digest mismatch"):
            audit.audit(self.path,REV,"0"*64,[ONE])
        with self.assertRaisesRegex(ValueError,"wrong exact revision"):
            self.verify(revision="b"*40)
        for name in ("native-preview-repeat/"+ONE,"../"+ONE, "desktop-0-one.PNG"):
            with self.subTest(name=name),self.assertRaisesRegex(ValueError,"primary"):
                self.verify(names=(name,))
    def test_wrong_viewport_duplicate_pixels_and_missing_primary_rejected(self):
        self.files[ROOT+TWO]=frame((4,5,6),1280,800)
        with self.assertRaisesRegex(ValueError,"geometry differs"):
            self.verify()
        self.files[ROOT+TWO]=self.files[ROOT+ONE]
        with self.assertRaisesRegex(ValueError,"identical RGB"):
            self.verify()
        del self.files[ROOT+ONE]
        with self.assertRaises(KeyError):
            self.verify()
    def test_lifecycle_and_ambiguous_receipt_rejected(self):
        self.files[ROOT+"desktop-0.serial.log"]=b"no lifecycle\n"
        with self.assertRaisesRegex(ValueError,"missing primary desktop lifecycle"):
            self.verify()
        self.files["normal-desktop-artifacts/run-other/g4-acceptance.json"]=self.files[ROOT+"g4-acceptance.json"]
        with self.assertRaisesRegex(ValueError,"one primary G4 receipt"):
            self.verify()

if __name__=="__main__":
    unittest.main()
