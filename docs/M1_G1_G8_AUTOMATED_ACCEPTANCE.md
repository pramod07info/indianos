# M1 G1–G8 automated acceptance policy

This is the active milestone-acceptance procedure for issue #616 positions
6–13. It extends PR #827's test-based G1 rule to G2–G8. It changes the
decision method, not the behavior required for each gate. Older packets,
checklists and registry notes are historical where they prescribe a separate
gate reviewer, recording session, manual checkbox or sign-off. The five
foundation gates, GitHub branch protection and required pull-request checks
are unchanged. The G6 scoped exception below does not remove either deferred
requirement from full qualification. No physical disk is written
for this test-based policy.

## Decision and reporting

The [read-only GitHub Actions evidence report](https://github.com/pramod07info/indianos/actions/workflows/agent-independent-reviewer.yml)
checks trusted exact-main evidence, including required job and step results
and the same-job retained QEMU artifact. Missing, failed, skipped, stale
or expired mandatory evidence cannot establish a new pass. Pull-request
results are candidate evidence only. G2–G5 and G7 additionally require their
named gate-specific receipt checks; the existing QEMU assertions still run. A failure in an added gate receipt or the standalone G3 repeat prevents the affected gate from counting. G7 also requires G2–G5 receipts and M2 non-regression at the same revision. The existing shared regressions remain mandatory.
The report must be read for individual outcomes: a successful evaluation
job alone is not a gate pass.

A verified milestone is attributed to its accepted SHA and evidence links.
A later main revision lacking its own complete verification is unverified
at that revision; it does not erase the earlier result. Passing at an earlier
revision is not proof that a new revision works. No separate reviewer or
manually set acceptance checkbox is required.

## Gate evidence and blockers

| Gate | Use existing checks | Additional proof needed for acceptance |
| --- | --- | --- |
| G1 | Normal Terminal input, authenticated durable writes, selected-volume reboot and graphical readback; shared regression matrix | Existing exact-main rule from PR #827. |
| G2 | MBR parser/mount tests, mirrored GPT negative cases, selected-volume bounds and unchanged media, ATA write failure, cold remount | Require the separately named G2 receipt step, green shared checks and retained QEMU evidence. Native MBR desktop boot and physical hardware are not extra G2 conditions. |
| G3 | Production four-service desktop, per-role negatives, missing/invalid media, live restart, bounded retirement and shutdown exhaustion | Require two independent unready-compositor boots with the unchanged deadlines, plus the named G3 receipt step. A failure in either boot prevents G3 acceptance, and existing diagnostics are retained. The second boot is a separate CI assessment, not a retry-to-green. This qualifies the case but does not assert a root cause for the historical timing failure. |
| G4 | Existing full-frame QEMU and PID4-only recovery in PR #816 | Require the G4 retained-evidence step and exact-revision M2 non-regression on top of the common workflows. The same QEMU job must retain four distinct process roots, PID1/PID4 authority-denial receipts, guarded app surfaces, complete frames, fresh client-preserving recovery and all three strict fallback cases. |
| G5 | Existing PS/2 keyboard, pointer, focus/capture and physical-input desktop oracles | Require the separate G5 live PS/2 verification step: normal keyboard/mouse IRQ ingress, physical focus and capture, recovery from an emulated i8042 AUX overflow and keyboard overrun, quarantine of stale input, and fresh visible Files and Terminal effects. UART injection and host tests alone cannot count. No physical machine is required for this gate. |
| G6 | Selected-volume one-writer durable COW, live ACLs, file locks and storage-fault oracles | For scoped M1 acceptance, require all six named G6 verifiers, existing exact-main checks, G2–G5/G7, M2 and the same-job artifact. Physical loss and independent live writers remain unverified follow-ups. |
| G7 | Existing native descriptor and read-lease tests plus process-specific denials | Require the named G7 native-file receipt: PID1 directly creates, edits, fsyncs and renames; independent PID2 directly reads exact bytes and is denied write, create, rename and private-file access. A second cold QEMU boot of the same selected GPT image proves exact readback and absence of the old path. Broker-only or host-only paths cannot count. PID2 remains read-only; this does not qualify multiple writers or SMP. |
| G8 | Existing emulator driver, shutdown, recovery and negative security coverage | Block until exact-revision selected physical device and firmware qualification, safe shutdown/restart and remaining negative test exits are demonstrated. Emulator drivers do not prove physical devices. |

The separate **G6 partial ATA flush-failure** diagnostic uses the production
guest and a disposable GPT image. It injects a reported controller flush error
after the first data-sector write and after the inactive metadata-head write,
respectively. It requires the native flush failure, a refused durable reply,
the expected changed sectors, and exact readback after a new boot. These are
sector-cache flush faults, not evidence of physical cache loss or every
filesystem-level barrier. The selected-volume host test also exercises
overlapping write snapshots under the single authorized writer: a stale
request cannot publish a second generation, and a fresh retry can commit
without losing the first update. This is not independent live multi-writer
or SMP qualification.

The **G6 partial publication-order failure** test also refuses either the
flush after the fourth data-sector write or the following metadata write
itself. It places canaries only in unreferenced data banks of the disposable
fixture, so even the three zero-padding writes must be observed on media.
It requires a phase-specific native ATA error, both old heads unchanged,
no durable acknowledgement, and exact cold readback of the old file with
no writes during recovery. This is an I/O error model, not an in-sector torn
write or physical cache-loss qualification.

The **G6 partial torn-sector recovery** diagnostic keeps the standard
guest ATA controller and uses a private NBD backing device for a disposable
image. It persists a prefix of one actual 512-byte guest write before
returning EIO. The resulting sector must be an exact mixture of old and full
write bytes and differ from both controls. A tear in a replacement data bank
leaves the old file visible in a fresh desktop boot. A checksum-invalid
inactive metadata head instead requires read-only recovery without desktop
startup, writes, or implicit repair; the surviving checkpoint and its data
checksum independently identify the exact old bytes on disk. This is an
emulated device fault, not a real power interruption or physical cache
qualification.

Selected-volume positioned writes use the existing strict COW publication
routine. It explicitly flushes the staged data, rereads the complete bank
before publishing a new head, and flushes and revalidates the published
checkpoint before acknowledging the write. The unselected write contract
is unchanged. The **G6 partial silent storage-fault** test drives the native
ATA path with a disposable backend that acknowledges a lost data or head
write, serves a stale head after a complete write, or loses staged data
while reporting the data flush successful. It checks failed acknowledgement,
retirement, exact recovery and untouched sectors. This fault model does not
qualify every storage operation or real controller cache loss.

The separate **G6 partial live scoped writer and reader lease** test uses an
opt-in four-service image and real native ring-3 syscalls. PID1 opens two
overlapping write handles. An independently authenticated PID2 read lease
temporarily blocks mutation and preserves the original bytes; PID2 cannot
open a writable handle. After lease release, the two arbitration orders
prove that a stale handle cannot publish or overwrite the winning bytes.
A newly opened handle commits and syncs the second update. Both actors
verify exact final data on a new QEMU boot of the same selected disk, and
the cold verification must leave the image byte-for-byte unchanged. This
extends the scoped test from host to live QEMU without granting additional
writer privileges. It does not prove independent multi-writer/SMP
operation or physical cache loss; neither is established by scoped acceptance.

The host COW regression also covers two independently authorized VFS
credentials on ordered snapshots of one in-memory block device. In either
write order, a stale overlapping write changes no sectors; a newly mounted snapshot
can replay that write and retain both successful changes. After rename
and remount, the test checks exact content, the non-root owner and group,
named-user and group reads, and explicit denial without media writes.
This is serialized credential-bearing VFS coverage, not a second native
writer in the production desktop, which still grants writes only to PID1.

The same opt-in image verifies **G6 partial live per-user ACL persistence**.
PID2 first proves the mode-only outcomes, then a named read grant and an
explicit denial reverse them without granting any write authority. PID1
edits the granted file and renames both files. A cold boot verifies the
same native read decisions, exact payloads and removal of the old paths.
The retained raw disk snapshots also verify owner, mode, ACL and unchanged
media across the cold boot. This is selected-volume QEMU evidence only.
The selected-volume host regression separately retires and rebinds PID2.
The new process generation gets the same name-based allow and deny results
and exact bytes; the old generation and descriptor stay invalid before
storage access. No policy changes or writes are needed after the setup.

For **G6 physical cache-loss qualification**, use only a dedicated test
machine and disposable selected media that the production driver actually
identifies through primary-master ATA PIO, LBA28, and 512-byte logical
sectors. A successful UEFI boot does not establish that the kernel can
access that device. Retain the exact build revision, device and firmware
identity, cache configuration, observed cut boundary and whether a durable
acknowledgement reached the caller. After each cut, verify the exact old or
new valid state, with acknowledged writes retained and the rest of the disk
unchanged. Do not generate a physical acceptance result from emulator logs,
an ordinary restart, or a procedure that has not been run.

### G6 scoped M1 acceptance decision (29 Nov 2026)

G6 may count as **accepted with deferrals** only on merged main when the
existing prerequisites and all six dedicated verifier steps pass in the same
exact-revision normal-desktop QEMU evidence job: ATA flush failures, live
writer/read lease, live ACL cold persistence, publication ordering, torn
sectors, and silent write loss/stale reads. Required common evidence, G2–G5,
G7 and M2 must pass on that revision; PR-head evidence is a candidate only.

This decision qualifies the shipped one-writer scope. It does not qualify
[physical power-loss recovery](https://github.com/pramod07info/indianos/issues/851)
or [independent live desktop writers](https://github.com/pramod07info/indianos/issues/853).
Keep both follow-ups open. Report **12/13 (92.31%) scoped** and
**11/13 (84.62%) fully qualified** when this scoped revision passes. Do not
describe it as full G6 acceptance or as release hardware qualification.
G8 remains blocked until its own evidence is present; this decision does
not change its scope or the [parent tracker](https://github.com/pramod07info/indianos/issues/616).

### Additional G6 software evidence: two independent desktop writers

The earlier scoped decision and its six mandatory verifiers are unchanged.
For the independent-writer follow-up, verify the named G6 independent live
writer collect/verify steps and their same-job exact-revision artifact on
merged main. The bounded QEMU fixture uses the production storage service,
normal PID1/PID3 identities and the same narrow Terminal editor as the
unflagged desktop. The fixture coordinates both conflict orders via
userspace and does not add kernel write permissions. Require stale ticket
denial, fresh retry, denial of unstaged paths, unchanged PID2 read authority,
and exact durable cold readback. The Terminal can edit only an existing
file with an explicit named grant under `/shared/terminal/`. This demonstrates
two independently authorized processes through the serialized single-CPU
service, not simultaneous SMP writes or physical power-loss recovery.
It cannot by itself change the M1 gate count.

Prior verified baseline under PR #827: G1 accepted at
`42dc173421fd5e1d2ab0fbd1c2f3b0f77c262d44` (6/13, 46.15%),
[normal desktop QEMU](https://github.com/pramod07info/indianos/actions/runs/46151671023/job/140999439531).
Either G2 or G3 adds 1 gate (7/13, 53.85%); both add 2 (8/13, 61.54%)
only after the active policy is merged and required evidence passes.

Verified before enabling G4: G1–G3 accepted at
`87b9e9b1b594c7c5162b3d9e7d599546098aef77` (8/13, 61.54%).
A new verified G4 acceptance makes M1 9/13 (69.23%).

Verified G5 acceptance with G1–G4 retained makes M1 10/13 (76.92%).

A verified G7 pass with preceding receipts makes M1 11/13 (84.62%); a PR run alone does not count.
