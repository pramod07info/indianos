# Home Canvas Notes

Open Terminal, press **Enter**, type **notes**, and press **Enter** again. The form
runs in Terminal's existing window. It is keyboard-driven, not a separate app.

- **N** starts a new note. Enter a name, press **Enter**, then type the note.
  Nothing is created until you press **Enter** on the text page to save it.
- **O** opens an existing note by name from the shared folder. The form displays
  the exact saved text. Edit it and press **Enter** to save changes.
- The title and status distinguish a draft, a saved note, and a failed request.
  If a new name already exists, it is not replaced. The form keeps the draft.
  Press **Up** on a new note's text page to correct its name.
- **Tab** leaves the form without saving. An input-loss notice discards the
  uncommitted draft and requires **Enter** to start again.

This is an initial single-line editor: names are at most 13 simple characters,
and note text is at most 20 printable characters. Both match the existing
bounded storage path. A new note and its initial text are committed in the
existing VFS create transaction, not a two-step touch-and-replace. Opening is
read-only, and successful saves use the existing Files refresh. Files remains
read-only and the compositor has no write authority.
