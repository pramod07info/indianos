#!/usr/bin/env python3
"""Host-only benchmark of the production QEMU serial drain on an idle pipe.

A real selector waits on an open pipe with no data; there is no QEMU process,
no guest timing claim, and no reduced requested settling duration. Compare
the same script at two revisions with alternating process runs.
"""
import argparse
import json
import os
import selectors
import time

from test_r029_desktop_qemu import QemuSession

class IdleProcess:
    def poll(self):
        return None

def measure(duration: float, repeats: int) -> list[float]:
    read, write = os.pipe()
    session = object.__new__(QemuSession)
    session.proc = IdleProcess()
    session.output = bytearray()
    session.serial_limit = QemuSession.DEFAULT_SERIAL_LIMIT
    session.selector = selectors.DefaultSelector()
    stream = os.fdopen(read, "rb")
    try:
        session.selector.register(stream, selectors.EVENT_READ)
        times = []
        for _ in range(repeats):
            start = time.monotonic()
            session.drain_serial(duration)
            elapsed = time.monotonic() - start
            assert elapsed >= duration and not session.output
            times.append(elapsed)
        return times
    finally:
        session.selector.close()
        stream.close()
        os.close(write)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--duration", type=float, default=0.1)
    parser.add_argument("--repeats", type=int, default=5)
    args = parser.parse_args()
    if not 0 < args.duration <= 1 or not 1 <= args.repeats <= 100:
        parser.error("duration/repeats outside bounded benchmark range")
    print(json.dumps({"requested_seconds": args.duration,
                      "elapsed_seconds": measure(args.duration, args.repeats)}))

if __name__ == "__main__":
    main()
