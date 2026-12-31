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
