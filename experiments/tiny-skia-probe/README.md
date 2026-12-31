# Optional tiny-skia geometry probe

This is an isolated experiment for graphics ledger F01, not a new compositor,
default renderer, application slot, or dependency of the desktop or console.
It pins tiny-skia 0.12.0 (the version already present in the optional Slint
lockfile) with only its no-std floating-point feature. The probe library itself
is `no_std`; the benchmark driver is a host-only executable.

The gap under review is a bounded antialiased rounded selection plate.
The 320 × 240 RGBA buffer matches the dimensions of the existing bounded
client canvas for this experiment. The control compares a single opaque,
integer-aligned rectangle against a scalar row slice fill equivalent to
the native rectangle operation. The complete RGBA buffers must be identical.
The separate rounded path test checks exact interior ink, transparent
outside pixels, partial coverage, and guard bytes; it does **not** assume
that the native rectangular fill produces the same rounded geometry.

From the repository root, with the pinned Rust 1.101.0 toolchain, target
`x86_64-unknown-none`, and cached registry packages:

```sh
cargo +1.101.0 test --manifest-path experiments/tiny-skia-probe/Cargo.toml --locked --offline --release
cargo +1.101.0 build --manifest-path experiments/tiny-skia-probe/Cargo.toml --target x86_64-unknown-none --lib --locked --offline --release
cargo +1.101.0 tree --manifest-path experiments/tiny-skia-probe/Cargo.toml --target x86_64-unknown-none --locked --offline -e features
cargo +1.101.0 run --manifest-path experiments/tiny-skia-probe/Cargo.toml --locked --offline --release --bin benchmark
```

The host benchmark reports repeated clear-and-draw observations, not a
controlled guest or GPU latency number. The rounded path invokes the
dependency's path builder and can allocate. A freestanding target library
build is feature-closure evidence only: it does not link or execute a
guest process, qualify the guest allocator, establish FPU context safety,
or prove selected-volume and input ownership. The existing native renderer
and optional Slint pilot remain unchanged. F01 stays in progress until
a linked, bounded, actual target experiment and relevant QEMU evidence
are independently reviewed. F02 remains deferred; no second always-on
renderer is added and no production adoption is implied.

## Local observations, 2026-12-30

Rust 1.101.0, release/offline: 2 host tests passed and the target rlib
built. The lockfile SHA-256 is
`4116e8b66f09b8af9d3827a7523cecf7ccb389a4067608b516dc2c915b315e6c`.
The candidate enables no-std-float (no tiny-skia std, simd, or PNG
feature); transitive feature flags still include libm arch and
bytemuck aarch64_simd. No claim of CPU/FPU context safety follows.

| Operation (300 frames per run) | Five-run median | Observed range |
|---|---:|---:|
| Scalar integer rectangle | 5.86 ms | 4.14–8.73 ms |
| tiny-skia integer rectangle | 4.32 ms | 3.16–7.22 ms |
| tiny-skia rounded path | 27.29 ms | 22.20–37.56 ms |

The ranges overlap for the integer control and the rounded operation
provides different geometry, so these measurements do not choose a
production renderer. The 22,802-byte probe rlib and 2,098,394-byte
candidate rlib include compiler metadata and are not mapped ELF sizes.

## Temporary allocation observation

Run the isolated host counting-allocator driver separately from the timing
benchmark so measurement does not contaminate time measurements:

```sh
cargo +1.101.0 run --manifest-path experiments/tiny-skia-probe/Cargo.toml --locked --offline --release --bin heap_probe
```

Local release/offline run, 300 draws per operation, with a 307,200-byte
caller-owned raster buffer excluded from temporary allocations:

| Operation | Peak temporary requested bytes | Alloc / free calls | Retained temporary requested bytes |
|---|---:|---:|---:|
| Scalar rectangle | 0 | 0 / 0 | 0 |
| tiny-skia rectangle | 0 | 0 / 0 | 0 |
| tiny-skia rounded path | 5,935 | 2,700 / 2,700 | 0 |

The instrumented host allocator's default realloc uses counted
allocate/copy/deallocate. These are requested live bytes, not allocator
overhead, RSS, a guest free-list fragmentation measurement, or a safe
guest memory budget. Every iteration checks return to the exact pre-draw
live baseline. This narrows the allocation question for the isolated
candidate; the guest allocator/lifecycle and target execution remain open.

