# IndianOS desktop roadmap

## Objective

A familiar, original, keyboard-friendly desktop designed for Indian users. Familiar workflows are allowed; proprietary Windows source, logos and artwork are not.

## Experience principles

- English and Hindi are first-class at the product level; Unicode, Indic input, font fallback, screen-reader hooks and keyboard navigation must be designed in early.
- Start menu equivalent: **Apps launcher**, with search and recently opened files.
- Shell: taskbar, notification center, window switcher, desktop and settings.
- File manager, terminal, text editor, browser integration and app installation come later.
- A minimal, light, accessible default theme is more important than visual effects.

## Architecture

```text
User Applications -> Window protocol -> IndianOS compositor
                                      -> Surface management / input routing
                                      -> Kernel graphics + input interfaces
```

The first compositor can be software-rendered into a mapped framebuffer with a simple shared-buffer protocol. Later GPU acceleration should use a separately designed driver interface. Do not claim Wayland/Linux binary compatibility simply because we borrow their architectural concepts.

## Suggested staged deliverables

1. Pixel drawing (during kernel boot; **not** a window manager).
2. User-space framebuffer demo once isolated processes exist.
3. Input events and cursor.
4. Two independent application windows with focus and composition.
5. Launcher, taskbar, accessible navigation, font and text shaping.
6. Settings, localization, packaging and secure updates.

## Localization qualification boundary (native desktop)

The native PID4 shell currently uses the byte-oriented
[`font5x7.rs`](../rust/kernel_core/src/font5x7.rs) path and the launcher
accepts ASCII alphanumerics and spaces. The already verified keyboard,
large-label and High Contrast behavior is English/native accessibility
evidence, not Hindi rendering or input evidence. The existing
[M1 phase scope](M1_PHASE_SCOPE.md) Unicode font/layout requirement
and [G4 audit](M1_G4_FULL_FRAME_AUDIT.md) M1-P9-006 remain open.
Do not add another gate or reopen scoped G4 for this work.

A read-only host shaping feasibility check used the locally installed
Noto Sans Devanagari Regular font (229,336 bytes, SHA-256
`79a470365ccb210fa3c7d8d8ff2e005ef9d983cfd067f735a0caf7e15070ca9f`).
Pillow 13.0.0 with RAQM 0.11.0, HarfBuzz 14.5.0 and FreeType 2.14.3
rendered the full strings with Hindi language and LTR direction:

| Sample | 14 px mask (W×H) | 21 px mask (W×H) |
|---|---:|---:|
| फ़ाइलें | 31×15 | 47×22 |
| सेटिंग्स | 34×15 | 51×20 |

The shaped output differed from the BASIC layout (32×16 / 46×23
and 38×18 / 57×25 respectively); visual inspection showed why a
byte or unshaped scalar glyph path is insufficient. These are host
mask extents, not guest frames, font-memory budgets or localization
acceptance. A 21 px font can require a taller lane than the current
21 px English label. The font is available under SIL OFL 1.1 in the
host distribution. The initial feasibility check shipped no font or
raster; the later bounded label pilot retains only the explicitly attributed
pre-shaped bitmasks below. General production localization remains open.

