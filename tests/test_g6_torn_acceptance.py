"""Controls for claimed mixed-sector and whole-media persistence evidence."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g6_torn_qemu import SECTOR, verify_torn_image
from test_normal_desktop_qemu import START, TOTAL


class G6TornAcceptance(unittest.TestCase):
    def test_torn_requires_both_versions_and_no_unrelated_writes(self):
        before = bytes([0xa5]) * (TOTAL * SECTOR)
        target, split = START + 18, 256
        at = target * SECTOR
        complete = before[:at] + bytes(SECTOR) + before[at+SECTOR:]
        mixed = before[:at] + bytes(split) + before[at+split:]
        self.assertEqual(verify_torn_image(before, complete, mixed, (target,), split)[-1],
                         bytes(split) + b"\xa5" * (SECTOR-split))
        bad = bytearray(mixed)
        bad[at+SECTOR] ^= 1
        for wrong in (before, complete, bad):
            with self.subTest(wrong=wrong[at:at+4]), self.assertRaises(AssertionError):
                verify_torn_image(before, complete, wrong, (target,), split)
        with self.assertRaises(AssertionError):
            verify_torn_image(before, complete, mixed, (target,), split+1)

    def test_metadata_tear_requires_all_preceding_sectors(self):
        before = bytes(TOTAL * SECTOR)
        data_lba = START + 6
        sequence = (*range(data_lba, data_lba+4), START + 1)
        def image(split):
            raw = bytearray(before)
            for lba in sequence[:-1]:
                raw[lba*SECTOR:(lba+1)*SECTOR] = b"\xa1" * SECTOR
            at = sequence[-1]*SECTOR
            raw[at:at+split] = b"\xc1" * split
            return raw
        full, tear = image(SECTOR), image(28)
        verify_torn_image(before, full, tear, sequence, 28)
        tear[data_lba*SECTOR] = 0
        with self.assertRaises(AssertionError):
            verify_torn_image(before, full, tear, sequence, 28)
