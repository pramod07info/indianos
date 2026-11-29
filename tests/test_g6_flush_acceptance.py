"""Negative controls for phase-specific ATA flush recovery evidence."""
from pathlib import Path
import struct
import sys
import unittest
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g6_flush_qemu import (
    FLUSH_ERROR, NEW, OLD, START, fault_config, verify_fault_receipt, verify_flush_media,
)
from test_normal_desktop_qemu import NAMED_COMMIT, TOTAL


def head(generation, bank, data):
    raw = bytearray(512)
    raw[:8] = b"INDR027!"
    struct.pack_into("<IIQ", raw, 8, 4, 100, generation)
    name = b"~fshared~readme"
    raw[32:32+len(name)] = name
    struct.pack_into("<II", raw, 56, len(data), zlib.crc32(data))
    raw[64:66] = bytes((bank, 1))
    struct.pack_into("<H", raw, 70, 0o777)
    struct.pack_into("<I", raw, 24, zlib.crc32(raw))
    return raw


class G6FlushAcceptance(unittest.TestCase):
    def test_arms_flush_after_sector_write_not_arbitrary_flush_count(self):
        for phase, writes in (("data", 1), ("metadata", 5)):
            config = fault_config(phase)
            self.assertEqual(config.count('event = "write_aio"'), writes)
            self.assertIn(f'[inject-error]\nevent = "flush_to_disk"\nstate = "{writes + 1}"', config)

    def test_fresh_native_flush_error_required_and_success_is_forbidden(self):
        refusal = b"desktop shutdown refused: selected volume sync failed\n"
        marker = FLUSH_ERROR + b"0x41 error=0x04\n"
        prior = b"prior boot\n"
        good = prior + marker + refusal
        verify_fault_receipt(good, len(prior))
        for trace in (prior + refusal, marker + good[len(prior) + len(marker):],
                      good + marker, good.replace(b"0x41", b"0x40"),
                      good + NAMED_COMMIT.encode() + b"\n"):
            with self.subTest(trace=trace), self.assertRaises((AssertionError, ValueError)):
                verify_fault_receipt(trace, len(prior))

    def test_data_phase_keeps_catalog_and_metadata_phase_verifies_exact_new_entry(self):
        before = bytearray(TOTAL * 512)
        start = START * 512
        before[start:start+512] = head(2, 0, OLD)
        before[start+512:start+1024] = head(1, 0, OLD)
        before[start+1024:start+1024+len(OLD)] = OLD
        data = before.copy()
        payload = (START+6)*512
        data[payload:payload+len(NEW)] = NEW
        self.assertEqual(verify_flush_media(before, data, "data"), OLD)
        metadata = data.copy()
        metadata[start+512:start+1024] = head(3, 1, NEW)
        self.assertEqual(verify_flush_media(before, metadata, "metadata"), NEW)
        for image, phase in ((before, "data"), (data, "metadata"), (metadata, "data")):
            with self.subTest(phase=phase), self.assertRaises(AssertionError):
                verify_flush_media(before, image, phase)
        for offset in (0, start+512+24, payload+len(NEW)):
            bad = metadata.copy()
            bad[offset] ^= 1
            with self.subTest(offset=offset), self.assertRaises(AssertionError):
                verify_flush_media(before, bad, "metadata")


if __name__ == "__main__":
    unittest.main()
