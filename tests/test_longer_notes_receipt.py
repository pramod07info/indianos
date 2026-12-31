"""Synthetic verifier-only fixture tests; not a substitute for real guest evidence."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"tools"))
try:
    import verify_longer_notes_receipt as receipt
    import test_normal_desktop_qemu as harness
finally:
    sys.path.pop(0)


class LongerNotesReceiptTests(unittest.TestCase):
    def fixture(self,folder):
        revision="a"*40
        size=(640,480)
        for name,fields in receipt.PIXELS.items():
            pixels=bytearray(bytes((20,30,52))*(size[0]*size[1]))
            frame=(*size,bytes(pixels))
            x,y,span=harness.text_field_bounds(frame,"terminal")
            for label,dy in fields:
                for index,char in enumerate(label.upper()):
                    for row in range(7):
                        for col in range(5):
                            if harness.GLYPHS[char][row] & (1<<(4-col)):
                                for a in range(2):
                                    for b in range(2):
                                        at=((y+dy+row*2+a)*size[0]+x+index*12+col*2+b)*3
                                        pixels[at:at+3]=b"\xff\xff\xff"
            (folder/name).write_bytes(b"P6\n640 480\n255\n"+pixels)
        for i,body in enumerate((receipt.FIRST,receipt.SECOND,receipt.SECOND),start=1):
            prefix=f"longer-document-cold-{i}"
            (folder/(prefix+"-exact-readback.json")).write_text(json.dumps({
                "revision":revision,"viewport":list(size),"boot":i,"bytes":40,
                "body_sha256":receipt.digest(body),"copy_sha256":receipt.digest(receipt.COPY),
                "exact_selected_volume_readback":True,"read_only_boot":i==3,
                "fixture_sha256":("b" if i==1 else "c")*64,
            }))
            count=2 if i==1 else 1 if i==2 else 0
            (folder/(prefix+".serial.log")).write_text(harness.READY+"\n"+
                (harness.NAMED_COMMIT+"\n")*count+
                ("desktop Notes longer cursor pointer acknowledged\n"*(2 if i==2 else 0))+
                harness.STOPPED+"\n")
        manifest=folder/"longer-document-manifest.json"
        self.index(manifest,revision)
        return manifest,revision

    def index(self,manifest,revision):
        manifest.write_text(json.dumps({
            "revision":revision,"viewport":[640,480],"boots":3,"iso_sha256":"d"*64,
            "artifacts":[{"name":p.name,"sha256":hashlib.sha256(p.read_bytes()).hexdigest()}
                         for p in sorted(manifest.parent.glob("longer-document-cold-*"))],
        }))

    def test_complete_fixture_and_rehashed_wrong_copy_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            manifest,revision=self.fixture(Path(d))
            receipt.verify(manifest,revision,"640x480")
            readback=manifest.parent/"longer-document-cold-3-exact-readback.json"
            body=json.loads(readback.read_text());body["copy_sha256"]="0"*64
            readback.write_text(json.dumps(body));self.index(manifest,revision)
            with self.assertRaises(ValueError):
                receipt.verify(manifest,revision,"640x480")

    def test_tampering_and_rehashed_bad_pixels_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            manifest,revision=self.fixture(Path(d))
            path=manifest.parent/"longer-document-cold-1-copy-saved.ppm"
            payload=bytearray(path.read_bytes());payload[-1]^=1;path.write_bytes(payload)
            with self.assertRaises(ValueError):
                receipt.verify(manifest,revision,"640x480")
            path.write_bytes(b"P6\n640 480\n255\n"+bytes(640*480*3))
            self.index(manifest,revision)
            with self.assertRaises(AssertionError):
                receipt.verify(manifest,revision,"640x480")
