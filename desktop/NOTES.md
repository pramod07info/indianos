# Home Canvas Notes

Open Terminal, press **Enter**, type **notes**, and press **Enter** again. The form
runs in Terminal's existing window. It is keyboard-driven, not a separate app.

- **N** starts a new note. Enter a name, press **Enter**, then type the note.
  Nothing is created until you press **Enter** on the text page to save it.
- **O** opens an existing note by name from the shared folder. The form displays
  the exact saved text. Edit it and press **Enter** to save changes. Enter
  on unchanged text never writes to disk.
- **Up** on an opened note offers **Save Note Copy**. Choose an unused name and
  press **Enter**. The copy contains the current draft, never overwrites an
  existing note, and does not change the original. Use **Up** or **Tab** to
  return to the draft without saving a copy.
- **Down** on a changed note previews the saved text. Press **Down** again to
  compare it with the draft. **R** restores saved text locally; **Enter** keeps
  the draft. Neither preview writes to disk.
- **H** on the Notes menu opens six read-only help pages. Click **PREV** / **NEXT** or use **Up** and
  **Down** to browse, and **Enter** to return.
- **R** on the menu opens up to four recent note names, newest first. Use
  **Up** or **Down** and **Enter** to reopen a note through the normal read
  permission check. **D** forgets a single entry; **C**, then **Y**, clears
  history. Forgetting history never deletes files. Recent names last only
  for the current Terminal session and are never written to disk.
- **P** in Recent Notes or Browse pins the highlighted name in Favorites.
  A duplicate is ignored; a full list (four names) never evicts another pin.
  From the Notes menu, **P** opens Favorites. **Up/Down** select, **M** moves
  the highlighted pin to first, and **D** removes it from Favorites only.
  A separate **Enter** checks permissions and reads the name through the existing
  broker. If a note is missing or unreadable, the pin is retained until removed.
  Favorites survive closing Notes and clearing recent history in the same Terminal
  session, but reset on reboot. Pinning, moving or removing never writes a file.
- The title and status distinguish a draft, a saved note, and a failed request.
  If a new name already exists, it is not replaced. The form keeps the draft.
  Press **Up** on a new note's text page to correct its name.
- **Tab** leaves a clean form. For notes opened from Browse, Recent or Favorites,
  Tab returns to the originating list; Browse retains its current filter, rules
  and selected row. Recent returns to the freshly opened name at the top.
  The ordinary Notes menu and direct Open by Name still close as before.
  When a draft would be lost, Tab asks first:
  press **D** to discard the draft and return to its originating list (or the
  Notes menu for direct opens), or **Enter** to keep editing. From the menu, **Tab** closes Notes. Nothing is written
  on the confirmation screen. An input-loss notice discards the uncommitted
  draft and requires **Enter** to start again.

## Edit Tools

On the new-note text page, press **Down**. For an opened note, press **Down**
when unchanged, or **Down**, then **T** from the saved/draft comparison.
**Enter** on the Edit Tools page returns the edited text to the draft, without
saving. **Q** or **Tab** on that page cancels the tools. Press **Enter** again
on the ordinary Notes text page to save.

- **Up/Down** move left/right, **H/E** jump to start/end, and **P/W** jump to
  the previous/next word. **I** inserts at the cursor; **Tab** stops inserting.
- **B/X** delete before/at the cursor. **U/Y** undo/redo the last edit.
  **K**, then **Y**, clears the workbench draft; **F** resets it to the text
  present when the tools opened. **4** shows the keyboard help pages.
- **2** opens cleanup previews. Use **Up/Down** to browse, **Enter** to use
  the preview, or **Tab** to return unchanged.
- **3** shows usage, available space and words. Use **Up/Down** to switch
  to composition and the first changed position relative to entry.

See the [30-behavior batch ledger](NOTES_WORKBENCH_TASKS.md) for exact scope.

This is an initial single-line editor: names are at most 13 simple characters,
and note text is at most 20 printable characters. Both match the existing
bounded storage path. A new note and its initial text are committed in the
existing VFS create transaction, not a two-step touch-and-replace. Opening is
read-only, and successful saves use the existing Files refresh. Files remains
read-only and the compositor has no write authority.

