# Home Canvas command palette

Apps Search remains the ordinary app search by default (Files, Terminal and Notes in the native desktop; the opt-in Slint pilot retains its two-app list). Open **Apps → Search** and click **Commands** (or focus it using Tab/Up and press Enter), or type **commands** and press Enter. The ordinary application search stays available behind the command palette. Use **App Search** to return to that previous query. Native App Search uses the same app metadata and multi-word alias matcher as Commands: try `browse`, `console`, or `journal` to find Files, Terminal, or Notes. The query bar shows the actual number of visible apps; a unique result may be opened by Enter, while zero or multiple results never activate an app without an explicit selection. Visible native results pack into consecutive rows in the same stable Files/Terminal/Notes order, so a unique Terminal or Notes match occupies the first row rather than leaving blank holes. The same row geometry drives drawing and clicking; old empty positions never activate a hidden result. The bottom hint explains whether Enter opens a unique match or explicit selection is needed. Settings and other view routes remain in Commands, not App Search. In the native App Search, clearing a nonempty query temporarily changes the same button to **Undo Clear**. An explicit click or keyboard activation restores the exact query and caret, not an app launch. The saved query is single-use and discarded when text is edited, the search closes, or input is quarantined. Parked Commands keeps its separate query and recovery state; Slint’s opt-in pilot is unchanged.

Results are actions that already exist in the running desktop, not suggestions for shell commands. **APP** results open Files, Terminal or Notes in the native desktop; **VIEW** results open Settings, Appearance, Accessibility, Display and Windows, Shortcuts, About, Window Organizer, Desktop Status, Window Guide, Screen Check, Review Saved, or Checkpoint. There is no command execution, power, filesystem mutation, or privilege action in the list.

Search is case-insensitive. Use more than one word to narrow the results, for example `view contrast`, `resolution`, or `open term`. Individual words can match titles, category labels, or aliases. Exact labels lead, followed by label prefixes, internal label matches, and aliases. Ties keep the stable menu order. Search does not write to disk or leave the authenticated desktop input route.

- In the native Apps Search and Commands query, click between letters to move
  the insertion marker. The physical [ and ] keys move it one position;
  Shift+[ and Shift+] move it to the start or end. Type to insert before a
  suffix, and Backspace deletes immediately before the marker. Clear resets
  the command results without leaving the palette. The **Delete Word** action
  removes the preceding word at the marker, preserving the suffix.
  Command Clear/Undo Clear restores the previous text and insertion position;
  App Search and the parked command query keep separate positions. Cursor
  motion does not change matching rules, ordering, or the result page.
  Review, Recent and other modal views never edit the underlying query.
  The opt-in Slint About pilot retains the original append-only search.
- The native query has a 16-character bound. Attempting a seventeenth character
  displays **Query Too Long / Backspace to Fix**, hides all matches, and prevents
  keyboard or pointer activation of the truncated prefix. The first Backspace
  explicitly accepts the retained query without deleting a character. Subsequent
  Backspace edits normally. Clear and edit recovery retain the rejected state
  when restoring an overlong query; App Search and parked Commands remain
  independent. The opt-in Slint pilot retains its existing behavior.

- The palette displays up to four commands per page and shows how many were found. Use **Previous** and **Next** to change pages. Editing a query goes back to page one.
- Click a result, or press Tab or an arrow to give it focus and then Enter. Enter without a highlighted result runs only a unique match. The focused app remains underneath a Settings view; choosing Files or Terminal switches focus and closes the palette; Open Notes uses the existing protected launcher route.

Search for `HELP` to open the native Shortcuts topic hub in Guided Help; Back from an individual topic restores the topic's keyboard focus.


## Direct native desktop tools
The original fourteen indexed actions include six direct navigation routes: search
**arrange** for Window Organizer, **status tray** for Desktop Status, **desktop
fit** for the existing Desktop Layout Guide, and **tones sample** for Screen
Check. Search **saved positions** to inspect the existing Layout Review directly,
or **checkpoint** to inspect the Desktop Checkpoint page. Opening these pages
never creates, changes, clears or applies a reference. Back still follows the
existing native route to Layout Memory or Status Diagnostics. Opening a tool does not yet move a window, change settings, or run a
command. The actual native controls remain responsible for subsequent actions.
The five result pages retain keyboard and pointer selection, scope, matching,
sorting, and aliases. A two-digit result count fits the existing compact status
band without truncation. No power actions or file writes are indexed.

The separately size-bounded opt-in Slint About pilot keeps the original eight
index entries; the six new routes are enabled in the native Home Canvas desktop.

## Recover search rules and resume a search

In the native desktop, **Undo Filter** reverses the most recent refinement
change (scope, matching mode, order, aliases or Reset Filter). **Redo Filter**
reinstates that change. Typing, paging, and Clear/Undo Clear never overwrite
this independent rules recovery point. A new rule edit supersedes it. Undo and
redo preserve the *current* command text, recompute results, and return to
page one; neither executes a result. With no rule edit the control is disabled.

**App Search** temporarily returns to the ordinary app query without throwing
away the command query, page or filters. The **Resume** button reopens the
same command results; editing or clearing the ordinary app query does not
alter them. Focus **Resume** using Tab/Up and press Enter to keep the
ordinary app query and its insertion position intact. Typing **commands**
and pressing Enter is still supported (and clears the ordinary app query). Backing out of App Search,
closing the launcher, selecting an app or view, or recovering from
input loss discards the entire temporary search session. No query or rule
history is stored on disk. The opt-in Slint pilot retains its prior controls.

