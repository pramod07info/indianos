# Longer native Notes candidate — isolated host/target probe

The legacy normal desktop Notes mode supports a safe 20-byte single line.
The optional native longer mode now connects a 40-byte multiline editor to
the existing PID3/PID1 broker, unchanged kernel syscalls and shared-name
authority. The optional 256-byte mode is now linked through the same native editor,
PID3, and authenticated PID1 broker. The isolated crate remains a
host/target harness for the same shared source. Legacy short Notes behavior is retained. Full live guest
qualification, not host and target-link evidence, is the remaining
release criterion.

## Candidate request shape

The current authenticated IPC body limit is 64 bytes
(`rust/kernel_core/src/ipc.rs`, `MAX_PAYLOAD`); receive copy-out is 72 bytes.
The proposed separate N2 envelope occupies exactly 64 bytes:

* Bytes 0–1: N2, not the existing F request family; byte 2 is read, create, or
  replace. Byte 3 is name length, byte 4 body length, bytes 5–7 zero.
* Bytes 8–23: one existing validated `Name`, up to the existing Notes 13-byte
  leaf limit, with canonical padding. No caller-selected directory, PID,
  capability, pointer, descriptor, offset, or device.
* Bytes 24–63: up to 40 printable ASCII bytes including literal LF, no CR,
  NUL, tab, other controls or non-ASCII bytes; unused bytes must be zero.
  Read requests carry no body. Create and replace require nonempty body.
* The existing F decoder rejects N2 rather than interpreting it as a legacy
  20-byte request. The desktop PID1 recognizes N2 separately, only inside
  the existing authenticated single-request Enter exchange.

The proposed two-row budget is not an app-support claim. Existing VFS
`MAX_TRANSFER` is 256 bytes; normal authenticated syscall32's read buffer
ceiling is 72 bytes. That suggests a single 40-byte atomic save could fit the
existing descriptor boundary; it does not prove end-to-end guest acceptance.
The harness itself has no storage dispatch or UI authority; the actual
desktop integration reuses the native broker and existing renderer.

## Evidence and next steps

- Host: exact roundtrip for a 40-byte LF/trailing-space body and reused
  `Name::path`; refuse legacy packets, every invalid length, dirty padding,
  forged controls and traversal/overlong names.
- Host selected-volume operations verify exact 40-byte create/replace and
  cold remount readback; actual native PID1 and PID3 target builds fit the
  fixed 128-page service limits on both tested Rust compilers.
- The live QEMU acceptance is configured for three separate cold boots at
  each of 640×480 and 1280×800 with exact original/copy bytes, cancelled
  preview, duplicate-create rejection and unchanged read-only media.
  Preserve one explicit physical Enter transaction, one mutation, failure
  recovery and existing access rights. The live checks and prior short
  Notes regression must pass before qualifying the longer mode.

This addresses the known normal-user document capacity limitation in
[competitive desktop priorities](../../desktop/COMPETITIVE_DESKTOP.md)
without pretending that general document editing or app compatibility
has already shipped.

The candidate read reply now uses a distinct canonical D2 64-byte envelope.
It can represent a complete supported body, an actual empty file, an
authorized over-capacity result, unsupported content, or unavailable/error.
It never converts a failed read to an empty draft, and never exposes a
partial editable prefix. The old Notes D reply parser cannot interpret
a 64-byte D2 packet as its 20-byte text. Read classification stays pure;
the existing authorized PID1 broker provides the source bytes.

The isolated document layout now resolves the entire validated body into
20-cell rows with distinct soft-wrap, literal-newline and end-of-document
boundaries. It maps every byte insertion position to a row/column,
including a trailing empty line and the exact soft-wrap boundary, and
selects a two-row page without dropping bytes. Host tests reconstruct the
exact body for every single-newline placement and every cursor offset up
to the 40-byte limit, plus the all-newline case. This is a display/caret
model was initially tested in isolation before its native editor integration.

The bounded draft now supplies insertion and deletion at an exact byte
cursor, literal newline editing, row navigation preserving the preferred
column, single-step undo/redo and restore-opened behavior. The save body
is a pure validated value; editing, cursor motion and undo cannot send a
storage request. Invalid input, empty-save rejection and capacity handling
are covered by host tests. The isolated library also builds for x86_64-unknown-none; the shared
source is now linked into the existing Terminal, not a new compositor.

One actual selected-volume host test now verifies a complete forty-byte
create, exact read, overwrite, and cold mount/readback, including literal
LF and trailing spaces. It uses the existing COW disk and PID1/PID2
credentials: PID2 cannot create, a duplicate create is refused, and a
foreign live reader prevents replacement until closed. The legacy handle
table rejects PID3 binding outright; this test does not claim live
Terminal-to-Init IPC admission or any changed permissions. No production
kernel operation has been modified.

