# Slint build and asset provenance checkpoint

This is engineering evidence for the **opt-in** 1.19.1 experiment only, not
a shipping permission, legal opinion, or a proof that all compiled dependency
bytes survive LTO. The independent native Ring 3 desktop, kernel, existing
IPC and frozen Home Canvas alpha are unchanged.

## Verified build issue and correction

All three existing `.slint` sources use shapes and input controls, not Slint
Text or Image items. Nevertheless, with `EmbedForSoftwareRenderer` the pinned
compiler generated a `BitmapFont` and a runtime registration in each of
`about.rs`, `panel.rs` and `theme-contract.rs`. In the audited Linux host
the generated bitmap family was **Noto Sans**. No particular source font
file was pinned by these builds. The same source can therefore depend on
host font selection even without a visible text item.

The shape-only build now uses `EmbedFiles`. It generates no bitmap font
payload or registration in any of the three actual target-generated Rust
files. `build.rs` rejects unexpected generated item types (including Text
and Image), fonts, and embedded resource payloads. This is a deliberately
narrow compile-time fixture contract tied to the pinned generator, not a
security sandbox or a general Slint application rendering policy. A future
Slint text or image surface needs an explicit asset and renderer design.

Measured static ELF image plus 16 stack pages, pinned Rust 1.96.0 and
identical target/link and overflow-checked flags before and after:

| Existing opt-in profile | Before | After | Limit |
|---|---:|---:|---:|
| Timed PID2 test panel | 123 | 121 | 128 |
| PID4 About/Shortcuts/Display cards | 127 | 124 | 128 |

The existing Make flags (without extra overflow checks on PID2) also
build the new timed and untimed panels at 118/128 pages. Both new
overflow-checked executables passed the existing static ELF check, load segment
and unresolved-import checks. The native default does not use this build
script. All eighteen full host Slint raster comparisons were exact:
three Settings modes, six Theme Contract palettes, six timer/activation
combinations, plus initial/keyboard/pointer states. Actual host Slint
keyboard Enter and pointer press/release toggled the panel exactly as
before. The guard accepted the three actual new generated sources and
rejected the three prior generated sources with bitmap fonts as well as
actual separately compiled Text and Image negative fixtures. This is
host rendering and freestanding linking evidence; the unchanged physical
QEMU, repeated activation, heap, isolation, and cold-boot checks still
need to pass for the exact PR head and merged main.

## Package inventory

The [machine-readable snapshot](build-inventory-2026-12-27.json) is from
successful locked release builds of the two profiles above. It records the
Cargo.lock digest, ELF hashes, package source/checksum, declared license
expression (not a chosen alternative), source notice-file hashes,
compiler artifact roles and actual features by role. It uses **actual
compiler receipts**, not every optional platform package in Cargo.lock.

- 202 distinct packages in the union (including the local experiment);
  each profile compiled 31 target packages and 190 host-build packages, with
  19 in both roles. A target-compiled package is a conservative candidate,
  not a claim all of its code or resources occur in the final executable.
- Five target-compiled Slint packages declare the same alternative
  expression: `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR
  LicenseRef-Slint-Software-3.0`. Their packaged license documents are
  identified by path and SHA-256. No alternative is selected by this change.
- The local experiment declares no package license in Cargo.toml.
  `taffy 0.15.1` declares MIT but its packaged root/notice directories
  contained no collected license text. Four host-only packages also lack
  a collected notice: lyon_extra, lyon_geom, lyon_path and rspolib.
  A metadata declaration is not a substitute for obtaining and reviewing
  the appropriate notices.
- The scan identifies two source font candidates: Inter in i-slint-common
  (packaged `.license` sidecar) and Tuffy in host-only fontdb test data.
  These are source candidates, not evidence of inclusion in the ELF.
  The new generated fixtures contain no `BitmapFont` or font registration;
  no general assertion about every compiled library or font is made.

The B03 ledger row remains **Blocked** for a release-use decision.
Before production distribution, obtain and review missing notices,
decide the Slint license and IndianOS source/distribution terms, and audit
the actual redistributable binaries and resources. Before adopting a
Slint text surface, pin a specific verified font source, its terms and
hash, generated glyph coverage, and its target memory/visual behavior.
No toolkit promotion, default change or release packaging is authorized
by the inventory.

## Re-run the inventory

From the repository root, with Rust 1.96.0 and its freestanding target,
use an external build directory so the source package stays clean. Cargo
metadata intentionally includes host platforms; actual compiler artifact
roles distinguish host-only packages from target-compiled packages.

```sh
manifest=experiments/slint-panel/Cargo.toml
mkdir -p build/slint-inventory
export CARGO_TARGET_DIR="$PWD/build/slint-inventory/target"
export RUSTFLAGS="-C relocation-model=static -C link-arg=-T$PWD/userland/demo/linker.ld -C link-arg=--no-pie -C link-arg=-z -C link-arg=max-page-size=0x1000 -C overflow-checks=yes"
cargo +1.96.0 fetch --locked --manifest-path "$manifest"
cargo +1.96.0 metadata --locked --offline --format-version 1 \
  --manifest-path "$manifest" > build/slint-inventory/metadata.json
cargo +1.96.0 build --locked --offline --manifest-path "$manifest" \
  --target x86_64-unknown-none --release --no-default-features \
  --features timed --bin indianos-slint-panel --message-format=json-render-diagnostics \
  > build/slint-inventory/timed.jsonl
cargo +1.96.0 build --locked --offline --manifest-path "$manifest" \
  --target x86_64-unknown-none --release --no-default-features \
  --features slint-about --bin indianos-slint-about --message-format=json-render-diagnostics \
  > build/slint-inventory/slint-about.jsonl
python3 experiments/slint-panel/check_elf.py "$CARGO_TARGET_DIR/x86_64-unknown-none/release/indianos-slint-panel"
python3 experiments/slint-panel/check_elf.py "$CARGO_TARGET_DIR/x86_64-unknown-none/release/indianos-slint-about"
python3 tools/audit_slint_build_inventory.py \
  --metadata build/slint-inventory/metadata.json \
  --lock experiments/slint-panel/Cargo.lock --target-dir "$CARGO_TARGET_DIR" \
  --timed build/slint-inventory/timed.jsonl --slint-about build/slint-inventory/slint-about.jsonl \
  --output build/slint-inventory/inventory.json
python3 -m unittest discover -s tests -p test_slint_build_inventory.py
```

Compare the output to the dated snapshot; changes in dependencies,
resources, notices or build identity require examination rather than
silently overwriting the prior evidence.
