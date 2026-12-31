# Window Organizer


**Wins** on the dock opens the Window Organizer without switching apps.
You can also open it through **Settings → Organize**. The Organizer shows
whether Files and Terminal are active, visible, or minimized. Choose which
window to arrange without giving it keyboard focus; its original size is
kept. The eight presets move it to a work-area edge or corner. **Swap**
and **Cascade** arrange both windows, and **Show Both** restores minimized
windows without switching focus.

**Layout Memory** can undo or redo an Organizer move. **Save Positions**
records the current positions, **Apply Saved** returns to them, and
**Forget Saved** clears the saved layout. A move outside the Organizer
clears its undo and redo history, but does not clear saved positions.
This is session-only: no disk storage, window resizing, or app-session
relaunch. Restore floating mode before arranging tiled windows. Use Tab,
the arrows, or the pointer to navigate, Enter to activate, and A to close.


### Preview a placement before moving

From **Place Window**, choose **Preview Place** to use the same eight
work-area presets without moving either client. Choose a preset to inspect
the current and proposed X/Y coordinates for the selected window. Click
**Apply Move** (or focus it and press Enter) to move only that window through
the existing undoable move operation. Re-selecting a preset never applies it.
Back cancels and returns to Preview Place. A changed window position,
extent or visibility invalidates the proposal; choose a preset again.
Apply is unavailable while tiled, for an empty proposal, or when the position
already matches. The other window, focus, visibility, sizes, content and
saved reference are unchanged. The optional Slint pilot retains direct placement.

### Review before applying a saved layout

From Layout Memory, choose **Review Saved**. The review compares each window's
actual live origin, saved origin, and the projected origin if applied now.
The projection uses the identical work-area bounds as Apply Saved; a saved
origin that no longer fits is visibly reported as clamped. An empty reference
shows NONE and disables Apply. The read-only review works in tiled mode, but
Apply remains disabled until floating mode is restored. Back restores focus
to Review Saved, without moving anything. An explicit Apply Saved uses the
same existing undoable positioning operation. It does not change window
sizes, visibility, focus, settings or files. The saved positions remain
session-only; this is not a persistent workspace restore.

Layout Review is supplied by the native Home Canvas desktop; the separately
size-bounded opt-in Slint About pilot retains its existing Layout Memory controls.

### Recover a saved reference

**Undo Reference** in Layout Memory reverses the most recent actual Save Positions
or Forget Saved edit, including an initially empty reference. It is a single-use
session recovery point independent of Undo Move and Redo Move. A repeated Save
of identical positions does not replace the recovery point. A new actual edit
supersedes it. Restoring a reference never moves a window; use Review Saved or
explicit Apply Saved afterward. The recovery point works even while tiled,
because it changes only the saved reference, not the desktop. Closing and
reopening the Organizer preserves it in the same session; reboot does not. The
separate size-bounded Slint pilot retains its existing controls.

### Apply only one window

In Layout Review, **Apply Files** and **Apply Terminal** restore just that
window's projected saved origin. The other window remains in its exact live
position; neither window changes its focused, minimized or visible state,
size or content. A matching origin disables its individual Apply control.
With no saved reference or while tiled, neither individual Apply is available.
Each actual single-window move uses the existing position history, so Undo Move
and Redo Move work as before; the saved reference itself is unchanged. Apply
Saved still restores both positions. These controls are native-only while the
separate opt-in Slint pilot remains within its existing image budget.

### Compare the proposed placement map

From **Preview Place**, choose **Compare Map** to inspect the current and
projected window bounds side by side. It reuses Display Tools’ normalized
window-map renderer and the same checked position projection that Apply
uses. The front window is solid; the rear window is dashed. Both diagrams
report the percentage of the rear window covered, or indicate when two
visible windows are required. Minimized windows remain omitted. Without a
valid candidate (including a stale layout or while tiled), only the live
map is rendered. The map itself is read-only: Back restores the existing
preview and selection; only the separate Apply Move action can move a
window. Input loss discards the proposal, and reopening the map does not
revive stale consent.

### Snap the selected window to the precision step

Native Precision Move includes **Snap X Step** and **Snap Y Step**. Choose
1, 8 or 24 pixels, then explicitly snap just the selected axis to its
nearest legal step coordinate. X is measured from the left edge; Y from
the usable work-area top (48 pixels). Exact ties choose the lower value,
and only legal grid lines inside the current work area are considered.
An already-aligned axis and tiled mode disable its move. The existing
position Undo/Redo records an actual snap, not a no-op. Neither peer
window, size, visibility, focused app, saved layout nor global display
grid changes. The opt-in Slint pilot keeps its existing precision controls.

### Inspect and arrange from the Layout Guide

In native **Settings → Display → Layout Guide → Details**, read both
existing clients' exact origins, sizes, and active/visible/minimized states.
**Show Files** and **Show Term** explicitly focus or restore that client
without leaving Details. **Arrange** opens the existing Window Organizer
with the active client selected, without moving or restoring a window.
All ordinary placement, precision, alignment, and memory operations retain
their existing behavior and position-only undo/redo. **Back Details** from
the Organizer Home returns to the live Details view with Arrange focused.
Closing the Organizer ends the route; a later unrelated Organizer entry
uses its ordinary return behavior. The native route adds no storage, app
launch, or window-size authority; the separate Slint pilot is unchanged.