The bounded native label pilot is explicitly selected from Settings →
Shortcuts → Getting Started → Hindi Label Pilot. The genuine Files and Settings actions
render the pre-shaped words फ़ाइलें and सेटिंग्स beside their English labels,
with the existing keyboard/pointer focus and app launch boundary. This initial
two-label proof was extended to four Apps labels below; it is not a Hindi locale, new font engine, or Unicode
search/input implementation. The native compositor uses 31×15 and
47×22 Files masks plus 34×15 and 51×20 Settings masks (threshold alpha >=96), 72 u64 rows (576 bytes) for the pilot pair,
generated with Pillow's RAQM full-word layout at 14 and 21 pixels:
```python
m = ImageFont.truetype(font_path, size, layout_engine=ImageFont.Layout.RAQM) \
    .getmask("फ़ाइलें", mode="L", direction="ltr", language="hi")
w, h = m.size
rows = [sum((m[y*w+x] >= 96) << x for x in range(w)) for y in range(h)]
```
The source font SHA is recorded above. Unthresholded alpha masks have
SHA-256 `875e53613db55f425a5f7da9607a3cef7bd9bd31bbf47abb18b76133fa49b5c0`
and `085161abeba9bf5166a84deb5c3573c78a869d3fd4ff82ae98a12e60e0cd3918`.
See [asset attribution and OFL](../desktop/HINDI_LABEL_LICENSE.txt).
The offline check `python3 tools/verify_hindi_label_assets.py` verifies
all eight embedded Rust arrays, boundary widths and the attributed license
bytes without installing a font. To reproduce the original RAQM shaping
independently, add `--font /path/to/NotoSansDevanagari-Regular.ttf` with the
exact source bytes and shaping versions above. The verifier compares
unthresholded alpha and packed little-endian u64 rows; it adds no font
dependency to the native compositor or CI.
Settings unthresholded alpha mask SHA-256: 3ba8289fbd7b785dad08049b374a125e99791810c41e3b3d6500d557dd5f4e05 and 3fb5c18afb789d7613c0a1026e89e595a6f0a2cbfaead98904eca9a72f7e1559.
Terminal alpha mask SHA-256: f5d90e0bf1ff6224331673f4410a4681eff4464dc1709912d7b5cf66de990220 and 824550c9111b19b280a109ee4e6c0897723aa256f007ac73fe23423436d6c358. Notes: 025976daaa43d129fa60cdf79ec6f0b7d29857133c2295fdda0727c1e4fa7ad5 and a1fd9820111f702918e258c1243ec5be6ca2bf9ffda3a018577a5697510204b5.
The font file and shaping libraries are not embedded. The explicit Apps toggle shows four shaped labels (Files, Settings, Terminal and Notes) on the real Apps launcher for the current PID4 session only. It starts Off, keeps the Files hit target, G/Files keyboard actions and English search index, and can be turned Off from the pilot. Terminal and Notes use the same original app routes, with their own shaped 37×14 / 55×20 and 28×18 / 43×25 masks. Together all four words occupy 149 u64 rows (1192 bytes). While enabled, the Apps title is shortened and the Settings header hit rectangle expands without overlapping Search; the original Settings hit region stays inside the widened button. Default English geometry remains byte-for-byte unchanged. The separate **Window Titles** toggle adds the same pre-shaped Files and Terminal labels beside their unchanged English titles. The existing Window Switcher also shows those two labels beside the original numbered English names, without changing the card hit targets, status, geometry, or selection. It is also session-only, starts Off, preserves title actions and client bounds, and falls back to the English title if the window cannot fit the full mask. It does not enable Apps labels or general locale/input state. The pilot must
pass both actual QEMU viewport sizes independently before target qualification.
The next implementation should extend this same bounded renderer without
introducing a second compositor. Measure actual font/cache/heap overhead and
verify the default English pixels remain unchanged. Then qualify distinct
input/search, UTF-8 and grapheme-cluster editing, and exact saved-text
readback after a cold reboot. The owner-bound R076 Unicode editor in
[`m1_disk_editor.rs`](../rust/kernel_core/src/m1_disk_editor.rs)
already establishes valid UTF-8 scalar boundaries and durable editing;
reuse that precedent without confusing scalar columns with shaped
cluster positions or widening any broker authority. Keep the frozen
Home Canvas alpha and the opt-in Slint policy unchanged.

## Early UX mock screens

- Sign in / choose language
- Desktop and launcher
- File manager
- Settings and network
- About IndianOS / updates

A marketing mockup is not implementation evidence. Each real UI screen needs functioning user-space services, API boundaries and tests.

## Native appearance and utility refinements (post-alpha)

Theme Studio's native Style preview keeps five session-only wallpaper
profiles: Gradient, Reverse, Flat, Horizon and Glow. The last two use exact
mirrored scanline weights and existing palette stops; the middle rows share
one exact endpoint on even-height screens. The accessibility Flat Wallpaper
override still takes priority. Style changes continue to require explicit
Apply and support the existing draft/apply recovery and saved recipe slots.
Large Labels now uses full-height Style controls, a six-theme gallery with
exact sample colors and enlarged recipe slots; the gallery previews do not
apply a theme and recipe preview does not modify the applied style.

