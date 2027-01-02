# IndianOS Milestone 001 — freestanding x86-64 kernel, Limine, QEMU/OVMF.
# Host OS: Linux/WSL. No physical disks are accessed by these targets.
.DEFAULT_GOAL := kernel
.DELETE_ON_ERROR:

CC ?= clang
# GNU make's built-in CC=cc is overridden for a consistent bare-metal target.
CC := clang
QEMU ?= qemu-system-x86_64
OVMF_CODE ?= $(firstword $(wildcard /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd /usr/share/edk2/ovmf/OVMF_CODE.fd))

BUILD := build
# Rust-native process/scheduler/fault policy is the verified default.
# RUST_CORE=0 retains the original C implementation as an emergency fallback.
RUST_CORE ?= 1
# R013 opt-in scripted userland boot. No keyboard or arbitrary exec yet.
R013_SHELL_TEST ?= 0
R014_INTERACTIVE_TEST ?= 0
R014_IRQ_TEST ?= 0
R015_ATA_TEST ?= 0
# Isolated QEMU-only, explicitly disposable persistent-drive test.
R027_DURABLE_TEST ?= 0
# Explicit single-core QEMU virtio-net network smoke; disabled ordinarily.
R028_NETWORK_TEST ?= 0
# Only isolated QEMU two-vCPU AP entry, stops before PMM or userspace.
R118_AP_ACK_TEST ?= 0
# Only QEMU fixture; refuses all disks except exact disposable 64-sector image.
R114_EPOCH_TEST ?= 0
# Real QEMU Orbit UI only; zero changes to default boot.
ORBIT_UI_PREVIEW ?= 0
ifeq ($(ORBIT_UI_PREVIEW),1)
R029_USERSPACE_TEST := 1
endif
# R029 visible QEMU framebuffer compositor and PS/2 mouse/keyboard.
R029_DESKTOP_TEST ?= 0
# QEMU ring-3 surface command test; no user framebuffer mappings.
R029_USERSPACE_TEST ?= 0
# Extra opt-in PS2 pointer-to-ring3 experiment.
R029_PHYSICAL_TEST ?= 0
# Single QEMU-only two-process graphical acceptance, off by default.
R029_MULTIPROCESS_TEST ?= 0
# R029.4 dedicated PID1 userspace frame scheduler and PID2 GUI client.
R029_FRAME_SERVER_TEST ?= 0
# R031.2 bounded restart of an actual faulted GUI service.
R031_SUPERVISOR_TEST ?= 0
ifeq ($(R031_SUPERVISOR_TEST),1)
R031_BOOT_DESKTOP_TEST := 1
endif
# R031.9 opt-in on-disk Files GUI, restricted PID2 listing and IPC refresh.
R031_FILES_GUI_TEST ?= 0
ifeq ($(R031_FILES_GUI_TEST),1)
R031_BOOT_DESKTOP_TEST := 1
R031_VFS_TEST := 1
endif
# R031.1 automatic opt-in QEMU GUI session.
R031_BOOT_DESKTOP_TEST ?= 0
ifeq ($(R031_BOOT_DESKTOP_TEST),1)
R029_DESKTOP_SUITE_TEST := 1
endif
R029_DESKTOP_SUITE_TEST ?= 0
ifeq ($(R029_DESKTOP_SUITE_TEST),1)
R029_FRAME_SERVER_TEST := 1
endif
ifeq ($(R029_FRAME_SERVER_TEST),1)
R029_MULTIPROCESS_TEST := 1
endif
ifeq ($(R029_MULTIPROCESS_TEST),1)
R029_PHYSICAL_TEST := 1
SCHEDULER_SELFTEST := 1
endif
ifeq ($(R029_PHYSICAL_TEST),1)
R029_USERSPACE_TEST := 1
endif
# R031.3 bounded hierarchical VFS atop R027 durable sector format.
R031_VFS_TEST ?= 0
ifeq ($(R031_VFS_TEST),1)
R030_ONDEVICE_TEST := 1
endif
# M2 QEMU-only disk-installed native ring3 acceptance.
M2_DISK_EXEC_TEST ?= 0
ifeq ($(M2_DISK_EXEC_TEST),1)
R030_ONDEVICE_TEST := 1
endif
# R030 on-device persistent files and allowlisted signed-staging app launch.
R030_ONDEVICE_TEST ?= 0
ifeq ($(R030_ONDEVICE_TEST),1)
R026_INTERACTIVE_TEST := 1
endif
# Build native ring-3 signed package SDK fixtures; off by default.
R030_PACKAGE_V1 ?= 0
R030_PACKAGE_V2 ?= 0
ifeq ($(R030_PACKAGE_V1),1)
USERMODE_SELFTEST := 1
endif
ifeq ($(R030_PACKAGE_V2),1)
USERMODE_SELFTEST := 1
endif
ifeq ($(R029_USERSPACE_TEST),1)
USERMODE_SELFTEST := 1
endif
R025_IPC_TEST ?= 0
R025_COMPLETE_TEST ?= 0
R026_INTERACTIVE_TEST ?= 0
ifeq ($(R026_INTERACTIVE_TEST),1)
R014_INTERACTIVE_TEST := 1
SCHEDULER_SELFTEST := 1
endif
ifeq ($(R025_COMPLETE_TEST),1)
SCHEDULER_SELFTEST := 1
R025_IPC_TEST := 1
endif
ifeq ($(R025_IPC_TEST),1)
SCHEDULER_SELFTEST := 1
endif
ifeq ($(R014_IRQ_TEST),1)
R014_INTERACTIVE_TEST := 1
endif
# Rust owns the normal kernel link, including Limine handoff, framebuffer,
# descriptor tables, timer, kmain, user ELF fixtures and image tools.
# RUST_CORE=0 selects the complete C/assembly reference configuration.
# Explicit RUST_*=0 overrides retain individual rollback paths.
RUST_VMM ?= $(RUST_CORE)
RUST_PMM ?= $(RUST_CORE)
RUST_USER_IMAGE ?= $(RUST_CORE)
RUST_PAGING ?= $(RUST_CORE)
RUST_PAGING_CPU ?= $(RUST_CORE)
RUST_USER_RUNTIME ?= $(RUST_CORE)
# R011: inline x86 trap/IRET assembly now belongs to the Rust static archive.
RUST_CPU_ENTRY ?= $(RUST_CORE)
RUST_RUNTIME ?= $(RUST_CORE)
RUST_BOOT_STAGING ?= $(RUST_CORE)
RUST_BOOT ?= $(RUST_CORE)
RUST_BOOT_PROTOCOL ?= $(RUST_CORE)
RUST_INTERRUPTS ?= $(RUST_CORE)
RUST_TIMER ?= $(RUST_CORE)
RUST_MAIN ?= $(RUST_CORE)
DESKTOP_SESSION ?= 0
DESKTOP_SLINT_PROBE ?= 0
DESKTOP_SLINT_TIMERS ?= 0
DESKTOP_SLINT_ABOUT ?= 0
# Explicit trusted initramfs selection, never an implicit disk/partition pick.
DESKTOP_VOLUME_CONFIG ?=
# A trusted Desktop selection opts the ordinary product build into Desktop.
# Existing unconfigured console/test invocations retain their established mode.
EDITION ?= auto
ifneq ($(filter-out auto desktop console,$(EDITION)),)
$(error EDITION must be exactly auto, desktop or console)
endif
ifneq ($(words $(EDITION)),1)
$(error EDITION must be exactly auto, desktop or console)
endif
ifeq ($(EDITION),desktop)
ifeq ($(origin DESKTOP_SESSION),command line)
ifneq ($(DESKTOP_SESSION),1)
$(error EDITION=desktop conflicts with DESKTOP_SESSION=$(DESKTOP_SESSION))
endif
endif
override DESKTOP_SESSION := 1
else ifeq ($(EDITION),console)
ifeq ($(DESKTOP_SESSION),1)
$(error EDITION=console conflicts with DESKTOP_SESSION=1)
endif
override DESKTOP_SESSION := 0
else ifneq ($(strip $(DESKTOP_VOLUME_CONFIG)),)
ifeq ($(origin DESKTOP_SESSION),command line)
ifneq ($(DESKTOP_SESSION),1)
$(error EDITION=auto with DESKTOP_VOLUME_CONFIG requires DESKTOP_SESSION=1; use EDITION=console for an explicit console build)
endif
endif
override DESKTOP_SESSION := 1
endif
ifeq ($(DESKTOP_SESSION),1)
ifeq ($(strip $(DESKTOP_VOLUME_CONFIG)),)
$(error DESKTOP_SESSION requires DESKTOP_VOLUME_CONFIG; no disk selection is invented)
endif
ifneq ($(words $(DESKTOP_VOLUME_CONFIG)),1)
$(error DESKTOP_VOLUME_CONFIG must be one whitespace-free selection-file path)
endif
RESOLVED_EDITION := desktop
else
RESOLVED_EDITION := console
endif
# Probe builds replace only the Files image in a disposable desktop edition.
ifneq ($(filter-out 0 1,$(DESKTOP_SLINT_PROBE)),)
$(error DESKTOP_SLINT_PROBE must be 0 or 1)
endif
ifneq ($(words $(DESKTOP_SLINT_PROBE)),1)
$(error DESKTOP_SLINT_PROBE must be 0 or 1)
endif
ifeq ($(DESKTOP_SLINT_PROBE),1)
ifneq ($(DESKTOP_SESSION),1)
$(error DESKTOP_SLINT_PROBE=1 requires a desktop edition and explicit storage selection)
endif
ifneq ($(filter 1,$(DESKTOP_FPU_ACCEPTANCE) $(DESKTOP_LOCK_ACCEPTANCE) $(DESKTOP_G7_ACCEPTANCE) $(DESKTOP_G6_WRITER_ACCEPTANCE) $(DESKTOP_G6_TWO_WRITERS)),)
$(error DESKTOP_SLINT_PROBE=1 cannot run stock Files acceptance fixtures)
endif
endif
ifneq ($(words $(DESKTOP_SLINT_TIMERS)),1)
$(error DESKTOP_SLINT_TIMERS must be 0 or 1)
endif
ifneq ($(filter-out 0 1,$(DESKTOP_SLINT_TIMERS)),)
$(error DESKTOP_SLINT_TIMERS must be 0 or 1)
endif
ifeq ($(DESKTOP_SLINT_TIMERS),1)
ifneq ($(DESKTOP_SLINT_PROBE),1)
$(error DESKTOP_SLINT_TIMERS=1 requires DESKTOP_SLINT_PROBE=1)
endif
endif
# This pilot changes only the PID4 compositor binary; keep normal Files and
# Terminal, and prohibit mixing it with unrelated experimental fixtures.
ifneq ($(words $(DESKTOP_SLINT_ABOUT)),1)
$(error DESKTOP_SLINT_ABOUT must be 0 or 1)
endif
ifneq ($(filter-out 0 1,$(DESKTOP_SLINT_ABOUT)),)
$(error DESKTOP_SLINT_ABOUT must be 0 or 1)
endif
ifeq ($(DESKTOP_SLINT_ABOUT),1)
ifneq ($(DESKTOP_SESSION),1)
$(error DESKTOP_SLINT_ABOUT=1 requires a desktop edition and explicit storage selection)
endif
ifneq ($(filter 1,$(DESKTOP_SLINT_PROBE) $(DESKTOP_FPU_ACCEPTANCE) $(DESKTOP_LOCK_ACCEPTANCE) $(DESKTOP_G7_ACCEPTANCE) $(DESKTOP_G6_WRITER_ACCEPTANCE) $(DESKTOP_G6_TWO_WRITERS)),)
$(error DESKTOP_SLINT_ABOUT=1 conflicts with other Desktop fixtures)
endif
endif
# The dedicated product target also retains its own output tree.
DESKTOP_BUILD ?= build/desktop-edition
BOOT_CONFIG ?= $(if $(filter desktop,$(RESOLVED_EDITION)),boot/limine-desktop.conf,boot/limine.conf)
BOOT_PROFILE := $(BUILD)/boot-profile.state
ifeq ($(RUST_MAIN),1)
ifneq ($(RUST_CORE),1)
$(error RUST_MAIN requires RUST_CORE=1)
endif
endif
ifeq ($(RUST_CPU_ENTRY),1)
ifneq ($(RUST_CORE),1)
$(error RUST_CPU_ENTRY requires RUST_CORE=1)
endif
endif
ifeq ($(RUST_USER_RUNTIME),1)
ifneq ($(RUST_CORE),1)
$(error RUST_USER_RUNTIME requires RUST_CORE=1)
endif
ifneq ($(RUST_PAGING_CPU),1)
$(error RUST_USER_RUNTIME requires RUST_PAGING_CPU=1)
endif
endif
ifeq ($(RUST_PAGING_CPU),1)
ifneq ($(RUST_PAGING),1)
$(error RUST_PAGING_CPU requires RUST_PAGING=1)
endif
endif
ifeq ($(RUST_BOOT_PROTOCOL),1)
ifneq ($(RUST_CORE),1)
$(error RUST_BOOT_PROTOCOL requires RUST_CORE=1)
endif
ifneq ($(RUST_BOOT),1)
$(error RUST_BOOT_PROTOCOL requires RUST_BOOT=1)
endif
endif
# Rust native ET_EXEC applications and deterministic host tools are standard.
RUST_USERLAND ?= $(RUST_CORE)
RUST_TOOLS ?= $(RUST_CORE)
RUST_TOOLS_MANIFEST := tools/rust/Cargo.toml
RUST_TOOLS_BIN := $(BUILD)/rust-tools-target/release/indianos-tools
ifeq ($(RUST_TOOLS),1)
SMOKE := $(RUST_TOOLS_BIN) smoke
SMOKE_DEPS := $(RUST_TOOLS_BIN)
else
SMOKE := python3 tools/smoke_boot.py
SMOKE_DEPS :=
endif
ifeq ($(RUST_BOOT_STAGING),1)
ifneq ($(RUST_USER_IMAGE),1)
$(error RUST_BOOT_STAGING=1 requires RUST_USER_IMAGE=1)
endif
ifneq ($(RUST_PMM),1)
$(error RUST_BOOT_STAGING=1 requires RUST_PMM=1)
endif
endif
ifeq ($(RUST_USER_IMAGE),1)
ifneq ($(RUST_VMM),1)
$(error RUST_USER_IMAGE=1 requires RUST_VMM=1)
endif
endif
CARGO ?= cargo
RUST_MANIFEST := rust/kernel_core/Cargo.toml
RUST_SOURCE := $(wildcard rust/kernel_core/src/*.rs)
RUST_LIB := $(BUILD)/libindianos_kernel_core.a
RUST_FEATURES := $(if $(filter 1,$(PREEMPT_SELFTEST)),--features preempt,) $(if $(filter 1,$(RUST_VMM)),--features vmm,) $(if $(filter 1,$(RUST_PMM)),--features pmm,) $(if $(filter 1,$(RUST_USER_IMAGE)),--features user-image,) $(if $(filter 1,$(RUST_PAGING)),--features paging,) $(if $(filter 1,$(RUST_PAGING_CPU)),--features paging-cpu,) $(if $(filter 1,$(RUST_USER_RUNTIME)),--features user-runtime,) $(if $(filter 1,$(RUST_CPU_ENTRY)),--features cpu-entry,) $(if $(filter 1,$(RUST_RUNTIME)),--features runtime,) $(if $(filter 1,$(RUST_BOOT_STAGING)),--features boot-staging,) $(if $(filter 1,$(RUST_BOOT)),--features boot,) $(if $(filter 1,$(RUST_BOOT_PROTOCOL)),--features limine-requests,) $(if $(filter 1,$(RUST_INTERRUPTS)),--features interrupts,) $(if $(filter 1,$(RUST_TIMER)),--features timer,) $(if $(filter 1,$(RUST_MAIN)),--features kernel-main,)
ifeq ($(RUST_MAIN),1)
RUST_FEATURES += $(if $(filter 1,$(R118_AP_ACK_TEST)),--features test-r118-ap-ack,)
RUST_FEATURES += $(if $(filter 1,$(R132_TLB_STALE_TEST)),--features test-r132-tlb-stale,)
RUST_FEATURES += $(if $(filter 1,$(R136_NIC_IRQ_TEST)),--features test-r136-nic-irq,)
RUST_FEATURES += $(if $(filter 1,$(EXCEPTION_SELFTEST)),--features test-ud2,) \
 $(if $(filter 1,$(PAGEFAULT_SELFTEST)),--features test-pagefault,) \
 $(if $(filter 1,$(PAGING_SWITCH_SELFTEST)),--features test-shadow,) \
 $(if $(filter 1,$(USERMODE_SELFTEST)),--features test-ring3,) \
 $(if $(filter 1,$(PROCESS_SELFTEST)),--features test-processes,) \
 $(if $(filter 1,$(SCHEDULER_SELFTEST)),--features test-scheduler,) $(if $(filter 1,$(R013_SHELL_TEST)),--features test-shell,) $(if $(filter 1,$(R014_INTERACTIVE_TEST)),--features test-interactive,) $(if $(filter 1,$(R014_IRQ_TEST)),--features test-irq-keyboard,) $(if $(filter 1,$(R015_ATA_TEST)),--features test-ata-disk,) $(if $(filter 1,$(R027_DURABLE_TEST)),--features test-r027-durable,) $(if $(filter 1,$(R028_NETWORK_TEST)),--features test-r028-network,) $(if $(filter 1,$(R114_EPOCH_TEST)),--features test-r114-epoch,) $(if $(filter 1,$(ORBIT_UI_PREVIEW)),--features orbit-ui-preview,) $(if $(filter 1,$(R029_DESKTOP_TEST)),--features test-r029-desktop,) $(if $(filter 1,$(R029_USERSPACE_TEST)),--features test-r029-userspace,) $(if $(filter 1,$(R029_PHYSICAL_TEST)),--features test-r029-physical-events,) $(if $(filter 1,$(R029_MULTIPROCESS_TEST)),--features test-r029-multiprocess,) $(if $(filter 1,$(R029_FRAME_SERVER_TEST)),--features test-r029-frame-server,) $(if $(filter 1,$(R029_DESKTOP_SUITE_TEST)),--features test-r029-desktop-suite,) $(if $(filter 1,$(R031_BOOT_DESKTOP_TEST)),--features test-r031-boot-desktop,) $(if $(filter 1,$(R031_SUPERVISOR_TEST)),--features test-r031-supervisor,) $(if $(filter 1,$(R031_FILES_GUI_TEST)),--features test-r031-files-gui,) $(if $(filter 1,$(R030_ONDEVICE_TEST)),--features test-r030-ondevice,) $(if $(filter 1,$(R031_VFS_TEST)),--features test-r031-vfs,) $(if $(filter 1,$(M2_DISK_EXEC_TEST)),--features test-m2-disk-exec,) $(if $(filter 1,$(R026_INTERACTIVE_TEST)),--features test-r026,) $(if $(filter 1,$(R025_COMPLETE_TEST)),--features test-r025,) $(if $(filter 1,$(R025_IPC_TEST)),--features test-ipc,)
ifeq ($(USERFAULT_SELFTEST),1)
RUST_FEATURES += $(if $(filter guard,$(USERFAULT_KIND)),--features test-fault-guard,--features test-fault-supervisor)
endif
endif

KERNEL_ELF := $(BUILD)/indianos.elf
ISO := $(BUILD)/indianos.iso
ISO_ROOT := $(BUILD)/iso_root
LIMINE_BINARY := $(BUILD)/third_party/limine-binary
LIMINE_TARBALL := $(BUILD)/third_party/limine-binary.tar.gz
# Immutable release from https://github.com/Limine-Bootloader/Limine/releases/tag/v12.9.3
LIMINE_URL := https://github.com/Limine-Bootloader/Limine/releases/download/v12.9.3/limine-binary.tar.gz
LIMINE_SHA256 := 9f42fe9ea2e84d71056529969b1d5c24ba9a2287ffcc01bcce58b0ef8aa98b1d

SOURCES := kernel/src/main.c kernel/src/serial.c kernel/src/boot.c kernel/src/pmm.c kernel/src/vmm.c kernel/src/vmm_boot.c kernel/src/paging_clone.c kernel/src/paging_policy.c kernel/src/program.c kernel/src/syscall_abi.c kernel/src/memory_runtime.c kernel/src/initramfs.c kernel/src/user_image.c kernel/src/user_image_boot.c kernel/src/user_copy.c kernel/src/user_fault_policy.c kernel/src/process.c kernel/src/scheduler.c
ifeq ($(RUST_CORE),1)
# The three original C translation units remain for comparison / rollback,
# but are never linked alongside duplicate Rust C-ABI symbols.
SOURCES := $(filter-out kernel/src/process.c kernel/src/scheduler.c kernel/src/user_fault_policy.c kernel/src/syscall_abi.c kernel/src/program.c kernel/src/initramfs.c,$(SOURCES))
ifeq ($(RUST_VMM),1)
SOURCES := $(filter-out kernel/src/vmm.c,$(SOURCES))
endif
ifeq ($(RUST_PMM),1)
SOURCES := $(filter-out kernel/src/pmm.c,$(SOURCES))
endif
ifeq ($(RUST_USER_IMAGE),1)
SOURCES := $(filter-out kernel/src/user_image.c kernel/src/user_copy.c,$(SOURCES))
endif
ifeq ($(RUST_PAGING),1)
SOURCES := $(filter-out kernel/src/paging_policy.c kernel/src/paging_clone.c,$(SOURCES))
endif
ifeq ($(RUST_RUNTIME),1)
SOURCES := $(filter-out kernel/src/serial.c kernel/src/memory_runtime.c,$(SOURCES))
endif
ifeq ($(RUST_BOOT_STAGING),1)
SOURCES := $(filter-out kernel/src/vmm_boot.c kernel/src/user_image_boot.c,$(SOURCES))
endif
ifeq ($(RUST_BOOT_PROTOCOL),1)
# Request markers and response getters are emitted by Rust, not boot.c.
SOURCES := $(filter-out kernel/src/boot.c,$(SOURCES))
endif
endif
ifeq ($(RUST_MAIN),1)
SOURCES := $(filter-out kernel/src/main.c,$(SOURCES))
endif
OBJECTS := $(patsubst kernel/src/%.c,$(BUILD)/obj/%.o,$(SOURCES))
# The standalone assembly objects exist only for the reference/rollback build.
ifneq ($(RUST_CPU_ENTRY),1)
OBJECTS += $(BUILD)/obj/interrupt_entry.o $(BUILD)/obj/user_entry.o
endif
ifneq ($(RUST_USER_RUNTIME),1)
OBJECTS += $(BUILD)/obj/user_mode.o
endif
ifneq ($(RUST_PAGING_CPU),1)
OBJECTS += $(BUILD)/obj/paging.o
endif
ifneq ($(RUST_TIMER),1)
OBJECTS += $(BUILD)/obj/timer.o
endif
ifneq ($(RUST_INTERRUPTS),1)
OBJECTS += $(BUILD)/obj/interrupts.o
endif
ifeq ($(RUST_CORE),1)
OBJECTS += $(RUST_LIB)
endif
HEADERS := $(wildcard kernel/include/indianos/*.h) third_party/limine/limine.h

CFLAGS := -target x86_64-unknown-none-elf -std=c11 -O2 -g -Wall -Wextra -Werror \
          -ffreestanding -fno-stack-protector -fno-stack-check \
          -fno-pic -fno-pie -fno-plt -fno-builtin -fno-common \
          -fno-asynchronous-unwind-tables -fno-unwind-tables \
          -m64 -march=x86-64 -mno-mmx -mno-sse -mno-red-zone -mcmodel=kernel \
          -I kernel/include -I third_party/limine
ifeq ($(RUST_CORE),1)
CFLAGS += -DINDIANOS_RUST_CORE
endif
ifeq ($(RUST_BOOT),1)
CFLAGS += -DINDIANOS_RUST_BOOT
endif

ifeq ($(EXCEPTION_SELFTEST),1)
CFLAGS += -DINDIANOS_TEST_UD2
endif
ifeq ($(PAGEFAULT_SELFTEST),1)
CFLAGS += -DINDIANOS_TEST_PAGEFAULT
endif
ifeq ($(PAGING_SWITCH_SELFTEST),1)
CFLAGS += -DINDIANOS_TEST_CR3_SWITCH
endif
ifeq ($(USERMODE_SELFTEST),1)
CFLAGS += -DINDIANOS_TEST_RING3
endif
ifeq ($(SCHEDULER_SELFTEST),1)
CFLAGS += -DINDIANOS_TEST_SCHEDULER
endif
ifeq ($(PREEMPT_SELFTEST),1)
CFLAGS += -DINDIANOS_TEST_PREEMPT
endif
ifeq ($(PROCESS_SELFTEST),1)
CFLAGS += -DINDIANOS_TEST_PROCESSES
endif
USERFAULT_KIND ?= supervisor
ifeq ($(USERFAULT_SELFTEST),1)
ifeq ($(USERFAULT_KIND),guard)
CFLAGS += -DINDIANOS_TEST_USERFAULT_GUARD
else ifeq ($(USERFAULT_KIND),supervisor)
CFLAGS += -DINDIANOS_TEST_USERFAULT_SUPERVISOR
else
$(error USERFAULT_KIND must be guard or supervisor)
endif
endif
# Export all actual link inputs as ld.lld map provenance for R010 audit.
LDFLAGS := -target x86_64-unknown-none-elf -fuse-ld=lld -nostdlib -static \
           -Wl,-z,max-page-size=0x1000 -Wl,-z,noexecstack \
           -Wl,--gc-sections -Wl,--build-id=none -Wl,-T,kernel/linker.ld \
           -Wl,-Map,$(BUILD)/kernel-link.map

.PHONY: test-r026-interactive-qemu test-r025-complete-qemu test-rust-ipc-qemu test-rust-keyboard-host test-rust-keyboard-qemu test-rust-interactive-host test-rust-interactive-qemu test-rust-shell-host test-rust-shell-qemu test-rust-hardening test-rust-entry-abi test-rust-link-audit test-rust-source-audit-negative test-rust-source-audit test-rust-default-qemu test-rust-tools test-rust-userland-qemu test-rust-interrupts-qemu test-rust-boot-qemu test-rust-vmm-host test-rust-vmm-qemu test-rust-pmm-host test-rust-pmm-qemu test-rust-user-image-host test-rust-user-image-qemu test-rust-paging-host test-rust-paging-qemu test-rust-runtime-host test-rust-runtime-qemu test-rust-boot-staging-qemu test-rust-host-abi test-rust-processes test-rust-scheduler rust-core all kernel user-elf test-user-elf test-ring3-elf initramfs test-initramfs image run run-bios test-boot test-exception test-pagefault test-shadow test-usermode test-userfault-supervisor test-userfault-guard test-processes test-scheduler test-preempt test-host toolchain-check clean
all: image
kernel: $(KERNEL_ELF)

# Command-line personality changes are otherwise invisible to Make's timestamp
# graph. Record the personality inputs before reusing kernel/userland/archive
# files; changing edition in one BUILD must not reuse the previous console ELF.
profile_quote = '$(subst ','"'"',$(1))'
.PHONY: force-boot-profile
force-boot-profile:
$(BOOT_PROFILE): force-boot-profile
	@mkdir -p $(@D)
	@printf '%s\n' $(call profile_quote,edition=$(RESOLVED_EDITION)) \
	    $(call profile_quote,selection=$(DESKTOP_VOLUME_CONFIG)) \
	    $(call profile_quote,boot=$(BOOT_CONFIG)) \
	    $(call profile_quote,rust=$(RUST_FEATURES)) \
	    $(call profile_quote,core=$(RUST_CORE) userland=$(RUST_USERLAND) tools=$(RUST_TOOLS)) \
	    $(call profile_quote,objects=$(OBJECTS)) \
	    $(call profile_quote,init=$(RUST_INIT_FEATURE)) \
	    $(call profile_quote,files=$(RUST_WORKER_FEATURE)) \
	    $(call profile_quote,slint-probe=$(DESKTOP_SLINT_PROBE) slint-timers=$(DESKTOP_SLINT_TIMERS) slint-about=$(DESKTOP_SLINT_ABOUT)) \
	    $(call profile_quote,terminal=$(RUST_THIRD_FEATURE)) \
	    $(call profile_quote,g6-writer-acceptance=$(DESKTOP_G6_WRITER_ACCEPTANCE) g6-two-writers=$(DESKTOP_G6_TWO_WRITERS)) \
	    $(call profile_quote,cflags=$(CFLAGS)) \
	    $(call profile_quote,ldflags=$(LDFLAGS)) > "$@.tmp"
	@cmp -s "$@.tmp" "$@" || mv "$@.tmp" "$@"
	@rm -f "$@.tmp"

# Freestanding Rust: no_std, no allocator and no crates.io dependencies.
# A separate Cargo output root is used per build variant. RUST_LIB is last
# in link order. On the default path this single archive also supplies CPU
# exception, GDT, IRETQ and IRQ0 stubs via Rust-managed global_asm.
$(RUST_LIB): $(RUST_MANIFEST) $(RUST_SOURCE) Makefile
	@mkdir -p $(@D)
	CARGO_TARGET_DIR=$(BUILD)/rust-target \
	RUSTFLAGS="-C relocation-model=static -C code-model=kernel" \
	    $(CARGO) build --manifest-path $(RUST_MANIFEST) \
	    --target x86_64-unknown-none --release --offline --no-default-features $(RUST_FEATURES)
	cp $(BUILD)/rust-target/x86_64-unknown-none/release/libindianos_kernel_core.a $@

rust-core: $(RUST_LIB)

# Ensure the default linked kernel consists entirely of Rust archive members.
# The hardware instructions remain low-level assembly, embedded by global_asm.
# Original .S reference objects may only be linked in explicit rollback builds.
test-rust-source-audit:
	@test "$(RUST_CORE)" = "1" || (echo "Rust kernel is disabled" >&2; exit 1)
	@test "$(RUST_PAGING_CPU)" = "1" && test "$(RUST_USER_RUNTIME)" = "1" && test "$(RUST_CPU_ENTRY)" = "1" || (echo "Rust CPU/runtime/entry migration is disabled" >&2; exit 1)
	@test -z "$(strip $(SOURCES))" || (echo "Unexpected active kernel C: $(SOURCES)" >&2; exit 1)
	@test "$(words $(OBJECTS))" -eq 1 && test "$(strip $(OBJECTS))" = "$(RUST_LIB)" || (echo "Unexpected standalone objects: $(OBJECTS)" >&2; exit 1)
	@echo "IndianOS R011: default kernel links only the Rust static archive."

# Refuse any C translation units on the Rust-default path. This negative
# test intentionally turns on legacy flags; the child audit MUST fail.
test-rust-source-audit-negative:
	@if $(MAKE) --no-print-directory -s test-rust-source-audit RUST_CORE=0 >/dev/null 2>&1; then \
	    echo "R010 FAIL: old C kernel passed Rust source audit" >&2; exit 1; fi
	@if $(MAKE) --no-print-directory -s test-rust-source-audit RUST_MAIN=0 >/dev/null 2>&1; then \
	    echo "R010 FAIL: old C main passed Rust source audit" >&2; exit 1; fi
	@if $(MAKE) --no-print-directory -s test-rust-source-audit RUST_USER_RUNTIME=0 >/dev/null 2>&1; then \
	    echo "R010 FAIL: old C runtime passed Rust source audit" >&2; exit 1; fi
	@if $(MAKE) --no-print-directory -s test-rust-source-audit RUST_INTERRUPTS=0 >/dev/null 2>&1; then \
	    echo "R010 FAIL: old C interrupt handler passed Rust source audit" >&2; exit 1; fi
	@if $(MAKE) --no-print-directory -s test-rust-source-audit RUST_CPU_ENTRY=0 >/dev/null 2>&1; then \
	    echo "R011 FAIL: standalone assembly entry objects passed Rust audit" >&2; exit 1; fi
	@echo "IndianOS R011: negative C/assembly source audit PASSED"

# Verify actual ELF link origin: no standalone assembly or C objects.
test-rust-link-audit: test-rust-source-audit $(KERNEL_ELF) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) audit-kernel $(BUILD)/kernel-link.map $(KERNEL_ELF) $(RUST_LIB)

# Verify all stable CPU ABI symbols still exist in the Rust-archive-backed
# kernel. nm is included with the binutils installed by kernel CI.
test-rust-entry-abi: test-rust-link-audit
	@nm -g --defined-only $(KERNEL_ELF) > $(BUILD)/kernel-symbols.txt
	@for sym in x86_64_load_gdt x86_64_exception_stubs \
	    x86_64_isr_0 x86_64_isr_8 x86_64_isr_14 x86_64_isr_31 \
	    x86_64_unexpected_interrupt x86_64_enter_user x86_64_resume_user \
	    x86_64_user_interrupt x86_64_user_exit_to_kernel \
	    x86_64_timer_interrupt indianos_user_return_rsp indianos_user_return_cr3; do \
	    awk -v name="$$sym" '$$3==name {ok=1} END {exit !ok}' \
	        $(BUILD)/kernel-symbols.txt || \
	        { echo "R011 missing CPU ABI symbol: $$sym" >&2; exit 1; }; \
	done
	@echo "IndianOS R011: all exported CPU ABI symbols preserved."

# R012 host-only hostile CPU-frame, page-permission and copy-ownership tests.
test-rust-hardening:
	CARGO_TARGET_DIR=build/rust-hardening-target $(CARGO) test \
	    --manifest-path $(RUST_MANIFEST) --offline --features user-image

# R013: run native Rust shell grammar and syscall allowlist unit tests.
test-rust-shell-host:
	@mkdir -p build/r013-shell-host
	rustc --edition=2021 --test userland/rust/tests/shell_commands.rs \
	    -o build/r013-shell-host/command_tests
	build/r013-shell-host/command_tests
	CARGO_TARGET_DIR=build/r013-kernel-host $(CARGO) test \
	    --manifest-path $(RUST_MANIFEST) --offline --features test-shell

test-rust-host-abi:
	@mkdir -p build/rust-tests
	$(CARGO) test --manifest-path $(RUST_MANIFEST) --offline
	CARGO_TARGET_DIR=build/rust-tests/host $(CARGO) build --manifest-path $(RUST_MANIFEST) \
	    --release --offline --no-default-features
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_process.c tests/rust_host_personality.c \
	    build/rust-tests/host/release/libindianos_kernel_core.a \
	    -o build/rust-tests/process_test
	build/rust-tests/process_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_scheduler.c tests/rust_host_personality.c \
	    build/rust-tests/host/release/libindianos_kernel_core.a \
	    -o build/rust-tests/scheduler_test
	build/rust-tests/scheduler_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_user_fault.c tests/rust_host_personality.c \
	    build/rust-tests/host/release/libindianos_kernel_core.a \
	    -o build/rust-tests/user_fault_test
	build/rust-tests/user_fault_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_program.c tests/rust_host_personality.c \
	    build/rust-tests/host/release/libindianos_kernel_core.a \
	    -o build/rust-tests/program_test
	build/rust-tests/program_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_user_image.c kernel/src/user_image.c kernel/src/user_copy.c \
	    kernel/src/vmm.c tests/rust_host_personality.c \
	    build/rust-tests/host/release/libindianos_kernel_core.a \
	    -o build/rust-tests/user_image_test
	build/rust-tests/user_image_test

test-rust-smoke:
	$(CARGO) test --manifest-path $(RUST_TOOLS_MANIFEST) --offline
	$(MAKE) image BUILD=build/rust-smoke-normal
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) smoke --iso build/rust-smoke-normal/indianos.iso \
	    --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-smoke-process PROCESS_SELFTEST=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-smoke-process/indianos.iso \
	    --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes

test-rust-tools:
	$(CARGO) test --manifest-path $(RUST_TOOLS_MANIFEST) --offline
	$(MAKE) test-initramfs BUILD=build/rust-tools-archive PROCESS_SELFTEST=1 RUST_TOOLS=1
	python3 tools/build_initramfs.py \
	    --elf build/rust-tools-archive/userland/demo.elf --name /bin/init \
	    --extra-elf build/rust-tools-archive/userland/worker.elf \
	    --extra-name /bin/worker \
	    --output build/rust-tools-archive/python-reference.img
	cmp build/rust-tools-archive/initramfs.img build/rust-tools-archive/python-reference.img
	$(MAKE) test-ring3-elf BUILD=build/rust-tools-elf USERMODE_SELFTEST=1
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) check-elf build/ring3/userland/demo.elf

test-rust-userland-qemu:
	$(MAKE) image BUILD=build/rust-user-inert RUST_USERLAND=1
	python3 tools/smoke_boot.py --iso build/rust-user-inert/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) test-ring3-elf BUILD=build/rust-user-demo USERMODE_SELFTEST=1 RUST_USERLAND=1
	$(MAKE) image BUILD=build/rust-user-demo USERMODE_SELFTEST=1 RUST_USERLAND=1
	python3 tools/smoke_boot.py --iso build/rust-user-demo/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode usermode
	$(MAKE) test-initramfs BUILD=build/rust-user-dual PROCESS_SELFTEST=1 RUST_USERLAND=1
	$(MAKE) image BUILD=build/rust-user-dual PROCESS_SELFTEST=1 RUST_USERLAND=1
	python3 tools/smoke_boot.py --iso build/rust-user-dual/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes
	$(MAKE) image BUILD=build/rust-user-sched SCHEDULER_SELFTEST=1 RUST_USERLAND=1
	python3 tools/smoke_boot.py --iso build/rust-user-sched/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler
	$(MAKE) image BUILD=build/rust-user-guard USERFAULT_SELFTEST=1 USERFAULT_KIND=guard RUST_USERLAND=1
	python3 tools/smoke_boot.py --iso build/rust-user-guard/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-guard
	$(MAKE) image BUILD=build/rust-user-supervisor USERFAULT_SELFTEST=1 USERFAULT_KIND=supervisor RUST_USERLAND=1
	python3 tools/smoke_boot.py --iso build/rust-user-supervisor/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-supervisor

test-rust-timer-link-qemu:
	$(MAKE) image BUILD=build/rust-timer-normal RUST_TIMER=1
	python3 tools/smoke_boot.py --iso build/rust-timer-normal/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-timer-user RUST_TIMER=1 USERMODE_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-timer-user/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode usermode

# Explicit acceptance check for the integrated default (no opt-in flags).
# Both cases exercise Rust Limine requests + kmain + IDT/TSS + timer link.
test-rust-ring3-runtime-qemu:
	$(MAKE) image BUILD=build/rust-runtime-normal RUST_USER_RUNTIME=1
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) smoke --iso build/rust-runtime-normal/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-runtime-processes RUST_USER_RUNTIME=1 PROCESS_SELFTEST=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-runtime-processes/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes
	$(MAKE) image BUILD=build/rust-runtime-scheduler RUST_USER_RUNTIME=1 SCHEDULER_SELFTEST=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-runtime-scheduler/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler

test-rust-paging-cpu-qemu:
	$(MAKE) image BUILD=build/rust-paging-cpu RUST_CORE=1 RUST_PAGING_CPU=1
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) smoke --iso build/rust-paging-cpu/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-paging-user RUST_CORE=1 RUST_PAGING_CPU=1 USERMODE_SELFTEST=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-paging-user/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode usermode

# Boot the scripted shell at CPL3, authorize one known worker and reap both.
test-rust-shell-qemu:
	$(MAKE) image BUILD=build/r013-shell R013_SHELL_TEST=1 RUST_CORE=1
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) smoke --iso build/r013-shell/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode shell

# Real input in COM1 and optional PS/2, via QEMU injected serial commands.
test-rust-interactive-host:
	CARGO_TARGET_DIR=build/r014-input-host $(CARGO) test \
	    --manifest-path $(RUST_MANIFEST) --offline --features test-interactive

test-rust-interactive-qemu:
	$(MAKE) image BUILD=build/r014-interactive R014_INTERACTIVE_TEST=1 RUST_CORE=1
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) smoke --iso build/r014-interactive/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode interactive --timeout 45

# R014.2 PS/2 IRQ1, ring-3 IF=1, and Limine framebuffer terminal.
test-rust-keyboard-host:
	CARGO_TARGET_DIR=build/r0142-host $(CARGO) test \
	    --manifest-path $(RUST_MANIFEST) --offline --features test-irq-keyboard

test-rust-keyboard-qemu:
	$(MAKE) image BUILD=build/r0142-keyboard R014_IRQ_TEST=1 RUST_CORE=1
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) smoke --iso build/r0142-keyboard/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode keyboard --machine pc --timeout 65

test-rust-default-qemu:
	$(MAKE) image BUILD=build/rust-default-normal RUST_CORE=1
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) smoke --iso build/rust-default-normal/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-default-ring3 USERMODE_SELFTEST=1 RUST_CORE=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-default-ring3/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode usermode

test-rust-integration-qemu:
	$(MAKE) $(RUST_TOOLS_BIN)
	$(MAKE) image BUILD=build/rust-all-normal RUST_BOOT=1 RUST_INTERRUPTS=1 RUST_TIMER=1 RUST_USERLAND=1 RUST_TOOLS=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-all-normal/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-all-ring3 USERMODE_SELFTEST=1 RUST_BOOT=1 RUST_INTERRUPTS=1 RUST_TIMER=1 RUST_USERLAND=1 RUST_TOOLS=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-all-ring3/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode usermode
	$(MAKE) image BUILD=build/rust-all-guard USERFAULT_SELFTEST=1 USERFAULT_KIND=guard RUST_BOOT=1 RUST_INTERRUPTS=1 RUST_TIMER=1 RUST_USERLAND=1 RUST_TOOLS=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-all-guard/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-guard
	$(MAKE) image BUILD=build/rust-all-sched SCHEDULER_SELFTEST=1 RUST_BOOT=1 RUST_INTERRUPTS=1 RUST_TIMER=1 RUST_USERLAND=1 RUST_TOOLS=1
	$(RUST_TOOLS_BIN) smoke --iso build/rust-all-sched/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler

test-rust-main-qemu:
	$(MAKE) image BUILD=build/rust-main-normal RUST_MAIN=1 RUST_BOOT=1 RUST_INTERRUPTS=1
	python3 tools/smoke_boot.py --iso build/rust-main-normal/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-main-ud2 RUST_MAIN=1 RUST_BOOT=1 RUST_INTERRUPTS=1 EXCEPTION_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-main-ud2/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode exception
	$(MAKE) image BUILD=build/rust-main-pf RUST_MAIN=1 RUST_BOOT=1 RUST_INTERRUPTS=1 PAGEFAULT_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-main-pf/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode pagefault
	$(MAKE) image BUILD=build/rust-main-process RUST_MAIN=1 RUST_BOOT=1 RUST_INTERRUPTS=1 PROCESS_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-main-process/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes
	$(MAKE) image BUILD=build/rust-main-sched RUST_MAIN=1 RUST_BOOT=1 RUST_INTERRUPTS=1 SCHEDULER_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-main-sched/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler
	$(MAKE) image BUILD=build/rust-main-guard RUST_MAIN=1 RUST_BOOT=1 RUST_INTERRUPTS=1 USERFAULT_SELFTEST=1 USERFAULT_KIND=guard
	python3 tools/smoke_boot.py --iso build/rust-main-guard/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-guard

test-rust-interrupts-qemu:
	$(MAKE) image BUILD=build/rust-idt-normal RUST_INTERRUPTS=1
	python3 tools/smoke_boot.py --iso build/rust-idt-normal/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-idt-ud2 RUST_INTERRUPTS=1 EXCEPTION_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-idt-ud2/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode exception
	$(MAKE) image BUILD=build/rust-idt-fault RUST_INTERRUPTS=1 PAGEFAULT_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-idt-fault/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode pagefault
	$(MAKE) image BUILD=build/rust-idt-user RUST_INTERRUPTS=1 USERMODE_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-idt-user/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode usermode
	$(MAKE) image BUILD=build/rust-idt-guard RUST_INTERRUPTS=1 USERFAULT_SELFTEST=1 USERFAULT_KIND=guard
	python3 tools/smoke_boot.py --iso build/rust-idt-guard/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-guard
	$(MAKE) image BUILD=build/rust-idt-sched RUST_INTERRUPTS=1 SCHEDULER_SELFTEST=1
	python3 tools/smoke_boot.py --iso build/rust-idt-sched/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler

test-rust-boot-qemu:
	$(MAKE) image BUILD=build/rust-boot-image RUST_BOOT=1
	python3 tools/smoke_boot.py --iso build/rust-boot-image/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-boot-process PROCESS_SELFTEST=1 RUST_BOOT=1
	python3 tools/smoke_boot.py --iso build/rust-boot-process/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes
	$(MAKE) image BUILD=build/rust-boot-fault USERFAULT_SELFTEST=1 USERFAULT_KIND=guard RUST_BOOT=1
	python3 tools/smoke_boot.py --iso build/rust-boot-fault/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-guard

test-rust-boot-staging-qemu:
	$(MAKE) image BUILD=build/rust-boot-staging RUST_CORE=1 RUST_PMM=1 RUST_VMM=1 RUST_USER_IMAGE=1 RUST_BOOT_STAGING=1
	python3 tools/smoke_boot.py --iso build/rust-boot-staging/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-boot-staging-process PROCESS_SELFTEST=1 RUST_CORE=1 RUST_PMM=1 RUST_VMM=1 RUST_USER_IMAGE=1 RUST_BOOT_STAGING=1
	python3 tools/smoke_boot.py --iso build/rust-boot-staging-process/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes

test-rust-runtime-host:
	@mkdir -p build/rust-runtime-host
	CARGO_TARGET_DIR=build/rust-runtime-host/target $(CARGO) build \
	    --manifest-path $(RUST_MANIFEST) --release --offline \
	    --no-default-features --features runtime
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -fno-builtin \
	    -I kernel/include tests/test_rust_memory.c tests/rust_host_personality.c \
	    build/rust-runtime-host/target/release/libindianos_kernel_core.a \
	    -o build/rust-runtime-host/runtime_test
	build/rust-runtime-host/runtime_test

test-rust-runtime-qemu:
	$(MAKE) image BUILD=build/rust-runtime-boot RUST_CORE=1 RUST_RUNTIME=1
	python3 tools/smoke_boot.py --iso build/rust-runtime-boot/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode normal
	$(MAKE) image BUILD=build/rust-runtime-processes PROCESS_SELFTEST=1 RUST_CORE=1 RUST_RUNTIME=1
	python3 tools/smoke_boot.py --iso build/rust-runtime-processes/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes

test-rust-paging-host:
	@mkdir -p build/rust-paging-host
	CARGO_TARGET_DIR=build/rust-paging-host/target $(CARGO) build \
	    --manifest-path $(RUST_MANIFEST) --release --offline \
	    --no-default-features --features paging
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_paging.c tests/rust_host_personality.c \
	    build/rust-paging-host/target/release/libindianos_kernel_core.a \
	    -o build/rust-paging-host/paging_test
	build/rust-paging-host/paging_test

test-rust-paging-qemu:
	$(MAKE) image BUILD=build/rust-paging-processes PROCESS_SELFTEST=1 RUST_CORE=1 RUST_PAGING=1
	python3 tools/smoke_boot.py --iso build/rust-paging-processes/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes
	$(MAKE) image BUILD=build/rust-paging-fault USERFAULT_SELFTEST=1 USERFAULT_KIND=supervisor RUST_CORE=1 RUST_PAGING=1
	python3 tools/smoke_boot.py --iso build/rust-paging-fault/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-supervisor

test-rust-user-image-host:
	@mkdir -p build/rust-user-image-host
	CARGO_TARGET_DIR=build/rust-user-image-host/target $(CARGO) build \
	    --manifest-path $(RUST_MANIFEST) --release --offline \
	    --no-default-features --features user-image
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_user_image.c tests/rust_host_personality.c \
	    build/rust-user-image-host/target/release/libindianos_kernel_core.a \
	    -o build/rust-user-image-host/user_image_test
	build/rust-user-image-host/user_image_test

test-rust-user-image-qemu:
	$(MAKE) image BUILD=build/rust-image-processes PROCESS_SELFTEST=1 RUST_CORE=1 RUST_VMM=1 RUST_USER_IMAGE=1
	python3 tools/smoke_boot.py --iso build/rust-image-processes/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes
	$(MAKE) image BUILD=build/rust-image-scheduler SCHEDULER_SELFTEST=1 RUST_CORE=1 RUST_VMM=1 RUST_USER_IMAGE=1
	python3 tools/smoke_boot.py --iso build/rust-image-scheduler/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler

test-rust-pmm-host:
	@mkdir -p build/rust-pmm-host
	CARGO_TARGET_DIR=build/rust-pmm-host/target $(CARGO) build \
	    --manifest-path $(RUST_MANIFEST) --release --offline \
	    --no-default-features --features pmm
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_pmm.c tests/rust_host_personality.c \
	    build/rust-pmm-host/target/release/libindianos_kernel_core.a \
	    -o build/rust-pmm-host/pmm_test
	build/rust-pmm-host/pmm_test

test-rust-pmm-qemu:
	$(MAKE) image BUILD=build/rust-pmm-processes PROCESS_SELFTEST=1 RUST_CORE=1 RUST_PMM=1
	python3 tools/smoke_boot.py --iso build/rust-pmm-processes/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes
	$(MAKE) image BUILD=build/rust-pmm-scheduler SCHEDULER_SELFTEST=1 RUST_CORE=1 RUST_PMM=1
	python3 tools/smoke_boot.py --iso build/rust-pmm-scheduler/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler

test-rust-vmm-host:
	@mkdir -p build/rust-vmm-host
	CARGO_TARGET_DIR=build/rust-vmm-host/target $(CARGO) build \
	    --manifest-path $(RUST_MANIFEST) --release --offline \
	    --no-default-features --features vmm
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_vmm.c tests/rust_host_personality.c \
	    build/rust-vmm-host/target/release/libindianos_kernel_core.a \
	    -o build/rust-vmm-host/vmm_test
	build/rust-vmm-host/vmm_test

test-rust-vmm-qemu:
	$(MAKE) image BUILD=build/rust-vmm-processes PROCESS_SELFTEST=1 RUST_CORE=1 RUST_VMM=1
	python3 tools/smoke_boot.py --iso build/rust-vmm-processes/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes
	$(MAKE) image BUILD=build/rust-vmm-scheduler SCHEDULER_SELFTEST=1 RUST_CORE=1 RUST_VMM=1
	python3 tools/smoke_boot.py --iso build/rust-vmm-scheduler/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler

test-rust-processes:
	$(MAKE) test-initramfs BUILD=build/rust-processes PROCESS_SELFTEST=1 RUST_CORE=1
	$(MAKE) image BUILD=build/rust-processes PROCESS_SELFTEST=1 RUST_CORE=1
	python3 tools/smoke_boot.py --iso build/rust-processes/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes

test-rust-scheduler:
	$(MAKE) test-initramfs BUILD=build/rust-scheduler SCHEDULER_SELFTEST=1 RUST_CORE=1
	$(MAKE) image BUILD=build/rust-scheduler SCHEDULER_SELFTEST=1 RUST_CORE=1
	python3 tools/smoke_boot.py --iso build/rust-scheduler/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler

$(BUILD)/obj/%.o: kernel/src/%.c $(HEADERS) Makefile
	@mkdir -p $(@D)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD)/obj/paging.o: kernel/arch/x86_64/paging.c $(HEADERS) Makefile
	@mkdir -p $(@D)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD)/obj/timer.o: kernel/arch/x86_64/timer.c $(HEADERS) Makefile
	@mkdir -p $(@D)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD)/obj/user_mode.o: kernel/arch/x86_64/user_mode.c $(HEADERS) Makefile
	@mkdir -p $(@D)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD)/obj/user_entry.o: kernel/arch/x86_64/user_entry.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone \
	    $(if $(filter 1,$(PREEMPT_SELFTEST)),-DINDIANOS_TEST_PREEMPT,) -c $< -o $@

$(BUILD)/obj/interrupts.o: kernel/arch/x86_64/interrupts.c $(HEADERS) Makefile
	@mkdir -p $(@D)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD)/obj/interrupt_entry.o: kernel/arch/x86_64/interrupt_entry.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone -c $< -o $@

$(KERNEL_ELF): $(OBJECTS) kernel/linker.ld Makefile
	@mkdir -p $(@D)
	$(CC) $(LDFLAGS) $(OBJECTS) -o $@
	@readelf -h $@ | grep -q 'Machine:.*Advanced Micro Devices X86-64'
	@echo 'IndianOS: x86-64 ELF kernel compiled.'

USER_ELF := $(BUILD)/userland/demo.elf
USER_OBJ := $(BUILD)/userland/entry.o
WORKER_OBJ := $(BUILD)/userland/worker.o
WORKER_ELF := $(BUILD)/userland/worker.elf
INITRAMFS := $(BUILD)/initramfs.img
ifneq ($(filter 1,$(PROCESS_SELFTEST) $(SCHEDULER_SELFTEST) $(R013_SHELL_TEST) $(R014_INTERACTIVE_TEST)),)
INITRAMFS_EXTRA_DEPS := $(WORKER_ELF)
INITRAMFS_EXTRA_ARGS := --extra-elf $(WORKER_ELF) --extra-name /bin/worker
endif
ifeq ($(R029_DESKTOP_SUITE_TEST),1)
THIRD_ELF := $(BUILD)/userland/terminal.elf
INITRAMFS_EXTRA_DEPS += $(THIRD_ELF)
INITRAMFS_EXTRA_ARGS += --extra2-elf $(THIRD_ELF) --extra2-name /bin/terminal
endif
ifeq ($(DESKTOP_SESSION),1)
# GNU Make command-line and -e environment variables supersede ordinary :=/+=
# assignments. Refuse overrides of derived product inputs rather than reporting
# Desktop while building console services or silently omitting its trusted pin.
DESKTOP_DERIVED_OPTIONS := RUST_FEATURES RUST_INIT_FEATURE RUST_WORKER_FEATURE \
    RUST_THIRD_FEATURE INITRAMFS_EXTRA_ARGS INITRAMFS_EXTRA_DEPS
$(foreach option,$(DESKTOP_DERIVED_OPTIONS),$(if $(filter-out file undefined,$(origin $(option))),$(error DESKTOP_SESSION derives $(option); configure EDITION and documented native options instead)))
DESKTOP_NATIVE_OPTIONS := RUST_CORE RUST_USERLAND RUST_TOOLS RUST_MAIN \
    RUST_USER_RUNTIME RUST_CPU_ENTRY RUST_BOOT RUST_BOOT_PROTOCOL \
    RUST_PAGING RUST_PAGING_CPU RUST_INTERRUPTS RUST_TIMER RUST_PMM \
    RUST_VMM RUST_USER_IMAGE RUST_RUNTIME RUST_BOOT_STAGING
$(foreach option,$(DESKTOP_NATIVE_OPTIONS),$(if $(filter-out x1,x$($(option))),$(error DESKTOP_SESSION requires $(option)=1)))
ifneq ($(strip $(filter test-%,$(RUST_FEATURES))),)
$(error DESKTOP_SESSION cannot be combined with experimental test profiles)
endif
RUST_FEATURES += --features normal-desktop $(if $(filter 1,$(DESKTOP_SLINT_TIMERS)),--features test-slint-session-clock)
THIRD_ELF := $(BUILD)/userland/terminal.elf
FOURTH_ELF := $(BUILD)/userland/compositor.elf
INITRAMFS_EXTRA_DEPS := $(WORKER_ELF) $(THIRD_ELF) $(FOURTH_ELF) $(DESKTOP_VOLUME_CONFIG)
INITRAMFS_EXTRA_ARGS := --extra-elf $(WORKER_ELF) --extra-name /bin/files \
    --extra2-elf $(THIRD_ELF) --extra2-name /bin/terminal \
    --extra3-elf $(FOURTH_ELF) --extra3-name /bin/compositor
ifneq ($(strip $(DESKTOP_VOLUME_CONFIG)),)
INITRAMFS_EXTRA_ARGS += --extra4-elf $(DESKTOP_VOLUME_CONFIG) --extra4-name /etc/desktop-volume
endif
endif

ifeq ($(RUST_USERLAND),1)
# Identical expected serial messages and syscall ABI; no C/assembly
# objects are linked into the Rust native user executable.
ifeq ($(DESKTOP_SESSION),1)
RUST_INIT_FEATURE := desktop-init
RUST_WORKER_FEATURE := desktop-files
RUST_THIRD_FEATURE := desktop-terminal
else ifeq ($(R030_PACKAGE_V1),1)
RUST_INIT_FEATURE := r030-demo-v1
else ifeq ($(R030_PACKAGE_V2),1)
RUST_INIT_FEATURE := r030-demo-v2
else ifeq ($(R031_SUPERVISOR_TEST),1)
RUST_INIT_FEATURE := r031-supervisor-shell
RUST_WORKER_FEATURE := r031-supervisor-files
RUST_THIRD_FEATURE := r031-supervisor-terminal
else ifeq ($(R031_FILES_GUI_TEST),1)
RUST_INIT_FEATURE := r031-files-shell
RUST_WORKER_FEATURE := r031-files-app
RUST_THIRD_FEATURE := r031-files-terminal
else ifeq ($(R031_BOOT_DESKTOP_TEST),1)
RUST_INIT_FEATURE := r031-shell
RUST_WORKER_FEATURE := r031-files
RUST_THIRD_FEATURE := r031-terminal
else ifeq ($(R029_DESKTOP_SUITE_TEST),1)
RUST_INIT_FEATURE := r029-suite-shell
RUST_WORKER_FEATURE := r029-suite-files
RUST_THIRD_FEATURE := r029-suite-terminal
else ifeq ($(R029_FRAME_SERVER_TEST),1)
RUST_INIT_FEATURE := r029-frame-server
RUST_WORKER_FEATURE := r029-frame-client
else ifeq ($(R029_MULTIPROCESS_TEST),1)
RUST_INIT_FEATURE := r029-files
RUST_WORKER_FEATURE := r029-terminal
else ifeq ($(R029_PHYSICAL_TEST),1)
RUST_INIT_FEATURE := r029-physical
else ifeq ($(R029_USERSPACE_TEST),1)
RUST_INIT_FEATURE := r029-client
else ifeq ($(R031_VFS_TEST),1)
RUST_INIT_FEATURE := r031-vfs-init
RUST_WORKER_FEATURE := r031-vfs-worker
else ifeq ($(R030_ONDEVICE_TEST),1)
RUST_INIT_FEATURE := r030-ondevice-init
RUST_WORKER_FEATURE := r030-ondevice-app
else ifeq ($(R026_INTERACTIVE_TEST),1)
RUST_INIT_FEATURE := r026-shell
RUST_WORKER_FEATURE := r026-worker
else ifeq ($(R025_COMPLETE_TEST),1)
RUST_INIT_FEATURE := r025-a
RUST_WORKER_FEATURE := r025-b
else ifeq ($(R025_IPC_TEST),1)
RUST_INIT_FEATURE := ipc-a
RUST_WORKER_FEATURE := ipc-b
else ifeq ($(R014_INTERACTIVE_TEST),1)
RUST_INIT_FEATURE := interactive
RUST_WORKER_FEATURE := worker
else ifeq ($(R013_SHELL_TEST),1)
RUST_INIT_FEATURE := shell
RUST_WORKER_FEATURE := worker
else ifeq ($(USERFAULT_SELFTEST),1)
RUST_INIT_FEATURE := fault-$(USERFAULT_KIND)
else ifeq ($(PREEMPT_SELFTEST),1)
RUST_INIT_FEATURE := preempt-a
RUST_WORKER_FEATURE := preempt-b
else ifeq ($(SCHEDULER_SELFTEST),1)
RUST_INIT_FEATURE := sched-a
RUST_WORKER_FEATURE := sched-b
else ifeq ($(PROCESS_SELFTEST),1)
RUST_INIT_FEATURE := demo
RUST_WORKER_FEATURE := worker
else ifeq ($(USERMODE_SELFTEST),1)
RUST_INIT_FEATURE := demo
else
RUST_INIT_FEATURE :=
# Ordinary Rust boots execute a bounded native PID1 console. Keep every
# negative/experimental profile on its original independently tested route.
ifeq ($(strip $(filter test-%,$(RUST_FEATURES))),)
ifeq ($(RUST_MAIN)$(RUST_USER_RUNTIME),11)
RUST_INIT_FEATURE := normal-init
RUST_FEATURES += --features normal-init
endif
endif
endif
# Native UI modules are nested below src/ui; depending only on src/*.rs
# can reuse a stale ELF after a local UI edit even though Cargo tracks it.
RUST_USER_SOURCES := $(shell find userland/rust/src -type f -name '*.rs' | LC_ALL=C sort)
RUST_APP_FLAGS := -C relocation-model=static -C link-arg=-T$(CURDIR)/userland/demo/linker.ld -C link-arg=--no-pie -C link-arg=-z -C link-arg=max-page-size=0x1000
PREEMPT_FPU_ACCEPTANCE ?= 0
PREEMPT_FPU_FEATURE = $(if $(filter 11,$(PREEMPT_SELFTEST)$(PREEMPT_FPU_ACCEPTANCE)),--features test-preempt-fpu)
DESKTOP_FPU_ACCEPTANCE ?= 0
SLINT_INPUT_FEATURE = $(if $(filter 11,$(DESKTOP_SESSION)$(DESKTOP_SLINT_PROBE)),--features test-slint-panel-input)
SLINT_INPUT_SOURCE = $(if $(SLINT_INPUT_FEATURE),experiments/slint-panel/src/input.rs) $(if $(SLINT_TIMER_FEATURE),experiments/slint-panel/src/clock.rs)
SLINT_TIMER_FEATURE = $(if $(filter 1,$(DESKTOP_SLINT_TIMERS)),--features test-slint-panel-timers)
DESKTOP_FPU_FEATURE = $(if $(filter 11,$(DESKTOP_SESSION)$(DESKTOP_FPU_ACCEPTANCE)),--features test-fpu-context)
DESKTOP_LOCK_ACCEPTANCE ?= 0
DESKTOP_G7_ACCEPTANCE ?= 0
DESKTOP_G6_WRITER_ACCEPTANCE ?= 0
DESKTOP_G6_TWO_WRITERS ?= 0
DESKTOP_LOCK_FEATURE = $(if $(filter 11,$(DESKTOP_SESSION)$(DESKTOP_LOCK_ACCEPTANCE)),--features test-blocking-lock) $(if $(filter 11,$(DESKTOP_SESSION)$(DESKTOP_G7_ACCEPTANCE)),--features test-g7-native-files) $(if $(filter 11,$(DESKTOP_SESSION)$(DESKTOP_G6_WRITER_ACCEPTANCE)),--features test-g6-writer) $(if $(filter 11,$(DESKTOP_SESSION)$(DESKTOP_G6_TWO_WRITERS)),--features test-g6-two-writers)
$(USER_ELF): $(SLINT_INPUT_SOURCE) $(RUST_USER_SOURCES) userland/rust/Cargo.toml userland/rust/Cargo.lock userland/demo/linker.ld Makefile
	@mkdir -p $(@D)
	CARGO_TARGET_DIR=$(BUILD)/rust-user-init-target \
	    RUSTFLAGS="$(RUST_APP_FLAGS)" \
	    $(CARGO) build --manifest-path userland/rust/Cargo.toml \
	    --target x86_64-unknown-none --release --offline --no-default-features \
	    $(if $(RUST_INIT_FEATURE),--features $(RUST_INIT_FEATURE),) $(SLINT_INPUT_FEATURE) $(SLINT_TIMER_FEATURE) $(DESKTOP_FPU_FEATURE) $(DESKTOP_LOCK_FEATURE) $(PREEMPT_FPU_FEATURE)
	cp $(BUILD)/rust-user-init-target/x86_64-unknown-none/release/indianos-user $@
	@readelf -h $@ | grep -q 'Type:.*EXEC'

ifneq ($(filter 1,$(R029_DESKTOP_SUITE_TEST) $(DESKTOP_SESSION)),)
# PID3 shares the same fixed 128-page admission limit. Native Terminal
# and Notes use size optimization plus whole-program LTO to retain space
# for the desktop applications. All instrumented writer images must pass
# the unchanged guard; legacy R029 suite builds retain their old profile.
$(THIRD_ELF): $(RUST_USER_SOURCES) userland/rust/Cargo.toml userland/rust/Cargo.lock userland/demo/linker.ld Makefile $(if $(filter 1,$(DESKTOP_SESSION)),experiments/slint-panel/check_elf.py)
	@mkdir -p $(@D)
	CARGO_TARGET_DIR=$(BUILD)/rust-user-third-target \
	    $(if $(filter 1,$(DESKTOP_SESSION)),CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1) RUSTFLAGS="$(RUST_APP_FLAGS)" \
	    $(CARGO) build --manifest-path userland/rust/Cargo.toml \
	    --target x86_64-unknown-none --release --offline --no-default-features \
	    --features $(RUST_THIRD_FEATURE) $(DESKTOP_FPU_FEATURE) $(DESKTOP_LOCK_FEATURE)
ifeq ($(DESKTOP_SESSION),1)
	python3 experiments/slint-panel/check_elf.py $(BUILD)/rust-user-third-target/x86_64-unknown-none/release/indianos-user --max-pages 128
endif
	cp $(BUILD)/rust-user-third-target/x86_64-unknown-none/release/indianos-user $@
	@readelf -h $@ | grep -q 'Type:.*EXEC'
endif

ifeq ($(DESKTOP_SESSION),1)
ifeq ($(DESKTOP_SLINT_ABOUT),1)
SLINT_ABOUT_DIR := experiments/slint-panel
$(FOURTH_ELF): $(RUST_USER_SOURCES) $(wildcard $(SLINT_ABOUT_DIR)/src/*.rs) $(SLINT_ABOUT_DIR)/about.slint $(SLINT_ABOUT_DIR)/Cargo.toml $(SLINT_ABOUT_DIR)/Cargo.lock $(SLINT_ABOUT_DIR)/build.rs $(SLINT_ABOUT_DIR)/check_elf.py userland/demo/linker.ld Makefile
	@mkdir -p $(@D)
	CARGO_TARGET_DIR=$(BUILD)/rust-slint-about-target \
	    RUSTFLAGS="$(RUST_APP_FLAGS) -C overflow-checks=yes" \
	    cargo +1.96.0 build --manifest-path $(SLINT_ABOUT_DIR)/Cargo.toml \
	    --target x86_64-unknown-none --release --locked --offline --features slint-about --bin indianos-slint-about
	python3 $(SLINT_ABOUT_DIR)/check_elf.py $(BUILD)/rust-slint-about-target/x86_64-unknown-none/release/indianos-slint-about
	cp $(BUILD)/rust-slint-about-target/x86_64-unknown-none/release/indianos-slint-about $@
else
# The native PID4 profile uses size-first z plus whole-program LTO.
# Exact native/host renderer evidence preserves the fixed 128-page limit;
# the opt-in Slint pilot, kernel and other services keep their own profiles.
# This branch is separate from the opt-in Slint compositor above.
$(FOURTH_ELF): $(RUST_USER_SOURCES) userland/rust/Cargo.toml userland/rust/Cargo.lock userland/demo/linker.ld Makefile experiments/slint-panel/check_elf.py
	@mkdir -p $(@D)
	CARGO_TARGET_DIR=$(BUILD)/rust-user-compositor-target \
	    CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 RUSTFLAGS="$(RUST_APP_FLAGS)" \
	    $(CARGO) build --manifest-path userland/rust/Cargo.toml \
	    --target x86_64-unknown-none --release --offline --no-default-features \
	    --features desktop-compositor $(SLINT_INPUT_FEATURE) $(SLINT_TIMER_FEATURE) $(DESKTOP_FPU_FEATURE) $(DESKTOP_LOCK_FEATURE)
	python3 experiments/slint-panel/check_elf.py $(BUILD)/rust-user-compositor-target/x86_64-unknown-none/release/indianos-user --max-pages 128
	cp $(BUILD)/rust-user-compositor-target/x86_64-unknown-none/release/indianos-user $@
	@readelf -h $@ | grep -q 'Type:.*EXEC'
endif
endif

ifeq ($(DESKTOP_SLINT_PROBE),1)
SLINT_PROBE := experiments/slint-panel
SLINT_CARGO := cargo +1.96.0
$(WORKER_ELF): $(wildcard $(SLINT_PROBE)/src/*.rs) $(SLINT_PROBE)/Cargo.toml $(SLINT_PROBE)/Cargo.lock $(SLINT_PROBE)/build.rs $(SLINT_PROBE)/panel.slint $(SLINT_PROBE)/check_elf.py rust/kernel_core/src/pixel_protocol.rs userland/rust/src/ui/shared/files_browser_layout.rs userland/demo/linker.ld Makefile
	@mkdir -p $(@D)
	CARGO_TARGET_DIR=$(BUILD)/rust-slint-panel-target \
	    RUSTFLAGS="$(RUST_APP_FLAGS)" \
	    $(SLINT_CARGO) build --manifest-path $(SLINT_PROBE)/Cargo.toml \
	    --target x86_64-unknown-none --release --locked --offline --bin indianos-slint-panel $(if $(filter 1,$(DESKTOP_SLINT_TIMERS)),--features timed)
	python3 $(SLINT_PROBE)/check_elf.py $(BUILD)/rust-slint-panel-target/x86_64-unknown-none/release/indianos-slint-panel
	cp $(BUILD)/rust-slint-panel-target/x86_64-unknown-none/release/indianos-slint-panel $@
else
# PID2 has a fixed 128-page image+stack admission limit. Keep the complete
# Files app and its instrumented native desktop fixtures at size-first
# optimization, with measured whole-program LTO only for desktop sessions.
# Legacy variants and the opt-in Slint probe keep their existing profile.
# Never increase the boot allowance to accommodate a larger image.
$(WORKER_ELF): $(RUST_USER_SOURCES) userland/rust/Cargo.toml userland/rust/Cargo.lock userland/demo/linker.ld Makefile experiments/slint-panel/check_elf.py
	@mkdir -p $(@D)
	CARGO_TARGET_DIR=$(BUILD)/rust-user-worker-target \
	    CARGO_PROFILE_RELEASE_OPT_LEVEL=z $(if $(filter 1,$(DESKTOP_SESSION)),CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1) RUSTFLAGS="$(RUST_APP_FLAGS)" \
	    $(CARGO) build --manifest-path userland/rust/Cargo.toml \
	    --target x86_64-unknown-none --release --offline --no-default-features \
	    --features $(RUST_WORKER_FEATURE) $(DESKTOP_FPU_FEATURE) $(DESKTOP_LOCK_FEATURE) $(PREEMPT_FPU_FEATURE)
	python3 experiments/slint-panel/check_elf.py $(BUILD)/rust-user-worker-target/x86_64-unknown-none/release/indianos-user --max-pages 128
	cp $(BUILD)/rust-user-worker-target/x86_64-unknown-none/release/indianos-user $@
	@readelf -h $@ | grep -q 'Type:.*EXEC'
endif

else
# The normal ISO retains the inert fixture; only test-usermode replaces it
# with a separate app that uses the draft IndianOS software interrupt ABI.
ifeq ($(USERFAULT_SELFTEST),1)
$(USER_OBJ): userland/demo/fault_entry.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone \
	    $(if $(filter guard,$(USERFAULT_KIND)),-DINDIANOS_TEST_FAULT_GUARD,) \
	    -c $< -o $@
else ifeq ($(PREEMPT_SELFTEST),1)
$(USER_OBJ): userland/demo/preempt_a.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone -c $< -o $@
else ifeq ($(SCHEDULER_SELFTEST),1)
$(USER_OBJ): userland/demo/scheduler_a.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone -c $< -o $@
else ifeq ($(PROCESS_SELFTEST),1)
$(USER_OBJ): userland/demo/ring3_entry.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone -c $< -o $@
else ifeq ($(USERMODE_SELFTEST),1)
$(USER_OBJ): userland/demo/ring3_entry.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone -c $< -o $@
else
$(USER_OBJ): userland/demo/entry.c Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -std=c11 -O2 -ffreestanding \
	    -fno-builtin -fno-pie -fno-pic -fno-stack-protector -mno-red-zone \
	    -c $< -o $@
endif

$(USER_ELF): $(USER_OBJ) userland/demo/linker.ld Makefile
	$(CC) -target x86_64-unknown-none-elf -fuse-ld=lld -nostdlib -static \
	    -Wl,-z,max-page-size=0x1000 -Wl,-z,noexecstack \
	    -Wl,-T,userland/demo/linker.ld $(USER_OBJ) -o $@
	@readelf -h $@ | grep -q 'Type:.*EXEC'

ifeq ($(PREEMPT_SELFTEST),1)
$(WORKER_OBJ): userland/demo/preempt_b.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone -c $< -o $@
else ifeq ($(SCHEDULER_SELFTEST),1)
$(WORKER_OBJ): userland/demo/scheduler_b.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone -c $< -o $@
else
$(WORKER_OBJ): userland/demo/worker_entry.S Makefile
	@mkdir -p $(@D)
	$(CC) -target x86_64-unknown-none-elf -mno-red-zone -c $< -o $@
endif

$(WORKER_ELF): $(WORKER_OBJ) userland/demo/linker.ld Makefile
	$(CC) -target x86_64-unknown-none-elf -fuse-ld=lld -nostdlib -static \
	    -Wl,-z,max-page-size=0x1000 -Wl,-z,noexecstack \
	    -Wl,-T,userland/demo/linker.ld $(WORKER_OBJ) -o $@
	@readelf -h $@ | grep -q 'Type:.*EXEC'

endif # RUST_USERLAND

$(RUST_TOOLS_BIN): $(wildcard tools/rust/src/*.rs) tools/rust/Cargo.toml tools/rust/Cargo.lock Makefile
	CARGO_TARGET_DIR=$(BUILD)/rust-tools-target $(CARGO) build \
	    --manifest-path $(RUST_TOOLS_MANIFEST) --release --offline
	@test -f $@

user-elf: $(USER_ELF)

$(BUILD)/inspect_elf: tests/inspect_elf.c kernel/src/program.c kernel/include/indianos/program.h Makefile
	@mkdir -p $(@D)
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/inspect_elf.c kernel/src/program.c -o $@

test-user-elf: $(USER_ELF) $(BUILD)/inspect_elf
	$(BUILD)/inspect_elf $(USER_ELF)

ifeq ($(RUST_TOOLS),1)
$(INITRAMFS): $(USER_ELF) $(INITRAMFS_EXTRA_DEPS) $(RUST_TOOLS_BIN) Makefile
	$(RUST_TOOLS_BIN) pack --elf $(USER_ELF) --name /bin/init \
	    $(INITRAMFS_EXTRA_ARGS) --output $@
else
$(INITRAMFS): $(USER_ELF) $(INITRAMFS_EXTRA_DEPS) tools/build_initramfs.py Makefile
	python3 tools/build_initramfs.py --elf $(USER_ELF) --name /bin/init \
	    $(INITRAMFS_EXTRA_ARGS) --output $@
endif

initramfs: $(INITRAMFS)

# Append these after source prerequisites so recipes using $< retain their source.
$(OBJECTS) $(KERNEL_ELF) $(USER_OBJ) $(WORKER_OBJ) $(USER_ELF) $(WORKER_ELF) $(THIRD_ELF) $(FOURTH_ELF) $(INITRAMFS) $(ISO): $(BOOT_PROFILE)

ifeq ($(DESKTOP_SESSION),1)
# Run once per invocation before native compilation, including generic image.
# The host validator never chooses, formats or repairs any storage device.
.PHONY: desktop-volume-preflight
desktop-volume-preflight:
	$(CARGO) run --locked --offline --release --manifest-path tools/rust/Cargo.toml --features desktop-volume --bin indianos-desktop-volume -- --check-selection $(call profile_quote,$(DESKTOP_VOLUME_CONFIG))

$(OBJECTS) $(KERNEL_ELF) $(USER_ELF) $(WORKER_ELF) $(THIRD_ELF) $(FOURTH_ELF) $(INITRAMFS) $(ISO): | desktop-volume-preflight
endif

$(BUILD)/inspect_archive: tests/inspect_archive.c kernel/src/initramfs.c kernel/src/program.c $(HEADERS) Makefile
	@mkdir -p $(@D)
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/inspect_archive.c kernel/src/initramfs.c kernel/src/program.c -o $@

test-initramfs: $(INITRAMFS) $(BUILD)/inspect_archive
	$(BUILD)/inspect_archive $(INITRAMFS) $(if $(filter 1,$(PROCESS_SELFTEST) $(SCHEDULER_SELFTEST)),/bin/worker,)

toolchain-check:
	@command -v $(CC) && command -v ld.lld && command -v readelf
	@echo 'Compiler, linker, and ELF reader available.'

$(LIMINE_TARBALL):
	@mkdir -p $(@D)
	curl -fL --retry 3 -o $@.tmp $(LIMINE_URL)
	@printf '%s  %s\n' '$(LIMINE_SHA256)' '$@.tmp' | sha256sum -c -
	@mv $@.tmp $@

$(LIMINE_BINARY)/limine.c: $(LIMINE_TARBALL)
	@mkdir -p $(BUILD)/third_party
	@rm -rf $(LIMINE_BINARY)
	@tar -xzf $(LIMINE_TARBALL) -C $(BUILD)/third_party
	@test -f $@
# Archive timestamps predate the download. Refresh the extracted prerequisite
# so make rebuilds the host utility after replacing its entire directory.
	@touch $@

$(LIMINE_BINARY)/limine: $(LIMINE_BINARY)/limine.c
	$(MAKE) -C $(LIMINE_BINARY) limine

$(ISO): $(KERNEL_ELF) $(INITRAMFS) $(LIMINE_BINARY)/limine $(BOOT_CONFIG)
	@command -v xorriso >/dev/null || (echo 'Missing xorriso: install package xorriso' >&2; exit 1)
	@rm -rf $(ISO_ROOT)
	@mkdir -p $(ISO_ROOT)/boot/limine $(ISO_ROOT)/EFI/BOOT
	@cp $(KERNEL_ELF) $(ISO_ROOT)/boot/indianos.elf
	@cp $(INITRAMFS) $(ISO_ROOT)/boot/initramfs.img
	@cp $(BOOT_CONFIG) $(ISO_ROOT)/boot/limine/limine.conf
	@cp $(LIMINE_BINARY)/limine-bios.sys $(LIMINE_BINARY)/limine-bios-cd.bin \
	    $(LIMINE_BINARY)/limine-uefi-cd.bin $(ISO_ROOT)/boot/limine/
	@cp $(LIMINE_BINARY)/BOOTX64.EFI $(ISO_ROOT)/EFI/BOOT/
	xorriso -as mkisofs -R -r -J -b boot/limine/limine-bios-cd.bin \
	    -no-emul-boot -boot-load-size 4 -boot-info-table \
	    --efi-boot boot/limine/limine-uefi-cd.bin -efi-boot-part \
	    --efi-boot-image --protective-msdos-label $(ISO_ROOT) -o $(ISO)
	$(LIMINE_BINARY)/limine bios-install $(ISO)
	@echo 'Bootable image: $(ISO) (EMULATOR TESTING ONLY)'

image: $(ISO)

# Validate before entering the recursive compilation. A Desktop image can never
# silently omit its selection and fall back to the console personality.
.PHONY: desktop-image
desktop-image:
	@test "$(EDITION)" != console || (echo 'desktop-image conflicts with EDITION=console' >&2; exit 1)
	@test -n "$(DESKTOP_VOLUME_CONFIG)" || (echo 'desktop-image requires DESKTOP_VOLUME_CONFIG=/absolute/path/selection.bin' >&2; exit 1)
	$(MAKE) image BUILD=$(call profile_quote,$(DESKTOP_BUILD)) EDITION=desktop DESKTOP_SESSION=1 DESKTOP_VOLUME_CONFIG=$(call profile_quote,$(abspath $(DESKTOP_VOLUME_CONFIG))) BOOT_CONFIG=boot/limine-desktop.conf

run: $(ISO)
	@test -f "$(OVMF_CODE)" || (echo 'Cannot find OVMF firmware; set OVMF_CODE=/path/to/OVMF_CODE*.fd' >&2; exit 1)
	$(QEMU) -machine q35 -m 512M -drive if=pflash,unit=0,format=raw,file="$(OVMF_CODE)",readonly=on \
	    -cdrom $(ISO) -boot d -serial stdio -monitor none -no-reboot

run-bios: $(ISO)
	$(QEMU) -machine q35 -m 512M -cdrom $(ISO) -boot d -serial stdio -monitor none -no-reboot

test-boot: $(ISO) $(SMOKE_DEPS)
	$(SMOKE) --iso $(ISO) --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

test-exception:
	$(MAKE) image BUILD=build/ud2 EXCEPTION_SELFTEST=1
	$(SMOKE) --iso build/ud2/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode exception

test-pagefault:
	$(MAKE) image BUILD=build/pagefault PAGEFAULT_SELFTEST=1
	$(SMOKE) --iso build/pagefault/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode pagefault

test-shadow:
	$(MAKE) image BUILD=build/shadow PAGING_SWITCH_SELFTEST=1
	$(SMOKE) --iso build/shadow/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode shadow

test-ring3-elf:
	$(MAKE) user-elf BUILD=build/ring3 USERMODE_SELFTEST=1
ifeq ($(RUST_TOOLS),1)
	$(MAKE) $(RUST_TOOLS_BIN)
	$(RUST_TOOLS_BIN) check-elf build/ring3/userland/demo.elf
else
	python3 tools/check_usermode_fixture.py build/ring3/userland/demo.elf
endif
	$(MAKE) test-initramfs BUILD=build/ring3 USERMODE_SELFTEST=1

test-usermode: test-ring3-elf
	$(MAKE) image BUILD=build/ring3 USERMODE_SELFTEST=1
	$(SMOKE) --iso build/ring3/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode usermode

test-userfault-supervisor:
	$(MAKE) image BUILD=build/fault-supervisor USERFAULT_SELFTEST=1 USERFAULT_KIND=supervisor
	$(SMOKE) --iso build/fault-supervisor/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-supervisor

test-userfault-guard:
	$(MAKE) image BUILD=build/fault-guard USERFAULT_SELFTEST=1 USERFAULT_KIND=guard
	$(SMOKE) --iso build/fault-guard/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode fault-guard

test-processes:
	$(MAKE) test-initramfs BUILD=build/processes PROCESS_SELFTEST=1
	$(MAKE) image BUILD=build/processes PROCESS_SELFTEST=1
	$(SMOKE) --iso build/processes/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode processes

test-scheduler:
	$(MAKE) test-initramfs BUILD=build/scheduler SCHEDULER_SELFTEST=1
	$(MAKE) image BUILD=build/scheduler SCHEDULER_SELFTEST=1
	$(SMOKE) --iso build/scheduler/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode scheduler

test-r026-interactive-qemu: $(SMOKE_DEPS)
	$(MAKE) test-initramfs BUILD=build/r026-interactive R026_INTERACTIVE_TEST=1
	$(MAKE) image BUILD=build/r026-interactive R026_INTERACTIVE_TEST=1
	$(SMOKE) --iso build/r026-interactive/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode r026 --timeout 60

test-r025-complete-qemu: $(SMOKE_DEPS)
	$(MAKE) test-initramfs BUILD=build/r025-complete R025_COMPLETE_TEST=1
	$(MAKE) image BUILD=build/r025-complete R025_COMPLETE_TEST=1
	$(SMOKE) --iso build/r025-complete/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode r025 --timeout 40

test-rust-ipc-qemu: $(SMOKE_DEPS)
	$(MAKE) test-initramfs BUILD=build/r025-ipc R025_IPC_TEST=1
	$(MAKE) image BUILD=build/r025-ipc R025_IPC_TEST=1
	$(SMOKE) --iso build/r025-ipc/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode ipc --timeout 35

test-preempt: $(SMOKE_DEPS)
	$(MAKE) test-initramfs BUILD=build/preempt SCHEDULER_SELFTEST=1 PREEMPT_SELFTEST=1
	$(MAKE) image BUILD=build/preempt SCHEDULER_SELFTEST=1 PREEMPT_SELFTEST=1
	$(SMOKE) --iso build/preempt/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --mode preempt --machine pc --timeout 35

test-host:
	@mkdir -p $(BUILD)
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_pmm.c kernel/src/pmm.c -o $(BUILD)/pmm_test
	$(BUILD)/pmm_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_vmm.c kernel/src/vmm.c -o $(BUILD)/vmm_test
	$(BUILD)/vmm_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_paging.c kernel/src/paging_policy.c kernel/src/paging_clone.c -o $(BUILD)/paging_test
	$(BUILD)/paging_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_program.c kernel/src/program.c kernel/src/syscall_abi.c -o $(BUILD)/program_test
	$(BUILD)/program_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_user_image.c kernel/src/program.c kernel/src/initramfs.c \
	    kernel/src/user_image.c kernel/src/user_copy.c kernel/src/vmm.c -o $(BUILD)/user_image_test
	$(BUILD)/user_image_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_user_fault.c kernel/src/user_fault_policy.c -o $(BUILD)/user_fault_test
	$(BUILD)/user_fault_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_process.c kernel/src/process.c -o $(BUILD)/process_test
	$(BUILD)/process_test
	$(CC) -std=c11 -O2 -g -Wall -Wextra -Werror -I kernel/include \
	    tests/test_scheduler.c kernel/src/scheduler.c kernel/src/process.c \
	    -o $(BUILD)/scheduler_test
	$(BUILD)/scheduler_test
	python3 -m unittest discover -s tests -v

clean:
	rm -rf $(BUILD)

# R015: only a disposable temporary disk; never attach a host block device.
.PHONY: test-rust-ata-qemu
.PHONY: test-orbit-ui-qemu
test-orbit-ui-qemu:
	$(MAKE) image BUILD=build/orbit-ui-qemu RUST_CORE=1 ORBIT_UI_PREVIEW=1
	python3 tools/test_r029_user_surfaces_qemu.py --iso build/orbit-ui-qemu/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r029-user-surfaces-qemu

test-r029-user-surfaces-qemu:
	$(MAKE) image BUILD=build/r029-user-surfaces RUST_CORE=1 R029_USERSPACE_TEST=1
	python3 tools/test_r029_user_surfaces_qemu.py --iso build/r029-user-surfaces/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r029-physical-qemu
test-r029-physical-qemu:
	$(MAKE) image BUILD=build/r029-physical RUST_CORE=1 R029_PHYSICAL_TEST=1
	python3 tools/test_r029_physical_qemu.py --iso build/r029-physical/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r029-multiprocess-qemu
test-r029-multiprocess-qemu:
	$(MAKE) image BUILD=build/r029-multiprocess RUST_CORE=1 R029_MULTIPROCESS_TEST=1
	python3 tools/test_r029_multiprocess_qemu.py --iso build/r029-multiprocess/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r029-frame-server-qemu
test-r029-frame-server-qemu:
	$(MAKE) image BUILD=build/r029-frame-server RUST_CORE=1 R029_FRAME_SERVER_TEST=1
	python3 tools/test_r029_frame_server_qemu.py --iso build/r029-frame-server/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r029-desktop-suite-qemu
test-r029-desktop-suite-qemu:
	$(MAKE) image BUILD=build/r029-desktop-suite RUST_CORE=1 R029_DESKTOP_SUITE_TEST=1
	python3 tools/test_r029_desktop_suite_qemu.py --iso build/r029-desktop-suite/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r031-boot-desktop-qemu
test-r031-boot-desktop-qemu:
	$(MAKE) image BUILD=build/r031-boot-desktop RUST_CORE=1 R031_BOOT_DESKTOP_TEST=1
	python3 tools/test_r031_boot_desktop_qemu.py --iso build/r031-boot-desktop/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r031-supervisor-qemu
test-r031-supervisor-qemu:
	$(MAKE) image BUILD=build/r031-supervisor RUST_CORE=1 R031_SUPERVISOR_TEST=1
	python3 tools/test_r031_supervisor_qemu.py --iso build/r031-supervisor/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r030-package-qemu

test-r030-package-qemu:
	python3 -m unittest discover -s tests -p 'test_r030_pkg.py' -v
	python3 tools/test_r030_package_qemu.py --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-m2-disk-exec-qemu
test-m2-disk-exec-qemu:
	$(MAKE) image BUILD=build/m2-disk-exec RUST_CORE=1 M2_DISK_EXEC_TEST=1
	python3 tools/test_m2_disk_exec_qemu.py --iso build/m2-disk-exec/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"
.PHONY: test-r030-ondevice-qemu
test-r030-ondevice-qemu:
	$(MAKE) image BUILD=build/r030-ondevice RUST_CORE=1 R030_ONDEVICE_TEST=1
	python3 tools/test_r030_ondevice_qemu.py --iso build/r030-ondevice/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --worker build/r030-ondevice/userland/worker.elf

.PHONY: test-r031-files-gui-qemu
test-r031-files-gui-qemu:
	$(MAKE) image BUILD=build/r031-files-gui RUST_CORE=1 R031_FILES_GUI_TEST=1
	python3 tools/test_r031_files_gui_qemu.py --iso build/r031-files-gui/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-m1-terminal-host test-m1-terminal-persistence-qemu test-boot-recovery-qemu
test-m1-terminal-host:
	mkdir -p build/m1-terminal-host
	rustc --edition=2021 --test userland/rust/tests/terminal_line.rs -o build/m1-terminal-host/terminal_line
	build/m1-terminal-host/terminal_line

test-m1-terminal-persistence-qemu:
	$(MAKE) image BUILD=build/m1-terminal-persistence RUST_CORE=1 R031_FILES_GUI_TEST=1
	python3 tools/test_m1_terminal_persistence_qemu.py --iso build/m1-terminal-persistence/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

test-boot-recovery-qemu:
	$(MAKE) image BUILD=build/boot-recovery RUST_CORE=1
	python3 tools/test_boot_recovery_qemu.py --iso build/boot-recovery/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r031-vfs-qemu
test-r031-vfs-qemu:
	$(MAKE) image BUILD=build/r031-vfs RUST_CORE=1 R031_VFS_TEST=1
	python3 tools/test_r031_vfs_qemu.py --iso build/r031-vfs/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --worker build/r031-vfs/userland/worker.elf

.PHONY: test-r029-desktop-qemu

test-r029-desktop-qemu:
	$(MAKE) image BUILD=build/r029-desktop RUST_CORE=1 R029_DESKTOP_TEST=1
	python3 tools/test_r029_desktop_qemu.py --iso build/r029-desktop/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r028-network-qemu

test-r028-network-qemu:
	$(MAKE) image BUILD=build/r028-network RUST_CORE=1 R028_NETWORK_TEST=1
	python3 tools/test_r028_network_qemu.py --iso build/r028-network/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r027-durable-qemu

test-r027-durable-qemu:
	$(MAKE) image BUILD=build/r027-durable RUST_CORE=1 R027_DURABLE_TEST=1
	python3 tools/test_r027_reboot_qemu.py --iso build/r027-durable/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

test-rust-ata-qemu:
	$(MAKE) image BUILD=build/r015-ata RUST_CORE=1 R015_ATA_TEST=1
	python3 tools/test_ata_qemu.py --iso build/r015-ata/indianos.iso --qemu "$(QEMU)" --ovmf "$(OVMF_CODE)"

.PHONY: test-normal-init-host test-normal-init-qemu
test-normal-init-host:
	@mkdir -p build/normal-init-host
	rustc --edition=2021 --test userland/rust/tests/bootstrap_line.rs -o build/normal-init-host/bootstrap_line
	build/normal-init-host/bootstrap_line

test-normal-init-qemu:
	$(MAKE) image BUILD=build/normal-init RUST_CORE=1
	python3 tools/test_normal_init_qemu.py --iso build/normal-init/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r114-epoch-qemu
test-r114-epoch-qemu:
	$(MAKE) image BUILD=build/r114-epoch RUST_CORE=1 R114_EPOCH_TEST=1
	python3 tools/test_r114_epoch_qemu.py --iso build/r114-epoch/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)"

.PHONY: test-r118-ap-qemu

# Disposable read-only UEFI QEMU; no host disk and no production AP activation.
test-r118-ap-qemu:
	$(MAKE) image BUILD=build/r118-ap-qemu RUST_CORE=1 R118_AP_ACK_TEST=1
	python3 tools/test_r118_ap_qemu.py --iso build/r118-ap-qemu/indianos.iso --qemu $(QEMU) --ovmf "$(OVMF_CODE)" --serial-log build/r118-ap-qemu/ap.serial.log
