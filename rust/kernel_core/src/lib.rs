//! IndianOS native Rust kernel core, migration slice R001.
//!
//! \`no_std\`, allocation-free process lifecycle, round-robin scheduler and
//! strict fault-origin policy. Existing C/assembly callers use a deliberate
//! \`repr(C)\` ABI. All exported raw-pointer entry points are unsafe because
//! the kernel caller must supply valid, properly aligned, exclusively
//! accessible pointers. This module is NOT a generic userspace FFI surface.
#![cfg_attr(not(any(test, feature = "std")), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

// A production desktop cannot inherit console UART ingress or experimental
// disk provisioning through a manually combined Cargo personality.
#[cfg(all(feature="normal-desktop",any(feature="normal-init",
    feature="test-r031-files-gui",feature="test-r031-boot-desktop",
    feature="test-r031-supervisor",feature="test-r031-vfs",
    feature="test-r030-ondevice",feature="test-r026",feature="test-r025",
    feature="test-interactive",feature="test-shell",feature="test-ipc",
    feature="test-scheduler",feature="test-processes",feature="test-ring3",
    feature="test-r029-desktop",feature="test-r029-userspace",
    feature="test-r029-physical-events",feature="test-r029-multiprocess",
    feature="test-r029-frame-server",feature="test-r029-desktop-suite",
    feature="test-r028-network",feature="test-r027-durable",feature="test-ata-disk",
    feature="test-m2-disk-exec",feature="test-r114-epoch",feature="test-r118-ap-ack",
    feature="test-r041-workspace",feature="test-ud2",feature="test-pagefault",
    feature="test-shadow",feature="test-fault-guard",feature="test-fault-supervisor",
    feature="test-irq-keyboard",feature="test-m2-developer-alpha"
)))]
compile_error!("normal-desktop must be built without console or experimental personalities");

use core::ptr;

