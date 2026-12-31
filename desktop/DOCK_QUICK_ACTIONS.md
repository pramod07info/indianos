# Dock Quick Actions and Pins

Open **More** on the dock, then use the Apps, Files, Terminal or Settings
tabs to find existing native desktop actions. The menu uses the same
window, appearance and launcher routes as the rest of the desktop.

Choose **Pins** to open two session-only shortcut slots. Activating a pin
launches its existing desktop destination; an empty slot cannot launch.
**Edit Left** and **Edit Right** open a preview of the selected slot. Use
Previous/Next to inspect destinations, or Unpin Preview to inspect an
empty slot. **Apply Pin** commits one change; **Cancel**, clicking away,
closing the launcher or losing input leaves the committed pins untouched.
Neither previewing nor applying a pin opens the destination.

On the native desktop, Work Preset previews Files and Terminal; Start
Preset previews Guided Help and Settings. Review both current and proposed
slots, then choose **Apply Preset**. Cancel is initially focused and an
already-matching pair disables Apply. Neither preview nor confirmation opens
an app. Undo Change reverses the latest actual edit or preset as one
operation; Redo restores it. The bounded opt-in Slint pilot keeps its
original direct preset actions. An unchanged Apply or preset, or a canceled
preview, preserves the recovery point. A different committed edit
supersedes redo. Navigate all enabled controls with Tab or the arrows and
Enter, or use the pointer. The separate Slint opt-in pilot retains its
previous four-control editor. No pin configuration survives reboot and
no file or permission changes are made.

In the native menu, Large Labels enlarges the action and pin editor rows,
while narrow category tabs and header controls remain compact. Labels fit
inside their original hit targets, including the complete **Start Preset**
label. Strong Focus, Outline and Cool Accent follow the active accessibility
preferences without masking glyphs, changing the selection or changing a pin.

On the native desktop, **Apps → Desktop Tools** opens the same utility hub as
the Apps launcher. Pin destinations now also include Tools, Calculator,
Converter and Data Size. Previewing or applying a pin only changes the
session shortcut; activating the committed pin opens the existing utility
with fresh state and keeps the active client window and its contents intact.
Back from a directly pinned utility returns to the native Tools hub; closing
the launcher or leaving the utility discards unsaved utility state. The
existing presets, cancel, undo and redo retain their semantics. The Slint pilot
keeps its previous destinations.

Keyboard-only users can search for **Dock** in Apps Search, enter the
matching command palette, and explicitly choose **Dock Quick** or **Dock
Pins**. A search, preview or ambiguous Enter never changes the shortcut
slots or activates a client. Both routes reuse the native dock menu itself;
Back from Pins restores the Pins header focus. If a pin is empty when Pins
opens, or Undo/Redo disables the currently focused control, focus advances
to the next enabled control instead of disappearing. These changes are
native-only; the constrained Slint About pilot retains its original index.

The native Apps tab also includes **Recent Commands**, a direct keyboard
and pointer route into the existing session command history. It opens the
same bounded list without recording or executing another command. Review
a result, then explicitly select Open App or Open View; preview, cancel,
and an unfocused Enter cannot launch it. Back returns to Commands, and
closing or input loss discards only the temporary view, not the committed
history. No pin, client focus or position is changed by visiting the list.

**Desktop Status** is also available directly from the native Settings tab.
The native Pins editor offers **Recent** and **Status** as two additional
session destinations, after Data Size. These reuse the actual existing list
and live tray; editing, applying, canceling, undoing or redoing either pin
does not open the destination. Only activating that committed shortcut
opens its view. The optional Slint pilot retains the earlier destinations.

The native pin editor also offers **Favorites**, immediately after Status.
Applying the pin does not open the list or change its routes. Activating
the committed pin opens Favorite Commands directly through the existing
command palette, even if no favorites have been selected. Back returns to
Recent and then Commands. The ordinary pin cancel/undo/redo, explicit
command review and session-only scope remain unchanged.

Native **Swap** opens a read-only comparison of the two committed shortcut
slots and their proposed switched destinations. Cancel is the initially
focused control. Cancel, click-away, closing Apps and input loss leave the
committed pins and undo/redo point untouched. Explicit **Swap Pins** changes
both slots together through the existing single-edit history; Undo and Redo
operate on the pair without opening either destination. Empty slots can move
too, but equal slots disable Swap. The opt-in Slint pilot is unchanged.

### Pin a reviewed command directly

A native Command Review for a destination with an identical existing dock
action offers **Pin Route**. The confirmation shows the exact route and the
current left and right shortcuts. Cancel is initially focused. Choose Pin
Left or Pin Right explicitly to replace just that slot; a slot already
assigned to the same route is disabled. Back to the command review retains
the selected command, search query, and favorite/recent state. The same
session pin Undo/Redo recovers the edit through Dock Pins, without a second
shortcut list or any new app launch authority. Unsupported views and Notes
have no Pin Route action. Printable input, cancellation and input loss
cannot commit a pin or open the route. No files are written; the optional
Slint pilot remains unchanged.

**Focus Layout** is a native session-only pin destination for the same
Window Organizer review opened by the Command Palette. It is appended to
the existing candidate cycle. Provisioning, cancel, apply pin, undo/redo
and activation use existing pin state only. Launching the pin never
automatically hides or focuses an application; the separate explicit
Focus Layout proposal and Apply Focus are still required.
