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
Enter or Tab accepts a valid query. If typing exceeds twelve characters,
the next digit/letter is rejected and the prefix cannot be accepted
silently; Backspace acknowledges the rejection or Up cancels the edit,
restoring the prior exact query and search hit. J/K jump to the
next/previous case-insensitive
byte match; C clears the query. A opens the match list: inspect ranked
results as rank:offset, with zero-based byte offsets and captured match
text. Up/Down move one result, N/P page and G/E go to first/last. The preview
cursor does not move the reader until Enter selects a match. Tab cancels
without changing the reading position. R explicitly selects the result as
a closed byte range, replacing the prior range only on success and opening
Range Info. Y/Z then travel between confirmed jump locations. The list
follows the same case, boundary and captured-page search rules. B records
a byte bookmark, M returns to it, and U clears it. I shows the inspected byte count and bookmark position.
R reacquires the current file, retaining the query and a bounded nearest
byte position but invalidating the old bookmark. If Files refreshes, return
to the listing and reopen the Reader to obtain a new snapshot.
H opens contextual help. Tab returns to Files. V closes the entire pane.
Bookmarks and search are not persisted.

## Logical lines and exact byte navigation

Open Reader Info with I, then **L Lines** (the middle footer lane), to
review the actual logical lines and wrapped text rows in the same bounded
capture. LF and CRLF are counted separately; complete empty lines, tabs,
and the longest captured content line in bytes are reported. A clipped
partial last line is explicitly labeled, and a clipped capture ending in
LF remains clipped even though its final visible line is complete. A
trailing captured CR without the matching LF is not counted as a full
separator. Binary snapshots show the existing HEX ONLY explanation.

**L List** opens a separate logical line navigator at the current byte
location. **G Long** previews the first longest captured content line,
with earlier lines winning ties; C Near returns the preview to the
actual reading location without jumping. The rows show one-based logical line rank, exact zero-based
start byte, content length excluding line terminators, and LF, CRLF, EOF
or TAIL. Up/Down and N/P move through the bounded list, G/E select the
edges, and a visible row click only changes the preview. Enter or the
separate Go lane jumps to the selected line's first captured byte via
the existing location-history route. Tab cancels and returns to the
summary, then Reader Info; neither review changes the current byte,
bookmark, search, marked range, snapshot or file. Text-mode wrapping and
hex-mode location use the same existing bounded Reader. **R Review** on
a nonempty logical line displays the old marked range and the proposed
inclusive content bytes, explicitly excluding LF/CRLF. Tab cancels;
separate Mark selects that exact line content through the existing Range
Info tools. Empty lines and stale selections cannot replace an old
range. A clipped line marks only its captured prefix, labeled as such.
**I View** opens the exact proposed line content in hexadecimal without
marking it. X Mode switches to decimal, N/P page through the bytes and
G/E show the first/last page. Each row retains the absolute capture
offset; LF/CRLF are excluded, and a clipped capture is labeled. Enter
does nothing in the preview. Tab or Back restores the same Mark review,
including its old endpoints, before a separate explicit Mark or Cancel.
**I CRC** computes CRC32 across the entire exact reviewed content range,
not only the displayed page; on a single page it is also the middle
pointer action. The checksum shows the absolute span, byte count and
capture completeness. Back restores the prior notation and page. CRC32
is not cryptographic. The preview never reads from storage, changes the
travel history or writes to a file.

The summary's **F Filter** label (the Longest row) opens a two-page
chooser with exact captured counts: All, Content, Empty, LF, CRLF, and
No Break (a final unterminated line or clipped tail). Select a named group
with its displayed key or row click. Filtered lists show the rank within
the group, but each visible row retains the original absolute logical
line number and byte offset. Empty means a complete empty line, not a
zero-byte partial capture. **C Near** previews the closest eligible line
to the actual reading position (earlier line wins a tie); **F Filter**
opens the chooser again, showing the absolute source line when available.
Cancel/Back returns to exactly the previous filtered rank even after
paging the chooser; choosing a new filter previews the nearest match to
that selected absolute line, not to an unrelated reading position. Go and
Mark still require separate explicit confirmation. Canceling a mark restores the same filtered rank; a group
without a match never jumps or clears the existing marked range. The
empty-result footer also provides a visible F Filter pointer action to
recover directly; Enter remains inert until an actual line is selected.

## Jump, search options, and byte ranges

L opens Go To. Choose B for zero-based byte offsets, R for one-based display
rows, L for one-based logical text lines or P for a whole percentage from
0 through 100. A fourth typed digit blocks navigation until Backspace
acknowledges the rejection or choosing a mode resets the entry; the
accepted prefix is never submitted silently. Logical lines ignore visual
wrapping, even while the Reader is in hex mode; binary-only captures
reject logical-line targets. The preview resolves the exact zero-based byte or shows an out-of-range
message without moving. Enter applies the target; Backspace edits it. An invalid target leaves the current position
alone. While reading, Y and Z travel backward and forward between recorded
jumps. Go To's C clears that short history. H opens the retained location list,
with exact byte offsets and current visit marker. Up/Down or G/E preview
entries without changing the location; Enter travels to the selected entry
without adding or truncating history. Tab returns to Go To without moving.