#[cfg(feature="orbit-ui-preview")]
mod orbit_ui;
/// Session ribbon metadata: model-only, no privileged phone hardware or restore execution.
pub mod orbit_session;
/// Mobile/tablet screen and input geometry: no device hardware or ARM64 runtime.
pub mod orbit_mobile;
/// R018: 40 bounded developer workstation service operations in five tracks.
/// Host tests and no_std compilation; not separate coding processes.
pub mod workstation_r018;
/// R019: 20 integrated developer-workstation source/service workstreams.
pub mod workstation_r019;
/// R020: 20 tested developer-workstation operations integrated with real RAM VFS, UI and build policy.
pub mod workstation_r020;
/// R021: developer workstation integration, project source tools and safe build/debug workflows.
pub mod workstation_r021;
/// R022: integrated developer workspace with real RAM source operations, release gates and guest smoke.
pub mod workstation_r022;
/// R023: real guest file scaffold/editor/search/terminal APIs and integrated developer acceptance.
pub mod workstation_r023;
/// R024: real RAM file manager, source editor, restricted shell and workstation test integration.
pub mod workstation_r024;
/// R025: twenty kernel-backed developer-workstation source, editor, build and debug workstreams.
pub mod workstation_r025;
/// R026 real file/editor/terminal/build/debug implementation.
pub mod workstation_r026;
/// R027: actual project file, editor, terminal, build, debugger and UI-state operations.
pub mod workstation_r027;
/// R028 kernel-backed file operations, editor, terminal, build, debugger, and preferences.
pub mod workstation_r028;
/// R029 real developer-workstation file, code editing, terminal, build and UI operations.
pub mod workstation_r029;
/// R030: 20 bounded real-file IDE productivity and safety modules.
pub mod workstation_r030;
/// R031: 20 source-file, editor, terminal, build, debug and pane workstreams.
pub mod workstation_r031;
/// R032: twenty integrated native source, project, terminal and IDE services.
pub mod workstation_r032;
/// R033: 20 workstation core source, terminal, debugger and UI safety utilities.
pub mod workstation_r033;
/// R034: twenty integrated developer workstation state and workflow modules.
pub mod workstation_r034;
/// R035: connected native developer workstation file and IDE workflows.
pub mod workstation_r035;
/// R036 connected guest filesystem, editor, terminal, build and debug workflows.
pub mod workstation_r036;
mod syscall;
mod program;
mod initramfs;
pub mod block;
/// Bounded, no-allocation, scheduler-owned IPC primitive (not yet a syscall).
pub mod ipc;
pub mod udp_owner_epoch;
/// Preapproved isolated agent module slots.
pub mod agent_01_fs_extents;
pub mod agent_02_pkg_gate;
pub mod agent_03_cap_epoch;
pub mod agent_04_service_restart;
pub mod agent_05_surface_rect;
pub mod agent_06_ipv4_route;
pub mod agent_07_pci_aperture;
/// Issue #124 HD0: no_std CPU/PCI hardware inventory for installer and boot.
pub mod hardware_inventory;
/// Issue #124 HD1: bounded read-only PCI-to-PCI bridge topology.
pub mod hardware_pcie;
/// ACPI MCFG checksum and bounded PCIe ECAM address parser (no MMIO).
pub mod hardware_mcfg;
/// Issue #124 HD2: fail-closed signed GPU/NPU driver-catalog compatibility.
/// Boot reports candidates only; it never binds drivers without IOMMU/DMA
/// isolation, capabilities, installed binaries and authenticated firmware.
pub mod hardware_driver_policy;
/// Issue #124 HD3A: verified driver-image quarantine and numeric-only
/// resource plans. No DMA/MMIO activation occurs here.
pub mod hardware_driver_stage;
/// Issue #124 HD3B.1: bounded virtio-gpu modern PCI capability discovery
/// and 2D command protocol. Real DMA virtqueues remain separately gated.
pub mod hardware_virtio_gpu;
/// HD3B.2: numeric split virtqueue ownership, IOMMU-domain and geometry gates.
/// Staging only: never enables hardware, DMA or BAR mapping.
pub mod hardware_virtio_queue;
/// HD3B.3: mock split-virtqueue wire serialization and validated completions.
/// No hardware transport or memory mapping is enabled.
pub mod hardware_virtio_split;
/// HD3B.4: bounded virtio-GPU command authorization (no hardware transport).
pub mod hardware_gpu_control_policy;
/// HD3B.5: mandatory 2D command policy before mock split-queue encoding.
/// Software staging only; physical DMA/PCI and GPU acceleration remain off.
pub mod hardware_gpu_guarded_queue;
pub mod agent_08_boot_slot;
pub mod r114_boot_epoch;
pub mod agent_09_ci_policy;
pub mod agent_10_app_policy;
/// Bounded per-process resource capability grants.
pub mod capability;
/// Allocation-free VFS path validation and canonicalization.
pub mod vfs_path;
/// Allocation-free process event FIFO and teardown cleanup.
pub mod process_events;
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
mod process_wait;
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
mod lock_wait;
/// Bounded atomic exit/fault retirement across three kernel-local policy tables.
/// Scheduler, socket table, IRQ and SMP integration remain separately gated.
pub mod process_retirement_txn;
pub mod retirement_gate;
/// R134 nonblocking per-NIC RX admission and explicit DMA quiescence boundary.
pub mod nic_rx_fence;
/// R131 exact-generation one-AP release/acquire rendezvous (not APIC IPI).
pub mod smp_lifecycle_fence;
#[cfg(any(feature="normal-desktop",feature="test-r118-ap-ack"))]
mod tlb;
#[cfg(feature="test-r118-ap-ack")]
mod tlb_probe;
// M1: authenticated ring3-service policy using the already implemented
// checksummed, sector-backed HierVfs; host remount integration acceptance.
// Does not enable formatting or physical-device access in ordinary boot.
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
pub mod m1_input;
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
pub mod m1_partition;
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
pub mod m1_persistent_terminal;
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
pub mod m1_persistent_desktop;
/// R019: real durable source editor service, guarded by M1 auth and volume generations.
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
pub mod m1_disk_editor;
/// R019 WS01/WS03: authenticated project tree over durable HierVfs.
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
pub mod m1_project_workspace;
// M2 Developer Alpha integrated host-testable foundations. The guest must
// wire actual network, signature-verifier, ELF loader and UI services later.
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_sdk;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_elf;
// SHA-256 is dependency-free no_std and also authenticates R114 boot recovery.
pub mod m2_sha256;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_blob_store;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_bundle_manifest;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_large_launch;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_manifest;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_consent;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_trust;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_ed25519;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_trust_policy;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_boot_trust;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_syscall_guard;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_inventory;
// The strict M2 DNS parser is also used by the real R028 guest NIC path.
// Keep it available in the freestanding build without enabling M2 SDK crypto.
pub mod m2_network;
#[cfg(feature="test-m2-developer-alpha")]
pub mod m2_store;
// Ring-3 image staging uses the existing PMM/VMM user-image loader,
// and is deliberately compiled only when that real loader is enabled.
#[cfg(all(feature="test-m2-developer-alpha",feature="user-image"))]
pub mod m2_launch;
#[cfg(all(feature="test-m2-disk-exec",target_arch="x86_64",target_os="none"))]
pub mod m2_guest_qemu;
// R041 Batch 7: real allocation-free RAM file data and an interactive
// authenticated Files/Terminal workspace. Persistent media and a full
// ring3 compositor require separate QEMU/hardware acceptance.
pub mod batch7_ramfs;
pub mod batch7_terminal;
pub mod batch7_workspace;
#[cfg(test)]
mod batch7_acceptance;
// R040 Batch 6: stronger integrated policies for tasks 2 through 25.
// Full drivers, live compositor/syscalls, hardware boot and compatibility
// runtimes are explicitly NOT implemented by these host-tested adapters.
pub mod batch6_boot;
pub mod batch6_surface;
pub mod batch6_security;
pub mod batch6_storage;
pub mod batch6_network;
pub mod batch6_recovery;
pub mod batch6_devices;
pub mod batch6_apps;
pub mod batch6_release;
#[cfg(test)]
mod batch6_acceptance;
// R039 Batch 5: authenticated integration adapters across tasks 2–25.
// Kernel/driver/UI backends and actual cross-platform runtimes remain separate.
pub mod batch5_session;
pub mod batch5_vfs;
pub mod batch5_installer;
pub mod batch5_network;
pub mod batch5_devices;
pub mod batch5_compat;
pub mod batch5_release;
pub mod batch5_accessibility;
#[cfg(test)]
mod batch5_acceptance;
// R038 bounded AI catalog, software-compatibility and release safety.
pub mod batch4_ai_catalog;
pub mod batch4_approval;
pub mod batch4_signature;
pub mod batch4_rollback;
pub mod batch4_linux_abi;
pub mod batch4_windows_pe;
pub mod batch4_android;
pub mod batch4_macos_policy;
pub mod batch4_performance;
pub mod batch4_release;
#[cfg(test)]
mod batch4_acceptance;
// R037 bounded hardware, networking and security validation scaffolding.
pub mod batch3_driver_isolation;
pub mod batch3_ahci;
pub mod batch3_nvme;
pub mod batch3_virtio;
pub mod batch3_acpi;
pub mod batch3_network_security;
pub mod batch3_updates;
pub mod batch3_crashlog;
pub mod batch3_hardware_matrix;
pub mod batch3_security_audit;
#[cfg(test)]
mod batch3_acceptance;
// R036 Batch 2: bounded user-facing desktop and init foundations.
// Exported policy APIs; live ring-3 service integration is a later milestone.
pub mod batch2_init;
pub mod batch2_launcher;
pub mod batch2_events;
pub mod batch2_windows;
pub mod batch2_keyboard;
pub mod batch2_terminal;
pub mod batch2_files;
pub mod batch2_installer;
pub mod batch2_settings;
pub mod batch2_gui_qa;
#[cfg(test)]
mod batch2_acceptance;
pub mod tinyfs;
/// R027 opt-in checksummed copy-on-write persistent sector filesystem.
pub mod durablefs;
pub mod fs_permissions;
#[cfg(any(feature="test-r030-ondevice",feature="normal-desktop"))]
pub mod r030_ondevice;
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
pub mod hier_vfs;
#[cfg(any(feature="test-r031-vfs",feature="normal-desktop"))]
pub mod fs_handles;
/// Security milestone S0: immutable system namespaces and bounded
/// write bursts for the existing process file-handle ABI.
pub mod fs_write_guard;
/// R028 strict allocator-free Ethernet/IPv4 and protocol demo.
pub mod network;
// Legacy virtio PCI DMA depends on PMM, Limine HHDM and a real x86 ring-0
// kernel. Keep it OUT of host-side C ABI archives: those link without any
// kernel boot/PMM externs. R028 QEMU enables it explicitly.
#[cfg(all(target_arch="x86_64", feature="test-r028-network"))]
pub mod virtio_net;
#[cfg(feature="test-r136-nic-irq")]
mod nic_interrupt;
/// Authenticated process IPC and bounded RAM filesystem service (R025).
pub mod r025_services;
pub mod quantum;
pub mod quantum_circuit;
pub mod quantum_protocol;
pub mod quantum_queue;
pub mod quantum_service;
pub mod ai_inference;
pub mod quantum_abi;
pub mod quantum_dispatch;
pub mod desktop;
#[cfg(any(feature="test-r029-userspace",feature="normal-desktop"))]
pub mod gui_protocol;
pub mod pixel_protocol;
#[cfg(feature="normal-desktop")]
mod desktop_firmware;
#[cfg(feature="normal-desktop")]
mod compositor_pixels;
#[cfg(feature="normal-desktop")]
mod kernel_buffer;
#[cfg(feature="normal-desktop")]
mod kernel_heap;
#[cfg(feature="normal-desktop")]
mod kernel_arena;
#[cfg(feature="normal-desktop")]
mod zero_page;
#[cfg(any(feature="normal-desktop",all(feature="preempt",feature="cpu-entry")))]
mod fpu_context;
/// R029.1 authenticated per-process window grants and bounded event queue.
pub mod gui_broker;
#[cfg(feature="test-r031-supervisor")]
pub mod service_supervisor;
#[cfg(any(feature="test-r029-desktop",feature="normal-desktop"))]
mod gui;
#[cfg(any(feature="test-r029-desktop",feature="normal-desktop"))]
mod ps2_mouse;
#[cfg(target_arch = "x86_64")]
pub mod ata_pio;
#[cfg(feature = "vmm")]
mod vmm;
#[cfg(feature = "pmm")]
mod pmm;
#[cfg(feature = "user-image")]
mod user_image;
#[cfg(feature = "paging")]
mod paging;
#[cfg(feature = "paging-cpu")]
mod paging_cpu;
#[cfg(feature = "user-runtime")]
mod user_runtime;
#[cfg(any(any(feature = "test-interactive",feature="normal-desktop"),feature="normal-init"))]
mod input;
#[cfg(any(feature = "test-irq-keyboard", any(feature="test-r029-desktop",feature="normal-desktop")))]
mod console;
#[cfg(feature = "runtime")]
mod runtime;
#[cfg(feature = "boot-staging")]
mod boot_staging;
#[cfg(feature = "boot")]
mod boot;
#[cfg(feature = "interrupts")]
mod interrupts;
#[cfg(feature = "timer")]
mod timer;
#[cfg(feature = "kernel-main")]
mod kernel_main;
#[cfg(feature = "limine-requests")]
mod limine_requests;
#[cfg(all(target_arch = "x86_64", feature = "cpu-entry", not(any(test, feature = "std"))))]
mod cpu_entry;

