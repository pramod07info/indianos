# IndianOS 🇮🇳

**IndianOS** is an experimental, independent desktop operating system for x86-64 PCs, designed for approachable everyday use in India. The goal is a familiar desktop workflow, Indian-language accessibility, and a native kernel—not a Linux distribution or a copy of Microsoft Windows.

> **Current development status (2026-12-27): native Home Canvas runs in QEMU.** The normal desktop boots the existing PID1 Init, PID2 Files, PID3 Terminal/Notes and PID4 userspace compositor, without the earlier privileged R029 demo path. The verified, fully green merged-main snapshot [`6133c98`](https://github.com/pramod07info/indianos/commit/6133c98d1d87d74fe616c2ac6d058df575283892) passed all 12 applicable push workflows, including [ordinary desktop/reliability acceptance](https://github.com/pramod07info/indianos/actions/runs/52128054517) and the [640×480 and 1280×800 Home Canvas journeys](https://github.com/pramod07info/indianos/actions/runs/52128054613). These verify scoped emulator workflows, not a percentage of the entire kernel or a production-ready operating system. Never flash an IndianOS image to a physical disk.

## Real QEMU desktop preview

![IndianOS native Ring 3 desktop, real QEMU at 1280 × 800](development/screenshots/native-main-47704e0/01-Native-desktop.png)

The [versioned capture gallery](development/screenshots/native-main-47704e0/README.md)
shows the real default native desktop, Notes draft shelf and Browse rules,
window switching, accessibility preset review, explicit Notes command review,
search-rule recovery and app aliases on merged commit
[`47704e0`](https://github.com/pramod07info/indianos/commit/47704e039116b30a9c100743590a18c71a970dc6).
The [actual desktop test step passed](https://github.com/pramod07info/indianos/actions/runs/52149199082/job/161255891625);
the overall first-attempt reliability job later reached its four-hour limit
during the G8 mixed-driver collection. These captures therefore prove the
passed desktop journey, not a fully green first attempt or updated M1 gate
count. The folder retains exact-source and pixel-hash provenance.

## What exists today

- **Home Canvas** is the everyday-user desktop: native window focus, keyboard and physical emulated pointer input, light and high-contrast themes, Apps/Search, Settings, read-only shared Files, and Notes editing through the existing narrowly authorized writer. Tests verify explicit save and exact readback from a disposable volume after a separate cold boot.
- **Orbit** is the developer-workstation direction, and **Ops Plane** is the headless server direction. They are separate future product scopes, not finished editions of the Home Canvas alpha.
- The kernel is independent and Rust-first. It does not provide general Windows, Linux or macOS binary compatibility today. **Physical power-loss durability, simultaneous SMP writer qualification and real-machine hardware/firmware qualification are not established by QEMU.**
- The native Rust software compositor is the default. Slint 1.19.1 is an explicitly selected lab/pilot using the existing bounded PID2 or PID4 pathway, not a second compositor or a verified production toolkit. Tiny-skia and WGSL are future evaluated candidates, not active production dependencies. See [graphics architecture](desktop/GRAPHICS_ARCHITECTURE.md) and the [scoped graphics evidence ledger](desktop/GRAPHICS_TASK_LEDGER.md).

The [frozen Home Canvas emulator alpha](desktop/HOME_CANVAS_ALPHA.md) is distinct from subsequent development. The acceptance scope, current implementation and evidence are tracked separately in [M1 automated acceptance](docs/M1_G1_G8_AUTOMATED_ACCEPTANCE.md) and the [desktop user guide](desktop/README.md). A successful build, screenshot, or line count alone never establishes a release gate.

At the fully verified snapshot above, the M1 policy reports **11/13 gates fully qualified (84.62%)**, or **12/13 with G6 scoped deferrals (92.31%)**. All six scoped G6 verifiers and the common checks passed in the [same exact-revision normal-desktop job](https://github.com/pramod07info/indianos/actions/runs/52128054517/job/161188123737). G6 physical power-loss/SMP qualification and G8 full hardware qualification are not waived. These are M1 acceptance figures, not overall kernel or UI completion percentages.

## Technical direction and current boundaries

- **Target:** x86-64, UEFI-first; QEMU is the only supported test platform initially.
- **Kernel:** **Rust-first** `no_std` static library, with Rust-owned boot handoff, framebuffer, GDT/IDT/TSS, timer, main entry, memory management and scheduler selected by default. The active default kernel is Rust with necessary x86-64 assembly for privileged transitions, with no linked C translation units; historical evidence is retained below.
- **Early boot:** use the open-source **Limine bootloader** and its published protocol as a temporary, well-defined handoff layer. The bootloader is *not* the kernel.
- **Graphics:** normal Ring 3 PID4 owns native desktop composition, focus and window lifecycle; PID1 brokers authenticated input and PID2/PID3 have bounded client surfaces. The kernel retains hardware ownership and checked framebuffer operations. The older opt-in R029 privileged path and 64-byte draw-command experiment are historical, not the normal desktop architecture.
- **Drivers:** bring up serial, framebuffer and timer first; then PCI, storage, keyboard and network devices.
- **Compatibility:** long-term native, web, Linux, Windows, Android and authorized remote-Mac routes. There is no general foreign-OS app compatibility today. Signed native SDK samples are a separate limited prototype.
- **Native app packages:** an opt-in developer-host SDK now builds/verifies Ed25519-signed static x86-64 ELF64 packages, stages atomic installs and updates, supports rollback and removal, and boots signature-verified samples in QEMU. The on-device package daemon/store and AI installer remain unimplemented.
- **AI:** planned assistant-driven app discovery with deterministic, policy-gated package services. No AI installer exists yet.
- **Portability:** x86-64 first; ARM64 requires a separate kernel/driver port. We cannot guarantee 100% compatibility or superiority to other operating systems.

## Reproduce the ordinary native desktop in QEMU

On a Linux/WSL2 development machine with the [workflow toolchain and emulator prerequisites](tools/ci/install-qemu-deps.sh), use a fresh disposable volume. The following is the default native desktop test path from the [Home Canvas workflow](.github/workflows/home-canvas-alpha.yml), not an installer. Run it on a pinned source revision to make the result comparable.

```sh
rustup target add x86_64-unknown-none
cargo fetch --locked --manifest-path tools/rust/Cargo.toml
mkdir -p build/home-canvas-demo
cargo run --locked --offline --release --manifest-path tools/rust/Cargo.toml \
  --features desktop-fixture --bin indianos-desktop-fixture -- \
  --output "$PWD/build/home-canvas-demo/volume.raw" \
  --selection-output "$PWD/build/home-canvas-demo/volume.bin"
make desktop-image DESKTOP_BUILD=build/home-canvas-demo-image RUST_CORE=1 \
  DESKTOP_VOLUME_CONFIG="$PWD/build/home-canvas-demo/volume.bin"
# Set OVMF_PATH to your installed OVMF_CODE.fd or OVMF_CODE_4M.fd.
python3 tools/test_home_canvas_alpha_qemu.py \
  --iso build/home-canvas-demo-image/indianos.iso \
  --disk build/home-canvas-demo/volume.raw --ovmf "$OVMF_PATH" \
  --artifact-dir build/home-canvas-demo-evidence \
  --revision "$(git rev-parse HEAD)" --expected-viewport 1280x800
```

The harness launches actual QEMU, verifies physical emulated input, explicit note save and exact cold readback, and leaves evidence beneath `build/`. Never substitute a block device for the disposable raw file. The exact compact viewport and evidence verification commands are in the workflow.

## Read the design

1. [Architecture and boot-to-desktop flow](docs/ARCHITECTURE.md)
2. [Phased development roadmap](docs/ROADMAP.md)
3. [Architecture decision record](docs/ADR-0001-foundation.md)
4. [Boot contract and error handling](docs/BOOT_CONTRACT.md)
5. [Driver bring-up and hardware strategy](docs/DRIVER_STRATEGY.md)
6. [Desktop and India-first UX plan](docs/DESKTOP.md)
7. [Milestone 001: first kernel boot](docs/MILESTONE_001.md)
8. [Milestone 002: exceptions and physical memory](docs/MILESTONE_002_IMPLEMENTATION.md) and [M001 boot guide](docs/BOOT_M001_IMPLEMENTATION.md)
9. [Milestone 003: detached virtual memory](docs/MILESTONE_003_IMPLEMENTATION.md)
10. [Milestone 004: paging preflight, TSS/IST and page faults](docs/MILESTONE_004_IMPLEMENTATION.md)
11. [Milestone 005: ELF64 user program and syscall ABI foundation](docs/MILESTONE_005_IMPLEMENTATION.md)
12. [Cross-platform app compatibility plan](docs/COMPATIBILITY.md)
13. [AI app assistant and secure install architecture](docs/AI_APP_ASSISTANT.md)
14. [ADR: compatibility and AI](docs/ADR-0002-interoperability-ai.md)
15. [Performance and portability targets](docs/PERFORMANCE_GOALS.md)
16. [Milestone 007: QEMU-verified recoverable user faults](docs/MILESTONE_007_USER_FAULTS.md)
17. [Milestone 008: PCB lifecycle and two independent user ELF processes](docs/MILESTONE_008_PROCESSES.md)
18. [Milestone 009: round-robin contexts and timer experiment](docs/MILESTONE_009_SCHEDULER.md)
19. [Rust-first kernel rewrite (tracked migration)](docs/RUST_MIGRATION.md)
20. [R024 xAPIC timer-driven process preemption](docs/R024_APIC_PREEMPTION.md)
21. [R025 complete QEMU capability IPC, filesystem and process syscalls](docs/R025_SECURE_IPC_SYSCALLS.md)
22. [R026 persistent QEMU shell and worker service](docs/R026_INTERACTIVE_SHELL.md)
23. [R027 durable ATA-backed filesystem and five-boot QEMU recovery](docs/R027_DURABLE_FILESYSTEM.md)
24. [R028 verified virtio-net and packet protocol QEMU demo](docs/R028_NETWORK_QEMU.md)
25. [R029 two-window interactive graphical framebuffer in QEMU](docs/R029_GRAPHICAL_DESKTOP.md)
26. [R029 user-space two-window rendering command ABI](docs/R029_RING3_SURFACES.md)
27. [R030 Ed25519-signed native application SDK and QEMU install/update/rollback](docs/R030_SIGNED_NATIVE_PACKAGES.md)
28. [Prioritized pending implementation backlog and acceptance checks](docs/IMPLEMENTATION_BACKLOG.md)

## Directory plan

```text
boot/          Boot protocol adapter and future boot experiments
kernel/        Architecture, memory, interrupts, tasks, syscalls
drivers/       Device discovery and hardware drivers
userland/      Init, core libraries, services and applications
desktop/       User guides, graphics contracts, theme and UI assets
tools/         Emulator, image-building and test utilities
docs/          Decisions, interfaces, roadmap, acceptance criteria
```

The directories contain real implementation and test sources as well as historical experiments and design material. In particular, the native desktop and clients are in `userland/rust/src/ui/`; the `desktop/` directory describes their behavior, assets and graphics integration.

## Offline app compatibility planner (development prototype)

The sample manifest contains fictional applications and planned provider routes. It is **not** a running IndianOS app store, AI model, installer, or binary-compatibility layer. On a development machine with Python 3.10+:

    python3 tools/app_resolution.py --catalog examples/app_catalog.json --device examples/device_profile.json --app "Sample Notes"
    python3 -m unittest discover -s tests -v

All execution paths are informational; no apps are downloaded or installed. The companion design and security model are documented in [AI_APP_ASSISTANT.md](docs/AI_APP_ASSISTANT.md).

## Historical kernel milestones (M001 onward)

The sections below retain the original dated implementation evidence and limitations. They are a development history, not a current status dashboard; use the current links above to understand the normal desktop.

### First kernel implementation (M001)

The code now contains a standalone x86-64 kernel entry, COM1 serial diagnostics, Limine protocol base revision and memory-map validation, an optional bounded tricolour framebuffer display, and safe halt behaviour. **A compiled ELF is not proof of a completed QEMU boot.**

For development on Linux/WSL2, install `clang`, `lld`, `binutils`, `make`, `curl`, `xorriso`, `qemu-system-x86`, `ovmf` and Python 3:

```sh
make toolchain-check     # verify compiler toolchain
make kernel              # compile freestanding ELF (offline)
make image               # fetch SHA256-pinned Limine binary and build ISO
make test-boot           # run UEFI QEMU smoke test against serial milestones
make run                 # interactive UEFI QEMU boot
python3 -m unittest discover -s tests -v
```

The test harness detects ordered serial markers and terminates QEMU after success; the kernel itself halts rather than exiting. Pass `OVMF_CODE=/path/to/OVMF_CODE_4M.fd` if firmware is installed elsewhere. All generated files are beneath `build/`. See [implementation details](docs/BOOT_M001_IMPLEMENTATION.md).

### Kernel foundations (M002)

The x86-64 kernel now has a minimal own GDT and IDT, error-aware assembly exception stubs, and a conservative bitmap allocator for usable physical memory frames. An intentional `UD2` test build exercises exception vector 6. Physical frames are **not** automatically mapped or used.

```sh
make kernel          # native x86-64 ELF compile
make test-host       # PMM C harness + Python serial transcript tests
make test-boot       # normal Limine/QEMU/OVMF boot (requires emulator)
make test-exception  # separate deliberate-fault QEMU test
```

The normal and exception variants compile locally, and host unit tests pass. Their actual execution in QEMU remains to be verified. See [M002 implementation and limitations](docs/MILESTONE_002_IMPLEMENTATION.md).

### Virtual memory foundations (M003)

Added a software-controlled x86-64, four-level page-table manager with mapping,
query, unmapping, permission validation, failure rollback and page-table-frame
reclamation. Its kernel smoke check uses the Limine HHDM to access PMM-backed
page-table frames and validates a **detached** mapping. It deliberately does
**not** switch the active CR3 root or implement usable user processes.

```sh
make kernel
make test-host       # includes VMM C tests and 8 serial parser tests
make test-boot       # requires QEMU/OVMF/xorriso, not run locally
```

See [M003 implementation and security boundaries](docs/MILESTONE_003_IMPLEMENTATION.md).

### CPU paging protections and exception diagnostics (M004)

Added CPU paging capability discovery and strict switching preflight (NX/NXE, WP, PAE and four-level checks), a dedicated TSS/IST1 double-fault emergency stack, and detailed page-fault reporting with CR2. A bounded page-table-cloning engine has host tests. **The default kernel never changes CR3**; an opt-in QEMU-only variant can attempt a guarded clone/switch/restore round trip, pending runtime verification.

On Linux/WSL:

    make kernel
    make test-host
    make test-pagefault   # needs QEMU, OVMF and xorriso
    make test-shadow      # experimental, manual QEMU-only test

See [Milestone 004 implementation and limitations](docs/MILESTONE_004_IMPLEMENTATION.md). This is not yet a process-isolated or installable OS.

### First user-program foundation (M005, initial slice)

Added a bounded, strict ELF64/x86-64 static executable layout validator,
a **planned** 64 KiB user stack with an **unmapped guard-page reservation**,
and a provisional syscall ABI validator for ABI_QUERY, WRITE and EXIT.
The repository additionally builds a real, freestanding ELF64 demo fixture
and validates it from a host program. It does not execute the demo.
The kernel's boot-time self-test uses a synthetic ELF image: **it does not
load, map, enter ring 3 or execute any application**.

```sh
make kernel       # freestanding kernel compile
make test-host    # includes ELF64 and syscall ABI host tests
make test-user-elf # build a real freestanding ELF and validate its layout
make test-boot    # requires QEMU/OVMF/xorriso for runtime smoke checks
```

See [Milestone 005 implementation and remaining isolation requirements](docs/MILESTONE_005_IMPLEMENTATION.md).

### Read-only initramfs and user-page staging (M005 continuation)

The QEMU ISO now packages a deterministic read-only archive containing a freestanding
`/bin/init` ELF. Limine advertises the archive as a module. During kernel startup,
IndianOS validates the archive, allocates and zero-fills physical pages, copies
program bytes and builds an isolated-looking **detached page-table tree**, with
a writable non-executable stack and unmapped guard page. **It does not load
this tree into CR3 or execute the program in ring 3.** All transient physical
frames and tables are reclaimed after the boot self-test.

```sh
make test-host       # archive parser, user image mapping and failure rollback
make test-initramfs  # compile /bin/init, pack archive, validate binary
make image           # QEMU-only ISO with Limine initramfs module
make test-boot       # QEMU/OVMF required, not yet verified locally
```

See [M005 initramfs and user-image staging](docs/MILESTONE_005_INITRAMFS.md).

### First native IndianOS user application — verified in QEMU (M006)

**Verified 2026-10-21:** the syscall-enabled `/bin/init` executed in CPU
ring 3 under QEMU/OVMF, printed **Namaste from IndianOS user mode!** through
`int 0x80`, exited successfully, returned to the kernel, released its
supervisor clone and user memory, and restored the PMM free-frame count.
The complete GitHub Actions job passed on
[verified code commit `4fac1ad`](https://github.com/pramod07info/indianos/commit/4fac1ad4d2e50ea5d837b1d9968ec33648066fd2).

```sh
make test-host
make test-ring3-elf
make test-usermode     # QEMU + OVMF + xorriso + pinned Limine required
```

The regular boot ISO still uses the inert demo; `USERMODE_SELFTEST=1` is
required to execute the test-only `userland/demo/ring3_entry.S`. The normal
hardware and security limitations remain: this is **one experimental user
process**, not a scheduler, general application runtime, desktop, or a
production-ready operating system.

See [verified serial output and debugging history](docs/RING3_VERIFIED.md)
and [M006 architecture](docs/MILESTONE_006_USERMODE.md).

### Ring-3 fault isolation — verified in QEMU (M007)

IndianOS now terminates the active experimental user task instead of halting
the entire kernel when it attempts to read supervisor-only text or an unmapped
user-stack guard page. QEMU verifies #PF origin and CR2, restoration of
the original CR3, safe user table detachment and no leaked PMM frames.
The normal and deliberately fatal **kernel-origin** exception tests remain
fatal and continue passing.

```sh
make test-host
make test-usermode
make test-userfault-supervisor
make test-userfault-guard
```

[Passing QEMU run 39531137405](https://github.com/pramod07info/indianos/actions/runs/39531137405)
covers the first two user fault probes and the original `int 0x80` user app.
See [M007 recovery tests and limitations](docs/MILESTONE_007_USER_FAULTS.md).

This is one sequential test process with hardware interrupts off; timers,
multi-process scheduling and release-grade application isolation do not exist.

### M008 — Two sequential native processes in QEMU

IndianOS now has a bounded PID/PCB table and explicit user task lifecycle.
The process test packs two **different** ELF images (`/bin/init` and
`/bin/worker`) into its read-only initramfs and runs them in CPU ring 3
one after the other. Each process prints through the IndianOS syscall gate,
exits and releases its page tables and data frames before the next starts.

```sh
make test-host       # includes PCB state/invalid-transition tests
make test-processes  # two separate QEMU user programs, PID and PMM assertions
```

[Verified dual-process CI run](https://github.com/pramod07info/indianos/actions/runs/39532527694)
and [M008 technical notes](docs/MILESTONE_008_PROCESSES.md) document the
success trace. The normal ISO still does not automatically run user programs;
the dual-process execution is an explicit QEMU-only test variant.
**This is sequential launching, not multitasking or CPU scheduling.**

### M009 — Cooperative round-robin multitasking verified in QEMU

Two independently mapped ring-3 applications now **alternate execution** in
IndianOS. Each has a distinct CR3 root, process control block, privileged
kernel interrupt stack, saved GPR/IRET frame and syscall-yield return state.
The test interleaves `A1, B1, A2, B2, A3, B3` with frame ownership retained
between yields and fully reclaimed after the final exit.

```sh
make test-host        # process/scheduler policy and invalid-transition tests
make test-scheduler   # verified CPU-context preservation across real yields
make test-preempt     # separate PIC/PIT hardware IRQ experiment, NOT verified
```

[QEMU evidence](https://github.com/pramod07info/indianos/actions/runs/39537052726)
and [M009 implementation](docs/MILESTONE_009_SCHEDULER.md) record the
successful context switches. **Cooperative multitasking is verified.**
Legacy IRQ0 **timer-driven preemption remains experimental**; ordinary boots
still keep hardware interrupts off, and CI does not claim IRQ0 success.

### Rust-owned default kernel — QEMU verified (2026-10-21)

The current default freestanding kernel uses a `no_std` Rust static library
for all active IndianOS kernel components. Its two remaining link-time
assembly objects handle privileged x86-64 trap, GDT and IRETQ/register
transitions. **No C translation unit is linked in the default kernel.**

QEMU/OVMF verification: [successful 95-step CI run 39561858663](https://github.com/pramod07info/indianos/actions/runs/39561858663)
on [code commit 0fc6036](https://github.com/pramod07info/indianos/commit/0fc60361920e7e74dbb478377bc7b2a0acfac170).
This covers real ring-3 ELF execution, two user processes, context saving,
round-robin scheduling, CPU faults, physical-memory cleanup, and normal boot.

Active Rust kernel ownership includes Limine boot protocol requests,
framebuffer, GDT/IDT/TSS, timer, CPU paging detection, guarded CR3 cloning,
physical/virtual memory, syscall/fault dispatcher, user-mode lifecycle,
ELF64/initramfs, process table, scheduler, and kernel entry. Native Rust
userland demos and Rust host-side image/ELF/QEMU tooling are default.

```sh
rustup target add x86_64-unknown-none
make test-rust-source-audit
make kernel
make test-rust-host-abi
make test-rust-default-qemu
make test-rust-entry-abi # R011 one-archive link plus exported x86 CPU ABI
make test-rust-hardening # R012 adverse user-space boundary tests
make test-rust-shell-host # R013 scripted shell/parser unit tests
make test-rust-shell-qemu # R013 PID1 shell and worker process in QEMU
make test-rust-interactive-host # R014 PS/2 decoder, input and syscall host tests
make test-rust-interactive-qemu # R014 interactive QEMU serial command input
make test-rust-keyboard-host # R014.2 scan code FIFO, framebuffer glyphs and IRQ policy
make test-rust-keyboard-qemu # R014.2 virtual PS/2 IRQ1 and framebuffer text console
make test-rust-link-audit # R010/R011 actual ELF input audit
make test-rust-source-audit-negative # R010 require C rollback rejection
make test-rust-ring3-runtime-qemu
make test-rust-paging-cpu-qemu
make test-exception test-pagefault test-userfault-guard
make test-userfault-supervisor test-processes test-scheduler
# Reference/fallback build:
make kernel BUILD=build/c-reference RUST_CORE=0
```

**Limitations:** The repository retains C/Python test and reference sources
for compatibility/rollback; they are not the default active kernel.
Third-party Limine remains external. The CPU trap/IRETQ assembly is embedded inside the Rust static library via
`global_asm!`, rather than linked as separate assembler objects; and Rust `unsafe` in paging, MMIO and
interrupt code is not automatically memory-safe. This remains an
experimental QEMU-first OS, not a production installer, desktop, AI
assistant, or a broadly hardware-compatible replacement for Windows/Linux/macOS.

Details: [Rust migration inventory](docs/RUST_MIGRATION.md).

## Safety and legal

Never test early kernels on a primary machine or disk. Use QEMU disk images and snapshots. Do not copy proprietary Windows binaries, artwork, trademarks or source code. Third-party firmware, bootloader and toolchain components must retain their respective licenses. The IndianOS license has **not** yet been selected.

## Scope

This is a research prototype. Consumer usability, security, commercial support, an installer, full hardware support, an AI assistant, and real application compatibility require much later milestones and substantial engineering.

## GitHub contribution workflow

Continue development on a local branch while earlier CI runs. Bundle related, nonduplicate implementation and tests into a focused pull request with traceable commits. Merge only the exact current, clean PR head after applicable required checks pass, honor branch protections, then verify the resulting main revision. A failed check is investigated and fixed in the same PR; do not bypass it or count a PR merge as release acceptance.
