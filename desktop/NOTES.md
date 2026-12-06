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
- **H** on the Notes menu opens three keyboard-help pages. Use **Up** and
  **Down** to browse, and **Enter** to return.
- **R** on the menu opens up to four recent note names, newest first. Use
  **Up** or **Down** and **Enter** to reopen a note through the normal read
  permission check. **D** forgets a single entry; **C**, then **Y**, clears
  history. Forgetting history never deletes files. Recent names last only
  for the current Terminal session and are never written to disk.
- The title and status distinguish a draft, a saved note, and a failed request.
  If a new name already exists, it is not replaced. The form keeps the draft.
  Press **Up** on a new note's text page to correct its name.
- **Tab** leaves a clean form. When a draft would be lost, Tab asks first:
  press **D** to leave without saving, or **Enter** to keep editing. Nothing
  is written on this screen. An input-loss notice discards the uncommitted
  draft and requires **Enter** to start again.

This is an initial single-line editor: names are at most 13 simple characters,
and note text is at most 20 printable characters. Both match the existing
bounded storage path. A new note and its initial text are committed in the
existing VFS create transaction, not a two-step touch-and-replace. Opening is
read-only, and successful saves use the existing Files refresh. Files remains
read-only and the compositor has no write authority.