W opens search options. X toggles case sensitivity. A selects anywhere,
W whole words, P word starts, and S word ends. L selects whole logical
lines, B line starts, and E line ends, also available on the third
Search Rules page. These three text modes use real LF/CRLF boundaries
rather than visual row wraps; a clipped tail is never claimed as a
complete line ending and binary-only captures cannot match line rules. Y limits matches to the
byte interval of the current display page; U restores the full captured
snapshot. This affects both the count and J/K navigation. While a page
scope is active, Search Options shows both its exact match count and the
full captured snapshot count using identical case and word-boundary rules.
In the match list, R Review shows the exact proposed inclusive span.
**I View** reveals the original captured bytes (including their original
case) with the shared hexadecimal/decimal preview. X switches notation,
I CRC checks exactly that captured match without marking it, Enter is inert, and Back restores the proposed Mark review without moving
the reading position or replacing the old range. An absent or stale match
has no view or mark action; a separate Mark confirmation is still required.

D opens byte range tools. S records the current starting byte; E records
the current ending byte after moving to a second location. Tab returns
to reading between steps. Range Info shows inclusive bytes, ASCII
printable bytes, line breaks, and the first/last byte in hex. X swaps
the recorded endpoints. G/L jump to the marked start/end, and C clears
the selection. History, page scope and ranges reset on snapshot reload.

## Compare two snapshots

T opens Snapshot Compare. B explicitly saves the current snapshot as a
baseline; X reviews the proposed replacement with exact old/new lengths and
byte change totals, then Enter replaces it (Tab cancels). U reviews clearing the baseline and any prior recovery; Enter permanently
clears both, while Tab cancels. The current snapshot, location and range
are retained. Tab returns to Reader. A reload
of the same entry keeps your baseline, filter, format and nearest selected
offset. Closing or reopening the Reader, or a service refresh that
invalidates the pane, drops the baseline.

D shows every difference, C changes, A additions, R removals, E identical
bytes and S all aligned bytes. Comparison aligns by byte offset, not text
lines; inserting a byte can shift many later comparisons. C/A/R/E in each
row explains the category. F cycles paired hex, before hex, after hex,
XOR hex (when both bytes exist), and paired printable characters.

Up/Down move one result, N/P move a page, G/L go to list edges, and J/K
go to the next/previous contiguous difference region in the selected
filter. O jumps back to a selected offset only if it still has a byte
in the current snapshot. I shows old/new lengths and category totals and
flags when either snapshot is clipped. H opens comparison shortcuts. M opens a
read-only detail of the maximal contiguous run of the selected byte's category
(changed, added, removed, or equal), independent of the surrounding display
page. It shows exact inclusive offsets, count, and old/new endpoint hex bytes,
within the captured snapshots (not the rest of the file). Tab cancels without
changing location, filter, history or range. O/E explicitly jump to the first
or last current byte; R marks the entire current run as the existing closed
Range Info interval and jumps to its start. Removed runs and absent selections
cannot jump or replace an existing range. A clipped snapshot is labeled, and
no comparison action reads or writes storage.

## Byte Inspector

S opens Byte Inspector. S, Y, and R select the captured snapshot, the
current visible page, or the current closed byte range. Inspection never
reads from disk or changes the snapshot; the details show absolute byte
offsets. The snapshot is still capped at 128 bytes.

O cycles frequency (highest first, low byte wins ties), ascending byte
value, and descending byte value. The overview lists distinct byte values
and the most frequent byte under the active filter. F chooses all bytes
(A), letters (L), digits (D), whitespace (W), punctuation (P), or binary
(B). Here binary means a nonprinting, nonwhitespace byte.

Up/Down select a bucket; N/P change page and G/E reach the first or last
bucket. I shows the byte's hex and printable form, class, count, whole
percentage of the active byte interval, and first/last absolute offset.
From that detail page, G/L jump back to its first/last occurrence.
O opens the occurrence navigator, showing the selected byte, exact occurrence
number/total, absolute byte offset and active captured span. Up/Down step
between occurrences, G/E reach the edges and never wrap. Previewing does not
move the Reader, change its range or add to location history. Enter explicitly
jumps to the selected byte using the existing Reader location route; Tab
returns to detail without a jump. Reopening begins at the first occurrence.
No match or empty scope cannot jump. From an occurrence, M reviews a
single-byte mark. **R Run** (middle footer) switches to an explicit preview
of the maximal consecutive sequence of that exact byte value within the
currently selected Snapshot, Page, or Range; it never extends beyond that
captured scope. The preview labels **Page Edge Run** or **Range Edge Run**
when the same captured byte continues beyond the selected scope; **Cap
Limit Run** means the final captured byte may continue outside the capture.
**Edge+Cap Run** discloses both limitations simultaneously. It does not claim the entire on-disk run. While reviewing a run, Up/Down moves directly between
distinct runs of the same byte value, skipping all duplicate occurrences
inside a run and clamping at the first and last runs. **B Byte** switches back. Both previews show the existing
range and exact proposed absolute endpoints. Tab or Back cancels without
changing the reading position, range or location history. Separate Enter
or Mark applies the chosen range and navigates to its first byte. The
navigator performs no file reads or writes; all offsets refer to the same
bounded snapshot.

