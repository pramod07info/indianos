# Files Saved View Preview

In Files, press **V** to browse, then **W** for Saved Views. Press **S**
to put the current view in the selected slot. The slots are session-only
and store filters, sort order and selection, never file contents.

Press **P** to preview the highlighted slot against the current listing.
The preview shows how many entries match, the saved search and extension
criteria, and which entry would be selected. If the previous selection
is no longer available, it shows the first current match. Use the arrow
keys to check another slot. **Enter** applies a valid view; **Tab** backs
out unchanged. A missing slot or unavailable directory never applies.

Preview uses only the already validated directory names. It does not
read file contents, refresh the listing, or write anything. **Enter**
from the original Saved Views page still applies the selected slot directly.

## Name and compare saved views

In Saved Views, highlight a saved slot and press **N** to name it. The
12-character limit accepts letters, digits, spaces, hyphens and underscores.
**Enter** confirms, empty Enter removes the label, and **Tab** discards the
draft. Updating a slot preserves its name. Clearing a slot removes both its
criteria and its name. Names are session-only.

From **P** Preview, press **I** to compare the current and saved view. It
shows both match counts, how many entries would become visible, and how
many would become hidden. Sort order alone does not count as a membership
change. From the comparison, press **S** to list entries that would show or
**H** to list entries that would hide. Each page shows a name and whether
it is a file or folder. Use **Up** and **Down** to browse entries in that
view's display order. Use **S** or **H** to switch lists directly. The
comparison and detail screens identify the saved slot and its name.
Empty categories show **No Entries**. **Tab** goes back one step at a
time, while **L** returns straight to the unchanged Files listing.
Inspection never opens a file or applies the view. To apply, return to
Preview and press **Enter**. Saved Views also keeps its existing direct
**Enter** action.

## Update or clear a slot

**S** saves immediately into an empty slot. For a filled slot, **S**
shows the slot and name before replacing its criteria with the active
view. The name stays. **U** shows the slot and name before clearing
its settings and label. Neither action changes any file or applies the
saved view. Press **Enter** to confirm or **Tab** to cancel. The result
stays visible until **Tab**, so repeated Enter cannot apply a view.

## Inspect and copy

Press **O** for Saved View Options. **C** shows the active view's match count,
scope, sort, search rule, name filter and extension. It does not select or
apply a slot. **K** copies the highlighted slot, including its name, into an
empty slot without changing the active Files listing. With no empty slot,
copying makes no changes. The source slot stays highlighted. **C** and **K**
also work directly in Saved Views.

From View Impact, press **C** for Rule Differences. It compares the saved and
active name filter, match rule, extension filter, and scope/sort, even if
both views currently show the same entries. Selection and file contents are
not compared. **Tab** returns to Impact; **L** returns to the unchanged listing.

When both slots are occupied, **O**, then **X**, swaps their order. Names,
criteria and saved selection move together, and the highlight follows the
same view. This does not apply either view. The single-use View Recovery
action **U** reverses the last swap and restores its prior highlighted slot;
a later actual preset edit supersedes it.

## Try a saved view and go back

After applying a saved view, open **W**, **O**, **R** (View Recovery).
**J** returns to the listing state immediately before the last successful
Apply, including name and extension filters, match rule, scope, sorting and
selection if the entry still exists. A missing selection falls back to
the first current match. It does not restore file contents or read them.
An Apply that actually changes the validated listing state replaces the
saved return point. Applying the active view again preserves the previous
useful recovery point. Returning consumes it.

Before confirming an update to an occupied slot, **I** reviews which rules
would change (including name/extension criteria, matching and scope/sort).
**Tab** goes back to the confirmation without applying or updating it.

After confirming an update or clear, **R** opens recovery (also available via
W, O, R). **U** restores the previous preset and its label without applying
it. Saving or copying into an empty slot can restore that slot to empty,
and a real rename or pair swap is also recoverable. The restored slot is
highlighted. Recovery is single-use and later actual slot edits supersede
it. Confirming an identical name does not discard recovery. If the listing is unavailable, return is disabled until
refresh succeeds. Both recovery points are session-only and independent.

The native Files browser uses two clear pixel rows between each text line. Its opaque upper client strip masks the fallback header, including the left margin; closing the browser clears only that strip. The service badge retains its lower edge, and Open in Notes uses the same shared geometry for drawing and pointer input.

## Numeric filename order

In the read-only Files listing, **A** opens Listing Overview. Choose
**N NUM** by keyboard or its visible left footer lane to apply natural
filename order to the same validated directory names. For example file1,
file02, file2, file10 appears in numeric-run order, with exact raw-name
order breaking equal-number ties. No integer-size limit or metadata
lookup is introduced. Filters, scope and the exact selected item remain
unchanged if still present. **S** from this mode returns to the existing
disk-order cycle. The mode is included in ordinary saved-view snapshots
and current-view readouts, and preview/apply/recovery retain existing
session-only semantics. The middle Overview footer is Refresh, the
right is Back; unready listings cannot apply numeric sort.

Existing PID2 read-only authority is unchanged. Independent host tests
cover ordering, deterministic equal-number ties, filters/selection and
saved-view restore. The existing separate read-only Notes/Files QEMU
fixture contains four numeric filenames for actual pointer sorting,
visible row order, and unchanged media checks; guest results remain
pending on the exact future PR.


A new effective numeric sort records the prior validated listing in the
existing one-shot View Recovery. W → O → R → J returns that exact previous
order, filters and selection, with the same missing-entry fallback as an
ordinary saved view. Repeating numeric sort while already active cannot
replace that reference. This is session memory only.

When a previous listing is available, Overview's middle footer becomes
**U Undo** (keyboard or pointer); R remains available as a key-only
refresh. This calls the same one-shot listing recovery as W → O → R → J.
When no prior listing is retained, the middle footer is Refresh again;
when a listing is unavailable, sort and undo cannot apply.
