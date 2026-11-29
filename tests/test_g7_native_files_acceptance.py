import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g7_native_files_qemu import COLD, DENIALS, MUTATION, READY, verify_boot, verify_retained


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
