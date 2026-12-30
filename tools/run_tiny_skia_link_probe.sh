#!/usr/bin/env bash
# Standalone link inspection only: never selects or builds an IndianOS boot image.
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-build/tiny-skia-link-evidence}"
toolchain="${2:-1.101.0}"
case "$toolchain" in
    1.101.0|1.96.0) ;;
    *) echo "Expected one of the pinned IndianOS toolchains (1.101.0 or 1.96.0)" >&2; exit 2 ;;
esac
mkdir -p "$out"
out="$(realpath "$out")"
export CARGO_TARGET_DIR="$out/target"
export RUSTFLAGS="-C relocation-model=static -C link-arg=-T$PWD/userland/demo/linker.ld -C link-arg=--no-pie -C link-arg=-z -C link-arg=max-page-size=0x1000"
manifest=experiments/tiny-skia-probe/Cargo.toml
for mode in target-link tile-link; do
    cargo "+$toolchain" build --manifest-path "$manifest" --locked --offline --release \
        --target x86_64-unknown-none --features "$mode" --bin freestanding_link_probe
    cp "$CARGO_TARGET_DIR/x86_64-unknown-none/release/freestanding_link_probe" "$out/$mode.elf"
done
printf "%s\n" "$toolchain" > "$out/toolchain.txt"
python3 tools/audit_tiny_skia_link.py --full "$out/target-link.elf" --tile "$out/tile-link.elf" | tee "$out/link-audit.json"