## Independent local evidence replay

Capture the feature tree and benchmark/heap output to files, then run
`tools/audit_tiny_skia_probe.py` against the pinned lockfile, the tree,
both observations, and the target rlib archive. The tool rejects missing
or duplicate timing samples, unexpected candidate defaults, mismatched
allocation counts, retained bytes, incorrect caller dimensions and
non-archive inputs. It records the supplied archive digest and size;
archive magic and a digest do not prove a linked target binary. The
negative-control unit tests run with the existing offline Python suite
and check that the experiment is not a dependency of the production
manifests or Make profiles.

```sh
python3 -m unittest discover -s tests -p test_tiny_skia_probe_audit.py
python3 tools/audit_tiny_skia_probe.py --lock experiments/tiny-skia-probe/Cargo.lock \
  --tree feature-tree.txt --benchmark timings.txt --heap heap.txt \
  --target build/tiny-skia-probe/x86_64-unknown-none/release/libindianos_tiny_skia_probe.rlib
```

## Bounded allocator host feasibility

The isolated opt-in `bounded-heap` feature uses the same pinned
`linked_list_allocator 0.10.5` implementation as the existing Slint pilot,
with the same 32 KiB arena size. The default target library has no allocator
dependency or host driver. The alternate allocator is used only inside each
single-threaded host draw; the 307,200-byte raster belongs to the host
allocator outside the arena, and all output occurs after the draw.

```sh
cargo +1.101.0 run --manifest-path experiments/tiny-skia-probe/Cargo.toml --locked --offline --release --features bounded-heap --bin bounded_heap_probe
```

Local release/offline run: both rectangle controls used zero arena bytes;
the rounded path reached 5,944 bytes of allocator occupancy. After every
one of 300 draws per operation, the exact arena occupancy returned to zero
and all 32,768 bytes were available. The updated optional-dependency lock
SHA-256 is `83e4b229d5a276c77131da76cb03409c848afad271f34f1fe3fcfd7b8418614d`.
The default target rlib rebuilt without enabling the allocator feature.

These are actual host executions using the same heap algorithm, not guest
allocation receipts. The runtime cannot reuse this caller buffer or memory
budget without an authorized target integration. Linking an executable,
guest CPU/FPU context, allocator failure and QEMU evidence remain open.

## Freestanding link-only budget result

The optional `target-link` binary is never added to an image or given a
PID, window, canvas, file, input, or framebuffer capability. It uses the
existing native linker script, the same pinned allocator, a full 320 ×
240 caller raster and the existing exit-only ABI. Build it for inspection
only, not for host execution:

```sh
export CARGO_TARGET_DIR="$PWD/build/tiny-skia-link-probe"
export RUSTFLAGS="-C relocation-model=static -C link-arg=-T$PWD/userland/demo/linker.ld -C link-arg=--no-pie -C link-arg=-z -C link-arg=max-page-size=0x1000"
cargo +1.101.0 build --manifest-path experiments/tiny-skia-probe/Cargo.toml --locked --offline --release --target x86_64-unknown-none --features target-link --bin freestanding_link_probe
python3 experiments/slint-panel/check_elf.py "$CARGO_TARGET_DIR/x86_64-unknown-none/release/freestanding_link_probe"
```

Actual local link (Rust 1.101.0) produced SHA-256
`e2e2ef9958482566485e6ac8bd9cc11f08e4dbd11a72d4c8f148b9616966cb9e`.
The unchanged ELF checker found two load segments and zero unresolved
imports, but **141 image pages + 16 stack pages = 157 of 128**. The
existing budget rejects it by 29 pages. The successful link is not a
passing guest image: no QEMU run, boot slot, loader changes, or relaxed
budget are proposed. A bounded clipped raster is the next candidate;
the full-buffer approach must not be promoted.

## Clipped candidate resolves the isolated link budget

The same rectangle and rounded path now have a bounded 182 × 74 tile
with a one-pixel transparent gutter: 53,872 caller bytes instead of a
307,200-byte full raster. A host test places that exact tile into a
transparent full raster and compares **every RGBA byte** with the original
full-canvas output for both paths. It also checks rejection of a short
buffer and untouched guard bytes. All three host geometry tests pass.

