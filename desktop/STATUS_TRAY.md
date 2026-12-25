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
- **Pin a Readout** lets the header show layout, pointer coordinates,
  usable work area or count of visible windows. **Reset Pin** restores
  the usual active-app readout. Pins are session-only.

The tray does not activate, reposition or resize any client window.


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
