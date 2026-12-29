# Opt-in Slint guest panel

This is a lab-only rendering fixture, not a Files replacement for users or a
new compositor. An explicit disposable desktop build places the probe in the
existing PID2 image slot. It uses window 1's established IPX1 transaction with
one guarded page, ordered scanlines, and a single commit. The kernel ABI and PID4 rendering path are unchanged. Only the opt-in
PID4 build adds bounded client-origin information to its existing reply. The default desktop remains offline
and dependency-free; the probe has its own Cargo package and lockfile.

One 160 × 64 panel exercises Slint's software line renderer. Enter or a
completed primary click on its left tile toggles the same Slint component
property. The opt-in PID1 broker routes only focused, non-modal activation.
It obtains client origin from the sequence-checked PID4 reply. Pointer
activation requires press and release in the same target; leaving the target
or changing focus cancels it. PID2 accepts only bounded messages from PID1,
dispatches normal Slint events and commits a complete redraw before replying. Colors are
converted to the native opaque pixel representation. Separate, non-Slint
shell decorations keep PID4's existing startup pixel contract intact; the
QEMU oracle only verifies the independent Slint rectangle. The fixture does
not wire Files operations, text entry, hover, general animations, or wall-clock time. Its
bounded reclaiming arena supports repeated event-driven redraws. It cannot be shipped or used with real
data; no binary or ISO is published by the workflow.

## Reproduce

With the standard IndianOS image and QEMU dependencies installed:

```sh
rustup toolchain install 1.96.0 --profile minimal --target x86_64-unknown-none
cargo +1.96.0 fetch --locked --manifest-path experiments/slint-panel/Cargo.toml --target x86_64-unknown-none
# Include host-side metadata needed for the fresh-cache feature audit.
cargo +1.96.0 tree --locked --manifest-path experiments/slint-panel/Cargo.toml \
  --target x86_64-unknown-none -e features,no-build > /dev/null
mkdir -p build/slint-panel-fixture
cargo +1.96.0 run --locked --offline --release --manifest-path tools/rust/Cargo.toml \
  --features desktop-fixture --bin indianos-desktop-fixture -- \
  --output "$PWD/build/slint-panel-fixture/volume.raw" \
  --selection-output "$PWD/build/slint-panel-fixture/volume.bin"
make desktop-image CARGO='cargo +1.96.0' DESKTOP_BUILD=build/slint-panel-image RUST_CORE=1 DESKTOP_SLINT_PROBE=1 \
  DESKTOP_VOLUME_CONFIG="$PWD/build/slint-panel-fixture/volume.bin"
```

Use `cargo` without `+1.96.0` as the explicit Make override if the default
toolchain is already 1.96.0; the Slint recipe pins its own toolchain. See the
[dedicated workflow](../../.github/workflows/slint-panel-experiment.yml) for the
exact smoke command. It requires an authenticated PID2 publication, later
PID4 presentation, repeated physical keyboard and pointer activations, exact
state pixels, outside-target/drag/focus-loss rejection and a revision receipt.
It also leaves an unsent CAT A draft in the real PID3 Terminal, transfers
focus to the opt-in PID2 panel using the physical dock, activates the panel
with Enter and a pointer click, and returns to Terminal. The exact command
line pixels must match and no Terminal input acknowledgment may have arrived
during those Slint actions. The draft is then canceled without submission.

The same six existing keyboard/pointer actions now retain a performance
observation in each independent boot's `receipt.json`. Every observation
includes the exact validated frame SHA-256 and the native PID4 cycle,
transport-call and pixel records observed in the fresh serial window.
Host monotonic nanoseconds are recorded from monitor dispatch (Enter or
pointer release) to verified guest action/publication receipts and to the
verified framebuffer capture. The pointer capture includes pointer parking;
the observations include monitor, polling, scheduler and capture overhead.
The nearby parking target (240,218) is outside the complete 160×64 panel
region, preserving every screenshot assertion while avoiding the old far-edge
mouse journey. Its coordinates are retained in the receipt. Capture timings
from different parking paths must not be interpreted as compositor speedups.
They are **not** isolated guest input latency, pure Slint rendering time, or
physical-hardware benchmarks. No timing cutoff replaces the original
physical input, rejection or exact-pixel assertions, and each measurement
requires a full-sized frame and a matching capture. Compare samples only
from precisely identified runners/builds; do not treat elapsed time as a
promotion criterion until a guest-side measurement protocol is qualified.


