# desktop/

The current normal desktop uses the existing PID4 Ring 3 compositor alongside
the native Files (PID2) and Terminal (PID3) clients. See the
[graphics architecture](GRAPHICS_ARCHITECTURE.md) and the separate
[implementation and evidence ledger](GRAPHICS_TASK_LEDGER.md) for the
Rust/Slint direction. Slint and tiny-skia remain target compatibility candidates.
See [competitive desktop priorities](COMPETITIVE_DESKTOP.md) for the
user-outcome sequencing and evidence requirements.

The earlier R029 demo was a privileged kernel experiment, distinct from the
normal Ring 3 desktop. See its [QEMU graphics evidence](../docs/R029_GRAPHICAL_DESKTOP.md)
and the [desktop design notes](../docs/DESKTOP.md).

## Crystal Light preview

The native Desktop uses a light, crystal-inspired first-party palette in the
existing ring-3 compositor: pearl chrome, a lavender background wash and a
clear focus accent. The Terminal stays dark for legibility. Panels are opaque;
The desktop does not yet offer compositor blur or saved preferences. Theme Gallery and Theme Creator remain tracked by #582
and #583. The normal Desktop QEMU run saves `desktop-0-initial.ppm` and verifies
the header, divider and dock colors from that running build. Files draws its
live directory, note and lock state in dark ink on an uncluttered pale canvas;
the same boot test checks the exact glyph and background pixels.

## Appearance preview

The [shared theme contract](theme/README.md) defines the same six palettes for native rendering, Slint, and design tooling.

Open the native launcher with **A** or click **Apps**, then choose
**Appearance**. Select **Light**, **Dark**, the warmer **Minimal Pearl**,
**Aurora Nature** (mint and sunrise), **Prism** (Prism Night, violet chrome),
or **Focus** (Workgrid Focus, muted charcoal and teal). All six options share
one screen. **Revert** restores the palette that was active when you opened
Appearance, without closing the screen. **Default** restores Crystal Light
without changing what **Revert** restores. **Back** returns to the
launcher and keeps the preview for this session. Each option shows its background, chrome, and control colors before you
select it. The active preview is marked with **ON** and a filled button. **T** switches between the Crystal
palettes, returning to Crystal Light first from any other palette. **A** closes
the launcher without changing the preview. The **Session Only** badge indicates the preview is temporary. The preview changes the shell
and window chrome, not the Files or Terminal app-surface colors. It resets
to Crystal Light when the compositor restarts or the system reboots. This
is a step toward #582, not a Settings gallery or a saved theme preference.
The normal QEMU scenario records actual dark and restored-light frames.
Click **File Manager** or **Terminal** in Apps to focus it and close the
launcher. Selecting Terminal there also restores its minimized window.
Choose **Notes** to open the editor, or return to any active Terminal draft
without losing it. With Apps open, click **S Search** or press **S** to filter
the native Files, Terminal, and Notes entries. Type part of a title, press **Backspace** to
correct the query, or choose **Clear** to show all entries again. Use
**Back** to return to Apps, click a result, or press **Enter** on a result
(or when exactly one match remains). Search input stays in Search, even
if Terminal has an unfinished command.

Native **Apps → Search** also recognizes practical application aliases such
as `browse`, `console`, and `journal`. The displayed app count reflects
the same matching route set used by keyboard and pointer selection. Enter
opens a unique app or the explicitly focused row, never an ambiguous match.

With Apps open, **Tab** or **Down** moves forward through the current screen,
and **Up** moves backward. Both directions wrap around. A two-tone
amber and dark marker shows keyboard focus independently of the selected theme. **Enter**
activates the focused choice; **A** closes the launcher. Clicking outside Apps
also dismisses it without focusing or dragging the window below the pointer.
The dock buttons keep their normal shortcuts.

## Native shell icons

Apps, Settings, window title bars, and keyboard menus now use small icons
alongside the existing text. An icon is a cue only: it does not change the
control's keyboard shortcut, click area, focus, or action. Compact rows keep
their text if there isn't room. Icons follow the active palette, including
High Contrast. The [icon sources](icons/README.md) explain how to change them.