## Readability

The browser, Reader, Compare, and Byte Inspector use the same layout with
clear space after each heading and before the final row. The read-only
service badge, directory, note, and lease status stay outside the overlay.
Closing the browser restores the original Files pane.

The native Files listing supports a physical single click on any of its
three displayed file or folder rows. It selects the exact entry in the
current filtered/sorted page; empty rows, row gaps, editing the filter,
unavailable listings and other tool pages ignore the selection. The first
press on a background Files window only focuses it. The press cannot open a
file, start Notes, write data or repeat while held. Use the existing Enter,
O Reader or D Notes action separately to open selected content.

The native listing footer has two separate explicit actions, **D Open in
Notes** and **O Read**. Click O Read to open the selected file in Reader
through the same existing read-only descriptor and lease path as the O
shortcut. The pointer targets use the actual two label lanes; the gap,
row selection, and Notes action cannot trigger Reader. Other tool pages,
filter editing, and unavailable listings do not dispatch the pointer Read
action. Folder preview still reports its existing rejection.

Inside the ordinary Reader, the same right-hand footer lane displays
**Back** and returns to the previously selected Files listing, just as
Tab does. The pointer Back action is inactive while editing the search
field or on any other Reader tool page. It does not reopen the file, issue
a storage request or change the originating filter.

A physical click on one of the ordinary Reader's three displayed content
rows now selects that text or hex row in the already captured snapshot.
It does not reacquire the file or change the originating Files selection,
query, bookmark, or range. Blank rows and a query edit remain inert.

The Reader footer also has separate clickable **X Hex/Text** and
**H Help / A List** lanes. They use the same existing in-memory mode,
help and match-list routes and preserve the selected byte across a mode
switch. Binary content remains hex-only. In the Files listing both
left-hand lanes still belong to the same Open in Notes action; the
authenticated Files page, not the screen coordinates alone, resolves
the contextual action. Editing and unrelated tool pages remain inert.

Clicking the Browse/Close badge during a filter or Reader query is an
explicit close of the read-only browser session, not a simulated V
keystroke. Reopening starts with the normal fresh listing; the private
filter/query cannot receive a spurious character and Terminal/Notes
drafts are unaffected.

The normal native Files listing header now includes **F Find** and, while
editing the filter, **Tab OK** as the same visible pointer target. This
does not read file content. The existing filtered/sorted listing remains
authoritative, including no-match recovery. The action is hidden on an
unavailable or empty underlying listing, or when a long extension caption
needs the full header; the keyboard filter remains available.

The same native header Find/OK pointer lane also works in the ordinary
Reader. It edits the existing bounded snapshot query, then explicitly
accepts it; the match list remains a separate action. A clipped snapshot
keeps its visible **128 Max** warning instead of the pointer button (the
keyboard Find shortcut still works). No query or match list reads storage.

A single click on a displayed Reader match-list row now selects that
match for review without jumping or marking a range. Blank rows are inert,
and the actual read position, history and content are unchanged until
an explicit Go or range confirmation.

The match-list footer also exposes separate pointer actions for **Go**,
**Review** and **Back**. Go explicitly moves to the highlighted captured
match; Review opens the existing range-confirmation page without marking
anything; Back cancels the review and preserves the reading position.
No result means Go and Review leave the snapshot and position unchanged.

The range-review page has separate physical **Mark** and **Cancel**
controls, and the resulting byte-range page has a **Back** control.
Mark commits the existing checked match range only after that separate
action; Cancel returns to the match list without replacing the old range.
An unavailable candidate has no Mark label and cannot commit.

The Reader now streams visual-row navigation and collects only the three
displayed rows for rendering, rather than materializing the full row table
for every selection, search scope, or page. The full compatibility table
still derives from the same stream. The host oracle exhaustively checks
every byte and visual row against the independent previous layout over
empty, dense-LF, CRLF, wide and mixed captures. All 44,077 native Files
field sets are byte-identical before and after this refactor across both
Rust compilers and optimization profiles.

The reproducible host microbenchmark `tools/native_files_row_benchmark.rs`
compares the production navigation operations and deterministic checksum
at identical optimization settings. Seven alternating measurements of
40,000 operations per snapshot gave median speedups of approximately
1.19–2.35× on the tested host (Rust 1.96.0 and 1.101.0). These are scoped
host measurements, not QEMU frame time, kernel throughput, or hardware
performance claims.

The native reliability journey still requires the complete independent
Notes-content limits fixture and all earlier physical control checks.
When the existing preview-repeat resource admission permits two
concurrent guests, the private repeat worker completes its unchanged
full boot and then runs the independent fresh Notes-content fixture
while the main process finishes the original persistence pair. The
two persistence boots remain sequential on the same selected volume.
The repeat and content checks use separate disposable disks and retained
logs/screenshots, with a fresh completion required for both. Without
sufficient resources, the identical three phases remain sequential.
Host scheduling tests establish retained work and failure propagation,
not an elapsed guest or device speed claim.
