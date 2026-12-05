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
not wire Files operations, text entry, hover, animations, or a runtime clock. Its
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

The host compiler reads one repo-authored component with no fonts or external
assets. Slint 1.19.1 offers different license terms for distribution, including
an attribution condition for the royalty-free application license. A shipped
OS shell needs an explicit license decision; this local experiment makes
none. See [Slint license terms](https://slint.dev/terms-and-conditions).
