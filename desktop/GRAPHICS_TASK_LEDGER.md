# IndianOS graphics implementation and evidence ledger

Companion to the [Ring 3 graphics architecture](GRAPHICS_ARCHITECTURE.md). This is the scoped graphics evidence ledger, not the M1 kernel registry or a percentage of the overall UI. The initial task IDs and acceptance criteria are retained. The dated baseline audit below records row-level observations, including partial work and the remaining production blockers. An observed row does not waive its prerequisites or accept a whole gate. Figma design can proceed independently; do not promote shipping surfaces until A1–A3 pass.

For future reviews, keep task IDs stable. Use **Planned**, **In progress**, **Blocked**, **Verified**, or **Deferred**. On an update, record the owner, dated status, blocker or next action, exact commit/run and direct evidence links for that row. A mockup or host build does not satisfy a target/QEMU criterion. A merge does not itself qualify a row. Log scope changes rather than silently changing acceptance criteria.

| ID | Gate | Task | Depends on | Evidence required to verify | Status |
|---|---|---|---|---|---|
| A01 | A0 | Pin baseline and inventory graphical boot roles | None | Exact main SHA and verified PID1–PID4 source locations | Verified |
| A02 | A0 | Map current input, presentation and recovery boundaries | A01 | Call graph; list who owns focus, upload and framebuffer | Verified |
| A03 | A0 | Document existing canvas budget and ownership constraints | A01 | IPX1 limits, PID/window mapping and proof-slot decision | Verified |
| A04 | A0 | Record unresolved design decisions and rollback boundary | A02, A03 | Decision log distinguishes a lab slot from production app ABI | Verified |
| B01 | A1 | Reproduce current freestanding build unchanged | A01 | Pinned compiler, target, command, ELF and clean baseline CI | In progress |
| B02 | A1 | Pin a Slint candidate and audit target feature closure | B01 | Lockfile and dependency tree; excluded default host backends identified | Verified |
| B03 | A1 | Review dependency, font and asset licenses | B02 | License inventory and release-use decisions recorded | Blocked |
| B04 | A1 | Compile a minimal .slint component on the host build path | B02 | Reproducible generated Rust and offline/reproducibility instructions | Verified |
| B05 | A1 | Link the experimental client for the native target | B04 | ELF headers, layout, target symbols and unresolved-import check | Verified |
| B06 | A1 | Validate the target allocator and memory limits | B05 | Measured high-water mark and controlled out-of-memory exit | In progress |
| B07 | A1 | Validate time, panic, CPU feature and context assumptions | B05 | Verified monotonic source, panic path and justified SIMD/FPU use or disablement | In progress |
| B08 | A1 | Boot the selected experiment in the correct Ring 3 slot | A03, B03, B06, B07 | Exact QEMU boot receipt; unchanged PID4 and authority inventory | In progress |
| C01 | A2 | Implement the minimal native Slint platform/window adapter | B08 | One bounded client window; bridge tests for initialization and redraw | Verified |
| C02 | A2 | Wire the existing event loop to redraws and timers | C01 | Timers advance from real ticks and idle route waits/yields | Verified |
| C03 | A2 | Render the deterministic panel and button in software | C01 | Target render test confirms expected states using embedded assets | Verified |
| C04 | A2 | Convert client pixels to the verified native canvas format | C03 | Exact channel/opacity/stride tests and an endianness test | Verified |
| C05 | A2 | Publish the first frame through the existing PID4 pipeline | C04 | Frame receipt and live QEMU screenshot; no second compositor | Verified |
| C06 | A2 | Map the broker's authorized keyboard events | C02, C05 | Tab/focus and one keyboard activation verified in QEMU | Verified |
| C07 | A2 | Map focused pointer events and client-local coordinates | C02, C05 | One physical click changes the same visible component state | Verified |
| C08 | A2 | Preserve receipt and exact-head reproducibility | C06, C07 | Build command, run IDs, serial, raw frames and deterministic assertions indexed | Verified |
| D01 | A3 | Verify unrelated clients receive no leaked input | C08 | Background Terminal draft and app focus unchanged | In progress |
| D02 | A3 | Cancel incomplete gestures on focus and input loss | C08 | No duplicate activation or stale pressed state after recovery | In progress |
| D03 | A3 | Check rejected updates preserve the last accepted frame | C05 | Existing invalid-request rules retained; rejected publication leaves exact prior pixels | In progress |
| D04 | A3 | Verify client exit or restart preserves desktop health | C08 | Normal shell stays usable; no stale surface or focus | In progress |
| D05 | A3 | Measure software drawing and upload budgets | C08 | Record CPU frame/update costs, memory and input latency on pinned QEMU | In progress |
| D06 | A3 | Evaluate clipping and partial damage after full redraw proof | D03, D05 | Proof of bounded updates or explicit decision to keep full redraw | In progress |
| D07 | A3 | Prove opt-out and ordinary desktop regressions | D01, D02, D03, D04 | Normal Files/Terminal boot, input and shutdown pass without Slint | Verified |
| D08 | A3 | Qualify the checked PR and exact merged revision | D05, D06, D07 | CI receipts and artifacts for the distinct PR and main SHAs | In progress |
| E01 | A4 | Define Home Canvas UI tokens and component states in Figma | A04 | Editable design includes contrast, hover, focus, pressed and disabled states | Planned |
| E02 | A4 | Export versioned tokens and reviewed assets into the repo | E01, B03 | Schema, asset hashes, provenance and generated/native value parity | In progress |
| E03 | A4 | Select a single Home Canvas pilot surface and fallback | D08, E02 | Decision compares migration value, support limits and rollback | In progress |
| E04 | A4 | Implement the pilot using existing desktop integration | E03 | Interactive route using real state; keyboard and pointer parity | In progress |
| E05 | A4 | Verify viewport, focus order and visual accessibility | E04 | Minimum viewport examples, keyboard walkthrough and contrast checks | Verified |
| E06 | A4 | Ship the pilot with measurable opt-in/promotion criteria | E05 | Exact-main evidence, owner and rollback test; default remains explicit | In progress |
| E07 | A4 | Define Orbit reuse and Ops Plane headless boundary | E03 | Shared interface inventory and dependency isolation check | In progress |
| F01 | A5 | Benchmark tiny-skia for a defined vector drawing gap | D05 | Pinned no-std/alloc feasibility, visual parity and comparative measurements | In progress |
| F02 | A5 | Decide whether to retain, integrate or defer tiny-skia | F01 | Evidence-backed decision; no duplicate always-on renderer | Deferred |
| F03 | A5 | Design the future GPU backend and submission interface | D08 | Separate architecture, target hardware list, resource/lifecycle boundaries | Planned |
| F04 | A5 | Prototype WGSL validation and software fallback behavior | F03 | Pinned toolchain, deterministic fixtures, CPU fallback kept functional | Planned |
| F05 | A5 | Qualify GPU output on supported physical hardware | F04 | Device/driver-specific display and recovery evidence; QEMU alone insufficient | Blocked |
| R01 | Audit | Perform later evidence audit with a pinned baseline | D08 | Record actionable findings, checked revisions and blockers; no completion by merge alone | In progress |

C04 builds on the [native software pixel adapter](SOFTWARE_UI_PROBE.md). See the exact-revision audit below for the adapter host checks and actual Slint-to-PID4 receipt. These observations qualify the scoped pixel and interaction tests, not production Slint adoption.

**2026-12-29 B03 follow-up:** The five package notice gaps in the dated
inventory now have exact upstream-source evidence in
[the notice recovery manifest](../experiments/slint-panel/upstream-notices/manifest.json).
Each published crate digest matches Cargo.lock and each original manifest
matches its exact upstream revision. This narrows the notice-retrieval
gap, but does not choose Slint licensing or IndianOS distribution terms;
complete applicable notices and release-use review remain open. B03
stays Blocked.

**2026-12-29 E07 follow-up:** The architecture now maps existing shared
Ring 3 graphical interfaces to a future Orbit workspace and the explicit
console build boundary to future headless Ops Plane. Host Make/profile
checks verify no desktop services or Slint dependencies in console and
reject graphical pilots under that personality. This is a source/build
boundary, not the new products or complete guest service qualification.

**2026-12-29 B06 follow-up:** Added one-time controlled PID4 allocator
pressure/reclaim evidence to the existing opt-in Slint pilot, before real
card rendering. Ordinary and deliberate stress peaks are separately
recorded; the actual pinned allocator passed five local live-occupancy
fixtures and the Slint target build remains within its page budget.
Exact new guest normal/replacement receipts are still pending. B06
remains In progress, and this is not general allocation-error recovery.

## Evidence record template

```text
Task ID:
Owner and date:
Status:
Repository / exact PR head or main SHA:
Build command and environment (toolchain, target, QEMU settings):
CI run / job, serial trace, assertion and artifact links:
Observed result versus the evidence criterion:
Limits, blocker or next action:
```

