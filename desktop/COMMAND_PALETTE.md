# Home Canvas command palette

Apps Search remains a two-app search by default. Open **Apps → Search** and click **Commands**, or type **commands** and press Enter. The ordinary application search stays available behind the command palette. Use **App Search** to return to that previous query.

Results are actions that already exist in the running desktop, not suggestions for shell commands. **APP** results open Files or Terminal; **VIEW** results open Settings, Appearance, Accessibility, Display and Windows, or Shortcuts. There is no command execution, power, filesystem mutation, or privilege action in the list.

Search is case-insensitive. Use more than one word to narrow the results, for example `view contrast`, `resolution`, or `open term`. Individual words can match titles, category labels, or aliases. Exact labels lead, followed by label prefixes, internal label matches, and aliases. Ties keep the stable menu order. Search does not write to disk or leave the authenticated desktop input route.

- Use Backspace to edit the query or **Clear** to reset the command results without leaving the palette.
- The palette displays up to four commands per page and shows how many were found. Use **Previous** and **Next** to change pages. Editing a query goes back to page one.
- Click a result, or press Tab or an arrow to give it focus and then Enter. Enter without a highlighted result runs only a unique match. The focused app remains underneath a Settings view; choosing Files or Terminal switches focus and closes the palette.

Search for `HELP` to open the native Shortcuts topic hub in Guided Help; Back from an individual topic restores the topic's keyboard focus.
