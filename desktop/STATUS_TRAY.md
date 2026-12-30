# Desktop status tray

Click the active-app text at the far right of Home Canvas's top bar to open
or close the status tray. Navigate its controls with Tab or Up/Down,
activate a choice with Enter, or use the pointer. A closes the tray.
The readouts are based on the current compositor state; they are not
measurements of CPU load, battery, network connectivity, or time.

- **Overview** shows the active app, the actual visible-window count, and
  whether the existing window layout is floating or tiled.
- **Window Details** shows Files and Terminal state and their own origin
  and size. **Display** shows actual framebuffer and usable work-area size,
  its top inset, and the active shell preview palette.
- **Input** shows current pointer coordinates and the primary-button state,
  with pointer size/style and shell contrast preferences.
- **Hold Snapshot** freezes the tray readouts for comparison. **Resume
  Live** returns to tracking. Held data is labeled and discarded when the
  tray closes; pinned header status always remains live.
- On native **Input Status**, holding a snapshot reveals **Compare Input**.
  Read held and live coordinates and primary-button states together; neither
  motion nor inspection overwrites the held state or desktop checkpoint.
  Back restores the Compare Input focus; Resume Live removes the comparison
  action, and closing the tray discards the held input. The header pin
  remains live.
- **Pin a Readout** lets the header show layout, pointer coordinates,
  usable work area or count of visible windows. **Reset Pin** restores
  the usual active-app readout. Pins are session-only.

The tray does not activate, reposition or resize any client window. On the native desktop, High Contrast uses dark button interiors with readable white labels and light edges; Large Labels also applies to tray titles, readouts and controls. Strong Focus, Outline and Cool Accent use the same live accessibility preferences as other native surfaces. They still apply while reading a held snapshot; only its data is held, never the presentation or controls.


## Desktop checkpoint

Open **Status tray → Diagnostics → Checkpoint**. **Set Checkpoint** records
the current, real compositor state for this session. Close the tray, change
window focus or layout, or adjust the desktop appearance, then return to the
checkpoint. The overview shows whether windows, display, or visual aids have
changed since the reference. Compare Windows identifies focus, layout,
visibility, and position/size changes. Compare Display shows saved and live
resolution and palette; Compare Visual identifies changed pointer style,
contrast, large labels, or other visual aids.

This is a read-only diagnostic reference, not a saved workspace or a restore
action. Replace Checkpoint deliberately takes a fresh live snapshot; Clear
Checkpt removes it. It survives closing the tray, but not a compositor restart
or reboot. Pointer coordinates and button state do not count as changes.
Checkpoint comparisons always use current state even when the separate
Hold Snapshot view is active, and header pins always remain live. No settings
or files are written.

### Exact saved and live values

In the native desktop, Compare Windows offers **Files Values**, **Term
Values**, and **Focus Layout**. They show the saved and live state of each
window, actual coordinates and size, focused app, floating or tiled layout,
and visible count. Compare Visual offers **Pointer Values** (size, monochrome
or color, and contrast) and **Aid Values** (advanced and reading aid counts,
large-label, outline and focus-color state). Equal aid counts no longer hide
changes to actual accessibility flag sets. The overview reports such a change
even when the number of enabled aids stayed the same.

Each detail page is read-only, always compares the saved reference to the
current committed compositor state, and returns keyboard focus to its own
entry on Back. With no reference it reports No Checkpoint. Neither inspection
nor Back changes windows, accessibility settings, the held snapshot, the
pinned readout, or the checkpoint. These additional native pages do not alter
the separately size-bounded Slint pilot.

### Exact aid changes and reference recovery (native desktop)

From Visual Aid Values, six named groups show the saved-to-live ON/OFF status of every advanced pointer/focus and reading aid (22 flags). Back returns to the selected group. Values are live, read-only, and unavailable until a checkpoint is set. The Checkpoint page also provides Undo Reference and Redo Reference after a meaningful Set/Replace or Clear. Repeated identical capture or clearing an empty checkpoint does not overwrite a recovery point; an actual new edit clears redo. Each explicitly confirmed recovery changes only the recorded session reference (including an empty one), never the live windows, palette, settings or held snapshot. No disk or cross-reboot restoration.