Continue the evidence audit against a pinned revision. If a later Slint change cannot run against the existing runtime, record the precise missing capability. Do not change the kernel ABI or promote a substitute to “verified” from host evidence.

## 2026-12-27 evidence audit

**Owner:** IndianOS project maintenance. **Checked:** 2026-12-27 19:16 UTC.
**Pinned merged-main snapshot:** [`47704e039116b30a9c100743590a18c71a970dc6`](https://github.com/pramod07info/indianos/commit/47704e039116b30a9c100743590a18c71a970dc6),
Git tree `e00ba0169c5842e8cb4e11600f6635a9c80867ea`. The full source tree was
independently reconstructed and checked against that tree. Later local
changes and open PRs are **not** counted as qualified by this snapshot.

At this check, 12 of 13 exact-main workflows were green; the
[combined reliability workflow](https://github.com/pramod07info/indianos/actions/runs/52149199082)
was still running. The specific completed host, native journey and opt-in
Slint runs below are evaluated separately. There are 17 verified individual
rows in this scoped ledger; this is not an acceptance count for M1 gates,
a whole-UI completion percentage, or a production-readiness claim.

### Reproducible evidence

All five artifact ZIP digests were checked, each receipt's revision matched
the pinned commit, and the individual receipt-indexed framebuffer and serial
hashes were checked against their actual bytes.

| Source | Exact run and artifacts | Observation |
|---|---|---|
| PID2 software lab | [Run 52149198950](https://github.com/pramod07info/indianos/actions/runs/52149198950), [artifact 17991924523](https://github.com/pramod07info/indianos/actions/runs/52149198950/artifacts/17991924523) | Rust 1.96.0; locked Slint 1.19.1 target feature audit, RX/RW ELF, 120/128 image+stack pages, zero unresolved imports. Two separate boot receipts, physical keyboard/pointer events and exact framebuffer hashes. |
| PID4 Settings cards | [Run 52149198994](https://github.com/pramod07info/indianos/actions/runs/52149198994), [1280×800](https://github.com/pramod07info/indianos/actions/runs/52149198994/artifacts/17991937184), [640×480](https://github.com/pramod07info/indianos/actions/runs/52149198994/artifacts/17992545880) | Rust 1.96.0; 128/128 pages, zero unresolved imports. Both receipts: eight About and eight Shortcuts open/close cycles, two card round trips, three Display cycles, 3,384 retained heap bytes and 4,720 peak bytes. Native fallback in High Contrast, exact frame and serial hashes. |
| Default desktop | [Run 52149198974](https://github.com/pramod07info/indianos/actions/runs/52149198974), [1280×800](https://github.com/pramod07info/indianos/actions/runs/52149198974/artifacts/17991613637), [640×480](https://github.com/pramod07info/indianos/actions/runs/52149198974/artifacts/17991718018) | Actual CI compiler Rust 1.101.0 (stable), QEMU 10.2.4 on the wide receipt. Both sizes passed default four-service boot, Files, keyboard Settings and focus, durable synthetic note, separate cold reboot and exact readback. |
| Shared theme | [Run 52149198961](https://github.com/pramod07info/indianos/actions/runs/52149198961) | Generated theme assets and contrast validated, native baseline raster parity checked, shared Slint theme compiled. |
| Combined host preflight | [Job 161255891625](https://github.com/pramod07info/indianos/actions/runs/52149199082/job/161255891625) | Its exact-revision normal-desktop host, freestanding and harness regression step completed; the long physical desktop step was still running. The run as a whole was not yet green. |

Artifact SHA-256 values:

- PID2 panel: `a23dcca0e9d2193ccd78ee8d1b1206c3f238b4fb6958b811acbb35ef9ba780b8`
- PID4 About wide: `a0d399b08c396f9602eceb560b05cb2c280499237751902cc03e077146849527`; compact: `243de18c7f12feee0f0a5ea95b13675b4cc958b6921bbd50138658e6223e7920`
- Default Home Canvas wide: `6b5396639ceda35a28b0a34ce03c9a514036e9e3760863c57f4deb22d7ebb7b2`; compact: `326242c25a552ed4cc627a235c4d837910eb0af370b62478b6971b0cc8d70f29`

### Row decisions and outstanding evidence

- **A01–A04:** The pinned sources
  [desktop_startup.rs](https://github.com/pramod07info/indianos/blob/47704e039116b30a9c100743590a18c71a970dc6/userland/rust/src/ui/shared/desktop_startup.rs),
  [main.rs](https://github.com/pramod07info/indianos/blob/47704e039116b30a9c100743590a18c71a970dc6/userland/rust/src/main.rs),
  [pixel_protocol.rs](https://github.com/pramod07info/indianos/blob/47704e039116b30a9c100743590a18c71a970dc6/rust/kernel_core/src/pixel_protocol.rs),
  and [user_runtime.rs](https://github.com/pramod07info/indianos/blob/47704e039116b30a9c100743590a18c71a970dc6/rust/kernel_core/src/user_runtime.rs)
  show authenticated PID2 Files, PID3 Terminal, PID4 Compositor startup joined
  by Init. Physical input is admitted by the kernel and the live PID1 broker;
  PID4 owns focus/window/composition policy, and the authorized client
  uploads its canvas via checked pixel requests. The fixed 320×240
  native canvas consumes 307,200 bytes, within the 80-page canvas bound.
  PID2 owns window 1, PID3 window 2. The opt-in lab uses existing PID2/window 1
  and retains PID4; the separate opt-in card build changes PID4 only.
  No new general app-registration ABI or third compositor is implied.
- **B01, B02, B04, B05:** Default freestanding build and user journey pass,
  but its workflow currently follows stable Rust; pinning the default
  compiler is still open for B01. The lab artifact includes `rustc.txt`,
  `target-features.txt` and `elf-layout.txt`; the build used the exact
  1.96.0 compiler and locked Slint 1.19.1 software renderer without the
  prohibited hosted backends. Host component compilation and actual guest
  link both ran. No unresolved imports and the ELF limits were checked.
- **B03, B06–B08:** No production Slint dependency/font/asset licensing and
  distribution decision was recorded at this pinned main snapshot. The later
  local [build inventory](../experiments/slint-panel/BUILD_INVENTORY.md)
  identifies actual compiled-package roles and removes an unnecessary
  generated host bitmap font from the shape-only fixtures; distribution
  decisions and actual exact-head guest verification remain open. The measured
  4,720-byte peak in the
  stock 32 KiB PID4 arena is evidence of repeated successful use, not a
  controlled OOM/recovery test. The PID2 timed labs use the guest IRQ clock,
  but a complete panic/FPU/SIMD context qualification and audited authority
  inventory are still outstanding. The real Ring 3 boot is observed; A1
  as a whole must remain open.
- **C01–C08:** The minimal platform adapter, locked software build, exact
  physical input and native presentation chain are observed in the verified
  lab run. The existing normal-desktop host regression step includes
  native pixel checks (channels, opacity, row/stride bounds and endian
  cases), and the actual lab receipt confirms the rendered surface through
  PID4. The two independent panel receipts both record PID2/window 1/PID4,
  1280×800 and the complete framebuffer hash. Each records three keyboard
  and three pointer activation pictures, exact canceled/outside/focus-loss
  pictures, two timer callbacks 358 guest ticks apart from their respective
  arms, cancellation and clock stop. Full-redraw publication remains
  bounded, and the target-features/build/serial/raw frames are indexed.
- **D01–D06:** The opt-in lab proves focus-loss/outside rejection and the
  card pilot preserves the native Files/Terminal surface. However, a
  deliberately busy unrelated Terminal draft, actual live client restart,
  invalid/stale publication against a live Slint surface, and controlled
  resource-failure recovery still need specifically retained evidence.
  Repeated cold boots are not live-service restart. At 1280×800 the old
  PID4 pilot recorded 1,057,488,450 cold and 1,000,904,482 maximum warm
  Display frame cycles; the compact receipt recorded 1,402,554,244 cold
  and 1,334,402,447 maximum warm. These are QEMU frame-cycle observations,
  not input-to-visible latency or physical hardware performance. The later local PID2 harness adds six host
  monotonic observation windows per independent boot, with exact capture
  digests and fresh verified PID4 cycle/call/pixel records. These will
  measure monitor-dispatch-to-observed-publication and validated capture
  time; pointer parking and QEMU/harness overhead are included. No
  exact-revision guest observation is yet available for this new harness.
  D05 remains in progress.
  Deliberately keep full bounded redraw until rejected-update and resource
  evidence support a partial-damage decision; do not add unproven renderer
  complexity merely to satisfy a backlog row.
- **D07–D08:** Separate default Home Canvas journeys are green at both
  viewport sizes and exact cold-boot durable readback is proven. All
  applicable workflows on [PR #1068](https://github.com/pramod07info/indianos/pull/1068)
  were green on the final head before merging, but the pinned
  merged-main combined reliability run was still in progress at the audit.
  Remaining D01–D06 criteria also prevent full A3 qualification.
- **E01–E07:** Token generation, native raster parity and the three-card
  opt-in About/Shortcuts/Display pilot are evidenced. Both sizes passed
  keyboard entry/exit, repeated rendering and High Contrast native fallback.
  No evidence of editable reviewed Figma component states, complete
  license/provenance handoff, or pilot-specific physical pointer parity
  was found in this snapshot. The opt-in/native fallback policy stays in
  force. Orbit developer reuse and headless Ops Plane isolation need
  separate interface/dependency evidence. No production promotion.
- **F01–F05:** Do not add tiny-skia unless a specific missing drawing need
  is documented and compared against the existing renderer. WGSL design/
  validation and GPU driver qualification remain separate future work.
  Actual physical-device evidence is not available in this audit; a QEMU
  frame cannot substitute for a physical GPU/firmware/recovery test.
- **R01:** This is a partial audit of the pinned scope. Resolve the explicitly
  outstanding rows, complete exact-head combined CI, then audit that exact
  later revision. New native utility features or memory optimizations must
  earn their own target evidence rather than reusing these historic receipts.

The already delivered Home Canvas alpha remains a separate frozen release
artifact. This ledger neither modifies that artifact nor retroactively
claims qualification of later source changes.

### 2026-12-28 exact PR #1072 lab receipt audit (not merged-main qualification)

[Run 52192167498](https://github.com/pramod07info/indianos/actions/runs/52192167498)
passed on exact PR head `5aba2d9fb100896ddf73ef04920777f8e6418dc8`.
[Artifact 18009362670](https://github.com/pramod07info/indianos/actions/runs/52192167498/artifacts/18009362670)
was independently downloaded and its SHA-256
`7160c8dae595030afdf087ed6c63a4933dd0060a711d1689e5afa3614fbfe500`
verified. The offline audit verified all 44 PPMs against per-capture SHA,
geometry, native pixel masks, rejected-client region and unrelated Terminal
draft pixels, two bounded allocator pressure recoveries, and serial-linked
performance records in two separate 1280×800 boots. Timers fired after
370/370 and 371/371 authenticated guest ticks; both clocks stopped.
This supports D01/D03 and partial D05 for the exact PR head only; D04/D08,
production Slint promotion, hardware and guest-only latency remain open.

Each boot recorded three keyboard and three pointer actions. Median host
dispatch-to-verified-publication was 1.404/1.407s for keyboard and
2.520/2.525s for pointer; median capture was 1.414/1.418s and
17.825/17.869s respectively. Native frame records reported 1498 calls and
1,024,000 pixels; the pointer capture includes the long parking movement.
These numbers are observations of this QEMU/monitor/test setup, not isolated
guest input latency. The later local nearby parking revision preserves the
real mouse packet acknowledgments and all screenshot/input assertions while
reducing action-to-parking travel from 12 to two bounded packets at 1280×800
(and five to two at 640×480); its actual guest timing remains unmeasured.

### 2026-12-28 exact merged-main #1072 and PR #1074 Slint lab receipts

The independently downloaded [main run 52221245156](https://github.com/pramod07info/indianos/actions/runs/52221245156)
artifact 18019594086 (revision `165c6226f058e05fa3d786f0c72c11254e6d4241`,
SHA-256 `f90f84761e5252359f9dd698918b7eae9ae895ebfd14079465c99ab4d5a9bf7e`)
and [PR run 52221631066](https://github.com/pramod07info/indianos/actions/runs/52221631066)
artifact 18020353217 (revision `6039f1a9389b0e693b54e57543113863233fc023`,
SHA-256 `a08419d132ed919f0cd698512697aa9c319a5205b94e424a6ac43492ca75ae1c`)
passed the independent ZIP, revision, pixel, heap, rejected-client,
unrelated Terminal draft and serial-linked timer/observation audit.
Each artifact contains 44 verified raw PPM frames across two independent
1280×800 boots. The main timer pairs were 303/303 and 302/302 authenticated
guest ticks; the PR timer pairs were 371/371 and 371/370 ticks. The PR
receipt confirms nearby parking at (240, 218), unlike the earlier far-edge
path on main.

| Host median, seconds | Main boot 1 / 2 | PR boot 1 / 2 |
| --- | --- | --- |
| Keyboard dispatch to publication | 0.626 / 0.626 | 1.414 / 1.409 |
| Keyboard dispatch to verified capture | 0.632 / 0.632 | 1.425 / 1.420 |
| Pointer dispatch to publication | 1.117 / 1.113 | 2.536 / 2.529 |
| Pointer dispatch to verified capture | 8.946 / 8.946 | 5.110 / 5.101 |

The shortened path was executed in the real PR lab, and its capture windows
were shorter in these runs. The publication observations were slower in the
PR runs, so these separate runner measurements do **not** establish an overall
speedup, guest-only input latency, or physical GPU performance. Both include
monitor/harness and runner overhead. These observations support continued
D05 measurement, not full D05 closure. The PR evidence is not merged-main
evidence. No production Slint promotion, damage protocol, hardware
qualification or frozen alpha modification is implied.

### 2026-12-28 post-merge validation at #1074

The exact merged main revision `fa120102e58a20da6fedf2750765f3476d04994b`
shares the accepted #1074 PR tree `e5e9b084060a19ecba2c5d71d4fab3ab72b04b54`.
The separate [main Slint panel run 52236153578](https://github.com/pramod07info/indianos/actions/runs/52236153578)
passed. Artifact 18025128789 (526,131 bytes, SHA-256
`2ea580440634af9188924f897d361143a0808ddf32fd96c5baa32e001e293c3f`)
was independently downloaded and audited against that exact revision.
Its 44 distinct raw framebuffer captures cover two real 1280×800 QEMU
boots. Both independently verify bounded heap recovery, rejected client
frame preservation, unrelated Terminal draft preservation, and timer
pairs of 302/302 authenticated ticks. Both used nearby parking (240, 218).

| Host median, seconds | Merged main boot 1 / 2 |
| --- | --- |
| Keyboard dispatch to publication | 0.628 / 0.626 |
| Keyboard dispatch to verified capture | 0.635 / 0.633 |
| Pointer dispatch to publication | 1.116 / 1.114 |
| Pointer dispatch to verified capture | 2.424 / 2.419 |

The separate earlier #1072 main pointer capture medians were 8.946/8.946
seconds with the far parking path. The newer exact-main measurements
show reduced host capture windows while publication timings are similar
in these particular runs. The harness's deterministic packet-count
comparison and actual guest acknowledgments support the nearby path;
these runner observations are not a controlled benchmark or an isolated
guest latency measurement. D05 remains in progress.

The earlier #1072 exact merged revision
`165c6226f058e05fa3d786f0c72c11254e6d4241` has now passed all 17
applicable push workflows including [combined run 52221245308](https://github.com/pramod07info/indianos/actions/runs/52221245308).
Its native desktop evidence artifact 18024749357 (53,335,217 bytes,
SHA-256 `e2e80d42a3cd3e66a726cc6edac6dc4fcc3937af45c8192eea23743e577cbb88`)
was independently checked for archive integrity and exact G4 receipt
revision. The distinct raw screenshots of Calculator-to-Converter,
hexadecimal conversion, duration conversion and live/proposed placement
map were decoded, inspected and converted to PNG with equal RGB bytes.
This is native QEMU evidence, not production Slint or real-device
qualification. #1074 main combined regression was still running at this
check. Neither the frozen Home Canvas revision nor production Slint
admission is changed by these observations.

### 2026-12-28 completion of #1074 merged-main receipts and #1076 PR acceptance

All 13 applicable push workflows for exact main revision
`fa120102e58a20da6fedf2750765f3476d04994b` subsequently passed, including
[combined reliability run 52236153616](https://github.com/pramod07info/indianos/actions/runs/52236153616)
and [Home Canvas at both viewports](https://github.com/pramod07info/indianos/actions/runs/52236153617).
Native desktop artifact 18031509455 (54,267,999 bytes, SHA-256
`08f44bebfda1eef32ad15dc5149190a36f176a1c76c0bf5720127fead0f08ae4`)
passed ZIP integrity and exact G4 receipt revision validation. Distinct
1280×800 raw frames for Desktop Tools, Calculator Memory, and Data Size
were visually inspected; lossless PNG conversions matched all decoded RGB
bytes. These are running native-guest screens, not Slint renderings or
mockups.

The exact main opt-in Slint About jobs
[1280×800](https://github.com/pramod07info/indianos/actions/runs/52236153565/job/161534791710)
and [640×480](https://github.com/pramod07info/indianos/actions/runs/52236153565/job/161534792149)
both passed. Their logs independently report two load segments, 108 image
pages (432 KiB) + 16 stack pages = **124/128 pages**, zero unresolved
imports; each viewport retained its own artifact (18025124175 and
18025837626 respectively). This is four pages of image-plus-stack headroom,
not a measurement of reclaimed heap or proof of all D01–D08 criteria.

[PR #1076](https://github.com/pramod07info/indianos/pull/1076) passed all 15
applicable exact-head pull-request workflows at
`1093de1094e6c7fade0c1764888dad906ffba616`, including
[actual desktop and recovery run 52244585186](https://github.com/pramod07info/indianos/actions/runs/52244585186),
and merged as `2d30b112ea6435071c86706fd00c250226b6598b`.
Exact merged-main push qualification is separate and in progress at this
report. No new independent review, physical hardware qualification or
default Slint admission is claimed.

For progress reporting, the 41-row scoped ledger's last full audit counted
17 Verified, 16 In progress, 2 Blocked, 5 Planned and 1 Deferred. This
supplement adds specific receipts without changing those row labels.
Neither the audited-row ratio nor M1 gate acceptance measures the fraction
of the entire desktop or OS that is implemented. Continue the native Ring 3
default, opt-in Slint pilot, and frozen Home Canvas alpha boundary.

### Settings card frame-work receipt extension (D05)

The opt-in About/Shortcuts/Display harness now joins each real card open and
close to the exact fresh PID4 presented-frame, metrics and full-publication
events. It records complete per-transition counter cycles, upload/read call
counts, viewport pixels, retained heap and peak heap in the receipt; it rejects
stale, missing, ambiguous, nonpositive or wrong-viewport measurements. Existing
visible pixel, input, storage, fallback and heap assertions are retained.
This measures the entire composed frame, including software rendering and
upload, not isolated toolkit drawing time, physical input latency or a
hardware benchmark. No frame-rate threshold or promotion decision is implied.
The exact previous main `c59536af41e1631134ee7a7980ff2fab52d419ec` healthy
Slint serial artifacts at both sizes replayed through this stricter parser:
46 transitions per viewport, preserving the original cold/warm Display counters.
New exact-head QEMU receipt generation is still required; **D05 remains In
progress**.

### Exact #1082 opt-in Settings receipts: D04/D05 replay and remaining gap

[PR #1082 head 33885cabb106707943591fb793ff596a5e8f9adc](https://github.com/pramod07info/indianos/pull/1082)
passed the [Slint About QEMU matrix 52343096495](https://github.com/pramod07info/indianos/actions/runs/52343096495).
The new offline Settings artifact auditor independently replayed both downloaded
archives against their exact revision and SHA-256, validated every indexed
capture and log, checked card and native-fallback pixels, and replayed the
actual PID4 fault and card transitions across each recorded fault boundary.

| Viewport | Artifact | Archive SHA-256 | Healthy/recovery evidence files |
| --- | --- | --- | --- |
| 1280×800 | 18071576159 | b300b4823a58808df339ab7f0cdda1db0d2a99d743723c453b5bae95561752a4 | 19 / 14 |
| 640×480 | 18069718969 | 4e2cd9fd0b18e656c597e63f3daae237633ca50f7bc597b8d69b111867e5ebbb | 19 / 20 |

Each healthy trace contained 46 fully published card transitions, retained
3,352 bytes and peaked at 4,688 bytes. Whole-frame Display cold/max-warm
counter cycles were 2,514,505,658 / 2,451,202,289 (wide) and
1,547,430,756 / 1,481,336,395 (compact). These include rendering and upload;
they are not isolated toolkit time or device latency. The separate recovery
boots reopened About on each PID4 incarnation and displayed Files again.
The fault was not injected during an active Slint gesture.

The audit also found that the prior healthy journey's final unobstructed
Files capture was accidentally inside a single comment line. Neither
downloaded artifact contains that capture; it is not credited to #1082.
Restore the explicit switch to Files and clear readback assertion and
require the new audit in CI. New exact-head QEMU evidence is pending.
The auditor accepts historical receipts only with an explicit false
`healthy_final_files_capture` result. CI requires the new final capture.
D04, D05 and D08 remain In progress; no default Slint admission or hardware
qualification is implied, and the native/frozen-alpha boundaries are unchanged.

### Exact #1082 merged and #1084 PR: recovered Files and per-incarnation frame work

The opt-in Settings matrix passed separately on #1082 merged main
[`d3b940c69f7bea0adfa669e1bf471bf51ec11737`](https://github.com/pramod07info/indianos/actions/runs/52384391410)
and #1084 exact PR head
[`e4dd727ae9f183790ab3ee302f60de5dd7f68023`](https://github.com/pramod07info/indianos/actions/runs/52384921413).
Downloaded artifacts were checked against the exact archive sizes and SHA-256,
ZIP CRCs, indexed evidence, viewport, card/fallback pixels and actual serial
frame/fault boundaries. This is an independent offline replay of real guest
artifacts, not a new guest run.

| Revision | Viewport | Artifact | SHA-256 | Final healthy Files |
| --- | --- | --- | --- | --- |
| #1082 main | 1280×800 | 18086864377 | 1c83dbd1149c7eae8bdedc7898c7ca40ae1c32d4c6b8b0de32e49f4c067d6898 | absent |
| #1082 main | 640×480 | 18088210791 | cad77bdad8bd5977db040fb1bcfacd434870f55cfa391dd63673f8a228c91dd9 | absent |
| #1084 PR | 1280×800 | 18088620787 | f011a6afd466335da890ac0690066f8553f69480fa8c3f51f5fc2953729e9235 | verified |
| #1084 PR | 640×480 | 18087002645 | 6409579d08b6b072c4052275493e9319a2954f7502f11569b3c5eead12b3e503 | verified |

The restored final healthy Files switch and unobstructed exact
HELLO INDIANOS readback are now independently verified on #1084 at both
sizes. The older merged-main artifact lacks that final healthy capture,
even though both its separate recovery Files captures pass. All four
healthy traces contain 46 completed transitions, 3,352 retained bytes,
and 4,688 peak bytes. The fault boundaries are 47,821 (wide) and 43,333
(compact) for these recordings.

The recovery verifier now binds each About open and close to its own
fresh presented frame, metrics and full-frame publication. It parses
each incarnation independently across the fault boundary, disallowing
a transition that borrows metrics/publication from another frame or
incarnation. New receipts index these four measurements, and CI replay
requires an exact match. Historical receipts are independently replayed
but explicitly identified as not having indexed the recovery work.

| Revision / viewport | Before open / close cycles | Replacement open / close cycles |
| --- | --- | --- |
| #1082 main 1280×800 | 1,246,903,178 / 1,177,996,494 | 1,252,673,196 / 1,185,701,748 |
| #1082 main 640×480 | 809,789,136 / 748,800,858 | 788,227,908 / 731,551,210 |
| #1084 PR 1280×800 | 1,109,951,294 / 1,046,832,552 | 1,098,112,512 / 1,036,748,844 |
| #1084 PR 640×480 | 668,252,188 / 605,029,466 | 666,402,846 / 605,735,500 |

These are whole composed-frame counter samples, not isolated Slint
latency or a controlled cross-run performance benchmark. Wide calls/pixels
were 1,498 / 1,024,000 and compact 966 / 307,200 on the four transitions.
The recovery fault is still after About closes; active-gesture fault and
allocation-failure recovery remain separate unresolved experiments. D04,
D05 and D08 remain In progress. #1084 combined native desktop CI and
#1082 merged-main combined regression were still running at this check.
No scope labels, default Slint policy, or frozen Home Canvas alpha changed.

### Exact #1084 main and #1086 PR: archived recovery source identity

The distinct opt-in About, Display and Shortcuts matrices completed on
[#1084 merged main](https://github.com/pramod07info/indianos/actions/runs/52421344441)
at e5859720e2a2888852d15bc448b0de8eaac39f95 and
[#1086 PR](https://github.com/pramod07info/indianos/actions/runs/52421731509)
at 066b22105fbdfe2f9a60b6f2c701b0641c73f05c. Offline replay checked the
archive digest, ZIP CRC, exact serial and full pixel receipts.

| Revision | Viewport | Artifact | SHA-256 | Recovery frame index |
| --- | --- | --- | --- | --- |
| #1084 main | 1280×800 | 18102294030 | 8fd8edd4026c4f751f698a832f5ffaa2cbdfb277034164a74e4b8fd7d2d189a4 | historical replay |
| #1084 main | 640×480 | 18104160176 | b7de6579cab5984b028a89612309974a60abf54468503aa60d05ff077a64481b | historical replay |
| #1086 PR | 1280×800 | 18104310423 | a5a01573882771090897018074437ed6bbd653443e1c4f16fb81a728da18d2c4 | exact indexed match |
| #1086 PR | 640×480 | 18101509202 | dae092d34a40c2c6a4052b616b4a11edbe5cf0beae9fb67627527b56385e6e1d | exact indexed match |

All four have the final unobstructed Files capture, 46 healthy transitions,
3,352 retained / 4,688 peak bytes, and independent replacement frame work.
Both #1086 receipts indexed their four recovery frame measurements correctly.
The before/after open/close cycles (whole frame, not isolated Slint latency):

| Revision / viewport | Before open / close | After open / close |
| --- | --- | --- |
| #1084 main 1280×800 | 1,110,306,796 / 1,046,746,750 | 1,102,747,220 / 1,039,143,734 |
| #1084 main 640×480 | 1,544,601,373 / 1,464,298,433 | 1,535,824,199 / 1,463,417,218 |
| #1086 PR 1280×800 | 1,321,158,280 / 1,259,608,038 | 1,294,850,648 / 1,240,413,954 |
| #1086 PR 640×480 | 790,904,868 / 733,732,870 | 787,087,028 / 732,556,240 |

The retained debugger source bundle is now checked independently. A strict
initramfs parse verifies the byte-identical embedded compositor ELF; the
kernel ACTIVE_PROCESS and compositor frame-row addresses are resolved with
nm from the retained binaries and the eight recorded executable bytes are
checked against the actual executable program segment. Both viewports of
each revision matched their respective source hashes and debugger addresses.

- #1084: compositor SHA-256
  a0212d1a056fbc4e97329a039ab250d852d94aac8ea11ed85c298949eb0cdfc6,
  initramfs SHA-256 3faf6d7d6d26a5df32e82db9928588d620745cd7d73345eb11d30ce8cbe965e0.
  Frame-row symbol 0x422dd1.
- #1086: compositor SHA-256
  18bfb86754bed079682cc36a1c705806d33a9b92a9425dc7dce23bffc3d8a0e8,
  initramfs SHA-256 3dac48d63cbcd1c54f99a66e8db3dff5dc1d69b48fb432f3e228da957957fd27.
  Frame-row symbol 0x422de7.
- Both retained kernels SHA-256
  2a87848fedd98f91790f4f22783f3c58f44ae4474685afdedeb62af1c309e962;
  ACTIVE_PROCESS symbol 0xffffffff801354b8; eight expected executable bytes
  4889fe6a25586a05 on both revisions.

These historical archives did not index their source bundle separately:
the archive SHA covers it, and independent source replay succeeds, but the
new CI receipt requirement is not yet met by a new guest run. The next
matrix indexes the three source hashes and requires replay; malformed or
duplicate receipt entries and unaccounted-for payloads are rejected.
This is provenance for the retained source and observed debugger target,
not proof that every byte of the booted ISO matches a rebuilt image.
There is no active-gesture failure, allocation-failure, or physical
latency qualification; D04, D05 and D08 remain In progress.


### Exact cross-viewport Slint recovery source identity

[#1086 merged main](https://github.com/pramod07info/indianos/actions/runs/52441343385)
at 0076df20ed2e0cdb649f8ee2398bd4fac1696444 and
[#1088 PR](https://github.com/pramod07info/indianos/actions/runs/52441653719)
at e815dc98b883de4225816b1a67386ef4f22eac4a completed both actual QEMU
viewports. The downloaded ZIP sizes, SHA-256 values, CRCs, exact receipts,
full framebuffer samples, serial transitions, debugger addresses and retained
ELF/initramfs membership all replayed successfully.

| Revision / viewport | Artifact | SHA-256 | Recovery source receipt |
| --- | --- | --- | --- |
| #1086 main 1280×800 | 18112190643 | 7dcce221ac8f530786c799fe4a0a1672c2f03765b2ff297661e7d4e13336eeac | historical, independently replayed |
| #1086 main 640×480 | 18111387193 | 0f8715e6fc5811c38a986b29238183247dd722907d9823209c109d431d16ab68 | historical, independently replayed |
| #1088 PR 1280×800 | 18111293046 | 41a0df4d937079abd7b5b2edf3582b99ca726f27d162315513a9ada0d6490f89 | exact indexed match |
| #1088 PR 640×480 | 18110344260 | babed1b4346a1ef08e86e170e9958db81667ab8520a7e8ed9b804a6e6a2a63b4 | exact indexed match |

All four show the final healthy Files surface, 46 healthy transitions,
3,352 retained and 4,688 peak heap bytes, indexed recovery frame work.
Both #1088 jobs additionally pass the new strict cross-viewport offline
matrix replay: their compositor ELF SHA-256
85920252447e881e3d5ce417acd51cbfe73dbd203657b9979cf011d7fb1f7c4b and
initramfs SHA-256 dd2f6456c2810ca1a12f8a7348596856ce0d826a2dd27390c926afde8c775e63
match exactly. Kernel SHA-256 2a87848fedd98f91790f4f22783f3c58f44ae4474685afdedeb62af1c309e962,
ACTIVE_PROCESS 0xffffffff801354b8, frame-row 0x422de7 and expected executable
bytes 4889fe6a25586a05 match. The #1086 historical source identities match
their earlier PR artifacts but were not indexed; they do not satisfy
the new strict pair requirement.

A downstream CI matrix audit now downloads the two independently produced
artifacts, replays each from its own archive, requires both scoped source
and frame indexes, and compares the retained binaries and resolved debugger
identities. Wrong viewport/revision, duplicate archives, absent proof or
mismatched sources fail; individual guest checks remain unchanged. The
new downstream job itself awaits its exact-head run. No new guest was
started by this offline replay and no D04, D05 or D08 row is promoted:
active gesture fault, allocation failure and real hardware measurements
remain unqualified.

### First downstream cross-viewport CI replay and portable receipt identity

[#1090 PR run 52461233115](https://github.com/pramod07info/indianos/actions/runs/52461233115)
completed both actual Slint Settings QEMU viewport jobs and the new
`slint-about-matrix-audit` job on exact head
`ec47ccf430ae34cf0a6abcc1502ec6a8e6680f84`. The downloaded artifacts'
sizes, SHA-256 values, full ZIP CRCs, receipt evidence, and independent
source replay were checked.

| Artifact | ID | SHA-256 (downloaded ZIP) |
| --- | --- | --- |
| 1280×800 | 18119277968 | 2c32c97fdcbbb002eddaeb6ff69753fb45f6669605fba958e117bbe1927a418c |
| 640×480 | 18120430512 | b8bcc16efea57cfd2a598855c334621ce7c87088ee478bf8ee05afd57c73e2f6 |
| CI matrix summary | 18119923488 | d91c72b2547f482e7679fa842a24d36d8fa08abeb3c05a7382a22741f4bd36d3 |

Both boots show 46 healthy transitions, the final unobstructed Files
capture, 3,352 retained and 4,688 peak heap bytes, and the indexed
pre/post-replacement frame work. Their retained compositor SHA-256 is
`b918412644a73247d4667fcf935f90a938ac38a8da6283292a81f055b98ce8f2`,
initramfs `3ee7539a37cb4f12a89ff3dfa48dbfe13dd549cf51b6963fa73b32852612ccbd`,
and kernel `2a87848fedd98f91790f4f22783f3c58f44ae4474685afdedeb62af1c309e962`.
The debugger addresses are ACTIVE_PROCESS `0xffffffff801354b8` and
frame-row `0x422cea`; retained executable bytes are `4889fe6a25586a05`.
These match the independent replay of both source bundles.

The runner's locally repacked source ZIP digests differ from GitHub's
downloaded ZIP digests, although all other matrix summary fields match
the freshly replayed evidence. To eliminate this container-format
ambiguity in future summaries, the auditor now records a portable
`content_sha256`: a canonical digest of the sorted exact regular member
names and their validated byte hashes, including the complete receipt,
all screenshots and logs, and the three retained source binaries.
The original ZIP digest is still checked separately. Use
`--matrix-summary <downloaded-summary.zip> --matrix-summary-sha256 <digest>`
together with both source archives and their trusted ZIP digests to
require the exact CI summary to match the new independent replay.
Only the container-encoding digest may differ; missing portable hashes,
altered members, measurements, viewport or source identities fail.

The historical #1090 CI summary predates the portable field; its normalized
comparison is evidence of that earlier run, not strict portable-summary
qualification. A local rehearsal repacking the actual two source archives
with different compression and order passed the new strict check. The
first exact-head CI run with the portable field remains pending. D04,
D05 and D08 remain In progress: active gesture and allocation failure,
real hardware and exact final release qualification remain separate.

### Native utility scanline work, host-only differential benchmark (D05)

The native Calculator, Number Converter and Data Size already render
bounded, authenticated session-local values. Skip numeric formatting and
glyph dispatch only on scanlines outside their actual content bands; the
ordinary and Large Labels layouts, focus and input routing stay unchanged.
The host fixture compares full frames, including keypad and surrounding
desktop pixels, not cropped labels.

On the local Rust 1.96.0 optimized host fixture, the immediately preceding
source tree `f288f97526b75eaad0e9754f18f97f333d5c9cc5` and this
change produced 242 byte-identical P6 frames. For each scene, compile the fixture with
`rustc --edition=2021 -O tools/native_shell_pixel_contract.rs -o /tmp/native-contract`
and run `/tmp/native-contract /tmp/render-fixture --benchmark`. It renders
24 full frames without screenshot I/O. Three sequential alternating before/after
runs were compared using each scene's median. Across the 56 numeric utility
states at each viewport, the sums were:

| Viewport | Before | After | Host reduction |
| --- | ---: | ---: | ---: |
| 640×480 | 572.042 ms | 545.549 ms | 4.63% |
| 1280×800 | 891.561 ms | 778.434 ms | 12.69% |

This is host-only per-frame work, not a QEMU timing result, hardware
measurement, or release qualification. Exact-head guest validation and
D05's target measurement remain pending. The frozen alpha, required
guest assertions and optional Slint route are unchanged.

### Exact #1094 PR: strict portable Slint matrix replay (2026-12-29)

The repaired [PR #1094 head 63c9c54a522d75d2399d593a463b1f8515a72b76](https://github.com/pramod07info/indianos/commit/63c9c54a522d75d2399d593a463b1f8515a72b76)
passed its [real Slint About QEMU matrix](https://github.com/pramod07info/indianos/actions/runs/52523930312).
Independently downloaded all three actual CI archives; their sizes, ZIP CRC
and GitHub SHA-256 digests match. The strict replay now matches the CI
matrix summary including both portable member-byte digests, actual
framebuffer pixels, first/final native Files frames, real fault boundaries,
per-incarnation card events and shared binary identity.

| Viewport / summary | Artifact ID | Archive SHA-256 |
| --- | --- | --- |
| 1280×800 | 18146611169 | `15d98f534c757f09dd8f0bf514acc6ceaaa0174bacd807dec9738c73b2b670af` |
| 640×480 | 18146066985 | `aee9b308038603501bf1b4f405de7e33e0cc1795fa19cd9d38b7146510682c9c` |
| Matrix summary | 18145527586 | `0e69a196a912e187275d96f2235914c45939f5850e2738e47c974257e5818d84` |

Both viewports independently contain 46 completed card transitions,
3,352 retained heap bytes and 4,688 ordinary peak heap bytes. The final
healthy Files readback and native fallback passed at both sizes.
The fault serial boundaries are 47,821 and 43,333 respectively. The shared
recovery compositor SHA-256 is
`8558dc98e63fcc9426b1ec0a7255ec908e854485610e858e206907f1cb0a7381`;
the initramfs is
`c554d22d564e75bdc8124eaa52c9b3dc671c41c19ef826c106f500afd97a3633`;
the kernel is
`2a87848fedd98f91790f4f22783f3c58f44ae4474685afdedeb62af1c309e962`.

| Viewport | Cold / max-warm Display frame cycles | Before fault About open / close | Replacement About open / close |
| --- | --- | --- | --- |
| 1280×800 | 1,148,643,812 / 1,095,398,938 | 1,116,221,554 / 1,049,149,756 | 1,105,156,182 / 1,042,619,488 |
| 640×480 | 697,670,956 / 641,809,064 | 678,773,346 / 609,256,938 | 666,763,646 / 608,946,324 |

These whole-frame counters include native composition and upload; do not
treat them as isolated Slint or physical latency. Re-running the same
actual archives with `--require-heap-pressure` correctly rejects them:
the controlled pressure receipts added in the next batch did not exist
on this PR. B06, D04, D05 and D08 remain **In progress**; this is not
active-gesture fault, allocator panic, final release or hardware
qualification. The full native combined regression for #1094 was still
running when this evidence was independently replayed.

### Early read-only Notes Help evidence (2026-12-29)

The existing short window-switcher QEMU workflow already exercises native
Hindi window titles and Calculator Clear Entry without app input. Add a
**separate** subsequent Notes Help journey, using the same ordinary desktop
image and disposable copy. It physically opens Notes, visits all six topics
through the existing checked digit map, returns to its menu, closes it and
verifies unobstructed Files readback. This targets the old #1094 combined
harness error where valid digit 3 was rejected before delivery.

The original compositor-only proof still forbids every app acknowledgement.
The new Notes serial interval requires fresh Terminal acknowledgements,
an exact launcher open and return to Files, and rejects storage or power
markers. Both intervals are nonoverlapping and bound to the same complete
boot, indexed screenshots and equal media hashes. Independent archive
replay verifies all six topic titles and exact text rows. Host harness and
synthetic archive negative controls pass; real early-guest acceptance
remains pending on the next exact PR. Do not count it as a new qualified
gate or replace the full physical desktop regression.

### Exact #1096 PID4 allocator pressure replay (2026-12-29)

**Owner:** IndianOS project maintenance. **Checked:** 2026-12-29 18:32 UTC.
**Exact PR source:** [4a56da869c818e40ca9c3f8f4c219415437a978b](https://github.com/pramod07info/indianos/commit/4a56da869c818e40ca9c3f8f4c219415437a978b),
[Slint About QEMU run 52582492271](https://github.com/pramod07info/indianos/actions/runs/52582492271).
All three ZIP sizes, digests and CRCs checked. Independent offline replay
required final Files captures, exact recovery sources and frame-work records,
and controlled heap pressure, with the two viewport receipts cross-checked
against the CI matrix.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| [1280×800](https://github.com/pramod07info/indianos/actions/runs/52582492271/artifacts/18171232036) | 1,477,778 | `dac8958a8e2fb58c77486c342e8d6e5ebfc0da1fc4fcee2c97c3ed184b7cc375` |
| [640×480](https://github.com/pramod07info/indianos/actions/runs/52582492271/artifacts/18171440814) | 1,328,462 | `4cc33d2f78d167c356e8efa2bd9dd8f1963736a478192cb1a35ae29980344745` |
| [Matrix](https://github.com/pramod07info/indianos/actions/runs/52582492271/artifacts/18172012152) | 1,509 | `03a6c2fc4a1884319a85a3193d822bd32f60a7163b8edde08f559cd3ae70f592` |

Both independent guests recorded 4,056 live bytes immediately before the
controlled pressure probe, 32,728-byte pressure peak and exactly 4,056
bytes after release. This held in the healthy pilot, in the incarnation
before the injected PID4 fault, and in the replacement incarnation. Both
normal receipts separately retained 3,352 bytes across 46 card transitions
with a 4,688-byte ordinary peak; final Files readback and indexed before/after
About frame receipts also passed.

The result narrows **B06**: actual bounded pressure and reclamation are now
observed in QEMU at both sizes. It does not exercise a fatal allocation
error inside a rendered Slint component or prove a general controlled OOM
exit. **B06, D04, D05 and D08 remain In progress**. Exact merged-main replay,
active Slint gesture interruption, release licensing and real hardware
qualification remain separate; the opt-in status and native fallback are
unchanged. At this audit the PR kernel and combined regressions were still
running. The earlier pending statement refers to the pre-PR local evidence.


### Exact #1096 focus-repair pilot replay (2026-12-29)

**Owner:** IndianOS project maintenance. **Checked:** 2026-12-29 19:31 UTC.
**Exact repaired PR source:** [dd8ca35e6e3b3eb2343959755aeba80c68eb0ee0](https://github.com/pramod07info/indianos/commit/dd8ca35e6e3b3eb2343959755aeba80c68eb0ee0).
The previous combined run's primary and independent repeat both caught a
misordered focused-title assertion in the dock journey. The retained
screens showed active Terminal, not Files, before the physical Files key.
The correction verifies Terminal before that key and separately verifies
Files afterward. It changes only the guest oracle, not desktop code.

The repaired [Slint About run 52592369139](https://github.com/pramod07info/indianos/actions/runs/52592369139)
passed at both sizes. New exact-head archives and the matrix were
independently replayed with all strict requirements (including heap pressure).

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| [1280×800](https://github.com/pramod07info/indianos/actions/runs/52592369139/artifacts/18174472893) | 1,477,699 | `e719a43bbf2638acae5488a1478d6d39edec74cb57c0e9e6d73de6e0afa084` |
| [640×480](https://github.com/pramod07info/indianos/actions/runs/52592369139/artifacts/18175597398) | 1,328,380 | `aa6fa29fa76f7a42e50f0b982c034a4fe89694df03cea88ae57c0ddeee551ae2` |
| [Matrix](https://github.com/pramod07info/indianos/actions/runs/52592369139/artifacts/18176225657) | 1,517 | `d89fecc9d10f2c65d82554621a9835b96a6e67290f010c61df6582facbc288a6` |

Both guests independently reproduced 46 normal card transitions,
3,352 retained and 4,688 ordinary peak heap bytes. Each healthy,
pre-fault and replacement pressure probe returned from 32,728 peak
bytes to the same 4,056 live bytes. The final Files capture, exact recovery
sources and before/after frame work were also validated.

The exact repaired [native pilot run 52592369134](https://github.com/pramod07info/indianos/actions/runs/52592369134),
[artifact 18176205497](https://github.com/pramod07info/indianos/actions/runs/52592369134/artifacts/18176205497)
(769,176 bytes, SHA-256
`56ff78d539f91dcf9a2616548c0c52a152574730f2b4f7589fb42cab05f13c66`)
also passed independent exact framebuffer/serial replay, including the
Hindi title pilot, restoration to English, Calculator Clear Entry and
separate read-only Notes Help interval.

The combined physical-input regression (including the corrective focus
oracle) and exact merged-main replay were not yet complete at this audit.
B06, D04, D05 and D08 remain **In progress** for the same bounded scope;
none of these receipts proves a fatal allocation error, active Slint
gesture interruption, broad localization, hardware qualification or release
licensing. The native fallback and opt-in policy are unchanged.

### Distinct #1096 merged-main and #1098 PR guest replay (2026-12-30 IST)

**Owner:** IndianOS project maintenance. **Checked:** 2026-12-29 22:33 UTC.
The repaired PR #1096 passed all 16 applicable workflows and merged at
[337a0f7e4b6b3da892beae856f04d1f7ea45d914](https://github.com/pramod07info/indianos/commit/337a0f7e4b6b3da892beae856f04d1f7ea45d914).
That exact merged revision's Slint About run
[52622812162](https://github.com/pramod07info/indianos/actions/runs/52622812162)
and the separate #1098 exact PR head
[daa309a6389e4e855c384ace010cc36aeb62025b](https://github.com/pramod07info/indianos/commit/daa309a6389e4e855c384ace010cc36aeb62025b),
run [52623314521](https://github.com/pramod07info/indianos/actions/runs/52623314521),
both passed. The six downloaded ZIPs independently matched their expected
sizes, SHA-256 digests and CRCs. Strict offline replay required paired
viewport receipts, matrix, final Files, indexed recovery sources and
frame-work, and controlled allocator pressure.

| Revision / actual viewport | Bytes | SHA-256 |
| --- | ---: | --- |
| [#1096 main wide](https://github.com/pramod07info/indianos/actions/runs/52622812162/artifacts/18187781939) | 1,477,707 | `d86640a63b14a1ffd028c4e1d54cad1afc50a6af5a7a2be59fe79618f08c06ba` |
| [#1096 main compact](https://github.com/pramod07info/indianos/actions/runs/52622812162/artifacts/18188411936) | 1,328,389 | `fb06570ab843d2f9a20c80cb6f9b6036aa930e8c463433941fdeffcb39a8fe37` |
| [#1096 main matrix](https://github.com/pramod07info/indianos/actions/runs/52622812162/artifacts/18187807013) | 1,515 | `8fbdb938d6d2417d8c08234281ca707cfdfcdd8838fc2870755c78d742b825c0` |
| [#1098 PR wide](https://github.com/pramod07info/indianos/actions/runs/52623314521/artifacts/18187978714) | 1,477,845 | `a8c2c32df34a4836e671ccbb15cb6e2577340078e08a88db6dc536a5677a34c4` |
| [#1098 PR compact](https://github.com/pramod07info/indianos/actions/runs/52623314521/artifacts/18189236303) | 1,328,598 | `36df08a07ffb858c5df58f8e13d0c3d317336db404f2e2ac5a15961462aa2068` |
| [#1098 PR matrix](https://github.com/pramod07info/indianos/actions/runs/52623314521/artifacts/18187223592) | 1,510 | `5bb1fe3bc30637ae869b72c5b6526b5e69882abed78f20bf3f0ecf701556dddd` |

All four actual viewport receipts independently reproduced 46 ordinary
card transitions, 3,352 retained bytes and 4,688 ordinary peak heap bytes.
Every healthy, before-fault and replacement allocator probe reproduced
4,056 → 32,728 → 4,056 live/peak/released bytes. Indexed final Files
screens and boot/recovery frames passed; distinct revision/source identity
was checked rather than assigning PR evidence to main.

The #1098 [native pilot run 52623314459](https://github.com/pramod07info/indianos/actions/runs/52623314459)
also independently replayed its [769,144-byte archive](https://github.com/pramod07info/indianos/actions/runs/52623314459/artifacts/18188531075)
(SHA-256 `e49434a8ce56a9fe756c7800d1a79701ba97abb6aa12346eb9559601bb2e170a`):
the exact indexed bilingual titles, Calculator and all six read-only
Notes Help topic captures and their isolated serial intervals passed.
This was a separate native boot, not a substitute for the ongoing full
combined physical-input regression.

The exact main pilot replay resolves the earlier **#1096-specific**
merged-main receipt gap, not all D08 prerequisites. The #1098 kernel and
combined runs and the #1096 post-merge combined run were still in progress
at audit time. B06, D04, D05 and D08 remain In progress; actual fatal
component allocation failure, active gesture interruption, physical
latency, graphics/asset release licensing and real hardware qualification
remain open. Native default and Slint opt-in are unchanged.

### Exact #1098 merged-main and #1100 PR Settings replay (2026-12-30)

**Owner:** IndianOS project maintenance. **Checked:** 2026-12-30 00:33 UTC.
Independent offline replay checked both exact revisions, all six ZIP sizes,
CRC and SHA-256 digests, matrix summaries against the independently parsed
viewport receipts, actual G4 recovery sources and the controlled allocator
pressure proofs.

| Source | Viewport or matrix | Artifact / run | Bytes | SHA-256 |
| --- | --- | --- | ---: | --- |
| [24773f8](https://github.com/pramod07info/indianos/commit/24773f828177048e49d7d40b65bce266767918a9) (merged #1098) | 1280×800 | [18195467652](https://github.com/pramod07info/indianos/actions/runs/52642365048/artifacts/18195467652) | 1,477,772 | `b1dbe736f10a4198c32d1cc04ad7e3bd36ddaedb74ff69cfe1f1a276ae0f128c` |
| Same | 640×480 | [18196028402](https://github.com/pramod07info/indianos/actions/runs/52642365048/artifacts/18196028402) | 1,328,586 | `1d894e2d3572ef2a9eade50c534c15acf6559d1fa3285d2bb6e0b851f0c53821` |
| Same | matrix | [18197195599](https://github.com/pramod07info/indianos/actions/runs/52642365048/artifacts/18197195599) | 1,513 | `1ec1aecce872c7c532afa3f6a03495096c3583a8cb5544cc2ff827c9488d20cd` |
| [dc71720](https://github.com/pramod07info/indianos/commit/dc71720b2b92900e4d6fb8d79d5e1f2afc34009f) (PR #1100) | 1280×800 | [18196636725](https://github.com/pramod07info/indianos/actions/runs/52642609749/artifacts/18196636725) | 1,478,722 | `d23c65ee688213adcece2a78bb90fe471f7392e0365cb6cfbf7c4ae9b70fea2f` |
| Same | 640×480 | [18195864565](https://github.com/pramod07info/indianos/actions/runs/52642609749/artifacts/18195864565) | 1,329,383 | `2d7daf3b50b977cf87170e2567ed4ea8b9f0b5f377d0e327325c48d60c59e1fd` |
| Same | matrix | [18197280326](https://github.com/pramod07info/indianos/actions/runs/52642609749/artifacts/18197280326) | 1,508 | `7a597531c7313b6e80e90c6e40bfc3e1fcafe40d4e77679d7dd7f7ac2acbb29c` |

Each of the four actual healthy guests recorded 46 card transitions, 3,352
retained bytes and a 4,688-byte ordinary peak. Each controlled pressure
probe (healthy, pre-fault and replacement) reclaimed exactly 4,056 live
bytes after reaching 32,728 bytes. Final Files frames, exact recovery ELF
and initramfs identities and bounded frame-work receipts all passed.
These older receipts correctly fail the newer explicit About pointer
evidence requirement; no pointer proof is retroactively awarded.

**D01/D02 subsequent local implementation, not yet guest-verified:** the
opt-in Slint About CI journey now uses a genuine native pointer sequence
for its first visit in place of one keyboard exit. It presses an inert
card-body area, holds across the Back control, verifies the card remains
visible while held and after release, then performs a fresh click to Back.
The native renderer's usual fallback and action index are unchanged.
The independent archive audit must replay the exact acknowledged
button sequence and geometry, associate the fresh press with the same
published close frame, verify the held/released pictures are still the
Slint card and the third picture is Settings, and reject unrelated Terminal
input or a stale, duplicate or misordered pointer receipt. Both viewport
CI replays require this evidence; older archives remain replayable only
without the new strict requirement. The existing 46 transition contract,
recovery and pressure tests are preserved. Local negative-control tests
passed; real new QEMU evidence is pending. This tests native routing
on the opt-in painted Slint card, not a fault inside an active Slint
component gesture or a production Slint application. D01, D02, B06, D04,
D05 and D08 remain in progress; no default promotion or hardware claim.

### Repaired #1100 exact-head Settings pilot replay (2026-12-30)

**Owner:** IndianOS project maintenance. **Checked:** 2026-12-30 02:34 UTC.
The replacement PR head
[53a0794e](https://github.com/pramod07info/indianos/commit/53a0794e25040dcf0f210948054f16f7f578e3b9)
passed the opt-in Slint pilot. Independently replayed the actual
[run 52655372426](https://github.com/pramod07info/indianos/actions/runs/52655372426)
with required final Files, recovery frame work, indexed recovery sources,
heap pressure and the matrix summary. All three downloaded ZIPs passed
size, CRC and SHA-256 checks.

| Viewport | Artifact | Bytes | SHA-256 |
| --- | --- | ---: | --- |
| 1280×800 | [18200388970](https://github.com/pramod07info/indianos/actions/runs/52655372426/artifacts/18200388970) | 1,478,687 | `19be2ff028dc804f9f86a5482f69897ef07e08cfc324e1a6bb67a34103019ddd` |
| 640×480 | [18202220217](https://github.com/pramod07info/indianos/actions/runs/52655372426/artifacts/18202220217) | 1,329,294 | `3b4f030067b08b2f33443169fb8c3f345f80e419305cc28964fc774a3f8a1ee2` |
| Matrix | [18200094823](https://github.com/pramod07info/indianos/actions/runs/52655372426/artifacts/18200094823) | 1,510 | `658df3aa87cf38f9cf8e9e5acf8e36e5bd17592f5e7704d6d2154d4632d19803` |

Both guests recorded the same 46-transition contract, 3,352 retained bytes
and 4,688 ordinary peak. Healthy and both recovery pressure probes reached
32,728 bytes and reclaimed to 4,056. Shared recovery source identities and
matrix-to-viewport bindings passed. This is the repaired head's evidence
only, not the new held-pointer test or an active Slint gesture fault. The
native renderer remains the default and D01, D02, B06, D04, D05 and D08
remain in progress.

### F01 isolated rounded geometry evaluation (local candidate)

The [standalone tiny-skia probe](../experiments/tiny-skia-probe/README.md)
pins the candidate already present in the optional Slint lockfile. It
compares an opaque integer rectangle with an equivalent scalar row fill
and separately tests bounded antialiased rounded geometry, with no
dependency changes to the native desktop, console, or Slint runtime.
Host timing and target rlib build are intentionally scoped evidence;
allocator/link/runtime/QEMU qualification, release licensing, and a
production renderer decision are not inferred from them. Local Rust 1.101.0 release/offline host tests passed both cases; the
`x86_64-unknown-none` rlib built with only the candidate's no-std-float
feature. The 320 × 240 pinned buffer control matched every byte. Five
300-frame host runs (clear + draw, rotating order) observed median
5.86 ms for scalar rectangle, 4.32 ms candidate rectangle, and
27.29 ms rounded path. The scalar byte-fill control is not a timing
benchmark of the production u32 scanline compositor. The new rlib is
metadata/code, not a linked resident guest footprint; no target allocator,
FPU, active input, or physical-device claim is made. F01 remains In
progress and F02 Deferred.

The separate host counting allocator measured 5,935 peak temporary requested
bytes (9 alloc/free calls per rounded draw, no retained bytes after each of
300 draws); both rectangle controls allocated zero temporary bytes. Its
caller-owned 307,200-byte raster is reported separately. This is useful
allocation evidence for F01, not a guest allocator qualification for B06
or D05; the target link/runtime and controlled guest proof remain open.

The local candidate evidence replay now rejects duplicate or incomplete
benchmark observations, disabled-feature violations, and heap retention,
and binds observations to the supplied lockfile and rlib archive digests.
Its negative controls also check the probe is absent from the desktop,
Slint and Make profiles. This is reproducible evidence organization;
it does not approve a candidate renderer or satisfy the missing guest
execution requirement.

A separately opted-in host bounded allocator now exercises the exact
`linked_list_allocator 0.10.5` algorithm used by the current Slint pilot.
On its disposable 32 KiB heap the rounded path reached 5,944 bytes
occupancy and each of 300 draws reclaimed the entire arena. The rectangle
controls occupied zero; the caller's full raster was kept outside the
arena. The default candidate no-std target rlib rebuilt with that host
feature disabled. This narrows F01 allocator feasibility without treating
the host result as B06 target heap, FPU, or QEMU qualification.

**F01 link-only finding:** the isolated full-raster candidate linked with the
existing x86_64 loader script and pinned allocator (two segments, zero
imports), but the unchanged 128-page checker rejected 141 image pages +
16 stack pages = 157. It exceeds the budget by 29 pages. No boot image
or process slot was changed. Evaluate a smaller bounded raster before
considering target execution; F01 remains In progress and F02 Deferred.

**F01 clipped link follow-up:** a one-pixel-gutter 182 × 74 tile (53,872
bytes) reconstructs both original transparent 320 × 240 rectangle and
rounded rasters byte-for-byte in local host tests. The full target link
still fails at 157/128; the clipped link passed the exact same checker
at 80 image pages + 16 stack = 96/128, zero unresolved imports. This
is a real 61-page isolated link reduction. The linked binary is not
in a bootable image and has not executed in an authorized guest slot.
F01 stays In progress and F02 Deferred pending integration/runtime
evidence, with the existing renderer remaining default.

The clipped result is also reproducible with the pinned Slint compiler
Rust 1.96.0: full 158/128 rejected, clipped 97/128 passed, zero imports,
61 mapped pages saved. Three host geometry tests and the default
no-std-float feature tree matched the scoped proof on both pinned compilers.
No production slot or guest qualification follows.

The isolated candidate now passes its premultiplied tile through a
validated flatten-to-opaque-RGB step and the existing private-canvas
software adapter in host tests. A nonuniform opaque backdrop proves
exact zero/full-coverage endpoints and unchanged outside pixels, with
partial coverage within one byte per channel of independent candidate
pixmap composition. All eight host tests and the target library build
pass; no translucent wire format, registration, publication or guest
execution was added.

The isolated candidate also supports exact row-sized opaque conversion
(546-byte RGB background and output scratch spans), matching the complete
tile conversion in nine local host tests. Adding the row conversion to
the link-only clipped candidate preserves the actual 96/128 and 97/128
page footprints on 1.101.0 and 1.96.0, zero imports. No canvas ownership,
target stack high-water, guest execution, or Slint promotion is inferred.


### Native decimal, memory and units acceptance ledger (post-alpha candidate)

| Connected module | Local implementation and proof | Required guest acceptance |
| --- | --- | --- |
| Decimal keypad and independent history | Exact scaled arithmetic, independent wide reference, bounded rejection/recovery, complete glyphs, native keyboard and pointer Manager | Physical typing, exact 0.1 + 0.2, truncation, busy and replay checks at both viewports |
| Decimal memory | Store/Add/Sub/Clear and one undo/redo, checked preview, safe Recall, no change to integer register; native high contrast and Large Labels | Physical memory changes, busy Recall blocked and exact value |
| Two-page unit catalog | Eight exact unit pairs, domain/range checks, direction and selected-row recovery, explicit result transfer; shared exact formula and all viewports host pixel assertions | Both directions, exact factors including US gallon, physical cancel/transfer and no app/storage dispatch |
| Decimal Mode discovery | Shared command index, confirmed dock pin, scoped keyboard shortcuts; no second launcher | Actual index row, pin/undo, mode/history keyboard routes |
| Native PID4 performance | Measured LTO footprint reduction on same image/stack cap; byte-identical host frames, raw paired timing receipts; host-only performance evidence | Existing full guest reliability job and actual screenshot captures, no claim of general OS latency |

All modules extend the native Ring 3 compositor. No authority is added
to Files, Notes or storage; the frozen Home Canvas alpha and opt-in Slint
default remain unchanged. Local host and link tests do not qualify real
QEMU or physical hardware. The corresponding exact-head guest workflows
must pass before branch merge; captures must be tied to that revision.