## Desktop dock

Click **Apps** to open the launcher without changing the focused app. While
it is open, the dock button is underlined and labeled **Close**; click it
again to dismiss the launcher.
The dock shows the existing keyboard shortcuts: **A** opens Apps, **1**
focuses Files, and **2** focuses or restores Terminal. The active app gets
an underline and a filled tile in both shell palettes. When Terminal is
minimized, its tile shows **2 RESTORE**. Click either app tile to focus it
and dismiss an open launcher. The Terminal tile also restores it if minimized. **A** remains
the keyboard shortcut for opening Apps.

Click **−** on the Terminal title bar to minimize it without closing it.
The dock restores the existing window and its content; **M** still works
as a keyboard shortcut.
See [Dock Quick Actions and Pins](DOCK_QUICK_ACTIONS.md) for shortcut preview,
confirmation and change recovery.

## Window Switcher

Press **Tab** when no application editor or desktop menu owns the keyboard.
The chooser highlights the other window without changing focus. **Tab** or
the arrow keys cycle the two rows; **1** and **2** select a row without
activating it. **Enter** activates the selected app and restores it if it
is minimized. **A** cancels without changing focus or window positions.

You can also press and release on the same card. A press outside the chooser
dismisses it without clicking through to another window. Dragging out of a card
or losing input cancels any unconfirmed choice. A Files viewer or Terminal
editor that already owns the keyboard keeps its normal Tab behavior.

The native cards also display the actual outer window origin (X/Y) and
size (W/H) in pixels, including the retained geometry of a minimized window.
They are live compositor readouts: a move or tile changes the displayed
coordinates, not the window size. As selection changes the footer tells
you whether Enter will Switch, Restore, or Return to the already active
window. Inspecting either card does not activate or move it; Cancel leaves
both windows and their content untouched. This applies only to the native
desktop. Large Labels expands the native chooser and its real pointer hit
targets together, keeping the app names, status, geometry and footer fully
visible. Strong Focus, Focus Outline and Cool Accent apply to the selected
card without covering the text. Cancel and release checks remain identical
at both sizes. The size-bounded opt-in Slint pilot keeps its original switcher.

## Desktop workspace

The top bar shows the actual framebuffer resolution and focused app. The
pointer uses both a dark edge and a light edge for visibility over either
kind of surface.

On a desktop at least 720 pixels wide, click the two-pane icon in either
window title to show Files and Terminal side by side. Click it again to
restore the original positions, focus, and visibility for the session.
If the compositor restarts while tiled, the tiles stay visible; the
restore control uses a safe inset layout rather than claiming to recover
a lost snapshot.

### Desktop Settings

Click **Settings** on the dock or **Set** in Apps. **G** opens Settings
when Apps is already visible. Use Tab or the arrows and Enter to navigate;
**A** closes Settings without typing into Terminal. Settings keeps the
focused app unless you explicitly choose **Show Terminal**. **Back** from a
category returns focus to that category. Opening **Appearance** from Settings
returns there when you select Back.

**Accessibility** offers a larger pointer with the same click hotspot, a
monochrome pointer, high-contrast shell chrome, stronger focus markers,
and a solid background in place of the theme gradient. These options are
independent of the palette; Reset clears only accessibility settings. The
current session owns these settings. No preference is written to disk.

**Display and Windows** shows the actual framebuffer resolution and current
palette. It can tile or restore the native windows, center the active
floating window, or show Terminal without resetting its editor. Tiling
availability is computed from the live window sizes. Centering is disabled
while tiled; neither command resizes client surfaces. **Shortcuts** explains
the keyboard controls for Apps, Settings, search, focus, and app switching.

## Read-only Files browser

With Files focused and the launcher closed, press **V** to open the
`/shared` browser. Use **Up/Down** to select entries and **N/P** to move a
page at a time. The current row is marked with **>**; **DIR** and **FILE**
distinguish folders from files. **S** cycles disk order, name ascending,
name descending, and folders first. **R** refreshes the real directory
listing and preserves the selected entry when it still exists.

