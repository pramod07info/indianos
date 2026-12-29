# IndianOS Ring 3 graphics architecture

**Status:** Selected integration architecture. The bounded PID2 Slint lab and opt-in PID4 Settings card pilot have exact-revision QEMU evidence; general application-toolkit compatibility and production promotion remain unverified. See the [dated evidence audit](GRAPHICS_TASK_LEDGER.md#2026-12-27-evidence-audit) for the measured scope and unresolved gate criteria.
**Reference baseline:** IndianOS main at [`7e2bf209efe487999d2ac057325509b6176f5ef9`](https://github.com/pramod07info/indianos/commit/7e2bf209efe487999d2ac057325509b6176f5ef9).  
**Companion:** [Implementation and evidence ledger](GRAPHICS_TASK_LEDGER.md). This document defines the architecture; the ledger does not change M1 gate acceptance.

## 1. Decisions and boundaries

| Layer | Direction | Adoption rule |
|---|---|---|
| Kernel and userspace integration | Rust | Preserve the existing Rust kernel, process model and Ring 3 desktop. |
| Application UI | Slint | Candidate. Prove a custom platform adapter, freestanding target build and live input before adding it to normal boot. |
| 2D | Existing renderer is the default; evaluate tiny-skia | Keep Slint's software renderer as the first client-side experiment. Compare tiny-skia only for specific missing vector drawing needs; do not add a second always-on painting stack. |
| Composition | Existing PID4 userspace compositor | Extend the current shell/compositor. Do not introduce a second window server or give apps compositor privileges. |
| GPU | WGSL at a later stage | WGSL is the shader language, not a driver, runtime or proof of GPU availability. Keep CPU rendering as a fallback. |
| Design | Figma | Use prototypes and a versioned token/asset handoff; Figma is not a runtime dependency. |

Home Canvas is the everyday desktop and the first integration target. Orbit can reuse the same compositor, controls and design tokens for developer workflows. Ops Plane is a headless server edition; it must not acquire a dependency on the graphical session. Windows-friendly interaction does not imply Windows app compatibility. Native app compatibility layers, a new compositor, GPU enablement and physical hardware qualification are outside the first proof.

## 2. Current path and ownership

The current startup contract recognizes PID2 Files, PID3 Terminal and PID4 Compositor. PID1 brokers startup and existing application/lifecycle routing. PID4 owns desktop presentation and shell policy (window position, focus, chrome and composition). The kernel remains responsible for hardware access, process isolation, ownership checks, checked copies and authorized framebuffer presentation. Existing native clients already upload bounded pixels from their own address spaces.

```text
Input device -> kernel -> existing desktop input route / focus policy
                         -> focused, authorized Ring 3 client
Figma -> reviewed tokens and assets -> .slint + Rust client
                                      -> IndianOS platform adapter
                                      -> software raster into client buffer
                                      -> checked kernel surface upload
                                      -> existing PID4 composition -> framebuffer
```

The [pixel protocol](../rust/kernel_core/src/pixel_protocol.rs) is the source of truth for wire format and limits. The checked canvas path currently uses 320 × 240, four bytes per pixel (307,200 bytes used before guard pages), bounded stride and page-aligned storage. The wire parser accepts window IDs 1 and 2, and the current PID mapping authorizes PID2 and PID3 respectively. **There is no evidence that a new process can simply register a third window.** See the [startup join](../userland/rust/src/ui/shared/desktop_startup.rs), [the current userspace manifest](../userland/rust/Cargo.toml) and [the desktop QEMU harness](../tools/test_normal_desktop_qemu.py).

For the first QEMU-only proof, run an explicitly selected diagnostic build of an existing authorized graphical client slot, preferably a PID2 build variant that keeps Files identity/startup and normal Files behavior outside the diagnostic screen. Give Slint no access to Files handles, raw input, PID4 presentation or unrelated syscalls. Record the actual permissions of the process separately from narrower adapter use. Keep the normal binary/default path unchanged. If lifecycle or ownership constraints make that experiment infeasible, stop and document the exact missing contract. A general app slot, new ABI or new permission needs a separate reviewed design and is not implied by this architecture.

The first-party [native shell icon set](icons/README.md) is a host-built asset
path for the existing compositor, not a new renderer or app protocol. The
guest receives statically compiled monochrome masks and paints them in
its existing scanline pass. SVG parsing remains on the build host.

## 3. Client adapter and frame lifecycle

- **Build time:** Reproduce the current freestanding ELF build first. Compile `.slint` files and embed a redistributable minimal font/asset set at build time. Pin versions and target features in the experiment only. Inspect the target dependency graph, linker output, symbols, CPU features and licensing separately from host tooling. Do not assume Linux, libc, a window-system backend, filesystem fonts, network access, threads, or Rust `std`.
- **Runtime:** Keep a single UI event loop in the client. Evaluate the upstream custom Slint `Platform`, software renderer and minimal window adapter. Verify allocator bounds and failure behavior, time source monotonicity, redraw/timer delivery, panic/exit behavior and the current x86 floating-point/SIMD context contract. An absent primitive is a blocker, not a reason to fake timing or broaden permissions.
- **Input:** Translate only the existing broker-authorized events into window-local pointer coordinates, mapped key events and focus changes. Clip to the client rectangle. Preserve keyboard-only navigation; cancel a pending press/drag on focus loss or input loss. A complete pointer press/release or mapped keyboard action activates the demo button once. Check that Terminal drafts and unrelated app input stay unchanged.
- **Presentation:** Start with one registered buffer and a complete bounded redraw; add damage tracking only after correctness. Convert software output explicitly into the existing accepted pixel representation (verify channel order, opacity and stride against source and QEMU). Clip and bounds-check before publishing. PID4 composites the accepted surface with existing focus, z-order and clipping. A rejected publication must leave the last accepted frame intact; never hand raw framebuffer access to the client.
- **Resources:** Budget against the actual current canvas, record peak allocator use, render/publish time and input-to-visible latency on pinned QEMU settings. Use representative idle and repeated-input runs and include methodology. Baseline measurements precede promotion thresholds; no current performance target is claimed met. Use a bounded event queue or existing bounded routing and avoid an idle busy loop.
- **Recovery:** The experiment is opt-in and can be removed without touching the normal desktop. A render or resource error should stop the experiment without taking down the compositor or other apps. Test service restart/input recovery and confirm no stale surface or focus survives where the current lifecycle clears it.

## 4. Acceptance gates and rollout order

| Gate | Required evidence to leave the gate |
|---|---|
| A0 Architecture | Source references and current limits are documented; reviewer can identify which components are existing, experimental or future. No dependencies or permissions are changed by this design. |
| A1 Target viability | Pinned package/configuration builds a freestanding artifact with reviewed dependencies and licenses. Loader enters the real Ring 3 experiment; no weak stubs mask missing functionality. |
| A2 Interactive software proof | Exact-head QEMU boots the normal desktop with an opt-in lab build. A Slint-generated panel appears through the **same** PID4 pipeline, then changes deterministically when operated with keyboard and pointer. Preserve genuine screenshots, serial, commands, build/run IDs and assertions; a host preview is not proof. |
| A3 Hardening and fallback | Verify focus/input isolation, rejected or stale frame preservation, resource limits, restart/fallback, and unchanged default Files/Terminal/desktop CI. Record exact PR and main results separately. |
| A4 Product pilot | With A1–A3 proven and packaging, accessibility and performance evidence reviewed, pick one Home Canvas surface. Keep native fallback until defined exit criteria are met. Orbit and server work stay separately scoped. |
| A5 Optional extensions | Adopt tiny-skia only if an exact-target evaluation beats the existing path for a defined need. Design the GPU/userspace submission model separately before executing WGSL on supported hardware. Neither is a dependency of the software proof. |

A gate is not accepted by a PR merge, a mockup, or a screenshot alone. Mark the toolchain/feature selection **blocked** if it cannot build or execute on the target and retain the existing renderer. Do not interpret QEMU evidence as hardware qualification. This new ledger is not an alternate M1 progress tracker.

## Edition boundaries: Home Canvas, Orbit and Ops Plane

The three names are distinct product scopes, not three currently shipping
images. Retain the current Home Canvas native desktop as the working
graphical baseline. Do not introduce an alternate compositor for Orbit,
or load graphical services just to start a headless Ops Plane process.

| Existing implementation | Reuse in future Orbit | Isolation for Ops Plane |
|---|---|---|
| PID4 window/focus/drag policy and framebuffer composition, `userland/rust/src/ui/shell/desktop_window.rs` | Same Ring 3 compositor; developer views request existing bounded surface/window policy rather than owning framebuffer or raw input. | Excluded from stock console runtime. No mandatory PID4 or framebuffer session. |
| Shared native theme tokens, icons, keyboard/pointer focus, command index, accessibility and layout in `userland/rust/src/ui/shell/` | Reuse these controls and rendering primitives; workspace/editor/debugger domain state belongs to separate authorized user processes. | Do not depend on visual tokens, pixel renderer, launcher or Slint. Any future remote management interface is a separate service. |
| Native Files PID2, `ui/files/`, and shared verified Files geometry `ui/shared/files_browser_layout.rs` | Existing read-only listing/preview/navigation controls can be shared, but developer project writes need an explicit broker-authorized capability, not more Files authority. | No graphical Files client required. Reuse underlying authorized filesystem access only where the service needs it. |
| PID3 Terminal and Notes (`ui/terminal/`, `ui/notes/`), private draft/history and explicit broker handoff | Build on the existing terminal line and draft/confirmation model; a future compiler/debugger is a separate user task with real tools and result receipts. | Console bootstrap and future authenticated service commands use independent processes; desktop Terminal must not be a server dependency. |
| PID1 native startup, broker and exact route handoff (`ui/shared/desktop_startup.rs`, `ui/shared/desktop_launch.rs`, `ui/terminal/terminal_broker.rs`) | Keep service lifecycle and permission mediation with PID1, not workspace UI or AI suggestions. | The current `normal-init` console profile is a separate single-process starting point, not yet a production service supervisor. |
| R019/R030/R034 workstation primitives and opt-in `test-r041-workspace` | Existing bounded kernel-side experiments are an inventory for later Ring 3 integration; do not rebuild their algorithms as decorative UI or present them as compiler/debugger binaries. | Do not pull in an experimental workstation or graphical test feature as a default dependency. |

The current Make edition selector accepts only `auto`, `desktop` and
`console`; the named future product scopes are not invented build flags.
An explicit desktop selection creates the four-service native image with
its selected-volume policy. `EDITION=console` resolves the normal console
bootstrap and produces an init-only archive, not a server product. Both
optional Slint graphical profiles reject console even when a selection
path is supplied. The normal-init userland manifest has no registry
dependencies; the optional Slint dependency graph belongs to its separate
experimental manifest. The kernel normal-init feature closure does not
include normal-desktop or any experimental Orbit/Slint feature.

The stock-console isolation check in `tests/test_desktop_boot_profile.py`
now examines the real Make image recipes and verifies that no desktop
service, selection broker preflight, extra service entry, or Slint build is
introduced. These are build-boundary checks, not a proof of an Ops Plane
server workload. A later server qualification must boot the explicit
headless image through its real lifecycle, verify service ownership,
permissions, networking, persistence/recovery and absence of graphical
dependencies. A later Orbit qualification must use the normal Ring 3
compositor and demonstrate actual editor/toolchain/session functionality
through real user tasks. None of the boundaries waives the kernel or GPU
gates, or permits general Windows, Linux or macOS binary compatibility
claims.

**2026-12-29 local boundary evidence:** On the current source derived from
the repaired #1094 tree, the complete stock-console Make profile was
dry-run without changing its boot selection. All 19 profile tests passed.
With Rust 1.96.0 and `x86_64-unknown-none`, the real
`make initramfs BUILD=build/console-boundary-evidence EDITION=console RUST_CORE=1`
built and packed an exact 22,041-byte INDRAM01 archive. Independent
parsing proved it contains exactly `/bin/init`, byte-for-byte the built
native init ELF, not a hidden desktop service or selection payload:

- initramfs SHA-256 `67d221675598ae24aa751f7cdc175995b8282c1c8aaf49d4c3072f92eeff1b1a`;
- normal-init ELF SHA-256 `bcb21ee1a413472a4f7130463f5f3b30aa923b4056ded28b0be18cda94f27bf2`;
  two load segments, 20/128 image-plus-stack pages, zero unresolved imports;
- freestanding release kernel static archive using the console feature
  flags emitted by Make, SHA-256
  `f1d159cb82ddbed5da2eac7e3fd31d0f1c97b7ebd8738eef1a070f320078e591`.

This is a real native build and archive check, not a linked bootable ISO
or physical server test; the local environment did not provide the kernel
linker/QEMU. Exact-head CI still must verify the production image and guest.


## 5. Upstream references

- [Slint software renderer and window adapter](https://docs.slint.dev/latest/docs/rust/slint/platform/software_renderer/) and [custom platform / embedded guidance](https://docs.slint.dev/latest/docs/rust/slint/docs/mcu/). These APIs suggest an approach to test; they do not establish IndianOS support.
- [Slint Cargo feature catalog](https://docs.slint.dev/latest/docs/rust/slint/docs/cargo_features/). Validate the precise release and feature set before pinning.
- [tiny-skia feature list](https://docs.rs/crate/tiny-skia/latest/features). Evaluate the actual target dependency closure, not just the advertised features.
- [W3C WGSL specification](https://www.w3.org/TR/WGSL/).


## Acceptance runtime scheduling (not a UI performance claim)

The completed [exact-main #1064 combined retry](https://github.com/pramod07info/indianos/actions/runs/52105147832/job/161208813028)
recorded the initial healthy desktop at 17:26:31 UTC (started 16:06:00),
the cold readback at 17:30:03, and the full independent healthy preview
repeat at 18:50:37. Both full healthy boots took about 80 minutes each,
before the remaining recovery scenarios. This is measured CI runtime,
not guest input latency or a claim of hardware performance.

The normal-desktop workflow may explicitly opt into overlapping the
independent repeat with the unchanged sequential persistence pair.
It admits this scheduling only with at least three effective runner CPUs
and two GiB available memory; otherwise the original sequential run is
used. The repeat runs the identical complete healthy desktop test in a
separate process, from exclusive fresh selected storage, with independent
serial/monitor sockets and evidence paths. The parent retains its exact
log and requires a successful exit, a fresh completion receipt and the
same GPT guard before starting the remaining sequential recovery cases.
Either failure fails the same required job, with no fallback retry or
loss of evidence. Neither QEMU command, guest deadline, individual test,
gate receipt, job timeout nor artifact scope is reduced.

The potential wall-time gain is the overlap of the independent ~80-minute
repeat; actual concurrent CI results and runner resource measurements,
not this estimate or host scheduling controls, establish the benefit.

## Native scanline rendering efficiency

The existing PID4 native renderer now skips shell paint operations whose
vertical bounds cannot intersect the current scanline. It preserves
the original stacking order and visible-client scanline callback order;
it does not cache client surfaces, alter framebuffer ownership or change
the frame/input protocol. The opt-in Slint path retains the reference
paint policy. This is CPU-side work reduction, not a GPU integration.

A host-only before/after comparison against the preceding exact source
tree rendered 357 distinct native frames across 640 × 480 and 1280 × 800.
Each was compared pixel-for-pixel with blank RGB, patterned RGB and
patterned BGR client surfaces. Callback order and the existing glyph
assertions were unchanged. An in-tree regression also compares the two
policies across normal and high-contrast layouts and pointer/focus aids.

Illustrative host timing (median of five alternating batches, 15 full
render passes per sample, same synthetic client surfaces; milliseconds):

| Surface | 640 × 480 before → after | 1280 × 800 before → after |
|---|---:|---:|
| Desktop | 0.452 → 0.426 | 0.706 → 0.522 |
| Apps | 0.561 → 0.443 | 0.877 → 0.649 |
| App Search | 0.568 → 0.495 | 1.073 → 0.668 |
| Command Palette | 0.969 → 0.665 | 1.640 → 0.926 |
| Status Tray | 0.570 → 0.469 | 0.749 → 0.584 |
| Dock Quick Actions | 0.561 → 0.470 | 0.779 → 0.598 |

These are isolated host raster measurements, not QEMU guest frame times,
input-to-visible latency, release performance guarantees, or a replacement
for the existing physical-input, cold-boot and recovery acceptance checks.
Exact-head CI still must verify the real guest.

### Native Screen Check full 8-bit ramp samples

The existing native Tones and RGB pages include exact 256-level
grayscale and independent red/green/blue ramps. Each numeric level maps to
one framebuffer column, with no interpolation or theme-derived values. The
six original reference swatches and geometry/focus checks remain. Host tests
check every level and both RGB/BGR channel orders at both supported sizes
and in High Contrast. Existing physical QEMU captures now assert all ramp
pixels as well as the prior reference swatches. This is a diagnostic sample,
not monitor calibration, GPU capability detection, or physical color accuracy.
The native Ends page adds near-black values 0, 1, 2, 4, 8, 16 and
near-white values 239, 247, 251, 253, 254, 255 in twelve distinct patches.
Keyboard and pointer entry preserve existing settings, active window and
geometry; the four lower navigation labels fit the reading aid. The
host renderer checks all 43 pixels across each patch at both sizes, both
channel mask orders and in High Contrast. The corresponding real guest
assertions require the exact-head QEMU run before qualification.
The separately bounded opt-in Slint pilot retains its existing patterns.

### Early cross-language shell pixel contract

The combined reliability workflow now compiles a small **host-only**
fixture around the production `desktop_window::Manager` and scanline
renderer, exercises real shell control messages, and runs the same Python
pixel oracles used by the full physical QEMU harness. Both 640×480 and
1280×800 use fixed, explicitly synthetic client geometry and blank client
surfaces. Review headers, empty saved maps, recipe swatches and RGB tokens,
Recent/Favorites (including priority), Screen Check ramps, exact Data Size
transfer and overlap details, and status pin application are checked
before building/running the expensive QEMU journey. In particular, the
separate layout title/session/map-control fields and stored wallpaper vs
shell colors prevent the earlier screenshot-oracle mismatches from going
undetected in host preflight. Temporary host PPMs are not published as
guest artifacts. No existing physical-input, guest frame, storage,
lifecycle or exact-head check is removed or relaxed.


### Verify selected native screenshot provenance after a build

For a completed normal desktop artifact, obtain the exact checked-out revision
and archive SHA-256 independently from the workflow artifact metadata.
Run `python3 tools/audit_native_capture_archive.py --archive FILE --revision
SHA --sha256 ARCHIVE_DIGEST --capture desktop-0-SCENARIO.ppm` (repeat
`--capture` for up to 40 distinct primary captures).

The auditor verifies the archive digest, unique primary G4 receipt and exact
revision, selected boot's actual lifecycle and frame-publication records,
primary capture paths, valid raw P6 dimensions and unique RGB hashes.
It rejects preview-repeat paths, mixed revisions, mismatched geometry and
identical selected pixels rather than passing them off as different UI
screens. It returns per-capture raw and RGB SHA-256 values for lossless
conversion and delivery. This is a targeted offline replay of selected
captures, not a full archive CRC or semantic pixel audit; it does not
run QEMU or award new gate or hardware qualification. The genuine
`392b764be4b629ec543befa4a72ddcd3737ed9b4` merged-main #1080 artifact
replayed successfully for the six previously delivered UI screenshots
(Dock Recent/Status, Data Size TiB, layout Arrange, edge gaps, snap X).
The new host negative controls run alongside the existing acceptance
suite without adding guest input or removing any guest check.

### Native label clipping cost (host measurement)

The native fixed-width text renderer now clips an entirely visible label once,
then paints each 12-pixel cell's five two-pixel ink regions. It preserves both
blank spacing columns and transparent glyph pixels; any clipped label uses
the previous per-ink clipping path. The opt-in Slint build is unchanged.
An independent pixel baseline checks every byte glyph, empty and oversized
labels, both clipping edges, zero-width/narrow rows, and off-row coordinates.
The production host shell fixture also produced 104 byte-identical PPMs
before/after at 640×480 and 1280×800; ordinary shared glyph oracles still pass.

An optional host-only benchmark mode runs 24 full raster sweeps per each
of 52 fixture screens at each viewport, with blank synthetic clients and no
screenshot I/O in the timed loop. Compile `tools/native_shell_pixel_contract.rs`
with the same Rust 1.96.0 `-O` flags in both pinned trees (copy the identical
fixture to the prior tree for comparison), run the executable with an existing
output directory and `--benchmark`, and sum the reported nanoseconds by
viewport. Five alternating before/after samples on the same cloud executor
gave median totals of 0.432 → 0.413 seconds (compact, about 4%) and
0.804 → 0.728 seconds (wide, about 9%). An earlier per-glyph clipping
experiment did not consistently improve both sizes and was discarded.
The measured comparisons were host-only and runner load varied; no QEMU
wall-time or physical latency improvement is claimed. All guest acceptance
checks and framebuffer ownership/IPC remain unchanged.


### Native title-band and grid scanline work

The native compositor now avoids title actions, tile-layout calculation,
title icons and focus treatment on window-body rows. The exact 35-row
title envelope includes every title control; shadow and body rendering
keep their original order, even if a short test window's shadow falls
inside the title band. Client callback order and content are unchanged.
Vertical grid-only rows visit just every 32nd or 64th pixel instead of
testing a modulo at every column. Horizontal lines still blend every
pixel. Host comparisons against the unculled title paint and original
grid traversal check exact bytes at both viewports, including alternative
channel packing, reserved bits, contrast, enhanced title aids, tiling and
short/minimized windows. No performance threshold or actual guest timing
is claimed until measured on a real guest. The opt-in Slint path is
unchanged.
