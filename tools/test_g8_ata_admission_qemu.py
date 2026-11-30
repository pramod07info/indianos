#!/usr/bin/env python3
"""Real primary IDE admission with private disposable, byte-checked GPT media."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import selectors
import subprocess
import tempfile
import time

from test_normal_desktop_qemu import FORBIDDEN, READY, RECOVERY, TOTAL, verify_boot_stack

ATA = b"IndianOS selected ATA: primary master IDENTIFY accepted"
ATAPI = b"IndianOS selected ATA: primary master rejected: ATAPI signature"
ABSENT = b"IndianOS selected ATA: primary master rejected: no response"
IDENTIFY_UNAVAILABLE = b"IndianOS selected ATA: primary master rejected: IDENTIFY data unavailable"
# With an ATA slave attached, implementation/version-dependent controller
# status may be visible while no device answers the selected-master command.
NO_MASTER = (ABSENT, IDENTIFY_UNAVAILABLE)
PROBE_PREFIX = b"IndianOS selected ATA: "
STORAGE = b"IndianOS normal desktop: selected storage admitted"
READ_ONLY = b"IndianOS recovery: read-only serial console ready"
READBACK = b"IndianOS user: R031.9 Files displayed HELLO INDIANOS from persistent volume"
SERVICES = b"starting four ring3 services"
CASES = (("ata-master", ATA), ("atapi-master", ATAPI),
         ("no-master", NO_MASTER), ("ata-cold-restart", ATA))


def verify_serial(output, outcome):
    lines = output.replace(b"\r", b"").split(b"\n")[:-1]
    verify_boot_stack(output)
    choices = outcome if isinstance(outcome, tuple) else (outcome,)
    decisions = [line for line in lines if PROBE_PREFIX in line]
    if len(decisions) != 1 or decisions[0] not in choices or b"IndianOS: FATAL" in output:
        raise AssertionError("missing one exact native ATA probe decision")
    if outcome == ATA:
        expected = (decisions[0], STORAGE, READBACK, READY.encode())
        forbidden = (RECOVERY.encode(), READ_ONLY)
    elif outcome in (ATAPI, NO_MASTER):
        expected = (decisions[0], RECOVERY.encode(), READ_ONLY)
        forbidden = (STORAGE, SERVICES, READY.encode(), READBACK, *FORBIDDEN)
    else:
        raise ValueError("unknown ATA probe decision")
    if any(lines.count(marker) != 1 for marker in expected):
        raise AssertionError("missing exact admission/recovery marker")
    positions = [lines.index(marker) for marker in expected]
    if positions != sorted(positions) or any(marker in output for marker in forbidden):
        raise AssertionError("admission/recovery transitions are unordered or contradictory")


def command(qemu, iso, ovmf, disk, optical, case):
    # The installer ISO is the only boot device. Independently put an ATA
    # disk with the exact selected GPT identity on the primary slave during
    # both negative boots. A fallback scan would otherwise boot normally.
    run = [qemu, "-machine", "pc", "-m", "256M", "-smp", "1", "-nic", "none",
           "-display", "none", "-vga", "std", "-serial", "stdio", "-monitor", "none",
           "-no-reboot", "-no-shutdown", "-boot", "strict=on",
           "-drive", f"if=pflash,format=raw,readonly=on,file={ovmf}",
           "-drive", f"if=none,id=boot,media=cdrom,format=raw,readonly=on,file={iso}",
           "-device", "ide-cd,drive=boot,bus=ide.1,unit=0,bootindex=0",
           "-drive", f"if=none,id=selected,format=raw,file={disk}"]
    if case == "atapi-master":
        run.extend(("-drive", f"if=none,id=optical,media=cdrom,format=raw,readonly=on,file={optical}",
                    "-device", "ide-cd,drive=optical,bus=ide.0,unit=0"))
    unit = 0 if case in ("ata-master", "ata-cold-restart") else 1
    run.extend(("-device", f"ide-hd,drive=selected,bus=ide.0,unit={unit}"))
    return run


def capture_serial(run, log, end_marker):
    """Retain an actual QEMU boot's bounded serial evidence without a monitor."""
    output = bytearray()
    proc = subprocess.Popen(run, stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, bufsize=0)
    try:
        with selectors.DefaultSelector() as poll:
            poll.register(proc.stdout, selectors.EVENT_READ)
            deadline = time.monotonic() + 55
            seen = None
            while time.monotonic() < deadline:
                if poll.select(0.1):
                    data = os.read(proc.stdout.fileno(), 65536)
                    if not data:
                        break
                    output.extend(data)
                if end_marker + b"\n" in output.replace(b"\r", b""):
                    if seen is None:
                        seen = time.monotonic()
                    if time.monotonic() - seen >= 0.5:
                        break
    finally:
        if proc.poll() is None:
            proc.terminate()
        try:
            tail, _ = proc.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            tail, _ = proc.communicate(timeout=5)
        output.extend(tail)
        log.write_bytes(output)
    return bytes(output)


def boot(run, log, outcome):
    outcome_marker = READY.encode() if outcome == ATA else READ_ONLY
    verify_serial(capture_serial(run, log, outcome_marker), outcome)


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def verify_retained(folder):
    manifest = json.loads((folder / "media.json").read_text())
    golden = (folder / "original.raw").read_bytes()
    if len(golden) != TOTAL * 512:
        raise AssertionError("wrong disposable media geometry")
    expected = {"golden": digest(golden)}
    for case, outcome in CASES:
        verify_serial((folder / (case + ".serial.log")).read_bytes(), outcome)
        image = (folder / (case + ".raw")).read_bytes()
        if image != golden:
            raise AssertionError("admission or cold control changed the selected media")
        expected[case] = digest(image)
    if manifest != expected:
        raise AssertionError("retained media differs from receipt")


def collect(args):
    if not args.disk.is_file() or args.disk.stat().st_size != TOTAL * 512:
        raise AssertionError("use the regular golden disposable GPT fixture")
    source = args.disk.read_bytes()
    folder = args.artifact_dir
    folder.mkdir(parents=True, exist_ok=False)
    (folder / "original.raw").write_bytes(source)
    manifest = {"golden": digest(source)}
    with tempfile.TemporaryDirectory(prefix="g8-ata-") as work:
        disk = Path(work) / "selected.raw"
        disk.write_bytes(source)
        optical = Path(work) / "nonbootable-cd.iso"
        cd_image = bytes(32 * 2048)
        optical.write_bytes(cd_image)
        for case, outcome in CASES:
            boot(command(args.qemu, args.iso, args.ovmf, disk, optical, case),
                 folder / (case + ".serial.log"), outcome)
            image = disk.read_bytes()
            (folder / (case + ".raw")).write_bytes(image)
            if image != source or optical.read_bytes() != cd_image:
                raise AssertionError("device admission changed disposable media")
            manifest[case] = digest(image)
    (folder / "media.json").write_text(json.dumps(manifest, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    path = lambda value: Path(value).resolve()
    parser.add_argument("--artifact-dir", type=path, required=True)
    for name in ("iso", "ovmf", "disk"):
        parser.add_argument("--" + name, type=path)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    if not args.verify:
        if not (args.iso and args.ovmf and args.disk):
            parser.error("--iso, --disk and --ovmf are required for collection")
        collect(args)
    verify_retained(args.artifact_dir)
    print("G8 QEMU native ATA: primary admitted, ATAPI and missing master rejected without fallback, "
          "read-only recovery and unchanged selected-media cold restart PASS")


if __name__ == "__main__":
    main()