pub const MAX_PROCESSES: usize = 4;
pub const MAX_DISPATCHES: u32 = if cfg!(feature="normal-desktop") { u32::MAX }
    else if cfg!(feature = "preempt") { 2048 }
    else if cfg!(feature = "test-r031-files-gui") { 256 } else { 32 };

const EMPTY: i32 = 0;
const NEW: i32 = 1;
const READY: i32 = 2;
const RUNNING: i32 = 3;
const EXITED: i32 = 4;
const FAULTED: i32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Process {
    pub pid: u32,
    pub state: i32, // C enum (int). Reject invalid values rather than UB.
    pub address_space_root: u64,
    pub exit_status: u64,
    pub fault_vector: u64,
    pub fault_error: u64,
    pub fault_address: u64,
    pub resources_reclaimed: bool,
}

impl Process {
    pub const fn empty() -> Self {
        Self {
            pid: 0, state: EMPTY, address_space_root: 0, exit_status: 0,
            fault_vector: 0, fault_error: 0, fault_address: 0,
            resources_reclaimed: false,
        }
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct ProcessTable {
    pub slots: [Process; MAX_PROCESSES],
    pub count: u32,
    pub next_pid: u32,
}

impl ProcessTable {
    pub const fn empty() -> Self {
        Self { slots: [Process::empty(); MAX_PROCESSES], count: 0, next_pid: 1 }
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct Scheduler {
    pub table: *mut ProcessTable,
    pub cursor: u32,
    pub dispatch_count: u32,
    pub yield_count: u32,
    pub tick_count: u64,
}

impl Scheduler {
    pub const fn empty() -> Self {
        Self {
            table: ptr::null_mut(), cursor: 0, dispatch_count: 0,
            yield_count: 0, tick_count: 0,
        }
    }
}

/// # Safety
/// Caller passes either NULL or a writable pointer to an aligned ProcessTable.
/// The table need not be initialized before this call.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_table_init(table: *mut ProcessTable) -> bool {
    if table.is_null() { return false; }
    unsafe { ptr::write(table, ProcessTable::empty()); }
    true
}

/// # Safety
/// \`table\` is either NULL or points to a valid, exclusively borrowed table.
/// Returned process pointers are invalid after table reinitialization.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_create(table: *mut ProcessTable) -> *mut Process {
    let Some(t) = (unsafe { table.as_mut() }) else { return ptr::null_mut(); };
    if t.next_pid == 0 || t.count as usize >= MAX_PROCESSES {
        return ptr::null_mut();
    }
    let index = t.count as usize;
    t.slots[index] = Process {
        pid: t.next_pid, state: NEW, ..Process::empty()
    };
    t.count += 1;
    t.next_pid = t.next_pid.wrapping_add(1);
    &mut t.slots[index]
}

/// # Safety
/// \`p\` is NULL or an exclusive, aligned pointer to a live PCB.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_ready(p: *mut Process) -> bool {
    let Some(p) = (unsafe { p.as_mut() }) else { return false; };
    if p.pid == 0 || p.state != NEW { return false; }
    p.state = READY;
    true
}

/// # Safety
/// \`p\` is NULL or an exclusive, aligned pointer to a live PCB.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_bind(p: *mut Process, root: u64) -> bool {
    let Some(p) = (unsafe { p.as_mut() }) else { return false; };
    if p.pid == 0 || p.state != READY || p.address_space_root != 0 ||
        p.resources_reclaimed || root == 0 || (root & 4095) != 0 {
        return false;
    }
    p.address_space_root = root;
    true
}