For the short Notes Edit Tools, Find, Replace Match and Replace All also
fail closed on a twenty-first printable character. They display **Max 20
Use Backspace**, keep the retained input for review, and reject Enter
until Backspace explicitly acknowledges that input or Tab cancels. An
overlong replacement cannot produce even a draft mutation preview. A
second Backspace edits the retained input, and an empty explicitly
confirmed replacement remains valid. Prior cursor, undo and redo remain
unchanged when the entry is canceled.

## Open from the desktop

In the default desktop, choose **Apps → Notes** by mouse or keyboard. You can
also open **Apps → Search**, type `not`, and press **Enter** on the Notes result.
In the native desktop, **Apps → Search → Commands**, search `notes` or
`journal`, and select **Open Notes** through the same validated launcher
route. Command Review and Recent Commands use the same explicit Open App
action; preview alone never reads, writes or changes the editor.
If Terminal has an active command or draft, choosing Notes restores that work
rather than replacing it. Close the active editor before trying again. The
idle Terminal **N** shortcut remains available.

Choose **B → Enter** in Notes to list shared files. Filtering only changes
the list on screen; a separate **Enter** on a selected result opens it.
If nothing matches, press **C** to clear the filter locally, or **F** to edit it.
An empty or folder-only list says **No browsable files**. If Browse cannot load
a complete list, press **O** to enter an exact name, or **R → Enter** to retry.
**O** is also available from results. Entering a name doesn't open anything:
press **Enter** to open it, or **Tab** to return to Browse without reading.
Saving still requires its own confirmation. The Slint About pilot does not
add a launcher entry.

### Browse options and quick navigation

