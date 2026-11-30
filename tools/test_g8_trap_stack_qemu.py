#!/usr/bin/env python3
"""Sample real PID1 storage stack headroom during normal desktop saves.

Observe the production guest through a private local QEMU debugger. No guest
register, memory, code, stack or disk data is injected by the debugger. These
are bounded samples at ATA entry points, not a worst-case overflow proof.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile

from test_normal_desktop_qemu import (
    GuestDebugger, NAMED_COMMIT, READY, STOPPED, TOTAL, acknowledged_key, close,
    exact_terminal_line, spawn, stack_guard_records, type_named_command,
    unique_symbol, verify_boot_stack, verify_debug_stack_guards, verify_guard,
    verify_runtime,
)

VALUES = ("amber", "cedar", "olive")
ATA_SYMBOL = "<indianos_kernel_core::ata_pio::AtaPio as indianos_kernel_core::block::BlockDevice>::"
MIN_RESERVE = 16 * 1024


def stack_sample(pid, cs, rsp, begin, top):
    if pid != 1 or cs & 3:
        raise AssertionError("ATA path did not execute as PID1's kernel service")
    if not begin <= rsp < top or (top - rsp) % 8:
        raise AssertionError("observed RSP is not in PID1's owned trap stack")
    used, reserve = top - rsp, rsp - begin
    if used < 8 * 1024 or reserve < MIN_RESERVE:
        raise AssertionError(f"ATA sample not under meaningful bounded stack pressure: {used=} {reserve=}")
    return {"pid": pid, "cpl": cs & 3, "used": used, "reserve": reserve, "capacity": top - begin}


def capture_save(session, debug, targets, active_pid, guards, first):
    _, begin, top = guards[1]
    if not first:
        # Interrupt the debugger's continue command, not the guest program.
        # Keep a single GDB connection for the entire workload.
        debug.sock.sendall(b"\x03")
        if not debug.response().startswith(("T", "S")):
            raise AssertionError("guest did not pause between stack samples")
    pending = dict(targets)
    for rip in pending:
        if debug.command(f"Z1,{rip:x},1") != "OK":
            raise AssertionError("QEMU refused hardware execution breakpoint")
    result = {}
    for step in range(len(targets)):
        debug.send("c")
        if step == 0:
            status = session.hmp("info status")
            if "running" not in status:
                session.hmp("cont")
            session.hmp("sendkey ret 80")
        if not debug.response().startswith(("T", "S")):
            raise AssertionError("expected stopped kernel storage path")
        rip = debug.register(16)
        if rip not in pending:
            raise AssertionError("unexpected stopped kernel path")
        label = pending.pop(rip)
        pid = int.from_bytes(debug.memory(active_pid, 4), "little")
        result[label] = stack_sample(pid, debug.register(18), debug.register(7), begin, top)
        verify_debug_stack_guards(debug, guards, [], "PID1 ATA")
        if debug.command(f"z1,{rip:x},1") != "OK":
            raise AssertionError("ATA breakpoint was not removed")
    debug.send("c")
    return result

def readback(session, expected):
    type_named_command(session, "cat readme")
    sent = acknowledged_key(session, "ret")
    marker = "IndianOS user: R051 Terminal readback: " + expected
    session.until(marker, 20, since=sent)
    session.drain_serial(0.1)
    exact_terminal_line(bytes(session.output), sent, marker)


def enter_terminal(session):
    session.until(READY, 45)
    verify_boot_stack(bytes(session.output))
    acknowledged_key(session, "2", "R031.1 user switched to Terminal app")
    acknowledged_key(session, "ret")


def collect(args):
    if args.disk.stat().st_size != TOTAL * 512:
        raise AssertionError("use a disposable selected GPT fixture")
    args.artifact_dir.mkdir(parents=True, exist_ok=False)
    symbols = subprocess.run([args.nm, "-S", "-n", "-C", str(args.kernel)], check=True,
                             capture_output=True, timeout=15).stdout.decode("ascii")
    guards = stack_guard_records(symbols)
    targets = {unique_symbol(args.nm, args.kernel, (ATA_SYMBOL + f"{kind}_sector",)): kind
               for kind in ("read", "write")}
    active = unique_symbol(args.nm, args.kernel, (" b ", "user_runtime::ACTIVE_PID"))
    result = {"revision": args.revision, "rounds": []}
    original = args.disk.read_bytes()
    with tempfile.TemporaryDirectory(prefix="g8-trap-stack-") as scratch:
        disk = Path(scratch) / "selected.raw"
        disk.write_bytes(original)
        for phase in ("load", "cold"):
            process, sock, session = spawn(args.qemu, args.iso, args.ovmf, disk, args.artifact_dir,
                                           phase, debugger=(phase == "load"), no_network=True)
            try:
                enter_terminal(session)
                if phase == "load":
                    debug = None
                    try:
                        for index, value in enumerate(VALUES):
                            type_named_command(session, "put readme=" + value)
                            sent = len(session.output)
                            if debug is None:
                                session.hmp("stop")
                                debug = GuestDebugger(session.debugger_path)
                                if not debug.command("?").startswith(("T", "S")):
                                    raise AssertionError("guest was not stopped for observation")
                                debug.command("qSupported:xmlRegisters=i386")
                                if not debug.command("qXfer:features:read:target.xml:0,fff").startswith(("l", "m")):
                                    raise AssertionError("QEMU lacks x86-64 target description")
                            samples = capture_save(session, debug, targets, active, guards, index == 0)
                            session.until(NAMED_COMMIT, 20, since=sent)
                            readback(session, value)
                            result["rounds"].append({"value": value, "samples": samples})
                        debug.sock.sendall(b"\x03")
                        if not debug.response().startswith(("T", "S")) or debug.command("D") != "OK":
                            raise AssertionError("could not detach read-only debugger")
                    finally:
                        if debug is not None:
                            debug.close()
                else:
                    readback(session, VALUES[-1])
                acknowledged_key(session, "tab")
                stop = len(session.output)
                session.hmp("sendkey q 80")
                session.until(STOPPED, 30, since=stop)
                verify_runtime(bytes(session.output), stop)
                result[phase + "_stop"] = stop
            finally:
                close(process, sock, session, args.artifact_dir / (phase + ".serial.log"))
            media = disk.read_bytes()
            verify_guard(original, media)
            if phase == "load":
                if original == media:
                    raise AssertionError("live stack samples did not accompany persistent writes")
                committed = media
            elif media != committed:
                raise AssertionError("cold readback unexpectedly changed the selected media")
    (args.artifact_dir / "samples.json").write_text(json.dumps(result, indent=2) + "\n")


def verify(folder, revision):
    result = json.loads((folder / "samples.json").read_text())
    if result["revision"] != revision or [x["value"] for x in result["rounds"]] != list(VALUES):
        raise AssertionError("missing exact-revision stack workload rounds")
    for round_ in result["rounds"]:
        samples = round_["samples"]
        if set(samples) != {"read", "write"}:
            raise AssertionError("missing distinct ATA samples")
        for x in samples.values():
            if any(type(v) is not int for v in x.values()) or x != stack_sample(
                    x["pid"], x["cpl"], x["reserve"], 0, x["capacity"]):
                raise AssertionError("inconsistent saved stack sample")
    for phase in ("load", "cold"):
        log = (folder / (phase + ".serial.log")).read_bytes()
        verify_boot_stack(log)
        verify_runtime(log, result[phase + "_stop"])
        expected = VALUES if phase == "load" else VALUES[-1:]
        prefix = b"IndianOS user: R051 Terminal readback: "
        actual = [line[len(prefix):] for line in log.splitlines() if line.startswith(prefix)]
        commits = log.splitlines().count(b"IndianOS user: " + NAMED_COMMIT.encode())
        if commits != (len(VALUES) if phase == "load" else 0):
            raise AssertionError("unexpected count of actual storage publications")
        if actual != [x.encode() for x in expected]:
            raise AssertionError(f"wrong exact {phase} Terminal readback transcript: {actual}")
    reserve = min(x["reserve"] for r in result["rounds"] for x in r["samples"].values())
    print(f"G8 sampled PID1 trap stack: six ATA observations, minimum {reserve} bytes remaining, "
          "three committed saves and exact cold readback PASS")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifact-dir", type=lambda x: Path(x).resolve(), required=True)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--nm", default="nm")
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    for n in ("disk", "ovmf", "iso", "kernel"):
        parser.add_argument("--" + n, type=lambda x: Path(x).resolve())
    args = parser.parse_args()
    if not re.fullmatch(r"[a-f0-9]{40}", args.revision):
        parser.error("require an exact source revision")
    if not args.verify:
        if not all((args.disk, args.ovmf, args.iso, args.kernel)):
            parser.error("collection requires --disk, --ovmf, --iso and --kernel")
        collect(args)
    verify(args.artifact_dir, args.revision)


if __name__ == "__main__":
    main()
