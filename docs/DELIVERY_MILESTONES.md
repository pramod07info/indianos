# IndianOS master milestones — M1 through M5

**Status:** Authoritative outcome-based IndianOS delivery roadmap.
**Last reconciled with repository:** 2026-10-25.

This is the persistent milestone structure requested for all further
development. Milestone completion means user-visible behavior verified by
QEMU and physical hardware as specified, not merely code merged or host
unit tests passing. Each milestone can have multiple **one-commit batches**;
never confuse a single commit with completing a multi-year milestone.

## M1-only development priority override — 2026-10-29

**Active directive: [M1 completion-first gate tracker #616](https://github.com/pramod07info/indianos/issues/616).** Prioritize closure of the remaining **8 unchecked high-level M1 acceptance gates** and the full [99-task M1 phase scope](M1_PHASE_SCOPE.md) before scheduling any new unrelated Developer Workstation, M2, AI, compatibility, theme or marketing feature batches. This is a **development prioritization change**, not a claim that feature requests have been removed or existing code is broken. Finish/review an existing in-flight PR on its actual merits; no feature batch counts as a verified M1 exit.

**Dependency-based execution:** (1) authenticated Terminal + block-backed VFS, defensive MBR/GPT partition mounts and power-loss-safe remount/reboot; (2) normal boot to PID1, truly independent ring-3 compositor and physical/simulated keyboard+mouse event handling; (3) independent process file syscalls, security/isolation, driver and recovery verification. These are overlapping engineering tracks, but only run parallel workers actually available.

**Integration policy:** substantial production code + regression tests + real QEMU acceptance per batch; one consolidated commit and PR; run impacted M1, kernel boot, security and M2 non-regression checks on exact SHA; merge only after required CI passes, then verify merged main. Never turn a checkbox green based on mock behavior, host-only unit tests, PR title, line count or agent count. The five accepted foundation gates are the **5/13 (38.46%)** baseline. Add each verified gate under the [G1–G8 automated acceptance policy](M1_G1_G8_AUTOMATED_ACCEPTANCE.md). A candidate or an unverified later SHA does not change an existing verified milestone.

**G1/G2 evidence reconciliation (22 Nov 2026):** Both production implementations and their exact-source/merged-main automated acceptance now have positive verification at [PR #790](https://github.com/pramod07info/indianos/pull/790) and [merged-main QEMU run 44984574278](https://github.com/pramod07info/indianos/actions/runs/44984574278), using merge SHA `f928b87aeffcefbc5772f054aa14a5fbda0c8436`. All three combined-reliability jobs passed (including normal four-service desktop/QEMU and two cold persistent-disk boots). [Kernel boot](https://github.com/pramod07info/indianos/actions/runs/44984574248), [security S0](https://github.com/pramod07info/indianos/actions/runs/44984574259), and [M1 Files/durable-VFS](https://github.com/pramod07info/indianos/actions/runs/44984574330) passed on that **same merged SHA**. [Detailed G1/G2 receipts and review blockers](M1_GATES_6_7_ACCEPTANCE.md). These are historical test receipts, not acceptance at a later revision. G1 and G2 now follow the automated acceptance rule below. This is **verification/reconciliation work**, not a claim of new kernel functionality.

**First production slice:** harden GPT duplicate unique partition GUID rejection in `rust/kernel_core/src/m1_partition.rs`, with a fully checksummed nonoverlapping-partition regression. This does not by itself close the M1 partition gate; genuine QEMU partition selection, remount and corruption/failed-write acceptance are still required.

## M1 — Bootable, usable IndianOS desktop (current)

**Full requirements ledger for M1:** [M1 all required phases and 99 task gates](M1_PHASE_SCOPE.md). No single existing change-set fulfills every phase; this ledger is the explicit completion contract.

Dependency tracks: Boot/kernel, user/kernel isolation, process scheduler,
persistent VFS, essential drivers, service manager, userspace compositor,
Files and Terminal, and integration/QA.

- [x] Independent Rust-first kernel entry and QEMU/UEFI boot foundation.
- [x] QEMU-tested ring-3 process, syscall and IPC foundation.
- [x] QEMU-tested limited automatic three-process graphical session
      (R031.1), currently opt-in.
- [x] QEMU-tested bounded hierarchical durable VFS and GUI Files reading
      persistent data on a disposable ATA test disk (R031.9).
- [x] Batch 7 real RAM-only command interpreter and file store (R041).
- **G1 (position 6), automated:** Authenticated ring-3 Terminal commands use
  durable block-backed HierVfs. Exact-main CI must prove actual keyboard input,
  permission and stale-success controls, GUI updates and two cold boots with
  exact remount readback. The [G1 report](https://github.com/pramod07info/indianos/actions/workflows/agent-independent-reviewer.yml)
  is the status, not a manual checkbox. PASS on the accepted main revision
  raises the foundation count to **6/13 (46.15%)**; no gate-level reviewer or
  separate manual sign-off is needed.
- **G2 (position 7), automated:** Defensive MBR/GPT validation, bounded
  partition selection, unchanged-media recovery, and durable remount. See
  the [G2 automated evidence contract](M1_G1_G8_AUTOMATED_ACCEPTANCE.md).
- **G3 (position 8), automated:** Normal isolated PID1, Files, Terminal and
  user compositor, bounded recovery, and the repeated strict unready-service
  check. See the [G3 automated evidence contract](M1_G1_G8_AUTOMATED_ACCEPTANCE.md).
- **G4 (position 9), automated:** Distinct ring-3 PID4 compositor and PID1
  input broker, guarded app surfaces and client-preserving lifecycle. Count
  only after the [dedicated G4 evidence](M1_G4_FULL_FRAME_QEMU_ACCEPTANCE.md)
  and exact-revision non-regressions pass on main.
- [ ] Implement keyboard, pointer and graphical Terminal/Files actions from
      physical/simulated devices, not serial control.
- **G6 (position 11), scoped automated acceptance:** Selected-volume persistent
  VFS under the one-writer desktop policy. Count only as accepted with
  deferrals after the [G6 exact-main evidence](M1_G1_G8_AUTOMATED_ACCEPTANCE.md)
  passes. Independent live writers (#853) and physical power-loss recovery
  (#851) remain open and do not count as fully qualified.
- [ ] Independent processes can create/read/edit files through live syscall
      ABI; filesystem data survives real emulator reboot.
- [ ] Essential QEMU and selected real-hardware driver support,
      safe shutdown/restart, crash recovery and negative security tests.

**M1 exit:** Fresh normal boot launches actual graphical ring-3 desktop,
user physically interacts with Files/Terminal; a file is created, edited and
read back after reboot; process isolation, screenshot/keyboard/mouse,
filesystem corruption and recovery acceptance all pass at exact commit SHA.

Latest bounded implementation evidence: [normal startup and ownership
integration](M1_MAJOR_INTEGRATION.md), [native Desktop boot selection](M1_NATIVE_DESKTOP_BOOT.md),
[lifecycle verification](DESKTOP_LIFECYCLE_BOUNDARY.md) and
[guarded command surfaces](M1_GUARDED_COMMAND_SURFACES.md). Checklist positions
8–13 (G3–G8 in issue #616) remain **IN PROGRESS**; see their consolidated
[implementation and acceptance mapping](M1_GATES_8_10_ACCEPTANCE.md). The normal four-service
desktop now has trusted build selection, kernel-verified readiness and durable
shutdown, plus two private command payloads with guard mappings preserved on
restart. The independent ring-3 compositor owns window policy; privileged
clipping/rasterization and input hardware access remain kernel primitives.
Physical-input delivery preserves mouse button edges, quarantines keyboard
device overruns and invalidates suspended Terminal commands on transport loss.
Raw input is restricted to the ready broker and withdrawn on shutdown arming.
The next integration adds real retained app pixel planes and authenticated
range locks with filesystem ABI discovery; see
[implementation and limits](M1_PIXEL_PLANES_AND_RANGE_LOCKS.md). These remain
kernel-private planes and bounded nonblocking locks, not full app-mapped
graphics, general blocking locks or physical hardware qualification.
Checkpoint publication verifies referenced payloads across metadata writes and
durability barriers. Cross-process Terminal requests are bound to submitted
commands; ATA geometry admission validates declared IDENTIFY checksums.
This batch adds source and positive/negative acceptance tests without local
execution, as requested. Exact-head GitHub Actions, actual QEMU evidence and
review are still required; no additional high-level M1 gate is accepted here.

## G5–G7 follow-up qualification — 24 Nov 2026

PR #798 is merged. At main SHA
`06bed767889a8fe05aa31c9f7ee468710d027049`, [combined reliability
45335772189](https://github.com/pramod07info/indianos/actions/runs/45335772189)
passed all three jobs, including the normal desktop matrix with native
Files-held read leases, interruption before acknowledgment, namespace cuts
and cold reboots. [Security S0
45335772074](https://github.com/pramod07info/indianos/actions/runs/45335772074)
passed at the same SHA. These are receipts for the merged baseline, not
qualification of later changes. The final source also normalizes CPU-generated
RF on user-mode input-IRQ returns while preserving supervisor frames and
strict syscall frame validation.

The next slice extends existing descriptor operations rather than introducing
a second filesystem: native positioned I/O, generation-verified unrelated
reader preservation for bounded descriptor writers, and compiled-production
IRQ-return regression coverage. Its [positioned-I/O guest acceptance
contract](M1_POSITIONED_IO_QEMU_ACCEPTANCE.md) requires actual keyboard
commands, original reader-token/cursor continuity, denied protected-file writes
and cold readback. Fresh exact-head cloud CI and review are required before
accepting this slice. G5/G6/G7 remain **IN PROGRESS**; broader concurrency,
physical-device qualification and full phase-scope acceptance remain separate
obligations. No completion percentage or accepted-gate count changes here.

## G4 full-frame candidate — 26 Nov 2026

PR #816 implements complete ring-3 scene assembly, bounded complete-frame
presentation and one client-preserving PID4 replacement. The
[G4 audit and dependency map](M1_G4_FULL_FRAME_AUDIT.md) covers all twelve P9
rows and separates this implementation from full-ledger and physical-device
requirements. Scoped candidate references are proposed in the registry; no
formal acceptance status or checkbox changes. Verified M1 acceptance remains
at the snapshot baseline until the gate-specific exact-head and merged-main evidence
process records the decision. See [integration evidence](M1_INTEGRATION_AUDIT.md)
for actual results and outstanding failures.

## Kernel development measurement — 26 Nov 2026

Use the [kernel source/evidence audit](KERNEL_DEVELOPMENT_AUDIT.md) for current
pending implementation and qualification tasks. It covers the existing 65
kernel-focused P1–P6 rows: 30 bounded guest-evidenced paths, 20 partial paths,
13 unverified live integrations and two hardware-evidence rows. The resulting
30/65 (46.15%) is **bounded emulator evidence coverage**, not total kernel
completion or an effort-weighted estimate. All rows retain work or release
qualification. The earlier approximately 40% kernel estimate was subjective;
this audit supplies evidence classifications rather than a replacement claim
of a measured total code percentage. Original formal statuses and the broader
99-task scope remain unchanged. Owner G4 approval is recorded separately from
canonical acceptance reconciliation and any independent GitHub review.

## M2 — Developer Alpha

**Current M2 integrated workstream:** [M2 developer-alpha engineering
acceptance](M2_DEVELOPER_ALPHA.md). One feature commit for this workstream;
production M2 exit requirements stay open until fully verified.


- [ ] Reliable network sockets, DNS, DHCP, TCP/IP and TLS on supported NICs.
- [ ] Native app ABI, SDK, developer toolchain, examples and debugging.
- [ ] Signed package installer/updater and persistent on-device package DB.
- [ ] Application lifecycle and per-app sandbox with working app-store UI.
- [ ] Test third-party native application builds and safe updates.

**M2 exit:** Networked, supported native apps built by outsiders can be
installed, run, updated and removed without privileged developer workarounds.

## Cross-cutting Security Milestone S0–S4 (mandatory release gate)

**Security scope and actionable task register:** [GitHub Issue #136](https://github.com/pramod07info/indianos/issues/136). No OS can honestly promise "100% hacker/virus free"; only claim concrete defenses verified by reproducible tests, real hardware when relevant, and independent review.

- [ ] **S0 first slice:** protect `FileHandles` writes to OS/boot/recovery/keys/snapshots paths and apply a finite per-service write budget; adversarial tests and a dedicated always-running security CI workflow. This is a restricted syscall entrypoint, not global VFS policy.
- [ ] **S1:** proper user/app filesystem capabilities bound to scheduler PID+generation, and enforce on all create/write/unlink/rename/overwrite/mmap/storage entrypoints (not just handles); W^X, sandboxing, isolation and audit events.
- [ ] **S2:** protected authenticated snapshots, immutable retention, backup/restore tested after simulated ransomware and device failure, with monitoring that minimizes false positives.
- [ ] **S3:** independently rooted secure boot, TPM anti-rollback on actual hardware, signed packages/drivers and supply-chain verification, parser fuzzing, cryptographic agility and hardening of network/USB/storage attack surfaces.
- [ ] **S4:** independently reviewed threat model, security audit/penetration testing, physical-machine qualification, release/patch and vulnerability-response process.
- [ ] GitHub branch protection must explicitly require successful security CI and review. Adding a workflow file does **not** automatically enforce merge protection. Never mark S0–S4 finished merely from successful functional tests.

**Release principle:** security claims are revision- and threat-specific; successful QEMU unit tests are not evidence of universal malware resistance.

## M3 — Secure Hardware Beta

- [ ] Qualified UEFI PC/laptop model matrix with storage, display, input,
      audio, wired and prioritized wireless connectivity.
- [ ] Safe signed OS installation onto user-selected physical storage with
      explicit destructive action consent and recovery media.
- [ ] Secure auth, storage encryption, isolation, exploit mitigations,
      trusted/signed updates, A/B rollback and reliable backups.
- [ ] Security audits, kernel/driver fuzzing, long duration stress tests,
      boot/crash telemetry under user privacy controls.
- [ ] Performance and battery/thermal qualification on physical machines.

**M3 exit:** Supported physical devices reliably install, boot, work
offline/online, update/recover, and pass independent security review.

## M4 — Advanced Application Compatibility and AI

- [ ] Linux ELF/POSIX runtime and verified real Linux apps.
- [ ] Windows PE/Win32 compatibility or legally licensed VM/remote routes;
      app-by-app compatibility matrix.
- [ ] Android hosted runtime and tested APK graphics/input/permission model.
- [ ] macOS native port, web or authorized remote Mac routes, not promises
      of arbitrary macOS binaries on non-Apple hardware.
- [ ] User-approved offline-capable local AI assistant, app discovery,
      signed package installation, diagnostics and safe tools.
- [ ] Prompt injection, data privacy, model quality and resource-limit tests.

**M4 exit:** Selected external application samples and real AI tasks pass
repeatable quality/security tests. No universal compatibility claim.

## M5 — Stable Public Release and Expansion

- [ ] Independent QA and threat-model coverage across all supported areas.
- [ ] Reproducible, signed boot/install/update and tested rollback releases.
- [ ] Quality standards for localization, Hindi/English fonts, accessibility,
      support and crash diagnostics.
- [ ] Documentation, API versioning, open-source license compliance,
      publishing and long-term support/patch process.
- [ ] Gradually expand hardware/ARM64/app-support matrix with evidence.
- [ ] Optional CPU/GPU-based quantum simulators and post-quantum libraries
      after core release requirements are stable; real quantum hardware
      remains a separate capability.

**M5 exit:** A maintainable, signed, supportable public OS release passes
the published hardware, accessibility, reliability and security criteria.

## Cross-edition delivery track (planned, not yet implemented)

Detailed behavior: [edition profiles & All-in-One specification](EDITION_PROFILES_AND_ALL_IN_ONE.md).
**One kernel, three editions, four installer presets:** Desktop, Developer
Workstation, Server and **All-in-One** (combined bundle). Users may also select
individual combinations. Four presets do **not** create four kernels.

- [ ] **M1 dependency:** stable normal boot/PID1/service supervisor and
      filesystem foundations required for persistent profile configuration.
      Do not delay mandatory M1 safety/boot acceptance for installer polish.
- [ ] **M2 work:** versioned signed profile/package manifests, dependency
      resolver, on-demand lifecycle, safe enable/disable of developer tools and
      optional server services; verify non-destructive transitions.
- [ ] **M3 work:** secure hardware-aware installer with all four presets,
      warnings and confirmation before partition changes, tested rollback and
      resource constraints with real hardware evidence.
- [ ] **M3+/M5 validation:** measure idle RAM, storage, startup and background
      workload interference for each preset; headless Server must operate
      without GUI; All-in-One must not start unneeded services/VMs by default.
- [ ] Never call the full combination lightweight without published tests;
      workloads such as IDEs, Java servers, VMs and databases have additional
      RAM/CPU/storage requirements beyond the installed OS baseline.

All-in-One is a **feature-selection and service-policy** concern; the native
IndianOS kernel remains shared. Existing milestone exit conditions are
unchanged.

## M1 development branch policy

1. Work in a new M1 feature branch from the last verified main SHA.
2. One integrated feature commit **per batch**; a multi-year milestone
   may require many such batches.
3. Require exact-SHA Rust/no_std host tests, kernel QEMU, VFS/durable
   disk regression and code review; never disable checks to force green.
4. After merging, require new main branch build and record exact SHA.
5. All physical disk writes are prohibited in ordinary development boots.
   Explicit isolated scratch media only for emulator tests; real hardware
   qualification is later in M3.
6. Document precisely which subsystem is real/verified, experimental,
   mocked or not yet implemented; do not claim the whole OS is finished.