A released pointer can indicate an inactive window-switcher card or Cancel
without acquiring activation authority or moving keyboard focus. Its cue
clears on keyboard input, button press or input quarantine; click activation
still requires a matching admitted press and release.

The Decimal Calculator's Unit Converter has a third page for grams and
ounces, millilitres and US fluid ounces, kilopascals and bar, and watt-hours
and kilojoules. Forward/reverse calculations use bounded exact rational
factors, independently disclose truncation and reject negative physical
amounts. Review, formula and return preserve the original calculator
entry; Use Result remains a distinct explicit action with existing recovery.
No hardware measurement, storage change or extra service authority is implied.

Native menu, titlebar and dock hover cues remain separate from keyboard
focus and active app indicators. Title hints share the actual topmost
window hit policy, so occluded, minimized or unavailable controls cannot
advertise an action. Dock and title tooltips show the exact existing
action (including Restore and active window state); header status
hover names the existing tray. Labels respect Large Labels. Tooltips
are non-interactive, clipped to the viewport, and disappear when a
modal opens or the primary pointer is held or quarantined.

The native command catalog now has 32 bounded routes. Searching
**Unit Conversions** uses the existing exact-ranked command index and
review policy; the same route can be explicitly pinned in the session
dock. The decimal calculator exposes a separate Units header control,
and all three unit menus provide Edit Number, preserving the input
within the current utility session. Closing the launcher still resets
its private calculator state. Neither a search preview nor a conversion
review writes a result until the existing explicit Use Result action.

These are native Ring 3 changes. The frozen Home Canvas alpha and opt-in
Slint renderer remain separate. Host exact-pixel contracts cover both
640×480 and 1280×800; the guest acceptance harness includes the additional
physical input journeys. Actual guest results must be collected from the
exact candidate commit before advertising a QEMU-verified release.

## Windows compatibility

Native IndianOS applications are the primary target. The Windows ABI/driver ecosystem is proprietary and complex; ordinary .exe files **will not run by default**. Investigate source-level ports, web apps, virtual machines or a future compatibility layer only after a stable userspace ABI exists.

## R029 actual graphical test (2026-10-23)

Unlike the earlier R018 headless window model, a limited opt-in graphics
integration now paints two actual independent windows and a cursor into
the mapped Limine 32-bit framebuffer. A real QEMU PS/2 emulated mouse packet
changes window focus, and serial keyboard commands alter z-order, position,
visibility and close state. The host validates changing **QEMU VGA pixels**
via captured binary PPM framebuffer screenshots. Follow-on work must provide
an isolated ring-3 compositor process, IPC surface buffer ownership, input
multiplexing, text shaping, accessibility and app integration.

See [R029 acceptance](R029_GRAPHICAL_DESKTOP.md) and reproduce using
`make test-r029-desktop-qemu`.

### Native app-only search and wider view discovery

The native Apps Search still counts and selects only Files, Terminal and
Notes. If a nonempty query matches no app but does match a real indexed view,
the **Find in Commands** row offers an explicit wider search using the same
query and insertion position. Keyboard focus or a pointer click activates the
row; unfocused Enter does not open a view. The existing command palette starts
in review mode, so selecting a match still requires a separate Open action.
Back preserves the original app query and parks the wider command search for
Resume. A parked search is never overwritten by another suggestion. Closing
the launcher discards this session-only state. The optional Slint pilot is
unchanged.

### Readable command review and saved routes

The native command review wraps complete keywords into up to three bounded
lines. In particular all Converter aliases, including seconds, octal and
bases, remain visible instead of clipping the second line. Large Labels
enlarges the command name, action effect, keywords, saved Recent/Favorite
rows and list messages while retaining the APP/VIEW category and the
original keyboard and pointer actions. Reviewing or canceling a route
does not open it, reorder Recent, or edit a file; explicit Open is still
required. The optional Slint path and frozen alpha are unchanged.

### Guided Settings practice

