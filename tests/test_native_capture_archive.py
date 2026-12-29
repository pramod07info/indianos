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
    def indexed_fixture(self):
        root=Path(self.temp.name)/"source"/"normal-desktop-artifacts"
        run=root/"run-test"
        run.mkdir(parents=True)
        self.files[ROOT+"desktop-0-startup-cost.json"]=b'{"startup_seconds":1}'
        receipt=json.loads(self.files[ROOT+"g4-acceptance.json"])
        other=["desktop-1.serial.log","desktop-1-initial.ppm","desktop-1-startup-cost.json"]
        receipt["evidence"]+=other
        self.files[ROOT+"g4-acceptance.json"]=json.dumps(receipt).encode()
        self.files[ROOT+other[0]]=self.files[ROOT+"desktop-0.serial.log"]
        self.files[ROOT+other[1]]=frame((7,8,9),1280,800)
        self.files[ROOT+other[2]]=b'{"startup_seconds":2}'
        for name,data in self.files.items():
            path=root.parent/name
            path.parent.mkdir(parents=True,exist_ok=True)
            path.write_bytes(data)
        stage=Path(self.temp.name)/"staged"
        with patch.object(audit,"verify_runtime") as runtime:
            index=audit.prepare_index(root,REV,stage=stage)
            self.assertEqual(runtime.call_count,2)
        self.files[ROOT+audit.INDEX]=index.read_bytes()
        staged=stage/ROOT
        self.assertFalse((staged/"native-preview-repeat").exists())
        for name in (ONE,TWO,*other,"g4-acceptance.json",audit.INDEX):
            self.assertEqual((run/name).stat().st_ino,(staged/name).stat().st_ino)
        with patch.object(audit,"verify_runtime"):
            with self.assertRaises(FileExistsError):
                audit.prepare_index(root,REV)
        self.assertEqual(index.read_bytes(),self.files[ROOT+audit.INDEX])
        self.assertFalse(list(run.glob(".native-index-*")))
        return root

    def test_index_binds_exact_primary_frames_boots_and_revision(self):
        root=self.indexed_fixture()
        digest=self.write()
        with patch.object(audit,"verify_runtime") as runtime:
            result=audit.audit(self.path,REV,digest,[ONE,TWO],require_index=True)
            self.assertEqual(runtime.call_count,2)
        self.assertTrue(result["indexed"])
        self.assertEqual(result["boots"]["1"]["viewport"],[1280,800])
        self.assertEqual(result["captures"][ONE]["sha256"],hashlib.sha256(self.files[ROOT+ONE]).hexdigest())
        self.files[ROOT+ONE]=frame((9,8,7))
        with patch.object(audit,"verify_runtime"),self.assertRaisesRegex(ValueError,"frame digest mismatch"):
            audit.audit(self.path,REV,self.write(),[ONE],require_index=True)
        self.files[ROOT+"desktop-1-startup-cost.json"]=b"changed"
        with patch.object(audit,"verify_runtime"),self.assertRaisesRegex(ValueError,"boot digest mismatch"):
            audit.audit(self.path,REV,self.write(),[ONE],require_index=True)
        with self.assertRaisesRegex(ValueError,"wrong exact revision"):
            audit.prepare_index(root,"b"*40)

    def test_required_index_rejects_legacy_and_missing_or_extra_names(self):
        digest=self.write()
        with self.assertRaisesRegex(ValueError,"index required"):
            audit.audit(self.path,REV,digest,[ONE],require_index=True)
        self.indexed_fixture()
        del self.files[ROOT+TWO]
        with self.assertRaisesRegex(ValueError,"incomplete native capture index"):
            audit.audit(self.path,REV,self.write(),[ONE],require_index=True)
        self.files[ROOT+TWO]=frame((4,5,6))
        self.files[ROOT+"desktop-1-injected.ppm"]=frame((1,1,1),1280,800)
        with self.assertRaisesRegex(ValueError,"incomplete native capture index"):
            audit.audit(self.path,REV,self.write(),[ONE],require_index=True)

    def test_workflow_keeps_early_delivery_separate_from_gate_acceptance(self):
        source=(Path(__file__).resolve().parents[1]/".github/workflows/m1-reliability-integration.yml").read_text()
        g4=source.index("Verify G4 retained ring-3 compositor and recovery evidence")
        indexed=source.index("Index and stage verified primary desktop capture evidence")
        early=source.index("Publish primary actual desktop captures before later gate fixtures")
        later=source.index("Collect G5 live PS/2 interrupt and loss recovery receipts")
        final=source.index("Retain real screenshots and serial evidence even on failure")
        self.assertTrue(g4<indexed<early<later<final)
        self.assertIn("steps.g4_receipts.outcome == 'success'",source[indexed:early])
        self.assertIn("steps.native_primary_index.outcome == 'success'",source[early:later])
        self.assertIn("continue-on-error: true",source[indexed:early])
        self.assertIn("continue-on-error: true",source[early:later])
        self.assertIn("native-desktop-primary-",source[early:later])
        self.assertIn("github.run_attempt",source[early:later])
        self.assertIn("path: build/native-primary-evidence/",source[early:later])
        self.assertIn("if: always()",source[final:])
        self.assertIn("normal-desktop-acceptance-",source[final:])
        self.assertIn("build/normal-desktop-artifacts/",source[final:])
        self.assertIn("build/normal-desktop-logs/",source[final:])

    def test_lifecycle_and_ambiguous_receipt_rejected(self):
        self.files[ROOT+"desktop-0.serial.log"]=b"no lifecycle\n"
        with self.assertRaisesRegex(ValueError,"missing primary desktop lifecycle"):
            self.verify()
        self.files["normal-desktop-artifacts/run-other/g4-acceptance.json"]=self.files[ROOT+"g4-acceptance.json"]
        with self.assertRaisesRegex(ValueError,"one primary G4 receipt"):
            self.verify()

if __name__=="__main__":
    unittest.main()
