# Home Canvas one-week QEMU alpha

Target: **December 12, 2026**. This is the normal-user Home Canvas desktop
under x86-64 QEMU/OVMF. The ordinary native compositor, Files and Terminal
remain the baseline. This does not qualify real laptops, cover the developer
workstation or server editions, or establish Windows/macOS app compatibility.

## What must work

- Cold-boot the normal image into the graphical desktop without manual app
  startup, with genuine keyboard, mouse and visible keyboard focus.
- Open Apps, Settings, and the existing Files Reader. Users must be able to
  leave a modal without sending its keys to an editor or shutdown.
- Read the bundled shared note in Files, save a synthetic note through the
  existing scoped Terminal command and see the update in Files.
- Shut down reliably, cold-boot the same disposable volume and read back the
  exact note in both Files and Terminal. This is not a general writable Files
  manager or permission expansion.
- Verify keyboard reachability, high contrast, focus restoration and readable
  overlays at the supported small and typical emulator viewports.
- Verify any newly included features on the exact merged SHA. The optional
  Slint input, timer, theme, and switcher PRs are not counted before their
  required evidence exists. Native Settings is the fallback; upgrading every
  screen to Slint is not part of the one-week gate.

## Timeline and sequencing

| Dates (IST) | Outcome |
|---|---|
| Dec 5–6 | Freeze the above scope. Run focused alpha user journey and accessibility checks. Keep the module PRs moving while CI runs. |
| Dec 7–8 | Fix user-facing regressions, verify Files/Terminal durable workflow and small-screen behavior. Validate each pending module from its exact checked head. |
| Dec 9 | Feature freeze. Defer nonessential or unverified modules; no new UI rights or hardware requirements. |
| Dec 10–11 | Run the real two-boot user journey and mandatory desktop regressions on the integrated release candidate. Capture screenshots and compare retained source/hash receipts. |
| Dec 12 | Report what passed on main, what is deferred, and how to reproduce the run. No untested production claim. |

Develop independently while CI runs; merge normal green PRs one at a time.
Use the dedicated alpha check for fast feedback, not as a replacement for the
kernel, security, or normal-desktop workflows. Line count and mockups are not
criteria. If a blocking core journey fails near the deadline, report the exact
failure rather than calling the desktop complete.

## Evidence

The [alpha workflow](../.github/workflows/home-canvas-alpha.yml) builds the
default desktop and a disposable fixture from the pinned checkout, then runs
`tools/test_home_canvas_alpha_qemu.py`. Its receipt records the ISO, firmware
and fixture digests, real QEMU frames and both serial logs.
Separate 1280×800 and 640×480 jobs each require exact screenshot dimensions.
Both exercise the real keyboard-only Settings path, visible high contrast and
focus indicators, and restoration of the previously active window before the
save/reboot/shutdown journey. Display and Windows → Guide reports live Files
and Terminal status. The wide job tiles and restores the windows; the compact
job verifies disabled tiling is skipped. Both return to Display and reopen
Guide from the restored keyboard focus. The compact job changes only the requested
framebuffer mode; it keeps the ordinary native desktop services and selected
GPT fixture.
`tools/verify_home_canvas_alpha_receipt.py` rejects a wrong revision or missing,
changed, or inconsistent artifacts. Neither a receipt nor host tests alone
substitute for a successful live QEMU job.

## Notes: Find in Draft

In Notes, open Edit Tools with Down from a new note (or T from the open-note
comparison). Press 5, type a search query and press Enter. The results show
match number, total and one-based column. Up and Down wrap; C switches between
case-insensitive (CI) and exact-case (CS) matching; E edits the query. Enter
jumps to the match in Edit Tools and Tab leaves the cursor unchanged. The
20-character draft limit is unchanged. Search does not edit the draft, add
an undo entry, save a note or open a file. Saving still requires returning to
the normal Notes editor and using its separate physical Enter.

The normal-desktop QEMU journey checks the search field, match and case rows,
cursor jump, an insertion at that cursor, and undo before the separate save.