/// # Safety
/// \`p\` is NULL or an exclusive, aligned pointer to a live PCB.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_start(p: *mut Process, root: u64) -> bool {
    let Some(p) = (unsafe { p.as_mut() }) else { return false; };
    if p.pid == 0 || p.state != READY || root == 0 ||
        root & 4095 != 0 || p.resources_reclaimed ||
        (p.address_space_root != 0 && p.address_space_root != root) {
        return false;
    }
    p.state = RUNNING;
    p.address_space_root = root;
    true
}

/// # Safety
/// \`p\` is NULL or an exclusive, aligned pointer to a live PCB.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_pause(p: *mut Process) -> bool {
    let Some(p) = (unsafe { p.as_mut() }) else { return false; };
    if p.pid == 0 || p.state != RUNNING || p.address_space_root == 0 ||
        p.resources_reclaimed { return false; }
    p.state = READY;
    true
}

/// # Safety
/// \`p\` is NULL or an exclusive, aligned pointer to a live PCB.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_resume(p: *mut Process) -> bool {
    let Some(p) = (unsafe { p.as_mut() }) else { return false; };
    if p.pid == 0 || p.state != READY || p.address_space_root == 0 ||
        p.resources_reclaimed { return false; }
    p.state = RUNNING;
    true
}

/// # Safety
/// \`p\` is NULL or an exclusive, aligned pointer to a live PCB.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_exit(p: *mut Process, status: u64) -> bool {
    let Some(p) = (unsafe { p.as_mut() }) else { return false; };
    if p.state != RUNNING || p.address_space_root == 0 { return false; }
    p.state = EXITED;
    p.exit_status = status;
    true
}