Press **F** to filter names without regard to letter case. Type the name or
part of it, use **Backspace** to edit, and press **Tab** to finish editing.
**C** clears a filter. **Empty directory** and **No match** are separate
states. While editing, letters stay in the filter rather than triggering
desktop shortcuts.

Press **Enter** to preview a selected text file. A preview uses the existing
read-only Files permissions; it does not edit, execute, or descend into
directories. Press **V** again to return to the original Files view. Sorting,
filtering, and selection do not change what is stored on disk.

### Collect visible Files into a shortlist

Press **L** to open the session-only shortlist and **A** to review all
visible entries not already saved. The preview shows the number to add,
free slots, and complete eligible names in the current sort order. A
shortlist holds at most three entries. If the entire group cannot fit,
nothing is added; return and narrow the existing filter instead.

Choose **Enter** (or the visible **ADD** control) to append the complete
reviewed group. **Tab** or **BACK** cancels; refreshing dismisses the held
review so a stale name or changed type cannot be silently accepted.
**Z** restores the previous shortlist, order and cursor in one step.
A subsequent real shortlist edit or stale listing supersedes that recovery.
The listing selection, active filters, file contents and permissions are
unchanged. The shortlist does not survive a new Files session or reboot.

Click a saved row to focus it without selecting or opening a live file.
The footer offers **ADD** (review only), **GO** (select a visible entry)
and **BACK**. Press **H** for all available shortcuts. **O** reviews a new
priority position; the proposal lists the complete resulting order.
Click a destination row or use **N/P** to step through positions, then
choose **Apply** or **Enter**. A refreshed list dismisses the proposal
and **Z** restores the prior order and focused slot after confirmation.

### Pointer navigation for bookmarks and saved views

Use **Q** to inspect the marked item. **GO** selects a visible bookmark;
**SHOW** explicitly reveals a filtered bookmark. **I** opens a rule
review, where **P SHOW** removes only criteria blocking the selected
item. The Back action never reads file contents or changes filters.

Use **W** to inspect the two session-only view slots. **NEXT** switches
slots without applying, and **VIEW** opens the matching-count preview.
The preview offers **APPLY** and **COMPARE**, with changed membership
lists for Show and Hide. Prev and Next navigate these lists without
opening files. Save or update using **S**, and an occupied slot requires
a separate Yes confirmation. Back cancels; a completed update exposes
Recover, without applying the restored preset. An unavailable listing
does not admit an update or Apply.


### Reader inspection and exact range diagnostics

Open an eligible read-only file with **O**. Reader Help, byte Go To
(**L**) and history now have pointer controls: a history row only
highlights that saved location; **GO** travels there. **BACK** returns
without changing the current location. Search Options (**W**) lets you
switch between page and snapshot scope; click the displayed mode row
(or press **M**) to choose exact word matching and case behavior from
the two rule pages.

Byte Inspector (**S**) offers Detail, Totals and the byte-class filter
(**F**), with two pages of three class choices. Clicking a visible
byte or comparison row only focuses the captured result. Occurrence
review and range marking require a separate explicit choice. Snapshot
Compare (**T**) has pointer Save, Run, and clear/replace confirmation;
the saved baseline is session-only and never modifies the file.

The Range panel (**D**) lets you mark both inclusive endpoints, then
**P** reviews just those bytes, in absolute-offset hex or decimal pages.
**X MODE** changes representation, **N NEXT** advances, and **P/G/E**
move to a previous/first/last page. The cursor and range remain intact.
From Range, **I CRC** computes CRC-32 of the exact marked bytes; **Reader
Info** (**I**, then **C CRC**) calculates the current capture CRC.
**Compare Summary** (**T**, **I**, then **C CRC**) shows the baseline
and current capture checksums with their independent capture limits.
CRC-32 is a non-cryptographic diagnostic, not proof of equality.
A clipped snapshot clearly says FIRST 128 ONLY, and an incomplete
range never presents a checksum. These controls do not expand the
reader's capture limit, read again, write files, or grant any authority.

### Theme and Style Studio

