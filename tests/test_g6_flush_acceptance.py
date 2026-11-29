"""Negative controls for phase-specific ATA flush recovery evidence."""
from pathlib import Path
import struct
import sys
import unittest
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g6_flush_qemu import (
    FLUSH_ERROR, NEW, OLD, START, WRITE_ERROR, fault_config, prime_unreferenced_banks,
    verify_fault_receipt, verify_flush_media,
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
        for phase, writes in (("data", 1), ("data-tail", 4), ("metadata", 5)):
            config = fault_config(phase)
            self.assertEqual(config.count('event = "write_aio"'), writes)
            self.assertIn(f'[inject-error]\nevent = "flush_to_disk"\nstate = "{writes + 1}"', config)

        rule_setup, failure = fault_config("metadata-write").split("[inject-error]")
        self.assertEqual(rule_setup.count('event = "write_aio"'), 4)
        self.assertIn('event = "write_aio"\nstate = "5"', failure)

    def test_fresh_native_flush_error_required_and_success_is_forbidden(self):
        refusal = b"desktop shutdown refused: selected volume sync failed\n"
        marker = FLUSH_ERROR + b"0x41 error=0x04\n"
        prior = b"prior boot\n"
        good = prior + marker + refusal
        verify_fault_receipt(good, len(prior))
        write_trace = good.replace(FLUSH_ERROR, WRITE_ERROR)
        verify_fault_receipt(write_trace, len(prior), "metadata-write")
        for trace, phase in ((good, "metadata-write"), (write_trace, "data-tail"),
                             (write_trace + marker, "metadata-write")):
            with self.subTest(trace=trace), self.assertRaises(AssertionError):
                verify_fault_receipt(trace, len(prior), phase)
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

    def test_late_fault_requires_every_unreferenced_bank_sector_and_old_catalog(self):
        source = bytearray(TOTAL * 512)
        start = START * 512
        source[start:start+512] = head(2, 0, OLD)
        source[start+512:start+1024] = head(1, 1, OLD)
        source[start+1024:start+1024+len(OLD)] = OLD
        source[start+3072:start+3072+len(OLD)] = OLD
        before = prime_unreferenced_banks(source)
        payload = (START+10)*512  # Only bank 2 is not referenced by either head.
        self.assertEqual(before[:payload], source[:payload])
        self.assertEqual(before[payload+2048:], source[payload+2048:])
        self.assertEqual(before[payload+1536], 0xa4)
        after = bytearray(before)
        after[payload:payload+2048] = NEW.ljust(2048, b"\0")
        for phase in ("data-tail", "metadata-write"):
            self.assertEqual(verify_flush_media(before, after, phase), OLD)
            for sector in range(4):
                wrong = after.copy()
                at = payload + sector*512
                wrong[at:at+512] = before[at:at+512]
                with self.subTest(phase=phase, missing_sector=sector), self.assertRaises(AssertionError):
                    verify_flush_media(before, wrong, phase)
            wrong = after.copy()
            wrong[start+512:start+1024] = head(3, 2, NEW)
            with self.assertRaises(AssertionError):
                verify_flush_media(before, wrong, phase)


if __name__ == "__main__":
    unittest.main()
