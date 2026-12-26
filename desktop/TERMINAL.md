# Home Canvas Terminal: session tools

Focus Terminal with its dock button or **2**, then press **Enter** to start editing. **Tab** leaves the editor. This is IndianOS's native, bounded Terminal, not a POSIX shell.

## Recall read commands

- **Up** recalls an older submitted read command. **Down** goes toward newer ones and then restores any unsent draft.
- Start typing before pressing Up to recall only commands that begin with that exact prefix. You can edit a recalled command before submitting it.
- The list contains up to six recent distinct consecutive submissions of `cat`, `cat NAME`, `ls`, or `stat`. It is session-only; writes, edit data, and local helpers are not recorded. Recall itself never runs a command.
- `history` reports the count, `history last` shows the latest read command without running it, and `history clear` clears the list.

## Discover and check commands

- `help` shows the main guide. Try `help keys`, `help read`, `help files`, `help write`, `help edit`, `help history`, `help review`, `help limits`, or `help local`.
- `review COMMAND` classifies a supported command's syntax without running it. It checks only the syntax, not whether a file exists, a path is allowed, or a later operation would succeed.
- `pwd` shows the fixed shared-volume scope (`/shared`). `echo TEXT` displays up to 20 printable bytes locally. `clear` clears only the displayed output field. Empty Enter returns to the prompt without doing I/O.
- The editor takes at most 32 bytes, including the `review ` prefix. Invalid, interrupted, or overflowed input cannot be turned into a request by history recall.

No new command is added to the filesystem broker. Desktop focus, loss handling, read/write authorization, and fixture-based verification remain in force.

### Read history and the session scratch draft

`history first` shows the oldest retained read command. `history 1` through
`history 6` look up entries in oldest-first order. `history find TEXT` finds
the newest case-insensitive substring match, `history next` looks farther
back, and `history matches` counts the saved query. None executes the entry.
`history drop` removes only the most recent entry. Up/Down prefix selection
is case-insensitive but preserves the command's actual bytes.

`history back` returns toward newer matches; `history newest` restarts the
active search, `history show` inspects the current match, and
`history reset` clears only the query. `history load` stages the selected
search match; `history load 1` through `history load 6` stage an indexed
read command. Both paths require a separate Enter before normal dispatch.
Invalid indices, no match, interrupted input, or a cleared search cannot
stage a command.

`history undo` restores the last dropped entry once, in its original position.
A later successful drop replaces the recovery slot; a new distinct read
submission invalidates it. A duplicate of the latest command does not.
`history forget` removes the recovery slot without changing live history.
`history clear` permanently clears the live history, query and recovery slot.
Neither search, staging nor recovery touches the session scratch draft.
All remain RAM-only. Try `help recall` for the new controls.

`draft save TEXT` explicitly saves up to 20 bytes for this session. Use
`draft show`, `draft size`, `draft append TEXT`, `draft trim`,
`draft upper`, or `draft lower` to inspect or edit it. Use `draft undo`
or `draft redo` for the last change. `draft check` checks normal Terminal
syntax without dispatching. `draft load` restores the contents as unsent
editor text; a separate Enter is needed to submit. `draft clear` clears the
scratch text, and `help draft` is a quick reminder. Nothing is persisted.


### Browse the command guide

`help guide` shows the starting commands. Use `guide all` to browse the
catalog, or `guide find TEXT` to find examples by syntax or description.
The search ignores ASCII letter case. `guide count` reports matching
entries, `guide next` and `guide back` move through them without wrapping,
`guide show` repeats the selection, and `guide why` explains what it does.

`guide load` stages only a read-only example in the unsent prompt. Use
Enter separately to run it, or Tab to leave without executing. Mutating
examples are reference only and cannot be staged. The guide never submits
any command, does not modify read history, and resets with the session.

### Filter and recover guide searches

Use `guide read` for read-only examples, `guide change` for reference-only
file-changing examples, and `guide any` for all examples. These categories
combine with the current text filter. `guide scope` reports the current
category; `guide query` displays the exact query. `guide all` resets both.
Use `guide first` and `guide last` to jump to the ends of the matching list,
`guide pos` to see the selected position and count, and `guide kind` to
check whether the selected example is read-only or reference-only.

`guide undo` restores the previous search/category and selected example once.
A later changed filter replaces that recovery point; navigation and redundant
category selections do not. The selected example, independent pinned command
and scratch draft are never executed by these tools. File-changing examples
cannot be staged or pinned, and a staged read still requires a separate Enter.
All guide state is bounded, session-only, and resets with a fresh Terminal.

Select a matching result directly using `guide pick 1` through
`guide pick 12`; an out-of-range result leaves selection unchanged.
`guide clear` clears only the text query, keeping the category and selected
example if possible. `guide forget` discards search recovery, not live rules.

The **pinned example** is separate from search/filter recovery. `guide
pinprev` previews the previous pin (or reports no prior pin); `guide
pinundo` restores it once. Successful pin replacement or removal replaces
that recovery point; duplicates and disallowed write examples do not.
`guide pinforget` permanently forgets the previous pin without modifying the
current one. Recovery and direct selection never stage or run anything.