From **Apps → Appearance**, open **Theme Studio** by pointer or cycle to it with Tab or the arrow keys. Compare the real baseline and candidate swatches, navigate the palette list in either direction, pin or swap the comparison, and preview either side on the desktop. **Apply Theme** changes the session's live palette; dismissing an uncommitted preview leaves it unchanged. **Reset Pair** resets only the comparison and **Back** returns focus to Theme Studio in Appearance.

Open **Style** in Theme Studio to preview focus accent, wallpaper direction or flat background, uniform title chrome, and a quiet dock. **Reset Style** clears the draft; **Cancel** discards it, and **Apply Style** keeps it for this session. Existing accessibility contrast and flat-wallpaper overrides retain priority. Neither Studio writes files or changes app clients.

In the native desktop, **Recipes** keeps two saved theme/style combinations for the remainder of the compositor session, even after closing and reopening Apps. Only explicit Save Applied or Save Draft updates a slot. **Recovery** shows the two slots that Undo or Redo would restore before any mutation. Undo and Redo restore the entire previous slot arrangement as one operation, not the applied theme or style; the preview stops when entering recovery. Clear, save, and swap create a recovery point only when the shelf actually changes. A new mutation replaces old redo; Forget discards the recovery point without clearing either slot. Nothing survives a compositor restart or reboot. Slint's size-bounded pilot retains its existing temporary recipe controls.

### Session controls

In Apps, click **Session Controls** or press **J**. The panel reports the active app and offers **End Session**, **Restart**, and **Power Off**. End Session stops the desktop services; firmware actions require an available platform transition. PID1 still requires a successful selected-volume disk sync before any of these actions can run.

Selecting an action opens a confirmation with **Cancel** focused. Press **Y** or click **Arm Action**, then press **P** deliberately to submit. Enter alone never submits power. Use **Cancel**, Backspace, **A**, or click outside to abandon the request. The panel does not forward its input to Terminal or the legacy power shortcuts. Input loss and compositor replacement discard pending consent. The original non-modal **q**, **Shift+R** and **Shift+S** paths remain available; a trailing power key when leaving Session is ignored until a regular desktop key.

### Native Files minimize and restore

Files now has its own title-bar minimize button, distinct from the
existing rightmost Tile/Restore action. Minimizing Files keeps Terminal
visible and focused; it does not close Files, its read-only listing, or
its existing client surface. Click the Files dock tile or use the
existing keyboard Files selector to restore the exact retained window.
In tiled mode, minimizing first restores the original floating positions.
Undersized experimental windows omit the control and its hit target.

For keyboard-friendly control, open **WINS → VISIBILITY**, or search
**visibility** in the Command Palette. The dedicated view provides
Hide/Show for each existing client and Show Both. It exposes the live
active/minimized status and never closes or launches an app. The same
view can be selected as a **VISIBILITY** dock pin; applying a pin only
changes the shortcut, not the workspace.

**UNDO VIS** and **REDO VIS** recover the last ordinary visibility and
focus change without replaying window coordinates. Pointer movement and
closing the view do not invalidate them. External focus, visibility,
position, extent or tiled-layout changes invalidate the reference;
a hide that exits tiling does not pretend to undo the previous layout.
Position Undo/Redo and Focus Layout's reviewed placement are independent.
The visibility view shows the exact upcoming Files and Terminal states
for both Undo and Redo. An unavailable or stale reference displays NONE
for both clients. The thirteenth Desktop Tour lesson opens this real
view without changing client state and returns directly to the lesson.



### Reversible window dragging

Dragging a window title now records one Organizer Undo for the completed
placement; Layout Memory also supports Redo. Returning to the starting
position or interrupting the drag does not create a fake placement
operation. Focus, visibility and client sizes are not replayed by Undo.

The native **WINS → DRAG SNAP** control is off by default. When enabled,
held title motion attracts a window near a legal work-area or visible
peer edge. The adjacent **SNAP 8 PX** control cycles 8, 16, and 4
pixels without moving any window or changing keyboard precision. The
range is session-only and returns to eight pixels after restart. In **Peer Alignment**,
**SNAP BOTH** cycles **SNAP AREA**, **SNAP PEER**, and back. This filters
attraction candidates only, never the legal work-area clamp. With a
permanent accessibility focus outline, the temporary guide uses amber
instead of cyan. A temporary contrasting title-frame cue
identifies the attracted axis and disappears on release or interruption.
A stationary click never moves a window; minimized peers are ignored.
Turn the session-only option off to restore precise unsnapped dragging.

