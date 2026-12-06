# Notes Edit Tools: 30 user-visible behaviors

These are incremental to the existing Notes draft, copy and recents work.
The tools edit a local buffer only. Using a preview or draft is not a file
save; the existing Notes save action still requires a physical Enter.

| # | Editing | # | Cleanup or inspection |
|---:|---|---:|---|
| 1 | Move one character left | 16 | Preview and apply title case |
| 2 | Move one character right | 17 | Preview and apply sentence case |
| 3 | Jump to the start | 18 | Preview and trim leading spaces |
| 4 | Jump to the end | 19 | Preview and trim trailing spaces |
| 5 | Jump to the previous word | 20 | Preview and trim both ends |
| 6 | Jump to the next word | 21 | Preview and collapse runs of spaces |
| 7 | Insert at an interior cursor | 22 | Preview and remove all spaces |
| 8 | Delete before the cursor | 23 | View the number of characters used |
| 9 | Delete at the cursor | 24 | View remaining capacity |
| 10 | Undo the last change | 25 | View word count |
| 11 | Redo an undone change | 26 | View letter count |
| 12 | Confirm or cancel clearing the draft | 27 | View digit count |
| 13 | Reset to the draft at entry | 28 | View space count |
| 14 | Preview and apply uppercase | 29 | View punctuation and symbol count |
| 15 | Preview and apply lowercase | 30 | Locate the first position changed since entry |

Host tests exercise all three groups, including boundary behavior. The native
QEMU journey checks physical cursor editing, undo/redo, cleanup and info
screens, and that applying a local draft does not write the file. Hosted
QEMU evidence is tracked separately from local tests.