### Preview a live header pin

Native Pin a Readout displays the exact current header value and a separate
preview for the highlighted pin control. Tab through the choices to inspect
the live next value before pressing Enter; the pointer still activates a
choice explicitly. The preview uses the same existing formatter as the
top bar, including current pointer coordinates and real window state.
Reset previews the active app without resetting it until selected. The
Pins view is always labeled LIVE, even with an independent held snapshot;
neither browsing focus nor Back changes the pin, held data, checkpoint,
or windows. The bounded Slint pilot retains its existing pin controls.

### Pointer edge diagnostics

From Input Status, choose **Pointer Edges** to see the exact distances in
framebuffer pixels from the pointer hotspot to the four inclusive screen
edges and whether the point is in the top bar, work area, or bottom bar.
The page uses the same live or held input snapshot as Input Status; the
held position is not replaced by moving the pointer over a control.
Resume Live resumes real coordinates, and Back returns to the selected
Pointer Edges control. No movement is synthesized, no client input is
forwarded, and no settings or checkpoint are changed. If coordinates
cannot be represented within the frame, the view reports unavailability
instead of inventing distances. The opt-in Slint build is unchanged.

### Undo the latest header pin change

On native Desktop Status, **Undo Pin** restores the previous live header
readout after a meaningful Pin or Reset choice. Highlight the control to
review the actual previous readout as it would appear now, even while the
separate Hold Snapshot is frozen. After Undo, that same control becomes
**Redo Pin**, with a live preview of the next readout. Enter or pointer
selection explicitly restores the readout. Choosing the same pin again
does not discard the recovery point; a real new edit supersedes redo.
Recovery survives closing the tray, but not a new compositor session.
Neither preview nor Undo/Redo changes the held snapshot, checkpoint,
window layout or settings. The
opt-in Slint build retains its existing controls.

### Session Changes (native)

Diagnostics → Session Changes displays the last four actual compositor-owned
accepted state changes, newest first. Window focus, visibility and layout,
completed window placements, applied (not previewed) theme/style, visual aids
and the session Hindi label toggle are recorded. A multi-packet drag records
only one completed displacement; returning to its origin is a no-op.
Pointer motion, query or editor contents, empty actions and external events
are not collected. This is a read-only session activity list, not a
persistent log, notification service, source of timestamps, or claim of
hidden hardware state. The history is reset by compositor replacement or
reboot. Ordinary status hold/checkpoint receipts and existing pin behavior
remain independent.

Select **Detail 1–4** with keyboard focus/Enter or the pointer to inspect
the corresponding retained event. Movement details show exact accepted
before/after window origins; focus, visibility, layout, theme and Hindi
labels show exact old/new values. Style Change displays the retained
accent, wallpaper, chrome and dock tokens in the same terms as Style
Studio. Visual Aids displays only the changed standard/advanced/reading
flags, four per page, with Previous and Next and a page count in the title.
Browsing never reapplies these values, switches apps or restores older
window placements. Back restores the original detail focus. Any newer
transition invalidates the inspected entry (even if its visible label was
identical); return to current entries and select again. This native-only
history is independent of the optional Slint build.

Clear Changes is deliberately a separate confirmation with no initial focus. Cancel retains the exact current list; confirmation permanently clears only the displayed shell history, never files or settings. A new accepted transition invalidates the pending snapshot and requires a fresh review. No hidden undo copy is retained.


**History Options** in Diagnostics explicitly pauses or resumes session
history collection. Existing entries stay available for inspection or
separate confirmed clearing. While paused, accepted shell actions still
work normally but are not added to the activity list. Resume records only
future accepted actions, never backfills the paused interval. Changing
this preference itself does not create an entry; compositor replacement
resets both the preference (On) and history.

**Change Summary** in History Options shows the counts of the four retained
entries by window/focus, appearance, and access/labels. Counts describe only
the bounded session record, not lifetime activity. Back returns to the same
History Options control; inspection does not change the history or settings.

Choose a summary category to inspect matching retained entries. Original
newest-first entry numbers are retained even when other categories are
hidden; Newer/Older stays within the chosen category. Back returns to the
category and exact detail row if still current. A new recorded transition
invalidates an opened detail rather than redirecting it to a different entry.
