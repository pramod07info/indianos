import json
import struct
import zlib
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g7_native_files_qemu import (
    ACL_COLD, ACL_MUTATION, COLD, DENIALS, G6_COLD, G6_MUTATION, MUTATION, READY,
    verify_acl_media, verify_boot, verify_phase, verify_retained,
)
from test_normal_desktop_qemu import COUNT, START, TOTAL


def serial(markers):
    return b"\r\n".join((*markers, READY.encode(), b""))


class G7NativeFilesEvidenceTest(unittest.TestCase):
    def test_complete_ordered_mutation_and_cold_receipts(self):
        verify_boot(serial(MUTATION), MUTATION)
        verify_boot(serial(COLD), COLD)

    def test_rejects_mixed_or_incomplete_boot_receipts(self):
        for bad in (MUTATION[::-1], MUTATION[:-1], MUTATION + (DENIALS,), COLD):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                verify_boot(serial(bad), MUTATION)
        for bad in (serial(COLD).split(b"\r\n", 1)[1], serial(COLD) + b"IndianOS: FATAL\n",
                    READY.encode() + b"\n" + b"\n".join(COLD) + b"\n"):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                verify_boot(bad, COLD)

    def test_retained_media_must_change_only_on_mutation_boot(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "mutate.serial.log").write_bytes(serial(MUTATION))
            (root / "cold.serial.log").write_bytes(serial(COLD))
            evidence = root / "media.json"
            media = {"original": "a" * 64, "after_mutation": "b" * 64,
                     "after_cold_readback": "b" * 64}
            evidence.write_text(json.dumps(media))
            verify_retained(root)
            for bad in ({"original": "b" * 64}, {"after_cold_readback": "c" * 64},
                        {"after_cold_readback": "not-a-digest"}):
                evidence.write_text(json.dumps({**media, **bad}))
                with self.subTest(bad=bad), self.assertRaises(AssertionError):
                    verify_retained(root)

    def test_writer_fixture_requires_both_orderings_lease_and_cold_actor_receipts(self):
        verify_phase(serial(G6_MUTATION + ACL_MUTATION + MUTATION), "mutate", MUTATION, True)
        verify_phase(serial(G6_COLD + ACL_COLD + COLD), "cold", COLD, True)
        verify_phase(serial(MUTATION), "mutate", MUTATION, False)
        for g6 in ((), G6_MUTATION[::-1], G6_MUTATION[:2] + G6_MUTATION[3:],
                   G6_MUTATION[:1] + G6_MUTATION[2:], G6_COLD):
            with self.subTest(g6=g6), self.assertRaises(AssertionError):
                verify_phase(serial(g6 + ACL_MUTATION + MUTATION), "mutate", MUTATION, True)
        for acl in ((), ACL_MUTATION[::-1], ACL_MUTATION[1:], ACL_COLD):
            with self.subTest(acl=acl), self.assertRaises(AssertionError):
                verify_phase(serial(G6_MUTATION + acl + MUTATION), "mutate", MUTATION, True)
        with self.assertRaises(AssertionError):
            verify_phase(serial(G6_COLD[:1] + ACL_COLD + COLD), "cold", COLD, True)
        with self.assertRaises(AssertionError):
            verify_phase(serial(G6_COLD + ACL_COLD[:1] + COLD), "cold", COLD, True)

    def test_acl_raw_requires_distinct_persisted_paths_modes_rights_and_data(self):
        def image(files):
            raw = bytearray(TOTAL * 512)
            for slot, (name, mode, uid, rights, payload) in enumerate(files):
                at = (START + 2 + slot*12)*512
                raw[at:at+len(payload)] = payload
            for which in (0, 1):
                head = bytearray(512)
                head[:8] = b"INDR027!"
                struct.pack_into("<IIQ", head, 8, 3, COUNT, which+1)
                for slot, (name, mode, uid, rights, payload) in enumerate(files):
                    off = 32+slot*40
                    head[off:off+len(name)] = name
                    struct.pack_into("<IIBBHHH", head, off+24, len(payload),
                                     zlib.crc32(payload), 0, 1, 0, 0, mode)
                    struct.pack_into("<HH", head, 352+slot*8, uid, rights)
                struct.pack_into("<I", head, 24, zlib.crc32(head))
                at = (START+which)*512
                raw[at:at+512] = head
            return raw

        grant = (b"~fshared~acl-grant", 0o640, 1000, 4, b"acl-new")
        deny = (b"~fshared~acl-deny", 0o644, 1000, 0, b"acl-deny-data")
        verify_acl_media(image([]), populated=False)
        verify_acl_media(image([grant, deny]), populated=True)
        for files in ([grant], [grant, deny, deny],
                      [(grant[0], 0o644, *grant[2:]), deny],
                      [(grant[0], grant[1], 1001, *grant[3:]), deny],
                      [grant, (deny[0], deny[1], 0, 0, deny[-1])],
                      [grant, (*deny[:3], 4, deny[-1])],
                      [grant, (*deny[:4], b"not-the-denied-payload")],
                      [grant, deny, (b"~fshared~acl-g-old", *grant[1:])]):
            with self.subTest(files=files), self.assertRaises(AssertionError):
                verify_acl_media(image(files), populated=True)
        with self.assertRaises(AssertionError):
            verify_acl_media(image([grant]), populated=False)
