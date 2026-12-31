# IndianOS measurable performance and reliability goals

**Status:** product targets, not existing benchmarks. No evidence currently shows IndianOS faster, safer or more compatible than Windows, macOS or Linux.

## What "more powerful" should mean

Success is determined by measured capability, not a marketing claim:

1. Boot time to interactive desktop (median and p95 on fixed hardware).
2. Idle RAM and CPU utilization after stabilization.
3. App launch latency, memory pressure, scheduling latency and responsiveness.
4. Battery life and suspend/resume success on a qualified hardware matrix.
5. Crash-free sessions and time to recover from fault.
6. Security: exploit mitigations, isolation checks, secure update and rollback.
7. Accessibility: keyboard-only flows, Indian-language input/rendering, screen reader coverage.
8. Compatible applications **verified** against a published, reproducible test matrix.
9. Installer/update failure rate and user recovery pathways.
10. Reproducible builds and performance regressions tracked in CI.

## Platform portability

- Initial architecture: x86-64 (QEMU, UEFI).
- Second architecture: ARM64, subject to a new firmware, MMU, interrupt-controller, driver and graphics port.
- Hardware portability is separate from OS application ABI compatibility.
- Only advertise supported hardware after tests for graphics, input, storage, network, power, updates and recovery.

## Suggested progression

Phase 1: collect kernel boot and serial instrumentation, no desktop claims.
Phase 2: memory and scheduler microbenchmarks in deterministic QEMU configurations.
Phase 3: user-space benchmarks and app launch tests.
Phase 4: desktop frame times, power behavior and accessibility.
Phase 5: controlled side-by-side comparisons on the same hardware, workload and configuration.

Do not publish claimed performance improvements without raw measurements, test setup, variance and reproducible methodology.

## Native desktop startup evidence

The normal-desktop QEMU acceptance harness measures host monotonic time from
QEMU launch to the observed readiness marker and separately reports native
PID4 frame cycles, drawing calls and pixels before the first physical user
input. The retained startup-cost receipt binds the exact pre-input serial
prefix by length and SHA-256; G4 replays the measurements from that prefix
and validates the resolution against the initial PPM screenshot. This does
not turn two emulator boots into a benchmark against other operating systems.
Compare repeated runs only with an identical machine, runner, guest profile,
viewport and workload; present sample counts and distributions separately.

## Native compositor link-size comparison (local host and target)

In the post-alpha native desktop sequence, whole-program fat LTO keeps the
compositor's existing `opt-level=s`, checked arithmetic, abort-on-panic
profile and fixed 128-page image plus stack limit. It applies only to the
native PID4 Make target, not the optional Slint compositor, PID1, PID2, or
PID3. Native release builds on Rust 1.101.0 and 1.96.0 for the same
production UI source reduced the ordinary compositor from 126/128 to
116/128 admitted pages (40 KiB fewer admitted pages), with zero unresolved
imports. Instrumented profiles also retain the same fixed guard; the
highest observed candidate profile was 117/128.

This is a local comparison of the same source and rendering behavior,
not a QEMU or hardware latency measurement. The production native Manager
rendered 378 whole host PPM frames at 640×480 and 1280×800 with identical
SHA-256 digests under opt-s without LTO and opt-s with fat LTO. Both passed
the native text/pixel contract. A paired host-only scanline benchmark used
seven representative scenarios (desktop, focus switch, decimal calculator,
large calculator, grid, app search and live pointer edges) at both sizes:
seven alternating baseline/candidate pairs, 120 frames for each case per
sample. Across the 14 per-case medians, summed host time was 2.09% lower
with LTO; individual medians ranged from -8.24% to +6.03%. These timings
are susceptible to host noise, do not include guest IPC/input/device
costs, and are not a claim of universal speed improvement. Actual QEMU
guest behavior still requires the exact future PR acceptance suite.

Reproduce with the same Rust version and identical source:

```sh
rustc +1.101.0 --edition=2021 -C opt-level=s -C lto=no -C codegen-units=1 \
  -C overflow-checks=yes -C panic=abort tools/native_shell_pixel_contract.rs -o /tmp/native-baseline
rustc +1.101.0 --edition=2021 -C opt-level=s -C lto=fat -C codegen-units=1 \
  -C overflow-checks=yes -C panic=abort tools/native_shell_pixel_contract.rs -o /tmp/native-lto
mkdir -p /tmp/native-baseline-frames /tmp/native-lto-frames
/tmp/native-baseline /tmp/native-baseline-frames
/tmp/native-lto /tmp/native-lto-frames
python3 tools/compare_native_shell_profiles.py --baseline /tmp/native-baseline \
  --candidate /tmp/native-lto --baseline-frames /tmp/native-baseline-frames \
  --candidate-frames /tmp/native-lto-frames --pairs 7 --frames 120 \
  --output /tmp/native-profile-report.json
```

The comparison validates all case names/times, alternates run order, retains
raw samples and SHA-256 identities of both binaries, and rejects differing
or missing host frame files. It does not silently accept missing cases or
use a fastest-single-run number.