Desktop Tour's Display and Accessibility lessons open the existing live
Settings pages with **Try It**. The top-level **Tour** / **To Tour** button
returns to the same lesson, preserving the selected lesson, read marks and
expanded explanation. The Screen Check child keeps its ordinary Back to
Display route. Changes explicitly made in Settings are retained; merely
visiting or returning does not modify layout, mark a lesson read or launch
an application. Closing Apps discards the temporary return route, so the
usual Settings Back action continues to lead to Settings Home on reopening.
Large Labels also enlarges the lesson's full title, instructions, details
and exact progress, including the reset review, without hiding the lesson
index or its normal controls.

**Search practice:** Try It on the App Search, Command Palette or Notes
lesson opens the existing search. Native **To Tour** replaces only the
outer search's Back label in those three practice routes. Command review
and the command palette keep their existing Back behavior (including parked
queries). Returning to the lesson discards only the temporary practice
search, preserves the lesson/read marks/details and focuses Try It. An
explicit app or command launch still follows the normal route and does not
return to the Tour automatically. Dismissing Apps abandons the practice
origin, so later ordinary search uses its original Back behavior.

## Post-alpha native desktop: repeatable search and work-area reviews

These extensions reuse the native Ring 3 desktop and the existing
Command Palette, Window Organizer and renderer. They do not change the
frozen Home Canvas alpha or opt-in Slint policy.

| Workflow | Visible controls | Safety and acceptance boundary |
| --- | --- | --- |
| Recall a previous command search | Apps → Search → Commands → Recent → Queries; select one of up to four successful queries | Restores text and the original scope, matching, sort and alias rules; does not open the command. Only an explicit subsequent command action can dispatch a route. |
| Undo a recall | Reopen Queries → Undo Recall | Restores the exact prior search and page, including a review preference; editing or changing rules expires the recovery point. |
| Clear search history | Queries → Clear List → Cancel or Clear | Clears search history only after explicit confirmation. Recent commands, favorites, open apps and files are unchanged. History is in-memory and is not transferred to a replacement compositor. |
| Inspect free work-area | Window Organizer → placement, saved, or pair map → Free Space | Shows exact clipped unoccupied pixels for the current/candidate rectangles. Rear Cover returns to the existing coverage review; neither action applies placement or moves a client. |

The native host contracts cover both 640×480 and 1280×800, keyboard and
pointer recall, explicit clear/cancel, input loss, and exact independent
bounds. The physical-input QEMU journey must pass on the exact PR head
before publication; host frame or model tests alone are not guest,
hardware, or production desktop qualification.

### Native Notes and Files input reliability

The 256-byte Notes editor adds a visible **ALL** title control (A) in
Selection, including multi-row, hard-line-break and trailing-space
content. C copies exactly, X cuts only the local draft, and PST (P)
replaces an explicitly selected range from the private clipboard.
Undo/redo operates on the exact draft. In Go To, B and W preview the
previous and next space/newline-separated token start; Enter confirms
only the caret. The compact 40-byte editor retains its former controls.
None of these actions grants read/write authority or silently saves a file.

Files rejects a filename search beyond the existing 15-byte name limit
rather than accepting its shorter prefix. During rejection the actual
listing rows and Done control are suppressed; Backspace recovers the
retained prefix, Up cancels to the exact preceding query and selection,
and the user must explicitly confirm. The numeric result jump likewise
rejects a third digit even when its first two are a valid rank.
Backspace restores the retained two digits for a new confirmation.
During a valid filename search, Down clears only the local draft and the
live result count is displayed; Up restores the original filter and
selection. In Jump to Result, H and E preview the first and last result,
and the live filename/type is shown for every valid numeric target.
Only Enter selects that current result; neither preview opens a file.
Both remain session-only and cannot open a file via a stale row.
The separate native Files host receipt now covers 51,148 exact seven-field
sets including the new filter recovery and numeric previews, with identical
bytes across both Rust versions and both optimization profiles.

The new native host Notes receipts cover 968 exact page/selection records
(61,020 bytes, SHA-256
`c7cd3519b70202998970447a73624a1732f0aefe3f776fbc1934bc2dbb67317c`),
including exact Select All, word previews, replacement and undo.
The separate 2,728-field-set navigation receipt reflects the intentional
visible word-control labels, 212,062 bytes, SHA-256
`aae78e4374f31884cbd3b776790f5b1272c556d5ff0a339438d1014094a648a7`.
Existing cold-read/save and real physical QEMU checks remain required.