/// # Safety
/// \`p\` is NULL or an exclusive, aligned pointer to a live PCB.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_fault(
    p: *mut Process, status: u64, vector: u64, error: u64, address: u64
) -> bool {
    let Some(p) = (unsafe { p.as_mut() }) else { return false; };
    // Exception vector zero is the architectural divide error (#DE), not an
    // absent fault. Vectors 32 and above belong to interrupt dispatch instead.
    if p.state != RUNNING || p.address_space_root == 0 || vector > 31 { return false; }
    p.state = FAULTED;
    p.exit_status = status;
    p.fault_vector = vector;
    p.fault_error = error;
    p.fault_address = address;
    true
}

/// # Safety
/// The caller has ALREADY restored kernel CR3 and freed the process's
/// physical allocations. This records ownership release; it never frees.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_reap(p: *mut Process) -> bool {
    let Some(p) = (unsafe { p.as_mut() }) else { return false; };
    if (p.state != EXITED && p.state != FAULTED) ||
        p.resources_reclaimed || p.address_space_root == 0 { return false; }
    p.address_space_root = 0;
    p.resources_reclaimed = true;
    true
}

/// # Safety
/// \`p\` is NULL or a valid, readable aligned PCB.
#[no_mangle]
pub unsafe extern "C" fn indianos_process_success(p: *const Process) -> bool {
    let Some(p) = (unsafe { p.as_ref() }) else { return false; };
    p.pid != 0 && p.state == EXITED && p.exit_status == 0 &&
        p.fault_vector == 0 && p.address_space_root == 0 &&
        p.resources_reclaimed
}

