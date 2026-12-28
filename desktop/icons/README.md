# Native shell icons

These 49 first-party monochrome glyphs cover the app launcher, Settings, the
window organizer, dock actions, utilities and session UI. They are individual SVG assets
for design handoff and the source of the native icon masks. They are not 49
separate features. Icons supplement text and never activate an action.
The optional Slint About pilot retains its text-only shell controls to stay
within its existing image and stack page budget. The default native desktop
shows the new icons without using Slint. Calculator, Converter and Data Size
use three distinct silhouettes shared by the Tools catalog and indexed command
results (including Recent). Their labels and controls remain authoritative.

- Draw on a 12×12 grid with solid pixels and no color. Use non-overlapping
  integer `rect` runs. No strokes, filters, text, transforms, or runtime SVG.
- Keep the existing label, focus cue, click target and action. Skip icons that
  would crowd the label, theme swatches or a reserved text band. The row's
  existing ink color applies in both ordinary palettes and High Contrast.
- Run `python3 tools/generate_desktop_icons.py` from the repo and check in both
  the SVG changes and the generated Rust masks. `--check` verifies the masks
  byte for byte. The generator and validation run on the host; PID4 allocates
  no icon buffers and does not open assets on disk.

Run `bash tools/ci/test-desktop-ui-host.sh all` for the host suites. The full
desktop QEMU harness tests the app launcher with real input, validates the
Files and Terminal glyph pixels, and retains the native launcher screenshot.
These checks do not qualify physical displays or change the frozen alpha.