## Native direct workspace routes

The native index contains twenty-six actions, including Open Notes. Search **style workshop** to
open Theme Studio, **recipe shelf** to inspect existing session recipes,
**walkthrough** for Desktop Tour, **advanced aids** for Access Tools, **grid
spotlight** for Display Tools, or **live map** for the live overlap
view. Search **work area usage** or **free area** for the same Window Overlap
view, then choose Usage without changing the layout. Both keyboard selection
and pointer activation use the existing shell pages; Back follows each page's usual path. Opening these routes never
applies a theme or recipe, marks a lesson read, toggles an accessibility or
display setting, changes window focus/positions, or opens a file. The
normal eight-entry Slint pilot is unchanged.


## Review before opening

Choose **Review** in the result footer (or navigate to it with Tab/Up and
press Enter). The heading becomes **Review Results**. Choosing a result
displays its exact command label, action effect and searchable keywords
without opening it. Only a separate focused **Open App** or **Open View**
action executes the existing route. Enter with no focused control is inert.
Back returns to the same query, filter and result page; **Direct** switches
back to ordinary immediate selection. Typing while a review is visible does
not change its target. Closing the launcher or losing authenticated input
discards the preview, so an old selection cannot execute later.

## Recent command routes (native desktop)

Choose **Recent** between Prev and Next to review up to four distinct
command-palette routes that you actually opened in this compositor session.
Most recent comes first; opening an existing route moves it to the front.
A preview, search, canceled selection, or unconfirmed Enter never enters
the list. Choose one of the rows to review its effect through the existing
Command Review, then explicitly Open. Back returns to the list, then to
the exact original query, filters and result page. No app focus or settings
change until an explicit Open. **Clear List** asks for a separate
confirmation; Cancel or input loss leaves the history unchanged. For one
entry, open its existing review, choose **Remove**, then separately confirm
the exact named route or Cancel. The list compacts without changing its
remaining order. **Undo Remove** restores the last removed route once,
at its original position. A new confirmed removal supersedes that point;
a route invocation that changes the list or confirmed Clear List expires
it. Reopening the already-first route, review and canceled removal do not
expire it. None of these controls opens an app or alters the original search. This
remembers route labels only, never search terms, file names, editor text
or settings values, and does not survive compositor replacement or reboot.
The separately size-bounded Slint pilot is unchanged.

## Open Notes (native desktop)

Search **notes**, **note editor** or **journal** in Commands. The APP result
**Open Notes** uses exactly the same authenticated physical launcher
acknowledgement as Apps → Notes and ordinary App Search. Review states
"Opens Notes If Idle" and "Busy Editor Kept". A preview, canceled choice,
or unconfirmed Enter cannot open Notes or read/write storage. Explicit
Open App focuses the existing Terminal slot, opening the Notes menu only
if its editor is idle. An active command or Notes draft remains untouched;
no editor input or file command is forwarded. Recent Commands remembers
that the route was explicitly invoked, including when the broker kept
existing work instead of opening a fresh Notes menu. The opt-in Slint
pilot retains its original eight-entry index.

## Recover a zero-result search (native desktop)

When the current query has no matches under the active scope, matching mode
or alias restriction, the palette checks its same real command index for
the smallest set of rule relaxations that would admit a result. It displays
the exact changes and predicted result count. Select **Relax Filter** to
apply only those changes (the query, current sort order and Review mode
remain intact). No route runs until separately selected. The existing
Undo Filter reverses this real rule change; Redo Filter restores it.
If even unrestricted search cannot match, no recovery button appears.
Typing a different query recomputes the suggestion immediately.


## Native integer calculator

Search **calculator**, **math**, or **arithmetic** in Commands and open the
Calculator view. The keypad accepts pointer selection, Tab/Up/Down and Enter, or direct
physical typing: digits, +, -, *, /, %, =, S (sign), Backspace (delete), and
X (clear). Enter still selects the focused visible key. When Large Labels
is enabled, native utility buttons keep full labels using condensed spacing;
short buttons retain normal glyph height so the keyboard focus edges do not
occlude the text. The calculator
history view never accepts typing as a calculation. Enter a signed 32-bit integer, select ADD/SUB/MUL/DIV/REM, enter
a second number, then explicitly select EQ. SIGN, DEL and CLR adjust the
current value or clear the calculation. Division is integer division;
overflows or division by zero are reported without changing the operands.
An out-of-range input digit or sign blocks calculation until DEL explicitly
acknowledges the rejected input (the accepted prefix stays intact) or CLR
clears it; a truncated number can never become an implicit result.
A result can be the first operand of a subsequent calculation; choosing
a further operator while entering the second value requires EQ first.
**HIST** keeps the four most recent successful calculations within this
calculator session. CLR clears the current expression without erasing history. CE (or the physical
E key) clears only the current entry, including a rejected or overflowing one,
without discarding the staged first operand and operator or changing history
and memory. A new operand and explicit Equal are still required. Large Labels
keeps the full signed values, operator and error text separately readable.
Choose a result row to inspect exact operands, operator and result; Back is
initially focused and remains inert. Use Result explicitly restores a value
only when no unfinished entry or expression would be replaced. Review and
Clear List preserve current input, and clearing history requires a separate
confirmation. Failed or overflowed arithmetic never enters the list.