**WINS → PRECISION MOVE** has independent Files and Terminal drag-lock
controls. Locking a client prevents accidental motion from its title
bar, while allowing ordinary focus, minimize, tile and explicit
Organizer positioning. A pin cue appears in the reserved title lane
when space permits; it is decorative and does not grant file or
security authority. Unlocking restores normal dragging without changing
a window's geometry. Both clients start unlocked on a fresh session.

**Peer Alignment** also offers **AXIS FREE**, **AXIS X** and **AXIS Y**.
An axis constraint fixes the perpendicular coordinate at the actual
title-drag capture origin, including while magnetic attraction is on.
Motion confined to the disallowed pointer axis cannot trigger a snap.

For all drag preferences in one place, open **PRECISION MOVE → DRAG SETTINGS**.
It exposes the same snap toggle, strength, target scope, axis and the two
client locks without changing window positions. **RESET DRAG** restores
the session defaults; **UNDO RESET** recovers the exact preceding
preference values. Any new drag-preference edit expires that undo.
Neither reset nor undo alters keyboard precision or window placement
history. Back returns to the original Precision control.



## Native UI source and host checks

The Rust sources are grouped by owner under [`userland/rust/src/ui`](../userland/rust/src/ui):

| Directory | Owns |
| --- | --- |
| [`shell`](../userland/rust/src/ui/shell) | PID4 compositor policy, launcher, windows, display, appearance and accessibility |
| [`files`](../userland/rust/src/ui/files) | PID2 listing, selection, read leases and read-only file panels |
| [`notes`](../userland/rust/src/ui/notes) | PID3 graphical Notes form, shared-name picker and draft tools |
| [`terminal`](../userland/rust/src/ui/terminal) | Terminal editing, the bounded request codec and the input admission state machine |
| [`shared`](../userland/rust/src/ui/shared) | Validated directory listings, application pixel surfaces and startup contracts |

The programs still run as the same separate processes. This source layout
does not grant one application another application's access.

Run the same host-side suites used by desktop CI from a repository checkout:

```bash
bash tools/ci/test-desktop-ui-host.sh
```

Use `alpha` for the small-screen and Files subset, or `normal` for the
window, startup, pixel and broker subset. Each run retains separate compile
and test logs in the output directory; it does not require QEMU. Runtime
boot and physical-key evidence still comes from the QEMU jobs.

## Native screen diagnostics

Display and Windows → Screen Check includes **RGB** (six exact RGB/CMY
swatches), **Grid** (one-pixel vertical and horizontal stripes plus a
checker sample), and **Ends** (six near-black and six near-white steps
for inspecting subtle shadow and highlight detail). These live framebuffer diagnostics let users spot channel
swaps, geometry and lost detail; they do not calibrate the display or
qualify physical hardware. All controls are keyboard- and pointer-accessible
and returning to Display preserves window state, focus, and settings.
The separately budgeted opt-in Slint pilot retains its existing three samples.

Display and Windows → Tools → Overlap now also shows a live window
arrangement map: solid outline for the active window and dashed outline for
the other visible window. The map normalizes each display axis, clips
out-of-bounds geometry, and omits minimized windows. It is an informational
view, not a move/resize target. The existing overlap percentage remains
based on the actual window bounds rather than the scaled diagram.


### Getting started with the native Desktop Tour

Open Apps, Settings, Shortcuts, Getting Started, then Desktop Tour. The twelve
native lessons now include Files and bookmark review, Notes and explicit save
confirmation, the read-only session power guide, and the native Desktop Tools catalog. Use Previous/Next,
Toggle Read, Next Unread and Details with either keyboard or pointer; progress
is session-only. Try It shows Files, opens App Search for Notes (it does not
open or edit a note), or opens the read-only power guide (it never arms or
submits a power action). For Desktop Tools, Try It opens the existing
Calculator/Converter/Data Size hub without launching a client or changing
window state. Back from a tool returns to the catalog; Back from the catalog
restores the lesson, read count and details. The optional Slint pilot retains its six lessons.