## Display Screen Check and Files Saved Views

Display and Windows → Screen Check previews six grayscale steps, a pair of
labels in the current theme, and the current focus indicator. It is a visual
check, not calibration, and does not change display or accessibility settings.
Back returns to Display and restores focus to Screen Check. The Home Canvas
QEMU journey checks the native patterns and keyboard focus at both viewports.

In Shared Files, press W to open two Saved View slots. Up and Down select a
slot, S saves or updates its sort and filter, Enter applies it, and U clears
that slot. Tab goes back without changing the view. Slots last only while the
browser is open. Applying a view uses the live directory listing and cannot
open or modify files; an entry removed since saving is never recalled.
The normal-desktop QEMU journey saves and applies both slots, then checks that
clearing one leaves the other intact.

## Notes: draft clipboard

Inside Notes Edit Tools, press 6 to start a selection at the current cursor.
Use Up or Down to extend it by a character, H or E to extend to an edge,
Y to copy, X to cut, or Tab to cancel. V pastes in Edit Tools. Cut and paste
are separately undoable and an over-limit paste leaves the draft unchanged.
The clip is available only until you leave Edit Tools; it is not a system
clipboard and cannot save or share a note.

The live Notes QEMU journey selects an exact range, cuts and undoes it, copies
and pastes at the cursor, then verifies undo before the separate save.

## Notes: replace a draft match

From Find in Draft results, use Up or Down to select a match, then press R.
Type the replacement and press Enter to preview the full draft. Leave the
replacement empty to remove the selected match. Tab backs out of the preview
without editing; Enter applies only the displayed match. An edit exceeding the
20-character limit stays in the replacement field; no part is applied. U and Y
undo and redo the replacement in Edit Tools. The existing separate Notes save
still controls whether a change is written to disk.

The live QEMU journey cancels a preview, then previews, applies, and undoes
a replacement through physical keyboard input before the separate Save.

## Notes: temporary draft checkpoint

In Edit Tools, press 7 to view one draft checkpoint. S captures the current
text and cursor, replacing any old checkpoint. The panel previews the kept
text and cursor. Enter restores it, Tab closes without restoring, and C clears
the checkpoint without touching the draft. A text restore is one undoable
edit; a cursor-only restore keeps undo and redo unchanged. The checkpoint is
cleared when Edit Tools closes; it is not a saved note, recovery file or backup.
The live QEMU journey checks capture, cancel, restore and undo before Save.

## Notes: draft word tools

Press 8 in Edit Tools to act on the word at the cursor. D previews a duplicate;
X previews deletion. Enter applies the preview to the draft and Tab backs out
without changing it. U undoes the edit. A duplicate that exceeds the draft
capacity is rejected; none of these actions saves the note.

## Terminal: pin a Command Guide example

Run `guide pin` on the selected read-only example. Later searches do not change
the pin. `guide pinned` shows it, `guide use` stages it as an unsent command, and
`guide unpin` clears it. Staging never dispatches; Enter on the staged command
is a separate action. The pin is session-local and cannot hold a write command.
Use `help pin` to see the controls.

## Additional Notes and Terminal tools

- **Word Navigator**: press 9 in Notes Edit Tools to browse words by their position; Enter jumps, and Tab cancels without editing.
- **Separator Insert**: press 0 to preview a dash, slash, or colon at the cursor. Apply explicitly; undo and the separate Save still work.
- **Swap Words**: from Word Tools, S previews swapping the current word with the next. It preserves case and the spacing between them.
- **Filename Preflight**: `checkname NAME` and `checkedit NAME` validate spelling and length only, not existence or access.
- **Integer Calculator**: `calc A add B` also supports sub, mul, div, and rem, with signed 32-bit bounds and divide-by-zero errors.
- **Text Meter**: `measure TEXT` counts literal bytes and nonempty space-separated words without saving the text or dispatching a command.

## Files listing tools