/// # Safety
/// The table is exclusively borrowed through \`scheduler\` or NULL; the
/// argument may be an uninitialized writable Scheduler.
#[no_mangle]
pub unsafe extern "C" fn indianos_scheduler_init(
    scheduler: *mut Scheduler, table: *mut ProcessTable
) -> bool {
    if scheduler.is_null() || table.is_null() { return false; }
    let t = unsafe { &*table };
    if t.count == 0 || t.count as usize > MAX_PROCESSES { return false; }
    unsafe { ptr::write(scheduler, Scheduler { table, ..Scheduler::empty() }); }
    true
}

/// # Safety
/// \`s\` and its embedded table pointer must refer to valid, distinct kernel
/// objects that are not being concurrently mutated on another CPU.
#[no_mangle]
pub unsafe extern "C" fn indianos_scheduler_next(s: *mut Scheduler) -> *mut Process {
    unsafe{scheduler_next_matching(s, |_| true)}
}

/// Select eligible READY processes without charging dispatch budget for
/// sleeping continuations. Same pointer/exclusion contract as the C entry.
pub(crate) unsafe fn scheduler_next_matching(
    s:*mut Scheduler,mut eligible:impl FnMut(&Process)->bool
)->*mut Process{
    let Some(s) = (unsafe { s.as_mut() }) else { return ptr::null_mut(); };
    let Some(table) = (unsafe { s.table.as_mut() }) else { return ptr::null_mut(); };
    let count = table.count as usize;
    if count == 0 || count > MAX_PROCESSES || s.dispatch_count >= MAX_DISPATCHES {
        return ptr::null_mut();
    }
    for offset in 0..count {
        let index = (s.cursor as usize + offset) % count;
        let p = &mut table.slots[index];
        if p.pid != 0 && p.state == READY &&
            p.address_space_root != 0 && !p.resources_reclaimed && eligible(p) {
            s.cursor = ((index + 1) % count) as u32;
            s.dispatch_count += 1;
            return p;
        }
    }
    ptr::null_mut()
}