### Independent native link probe

The optional `target-link` binary exercises the same draft, request,
reply, undo/redo and row-layout roundtrip in a host process and a
freestanding link. The host path was executed and passed. The unchanged
native ELF checker accepted both Rust 1.101 and 1.96 linked executables:
3 image pages + 16 stack pages = 19/128, zero unresolved imports. Build
with the existing `userland/demo/linker.ld`, static relocation, no PIE
and 4 KiB maximum link page size as in the tiny-skia probe. This is a
standalone footprint, not the incremental size inside PID3. The later
Terminal-only LTO reclaimed space and the integrated native service now
fits in 122–123 pages including the existing stack. The standalone
probe does not itself prove that result. Neither
binary was booted, assigned a PID, or granted filesystem/input/display
capabilities. The target's sole syscall is the existing process exit ABI.

The candidate codec, row layout and draft now have one shared source
under `userland/rust/src/ui/notes/long_document`; the standalone harness
imports those exact files. The original isolated implementation was moved without duplicating it. A distinct
canonical S2 mutation receipt echoes the complete N2 create/replace
operation and its outcome. It rejects legacy or read replies, wrong
lengths, invalid outcome bytes, noncanonical padding and malformed
requests. A caller can check exact filename, operation and every byte
before treating an authenticated acknowledgement as a save result.

The local save controller now stages an immutable whole-document preview,
then permits one request only for explicit Enter. An exact failure
retains the draft for intentional retry. A stale, malformed or missing
acknowledgement is **uncertain**, never an automatic retry or discarded
draft; a separate Enter may request exact readback, and only matching
authorized complete bytes clear that uncertainty. This is a pure UI
state model, not an actual broker or a new persistence guarantee.

The native PID1 broker now recognizes canonical N2 only inside the existing
authenticated, single-request physical-Enter exchange. It uses the same
shared-name validator, selected-volume read/create/replace syscalls and
Files-refresh publication helper as existing Notes. A valid read produces
the complete classified D2 reply; a mutation returns exact S2 only after
the existing operation succeeds or rejects it. No new kernel syscall,
write grant or fallback mutation is introduced. The on-screen longer editor was subsequently connected to PID3. The broker hook alone was not a delivered user workflow, and live guest qualification remains pending.

The longer editor has a native four-field page model with two exact
visible text lanes, active-row indicator, bounded caret controls,
literal LF via Down, backspace, Up edit tools, undo/redo and paged
read-only Save preview. Enter prepares the preview; another physical
Enter commits; Tab cancels. A dirty draft requires an explicit discard.
Receipt and uncertain states have distinct titles and local recovery
actions. The host tests exercise these exact fields and input routes;
PID3 integration was subsequently added; real guest evidence is still required.

### Next atomic document-size boundary (N3 staging candidate)

The actual kernel path-operation copy-in limit is 256 bytes and the
selected VFS already performs a single atomic create/replace at that
limit; its copy-out limit is 72 bytes. The existing IPC payload is still
64 bytes. A candidate N3 protocol uses one canonical Begin (same shared
leaf and explicit create/replace, 1–256 bytes), at most six 48-byte
contiguous data packets, and one exact matching final marker. A transient
RAM-only receiver validates every offset, expected chunk size, padding,
identifier and supported byte before exposing a complete body exactly
once. Incorrect, duplicate, missing, out-of-order or abandoned fragments
poison and clear the stage. Nothing in this stage can dispatch storage.
The transaction identifier is a local correlation field, not a security
credential or a claim of cross-session replay protection. Neither N2 nor
legacy F parses N3.

All 1–256-byte lengths and LF/whitespace were exercised in host tests.
The isolated protocol was subsequently integrated into the native broker.
The remaining qualification is a live same-Enter exchange, held-lease
complete read/receipt, single atomic selected-volume mutation and cold
readback. Never implement larger documents as partially persisted writes.

Actual kernel host proof: the selected-path 256-byte create and replace each
consume exactly one write operation; PID2 write and a 257-byte write reject
before device I/O, duplicate create refuses, and a held foreign reader
blocks overwrite until closed. A bounded handle reads exact 72/72/72/40
bytes plus EOF with no partial-prefix claim; stale closed token rejects
before I/O. A new process after healthy remount reads the entire replacement
including LF and trailing spaces, without touching media. This is a host
test using the existing kernel COW path and credentials, not a live N3
broker integration. The actual userland copy-out limit remains 72 bytes.

