# IndianOS graphics implementation and evidence ledger

Companion to the [Ring 3 graphics architecture](GRAPHICS_ARCHITECTURE.md). This is the initial scoped graphics backlog, not an audit, not an implementation report, and not the M1 kernel registry. All rows start **Planned**, with no evidence recorded. The first critical path is A0 → A1 → A2. Figma design can proceed without waiting for runtime viability; do not migrate shipping surfaces until A3 passes.

For future reviews, keep task IDs stable. Use **Planned**, **In progress**, **Blocked**, **Verified**, or **Deferred**. On an update, record the owner, dated status, blocker or next action, exact commit/run and direct evidence links for that row. A mockup or host build does not satisfy a target/QEMU criterion. A merge does not itself qualify a row. Log scope changes rather than silently changing acceptance criteria.

| ID | Gate | Task | Depends on | Evidence required to verify | Status |
|---|---|---|---|---|---|
| A01 | A0 | Pin baseline and inventory graphical boot roles | None | Exact main SHA and verified PID1–PID4 source locations | Planned |
| A02 | A0 | Map current input, presentation and recovery boundaries | A01 | Call graph; list who owns focus, upload and framebuffer | Planned |
| A03 | A0 | Document existing canvas budget and ownership constraints | A01 | IPX1 limits, PID/window mapping and proof-slot decision | Planned |
| A04 | A0 | Record unresolved design decisions and rollback boundary | A02, A03 | Decision log distinguishes a lab slot from production app ABI | Planned |
| B01 | A1 | Reproduce current freestanding build unchanged | A01 | Pinned compiler, target, command, ELF and clean baseline CI | Planned |
| B02 | A1 | Pin a Slint candidate and audit target feature closure | B01 | Lockfile and dependency tree; excluded default host backends identified | Planned |
| B03 | A1 | Review dependency, font and asset licenses | B02 | License inventory and release-use decisions recorded | Planned |
| B04 | A1 | Compile a minimal .slint component on the host build path | B02 | Reproducible generated Rust and offline/reproducibility instructions | Planned |
| B05 | A1 | Link the experimental client for the native target | B04 | ELF headers, layout, target symbols and unresolved-import check | Planned |
| B06 | A1 | Validate the target allocator and memory limits | B05 | Measured high-water mark and controlled out-of-memory exit | Planned |
| B07 | A1 | Validate time, panic, CPU feature and context assumptions | B05 | Verified monotonic source, panic path and justified SIMD/FPU use or disablement | Planned |
| B08 | A1 | Boot the selected experiment in the correct Ring 3 slot | A03, B03, B06, B07 | Exact QEMU boot receipt; unchanged PID4 and authority inventory | Planned |
| C01 | A2 | Implement the minimal native Slint platform/window adapter | B08 | One bounded client window; bridge tests for initialization and redraw | Planned |
| C02 | A2 | Wire the existing event loop to redraws and timers | C01 | Timers advance from real ticks and idle route waits/yields | Planned |
| C03 | A2 | Render the deterministic panel and button in software | C01 | Target render test confirms expected states using embedded assets | Planned |
| C04 | A2 | Convert client pixels to the verified native canvas format | C03 | Exact channel/opacity/stride tests and an endianness test | In progress |
| C05 | A2 | Publish the first frame through the existing PID4 pipeline | C04 | Frame receipt and live QEMU screenshot; no second compositor | Planned |
| C06 | A2 | Map the broker's authorized keyboard events | C02, C05 | Tab/focus and one keyboard activation verified in QEMU | Planned |
| C07 | A2 | Map focused pointer events and client-local coordinates | C02, C05 | One physical click changes the same visible component state | Planned |
| C08 | A2 | Preserve receipt and exact-head reproducibility | C06, C07 | Build command, run IDs, serial, raw frames and deterministic assertions indexed | Planned |
| D01 | A3 | Verify unrelated clients receive no leaked input | C08 | Background Terminal draft and app focus unchanged | Planned |
| D02 | A3 | Cancel incomplete gestures on focus and input loss | C08 | No duplicate activation or stale pressed state after recovery | Planned |
| D03 | A3 | Check rejected updates preserve the last accepted frame | C05 | Existing invalid-request rules retained; rejected publication leaves exact prior pixels | Planned |
| D04 | A3 | Verify client exit or restart preserves desktop health | C08 | Normal shell stays usable; no stale surface or focus | Planned |
| D05 | A3 | Measure software drawing and upload budgets | C08 | Record CPU frame/update costs, memory and input latency on pinned QEMU | Planned |
| D06 | A3 | Evaluate clipping and partial damage after full redraw proof | D03, D05 | Proof of bounded updates or explicit decision to keep full redraw | Planned |
| D07 | A3 | Prove opt-out and ordinary desktop regressions | D01, D02, D03, D04 | Normal Files/Terminal boot, input and shutdown pass without Slint | Planned |
| D08 | A3 | Qualify the checked PR and exact merged revision | D05, D06, D07 | CI receipts and artifacts for the distinct PR and main SHAs | Planned |
| E01 | A4 | Define Home Canvas UI tokens and component states in Figma | A04 | Editable design includes contrast, hover, focus, pressed and disabled states | Planned |
| E02 | A4 | Export versioned tokens and reviewed assets into the repo | E01, B03 | Schema, asset hashes, provenance and generated/native value parity | Planned |
| E03 | A4 | Select a single Home Canvas pilot surface and fallback | D08, E02 | Decision compares migration value, support limits and rollback | Planned |
| E04 | A4 | Implement the pilot using existing desktop integration | E03 | Interactive route using real state; keyboard and pointer parity | Planned |
| E05 | A4 | Verify viewport, focus order and visual accessibility | E04 | Minimum viewport examples, keyboard walkthrough and contrast checks | Planned |
| E06 | A4 | Ship the pilot with measurable opt-in/promotion criteria | E05 | Exact-main evidence, owner and rollback test; default remains explicit | Planned |
| E07 | A4 | Define Orbit reuse and Ops Plane headless boundary | E03 | Shared interface inventory and dependency isolation check | Planned |
| F01 | A5 | Benchmark tiny-skia for a defined vector drawing gap | D05 | Pinned no-std/alloc feasibility, visual parity and comparative measurements | Planned |
| F02 | A5 | Decide whether to retain, integrate or defer tiny-skia | F01 | Evidence-backed decision; no duplicate always-on renderer | Planned |
| F03 | A5 | Design the future GPU backend and submission interface | D08 | Separate architecture, target hardware list, resource/lifecycle boundaries | Planned |
| F04 | A5 | Prototype WGSL validation and software fallback behavior | F03 | Pinned toolchain, deterministic fixtures, CPU fallback kept functional | Planned |
| F05 | A5 | Qualify GPU output on supported physical hardware | F04 | Device/driver-specific display and recovery evidence; QEMU alone insufficient | Planned |
| R01 | Audit | Perform later evidence audit with a pinned baseline | D08 | Record actionable findings, checked revisions and blockers; no completion by merge alone | Planned |

C04 starts with the [native software pixel adapter](SOFTWARE_UI_PROBE.md). The adapter module is implemented; Slint integration and real PID4/QEMU evidence are still required to verify C04.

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

Start with the source baseline, freestanding build and version/feature inventory. If Slint cannot run against the existing runtime, mark the relevant rows blocked and record the precise missing capability. Do not change the kernel ABI or promote a substitute to “verified” from host evidence. Audit row R01 is intentionally left for later.
