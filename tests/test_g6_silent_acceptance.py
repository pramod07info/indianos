"""Fail-closed controls for silent ATA response and persistence evidence."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g6_flush_qemu import FLUSH_ERROR, verify_silent_failure
from test_g6_silent_qemu import (
    NEW, OLD, PHASES, SECTOR, fault_plan, verify_backend_log, verify_media,
)
from test_normal_desktop_qemu import DESCRIPTOR_SYNC, START, TOTAL


class G6SilentAcceptance(unittest.TestCase):
    sequence = (START + 6, START + 7, START + 8, START + 9, START + 1)

    def test_every_data_sector_has_distinct_phase(self):
        for count, phase in enumerate(PHASES[:4], 1):
            self.assertEqual(fault_plan(phase, self.sequence), ("drop", self.sequence[:count], OLD))
        self.assertEqual(fault_plan("drop-head", self.sequence), ("drop", self.sequence, OLD))
        self.assertEqual(fault_plan("stale-head", self.sequence), ("stale", self.sequence, NEW))
        self.assertEqual(fault_plan("loss-on-flush", self.sequence), ("volatile", self.sequence[:4], OLD))

    def test_exact_device_events_without_hidden_extra_writes(self):
        def event(name, lba):
            return f"nbdkit: debug: G6_{name} lba={lba} size=512\n"
        a, b = self.sequence[:2]
        first = event("PERSISTED_WRITE", a)
        dropped = event("DROPPED_WRITE", b)
        completed = event("PERSISTED_WRITE", b)
        stale = event("STALE_READ", b)
        verify_backend_log(first + dropped, "drop", (a, b))
        verify_backend_log(first + completed + stale, "stale", (a, b))
        for wrong in (first, dropped + first, first + dropped + completed,
                      first + dropped + "unexpected write outside"):
            with self.subTest(wrong=wrong), self.assertRaises(AssertionError):
                verify_backend_log(wrong, "drop", (a, b))
        for wrong in (first + completed, first + stale + completed, first + dropped + stale):
            with self.subTest(wrong=wrong), self.assertRaises(AssertionError):
                verify_backend_log(wrong, "stale", (a, b))

    def test_successful_flush_loss_follows_the_last_immediate_read(self):
        sequence = self.sequence[:4]
        persisted = "".join(f"G6_PERSISTED_WRITE lba={lba} size=512\n" for lba in sequence)
        ready = f"G6_BEFORE_BARRIER_READ lba={sequence[-1]} size=512\n"
        lost = f"G6_LOST_ON_FLUSH lba={sequence[0]} size=512\n"
        verify_backend_log(persisted + ready + lost, "volatile", sequence)
        for bad in (persisted + lost, persisted + lost + ready, persisted + ready + lost + lost):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                verify_backend_log(bad, "volatile", sequence)

    def test_media_matches_only_the_exact_cut_and_cold_changes_nothing(self):
        before = bytes([0xa5]) * (TOTAL * SECTOR)
        full = bytearray(before)
        for lba in self.sequence:
            full[lba * SECTOR:(lba + 1) * SECTOR] = bytes(SECTOR)
        target = self.sequence[-1] * SECTOR
        dropped = full[:target] + before[target:target + SECTOR] + full[target + SECTOR:]
        verify_media(before, full, dropped, dropped, "drop", self.sequence)
        verify_media(before, full, full, full, "stale", self.sequence)
        for mode, image, cold in (("drop", full, full), ("stale", dropped, dropped),
                                  ("stale", full, dropped), ("drop", dropped, full)):
            with self.subTest(mode=mode), self.assertRaises(AssertionError):
                verify_media(before, full, image, cold, mode, self.sequence)
        corrupted = dropped.copy()
        corrupted[0] ^= 1
        with self.assertRaises(AssertionError):
            verify_media(before, full, corrupted, corrupted, "drop", self.sequence)

    def test_silent_failure_cannot_be_a_reported_ata_fault_or_acknowledged(self):
        boot = b"READY\n"
        refusal = b"desktop shutdown refused: selected volume sync failed\n"
        verify_silent_failure(boot + refusal, len(boot))
        for unexpected in (FLUSH_ERROR, DESCRIPTOR_SYNC):
            with self.subTest(unexpected=unexpected), self.assertRaises(AssertionError):
                verify_silent_failure(boot + refusal + unexpected, len(boot))
        with self.assertRaises(AssertionError):
            verify_silent_failure(boot + b"no storage result\n", len(boot))