A separate RAM snapshot collector now requires explicit EOF, checks one
extra byte at the 256-byte capacity boundary, rejects impossible counts
and missing/failed close, and never exposes an editable prefix for
unsupported or oversized content. All supported lengths 0–256 and
boundary/failure cases passed host and both no_std target builds.

The N3 candidate's S3 mutation receipt reuses the same canonical packet
layout under a distinct reply-only magic. It echoes the exact create or
replace header (name, length and local correlation ID), every document
byte, and an explicit success/failure indicator. Both outcomes require
the entire matching ordered stream. A stale, corrupted, missing,
mismatched or extra packet yields uncertainty, not a claimed write
result. No digest or truncated prefix is treated as exact text.

A candidate Q3 read request and D3 complete reply stream bind the same
validated name and correlation ID. Text snapshots reuse the exact
contiguous assembly validator; Empty, TooLong, Unsupported and
Unavailable have no body and still require a matching final marker.
Incomplete, stale, reordered or malformed reply streams become
Unavailable rather than an editable prefix. The previously pure protocol is now wired to the native read-only
descriptor route; the current 40-byte acceptance journey is retained.

The 256-byte candidate reuses the same native two-row wrapping and caret
implementation, not a second editor layout. Row endpoints now use u16
so byte 256 and the 257th row of an all-newline document are representable.
The 40-byte native editor still has the original independent 41-row
capacity. All candidate lengths, reconstructable exact row bytes, every
caret boundary, trailing empty row and the two-row page mapping are
host-tested; a larger native draft and live N3 integration remain pending.

The 256-byte candidate also shares the same bounded draft/cursor/undo/redo
implementation. It has separate storage capacity and returns a validated
exact text body, not a mutation. Tests include insertion and erasure at
byte 256, the final hard-break row, unchanged-state restoration and
over-capacity rejection. Existing native Notes still uses the 40-byte
type; no separate duplicate editor or unqualified larger mode is enabled.

The candidate fragmented mutation now borrows the existing authenticated-key
`Exchange` for its entire collection. Only its first Begin consumes the single
request admission; subsequent frames are staged in RAM, not new requests.
Malformed, incomplete, cancelled or replayed transactions cannot hand off a
document. The candidate does not yet receive native IPC or issue storage calls.

Stop-and-wait acknowledgements bind each complete packet family, transaction
identity, ordinal and kind. They are flow-control only; they never prove a
mutation. No packet is sent merely because another packet was queued.

### Current integrated 256-byte route (guest evidence pending)

* Up at a validated Notes name or Files confirmation opens the larger mode.
  Existing Enter/Down routes and the N2 40-byte protocol are preserved via
  a lossless adapter to the single native multiline editor.
* N3 uses the same authenticated physical Enter Exchange. Begin reserves
  the one request; the broker acknowledges each exact fragment with A3
  before accepting the next. Complete canonical Commit permits exactly
  one existing create/replace syscall, no fallback or partial write.
* Q3 read acquires only a read-only handle to the shared leaf. D3 reports
  a complete snapshot only after genuine EOF and successful close; S3
  echoes the full mutation. Both use bounded stop-and-wait ACKs. PID3
  assigns fresh nonwrapping wire IDs for every request within its process.
* A3 proves transport progress only; it cannot acknowledge durable save.
  A fully matching S3 outcome, or separate exact readback, is required.
* The separate QEMU journey maintains the older three 40-byte cold boots
  and adds two 256-byte cold boots on a different disposable image at
  both viewport sizes. The independent fixture verifier checks full raw
  bytes, namespace, guard, per-artifact digests and identical read-only
  media. Actual guest results remain pending; the synthetic verifier
  fixtures and linked ELFs are not screenshots or guest acceptance.
* No new kernel syscall, shared path root, privilege, Files write grant,
  Slint default change or physical-device qualification is introduced.


### Private range selection and read-only Find

The 256-byte editor's Tools page now provides S selection, P paste and
F Find. Range endpoints are zero-based byte offsets (end-exclusive).
Keyboard and pointer controls move only the local selection; C copies,
X cuts as one undoable draft edit, and P pastes only if the complete result
fits. Clipboard bytes have editor-session scope; they never become a
filesystem request or another app's data. Selected cells have a dark
blue background and retain their exact white document glyphs, including
a separate blank cell for a selected literal newline (not a soft wrap).
The same validated PID3 private canvas publishes this local highlight.

Find uses the existing exact ASCII predicate shared with the short
Workbench, with case/whole-word review, ordered literal byte offsets, and
explicit Enter to select a match. It never reads a file or changes the
draft. Cancel removes selection pixels and does not change the saved file.
The separate cold boot QEMU journey now checks local cut/paste restoration,
exact highlight colors, Find selection and no pre-save/read-only mutations;
these are configured acceptance tests, not claimed guest runs.
