"""Synthetic envelopes exercise native pilot replay validation, not guest proof."""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"tools"))
try:
    import audit_native_pilot_archive as audit
finally:
    sys.path.pop(0)

REVISION="a"*40
MEDIA="b"*64


class NativePilotArchiveTests(unittest.TestCase):
    def setUp(self):
        data=b"P6\n640 480\n255\n"+bytes(640*480*3)
        self.payload={name:data for name in audit.CAPTURES+audit.NOTES_HELP_CAPTURE_NAMES}
        self.before=(audit.COMPOSITOR+"\n"+audit.READY+"\n").encode()
        self.segment=b"\n".join(mark.encode() for mark in (
            "desktop Apps search query acknowledged","desktop Apps keyboard selection acknowledged",
            "desktop Utility key acknowledged","desktop Settings closed",
            "R031.1 user switched to Files app","R031.1 user switched to Terminal app",
            "desktop Window Switcher opened","desktop Window Switcher canceled"))+b"\n"
        self.after=(audit.SHUTDOWN+"\n"+audit.STOPPED+"\n").encode()
        self.notes_segment=(("desktop Notes opened from launcher\n"
            "desktop Apps keyboard selection acknowledged\n")+(audit.ACK+"\n")*8+
            "R031.1 user switched to Files app\n").encode()
        self.payload["switcher.serial.log"]=self.before+self.segment+self.notes_segment+self.after
        self.receipt={
            "revision":REVISION,"framebuffer_size":[640,480],
            "scope":"normal-desktop window switcher keyboard and pointer",
            "native_pilot":{
                "scope":audit.PILOT_SCOPE,"captures":list(audit.CAPTURES),
                "serial_range":[len(self.before),len(self.before)+len(self.segment)],
                "serial_sha256":audit.sha256(self.segment),"storage_unchanged":True,
                "selected_media_before_sha256":MEDIA,"selected_media_after_sha256":MEDIA,
            },
        }
        self.receipt["notes_help"]={"scope":audit.NOTES_HELP_SCOPE,
            "captures":list(audit.NOTES_HELP_CAPTURE_NAMES),
            "serial_range":[len(self.before)+len(self.segment),
                            len(self.before)+len(self.segment)+len(self.notes_segment)],
            "serial_sha256":audit.sha256(self.notes_segment),"storage_unchanged":True,
            "selected_media_before_sha256":MEDIA,"selected_media_after_sha256":MEDIA}
        self.refresh()
        self.notes_pixels=patch.object(audit,"verify_notes_help_topic").start()
        self.text=patch.object(audit,"verify_text_pixels").start()
        self.title=patch.object(audit,"verify_hindi_title").start()
        self.switcher=patch.object(audit,"verify_hindi_switcher").start()
        self.addCleanup(patch.stopall)

    def refresh(self):
        self.receipt["sha256"]={n:audit.sha256(data) for n,data in self.payload.items() if n!="receipt.json"}
        self.payload["receipt.json"]=json.dumps(self.receipt).encode()

    def check(self,revision=REVISION):
        def read(name,maximum):
            value=self.payload[name]
            self.assertGreater(len(value),0)
            self.assertLessEqual(len(value),maximum)
            return value
        return audit.audit_members(read,set(self.payload),revision)

    def test_replays_all_exact_capture_states(self):
        result=self.check()
        self.assertEqual(result["viewport"],[640,480])
        self.assertEqual(list(result["captures"]),audit.CAPTURES)
        self.assertEqual([call.args[1] for call in self.title.call_args_list],["FILES","TERMINAL","FILES"])
        self.assertEqual([call.kwargs["enabled"] for call in self.title.call_args_list],[True,True,False])
        self.switcher.assert_called_once()
        self.assertIn(("calculator-value","15"),[call.args[1:] for call in self.text.call_args_list])
        self.assertEqual(result["serial_sha256"],audit.sha256(self.segment))

    def test_notes_help_is_a_separate_exact_read_only_slice(self):
        result=self.check()
        self.assertEqual(list(result["notes_help"]["captures"]),audit.NOTES_HELP_CAPTURE_NAMES)
        self.assertEqual([call.args[1] for call in self.notes_pixels.call_args_list],list(range(1,7)))
        self.assertEqual(result["notes_help"]["serial_sha256"],audit.sha256(self.notes_segment))

    def test_notes_scope_cannot_overlap_the_compositor_pilot(self):
        self.receipt["notes_help"]["serial_range"][0]=len(self.before)
        self.refresh()
        with self.assertRaisesRegex(ValueError,"overlaps"):
            self.check()

    def test_notes_scope_rejects_rehashed_storage_and_missing_ack(self):
        for segment in (self.notes_segment+audit.NAMED_COMMIT.encode(),
                        self.notes_segment.replace(audit.ACK.encode(),b"not-ack"),
                        audit.ACK.encode()+b"\n"+self.notes_segment,
                        self.notes_segment+audit.ACK.encode()+b"\n"):
            self.payload["switcher.serial.log"]=self.before+self.segment+segment+self.after
            self.receipt["notes_help"]["serial_range"][1]=len(self.before)+len(self.segment)+len(segment)
            self.receipt["notes_help"]["serial_sha256"]=audit.sha256(segment)
            self.refresh()
            with self.assertRaises(AssertionError):
                self.check()

    def test_wrong_revision_fails(self):
        with self.assertRaisesRegex(ValueError,"wrong exact revision"):
            self.check("c"*40)

    def test_changed_frame_even_if_valid_ppm_fails_hash(self):
        name=audit.CAPTURES[1]
        original=self.payload[name]
        self.payload[name]=original[:-1]+b"\x01"
        with self.assertRaisesRegex(ValueError,"digest mismatch"):
            self.check()

    def test_extra_or_missing_capture_fails(self):
        self.payload["unexpected.ppm"]=self.payload[audit.CAPTURES[0]]
        with self.assertRaisesRegex(ValueError,"unindexed"):
            self.check()
        del self.payload["unexpected.ppm"]
        del self.payload[audit.CAPTURES[-1]]
        self.refresh()
        with self.assertRaisesRegex(ValueError,"missing required"):
            self.check()

    def test_rehashed_forbidden_serial_marker_still_fails(self):
        self.segment+=audit.NAMED_COMMIT.encode()+b"\n"
        self.payload["switcher.serial.log"]=self.before+self.segment+self.notes_segment+self.after
        self.receipt["native_pilot"]["serial_range"][1]=len(self.before)+len(self.segment)
        self.receipt["native_pilot"]["serial_sha256"]=audit.sha256(self.segment)
        self.receipt["notes_help"]["serial_range"]=[len(self.before)+len(self.segment),len(self.before)+len(self.segment)+len(self.notes_segment)]
        self.refresh()
        with self.assertRaisesRegex(ValueError,"forbidden"):
            self.check()

    def test_missing_physical_marker_even_with_consistent_hashes_fails(self):
        self.segment=self.segment.replace(b"desktop Utility key acknowledged",b"unrelated")
        self.payload["switcher.serial.log"]=self.before+self.segment+self.notes_segment+self.after
        self.receipt["native_pilot"]["serial_range"][1]=len(self.before)+len(self.segment)
        self.receipt["native_pilot"]["serial_sha256"]=audit.sha256(self.segment)
        self.receipt["notes_help"]["serial_range"]=[len(self.before)+len(self.segment),len(self.before)+len(self.segment)+len(self.notes_segment)]
        self.refresh()
        with self.assertRaisesRegex(ValueError,"physical action marker"):
            self.check()

    def test_boundary_cannot_include_shutdown(self):
        self.receipt["native_pilot"]["serial_range"][1]=len(self.payload["switcher.serial.log"])
        self.refresh()
        with self.assertRaisesRegex(ValueError,"complete boot"):
            self.check()

    def test_media_receipt_mismatch_fails(self):
        self.receipt["native_pilot"]["selected_media_after_sha256"]="c"*64
        self.refresh()
        with self.assertRaisesRegex(ValueError,"media digests"):
            self.check()

    def test_pilot_oracle_failure_propagates_even_when_hashes_match(self):
        self.title.side_effect=AssertionError("wrong shaped pixels")
        with self.assertRaisesRegex(AssertionError,"shaped pixels"):
            self.check()

    def test_directory_and_trusted_zip_replay_same_frames(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);folder=root/"native-fixture";folder.mkdir()
            for n,data in self.payload.items():
                (folder/n).write_bytes(data)
            direct=audit.audit_directory(root,REVISION)
            archive=root/"fixture.zip"
            with zipfile.ZipFile(archive,"w",compression=zipfile.ZIP_DEFLATED) as z:
                for n,data in self.payload.items():z.writestr("native-fixture/"+n,data)
            digest=hashlib.sha256(archive.read_bytes()).hexdigest()
            self.assertEqual(direct,audit.audit_archive(archive,REVISION,digest))
            with self.assertRaisesRegex(ValueError,"archive digest mismatch"):
                audit.audit_archive(archive,REVISION,"0"*64)
            with zipfile.ZipFile(archive,"a") as z:z.writestr("../escape",b"bad")
            with self.assertRaisesRegex(ValueError,"unsafe"):
                audit.audit_archive(archive,REVISION,hashlib.sha256(archive.read_bytes()).hexdigest())


if __name__=="__main__":
    unittest.main()