### Inspect work-area edge gaps

Native Layout Guide → **Edge Gaps** reports exact remaining pixel distances
from each existing window's outer bounds to the left, right, top and bottom
of the usable workspace (top inset 48 px, bottom inset 42 px). Minimized
windows retain their stored bounds and are labeled as minimized; the numbers
are not free screen area after occlusion. Zero means the recorded window
edge is already at that boundary. It works for floating and tiled layouts
without moving, restoring, focusing or resizing either client. Back returns
to the same highlighted Edge Gaps entry. The bounded Slint pilot keeps its
existing guide.

### Compare the saved layout visually

Native Layout Review → **Compare Map** displays the live arrangement and
the projected **saved** arrangement side by side, using the same work-area
clamping as Apply Saved and the existing normalized window-map renderer.
The front window is solid and the rear dashed; minimized windows are
omitted, and the covered percentage is geometric rather than an opacity
measurement. An absent reference or tiled layout leaves the projection
blank with an explicit explanation. Back Review returns to Compare Map
focus. Both maps are read-only; existing explicit Apply Saved / Apply
Files / Apply Terminal controls remain the only restore operations.
No new history, persistence or separate compositor is introduced.

### Fit two floating windows without resizing

Choose **Pair Fit** in the native Window Organizer. Side by Side and Stacked
preview exact proposed origins for both visible windows, preserving their
widths and heights. Spare space on the chosen axis is distributed across
the two outer margins and one inner gap; the perpendicular axis centers
each client. This is floating placement, not the existing tiled mode.
A pair that does not fit, a minimized client, or tiled mode explicitly
prevents Apply rather than resizing, restoring or overlapping a window.
The preview is invalidated by changed window geometry or input loss; Back
cancels and returns focus to Pair Fit. Enter on a focused orientation
only selects a proposal. Explicit Apply Pair uses the same position-only
history for both clients as one edit; Undo and Redo recover both together.
Live and proposed values use the enlarged fitted labels when Large Labels
is enabled. Neither the saved reference, focus, files, client contents, nor
the optional Slint pilot changes.

Redo Reference reapplies the most recent reversed saved-reference edit, even
while tiled, without applying window positions. A new effective Save or Forget
supersedes redo; an unchanged Save preserves it. Move Undo/Redo remain separate.

Pair Fit now offers Cascade Preview using the same clamped bounds as the
existing Cascade command. Review both exact origins or the pair map, then
Apply once or Back to cancel. Hidden or stale windows cannot be applied.

Placement Preview includes Center, combining both axes in a single
reviewable move. Only the selected window origin changes on Apply; the peer,
focus and dimensions are preserved, and Move Undo restores the original.

### Focus Layout (one existing app, exact restore)

Open **Window Organizer → Focus Layout**, or find Focus Layout / Solo
in the native Command Palette. Choose **Focus Files** or **Focus Terminal**.
The live and proposed coordinates and the next visibility/focus of both
clients are shown before any change. Apply Focus explicitly centers only the
selected window, minimizes its peer, and focuses the selected existing app.
Neither client extent, content, permissions, nor running process is changed.

Back cancels the proposal and restores the originating Focus Layout entry.
After Apply, the same table shows the exact original layout and Restore
Exact becomes available. To work in the other existing app without losing
this reference, choose the peer's Focus control. Review Switch shows the
candidate centered peer and the original hidden app's baseline origin.
Apply Focus switches the visible/focused app. Cancel Review discards
only the current proposal and stays in Focus Layout; it never forgets the
original reference. Restore Exact is enabled only when the table shows
the original baseline, not an in-progress switch proposal. Back cancels
the switch and returns to the originating page, not the active focus
session. Repeated switches always derive from the
initial layout and never accumulate moved origins. Restore Exact clears
any pending review and restores both initial origins, visibility and
focus together. If a subsequent accepted geometry/focus/visibility change
or tiled layout intervenes, the reference is permanently stale even if
the same coordinates are later recreated; Restore is disabled and only
Forget Ref can remove that local reference. Closing the organizer cancels
a pending proposal, not a valid applied reference. Pointer motion and a
non-changing modal view do not invalidate it. The reference is session-only,
not persistent, and separate from position-only Move Undo/Redo.

Desktop Status reports whether the exact focus restore reference is ready
or stale. Holding a Status snapshot preserves that captured readout, while
the live focus reference continues to reflect geometry changes. **Window
Details → Focus Layout** opens the same live review (including when
the snapshot is held); it never restores or switches an app implicitly.
**To Status** cancels only a proposed switch and returns to Window Details
with its previous held data and keyboard focus. Any accepted changes
within the review remain live. A whole-modal close drops that return context.
The Layout pin shows FOCUS FILES or FOCUS TERMINAL while the live exact
reference is valid; once stale or restored it shows the actual floating or
tiled layout. Held data never freezes this live pin.

The full native title, controls, state and exact coordinate fields use
the shared large-label fitted text and High Contrast palette. Host and
actual native compositor link checks are present; real physical QEMU
review/cancel/apply/restore and baseline comparison remain pending on
the exact future PR. The frozen Home Canvas alpha and optional Slint
pilot are unchanged. This is presentation focus, not a client resize,
OS power mode, or application isolation claim.