The opt-in components are repo-authored shapes, without Slint text or image
items. The previous software-resource mode nevertheless generated an unused
host-selected bitmap font. The pinned shape-only build now uses EmbedFiles
and rejects generated text/image items, font registration, and embedded
asset payloads. Native PID4 remains responsible for shell labels. See the
[build inventory and resource evidence](BUILD_INVENTORY.md) for the measured
ELF reduction, exact host raster comparison, and unresolved license decisions.
A future text or image surface must establish deterministic asset provenance
and an appropriate software/runtime integration before expanding this guard.
The experiment remains opt-in and is not a distribution approval.


## Timed update Lab module

Add `DESKTOP_SLINT_TIMERS=1` alongside `DESKTOP_SLINT_PROBE=1` and run the
QEMU harness with `--timed`. This independently gated, QEMU-only profile
shares the existing validated supervisor xAPIC mapping with the PS/2 setup
and starts the calibrated 100 Hz source without enabling user preemption.
Only PID1 and PID2 can read delivered monotonic ticks with the zero-argument
experimental call. There is no clock capability in the default build.
Startup and teardown use the verified timer arm/stop lifecycle. A clock
tick is not calendar time or a count of scheduler dispatches.

Before the interaction journey, the timed lab deliberately holds bounded
4 KiB allocations in the live PID2 allocator until a fallible allocation
returns null. It checks the held block sentinels, releases the blocks,
requires exact original allocator occupancy, retries an allocation and
requires the same occupancy again. The harness requires exactly one
recovery marker before the panel readiness marker and then runs the
unchanged physical input, full-pixel and timer journey on that same
process. This is a direct allocator exhaustion/recovery probe, not a
forced Slint allocation panic, controlled process exit or PID4 restart.

In the timed lab only, X requests a deliberately rejected update to the
existing PID2 canvas. A visibly different row is staged in a two-row
transaction; duplicate row, invalid alpha, incomplete commit and stale
token operations must be rejected. The accepted frame is then presented
again by PID4, with no replacement Slint draw. The physical guest test
requires a fresh rejection receipt, compares every pixel in the actual
160 × 64 client before and after, then exercises normal input and timers.
This uses the existing guarded page and token protocol without enlarging
the kernel API or adding an ordinary desktop shortcut.

Press T in the focused panel to arm or cancel a Slint one-shot. The magenta
strip means pending, white means complete and the cyan background means
canceled. PID1 checks the trusted clock only while a deadline is active, and
PID2 blocks in IPC without polling the device. The Slint timer retains its
own deadline using the guest monotonic clock. A late wake coalesces into one
callback and one atomic redraw, and a canceled callback cannot affect a
subsequent interval. The dedicated QEMU harness requires two completions
separated from their trigger by at least 250 delivered guest ticks, a canceled
interval, all PID4 pixel states, and verified shutdown clock quiescence.

## Separate PID4 Settings pilot

Use `DESKTOP_SLINT_ABOUT=1` with an explicitly selected desktop image instead
of `DESKTOP_SLINT_PROBE`. This builds an alternate **PID4** executable from the
existing native compositor source. Unlike the PID2 lab, it retains the real
Files and Terminal binaries. The first About visit on the unmodified Crystal
Light theme uses the Slint software renderer for the identity card; native
text, live resolution, input, focus, Back, Release Scope and Help are retained.
The default desktop and other palettes or accessibility overrides always use
the native About. If Slint's setup or initial drawing returns an error, the
native card still renders; this is not recovery from a crashed process.

Settings → Shortcuts adds a Slint key-hint strip for Tab, Enter and closing
the panel. The existing topic buttons, practice page, Back and focus rules
remain native. Nondefault styles, palettes and accessibility settings retain
the native Shortcuts hint.

Display and Windows adds an opt-in Slint status card around the live resolution
and theme. The text, tiling, centering, focus and Back remain native. The
default image and nondefault accessibility settings still use native Display.