/// # Safety
/// \`p\` must refer to an actual PCB slot in \`s.table\`; the kernel provides
/// exclusive mutable access to both objects for this operation.
#[no_mangle]
pub unsafe extern "C" fn indianos_scheduler_yield(
    s: *mut Scheduler, p: *mut Process
) -> bool {
    if p.is_null() { return false; }
    let Some(s) = (unsafe { s.as_mut() }) else { return false; };
    let Some(table) = (unsafe { s.table.as_mut() }) else { return false; };
    if table.count as usize > MAX_PROCESSES { return false; }
    // Validate slot membership BEFORE dereferencing an untrusted address.
    let found = table.slots[..table.count as usize].iter().any(
        |slot| ptr::eq(slot as *const Process, p as *const Process)
    );
    if !found { return false; }
    let success = unsafe { indianos_process_pause(p) };
    if success { s.yield_count = s.yield_count.wrapping_add(1); }
    success
}

/// # Safety
/// \`s\` is NULL or a valid, exclusively writable Scheduler pointer.
#[no_mangle]
pub unsafe extern "C" fn indianos_scheduler_account_tick(s: *mut Scheduler) {
    if let Some(s) = unsafe { s.as_mut() } {
        s.tick_count = s.tick_count.saturating_add(1);
    }
}

/// # Safety
/// \`s\` and its table pointer must be valid and readable (or NULL).
#[no_mangle]
pub unsafe extern "C" fn indianos_scheduler_all_terminal(s: *const Scheduler) -> bool {
    let Some(s) = (unsafe { s.as_ref() }) else { return false; };
    let Some(t) = (unsafe { s.table.as_ref() }) else { return false; };
    if t.count == 0 || t.count as usize > MAX_PROCESSES { return false; }
    t.slots[..t.count as usize].iter().all(|p| {
        p.pid != 0 && (p.state == EXITED || p.state == FAULTED) &&
            p.resources_reclaimed
    })
}

/// The IDT dispatcher calls this as a last-chance policy check.
#[no_mangle]
pub extern "C" fn indianos_user_fault_eligible(
    vector: u64, cs: u64, error_code: u64, active: bool
) -> bool {
    if !active || cs != 0x2b { return false; }
    match vector {
        14 => (error_code & 0x8) == 0,
        13 | 6 => true,
        _ => false,
    }
}

