"""Offline Settings receipt replay negative controls, independent of QEMU."""
import hashlib
import json
import struct
from unittest.mock import patch
import sys
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
try:
    from audit_slint_about_artifact import audit, audit_matrix, compare_measurements, compare_recovery_measurements, fault_boundary, FRAME_SCOPE, RECOVERY_SCOPE, SOURCE_ROOT, recovery_source_identity, portable_content_digest, verify_matrix_summary
    from test_slint_about_qemu import FRAME_PRESENTED_LINE, FRAME_PUBLISHED_LINE, verify_samples, verify_pressure_receipt, verify_recovery_pressure
finally:
    sys.path.pop(0)


class AboutArtifactAudit(unittest.TestCase):
    def serial(self, geometry):
        cards = ["Display"] + ["About"] * 8 + ["Shortcuts"] * 8 + ["About", "Shortcuts", "Display"] * 2
        rows = []
        for index, card in enumerate(cards):
            for state in ("open", "closed"):
                rows.extend((FRAME_PRESENTED_LINE,
                    f"IndianOS user: desktop PID4 frame metrics cycles=0x{index+1:016x} calls=0x{geometry[1]+5:016x} pixels=0x{geometry[0]*geometry[1]:016x}".encode(),
                    f"IndianOS user: desktop PID4 Slint {card} {state} heap=0x0d18 peak=0x1250".encode(),
                    FRAME_PUBLISHED_LINE))
        return b"\n".join(rows) + b"\n"

    def receipt(self, data, geometry):
        actual = verify_samples(data, geometry)
        return {"open_close_cycles": 8, "shortcuts_open_close_cycles": 8,
                "card_round_trips": 2, "display_open_close_cycles": 3,
                "retained_heap_bytes": 3352, "shortcuts_retained_heap_bytes": 3352,
                "slint_peak_heap_bytes": 4688, "cold_display_frame_cycles": actual["ColdFrame"],
                "max_warm_display_frame_cycles": actual["WarmFrame"],
                "settings_card_frame_work": actual["CardFrameWork"],
                "settings_card_frame_scope": FRAME_SCOPE, "pid4_recovery_scope": RECOVERY_SCOPE}

    def test_replay_rejects_claims_not_supported_by_serial(self):
        for geometry in ((640, 480), (1280, 800)):
            serial = self.serial(geometry)
            receipt = self.receipt(serial, geometry)
            self.assertEqual(len(compare_measurements(receipt, serial, geometry)["CardFrameWork"]), 46)
            for key, bad in (("retained_heap_bytes", 12), ("slint_peak_heap_bytes", 1),
                             ("cold_display_frame_cycles", 0), ("settings_card_frame_work", []),
                             ("settings_card_frame_scope", "hardware latency"),
                             ("pid4_recovery_scope", "active gesture recovered")):
                with self.subTest(geometry=geometry, key=key), self.assertRaises(AssertionError):
                    compare_measurements(dict(receipt, **{key: bad}), serial, geometry)
            with self.assertRaises(AssertionError):
                compare_measurements(receipt, serial.replace(b"heap=0x0d18", b"heap=0x0d19", 1), geometry)

    def test_healthy_pressure_receipt_is_bound_to_first_open_and_exact_reclamation(self):
        geometry = (640, 480)
        old = self.serial(geometry)
        marker = b"IndianOS user: desktop PID4 allocator pressure used=0x0fa0 reclaimed=0x0fa0 ordinary=0x1250 pressure=0x7fa0\n"
        first_open = b"IndianOS user: desktop PID4 Slint Display open"
        serial = old.replace(first_open, marker + first_open, 1)
        expected = {"used_before": 4000, "used_after": 4000, "ordinary_peak_before": 4688, "pressure_peak": 32672}
        self.assertEqual(verify_samples(serial, geometry, require_pressure=True)["Pressure"], expected)
        # The real 32 KiB linked-list arena can be exactly full before a
        # fallible additional allocation is rejected; exceed, not equality,
        # is invalid for the deliberate pressure peak.
        full = serial.replace(b"pressure=0x7fa0", b"pressure=0x8000")
        self.assertEqual(verify_samples(full, geometry, require_pressure=True)["Pressure"]["pressure_peak"], 32768)
        receipt = self.receipt(serial, geometry)
        receipt["pid4_heap_pressure"] = expected
        self.assertEqual(compare_measurements(receipt, serial, geometry)["Pressure"], expected)
        for bad in (old, serial.replace(b"reclaimed=0x0fa0", b"reclaimed=0x0fa1"),
                    serial.replace(b"pressure=0x7fa0", b"pressure=0x8001"),
                    serial.replace(b"pressure=0x7fa0", b"pressure=0x1250"),
                    marker + old, serial + marker,
                    serial.replace(b"ordinary=0x1250", b"ordinary=0x1260")):
            with self.subTest(bad=bad[:120]), self.assertRaises(AssertionError):
                verify_samples(bad, geometry, require_pressure=True)
        with self.assertRaises(AssertionError):
            compare_measurements(self.receipt(serial, geometry), serial, geometry)
        with self.assertRaises(AssertionError):
            compare_measurements(dict(receipt, pid4_heap_pressure={}), serial, geometry)
        # Old archives remain replayable without gaining a pressure claim.
        self.assertIsNone(verify_pressure_receipt(old))

    def test_replacement_requires_one_new_pressure_receipt_on_each_process(self):
        geometry = (640, 480)
        marker = b"IndianOS user: desktop PID4 allocator pressure used=0x0fa0 reclaimed=0x0fa0 ordinary=0x1250 pressure=0x7fa0\n"
        frame = FRAME_PRESENTED_LINE+b"\n"+(b"IndianOS user: desktop PID4 frame metrics cycles=0x000000000000000a calls=0x0000000000000300 pixels=0x000000000004b000\n")
        opened=b"IndianOS user: desktop PID4 Slint About open heap=0x0d18 peak=0x1250\n"
        closed=b"IndianOS user: desktop PID4 Slint About closed heap=0x0d18 peak=0x1250\n"
        pub=FRAME_PUBLISHED_LINE+b"\n"
        before=frame+marker+opened+pub+frame+closed+pub
        serial=before+b"IndianOS: G4 compositor-only replacement ready\n"+before
        actual=verify_recovery_pressure(serial,len(before),required=True)
        self.assertEqual(actual["before"],actual["after"])
        compare_recovery_measurements({"pid4_recovery_heap_pressure":actual},serial,len(before),geometry)
        with self.assertRaises(AssertionError):
            compare_recovery_measurements({},serial,len(before),geometry)
        with self.assertRaises(AssertionError):
            verify_recovery_pressure(before+b"IndianOS: G4 compositor-only replacement ready\n"+before.replace(marker,b""),len(before),required=True)
        with self.assertRaises(AssertionError):
            verify_recovery_pressure(before+b"IndianOS: G4 compositor-only replacement ready\n"+before.replace(b"pressure=0x7fa0",b"pressure=0x7000"),len(before),required=True)

    def test_recovery_measurement_index_is_not_inferred_or_trusted(self):
        frame = FRAME_PRESENTED_LINE+b"\n"+(b"IndianOS user: desktop PID4 frame metrics cycles=0x000000000000000a calls=0x0000000000000300 pixels=0x000000000004b000\n")
        opened=b"IndianOS user: desktop PID4 Slint About open heap=0x0d18 peak=0x1250\n"
        closed=b"IndianOS user: desktop PID4 Slint About closed heap=0x0d18 peak=0x1250\n"
        pub=FRAME_PUBLISHED_LINE+b"\n"
        before=frame+opened+pub+frame+closed+pub
        serial=before+b"IndianOS: G4 compositor-only replacement ready\n"+before
        actual,indexed=compare_recovery_measurements({},serial,len(before),(640,480))
        self.assertFalse(indexed)
        self.assertEqual(compare_recovery_measurements({"pid4_recovery_frame_work":actual},serial,len(before),(640,480)),(actual,True))
        for invalid in (None,{},{"before":actual["after"]}):
            with self.assertRaises(AssertionError):
                compare_recovery_measurements({"pid4_recovery_frame_work":invalid},serial,len(before),(640,480))

    def test_source_bundle_requires_archive_membership_code_and_symbols(self):
        elf = bytearray(4104)
        elf[:7] = b"\x7fELF\x02\x01\x01"
        struct.pack_into("<Q", elf, 32, 64)
        struct.pack_into("<HH", elf, 54, 56, 1)
        struct.pack_into("<IIQQQQQQ", elf, 64, 1, 5, 4096, 0x400000, 0x400000, 8, 8, 4096)
        elf[-8:] = b"12345678"
        entries = [(b"/bin/init", b"init"), (b"/bin/compositor", bytes(elf))]
        body = b"".join(struct.pack("<HHI", len(n), 0, len(v)) + n + v for n, v in entries)
        source = {SOURCE_ROOT+"kernel.elf": b"test kernel",
                  SOURCE_ROOT+"compositor.elf": bytes(elf),
                  SOURCE_ROOT+"initramfs.img": b"INDRAM01"+struct.pack("<II", 2, 16+len(body))+body}
        debugger = b"kernel ACTIVE_PROCESS=0x1234; compositor ROW=0x400000\nexpected code=3132333435363738; injection RIP=0x60000000\n"
        # The host synthetic fixture has no ELF symbol table; actual CI archive
        # replays use real nm and both retained binaries.
        with patch("audit_slint_about_artifact.unique_symbol", side_effect=[0x1234, 0x400000]):
            actual,indexed = recovery_source_identity({}, source, debugger)
        self.assertFalse(indexed)
        receipt = {"pid4_recovery_source_sha256": actual["sha256"]}
        with patch("audit_slint_about_artifact.unique_symbol", side_effect=[0x1234, 0x400000]):
            self.assertEqual(recovery_source_identity(receipt, source, debugger), (actual,True))
        for bad in (None, {}, dict(actual["sha256"], **{SOURCE_ROOT+"kernel.elf":"0"*64})):
            with self.assertRaisesRegex(AssertionError, "receipt|digest"):
                recovery_source_identity({"pid4_recovery_source_sha256": bad}, source, debugger)
        with self.assertRaisesRegex(AssertionError, "differs from initramfs"):
            recovery_source_identity({}, dict(source, **{SOURCE_ROOT+"compositor.elf": b"wrong"}), debugger)
        with self.assertRaisesRegex(AssertionError, "debugger code"):
            recovery_source_identity({}, source, debugger.replace(b"3132333435363738",b"3032333435363738"))
        with self.assertRaisesRegex(AssertionError, "ambiguous"):
            recovery_source_identity({}, source, debugger+debugger)
        with patch("audit_slint_about_artifact.unique_symbol", side_effect=[0x1234, 0x400001]):
            with self.assertRaisesRegex(AssertionError, "ELF symbols"):
                recovery_source_identity({}, source, debugger)

    def test_duplicate_nested_receipt_key_is_not_silently_overwritten(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "evidence.zip"
            with zipfile.ZipFile(path, "w") as z:
                z.writestr("receipt.json", '{"revision":"'+ "a"*40 +'","viewport":"640x480","evidence_sha256":{"a":"first","a":"second"}}')
            with self.assertRaisesRegex(AssertionError, "duplicate receipt key"):
                audit(path, "a"*40, hashlib.sha256(path.read_bytes()).hexdigest(), "640x480")

    def test_matrix_requires_distinct_exact_viewports_and_matching_indexed_sources(self):
        from copy import deepcopy
        rev, digest, peer_digest = "a"*40, "b"*64, "c"*64
        identity = {"sha256": {SOURCE_ROOT+"kernel.elf": "1"*64,
                               SOURCE_ROOT+"compositor.elf": "2"*64,
                               SOURCE_ROOT+"initramfs.img": "3"*64},
                    "kernel_active_process": "0x1234", "compositor_frame_row": "0x400000",
                    "expected_executable_bytes": "1234567890abcdef"}
        first = {"revision": rev, "viewport": "1280x800", "artifact_sha256": digest, "content_sha256": "5"*64,
                 "healthy_final_files_capture": True, "recovery_frame_work_indexed": True,
                 "recovery_sources_indexed": True, "recovery_source_identity": identity}
        peer = dict(deepcopy(first), viewport="640x480", artifact_sha256=peer_digest, content_sha256="6"*64)
        args = (Path("wide.zip"), Path("compact.zip"), rev, digest, peer_digest, "1280x800")
        with patch("audit_slint_about_artifact.audit", side_effect=[first, peer]) as replay:
            result = audit_matrix(*args)
        self.assertEqual(replay.call_count, 2)
        self.assertEqual(result["shared_recovery_source_identity"], identity)
        self.assertEqual(set(result["viewports"]), {"1280x800", "640x480"})
        for bad in (dict(peer, revision="d"*40),dict(peer, viewport="1280x800"),
                    dict(peer, artifact_sha256=digest),dict(peer, recovery_sources_indexed=False),
                    dict(peer, recovery_frame_work_indexed=False),dict(peer, healthy_final_files_capture=False)):
            with patch("audit_slint_about_artifact.audit",side_effect=[first,bad]), self.assertRaises(AssertionError):
                audit_matrix(*args)
        for key in ("sha256","compositor_frame_row","expected_executable_bytes"):
            bad=deepcopy(peer)
            if key=="sha256": bad["recovery_source_identity"][key][SOURCE_ROOT+"kernel.elf"]="4"*64
            else: bad["recovery_source_identity"][key]="0"
            with patch("audit_slint_about_artifact.audit",side_effect=[first,bad]), self.assertRaisesRegex(AssertionError,"source identity"):
                audit_matrix(*args)
        for same in ((Path("wide.zip"),Path("wide.zip"),rev,digest,peer_digest,"1280x800"),
                     (Path("wide.zip"),Path("compact.zip"),rev,digest,digest,"1280x800")):
            with patch("audit_slint_about_artifact.audit") as replay, self.assertRaisesRegex(AssertionError,"distinct"):
                audit_matrix(*same)
            replay.assert_not_called()

    def test_portable_identity_ignores_container_encoding_but_binds_names_and_bytes(self):
        from copy import deepcopy
        files={"receipt.json":b"receipt","frame.ppm":b"some bytes","nested/kernel.elf":b"ELF"}
        with tempfile.TemporaryDirectory() as folder:
            paths=[Path(folder)/"one.zip",Path(folder)/"two.zip"]
            for path,compression,items in zip(paths,(zipfile.ZIP_STORED,zipfile.ZIP_DEFLATED),
                                               (files.items(),reversed(list(files.items())))):
                with zipfile.ZipFile(path,"w",compression) as z:
                    for name,raw in items:z.writestr(name,raw)
            self.assertNotEqual(paths[0].read_bytes(),paths[1].read_bytes())
            hashes=[]
            for p in paths:
                with zipfile.ZipFile(p) as z:
                    hashes.append({n:hashlib.sha256(z.read(n)).hexdigest() for n in z.namelist()})
            self.assertEqual(portable_content_digest(hashes[0]),portable_content_digest(hashes[1]))
        original=hashes[0];digest=portable_content_digest(original)
        for name in original:
            altered=deepcopy(original);altered[name]="0"*64
            self.assertNotEqual(portable_content_digest(altered),digest)
        renamed=dict(original);renamed["renamed.ppm"]=renamed.pop("frame.ppm")
        self.assertNotEqual(portable_content_digest(renamed),digest)

    def test_matrix_summary_allows_only_repacked_zip_hash_difference(self):
        from copy import deepcopy
        result={"revision":"a"*40,"scope":"test","shared_recovery_source_identity":{"source":"b"*64},
                "viewports":{"1280x800":{"viewport":"1280x800","artifact_sha256":"c"*64,
                            "content_sha256":"d"*64,"retained_heap_bytes":3352},
                             "640x480":{"viewport":"640x480","artifact_sha256":"e"*64,
                            "content_sha256":"f"*64,"retained_heap_bytes":3352}}}
        repacked=deepcopy(result)
        repacked["viewports"]["1280x800"]["artifact_sha256"]="1"*64
        repacked["viewports"]["640x480"]["artifact_sha256"]="2"*64
        with tempfile.TemporaryDirectory() as folder:
            path=Path(folder)/"ci-summary.zip"
            def write(data,extra=False):
                with zipfile.ZipFile(path,"w") as z:
                    z.writestr("slint-about-matrix-summary.json",json.dumps(data))
                    if extra:z.writestr("unexpected.json","{}")
                return hashlib.sha256(path.read_bytes()).hexdigest()
            digest=write(repacked)
            verify_matrix_summary(path,digest,result)
            with self.assertRaisesRegex(AssertionError,"digest"):
                verify_matrix_summary(path,"0"*64,result)
            for key,value in (("content_sha256","0"*64),("retained_heap_bytes",1),("viewport","640x480")):
                bad=deepcopy(repacked);bad["viewports"]["1280x800"][key]=value
                with self.assertRaises(AssertionError):verify_matrix_summary(path,write(bad),result)
            bad=deepcopy(repacked);del bad["viewports"]["640x480"]["content_sha256"]
            with self.assertRaisesRegex(AssertionError,"portable"):
                verify_matrix_summary(path,write(bad),result)
            with self.assertRaisesRegex(AssertionError,"contents"):
                verify_matrix_summary(path,write(repacked,True),result)

    def test_unique_exact_boundary(self):
        self.assertEqual(fault_boundary(b"unrelated\nG4 fault serial boundary: 12345\n"), 12345)
        for bad in (b"", b"G4 fault serial boundary: 0\n", b"prefix G4 fault serial boundary: 1\n",
                    b"G4 fault serial boundary: 1\nG4 fault serial boundary: 2\n"):
            with self.assertRaises(AssertionError):
                fault_boundary(bad)

    def test_rejects_duplicate_archive_and_wrong_revision(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "evidence.zip"
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", UserWarning)
                with zipfile.ZipFile(path, "w") as z:
                    z.writestr("receipt.json", "{}")
                    z.writestr("receipt.json", "{}")
            with self.assertRaisesRegex(AssertionError, "digest"):
                audit(path, "a"*40, "b"*64, "640x480")
            with self.assertRaisesRegex(AssertionError, "ambiguous"):
                audit(path, "a"*40, hashlib.sha256(path.read_bytes()).hexdigest(), "640x480")
            with zipfile.ZipFile(path, "w") as z:
                z.writestr("receipt.json", '{"revision":"'+"b"*40+'","viewport":"640x480"}')
            with self.assertRaisesRegex(AssertionError, "revision"):
                audit(path, "a"*40, hashlib.sha256(path.read_bytes()).hexdigest(), "640x480")
