# Files shortlist

Focus **Files** and press **V** to open the shared listing. Highlight a row
and press **M** to add it or remove it if already saved. Press **L** to open
the shortlist. It holds three files or folders in insertion order.

Use **Up/Down** to move, **G/E** for the first/last saved item, **P** to
move the focused item to the front, and **U** to remove it. **R** refreshes,
**Tab** goes back, and **V** closes browsing.
The count row shows whether the focused saved item is VISIBLE or HIDDEN.
**Enter** selects a visible item without changing filters; a hidden item
stays in the shortlist. Press **F** to explicitly reveal it instead. This
resets the view filters, preserves sort order, and selects the saved entry
without opening it. **W O R J** from the listing restores its old filters,
sort and selection through View Recovery. Only a hidden reveal replaces the
single-use prior-listing recovery point; a visible reveal just selects the
item. Preset recovery, the bookmark and shortlist order are independent.

Closing the browser clears the shortlist. A refreshed listing prunes items
that disappear or change between file and folder. The single **B/J/U**
bookmark is separate. The shortlist only selects a row, does not open a file
and does not grant permissions. Preview and Reader still use the existing
read-only path.

## Recover a removed shortcut or hidden bookmark

Removing a shortlist item leaves one session-only recovery point. Press
**Z** in the shortlist to restore that exact item to its prior priority.
A subsequent successful add, removal or reorder replaces or invalidates the
recovery point; refresh invalidates it if the saved rows change identity or
the removed item is absent. Undo only restores shortlist metadata, not files.

The independent **Q** bookmark review displays the exact marked name and
whether it is visible, hidden or missing. **Enter** selects a visible
bookmark without changing filters, while **F** explicitly reveals a hidden
one and uses the existing **W O R J** recovery to restore the previous listing.
**U** clears the bookmark, **R** refreshes, and **Tab** cancels. Neither review
nor reveal reads file content or changes permissions.

## Diagnose a hidden saved entry and reveal only what is needed

Press **I** from either Shortlist or Bookmark Review. The view-rule page
shows the selected name and independently reports whether scope, extension,
and name matching pass or block it. It uses the same predicates as the
listing itself; it never reads file content. Enter is inert. **Tab** returns
to the original saved-item page, **R** refreshes the real listing.

**P** explicitly selects that entry and clears only the blocking criteria.
Matching query, scope, extension, match mode, and sort remain unchanged
when they already permit the entry. The existing **W O R J** recovery
restores the previous view after a real filter change. Selecting an already
visible entry leaves the recovery point untouched. Missing, retyped, or
unavailable entries cannot be selected. The original **F** full-filter
reveal and ordinary preview are unchanged.