Use **Lesson List** to browse all ten topics over two pages, with READ/NEW
status next to every title. Tab/arrow keys or pointer selection navigate the
list. Enter or click a lesson to jump to that topic without running Try It or
marking it read. Back Tour returns to the same lesson and detail state; reopening
the list focuses the current lesson. The list and read marks stay session-only. Reset Tour first shows the exact
current lesson and read count and requires a separate confirmation. Cancel
keeps the progress; Undo Reset restores the previous lesson, read marks
and expanded detail once. A real subsequent lesson or read-state change
supersedes the recovery point. No app, settings or file changes occur.

## Display Tools overview and session reset (native desktop)

Settings → Display → Tools now reports the real active grid spacing, spotlight
and work-area guide together. High Contrast reports spotlight and work-area
guide as paused, rather than disabled, because their requested settings are
retained. **Reset** disables all three aids together; **Undo** restores the
exact previous combination once. A later real individual change supersedes
the recovery point, but choosing an unchanged value preserves it. Both
actions are reachable by keyboard or pointer. Disabled choices are skipped;
after reset focus moves to Undo. No other accessibility setting, theme,
client window, input authority or disk content changes. The optional Slint
pilot keeps its previous controls.

Native Screen Check → Labels now reflects the active **Large Labels**
reading preference using the same bounded glyph renderer as ordinary
native controls. With the setting enabled, short panel and button text
samples fit at full 3× scale; normal-size samples and the opt-in Slint
pilot remain unchanged. The view is a read-only visual check, not a
display calibration or preference change.


### Review and apply a display preset (native desktop)

In Settings → Display and Windows → Tools, open **Display Presets**. Focus
Work enables Spotlight and Work Area with the grid off; Grid Work enables
the 32-pixel grid and Work Area with Spotlight off; Clear Aids disables
all three. Review shows the exact current and proposed values side by
side. Cancel is initially selected and nothing changes before Apply.
High Contrast still pauses Spotlight and Work Area rendering, as it did
before. Their stored choices are visible and resume if contrast is turned
off. Apply changes the three existing session flags atomically; Undo on
Display Tools restores the previous setup once, sharing the existing reset
recovery slot. After Undo, **Redo Review** in Display Presets shows the
exact undone combination alongside the current settings; Cancel preserves
both settings and redo, while Apply restores the undone combination and
re-enables Undo. Reapplying an identical preset preserves recovery; a real
subsequent manual edit supersedes it. Back and Cancel restore entry focus.
The action never moves windows, changes input or screen modes, writes
storage, or expands the optional Slint pilot.

### Repeat the previous calculator operation

After a successful explicit calculation, the calculator shows the last
operator and exact second operand on the **Repeat** row. Press Equal again
to apply that operator to the current result; each successful press records
the actual new calculation in the existing four-entry session history.
Overflow preserves the prior result and history. Starting a new entry,
signing/deleting, selecting a new operator, clearing, or explicitly
recalling a saved or memory value removes the repeat operand; clearing
history also removes it. Nothing repeats through focus movement, preview
or opening another desktop tool, and no application or disk action occurs.

### Read appearance contrast with large labels (native desktop)

Theme Studio → Ratio uses the same five opaque palette role pairs and exact
pass/fail math with Large Labels. The comparison keeps all five role names,
base/candidate names and unrounded threshold decisions readable with taller
keyboard/pointer targets. Select a role for the actual foreground/background
swatches, full hex values, ratio and the 4.50 minimum legend. Back restores
the same role focus; closing the Studio discards any preview, never applies
a theme, changes the windows or overwrites accessibility preferences. Normal
label mode and the opt-in Slint pilot retain their previous behavior.

