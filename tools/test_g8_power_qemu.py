#!/usr/bin/env python3
"""Prove guest-originated QEMU restart and power-off after durable shutdown."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import os
import select
import subprocess
import tempfile
import time

from test_g8_ata_admission_qemu import command
from test_normal_desktop_qemu import READY, TOTAL, verify_boot_stack, verify_guard

READY = READY.encode()
ACPI = b"IndianOS G8: ACPI firmware tables validated"
AVAILABLE = b"IndianOS G8: bounded QEMU power control available"
ARMED = b"IndianOS normal desktop: durable shutdown armed"
CLEAN = b"IndianOS normal desktop: services stopped and resources reclaimed"
RESTART = b"IndianOS G8: guest firmware restart requested"
OFF = b"IndianOS G8: guest firmware power-off requested"
DATA = b"R031.9 Files displayed FILE UPDATED from persistent volume"
UPDATED = b"R031.9 desktop requested Files reload from persistent volume"
REFUSED = b"desktop power request refused: unavailable or selected volume sync failed"
TRANSITIONS = frozenset(("RESET", "SHUTDOWN", "GUEST_PANICKED", "GUEST_CRASHLOADED"))


def validate(serial, events):
    boot = serial.split(RESTART, 1)
    if len(boot) != 2:
        raise AssertionError("missing guest restart dispatch")
    first, second = boot
    verify_boot_stack(first)
    verify_boot_stack(second)
    for output, sequence in [
        (first, (ACPI, AVAILABLE, READY, UPDATED, ARMED, CLEAN)),
        (second, (ACPI, AVAILABLE, DATA, READY, ARMED, CLEAN, OFF)),
    ]:
        pos = [output.find(marker) for marker in sequence]
        if -1 in pos or pos != sorted(set(pos)) or any(output.count(m) != 1 for m in sequence):
            raise AssertionError("boot or clean transition sequence is missing, repeated or unordered")
        retirement = output[pos[sequence.index(ARMED)]:pos[sequence.index(CLEAN)]]
        for pid in range(1, 5):
            if retirement.count(f"IndianOS: PID {pid} REAPED".encode()) != 1:
                raise AssertionError("expected one clean reap of each desktop service")
    if any(bad in serial for bad in (b"IndianOS: FATAL", b"IndianOS desktop: service failed", b"firmware returned; entering read-only recovery")):
        raise AssertionError("unexpected fault during guest power transition")
    lifecycle = [x for x in events if x.get("event") in TRANSITIONS]
    # No host reset/shutdown command, unknown origin, or reset-as-shutdown
    # conversion can count. Some machine versions publish an initial host
    # RESET before any input; the collector starts this stream after READY.
    expected = [("RESET", "guest-reset"), ("SHUTDOWN", "guest-shutdown")]
    if [(e["event"], e.get("data", {}).get("reason")) for e in lifecycle] != expected:
        raise AssertionError(f"unexpected QMP lifecycle events: {lifecycle!r}")
    if any(e["data"].get("guest") is not True for e in lifecycle):
        raise AssertionError("lifecycle operation did not originate in the guest")


class Qmp:
    def __init__(self, proc):
        self.input = proc.stdin
        self.output = proc.stdout
        self.buffer = bytearray()
        self.events = []
        self.next_id = 1
        if "QMP" not in self.read(5):
            raise AssertionError("missing QMP greeting")
        self.execute("qmp_capabilities")

    def read(self, timeout):
        deadline = time.monotonic() + timeout
        while b"\n" not in self.buffer:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("waiting for QMP data")
            readable, _, _ = select.select([self.output], [], [], remaining)
            if not readable:
                raise TimeoutError("waiting for QMP data")
            block = os.read(self.output.fileno(), 65536)
            if not block:
                raise AssertionError("QMP disconnected")
            self.buffer.extend(block)
        frame, _, tail = self.buffer.partition(b"\n")
        self.buffer = bytearray(tail)
        return json.loads(frame)

    def execute(self, name, arguments=None):
        n = self.next_id
        self.next_id += 1
        cmd = {"execute": name, "id": n}
        if arguments is not None:
            cmd["arguments"] = arguments
        self.input.write(json.dumps(cmd).encode() + b"\n")
        self.input.flush()
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            msg = self.read(max(0.05, deadline - time.monotonic()))
            if "event" in msg:
                self.events.append(msg)
            elif msg.get("id") == n:
                if "return" not in msg:
                    raise AssertionError(f"QMP {name} refused: {msg!r}")
                return msg["return"]
        raise TimeoutError(f"QMP {name} reply")

    def key(self, *keys):
        self.execute("send-key", {"keys": [{"type": "qcode", "data": k} for k in keys],
                                  "hold-time": 150})

    def event(self, name, seconds=25):
        deadline = time.monotonic() + seconds
        while not any(x.get("event") == name for x in self.events):
            x = self.read(max(0.05, deadline - time.monotonic()))
            if "event" in x:
                self.events.append(x)
            if time.monotonic() >= deadline:
                raise TimeoutError(f"QMP last events: {self.events!r}")


def wait_serial(path, marker, count, proc):
    deadline = time.monotonic() + 65
    while time.monotonic() < deadline:
        out = path.read_bytes() if path.exists() else b""
        if out.count(marker) >= count:
            return
        if proc.poll() is not None:
            raise AssertionError(f"QEMU exited early: {proc.returncode}")
        time.sleep(0.1)
    raise TimeoutError(f"waiting for {count} instances of {marker!r}")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(folder, revision):
    receipt = json.loads((folder / "receipt.json").read_text())
    before, after = folder / "before.raw", folder / "after.raw"
    expected = {
        "revision": revision,
        "before": digest(before),
        "after": digest(after),
    }
    if receipt != expected or before.stat().st_size != TOTAL * 512 or after.stat().st_size != TOTAL * 512:
        raise AssertionError("wrong retained media or revision")
    a, b = before.read_bytes(), after.read_bytes()
    verify_guard(a, b)
    if a == b:
        raise AssertionError("durability test did not change the selected volume")
    validate((folder / "serial.log").read_bytes(), json.loads((folder / "qmp.json").read_text()))
    validate_refusal((folder / "unsupported.serial.log").read_bytes(),
                     json.loads((folder / "unsupported.qmp.json").read_text()))
    if (folder / "unsupported.raw").read_bytes() != a:
        raise AssertionError("unsupported-profile power commands changed media")


def validate_refusal(serial, events):
    verify_boot_stack(serial)
    if (serial.count(ACPI) != 1 or serial.count(READY) != 1 or
            serial.count(REFUSED) != 2 or serial.index(READY) > serial.index(REFUSED)):
        raise AssertionError("unsupported profile did not boot and refuse both requests")
    if any(m in serial for m in (AVAILABLE, ARMED, CLEAN, RESTART, OFF)):
        raise AssertionError("unsupported profile armed or executed a transition")
    if any(e.get("event") in TRANSITIONS for e in events):
        raise AssertionError("unsupported profile emitted a lifecycle transition")


def unsupported_control(args, out, disk, raw):
    disk.write_bytes(raw)
    serial = out / "unsupported.serial.log"
    cmd = command(args.qemu, args.iso, args.ovmf, disk, disk, "ata-master")
    cmd.remove("-no-reboot")
    cmd[cmd.index("stdio")] = f"file:{serial}"
    cmd.extend(("-qmp", "stdio", "-cpu", "qemu64,hypervisor=off"))
    with (out / "unsupported.stderr").open("wb") as stderr:
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr) as proc:
            try:
                q = Qmp(proc)
                wait_serial(serial, READY, 1, proc)
                q.execute("query-status")
                q.events.clear()
                q.key("shift", "r")
                wait_serial(serial, REFUSED, 1, proc)
                time.sleep(.2)
                q.key("shift", "s")
                wait_serial(serial, REFUSED, 2, proc)
                if q.execute("query-status").get("running") is not True:
                    raise AssertionError("unsupported profile stopped running")
                validate_refusal(serial.read_bytes(), q.events)
                (out / "unsupported.qmp.json").write_text(json.dumps(q.events, indent=2) + "\n")
            finally:
                if proc.poll() is None:
                    proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)
    (out / "unsupported.raw").write_bytes(disk.read_bytes())


def collect(args):
    out = args.artifact_dir
    raw = args.disk.read_bytes()
    if len(raw) != TOTAL * 512 or not args.disk.is_file():
        raise AssertionError("requires the disposable GPT fixture")
    out.mkdir(parents=True, exist_ok=False)
    before, after = out / "before.raw", out / "after.raw"
    before.write_bytes(raw)
    serial = out / "serial.log"
    with tempfile.TemporaryDirectory(prefix="ios-power-") as temp:
        folder = Path(temp)
        disk = folder / "target.raw"
        disk.write_bytes(raw)
        cmd = command(args.qemu, args.iso, args.ovmf, disk, folder / "unused", "ata-master")
        cmd.remove("-no-reboot")  # Required: a real reset must boot this same VM again.
        cmd[cmd.index("stdio")] = f"file:{serial}"
        cmd.extend(("-qmp", "stdio"))
        with (out / "qemu.stderr").open("wb") as stderr:
            proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr)
            q = None
            try:
                q = Qmp(proc)
                wait_serial(serial, READY, 1, proc)
                wait_serial(serial, AVAILABLE, 1, proc)
                q.execute("query-status")
                q.events.clear()
                q.key("f")
                wait_serial(serial, UPDATED, 1, proc)
                time.sleep(.2)
                q.key("shift", "r")
                q.event("RESET")
                wait_serial(serial, READY, 2, proc)
                time.sleep(.2)
                q.key("shift", "s")
                q.event("SHUTDOWN")
                q.execute("query-status")
                validate(serial.read_bytes(), q.events)
            finally:
                if q is not None:
                    (out / "qmp.json").write_text(json.dumps(q.events, indent=2) + "\n")
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait(timeout=5)
            proc.stdin.close()
            proc.stdout.close()
            after.write_bytes(disk.read_bytes())
        unsupported_control(args, out, disk, raw)
    (out / "receipt.json").write_text(json.dumps({
        "revision": args.revision, "before": digest(before), "after": digest(after)}) + "\n")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--revision", required=True)
    p.add_argument("--artifact-dir", type=lambda s: Path(s).resolve(), required=True)
    p.add_argument("--verify", action="store_true")
    p.add_argument("--qemu", default="qemu-system-x86_64")
    for item in ("iso", "ovmf", "disk"):
        p.add_argument("--" + item, type=lambda s: Path(s).resolve())
    a = p.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}", a.revision):
        p.error("provide the exact tested commit SHA")
    if not a.verify:
        if not all((a.iso, a.ovmf, a.disk)):
            p.error("collection requires ISO, OVMF and disposable disk")
        collect(a)
    verify(a.artifact_dir, a.revision)
    print("G8 QEMU guest RESET, durable fresh readback and guest SHUTDOWN verified")


if __name__ == "__main__":
    main()
