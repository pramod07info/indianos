#!/usr/bin/env bash
# Run the native desktop's host suites without QEMU or an ISO build.
set -euo pipefail
profile=${1:-all}
output=${2:-build/desktop-ui-host}
if [[ $# -gt 2 || ! "$profile" =~ ^(all|alpha|normal)$ || -z "$output" ]]; then
    printf 'Usage: %s [all|alpha|normal] [output-directory]\n' "$0" >&2
    exit 2
fi
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
mkdir -p -- "$output"
output=$(cd -- "$output" && pwd)
python3 "$repo/tools/generate_desktop_icons.py" --check
python3 "$repo/tests/test_desktop_icons.py"
run_suite() {
    local source=$1 receipt=$2
    shift 2
    printf '\n=== %s ===\n' "$source"
    "${RUSTC:-rustc}" --edition=2021 --test "$repo/userland/rust/tests/$source.rs" "$@" \
        -o "$output/$receipt.test" 2>&1 | tee "$output/$receipt.build.log"
    "$output/$receipt.test" 2>&1 | tee "$output/$receipt.log"
}
if [[ "$profile" != alpha ]]; then
    run_suite desktop_window window-policy
    run_suite desktop_startup startup-protocol
    run_suite desktop_pixels app-pixel-raster
    run_suite terminal_broker terminal-broker
fi
if [[ "$profile" != normal ]]; then
    run_suite home_canvas_alpha_access home-canvas-alpha-access -O
    run_suite files_listing_recovery home-canvas-files-listing -O
fi
if [[ "$profile" == all ]]; then
    run_suite terminal_line terminal-input-and-notes
fi