For a committed DIV or REM item, **Exact Div** or **Exact Rem** opens a
read-only identity review. It shows the existing signed integer quotient
(truncating towards zero), signed remainder, reduced rational numerator and
positive denominator, and the decimal expansion. The decimal is exact only
if it terminates within eight fractional places; otherwise it is explicitly
marked **Decimal Truncated**, never silently rounded. For example, 7 / 3
shows quotient 2, remainder 1, fraction 7/3 and 2.33333333 (truncated).
-9 REM 2 stays -1 in the original calculator, with quotient -4 and remainder
-1 in review. Neither reviewing nor typing in the review alters an expression,
memory register, or history; Back returns to the same item and its review
button. The integer arithmetic and conversion permissions are unchanged.
These are real native UI and host/target-link tests, not yet guest acceptance.

### Decimal mode
Choose **Decimal** beside Hist to open the native three-place fixed-point
calculator. It supports values from -999999.999 to 999999.999, physical digits,
the period key or the point button, sign, Add/Sub/Mul/Div, explicit Equal,
repeated Equal, Clear, Clear Entry, Delete and canceling an empty pending
operator. It uses scaled checked integers, not binary floating point:
0.1 + 0.2 is exactly 0.3. If multiplication or division would require more
than three fractional places, the result truncates toward zero and displays
**Result Truncated** (7 / 3 → 2.333). This is an explicitly bounded
precision mode, not an unrestricted scientific calculator. A fourth typed
fraction digit is rejected; Delete acknowledges that rejected digit or
Clear Entry discards the entry. Equal cannot operate on a silently cut
prefix. Overflow and zero-divisor errors retain the staged operands.

**Int** returns to the original signed integer calculator, preserving its
unfinished expression, four-entry history and memory register. Decimal
mode retains its own temporary entry while switching within the same
calculator session. Its **Hist** retains up to four successful decimal
calculations, marking truncated entries as TRUNC. Choose a row to review
the exact scaled operands, operator, result and accuracy label. Use Result
or Replay explicitly restores a completed value or stages the original
operands only when no unfinished input would be replaced. Replay requires
a separate Equal. Clear List has a separate confirmation and keeps the
current value; CLR keeps the history. This is independent, volatile decimal
history, not integer history, memory sharing, or persistent storage.
The decimal History page also opens **Memory**. Store, Add and Sub use the
current valid three-place input without changing it or the retained expression.
The preview shows the exact next register value (or an out-of-range message)
without performing the operation. Clear affects only that register; Undo and
Redo recover one actual register change. Recall requires an idle/result
calculator and returns to the keypad, preserving unfinished expressions and
rejected input. The register and its recovery are separate from integer memory.
The native two-resolution focused glyph and route tests cover this behavior;
the physical QEMU memory journey must still run on the merged candidate. Leaving the calculator, closing the launcher,
or authenticated input loss clears both modes. The same bounded native
keypad geometry, keyboard dispatcher and focus/contrast rules are reused.
Host tests cover both viewport sizes and complete glyphs; real QEMU input
and recovery evidence remain pending on the exact future PR.

### Native unit converter and Decimal Mode route

Search the existing command index for **Decimal Mode**, Fractions,
Temperature, Metric, Percent or Discount. The native index now contains 30 routes on eight
pages; existing order, Apps matching, and the optional eight-route Slint
pilot remain unchanged. Direct or reviewed opening reaches the same native
decimal keypad. The existing Pin Route transaction can assign this exact
destination to either dock slot; Preview does not launch, Apply does not
activate, and Undo restores the prior pair. Opening a committed shortcut
does not focus or start another app.

Within the authenticated calculator keypad, lowercase **D** opens Decimal
mode, **H** opens the current mode's history and **I** returns from Decimal
to Integer. On the Decimal history list, **M** reviews its independent
memory. These keys are existing admitted utility input; other typed
letters or digits are inert in the review panes. All controls also retain
normal focus/Enter/pointer navigation.

From Decimal mode enter a value, choose Hist → Units, select a pair and
Reverse if needed. The first catalog page covers Celsius/Fahrenheit,
metres/feet, kilometres/miles and kilograms/pounds. More Units covers
centimetres/inches, litres/US gallons, km/h/mph and square metres/square
feet. The two pages return to the exact selected row. All eight directions
use exact international unit ratios, bounded scaled integers, and truncate
toward zero only at the final result when necessary. Temperature rejects
values below absolute zero; other measurements reject negative input;
out-of-range values never silently saturate. Formula shows the actual
pre-offset, multiplier, divisor and post-offset used by the shared
calculation, and always returns to the same direction. Reverse only
changes interpretation of the reviewed source; the calculator input and
history are unchanged until explicit **Use Result**. This controls a
standalone valid input only; a pending operation, invalid input or
unrepresentable result cannot overwrite the expression. No formula review
or conversion writes a file, invokes another app, or shares registers.

### Native percentage tools

Enter a base value in Decimal mode and explicitly store it using Hist →
Memory → Store. Return to the keypad, type the current amount or percentage
rate, and open Hist → Percent. The five native review modes show the actual
saved base, current input and prospective result:

