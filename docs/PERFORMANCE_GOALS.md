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
  --expected-per-view 342 --output native-shell-four-profiles.json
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
bringing that checkpoint to 289 per viewport. Work-area Usage and return add
two further frames, and the Arrange/return journey then adds two more, requiring 293 per viewport. Block Fit is purely hypothetical arithmetic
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

### Native Notes: exact streamed document pages

The private 40/256-byte multiline editor previously materialized up to
257 row records for common caret, pointer and selection operations. The
native path now scans bounded rows and retains only the visible two rows
and exact page total. Navigation preserves the original cursor semantics:
a hard LF at cell 20 is distinct from a soft wrap, the final empty row is
retained, and a selected real LF highlights its blank cell. Invalid rows
and columns fail before offset arithmetic. Existing Save/Verify/Copy
confirmation and text/storage authority are unchanged.

The isolated host benchmark runs real selection, pointer placement,
vertical movement, preview, page navigation and cancel on dense LF,
wide text and mixed 256-byte drafts, with identical complete-field and
selection-mask checksums. Seven alternating pairs using the same source
and `-C opt-level=z -C lto=fat -C codegen-units=1` measured:

| Input | Rust 1.96 median before / after | Rust 1.101 median before / after |
| --- | ---: | ---: |
| Dense LF | 64,178 / 27,988 µs | 64,461 / 24,273 µs |
| Wide text | 51,655 / 12,207 µs | 52,086 / 10,313 µs |
| Mixed line breaks | 30,541 / 12,037 µs | 31,156 / 10,495 µs |

These are 2.29–5.05× scoped host interaction speedups, not physical
device, QEMU or OS-wide timing. The native PID3 image must still obey its
unchanged 128-page image-and-stack limit. No page allowance is increased.
The previous 2,728-field-set navigation receipt is retained byte-for-byte.
The additional 954 exact page/selection records (55,518 bytes, SHA-256
`d97b3a440a4b8cd7227d2c7cafcf33572b39211b6ce6383bb4e3afe8be1f8389`)
retain legitimate empty rows, the document-face flags and every
selection mask in both host profiles. CI verifies complete records and
exact equality before the pre-existing physical-input QEMU journey.
These host receipts are not a replacement for guest acceptance.

### QEMU harness: fresh captures and bounded idle polling

A screendump now has to create a fresh sibling file. The harness validates
the complete P6 payload and only then replaces the scenario capture, so a
missing or malformed dump cannot be satisfied by an earlier screenshot.
The prior frame and malformed pending sample remain available on failure.

The serial drain preserves the full requested settle interval, the
append-only serial transcript, split fatal-marker checks and output cap.
Each selector timeout is bounded by the remaining time instead of
overshooting by an additional full poll. An idle-pipe host benchmark
(`tools/benchmark_serial_drain.py --duration 0.1 --repeats 5`, seven
alternating baseline/candidate pairs) measured median 160.39 ms before
and 100.39 ms after, with every sample at least the requested 100 ms.
This is a host-idle polling result, not a measured QEMU runtime reduction.
The physical guest path retains fresh per-event acknowledgments, explicit
settle times and the complete screenshot and storage checks.

### Native command search: compact ranks and exact stable order

The native command palette retains catalog IDs instead of copies of each
command. The catalog is unchanged. Scoring is performed once per eligible
entry per search; stable score ordering, case-insensitive alphabetical
ordering, category and alias policy, match reasons and page coverage are
preserved. Slint's opt-in path remains separate.

The isolated seven-pair host benchmark uses the same checked query and
route sequence before and after, with production-style z/fat-LTO. The
palette value changed from 1,936 to 232 bytes (87.99% smaller). Median
microseconds from the real host ranking loop were:

| Query | Rust 1.96 before / after | Rust 1.101 before / after |
| --- | ---: | ---: |
| Broad | 91,364 / 37,806 | 88,024 / 33,006 |
| Alias | 174,951 / 59,182 | 175,400 / 54,548 |
| Missing | 164,433 / 55,937 | 151,519 / 57,508 |
| App | 81,395 / 26,705 | 78,060 / 25,744 |

