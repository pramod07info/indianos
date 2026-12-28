# IndianOS shared shell palette

`palettes.json` is the versioned source for all six existing opaque desktop
themes. It defines 12 semantic colors per theme, not app-content colors or
physical framebuffer formats. The native compositor keeps its existing
wallpaper blending, window focus, style overrides, and high-contrast mode.

| Output | Consumer |
|---|---|
| `userland/rust/src/ui/shell/desktop_theme_tokens.rs` | Native compositor; typed constants |
| `shell-palettes.slint` | Read-only Slint globals; compiled by the opt-in theme contract |
| `design-tokens.json` | DTCG opaque sRGB export for design tooling and Figma import workflows |
| `CONTRAST.md` | Auditable contrast ratios for five shell text roles |

## Editing

1. Edit `palettes.json`, keeping theme and role names stable.
2. Run `python3 tools/generate_theme_tokens.py` at the repo root.
3. Run `python3 tools/generate_theme_tokens.py --check` and
   `python3 -m unittest discover -s tests -p test_theme_tokens.py`.
4. Review the generated diff. A visual palette change should include real
   QEMU screenshots, not just an export or a compile report.

The schema rejects duplicate keys, missing or unknown roles, unexpected themes,
translucency, and values that fall below the specified contrast threshold. The
contrast check uses the [WCAG relative luminance and contrast formula](https://www.w3.org/TR/WCAG22/#contrast-minimum)
for the stated opaque text/background pairs. It does not certify the whole UI.
The design export follows the [DTCG color format](https://www.designtokens.org/tr/drafts/color/);
this repository does not connect to or modify a Figma file automatically.

For this extraction, the native test compares all six palettes and both
high-contrast Crystal variants against exact host-rendered baseline frames at
800×600 and 1280×800. Real QEMU desktop regression runs separately. The Slint
contract compiles all six globals into a swatch component but that component
does not ship or replace any UI or compositor.

In the native desktop, **Appearance → Theme Studio → Ratio** opens a read-only
contrast review for the current baseline and candidate. The five opaque text
roles use the same generated sRGB calculations as the contrast report, with
the applied style's quiet-dock and crisp-title substitutions accounted for.
Ratios display to two decimals; P/F uses the unrounded 4.5:1 threshold.
This reviews theme tokens, not application surfaces, High Contrast overrides,
or full accessibility conformance. Back restores the exact comparison and
focus; neither the review nor returning from it changes the applied theme.
Select a role to inspect its exact opaque ink and fill tokens (six hex
digits), actual text sample, and ratio for both themes. The role detail is
also read-only, and returns to the selected role.

In Theme Recipes, open Recovery → **Compare A B** to inspect both saved
recipes side by side without applying either. Each column shows the exact
theme, accent swatch, wallpaper mode, chrome and dock settings, five
stored-style palette swatches, and whether it matches the currently applied
recipe. Empty slots are explicitly marked. Back returns to Recovery with
Compare A B focused. The comparison does not create a preview, alter the
applied theme or style, update the saved slots, or consume Undo/Redo.

Native Recipe Compare also opens **RGB Tokens**, showing the exact
six-digit channel values for each saved slot's wallpaper top/bottom,
shell, dock, button, and accent. Style transforms are shared with the
existing swatches, so reversed/flat wallpaper and quiet dock remain
accurate. Empty slots report NONE, not a substitute palette. Back returns
to RGB Tokens focus in the comparison, without applying or editing the
saved slots, current theme, style, or recovery history. This is a
read-only token inspector, not a monitor color measurement.