Calculator Memory: after Undo, the title-band control becomes Redo. Focus
previews the exact previous register (including empty), and only explicit
activation changes memory. A new effective Store/Add/Subtract/Clear discards
redo; calculation, history and current input stay unchanged.

Number Converter: Duration Build Undo now offers explicit Redo for the exact
seconds and whether a value was entered. Cancel and switching display base
keep recovery; editing the number or a new effective Apply supersedes it.

Number Converter Bit Position: OPS previews the exact unsigned hexadecimal
result of setting, clearing, or flipping the selected bit. It never changes
the typed word, selected bit, file, memory register, or calculator input.
Back returns to the same bit.

Data Size Fit: Usage shows whole percent used (rounded down), exact spare or
shortfall bytes, and explicit missing, zero-limit or over-capacity states.
It compares the two entered registers only; no actual device is read.

Desktop Tour has twelve lessons across three index pages. Session Status
opens the live status tray without changing settings or launching an app;
its explicit Close returns to the same lesson and preserves read progress.

Appearance practice also offers a dedicated Tour return, including after
closing Theme Studio. Explicit theme choices remain in effect unless Revert
is used; lesson position/read marks remain unchanged.

Application Launcher practice keeps real Apps choices available and adds a
temporary Tour return in its header. Keyboard and pointer return without
launching an app or marking a lesson read. Closing Apps discards the route.

Calculator Memory HIST opens a review-only picker of retained calculations.
Choose a result to preview the existing register and exact signed candidate;
Cancel changes nothing, while Store changes only memory and can be undone.
The unfinished current calculation and history are preserved.

The memory-history review also supports checked Add and Subtract using the
selected historical result. Focus previews the exact new register; an
overflowing action is unavailable, and pending calculator input stays intact.

Window Organizer practice opens the real organizer, uses the existing
preview/apply rules, and offers a dedicated Tour return. Closing the practice
discards unconfirmed previews, retains explicit moves, and preserves the
lesson progress without launching another app.

App Search edit recovery shares the Back row only when Undo or Redo is available, keeping the entire App Search title clear and preserving the Clear and Commands locations.

Screen Check PIX displays physical one-pixel RGB stripes alongside two-
pixel CMY patterns. It supplements the grayscale grid and channel ramps,
uses exact framebuffer values regardless of theme, and changes no settings.

Data Size Fit Limit Units compares the maximum whole decimal and binary units
that fit inside the entered capacity, distinct from the rounded-up required
count. It reads neither physical storage nor any file, and keeps the plan
and both inputs unchanged.

Data Size Fit Usage also reports the floor percentage of spare capacity when it fits, or the floor percentage of the requirement covered when it does not. These are derived solely from entered byte values, and zero or missing limits never become fabricated device readings.

Number Converter Byte Order now offers a read-only WORD view of the high and low 16-bit halves in decimal and hexadecimal. Back restores the original byte view and focus; no memory is read and typed input cannot alter the reviewed value.

Files Reader class totals now open a floor-percentage breakdown with P. It uses all bytes of the current snapshot, page, or selected range rather than the active class filter; empty scopes show N/A. Tab returns to counts and retains the same reader location, selection, and filter.

Calculator exposes UNDO in place of CE only when a valid staged operation has no second operand. It restores the first signed value without adding history or changing memory; C provides the same physical-key path. A typed or invalid second operand must be explicitly cleared before operator cancellation.

Data Size Limit Units now offers PAD FIT to review whether allocation in the selected rounded SI or IEC units actually fits the separately entered capacity. It distinguishes payload fit from padded allocation shortfall, rejects out-of-range arithmetic, and preserves all entered registers and plan settings.

Data Size percentage calculations use seven bounded binary scaling steps
instead of 100 additions per percentage. The floor result is unchanged for
every valid unsigned 64-bit input, with no wide multiplication or overflow;
host tests compare exhaustive small inputs and deterministic 64-bit samples
against an independent wide-integer oracle.

Theme Studio contrast comparison now opens CHANGE to show signed differences between the displayed baseline and candidate token ratios, plus whether each role gained, lost, or retained its threshold status. It uses the same five token pairs, does not apply a theme, and returns to the original comparison.

