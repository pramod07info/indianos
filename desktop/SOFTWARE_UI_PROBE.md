# Native software pixel adapter

This self-contained adapter converts raster output into the existing 320 × 240
IndianOS native client canvas. It is the implementation slice of C04 in the
[Ring 3 graphics architecture](GRAPHICS_ARCHITECTURE.md). The adapter is
exercised in the desktop pixel test suite but is not called by the shipping
desktop. It does not link Slint or grant new permissions.

## Module contract

1. `Source::new` accepts opaque RGB888 triplets or logical RGB565 words and
   checks dimensions, sample stride, overflow, and buffer coverage. The last
   row may omit padding. BGRA, translucent pixels, and raw byte reinterpretation
   are outside this interface.
2. `Patch` describes a crop and a destination on the tightly packed native
   canvas. `apply_patches` accepts up to 32 patches and validates the entire
   batch before writing any pixel. Empty batches are allowed. Absent RGB
   coverage is not synthesized as transparency; opaque black is `0xff000000`.
3. Patches apply in slice order. Later overlaps win. The returned rectangle
   conservatively encloses all value changes made during the batch, excluding
   no-op writes; it is not a final-frame diff if later patches restore pixels.
   `None` means no value changed. Pixels outside the requested regions stay intact.
4. The module borrows caller-owned slices, allocates nothing, and performs no
   system calls. A future client must separately register its canvas, stage its
   complete render, and publish through the existing authorized path. A module
   error cannot partially change the private canvas, and module success does
   not mean that the kernel accepted a submission or PID4 displayed it.

## Verification and handoff

Run the existing tests, including RGB channel and opacity, full edges, padding,
overflow/truncation, all-or-nothing rejection, overlap order, no-op and damage:

```sh
rustc --edition=2021 --test userland/rust/tests/desktop_pixels.rs -o /tmp/indianos-desktop-pixels
/tmp/indianos-desktop-pixels
```

The existing GitHub desktop workflow also runs these tests and normal desktop
QEMU regressions. It does not exercise a Slint-rendered frame. Leave C04
**In progress** until the native integration yields the required evidence.
Next, complete the B01–B08 viability path: pin target dependencies and prove
freestanding Slint build and runtime; then wire its renderer to this module
and show a button working through PID4 in QEMU. Keep the default desktop
and its original renderer unchanged during the experiment.