The same adapter and bounded row table render all three cards on first use. Their
row maps share deduplicated scanlines, with each row encoded as up to sixteen
exact RGB565 color runs. The compact static table replaces the full-color
300-pixel table without changing colors, alpha, dimensions or the 32 KiB
reclaiming heap. The 4 KiB-aligned heap arena is stored separately from its
allocator metadata, avoiding whole-page struct padding. Every row must cover the full width; an incomplete or overly
fragmented row rejects that card and uses the existing native fallback.
Reopening or switching cards is allocation-free. The existing compositor
alone presents the full frame. No additional process,
syscall, GPU, font, or app permission is required. The compositor uses a
32 KiB reclaiming Slint heap and the stock 128-page image+stack limit. The
dedicated workflow verifies both viewports, physical keyboard entry/exit,
repeated heap occupancy on all three cards and after switching, exact card colors
and native labels, native Input Practice and High Contrast, stock Files and
Terminal, and unchanged storage. The tested scope is QEMU; this flag does not
make Slint a production toolkit or license its distribution.

The guest evidence records **ordinary card** peak Slint arena usage and
cold/warm Display frame cycle counts. Cold counts include preparation of
all cards, the explicit allocator-pressure test below and composition, not
input-to-screen latency or a hardware performance claim.

### Controlled PID4 allocator-pressure evidence

Only this opt-in test pilot runs a one-time fallible allocation pressure
probe while the real Slint platform and Settings component are live,
before rendering their three cards. It reuses the existing PID2 bounded
probe: hold no more than sixteen 4 KiB blocks, require a rejected extra
allocation, verify allocated block endpoints, release every successful
allocation, require exact original heap occupancy, and retry a fallible
allocation. The test does not deliberately panic, synthesize an allocation
failure, add a syscall or change the native compositor. Failure selects
the existing native fallback; the real Slint acceptance cannot pass.

The first committed card frame publishes a separate `allocator pressure`
receipt containing live occupancy, reclaimed occupancy, pre-probe ordinary
high-water and deliberate stress high-water. A completely full 32 KiB arena
is valid for the stress peak, but exceeding it is not. The ordinary frame
peak resumes from its previous measured value and deliberately excludes
test pressure; the actual stress peak is retained independently, not
discarded. The guest harness requires one successful receipt on the healthy
journey and one for **each** PID4 incarnation in the actual replacement
case. It also requires real card pixels and unchanged Files/Terminal
checks after the probe. The offline replayer verifies the fields and
first-frame binding; the updated CI requires pressure evidence at both
viewport sizes, while older receipts remain replayable without claiming
it.

Local validation of the pinned real linked-list allocator in a 32 KiB
host arena preserved live contents and occupancy at five different live
sizes, including an exactly full stress peak of 32,768 bytes. The target
release ELF is within 125/128 image-plus-stack pages. These are host
allocator/compile checks, not a guest result: real Slint component and PID4
replacement acceptance still require the new exact-head QEMU receipts. This
does not establish recovery from arbitrary infallible allocation failures,
an interrupted active gesture, or production Slint readiness.


### Independently verify a downloaded timed-lab artifact

For the exact completed run, use the SHA-256 GitHub reports for its artifact
ZIP and the full workflow head SHA:

```sh
python3 tools/audit_slint_panel_artifact.py artifact.zip   --revision "$EXACT_HEAD_SHA" --sha256 "$ARTIFACT_SHA256"
```

The offline tool checks the digest, both boot receipts, all 44 raw PPMs,
exact expected region pixels, serial lifecycle markers and action frame
metrics. It does not boot QEMU, check GitHub's actual run conclusion, or
turn PR evidence into merged-main or hardware qualification.

## Opt-in PID4 recovery evidence

The About-pilot harness retains its unchanged healthy read-only journey and
uses a second disposable GPT copy for a PID4-only replacement case. The
second case runs the existing G4 real page-fault, client incarnation and
guard checks, private-staging isolation and durable-shutdown journey on the
same opt-in Slint ISO. It opens and closes the actual About card before the
fault and after the independently verified fresh PID4 replacement; both
cycles must have the same bounded retained/peak heap, real card pixels and
native Files readback. The source fixture stays unchanged. The recovery
receipt indexes the separate serial, debugger, and framebuffer evidence.
This is a targeted D04 experiment, not proof of an interrupted active Slint
gesture or allocator panic, nor a production promotion. It must pass in both
real guest viewports before claiming the evidence.