Native Workspace Grid offers a 16-pixel spacing alongside Off, 32 and 64. It remains an exact physical-pixel guide behind windows, does not snap or move them, and participates in existing display reset/preset undo and redo. The optional Slint pilot retains its established controls.

Display Presets now includes Fine Work: a 16-pixel workspace grid plus work area guide, with spotlight off. Its review explains the exact changes before Apply; Cancel changes nothing, and existing undo/redo restores the prior settings atomically.

Notes Word Navigator previews the exact one-based column of the selected word and provides H/E shortcuts to the first and last words. Navigation stays read-only until Enter jumps or S selects; cancel preserves the original cursor and draft, including empty drafts.

In the native 40-byte and 256-byte multiline Notes editors, open Tools
with Up and choose **G GO**. Enter an exact zero-based byte offset, or
choose **H HOME** / **E END** to preview the beginning or end. The page
shows the target's one-based visual row and insertion column, including
soft-wrap and actual line-feed boundaries. Enter moves the cursor only;
Tab cancels without changing text, cursor or edit history. An out-of-range
or overlong number cannot silently truncate or dispatch a save.


Converter WORD review can toggle signed 16-bit decimal interpretation independently for both halves while retaining their identical hexadecimal bits. The original unsigned 32-bit value and both byte orders remain unchanged; Back resets the temporary interpretation.

Calculator History SUM reports the count, minimum, maximum, and exact wide signed total of the four retained results. It does not create a calculation, overwrite pending input, or change memory. Back restores History focus and the list remains editable through its existing explicit controls.

Byte Order SWP previews two distinct read-only conversions of the typed 32-bit word: reversing all four bytes or exchanging its two 16-bit halves. Both decimal and hexadecimal values are shown, with no memory read, storage access, or mutation of the original input.

Files Reader Byte Detail offers N NEAR to inspect the nearest occurrence of the selected byte to the current reader location, restricted to the active scope and class. Equal distances resolve to the lower byte offset. Enter still explicitly jumps; cancel does not change the location, range, or navigation history.

Calculator History EXACT STATS shows the mean and median of retained signed results as exact integer quotients, signed remainders, and denominators. It uses wide intermediates, does not round away fractional values, and preserves the original result sequence, current expression and memory.

Files Reader text-match listing now has C NEAR to review the exact match start closest to the current reader location, using the same lower-offset tie rule as Byte Detail. Search rule and scope are preserved; Enter is still needed to jump.

The native Apps, Settings and other ordinary shell-modal panels now use a
small rounded outline and heading, without changing their rectangular input
fence or window geometry. High Contrast retains square high-visibility
edges, and joined command refinements retain their original rectangle.
The independent host pixel contract checks both supported viewport sizes;
the ordinary QEMU launcher scenario also checks the exact corner/background
and border pixels. This is native software chrome, not a Slint or GPU change.

Native dock tiles now use softly rounded corners and a matching active
underline. Their keyboard shortcuts, full pointer hit rectangles and
focus behavior are unchanged. High Contrast, the dock focus marker and
outlined dock-key aids retain the original square tiles. The historical
full-frame palette fingerprints still verify every pixel outside the
independently checked dock corners, including all six palettes.

The native Files service's green **V Browse/Close** badge is now a real
pointer target as well as a visible shortcut: click it while Files is
foreground or press V to toggle the same read-only browser. An initial
click on a background Files window only focuses it. A held or quarantined
pointer cannot toggle it repeatedly, and an open shell modal still owns
the press. The PID1 broker reuses the existing browser action; there is no
new filesystem or physical-input authority for Files.


**Display Tools → Overlap → Usage** shows the live work-area geometry:
total usable area, occupied union of visible window bounds, remaining
free area, and floor used percentage. The top bar and dock are excluded;
overlap is counted once and minimized windows are omitted. This is not
a GPU, pixel-opacity or physical-monitor measurement. The keyboard and
pointer route is read-only, and Back returns to the same overlap panel
without changing window positions, focus or display settings. Arrange opens
the existing Window Organizer with a return to Usage; no move occurs until
an organizer action is explicitly applied.
