#!/usr/bin/env python3
"""Exercise real native startup faults and cold storage recovery in QEMU."""
import argparse
import json
from pathlib import Path
import re
import tempfile

from test_g8_ata_admission_qemu import (
    ATA, READ_ONLY, STORAGE, capture_serial, command, digest, verify_serial,
)
from test_normal_desktop_qemu import (
    DESKTOP_SERVICE_PIDS, DURABLE_SHUTDOWN, FAILED_SESSION, FORBIDDEN, READY,
    RESTARTING_SESSION, RESTART_EXHAUSTED, STOPPED, TOTAL, bad_service_images,
    verify_boot_stack,
)

ROLES = ("init", "files", "terminal")
START = b"IndianOS normal desktop: starting four ring3 services"
INVALID_OPCODE = b"IndianOS: isolated ring-3 invalid opcode"
FAULT_PREFIX = b"IndianOS: fault vector="
FAULT_VECTOR = FAULT_PREFIX + b"0x0000000000000006"
EXIT_STATUS = b"IndianOS: R031 scheduler process exit=0x0000000000000106"
FAILED = b"IndianOS normal desktop: service exited before durable shutdown"
VERIFIED = b"IndianOS normal desktop: retired session verified restart-safe"


def verify_fault(output, role):
    pid = DESKTOP_SERVICE_PIDS[role]
    fault = f"IndianOS: PID {pid} FAULTED".encode()
    reap = f"IndianOS: PID {pid} REAPED".encode()
    lines = output.replace(b"\r", b"").split(b"\n")[:-1]
    verify_boot_stack(output)
    each = (START, FAULT_VECTOR, INVALID_OPCODE, EXIT_STATUS, fault, reap, FAILED, VERIFIED)
    expected = (ATA, STORAGE, *each, RESTARTING_SESSION.encode(), *each,
                RESTART_EXHAUSTED.encode(), FAILED_SESSION.encode(), READ_ONLY)
    observed = []
    for line in lines:
        if any(marker in line for marker in expected):
            observed.append(line)
    if tuple(observed) != expected:
        raise AssertionError(f"{role} fault lacks exact bounded native lifecycle")
    vectors = [line for line in lines if FAULT_PREFIX in line]
    faults = [line for line in lines if b" FAULTED" in line]
    if vectors != [FAULT_VECTOR, FAULT_VECTOR] or faults != [fault, fault]:
        raise AssertionError("unexpected vector or another desktop service faulted")
    forbidden = (READY.encode(), DURABLE_SHUTDOWN.encode(), STOPPED.encode(), b"FATAL",
                 b"G4 compositor-only replacement prepared", *FORBIDDEN)
    if any(marker in output for marker in forbidden):
        raise AssertionError(f"faulted {role} reached readiness, shutdown, or unsafe fallback")


def verify_retained(folder, revision):
    if not re.fullmatch(r"[a-f0-9]{40}", revision):
        raise ValueError("an exact source revision is required")
    original = (folder / "original.raw").read_bytes()
    if len(original) != TOTAL * 512:
        raise AssertionError("wrong selected GPT fixture size")
    receipt = {"revision": revision, "original": digest(original), "cases": {}}
    for role in ROLES:
        summary = {}
        for phase in ("fault", "cold"):
            prefix = folder / f"{role}-{phase}"
            output = prefix.with_suffix(".serial.log").read_bytes()
            if phase == "fault":
                verify_fault(output, role)
            else:
                verify_serial(output, ATA)
            raw = prefix.with_suffix(".raw").read_bytes()
            if raw != original:
                raise AssertionError(f"{role} {phase} changed the selected GPT or its data")
            summary[phase] = digest(raw)
        receipt["cases"][role] = summary
    if json.loads((folder / "receipt.json").read_text()) != receipt:
        raise AssertionError("service recovery receipt mismatch")


def collect(args):
    if not args.disk.is_file() or args.disk.stat().st_size != TOTAL * 512:
        raise AssertionError("use a regular golden disposable GPT fixture")
    folder = args.artifact_dir
    folder.mkdir(parents=True, exist_ok=False)
    original = args.disk.read_bytes()
    (folder / "original.raw").write_bytes(original)
    receipt = {"revision": args.revision, "original": digest(original), "cases": {}}
    with tempfile.TemporaryDirectory(prefix="g8-service-recovery-") as temporary:
        scratch = Path(temporary)
        disk = scratch / "selected.raw"
        fixtures = bad_service_images(args.iso, scratch, args.xorriso, startup_client_faults=True)
        for expected_role, (name, iso, _) in zip(ROLES, fixtures, strict=True):
            if name != f"crashed-{expected_role}":
                raise AssertionError("unexpected benign service-fault fixture")
            disk.write_bytes(original)
            summary = {}
            for phase, image in (("fault", iso), ("cold", args.iso)):
                prefix = folder / f"{expected_role}-{phase}"
                run = command(args.qemu, image, args.ovmf, disk, None, "ata-master")
                terminal = READ_ONLY if phase == "fault" else READY.encode()
                output = capture_serial(run, prefix.with_suffix(".serial.log"), terminal)
                raw = disk.read_bytes()
                prefix.with_suffix(".raw").write_bytes(raw)
                if raw != original:
                    raise AssertionError(f"{expected_role} {phase} unexpectedly modified the media")
                if phase == "fault":
                    verify_fault(output, expected_role)
                else:
                    verify_serial(output, ATA)
                summary[phase] = digest(raw)
            receipt["cases"][expected_role] = summary
    (folder / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    path = lambda value: Path(value).resolve()
    parser.add_argument("--artifact-dir", type=path, required=True)
    parser.add_argument("--revision", required=True)
    for name in ("iso", "ovmf", "disk"):
        parser.add_argument("--" + name, type=path)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--xorriso", default="xorriso")
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    if not re.fullmatch(r"[a-f0-9]{40}", args.revision):
        parser.error("--revision must be an exact checkout SHA")
    if not args.verify:
        if not (args.iso and args.ovmf and args.disk):
            parser.error("--iso, --disk and --ovmf are required for collection")
        collect(args)
    verify_retained(args.artifact_dir, args.revision)
    print("G8 native startup faults: PID1/PID2/PID3 independently bounded, read-only recovery, "
          "and exact unchanged same-GPT stock cold readback PASS")


if __name__ == "__main__":
    main()
