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

### Native Files image profile (post-alpha local candidate)

Native desktop PID2 retains the existing `opt-level=z` and the fixed
128-page image-plus-stack admission rule. Whole-program LTO and one
code generation unit now apply only to the native desktop worker.
Legacy suites and the opt-in Slint probe are not changed.

The same Files code built with both Rust 1.101 and Rust 1.96 measured
126 pages at the prior profile and 119 pages with LTO (28 KiB less).
The actual Make normal, FPU, G7, lock, scoped writer and two-writer
fixtures passed on both compilers: 119 pages normally, 120 for the
lock and scoped-writer fixtures, no unresolved imports. Both host
compilers passed all 77 Files listing/recovery tests.

Reproduce the host equivalence check by compiling
`tools/native_files_fields_contract.rs` using `rustc --edition=2021
-C opt-level=z`, then again with `-C lto=fat -C codegen-units=1`.
Run each executable to a separate binary receipt and compare them with
`python3 tools/verify_native_files_fields.py baseline.bin candidate.bin`.
The actual 36,180 complete seven-field sets produced 3,744,375
byte-identical bytes, SHA-256
`2e6d6941430f59b74381156a36429af1d829be363f3d7a75603ddd27422e090b`.
The host field generator exercises the same native listing, sort,
overview, bookmark, shortlist and saved-view field renderers. It is not
a framebuffer or physical-input screenshot oracle.

Seven alternating host samples, each eight runs with output discarded
to /dev/null, had median 39.67 ms/run baseline versus 42.77 ms/run
LTO (+7.8%). These timings include process startup and serialization,
not guest latency; the variability and slight median slowdown mean
this is a memory-footprint optimization, not a speedup claim.
Keep the headroom to permit useful Files improvements and independently
measure future rendering optimizations. Full guest QEMU file/recovery
checks remain mandatory on the exact future PR, without relaxing
read-only Files permissions or admission limits.

### Native compositor size-first follow-on (post-alpha, host evidence)

The native PID4 build now tests `opt-level=z` together with its existing
fat LTO and single code-generation unit. The fixed 128-page admission
limit, checked integer behavior, kernel and other service profiles are
unchanged. The native optional Slint input/timer fixtures remain in the
same guarded branch; the separate opt-in Slint About compositor retains
its own Cargo profile.

On the same verified source tree, the ordinary and blocking-lock PID4
builds with Rust 1.96.0 admitted 120 pages each; Rust 1.101.0 admitted
119 each, with no unresolved imports. The comparable `opt-level=s`
builds used 127/128 and 126/127 pages respectively (ordinary/lock).
The new footprint therefore recovers seven to eight 4 KiB pages in
these native configurations without relaxing the guard.

At both 640×480 and 1280×800, both compilers rendered the same 250
scenarios per viewport under `s` and `z`: 500 byte-identical complete
host frames per profile. The native host pixel/glyph oracle passed in
all four profiles. Independently, the existing CI `-O` fixture and
the production size-first host fixture produced identical frame hash
receipts. Exact P6 dimensions and byte counts are verified before
retaining each frame hash.

A paired host-only Rust 1.96.0 comparison, seven alternating pairs with
120 frames per sample across the same 14 viewport/scenario combinations,
measured the aggregate of case medians 12.30% lower with `z`. Individual
case median changes ranged from -20.78% to -0.44%. An independent paired
Rust 1.101.0 run of the same source and scenarios measured
17.25% lower aggregate case median time, with individual
changes from -27.10% to -5.63%. Timings are noisy and
do not include guest IPC, physical input or hardware; they do not establish
a QEMU or production OS speedup. Retain the raw paired JSON, exact
binary identities and 500 frame hashes. Use the existing paired runner,
and the strict verifier for four named frame directories:

```sh
python3 tools/verify_native_shell_frame_profiles.py \
  --profile rust196-s=frames-196-s --profile rust196-z=frames-196-z \
  --profile rust101-s=frames-101-s --profile rust101-z=frames-101-z \
  --expected-per-view 289 --output native-shell-four-profiles.json
```

The measured checkpoint contained 250 scenarios per viewport; the later
field-extraction journey adds eight. The block allocation, comparison, fit
custom-size and whole-limit count journey adds another twenty-two, so
the block checkpoint requires 280 each. Those 560 host frames agree
across baseline -O and the native z/LTO profile on both compilers,
including the complete block and custom-size journeys. Duration
arithmetic adds seven further scenarios per viewport, making the current
strict host contract 287 per viewport before Compare Fit. The latter adds
two frames per viewport (four-preset spare/shortfall and return to Counts),
bringing the strict receipt to 289. It is purely hypothetical arithmetic
over the independently entered forward payload and reverse capacity.
Unsigned values are spare bytes, a minus prefix means shortfall, and
zero is exact fit; missing or overflowing values are explicit, never
treated as zero. The chosen custom block and both input registers are
unchanged. Guest verification must still prove the real keyboard/pointer
path, missing-limit state, and exact return without device access.
After that feature was added, all 16 native compositor configurations
(normal, FPU, lock, two storage-writer variants, G7, Slint input and timer
fixtures on both compilers) still passed at 120/128 or 121/128 pages,
zero unresolved imports. The expanded 516 host frames again match
byte-for-byte on both compilers under baseline -O and native z/LTO.
The exact production-size host profile now runs before the expensive
guest journey and must agree with the existing baseline frame receipt.
A missing, extra, truncated or changed frame fails early. This is
additional host verification, never a replacement for the existing
physical-input QEMU, recovery and selected-volume checks.