This is a 2.42–3.22× scoped host improvement, not a guest or overall OS
speed claim. The exact independent rank receipt covers 810 query/rule
states, including overflow, empty rankings and page boundaries. Its
237,042 bytes matched the original catalog policy across the two
compilers and baseline/size-optimized profiles, SHA-256
`dcde7ca19883270191c78d6c7441fe587b4c0bb03eec0114e4072efa40ce1cd1`.
The verifier rejects missing/extra page records and wrong route IDs.
The CI contract retains physical-input QEMU and exact rendered states.

### Native released pointer motion, client glyph rows and Files ranking

The native PID4 fast path handles a released pointer in ordinary desktop,
search and settings views after validating the proposed frame. Button
edges, drag capture, input-loss quarantine and the hover-aware window
switcher retain the complete transaction. The same placement/visibility
observers run, and the exact guided-practice MOVE flag is retained.
The user-facing policy and pixel contract are unchanged.

The real retained PID2/PID3 rasterizer now uses compile-time row tables
generated directly from the existing shell and case-sensitive document
glyph definitions. All 256 input byte values and seven rows match both
original faces, including unsupported-byte fallback. No glyph was
redesigned. The desktop worker and Terminal retain fixed canvas extents,
guard pages, admitted command authority and page limits.

Files ranks local, ephemeral snapshot indices only and resolves the
visible rows or selected identity as needed. Membership-only operations
do not sort. The full record ranking is retained for independent host
comparison; refresh never retains temporary IDs, and the broker remains
read-only.

Seven alternating baseline/candidate pairs measured real host
interactions with the same checksums. Each row is a scoped benchmark,
not a physical guest latency, kernel performance or competitor claim.

| Host workload | Rust 1.96 median before / after | Rust 1.101 median before / after |
| --- | ---: | ---: |
| 640×480 desktop released motion | 77,454 / 27,720 µs | 77,768 / 29,514 µs |
| 640×480 search modal released motion | 83,514 / 30,135 µs | 77,379 / 30,742 µs |
| 1280×800 desktop released motion | 80,941 / 27,270 µs | 77,357 / 30,447 µs |
| 1280×800 search modal released motion | 81,570 / 27,326 µs | 73,365 / 28,057 µs |
| Retained legacy glyphs | 52,414 / 47,256 µs | 56,063 / 53,736 µs |
| Retained document glyphs | 57,924 / 52,913 µs | 54,508 / 51,297 µs |
| Retained selection glyphs | 61,275 / 50,772 µs | 57,460 / 56,409 µs |
| Natural Files view/navigation | 127,223 / 78,403 µs | 129,626 / 87,669 µs |
| Case-folded Files view/navigation | 75,128 / 49,470 µs | 75,320 / 55,567 µs |
| Extension Files view/navigation | 110,349 / 60,280 µs | 101,171 / 66,467 µs |

The released-pointer portion measured 2.52–2.99×; the complete
Files navigation/overview/impact workload measured 1.36–1.83×.
The glyph results are 1.02–1.21×. No guest timing inference follows.
The fixed native page guard still admits all 30 tested compiler/profile
combinations (16 PID4, 10 PID3, four PID2), with zero unresolved imports.

### Compact native launcher geometry

The native choice tables store compile-time geometry as four signed 16-bit
fields instead of four 32-bit fields. Both pointer routing and scanline
rendering expand these fields to signed 32-bit coordinates before any
dynamic geometry arithmetic. The actions, labels, order and half-open
hit targets are unchanged.

On the exact Rust 1.96 lock-fixture native compositor build this reduced
read-only data from 167,076 to 154,884 bytes (-12,192); text grew from
281,247 to 281,711 bytes (+464). The actual ELF guard fell from 128/128 to
125/128 pages (three recovered 4 KiB pages, zero unresolved imports).
The 670 exact host frame digests are identical to the pre-change tree
under Rust 1.96 and 1.101 with baseline and size-first LTO profiles.
This is a native static footprint measurement, not a guest speed claim.
