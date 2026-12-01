"""Negative controls for mixed-driver publication and scope evidence."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g6_flush_acceptance import head
from test_g8_driver_stress_qemu import (
    DESCRIPTOR_SYNC, FOCUS, NAMED_COMMIT, POSITIONED_WRITE, READ, START, TOTAL, WORDS,
    content, verify_payload, verify_retained, verify_round,
)


def work():
    begin = b"prior boot\n"
    focuses = ((FOCUS + "Files").encode(), (FOCUS + "Terminal").encode())
    write = (DESCRIPTOR_SYNC, POSITIONED_WRITE, b"IndianOS user: " + NAMED_COMMIT.encode())
    read = (READ + content("alpha")).encode() + b"\n"
    prefix = b"\n".join((*focuses, b""))
    mutation = b"\n".join((*write, b""))
    return begin, prefix, mutation, read


def verify(parts):
    begin, prefix, mutation, read = parts
    output = b"".join(parts)
    verify_round(output, len(begin), len(begin + prefix), len(begin + prefix + mutation),
                 len(output), content("alpha"))


class G8DriverStressAcceptance(unittest.TestCase):
    def test_sustained_profile_rejects_previous_four_round_receipt(self):
        self.assertEqual(len(WORDS), 12)
        self.assertEqual(len(set(WORDS)), len(WORDS))
        self.assertTrue(all(len(word) == 5 and word.isascii() and word.islower() for word in WORDS))
        revision = "a" * 40
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            (folder / "receipt.json").write_text(json.dumps({
                "revision": revision, "rounds": [None] * 4,
            }))
            with self.assertRaisesRegex(AssertionError, "incomplete driver workload"):
                verify_retained(folder, revision)

    def test_round_requires_exact_fresh_focus_sync_commit_read_order(self):
        parts = work()
        verify(parts)
        begin, focus, mutation, read = parts
        for bad in ((begin, focus.replace(b"Files", b"Terminal"), mutation, read),
                    (begin, focus, mutation.replace(DESCRIPTOR_SYNC + b"\n", b""), read),
                    (begin, focus, mutation + mutation, read),
                    (begin, focus, mutation, read + read),
                    (begin, focus, mutation, read.replace(b"alpha", b"omega")),
                    (begin, focus, mutation, read + b"FATAL\n")):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                verify(bad)

    def test_round_rejects_head_skip_stale_data_and_unrelated_sectors(self):
        original = bytearray(TOTAL * 512)
        start = START * 512
        old = b"HELLO INDIANOS"
        new = content("alpha").encode()
        original[start:start+512] = head(2, 0, old)
        original[start+512:start+1024] = head(1, 0, old)
        original[start+1024:start+1024+len(old)] = old
        candidate = original.copy()
        candidate[start+512:start+1024] = head(3, 1, new)
        offset = (START+6) * 512
        candidate[offset:offset+len(new)] = new
        verify_payload(original, original, candidate, 1, new.decode())
        for which in (0, (START+18)*512, offset):
            altered = candidate.copy()
            altered[which] ^= 1
            with self.subTest(sector=which//512), self.assertRaises(AssertionError):
                verify_payload(original, original, altered, 1, new.decode())
        with self.assertRaises(AssertionError):
            verify_payload(original, original, candidate, 2, new.decode())