- **Percent of Base** computes base × rate / 100.
- **Share of Base** computes amount × 100 / base.
- **Change from Base** computes (amount − base) × 100 / base.
- **Add Percent** computes base × (100 + rate) / 100.
- **Subtract Percent** computes base × (100 − rate) / 100.

For example, a base of 200 and input 15 gives 30, 7.5%, −92.5%, 230,
and 170 respectively. Signed arithmetic follows the displayed formulas
even for negative base values; share/change refuse a zero base. Exact
scaled integer arithmetic truncates toward zero only once, at the final
three-place result, with an explicit accuracy label. Missing memory,
rejected input, divisor zero and out-of-range results cannot apply.

Choose **Compare All** from the percentage menu to inspect the base and
input with all five prospective results together. Every row independently
reports EXACT, TRUNC or ERR; failed share/change calculations retain the
other valid results. The summary provides no Apply control; Back returns
to Compare All and a separate individual review is still required.

Back is initially focused. Inspect or cancel without altering the live
expression, memory or history. A separate **Use Result** loads only a
valid standalone calculation, never a pending operator or invalid input;
the result is not automatically placed in history and the old repeat
operation is cleared. Returning restores the previous choice, and input
loss clears the same temporary calculator state. No new app, authority,
file operation or separate compositor is introduced. The optional Slint
pilot is unchanged. Host and target-link evidence is not actual guest
acceptance; exact physical QEMU review/use remains pending on the future PR.

After an explicit **Use Result** from a unit or percentage review, open
Hist → **Recover**. Value Recovery shows the live entry and exact Undo
(or Redo) target, including trailing fractional zeroes, signed zero,
entry status and the prior repeat state. Only a separate **Restore**
swaps the two entry states; Back is initially focused and never applies
recovery. Restoration leaves both history lists and memory registers
untouched, and can be reversed until another entry changes, a separate
history result or memory recall replaces it, or Clear List removes its
repeat reference. A newer actual transformation supersedes the old
recovery. A missing point is shown explicitly and Restore is disabled.
There is no disk history or persistence.

In Decimal History, **Summary** reports the exact retained count,
minimum, maximum, and sum of the last four recorded scaled values,
including totals outside the individual-input range. A separate count
identifies truncated source results. **Exact Stats** shows the mean
and median at three fractional places together with signed remainder
and denominator in thousandth units; for example, 3.777 with remainder
2/3 describes 3.777666… exactly as a rational value. These are statistics
of the recorded values, not a claim that previously truncated expressions
were recovered at full precision. The summary and stats are read-only,
preserve unfinished expressions, and follow the existing integer
history's checked summary and rational statistics model.

A successful decimal division has an **Exact Ratio** review. The
original scaled operands give a reduced signed fraction with positive
denominator, independently of the recorded three-place answer. The
separate signed residual is a reduced fraction of one thousandth.
For 7 / 3 the recorded 2.333 has exact ratio 7/3 and residual +1/3
of .001; for −7 / 3 the residual is −1/3. An exact result has zero
residual. Review cannot replay the calculation, and a separate Back
returns to the same history record with its Ratio button focused.

A completed Decimal History item also has **Memory**. Inspect the
recorded value and its exact/truncated status, then focus Store, Add or
Subtract to review the prospective register. An explicit action uses
the same checked decimal memory arithmetic, without loading or
replaying the record or replacing an unfinished expression. Out-of-range
results are refused; the old register and undo point are preserved.
Undo and Redo on the record review preview the exact prior or next
register (including empty) before a separate action; the same recovery
point is available in the normal Memory page. Neither changes the
history or current entry.

From Decimal History, inspect a particular record and explicitly choose
**Remove** in its title band. The separate confirmation displays the exact
operands, operation, result and accuracy; Cancel is initially selected.
Removal compacts only this four-entry list. Neither the pending calculation
nor current value, conversion recovery or memory changes. In Hist →
Recover → **History Undo**, inspect the most recent removed record and
explicitly Restore it at its original slot once. Another actual removal,
successful calculation or Clear List supersedes the recovery point; an
unsuccessful calculation or preview/cancel does not. The same bounded
record-list mutation is shared with the Integer calculator, but the lists
and recovery are separate.

The calculator also has a session-only **Memory** register under **Hist → Memory**.
Store or add/subtract the current valid signed number using checked 32-bit arithmetic.
An overflowing memory operation leaves the previous register unchanged. Recall is
explicit, and only enabled for a blank entry, an empty second operand, or a
completed result; it cannot overwrite a partially typed number or an invalid
entry. Memory Recall does not create a history item. Back restores the same
history/entry; Clear Mem forgets only the register. CLR and Clear List keep
memory intact. The panel accepts keyboard focus/Enter and pointer controls; direct
numeric keys remain inert while reviewing Memory.
**Undo** in the Memory title band restores the register before the latest
meaningful Store, Add, Subtract or Clear, including its original empty state.
A same-value store, zero add/subtract, or rejected overflow leaves the recovery
point intact. Undo is single-use, never recalls the restored register or edits
the expression/history. A new actual register change replaces that reference.
Back from Calculator, closing the launcher or authenticated input loss discards
all temporary calculation, history and memory state.
A non-negative completed History item can also be copied to **Data Size**.
The existing Calculator record remains immutable even if its current
expression is unfinished. The copy opens as an explicit byte count, with
a COPY cue; edits and direction changes affect only the temporary
converter. Back discards the copy, preserves the original History item and
current expression, and restores Data Size button focus. Negative or
missing records cannot be copied, and authenticated input loss discards
the temporary utility state just as it does for the number converter.
The arithmetic is shared with the existing Terminal calc command, but
this native view never submits a Terminal command, opens a file, writes
storage, changes window focus, or adds a privileged input route. The
optional Slint pilot retains its original index.


