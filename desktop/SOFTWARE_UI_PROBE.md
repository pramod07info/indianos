# Native software UI probe

This is the first renderer-side implementation slice of the
[Ring 3 graphics architecture](GRAPHICS_ARCHITECTURE.md), starting ledger item
C04. It does not complete C04, link Slint, or change the default desktop.
The probe is not called by any production process. No new window, syscall,
allocator, compositor, GPU path or package is introduced.

## Contract

An experimental client can send one opaque RGB scanline span at a time to
`write_opaque_rgb_span`. It receives a tightly packed 320 × 240 native
surface from the existing pixel protocol. The adapter converts each sample
to `0xffRRGGBB` (including opaque black); it does not accept translucent
pixels or reinterpret renderer structs as native bytes. The scanline model
avoids allocating a second full canvas. Validation is complete before any
write, so a rejected span cannot leave half-written pixels. Registering the
canvas, publishing a dirty rectangle and displaying it via PID4 remain
separate steps subject to the existing rules.

## Reproduce the current checks

The existing desktop pixel suite includes tests for channel order, black
versus uncovered pixels, bounds, untouched neighbors, and exact edge behavior:

```sh
rustc --edition=2021 --test userland/rust/tests/desktop_pixels.rs -o /tmp/indianos-desktop-pixels
/tmp/indianos-desktop-pixels
```

The normal GitHub desktop workflow runs the same suite and its usual QEMU
boot/regression path. That QEMU path still runs the **unchanged** desktop and
does not show a Slint screen.

## Next compatibility step

Follow ledger B01–B08: pin the toolchain and candidate package features,
verify the target-only dependency closure, then link and boot an opt-in
freestanding client. The existing Makefile builds native UI ELFs for
`x86_64-unknown-none` with offline, no-default-features Rust and the userspace
linker script. Keep host UI compiler dependencies separate from target
features. Prove the allocator, real time source and input path before
presenting pixels through the existing PID4 compositor. Record target
build/runtime blockers; do not substitute a host preview or this conversion
test for native compatibility evidence.
