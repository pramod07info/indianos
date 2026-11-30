import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from test_g8_trap_stack_qemu import stack_sample


class G8TrapStackSamples(unittest.TestCase):
    def test_realistic_read_and_write_sample(self):
        self.assertEqual(stack_sample(1, 8, 80 * 1024, 0, 128 * 1024), {
            "pid": 1, "cpl": 0, "used": 48 * 1024, "reserve": 80 * 1024,
            "capacity": 128 * 1024,
        })

    def test_unowned_and_low_reserve_samples_denied(self):
        for pid, cs, rsp in ((2, 8, 65536), (1, 0x23, 65536), (1, 8, -8),
                             (1, 8, 8 * 1024), (1, 8, 80 * 1024 + 1),
                             (1, 8, 127 * 1024), (1, 8, 128 * 1024)):
            with self.subTest(pid=pid, cs=cs, rsp=rsp), self.assertRaises(AssertionError):
                stack_sample(pid, cs, rsp, 0, 128 * 1024)