## Native number converter

Search **converter**, **radix**, **hex**, **binary**, **octal**, or **duration** in Commands.
The bounded keypad converts unsigned 32-bit decimal to hexadecimal, hex to
decimal, binary to decimal, or literal seconds into hours, minutes and seconds. DEC/HEX/BIN/TIME
changes the view of the same exact numeric value, never reinterprets the
digits. A-F are only enabled for hexadecimal input. BIN displays all 32 bits in two 16-bit halves (HI and LO), and only 0/1 can append bits; mode changes preserve the same numeric value. DEL/CLR are explicit;
an overflowed digit hides the conversion until DELETE acknowledges that
rejected input or CLEAR resets the value, never silently converting a
truncated value. Pointer selection and Tab/Up/Down/Enter use the existing
native launcher input. Back/close discards the temporary value. These are
pure local conversions using the same unsigned helpers as Terminal radix
and duration; nothing reads the clock, executes a Terminal command, or
accesses files or storage.

Large Labels keeps complete decimal, hexadecimal, octal, binary and duration
readouts in three 21-row lanes below the title controls. The enlarged keypad
rows are slightly compressed while their original center points, key identities
and keyboard order remain unchanged.

In DEC, HEX and OCT modes, **Bases** opens a read-only review of the same
unsigned word in decimal, hexadecimal, octal, and both fixed-width binary
halves. Hex uses a separate status-band button so all sixteen hex digits
and the original hit targets remain available. Back restores the exact
input mode, value and focus; typing while reviewing cannot edit it. An
overflowed input cannot open the review until explicitly recovered. Native
OCT input remains bounded; this review does not change Terminal parsing or
input.

In BIN mode, **Bits** opens a read-only interpretation of the exact 32-bit
word: unsigned and two's-complement signed decimal, hexadecimal, and the
number of set and clear bits. For example, 80000001 hex is 2,147,483,649
unsigned, -2,147,483,647 signed, with two set and thirty clear bits.
Use pointer or Tab/Enter to choose Bits. Typing while the review is
open cannot change its value, and Back returns to the same BIN input
and focused Bits control. A rejected overflowing digit disables Bits
until explicitly recovered. Closing or losing authenticated input still
clears the local converter state.

From Bits → Bytes → Bit Pos → Ops, the ordinary unsigned converter
also offers **Edit Local Bit**. Set, Clear and Flip preview a change to the
selected position, with the current hexadecimal word and exact proposed
word. Setting an already-set bit or clearing an already-cleared bit is
disabled, and Cancel is initially focused. Only explicit Apply changes
the converter's temporary word, not a Calculator History record, process
memory, file, or device. Recover opens an exact Undo or Redo preview for
the latest meaningful bit edit, including its original bit position.
Another accepted digit, Delete, Clear, or actual duration conversion
supersedes that recovery; changing radix or reviewing an edit does not.
The special signed Calculator History bit inspection remains read-only
and does not expose Edit Local Bit.

The same Bit Ops page also offers **Range**, including on an immutable
signed history inspection. Select Low End or High End, then Previous/Next
or Min/Max to adjust one inclusive endpoint without crossing the other.
The review shows both indices, width from 1 to 32, the exact mask in the
original word, extracted unsigned decimal and two's-complement signed
decimal of precisely that field. For the word 80000001 hex, range 31–31
has mask 80000000, unsigned 1, signed −1; range 0–30 has mask 7FFFFFFF,
unsigned and signed 1. Back restores the same bit position and exact
word; no read, write, edit, or transfer is performed.

The ordinary unsigned Converter also has **Extract** beside Min/Max.
It previews the original and proposed hexadecimal words, using the exact
unsigned value from the selected inclusive field (shifted to the
least-significant bits). Cancel is the initial keyboard focus and keeps
the previous range selection and word; a no-change extraction is disabled.
Only Apply replaces the ordinary temporary word. It opens the existing
Edit Local Bit page with an exact **Undo Extract** / **Redo Extract**
recovery of that whole word, retaining the original inspected bit position.
Later accepted edits replace or invalidate the same single recovery slot.
The signed Calculator History review never offers Extract or Apply, and
no path changes a history record, process memory, file or device.

In TIME mode, **Days** opens a read-only breakdown of the entered literal
into total seconds and exact whole days, remaining hours, minutes, and seconds.
For the maximum unsigned 32-bit value, the breakdown is 49,710 days,
6 hours, 28 minutes and 15 seconds. Back restores the original seconds
and Days focus. Keyboard editing is inert during inspection. Overflow
disables review until explicitly recovered. No clock or calendar is read.