#[cfg(all(not(test), not(feature = "std")))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop { core::hint::spin_loop(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{align_of, size_of, offset_of};

    #[test]
    fn stable_c_layout() {
        assert_eq!(size_of::<Process>(), 56);
        assert_eq!(align_of::<Process>(), 8);
        assert_eq!(offset_of!(Process, address_space_root), 8);
        assert_eq!(offset_of!(Process, resources_reclaimed), 48);
        assert_eq!(size_of::<ProcessTable>(), 232);
        assert_eq!(size_of::<Scheduler>(), 32);
        assert_eq!(offset_of!(Scheduler, tick_count), 24);
    }

    #[test]
    fn fault_policy_never_recovers_kernel() {
        assert!(indianos_user_fault_eligible(14, 0x2b, 4, true));
        assert!(!indianos_user_fault_eligible(14, 0x08, 4, true));
        assert!(!indianos_user_fault_eligible(14, 0x2b, 12, true));
        assert!(!indianos_user_fault_eligible(14, 0x2b, 4, false));
        assert!(indianos_user_fault_eligible(13, 0x2b, 0, true));
    }

    #[test]
    fn alternating_processes_cannot_reuse_roots_or_ids() {
        let mut table = ProcessTable::empty();
        unsafe {
            assert!(indianos_process_table_init(&mut table));
            let a = indianos_process_create(&mut table);
            let b = indianos_process_create(&mut table);
            assert_eq!((*a).pid, 1);
            assert_eq!((*b).pid, 2);
            assert!(!indianos_process_start(a, 0));
            assert!(indianos_process_ready(a));
            assert!(indianos_process_ready(b));
            assert!(indianos_process_bind(a, 0x1000));
            assert!(indianos_process_bind(b, 0x2000));
            let mut scheduler = Scheduler::empty();
            assert!(indianos_scheduler_init(&mut scheduler, &mut table));
            assert_eq!(indianos_scheduler_next(&mut scheduler), a);
            assert!(indianos_process_start(a, 0x1000));
            assert!(indianos_scheduler_yield(&mut scheduler, a));
            assert_eq!(indianos_scheduler_next(&mut scheduler), b);
            assert!(indianos_process_start(b, 0x2000));
            assert!(indianos_scheduler_yield(&mut scheduler, b));
            assert_eq!(indianos_scheduler_next(&mut scheduler), a);
            assert!(indianos_process_resume(a));
            assert!(indianos_process_exit(a, 0));
            assert!(!indianos_process_success(a));
            assert!(indianos_process_reap(a));
            assert!(indianos_process_success(a));
            assert_eq!(indianos_scheduler_next(&mut scheduler), b);
            assert!(indianos_process_resume(b));
            assert!(indianos_process_fault(b, 0x10e, 14, 4, 0x4000));
            assert!(indianos_process_reap(b));
            assert!(indianos_scheduler_all_terminal(&scheduler));
            assert!(!indianos_process_success(b));
            assert_eq!(scheduler.yield_count, 2);
            assert_eq!(scheduler.dispatch_count, 4);
        }
    }

    #[test]
    fn scheduler_sleep_filter_preserves_round_robin_and_exact_dispatch_bound(){
        let mut table=ProcessTable::empty();
        unsafe{
            indianos_process_table_init(&mut table);
            let a=indianos_process_create(&mut table);let b=indianos_process_create(&mut table);
            for (process,root) in [(a,0x1000),(b,0x2000)]{
                assert!(indianos_process_ready(process));assert!(indianos_process_bind(process,root));
            }
            let mut scheduler=Scheduler::empty();assert!(indianos_scheduler_init(&mut scheduler,&mut table));
            assert!(scheduler_next_matching(&mut scheduler,|_|false).is_null());
            assert_eq!((scheduler.dispatch_count,scheduler.cursor,scheduler.tick_count),(0,0,0));
            assert_eq!(scheduler_next_matching(&mut scheduler,|p|p.pid==2),b);
            assert_eq!(scheduler_next_matching(&mut scheduler,|_|true),a);
            if cfg!(feature="normal-desktop"){
                // Exercise the checked boundary without billions of dispatches.
                scheduler.dispatch_count=MAX_DISPATCHES-2;
                for _ in 0..2{assert!(!indianos_scheduler_next(&mut scheduler).is_null());}
            }else{
                for _ in 2..MAX_DISPATCHES{assert!(!indianos_scheduler_next(&mut scheduler).is_null());}
            }
            assert_eq!(scheduler.dispatch_count,MAX_DISPATCHES);
            assert!(indianos_scheduler_next(&mut scheduler).is_null());
            assert_eq!(scheduler.dispatch_count,MAX_DISPATCHES);
            let expected=if cfg!(feature="normal-desktop"){u32::MAX}
                else if cfg!(feature="preempt"){2048}
                else if cfg!(feature="test-r031-files-gui"){256}else{32};
            assert_eq!(MAX_DISPATCHES,expected);
        }
    }

    #[test]
    fn table_capacity_and_tick_saturation() {
        let mut table = ProcessTable::empty();
        unsafe {
            assert!(indianos_process_table_init(&mut table));
            for expected in 1..=4 {
                let p = indianos_process_create(&mut table);
                assert!(!p.is_null());
                assert_eq!((*p).pid, expected);
            }
            assert!(indianos_process_create(&mut table).is_null());
            let mut scheduler = Scheduler {
                table: &mut table, tick_count: u64::MAX,
                ..Scheduler::empty()
            };
            indianos_scheduler_account_tick(&mut scheduler);
            assert_eq!(scheduler.tick_count, u64::MAX);
        }
    }
}
