# Files Reader

Focus Files and open browsing with V. Select a file and press O for the Reader,
or keep using Enter for the existing inline preview. The Reader shows only the
first 128 bytes; a bound notice distinguishes a truncated snapshot. Files
uses its existing read-only handle and shared lease for each snapshot and
releases both before you start browsing. Folders cannot be opened in Reader.

Up/Down select a row. N/P move three rows; G/E go to the first/last row.
X changes between text and hexadecimal inspection when text is available.
Text wraps at 20 display cells, accepts LF and CRLF, displays empty lines with
a marker, and represents tabs as single spaces. Hex rows show byte offsets
and up to four bytes. Non-text snapshots stay in hex.

F edits an ASCII query (at most 12 letters, digits or filename punctuation).
Enter or Tab leaves editing. J/K jump to the next/previous case-insensitive
byte match; C clears the query. B records a byte bookmark, M returns to it,
and U clears it. I shows the inspected byte count and bookmark position.
R reacquires the current file, retaining the query and a bounded nearest
byte position but invalidating the old bookmark. If Files refreshes, return
to the listing and reopen the Reader to obtain a new snapshot.
H opens contextual help. Tab returns to Files. V closes the entire pane.
Bookmarks and search are not persisted.