From Days, **Math** opens duration arithmetic for an explicitly entered
unsigned seconds value. Add or Subtract chooses an operation, then the
existing day/hour/minute/second editor creates a separate offset starting
at zero. **OP** changes the operation without changing the entered
offset. Zero clears its fields. An invalid field or out-of-range offset
requires explicit recovery before review. **Review** shows the exact
base seconds, offset and proposed result. Back is initially focused and
returns to the intact offset editor; Cancel returns to Days without
altering the original. A negative subtraction, addition beyond u32,
or no-change result cannot Apply. Only explicit Apply replaces the
temporary TIME value and establishes the existing exact Undo/Redo point.
It never changes a Calculator History source, reads a clock or calendar,
or dispatches a client command.

## Discover the desktop tools from Apps

The native Apps menu now has a keyboard- and pointer-selectable **Tools**
button beside Session Controls. The catalog has three equally sized,
full-width buttons in the same visual and keyboard order: Calculator,
Converter, Data Size, then Back. Each tool has a plain-language description
and the reset policy appears above the choices. Descriptive labels do not
act as hidden hit targets. The catalog opens the same existing views (not
duplicate apps); Back from any tool clears that
tool's temporary input/history and restores the corresponding catalog
selection. Back from the catalog restores the Tools button in Apps. Direct
Command Palette launches still return to Settings. Opening or navigating
the catalog does not focus a client, execute a command, access storage or
arm a power operation. Session Controls remains a separate action and
retains its original keyboard shortcut. The optional Slint pilot is
unchanged.

From a Calculator history item, **Convert** opens an isolated Number
Converter copy of that exact completed, nonnegative result. It is available
even while a different calculator expression is unfinished, because it does
not restore or replace the calculator's value. Negative results have no
unsigned conversion and the action is disabled. Edit the temporary converter
copy as needed; Back discards the copy and returns to the exact history
record and its Convert control. The source calculation, current draft and
history remain unchanged. Closing the desktop panel or losing input discards
the temporary utility state; it never leaves a stale handoff to replay.


When the native Converter is open, type digits directly, H for Hex, N for
Decimal, I for Binary, T for seconds, Backspace to remove a digit, and X to clear.
Hex accepts B–F in either case and uppercase A (Shift+A); lowercase A
always closes the desktop modal. Typed and on-screen keys have the same
bounds, enabled state and overflow recovery. A utility accepts these
keys only while its own modal has authenticated input focus. Input
integrity loss discards its session-local calculator/history/converter/
data-size state while keeping the utility modal, rather than sending queued digits
or operators to Files, Terminal, or power shortcuts. The opt-in Slint
About pilot contains none of these native utilities.


### Native Data Size utility

Search **capacity**, **byte**, or **data size** in Commands (Review shows BYTE CONVERSION ONLY),
or in Apps → Tools choose **Data Size** to enter an unsigned byte count up to
18,446,744,073,709,551,615 (u64 maximum). Choose KiB, MiB, GiB or TiB;
the whole count and exact remaining bytes are shown, not a rounded size.
Large Labels keeps the full twenty-digit byte/count input, exact output and
remainder or overflow guidance in distinct enlarged rows. The family switch
and numeric keypad retain their hit targets.
For example, 1,099,511,627,899 bytes is 1 TiB plus 123 bytes, or
1024 GiB plus 123 bytes. Enter digits directly or select the keypad with
Tab/Enter or pointer. The footer also lists direct K/M/G/T shortcuts;
these choose KiB/MiB/GiB/TiB only within Data Size, retaining the current
input and respecting the same disabled-action rules. Delete removes one
decimal digit, and Clear resets the
input; an overflowing digit suppresses the derived result until Delete
acknowledges the rejected digit or Clear resets. Changing units in byte-to-unit mode never
reinterprets the byte input. **Swap** (or the physical S key) opens the
reverse unit-to-byte mode, with a separate count and independent unit.
For example, 2 GiB produces exactly 2,147,483,648 bytes. The unit count
is explicitly identified in the header, and checked multiplication
suppresses any result that exceeds u64. Select a smaller unit or delete
a digit to recover from a multiplication overflow; rejected input digits
retain their normal Delete/Clear recovery. Swap restores the other mode
exactly, including its input, selected unit and error state. Clear affects
only the visible mode. Choose **To SI** (forward), **Set SI** (reverse), or
the physical F key in either direction to select exact decimal KB/MB/GB/TB
multipliers (1000-based), or **To IEC** / **Set IEC** to restore the binary
KiB/MiB/GiB/TiB family (1024-based). The literal count stays unchanged in
reverse mode when the explicitly selected scale changes, e.g. 2 GB is
2,000,000,000 bytes. In forward mode, the exact byte input stays unchanged
while the whole count and remainder use the selected scale; 1,099,511,627,899
bytes is 1 TB plus 99,511,627,899 bytes. Each direction retains its own
family on Swap, and All opens the corresponding read-only family review; the existing
explicit transfer still cannot replace a busy byte input. A unit-scale
multiplication overflow can be recovered by switching families or units;
a rejected digit must still be acknowledged by Delete/Clear.
Back restores Data Size focus in Tools, and exiting
or losing authenticated input discards both values. This is a separate native
session-only arithmetic utility, not a drive-space probe or a file read.

