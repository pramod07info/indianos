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
not compared. **D Rules** opens exact current/saved scope, sort and match values.
**P Names** shows exact name and extension criteria, distinguishing any
extension from extensionless. P returns to order/scope. Enter is inert on
these review pages; Tab returns to Rule Differences. **Tab** from Rule
Differences returns to Impact; **L** returns to the unchanged listing.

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
**D Rules** offers the same exact values while reviewing an update.
Tab returns from details to the rule comparison, and again to confirmation,
without applying or updating it.

After confirming an update or clear, **R** opens recovery (also available via
W, O, R). **U** restores the previous preset and its label without applying
it. Saving or copying into an empty slot can restore that slot to empty,
and a real rename or pair swap is also recoverable. The restored slot is
highlighted. Recovery is single-use and later actual slot edits supersede
it. Confirming an identical name does not discard recovery. If the listing is unavailable, return is disabled until
refresh succeeds. Both recovery points are session-only and independent.

The native Files browser uses two clear pixel rows between each text line. Its opaque upper client strip masks the fallback header, including the left margin; closing the browser clears only that strip. The service badge retains its lower edge, and Open in Notes uses the same shared geometry for drawing and pointer input.

## Direct sorting and filter review

In the read-only Files listing, **A** opens Overview. Choose **S Sort** by
keyboard or the left footer button. **P More** cycles three pages of
existing disk, name, folders-first, extension, natural numeric ascending
or descending, and ASCII case-insensitive ascending or descending order.
The active mode is marked, the current mode stays visible even on another
page, and A/B/C or a visible row click explicitly selects a mode. Each
row reports the retained selection's exact prospective rank and the number
of results. Tab or Back cancels without applying. The original **N**
shortcut still applies natural ascending directly; the old listing **S**
cycle is unchanged (special modes return to disk order).

Numeric runs compare by magnitude without integer conversion (file1,
file02, file2, file10). Exact raw name bytes break numeric or case-folded
ties. Identity and all active filters stay unchanged. Every effective
direct order records the prior validated listing; a no-op preserves its
existing useful recovery point and reports that no sort changed.

**F Rule**, on Overview's right header or via keyboard, opens three filter
pages using the same chooser: all/files/folders, contains/prefix/suffix,
exact match, clear only the name query, and reset all filter criteria
(including the extension). Exact rank zero indicates the currently selected
entry would not be retained; after an explicit apply the first current
match is selected if any. Clear Query leaves scope, extension, matching
and ordering intact; Reset Rules still preserves the selected sort order.
No filter is applied during review or pagination. Existing listing controls
and saved-view behavior remain intact.

When a previous listing is available, Overview's middle footer becomes
**U Undo** (keyboard or pointer); R remains a key-only refresh. This calls
the same one-shot listing recovery as W → O → R → J, restoring exact order,
filters and selection if still present. A missing selection uses the first
current match. When no reference remains, the middle footer is Refresh;
unavailable listings cannot apply or undo.

All operations are session-only on the validated PID2 read-only listing;
no file data is read, written, renamed, or removed. Host tests compare every
direct choice preview with actual model application and exact recovery,
including eighteen maximum-density entries, case and numeric ties and
long name/extension fields. The independent read-only VFS fixture proves
all seven actual names fit both catalog bounds with four numeric names in
nonnumeric source order. Physical QEMU acceptance is planned for pointer
sort/rule selection, visible ranking, cancellation, exact undo and unchanged
media. These are pending actual execution against the future PR.
