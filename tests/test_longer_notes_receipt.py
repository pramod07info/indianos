"""Synthetic verifier-only fixture tests; not a substitute for real guest evidence."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"tools"))
try:
    import verify_longer_notes_receipt as receipt
    import test_normal_desktop_qemu as harness
finally:
    sys.path.pop(0)


class LongerNotesReceiptTests(unittest.TestCase):
    def test_large_word_preview_uses_literal_separator_not_soft_wrap(self):
        import re
        words = [(m.start(), m.end()) for m in re.finditer(rb"[^ \n]+", receipt.LARGER_NOTE_BODY)]
        self.assertEqual(words, [(0,20),(21,255)])
        self.assertEqual(receipt.LARGER_NOTE_BODY[20:21], b"\n")
        prior = receipt.LARGE_PIXELS["larger-document-cold-2-goto-previous-word-preview.ppm"]
        self.assertEqual(prior, (("BYTE 021 H HOME E END",-38,False),
            ("ROW 002 COL 01 B/W",-19,False),("GO BYTE 256/256",-58,False)))

    def fixture(self,folder,larger=False):
        revision="a"*40
        size=(640,480)
        for name,fields in (receipt.LARGE_PIXELS if larger else receipt.PIXELS).items():
            pixels=bytearray(bytes((20,30,52))*(size[0]*size[1]))
            frame=(*size,bytes(pixels))
            x,y,span=harness.text_field_bounds(frame,"terminal")
            if name in ("larger-document-cold-1-selected-tail.ppm","larger-document-cold-2-find-selected.ppm",
                        "larger-document-cold-1-select-all-keyboard.ppm","larger-document-cold-2-select-all-pointer.ppm",
                        "larger-document-cold-1-selected-paste-range.ppm"):
                columns=(range(11,16) if "selected-tail" in name else range(1,16) if "select-all" in name
                         else range(6,16) if "selected-paste" in name else range(1,15))
                for col in columns:
                    for dy in range(14):
                        at=((y-38+dy)*size[0]+x+col*12)*3
                        pixels[at:at+36]=harness.DOCUMENT_SELECTION_RGB*12

            for label,dy,document in fields:
                glyphs=harness.DOCUMENT_GLYPHS if document else harness.GLYPHS
                for index,char in enumerate(label if document else label.upper()):
                    for row in range(7):
                        for col in range(5):
                            if glyphs[char][row] & (1<<(4-col)):
                                for a in range(2):
                                    for b in range(2):
                                        at=((y+dy+row*2+a)*size[0]+x+index*12+col*2+b)*3
                                        pixels[at:at+3]=b"\xff\xff\xff"
            (folder/name).write_bytes(b"P6\n640 480\n255\n"+pixels)
        if larger:
            for i in (1,2):
                prefix=f"larger-document-cold-{i}"
                (folder/(prefix+"-exact-readback.json")).write_text(json.dumps({
                    "revision":revision,"viewport":list(size),"boot":i,"bytes":256,
                    "body_sha256":receipt.digest(receipt.LARGER_NOTE_BODY),
                    "exact_selected_volume_readback":True,"read_only_boot":i==2,"fixture_sha256":"c"*64,
                }))
                (folder/(prefix+".serial.log")).write_text(harness.READY+"\n"+
                    (harness.LARGER_COMMIT if i==1 else harness.LARGER_READ)+"\n"+harness.STOPPED+"\n")
            manifest=folder/"larger-document-manifest.json"
            self.index(manifest,revision,larger=True)
            return manifest,revision
        for name,fields in receipt.FILE_RUN_PIXELS.items():
            pixels=bytearray(bytes((247,250,255))*(size[0]*size[1]))
            frame=(*size,bytes(pixels))
            for row,label in fields:
                x,y,_=harness.text_field_bounds(frame,f"files-browser-{row}")
                for column,char in enumerate(label.upper()):
                    for gy,mask in enumerate(harness.GLYPHS[char]):
                        for gx in range(5):
                            if mask&(1<<(4-gx)):
                                for dy in range(2):
                                    for dx in range(2):
                                        at=((y+gy*2+dy)*size[0]+x+column*12+gx*2+dx)*3
                                        pixels[at:at+3]=bytes((36,55,84))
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
                ("desktop Notes longer local pointer acknowledged\n"*(6 if i==2 else 0))+
                harness.STOPPED+"\n")
        manifest=folder/"longer-document-manifest.json"
        self.index(manifest,revision)
        return manifest,revision

    def index(self,manifest,revision,larger=False):
        manifest.write_text(json.dumps({
            "revision":revision,"viewport":[640,480],"boots":2 if larger else 3,"iso_sha256":"d"*64,
            "artifacts":[{"name":p.name,"sha256":hashlib.sha256(p.read_bytes()).hexdigest()}
                         for p in sorted(manifest.parent.glob("larger-document-cold-*" if larger else "longer-document-cold-*"))],
        }))

    def test_larger_exact_body_and_readonly_continuity_rejects_rehashed_tampering(self):
        with tempfile.TemporaryDirectory() as d:
            manifest,revision=self.fixture(Path(d),larger=True)
            receipt.verify_larger(manifest,revision,"640x480","d"*64)
            selected=manifest.parent/"larger-document-cold-1-selected-tail.ppm"
            original_pixels=selected.read_bytes()
            changed=bytearray(original_pixels)
            x,y,_=harness.text_field_bounds((640,480,original_pixels[15:]),"terminal")
            # The trailing space has no glyph; tamper only its background
            # selection pixel, then rehash. Glyph checks alone cannot catch it.
            at=len(b"P6\n640 480\n255\n")+((y-38)*640+x+15*12)*3
            changed[at:at+3]=b"\x14\x1e\x34";selected.write_bytes(changed)
            self.index(manifest,revision,larger=True)
            with self.assertRaises(AssertionError):
                receipt.verify_larger(manifest,revision,"640x480","d"*64)
            selected.write_bytes(original_pixels);self.index(manifest,revision,larger=True)
            with self.assertRaises(ValueError):
                receipt.verify_larger(manifest,revision,"640x480","e"*64)
            p=manifest.parent/"larger-document-cold-2-exact-readback.json"
            original=json.loads(p.read_text())
            for field,value in (("body_sha256",receipt.digest(receipt.LARGER_NOTE_BODY[:-1])),
                                ("bytes",255),("fixture_sha256","e"*64)):
                wrong=dict(original);wrong[field]=value;p.write_text(json.dumps(wrong));self.index(manifest,revision,larger=True)
                with self.assertRaises(ValueError):
                    receipt.verify_larger(manifest,revision,"640x480","d"*64)
            p.write_text(json.dumps(original));self.index(manifest,revision,larger=True)
            receipt.verify_larger(manifest,revision,"640x480","d"*64)
    def test_larger_find_overflow_requires_distinct_rejected_and_recovered_frames(self):
        with tempfile.TemporaryDirectory() as d:
            manifest,revision=self.fixture(Path(d),larger=True)
            receipt.verify_larger(manifest,revision,"640x480","d"*64)
            blocked=manifest.parent/"larger-document-cold-2-find-overflow-pointer.ppm"
            valid=manifest.parent/"larger-document-cold-2-find-overflow-recovered.ppm"
            original=blocked.read_bytes()
            blocked.write_bytes(valid.read_bytes());self.index(manifest,revision,larger=True)
            with self.assertRaises(AssertionError):
                receipt.verify_larger(manifest,revision,"640x480","d"*64)
            blocked.write_bytes(original);self.index(manifest,revision,larger=True)
            receipt.verify_larger(manifest,revision,"640x480","d"*64)
            blocked.unlink();self.index(manifest,revision,larger=True)
            with self.assertRaises(ValueError):
                receipt.verify_larger(manifest,revision,"640x480","d"*64)
    def test_mixed_case_fixture_uses_only_fixed_physical_keys_and_fresh_acks(self):
        session=Mock();session.output=bytearray()
        def send(_):session.output.extend((harness.ACK+"\n").encode())
        session.hmp.side_effect=send
        def until(marker,timeout,since=0):
            self.assertIn(marker.encode(),session.output[since:])
        session.until.side_effect=until
        harness.type_longer_document_text(session,"Ab+")
        self.assertEqual([c.args[0] for c in session.hmp.call_args_list],
                         ["sendkey shift-a 80","sendkey b 80","sendkey shift-equal 80"])
        before=session.hmp.call_count
        with self.assertRaises(AssertionError):
            harness.type_longer_document_text(session,"x;system")
        self.assertEqual(session.hmp.call_count,before)
        self.assertEqual(set(harness.DOCUMENT_GLYPHS),set(map(chr,range(32,127))))
        self.assertEqual(len(set(harness.DOCUMENT_GLYPHS.values())),95)

    def test_complete_fixture_and_rehashed_wrong_copy_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            manifest,revision=self.fixture(Path(d))
            receipt.verify(manifest,revision,"640x480")
            readback=manifest.parent/"longer-document-cold-3-exact-readback.json"
            body=json.loads(readback.read_text());body["copy_sha256"]="0"*64
            readback.write_text(json.dumps(body));self.index(manifest,revision)
            with self.assertRaises(ValueError):
                receipt.verify(manifest,revision,"640x480")

    def test_case_sensitive_document_pixels_reject_legacy_uppercase_even_if_rehashed(self):
        with tempfile.TemporaryDirectory() as d:
            manifest,revision=self.fixture(Path(d))
            name="longer-document-cold-1-copy-saved.ppm"
            path=manifest.parent/name
            dimensions=(640,480)
            pixels=bytearray(bytes((20,30,52))*(640*480))
            x,y,_=harness.text_field_bounds((*dimensions,bytes(pixels)),"terminal")
            for index,char in enumerate("COPIED LONGCOPY"):
                for row,mask in enumerate(harness.GLYPHS[char]):
                    for col in range(5):
                        if mask&(1<<(4-col)):
                            for dy in range(2):
                                for dx in range(2):
                                    at=((y-58+row*2+dy)*640+x+index*12+col*2+dx)*3
                                    pixels[at:at+3]=b"\xff\xff\xff"
            path.write_bytes(b"P6\n640 480\n255\n"+pixels)
            self.index(manifest,revision)
            with self.assertRaises(AssertionError):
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

    def test_byte_run_manifest_cannot_accept_rehashed_wrong_or_missing_mark(self):
        with tempfile.TemporaryDirectory() as d:
            manifest,revision=self.fixture(Path(d))
            receipt.verify(manifest,revision,"640x480")
            preview=manifest.parent/"longer-document-cold-3-byte-run-preview.ppm"
            mark=manifest.parent/"longer-document-cold-3-byte-run-marked.ppm"
            original=mark.read_bytes()
            # A valid preview cannot stand in for the confirmed mark, even
            # when the caller recomputes the archive hash and revisions.
            mark.write_bytes(preview.read_bytes());self.index(manifest,revision)
            with self.assertRaises(AssertionError):
                receipt.verify(manifest,revision,"640x480")
            mark.write_bytes(original);self.index(manifest,revision)
            receipt.verify(manifest,revision,"640x480")
            mark.unlink();self.index(manifest,revision)
            with self.assertRaisesRegex(ValueError,"Files byte-run"):
                receipt.verify(manifest,revision,"640x480")