The QEMU utility acceptance journey uses a cursor parking point immediately
outside the narrow native panel to keep its exact text oracles clear.
The host harness regression drives the same click, key, screenshot and
pixel-oracle sequence with synthetic acknowledgments at both resolutions.
Compared with center-only round trips (excluding the former extra hub
parking trip), it requires 382 rather than 812 motion packets at
1280×800, and 378 rather than 358 at 640×480. At the time of that comparison all 273 action transitions,
130 pixel checks and screenshot identities were unchanged. The later
reverse conversion adds separate physical-input actions and nine checks;
its updated comparison is tested against the same center-only route: 277
actions, 139 text checks and six icon checks at both sizes. The wide route
uses 386 instead of 822 pointer motion packets; compact uses 382 instead
of 362. These are synthetic host routing counts, not guest performance. The real
guest still must acknowledge each physical motion/button transition after
frame publication; these host counts do not establish QEMU wall-clock
speed, guest latency or real-hardware performance.

The later utility journey preserves the same 344 click/key actions, every
screenshot identity, and all 243 text/icon checks including the new Bits
and decimal-unit reviews. Between consecutive clicks it moves directly
to the next hitpoint, with no button held. It still parks at the same
clear coordinate before every keyboard action and screenshot and still
waits for each physical packet's exact fresh frame acknowledgement.
The host route comparison (center round trips / adjacent round trips /
direct consecutive clicks) is 428 / 448 / 351 motion packets at 640×480
and 966 / 452 / 355 at 1280×800. This removes 97 redundant motion
packets in each complete utility journey compared with the prior adjacent
route. Actual guest verification and elapsed runtime remain pending.

The three tools also have distinct native 12×12 monochrome cues: calculator
keypad, opposing conversion arrows, and graduated data-size bars. The same
typed icon identity is used for each Tools card and matching command result
or Recent entry. These are supplemental labels, not new hit targets or storage
capabilities. Large-label mode still reserves the entire text lane. Six
additional exact foreground-and-padding checks use the existing QEMU route
and catalog captures; no physical input sequence or screenshot was added.

**Dock Quick** and **Dock Pins** open the existing native session shortcut
menu and editor. Search for Dock in Apps Search, explicitly widen to
Commands, select the matching route, and confirm its review. Opening either
view does not edit or launch a pin. The command index now has 26 entries
across seven pages (two on the last page). The optional Slint pilot still
uses its original eight-entry index.

### Remove one calculator history item

In the native Calculator History, inspect an item and choose **Remove**.
The confirmation names the exact selected result and defaults focus to
Cancel. Confirming removes only that record, leaving the other records in
order and preserving the current operands, draft, result and memory.
**Undo Remove** on History returns the item to its original position once.
A successful new calculation, another actual removal or Clear List
supersedes this recovery point; failed arithmetic, inspecting a record or
canceling does not. Closing the Calculator or losing authenticated input
discards all temporary calculator state, including pending consent and
recovery. No application dispatch or disk storage occurs.

Data Size also has an **All** button. It opens a read-only conversion
overview of the exact accepted byte total (whether the current direction
starts with bytes or an exact unit count). KiB, MiB, GiB and TiB each
show an integer whole count and its exact remainder in bytes. Overflowed
input or a unit-to-byte multiplication outside u64 disables All. The
overview cannot edit the current number, direction or unit. Back returns
to the original input and restores focus to All; closing or input loss
discards the temporary utility state as before. The compact main footer
uses REM B for remainder bytes and retains K/M/G/T unit shortcuts.
In the forward bytes overview, choose **Decimal KB to TB** for the same
exact byte total divided by powers of 1,000 instead of 1,024. Every row
shows the whole decimal count and exact remaining bytes, with no rounding.
**Binary KiB to TiB** switches the readout back; Back preserves the original
input and chosen binary unit. The reverse transfer review remains unchanged.

In reverse (unit count to bytes), the overview offers **Use Bytes** only
after a count was explicitly entered and the resulting exact byte count
fits u64, and only when the parked forward byte input is empty and valid.
A typed zero is an occupied input, not an empty field. The disabled
**Byte Input Busy** label explains why an existing forward value is
protected; **Enter Count First** explains an unentered count. Back remains
the initial focus and cancels the preview. Explicitly clear the old
forward input before returning to reverse Overview if you want to
transfer. Use Bytes fills the forward register with the exact result,
retains that register's selected unit, and preserves the reverse count
and unit for Swap. No result is copied implicitly or to another app,
the clipboard, or disk.

From **All → Plan**, choose **Block** to calculate hypothetical allocation
in 512, 4096, 8192 or 65536-byte blocks. The exact accepted input remains
unchanged. The planner reports the needed whole-block count, padding
bytes and rounded total; if the padded total exceeds u64, the count and
padding are still exact, and the total explicitly reports out of range.
**Compare** reviews counts, padding or totals for the four presets,
without changing the selected block size. Back preserves the exact
previous plan, original inputs and unit preferences.

**Custom** opens a separate decimal bytes-per-block draft, initially
showing the current block size. It accepts a positive size from 1 through
1,048,576 inclusive (not necessarily a power of two). Zero and a rejected
over-limit digit disable Apply. The last accepted prefix is not silently
submitted: Delete acknowledges the rejected digit before further entry,
and Clear resets the draft. Cancel is initially focused. Only explicit
Apply changes the hypothetical block size, never the byte input or
parked register. Entering a standard preset selects that preset again;
the comparison page continues to compare the four named presets.