Press **I** from a loaded Browse listing to inspect the selected result's
position and the total number of matching names. **S** reverses the
alphabetical sort, keeping the exact selected name if it remains present.
**M** switches between case-insensitive contains and prefix matching; if
the previous selection no longer matches, the first match is selected.
**H**/**E** jump to the first/last result from Browse or its options screen.
**Tab** returns from options. Enter on options never opens a note. The rules
and counts use only the validated names and survive a Refresh within Browse.
An empty result shows 00 OF 00; an unavailable listing never opens a stale
name. A new Browse starts with the default alphabetical contains search.

## Open the selected item from Files

In Files, press **V** to browse. Select a file and press **D**, or click
**D OPEN IN NOTES** while Files is focused. **Enter** on the ordinary Files
list still gives a preview. The Notes confirmation shows the exact filename:
**Enter** reads it through the existing Notes path, and **Tab** returns to the
same Files view without opening it. Folders and long names are not eligible.
Unreadable files and content outside the current plain-text limits are rejected
on confirmation. If another Terminal command or Notes draft is open, close
it yourself and try again. Closing the handoff returns focus to Files; saving
or copying still requires a separate confirmation in Notes.

## Verify a save

On the **Note Saved** or **Note Copy Saved** screen, press **V**. The screen
shows which name will be checked. **Enter** reads that name through the
existing permissions and compares the full text byte for byte with what you
saved. **Tab** backs out without reading. Notes reports an exact match,
different text, or a read failure. The check never writes, replaces the draft,
or verifies physical durability on its own.

From Browse or Recent Notes, **V** inspects whether the highlighted exact name
is pinned. **P** pins and **U** unpins without opening or reading a file; **Tab**
returns to the same selection. A full or empty Favorites list never changes
another pin. The ordinary Favorites panel remains available from the menu.

From Browse Options, **Q** shows the exact active search (or No Name Filter)
and matching/sort rules. **C** returns the rules to default and **U** restores
the last changed criteria and prior selection where still present. A redundant
reset does not replace the recovery point. Undo is single-use, and selection
is reconciled on refresh; all these actions are local to the validated listing.
**P** previews the prior exact query and match/sort rules; **D** shows the
name and position that would be selected using the current validated listing.
If the previous selection disappeared during refresh, the preview predicts
the first matching name in the prior order, or No Matching Files and 00 OF 00.
**Q** returns to rules; Enter on either preview is inert. **Tab** cancels;
**U** explicitly restores the prior criteria and name from either preview
using the existing one-shot recovery. **X** forgets the prior rules without
modifying the live criteria or selection. Nothing in the preview reads a note.

After an explicit normal Save for a note opened from a list, **Tab** returns
there as well. The Save a Copy receipt and Files-to-Notes handoff retain their
existing exit behavior. Returning to a list does not read or write note data
or automatically refresh the directory; Browse can be refreshed separately.
Input loss discards the editor and its list-return context.

## Recent and favorite list options

Press **I** in Recent Notes or Favorites to see the selected exact name and
its position in the bounded session list. **H/E** jump to the first or last
name; **Up/Down** move one position. **Enter** on Options never reads a file.
**Tab** returns to the original list at the selected name.

In Favorite Options, **L/R** move only the highlighted pin one place earlier
or later, preserving the selected exact name. The first and last positions
are hard boundaries. Recent ordering is not editable. **C** opens a separate
Clear Favorites confirmation; **Y** clears pins, and **Enter/Tab** cancel.
Clearing pins does not clear recent history, delete files, or write to disk.
Input loss cancels the confirmation. Empty lists show **00 OF 00** and cannot
dispatch requests from Options. All effects are session-only.

## Session draft shelf

For a nonempty, valid but unsaved draft, press **Tab**, then **S** on
Discard This Draft to shelve the exact text in one bounded RAM-only slot.
This is explicit temporary recovery, not a storage write. A second draft
does not silently replace an occupied slot. If S reports Shelf Used, **I**
reviews the current shelved text and source name. **Up/Down** toggles between
the old shelf and the incoming draft, including its exact name. Enter in
review is inert; Tab returns to discard confirmation without modifying either
draft. **R** presents the incoming snapshot and a separate Replace Draft
Shelf confirmation. Enter/Tab cancels replacement; **Y** explicitly replaces
the one RAM slot only, then returns to the previous list or menu. The old
snapshot is intentionally discarded only at that confirmation. No storage
request is issued, and blocked or empty draft input cannot be shelved.

From Notes home, **S** opens Draft Shelf, with the exact source name and
text. **E** starts a new-note editing flow. For an unsaved new note, the
name is prefilled and can be changed. A draft originally opened from an
existing note always starts with a blank name for a new copy; it cannot
replace the original or a newer saved version. Enter on the shelf itself
does not open or save anything. As usual, Enter on a valid name opens the
text editor, and another Enter explicitly creates the note.

The shelf is retained through cancellation, failed creation, closing and
reopening Notes in the same Terminal session; successful explicit creation
from the shelf consumes it. **C** presents a clear confirmation with the exact shelved text and source name; **Y**
removes the shelf, **Enter/Tab** cancel. Input loss discards the active form
but cannot silently resume or clear a previously shelved snapshot. The
shelf does not survive reboot or a new Terminal session. It has no access
to Files or new storage authority, and clearing never deletes notes.

### Recover recent history or favorites

Open Recent or Favorite Options with **I**, then **U** to preview the
previous list and selected name. Use **Up/Down** to inspect every saved name,
or **H/E** for the first/last entry. The preview displays the position and
navigation hint; changing this cursor never changes the saved selection.
**Enter** does not read or restore a note. **U** explicitly restores list
membership/order and the prior selection; **X** forgets the recovery point;
**Tab** cancels. The recovery slots are independent, session-only, bounded
to four names each, and single-use. The most recent actual removal/clear
of Recent Notes or addition/removal/reorder/clear of Favorites replaces
that list's recovery point. A new successful open/save that changes Recent
ordering invalidates its old recovery; duplicate/no-op edits do not replace
the previous point. Nothing reads/writes note contents. For a permanent
session metadata clear, confirm the list clear and then forget its recovery.
The separate Draft Shelf is unchanged and still does not retain cleared drafts.

### Inspect and replace all draft matches

Within Find Results, press **H/L** to select the first/last result.
**M** shows the exact selected match (including its original case) and column.
Move with **Up/Down** or **H/L** and press **Tab** to return to results.
Enter in the inspection panel does not change the draft or cursor.

**A** from Find Results opens Replace All. Enter replacement text (empty
removes matches), then Enter to preview the full draft and the number of
non-overlapping occurrences. Replacement proceeds left-to-right, respecting
the current case rule; overlapping candidates are skipped and replacement
text is never searched again. An over-limit preview is rejected without
altering the draft. Tab returns to the replacement field; a separate Enter
applies the preview as one undoable draft edit. The original **R** replaces
only the selected occurrence. Neither operation saves to disk: use the
existing Edit Tools return and ordinary Notes save confirmation separately.

**W** toggles whole-word matching in Find Results; the position row shows
**W** while enabled. Adjacent ASCII letters, digits and underscores exclude
a candidate; punctuation, spaces and draft edges are boundaries. The mode
combines with case sensitivity, remains active while editing the query,
and applies to both one-match and all-match previews.

### Review draft history before applying it

In Edit Tools, **J** opens the draft history review. **U**, **Y**, and **F**
select the exact undo, redo, or original entry snapshot, respectively,
without changing the current draft. The preview shows the snapshot text,
saved cursor column and length. **D** compares the current draft (first
text row) with the candidate (second text row), reporting the first
differing column or no text difference; Enter on this comparison is
inert, and Tab returns to the preview. Enter on an available preview
applies only that draft edit, using the same undo/redo state as the
existing direct controls. Tab cancels without changing either buffer,
cursor or history. An unavailable snapshot never applies. The original
U/Y/F shortcuts still work. No operation submits a file request; Notes
requires its separate ordinary Save action to write anything.


### Inspect individual draft differences

In a history or checkpoint comparison, press **I** to inspect each differing
column. **H/E** select the first or last difference, **Up/Down** move one
position without wrapping. The screen shows the selected difference number,
total count, exact column, and current and target bytes in hexadecimal.
A missing byte is shown as `--`, distinct from a space (`20`).
Equal text shows No Text Difference. Enter does nothing in the inspector;
Tab returns to the same comparison. Only the existing explicit restore or
apply controls change the draft, and only a separate Save writes a file.

If an explicitly confirmed named read succeeds but the returned content
exceeds the existing 20-byte editor capacity or contains non-printable
bytes, Notes reports the corresponding limitation rather than silently
truncating it. Failed, denied or out-of-range VFS reads remain generic
errors. A failed Files handoff retains the exact selected name and displays
**Tab then O Reader**: return to the original Files selection and open its
existing read-only Reader if permitted. No read occurs on Tab or from the
error hint; retry still requires Enter. There is no new writer, permission
or storage capacity.

The normal-desktop acceptance matrix includes a separate disposable
GPT content fixture created by the real COW/VFS host tool. Its long text
and binary entries exercise the distinct Notes errors and the actual
Files Reader text/hex fallback using physical input, with exact screenshot
checks and a full unchanged-media comparison after synchronized shutdown.
The ordinary golden fixture is not modified.

The native Notes menu now supports clicking its visible **New**, **Open**,
**Browse**, **Shelf**, **Help**, **Recent** and **Favorites** labels.
The first physical press on a background Terminal only focuses it.
PID3 admits the pointer navigation only while the corresponding menu
label is actually visible. It cannot type into an ordinary Terminal
command or note name/draft, send Enter, read a file or save anything.
Browse/Open/New still require the existing separate physical confirmation.

Notes Help, Recent, Favorites, Shelf and the ordinary shared-name Browse
screen display a separate **Back** pointer label in the title's right
lane. These local navigation paths reuse the existing Tab return behavior,
including the original pin/list context when applicable. The button is
not rendered or admitted in an active name/text draft, a waiting state,
or the main menu, and cannot close or submit a draft.

Clicking the visible **Tab** label in the main Notes menu now closes
that menu, preserving its session Recents, just like the existing
keyboard close. It is a separate explicit close intent: clicking that
position in a note name, draft, confirmation or ordinary Terminal is
inert. The broker never treats menu close as Enter or a storage request;
if a Notes handoff had originated in Files, the existing return-focus
rule still applies.

The shared-name Browse screen's **Filter** and no-match **Clear** /
**Filter** labels respond to a physical click. They use the existing
local name-filter editor and its explicit Enter/Tab apply/cancel; never
read a note or issue another directory request. A click when the list is
unavailable or empty, or when a text input has already opened, cannot
invoke these listing actions.

### Native Terminal and Notes executable size

The normal desktop's PID3 build now selects whole-program LTO and one
code-generation unit in addition to its existing `opt-level=z`.
On the same source, both tested bare-metal Rust toolchains produced:

| Build | Rust 1.101 before / after | Rust 1.96 before / after |
| --- | --- | --- |
| Normal Terminal | 127 / 119 pages | 126 / 119 pages |
| Blocking-lock fixture | 127 / 120 pages | 127 / 120 pages |
| Two-writers fixture | 127 / 120 pages | 127 / 120 pages |

Each total includes the unchanged sixteen stack pages; the existing
128-page ELF admission check and zero-unresolved-import policy are
unchanged. This allows more development within the budget, not an
increase in application authority or document size. Legacy suite builds
and the other service targets keep their profiles. Actual QEMU UI,
physical-input and storage regressions must still qualify the resulting
ELFs before release. No speed improvement is claimed from ELF size alone.

### Longer multiline mode (native implementation, qualification pending)

On a valid New/Open Note Name screen, **Down** selects the longer mode;
**Enter** retains the existing short editor/read behavior. Opening a
longer document first shows the exact name and requires a separate Enter.
The candidate supports at most 40 printable ASCII bytes including
literal LF, not general Unicode or multi-kilobyte documents. Binary or
over-capacity content is refused rather than shortened. Newline is
**Down**; **Up** opens local cursor/undo/redo tools. Two text rows and a
paged preview preserve hard newlines and exact trailing spaces. **Enter**
previews the full proposed mutation, then a second physical **Enter**
confirms it; Tab cancels. Failed saves retain the draft. An uncertain
acknowledgement requires explicit exact readback; no blind retry.
Existing short Notes, Save a Copy and Files Reader are unchanged.
In longer mode, Up opens Tools and C enters **Copy Long Note**. Choose a distinct
valid name, preview the exact current draft, and confirm with Enter. The
copy is always a create, never a replace; a duplicate is rejected. Return
from the copy receipt to the original unchanged draft; copying does not
mark that draft saved. Files handoff now allows
Down on its exact-name confirmation to select the longer reader/editor;
a second Enter opens it, and a physical Tab returns to the same Files
selection/filter. Discarding a dirty longer draft first presents a local
receipt, then Tab returns without a write. The current native PID3 links on both tested
toolchains at 122–123/128 pages, including the existing sixteen stack
pages. Host state/codec tests are green; live QEMU persistence and
interaction qualification are still pending.


The longer editor accepts a precise click on a visible text cell to position
the local insertion caret, including in the second row and at the end of
a row. This is a separate authenticated physical pointer message, never an
Enter or a storage request. Blank space beyond the row and immutable save
previews reject cursor placement; the ordinary Terminal/name input and
legacy Notes menu controls retain their existing page guards.

Visible longer-editor local controls also support clicks: display the
Save preview, insert a line break, open Tools, move the cursor, undo/redo,
review a copy name, and cancel or keep a draft. The actual WRITE and
VERIFY confirmation labels deliberately remain physical-Enter-only.
Clicking a confirmation cannot issue either a read or a mutation.

The longer editor's title shows the exact one-based insertion column next
to the filename. The active row indicator identifies the current line.
Save preview displays its page count with L/R controls; either click L/R
or use the corresponding keys to review other pages without changing the
draft or committing. Only Enter confirms the actual write.

Longer Notes document names and body rows use the existing PID3 private
canvas with a local case-sensitive 5×7 face for all 95 printable ASCII
characters. This keeps lowercase and punctuation distinguishable, without
changing the kernel font, renderer authority, old short Notes glyphs or
Terminal shell appearance. The independent cold-boot verifier expects
mixed-case text and punctuation pixels as well as exact persisted bytes.


In the 256-byte editor, Tools → Find accepts at most 20 printable ASCII
characters. A twenty-first printable character displays **Max 20 Use
Backspace**, blocks Review and selection (including the former pointer
target), and does not search the silently truncated prefix. Backspace
first explicitly accepts the retained 20 characters; a second Backspace
deletes one character. Tab cancels and restores the local cursor and
draft unchanged. No rejected or canceled query reads or writes storage.


The separate exact-revision native Notes QEMU qualification keeps the
40-byte and 256-byte cold-boot sequences on independent disposable
volumes with separate sockets and evidence prefixes. The workflow may
overlap the two sequences when at least three effective runner CPUs and
the existing memory admission threshold are available. Otherwise it
executes the same suites sequentially. The original two exact manifests,
cold-reboot byte comparisons and independent pixel verification remain
required; a failed worker, missing completion or stale artifact cannot
pass or trigger a shortened retry. Host scheduling tests prove the
resource and failure contract, not actual elapsed QEMU speed.