Using the same linker command, add `--features tile-link` in place of
`--features target-link`. The full link was rerun and still correctly
fails at 157/128. The clipped link passed the unchanged ELF checker:
two load segments, zero unresolved imports, **80 image pages plus 16
stack pages = 96/128**, SHA-256
`89ad82b770820275220518cab2e9e1860e29d30e76b245ca0ee7c4edc6523520`.
This saves 61 mapped pages in the isolated link, without raising the page
limit. The byte-identical transparent reconstruction is not a proof of
alpha blending into an occupied native client surface; the guest
allocator, FPU context, actual image integration and QEMU receipt remain
open. No default compositor, Slint runtime, or process authority changed.

The reproducible link comparison driver keeps both ELF files in a separate
evidence folder instead of overwriting the first build:

```sh
bash tools/run_tiny_skia_link_probe.sh build/tiny-skia-link-evidence
```

It runs the unchanged ELF checker independently on each file, requires
the full version to fail **only** the existing page cap and the tile to
pass, rejects changed caps or inconsistent accounting, verifies distinct
digests, and writes a clearly scoped `link-audit.json`. Local replay
reproduced the 157/128 and 96/128 results and saved 61 mapped pages;
three negative-control Python tests passed. A future full-raster fit
would invalidate this recorded comparison and require a fresh review,
not silent budget changes.

Both native compiler and Slint pilot compiler were independently checked:

```sh
bash tools/run_tiny_skia_link_probe.sh build/tiny-skia-link-evidence-196 1.96.0
```

| Pinned compiler | Full raster | Clipped raster | Page reduction |
|---|---:|---:|---:|
| 1.101.0 | 157/128 rejected | 96/128 accepted by ELF checker | 61 |
| 1.96.0 | 158/128 rejected | 97/128 accepted by ELF checker | 61 |

Both have two load segments, zero unresolved imports and the same
16-page stack rule. The exact 1.96.0 hashes are
`3a8bc855cead361450053e2e37e99dd83d2933c96bebcd32bec8997a32a855ed`
(full) and `e859689e798a900d8ffa1d157574a4aec9d9843fdaba3c0eab0ea6c791d11281`
(clipped). Default no-std-float closure and three host geometry tests also
passed on 1.96.0. These distinct ELF sizes show why a host build alone
cannot qualify the image; neither binary was booted or executed in a guest.

## Opaque native-adapter handoff experiment

The isolated candidate now validates the complete premultiplied tile
and a caller-supplied opaque RGB background before writing the flattened
RGB888 result. No alpha is passed into the existing opaque native
protocol. Invalid dimensions or a channel exceeding its alpha reject
the complete operation without modifying the output.

The host integration test imports the repository's **existing**
`software_surface_probe` and exact canvas constants, then applies the
opaque tile to its private canvas. A nonuniform opaque backdrop proves
that fully transparent pixels preserve their exact input, fully opaque
pixels preserve the candidate color, and pixels outside the tile's
nontransparent geometry remain unchanged. All output is opaque;
the subpixel blend agrees with tiny-skia's independent pixmap blend
within one byte per RGB channel (not an exact blended-pixel parity
claim). Eight host tests, including the existing imported pixel ABI
tests, pass on Rust 1.101.0 and the no-std target library rebuilds.
No canvas registration, kernel call, or PID4 publication occurs.

A bounded row variant of the same opaque conversion uses reusable RGB
spans of only 182 × 3 bytes each (background and output). The local
test compares every row with complete-tile flattening and rejects bad
length and invalid premultiplied coverage without modifying the row.
Nine host tests passed. The optional `tile-flatten-link` diagnostic links
this row conversion with the clipped geometry, exercising only fixed
scratch arrays in its link-only entry point. It passes the unchanged
checker on Rust 1.101.0 (96/128, SHA
`71716cdedeb6a0c95e9460d8f2071c1f209f7e4a874e3d4ca9751f26de6cfb64`)
and 1.96.0 (97/128, SHA
`b23b32a67e9db946840c0f52a464cc94b21d0e1287306d2b99169b6c66493`),
both zero imports. Stack occupancy and target execution are not measured
by linking. No partial canvas commit or publication is represented.