**Fit** in Block Plan uses the same independent entered-register semantics
as capacity fit: the forward byte register is the required payload and the
reverse unit count is the capacity limit, regardless of the direction
currently displayed. It shows the exact reverse limit, forward padded
payload and padded spare or shortfall. Missing or invalid registers and
overflow are reported rather than substituted with zero. **Counts** in
the fit review separately gives the required ceiling block count, the
number of whole selected-size blocks that actually fit the entered limit,
and the remaining bytes too small to form a whole block. Counts remain
mathematically exact even if the padded byte total would overflow u64;
missing registers stay unavailable. Back first restores Fit, then the
unchanged selected block. No file, actual
partition, filesystem block size, physical device or storage is read or
changed by any of these planning operations.

### Favorite command routes

In Command Review, explicitly select **Favorite** to keep the indexed route
in a separate session-only favorites list (up to four). Existing favorites
show **Unfavorite**, which removes only that route; a full list shows
**List Full** rather than silently replacing a favorite. In Recent Commands
choose **Favorites** to browse the saved routes. Selecting one always
opens the existing Command Review; only a separate Open App/View activates
it. Back returns to Favorites, then Recent, then the original search.
Favorite edits never change Recent history, execute an app or write to disk;
clearing Recent does not clear Favorites. In Favorites, **Clear List**
opens a separate confirmation; Cancel and unfocused Enter keep the list.
**Undo Edit** restores the previous complete four-slot ordering after a
successful add, removal, Move First, or confirmed Clear List. Focusing
Undo Edit previews the restoration without changing routes. It is single-use;
another real favorite edit supersedes the previous snapshot. Rejected
additions, review, cancellation and route invocation do not replace it.
The list contains only the
existing static route identities, not query text, files or settings. It
survives closing and reopening the launcher in the same compositor
session, but not a compositor replacement or reboot. The separate
opt-in Slint pilot retains its existing behavior.

### Search acceptance route

The narrow command search/refinement journey parks its released physical
pointer beside the panel at wide resolution, then returns it to the
original center before the wide organizer, right-hand status tray and
Notes journeys. Compact retains the original route. The synthetic host
routing test drives both versions through the same frame-publication and
pointer-acknowledgment helpers: all 151 action transitions, 79 oracle
checks and screenshot identities are identical. At 1280×800 acknowledged
motion packets drop from 310 to 180; at 640×480 they remain 142. These
are host routing counts, not elapsed guest time. Every real physical
mouse packet, button press/release, frame acknowledgment and screenshot
assertion remains required.

For a favorite below the first slot, Command Review displays **Move First**.
Explicitly select it to promote that one route, preserving the other routes'
relative order. The review remains open and nothing launches. A route already
first or not favorited has no Move First action. Favorites can also be opened
directly by a committed Favorites dock pin.

The native Hindi Labels command uses the existing view index and explicit command review. Choosing it opens the opt-in pilot only; neither independent session preference (Apps labels and Window Titles) is toggled by search, review, or focus. Search aliases: Hindi, language, Devanagari, pilot, bilingual. When the existing Apps bilingual preference is explicitly On, the ordinary
App Search results also display the corresponding licensed Hindi word
beside the English Files, Terminal or Notes label. The label moves with the
actual packed result when filtering, without changing its matcher, target
or hitbox. The smaller mask fits the short Notes row; the taller rows can
use the larger mask. Off restores the same English-only result pixels,
and the separate Window Titles preference is unchanged. The same preference supplies the three app labels in ordinary Commands
result rows, while retaining the full English Open Files, Open Terminal,
or Open Notes intent and the separate APP category. The same app labels continue through Recent, Favorites and the command
review heading, with condensed English text in larger list rows to
reserve the Hindi and APP category lanes. Non-app routes, actual route
identities, preview-only behavior and the separate explicit Open action
are unchanged. Returning to App Search
preserves the typed query and its bilingual packed result.

Session Changes opens the existing Status Tray read-only activity page; searching, previewing, and opening it do not clear or add shell history. Aliases: desktop history, activity, events.

Undo Edit and Redo Edit use the existing recovery control when there is no
cleared-query checkpoint. They restore the last actual text or word deletion
with its exact caret, preserving the active search rules. Explicit Clear and
Swap Queries retain priority and reset text-edit recovery.

While focus rests on Scope, Match, or Aliases, the footer previews the next
setting and its exact result count using the same ranked command index.
No rule changes until activation; elsewhere the footer stays on current
results and page count.

App Search now has its own header Undo/Redo for the most recent text edit,
including the exact caret. It independently preserves Clear/Undo Clear and
the parked command query. Closing search drops only its session recovery.

The native search input also follows Large Labels: short queries use
18-pixel character cells, while longer queries keep every character visible
in 12-pixel cells. Both use 21-pixel-tall glyphs. The insertion caret and
physical pointer mapping use the same pitch, with the count/limit lane
unchanged. This applies to App Search and the existing Command Palette,
without changing matching, authorization, or the optional Slint pilot.

### Focus Layout route

The native index appends Focus Layout (aliases Solo, Single App,
Workspace) after Session Changes. It opens the existing Window Organizer
review, not an immediate focus or hide action. The default native index
now has 30 routes on eight pages, with all previous route ordering intact.
The bounded Slint pilot's eight-entry index is unchanged. A reviewed
Focus Layout command may be pinned to either dock shortcut using the
existing Pin Route confirmation; neither pinning nor opening it applies
the layout.