- **Listing Overview**: press A in the Files browser to see total and matched file/folder counts for the current validated listing.
- **Jump to Result**: press T, type a one-based rank, then Enter to select it in the current sorted and filtered list. Invalid ranks keep the selection unchanged; this does not open files.

## Display Tools

Open Settings → Display and Windows → Tools. **Workspace Grid** draws optional
32- or 64-pixel alignment lines behind the windows without moving or snapping
them. **Window Spotlight** dims the inactive window without changing focus and
pauses in High Contrast. Both start off and reset with the desktop session.

## Additional desktop tools (post-freeze)

| Module | Where to use it | What it does |
| --- | --- | --- |
| Range Case | Notes Edit Tools → 6 → select a range → U or L | Preview upper/lowercase for selected ASCII letters; Enter applies, Tab cancels. |
| Range Space Compaction | Notes Edit Tools → 6 → select a range → S | Preview collapsing repeated spaces only inside the selection; Enter applies. |
| Checkpoint Difference | Notes Edit Tools → 7 → D, after S keeps a checkpoint | Compare the current draft and checkpoint, then Enter to jump to the first difference without editing. |
| Radix Converter | Terminal: `radix 255` or `radix 0xff` | Convert between bounded unsigned decimal and hexadecimal. |
| Duration Formatter | Terminal: `duration 3661` | Format a bounded count of seconds as hours, minutes and seconds. |
| Literal Locator | Terminal: `locate an=banana` | Show the first one-based byte position and occurrence count for a case-sensitive literal. Count includes overlaps. |
| Extension Groups | Files listing: Z | Browse extensions matching the current search and scope. F switches the filter; Enter selects an unhidden result without opening it. |
| Listing Changes | Files listing: Y, then S to save a baseline and R to refresh | Compare added, removed, or type-changed entries in validated listings. C clears the baseline. |
| Work Area Guide | Settings → Display and Windows → Tools | Mark the inner workspace margin behind windows. Defaults off and pauses in High Contrast. |
| Window Overlap | Settings → Display and Windows → Tools | Inspect the intersection and share of the rear window covered, without moving either window. |

Notes changes remain in the draft and still require the ordinary Save action.
Terminal helpers do not dispatch filesystem or desktop commands. Listing Changes
keeps its baseline only for the current Files browser session. All Display tools
use the existing userspace compositor and do not change the default desktop.

## Files: filter and sort by extension (post-freeze)

From Shared Files, press Z to open Extension Groups. Use Up/Down to pick a
group and F to show only its files. The filter composes with name matching and
scope, supports files without an extension, and is included in Saved Views.
Use Z then C to clear only the extension filter, or X in the listing to reset
all filters. No group action opens or modifies a file.

From Extension Groups, S sorts the current results by their last extension
case-insensitively, with extensionless files first, filename tie breaks and
folders last. Selection stays on the same entry if it remains visible. The
normal S key returns to ordinary sort choices. Both behaviors are session-only.

After applying a filter, Z opens Extension Groups on the active group.
Use Up or Down to browse alternatives without first clearing the current
filter. F switches only the extension; the current name search, match mode,
and scope stay in place. Enter never changes the filter or opens a file.

## Browse and reopen a shared note (post-freeze)

With the desktop Terminal window focused and its command line closed, press
`N` to open Notes without typing a command. Choose `B`, then press Enter to
read the shared file names. The list shows file names, not note contents; folders
are not selectable. Up/Down moves through the names. Press `F` to filter by a
case-insensitive part of the name, Enter to apply, or Tab to cancel the search.
Backspace clears the query. Enter on a result opens that file as a plain-text
note if it fits the existing editor. Editing and saving still require a
separate Enter. Use `R` then Enter to refresh without losing the filter.

The picker uses the existing authenticated broker and the existing shared root.
If the complete listing does not fit the 63-byte reply or cannot be verified,
the picker shows **LIST UNAVAILABLE** and never opens a partial result. Use
Tab then `O` to open by exact name instead. The frozen alpha is unchanged.
