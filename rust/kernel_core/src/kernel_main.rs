//! Freestanding Rust-owned Limine kernel entry and milestone orchestration.
//!
//! Limine enters long mode with a valid kernel stack. No heap or libc.
//! All CPU-bound hardware interrupt entry stubs remain external assembly.
//! Feature flags keep every existing QEMU negative and ring-3 test distinct.
use core::{arch::asm,ffi::{c_char,c_void},ptr};
use crate::{Process,ProcessTable,indianos_process_table_init,
            indianos_process_create,indianos_process_success};
use crate::boot::Region;
use crate::paging::CpuState;
unsafe extern "C" {
    fn serial_init();
    fn serial_write(message:*const c_char);
    fn boot_validate()->bool;
    fn boot_draw_status();
    fn boot_initramfs_file(name:*const c_char,data:*mut *const u8,size:*mut usize)->bool;
    fn boot_memory_region_count()->u64;
    fn boot_memory_region_at(index:u64,out:*mut Region,context:*mut c_void)->bool;
    fn x86_64_exceptions_init()->bool;
    fn pmm_initialize(count:u64,callback:Option<unsafe extern "C" fn(u64,*mut Region,*mut c_void)->bool>,context:*mut c_void)->bool;
    fn pmm_self_test()->bool;
    fn vmm_boot_self_test()->bool;
    fn x86_64_paging_detect(state:*mut CpuState)->bool;
    fn paging_preflight(state:*const CpuState)->bool;
    fn x86_64_paging_shadow_switch_test()->bool;
    fn indianos_program_self_test()->bool;
    fn indianos_syscall_self_test()->bool;
    fn user_image_boot_stage_test(elf:*const u8,size:usize)->bool;
    fn x86_64_user_demo_run(elf:*const u8,size:usize)->bool;
    fn x86_64_user_process_run(process:*mut Process,elf:*const u8,size:usize)->bool;
    fn x86_64_m009_schedule_run(a:*const u8,asize:usize,b:*const u8,bsize:usize)->bool;
    #[cfg(feature="test-r029-desktop-suite")]
    fn x86_64_r029_desktop_suite_run(a:*const u8,al:usize,b:*const u8,bl:usize,c:*const u8,cl:usize)->bool;
    #[cfg(feature="normal-desktop")]
    fn x86_64_desktop_session_run(a:*const u8,al:usize,b:*const u8,bl:usize,
        c:*const u8,cl:usize,d:*const u8,dl:usize)->bool;
    #[cfg(feature="test-shell")]
    fn indianos_r013_take_worker_request()->bool;
}
fn log(msg:&'static [u8]){
    unsafe{serial_write(msg.as_ptr().cast())};
}
#[inline(never)]
fn halt()->!{
    loop{unsafe{asm!("cli; hlt",options(nostack,nomem))}}
}
fn need(ok:bool,message:&'static [u8]){
    if !ok{log(message);halt()}
}
// Recovery deliberately offers no disk, memory, process or retry commands.
// In particular, failed image staging must not be retried over uncertain state.
const RECOVERY_LINE_BYTES:usize=32;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum RecoveryCommand{Help,Status,Halt,Unknown,Rejected}
struct RecoveryLine{
    bytes:[u8;RECOVERY_LINE_BYTES],len:usize,rejected:bool,after_cr:bool,
}
impl RecoveryLine{
    const fn new()->Self{
        Self{bytes:[0;RECOVERY_LINE_BYTES],len:0,rejected:false,after_cr:false}
    }
    fn feed(&mut self,byte:u8)->Option<RecoveryCommand>{
        if byte==b'\n'&&self.after_cr{self.after_cr=false;return None;}
        self.after_cr=byte==b'\r';
        if matches!(byte,b'\r'|b'\n'){
            let result=if self.rejected{Some(RecoveryCommand::Rejected)}else{
                match core::str::from_utf8(&self.bytes[..self.len]).unwrap().trim(){
                    ""=>None,"help"=>Some(RecoveryCommand::Help),
                    "status"=>Some(RecoveryCommand::Status),
                    "halt"=>Some(RecoveryCommand::Halt),
                    _=>Some(RecoveryCommand::Unknown),
                }
            };
            self.len=0;self.rejected=false;
            return result;
        }
        if self.rejected{return None;}
        if matches!(byte,8|127){self.len=self.len.saturating_sub(1);}
        else if byte==b' '||byte.is_ascii_graphic(){
            if self.len==self.bytes.len(){self.rejected=true;}
            else{self.bytes[self.len]=byte;self.len+=1;}
        }else{self.rejected=true;}
        None
    }
}
/// Init recovery remains inside the kernel with interrupts masked. It polls
/// only COM1 and never mounts, formats, allocates, launches or retries init.
fn recover_init(reason:&'static [u8])->!{
    // The recovery shell must never run alongside an unmasked timer owner.
    // Stop the exact timer sources owned by this kernel after CLI and before
    // even the first recovery UART command. Faults remain fatal, not ignored.
    unsafe{asm!("cli",options(nomem,nostack));}
    #[cfg(feature="timer")]
    if !unsafe{crate::timer::quiesce_for_shutdown()} {
        log(b"IndianOS recovery: FATAL timer quiesce failed\n\0");
        halt()
    }
    log(reason);
    log(b"IndianOS recovery: read-only serial console ready\n\0");
    log(b"IndianOS recovery: commands help status halt\nrecovery> \0");
    let mut line=RecoveryLine::new();
    loop{
        let status:u8;
        unsafe{asm!("in al, dx",out("al")status,in("dx")0x3fdu16,
                    options(nostack,nomem,preserves_flags));}
        if status&1==0{
            unsafe{asm!("pause",options(nostack,nomem,preserves_flags));}
            continue;
        }
        let byte:u8;
        unsafe{asm!("in al, dx",out("al")byte,in("dx")0x3f8u16,
                    options(nostack,nomem,preserves_flags));}
        // A damaged transfer poisons the entire line, never a command suffix.
        let byte=if status&0x1e!=0{0}else{byte};
        let Some(command)=line.feed(byte)else{continue;};
        match command{
            RecoveryCommand::Help=>log(b"IndianOS recovery: help=status and command list; status=read-only boot state; halt=stop CPU\n\0"),
            RecoveryCommand::Status=>{
                log(reason);
                log(b"IndianOS recovery: filesystem=offline writes=disabled user-exec=disabled\n\0");
            },
            RecoveryCommand::Halt=>{
                log(b"IndianOS recovery: halted\n\0");halt()
            },
            RecoveryCommand::Unknown=>log(b"IndianOS recovery: unsupported command\n\0"),
            RecoveryCommand::Rejected=>log(b"IndianOS recovery: input rejected\n\0"),
        }
        log(b"recovery> \0");
    }
}
fn module(name:&'static [u8])->Option<(*const u8,usize)>{
    let mut data:*const u8=ptr::null();
    let mut len:usize=0;
    if !unsafe{boot_initramfs_file(name.as_ptr().cast(),&mut data,&mut len)} {
        return None;
    }
    Some((data,len))
}
/// Selection is supplied by the boot image, never inferred from the first disk
/// or a userspace pathname. It is an integrity pin, not a firmware trust root.
#[cfg(feature="normal-desktop")]
fn desktop_volume_selection(bytes:&[u8])->Option<crate::m1_partition::GptSelection>{
    use crate::m1_partition::{GptSelection,Partition,Scheme};
    if bytes.len()!=64 || &bytes[..8]!=b"INDVOL01" || bytes[12..16]!=[0;4]{
        return None;
    }
    let index=u32::from_le_bytes(bytes[8..12].try_into().ok()?);
    let disk_guid=bytes[16..32].try_into().ok()?;
    let unique_partition_guid=bytes[32..48].try_into().ok()?;
    let start=u64::from_le_bytes(bytes[48..56].try_into().ok()?);
    let sectors=u64::from_le_bytes(bytes[56..64].try_into().ok()?);
    if index>=crate::m1_partition::MAX_GPT_ENTRIES as u32 ||
       disk_guid==[0;16] || unique_partition_guid==[0;16] || start==0 ||
       sectors<crate::durablefs::MIN_SECTORS || start.checked_add(sectors).is_none(){
        return None;
    }
    Some(GptSelection{partition:Partition{scheme:Scheme::Gpt,index,start,sectors},
        disk_guid,unique_partition_guid})
}
#[cfg(feature="normal-desktop")]
fn desktop_service_images_valid(images:[&[u8];4])->bool{
    // Validate the entire dependency set before installing GUI grants, opening
    // selected storage, allocating a PCB or dispatching the first service.
    images.iter().all(|image|crate::program::plan_elf64(image).is_some())
}
#[no_mangle]
pub extern "C" fn kmain()->!{
    unsafe{asm!("cli",options(nomem,nostack,preserves_flags))};
    unsafe{serial_init();}
    log(b"IndianOS: kernel entered\n\0");
    #[cfg(all(feature="normal-desktop",feature="limine-requests"))]
    {
        if !crate::limine_requests::boot_stack_request_accepted(){
            recover_init(b"IndianOS recovery: reason=boot-stack-request-unavailable\n\0")
        }
        log(b"IndianOS normal desktop: explicit 256 KiB boot stack acknowledged\n\0");
    }
    need(unsafe{boot_validate()},b"IndianOS: FATAL boot information invalid\n\0");
    log(b"IndianOS: boot information validated\n\0");
    #[cfg(feature="normal-desktop")]
    let desktop_firmware=crate::boot::discover_desktop_firmware();
    #[cfg(feature="normal-desktop")]
    log(if desktop_firmware.is_some(){
        b"IndianOS G8: ACPI firmware tables validated\n\0"
    }else{
        b"IndianOS G8: ACPI firmware unavailable; power control disabled\n\0"
    });

    #[cfg(all(feature="normal-desktop",target_arch="x86_64",target_os="none"))]
    let desktop_power=crate::desktop_firmware::enable(desktop_firmware);
    #[cfg(all(feature="normal-desktop",target_arch="x86_64",target_os="none"))]
    if desktop_power.is_some(){log(b"IndianOS G8: bounded QEMU power control available\n\0");}
    #[cfg(all(feature="limine-requests",target_arch="x86_64",target_os="none"))]
    {
        // R125 real bootloader MP handoff. The second QEMU virtual CPU is
        // enumerated by Limine but remains PARKED. No AP GDT/IDT/TSS, IPI,
        // scheduler concurrency, per-CPU timer or TLB shootdown is asserted.
        match crate::limine_requests::observed_mp_inventory() {
            Some(topology) if topology.cpus==2=>
                log(b"IndianOS: R125 QEMU two-CPU Limine MP inventory validated; AP parked\n\0"),
            Some(_)=>
                log(b"IndianOS: R125 Limine MP topology available; AP startup disabled\n\0"),
            None=>
                log(b"IndianOS: R125 MP topology unavailable; AP startup disabled\n\0"),
        }
    }
    #[cfg(feature="test-r118-ap-ack")]
    {
        // R126: genuine AP enters Rust, confirms its own CPUID and parks.
        // The BSP immediately halts BEFORE PMM, user programs or recovery.
        need(crate::limine_requests::launch_one_parked_qemu_ap(),
            b"IndianOS: FATAL R126/R132 QEMU AP admission or TLB acknowledgement failed\n\0");
        log(b"IndianOS: R126 QEMU secondary AP executed Rust and acknowledged BSP\n\0");
        log(b"IndianOS: R127 QEMU real AP denied BSP retirement gate 8192 times\n\0");
        log(b"IndianOS: R131 QEMU 64 ordered cross-CPU lifecycle receipts acknowledged\n\0");
        log(b"IndianOS: R121 QEMU all 64 AP lifecycle receipt replays denied\n\0");
        log(b"IndianOS: R122 QEMU AP proof completed before lifecycle acknowledgement\n\0");
        log(b"IndianOS: R132 QEMU AP invalidated 64 remapped pages before acknowledgement\n\0");
        halt();
    }
    // Issue #124 HD1: each x86-64 boot enumerates CPU and PCI-PCI bridge
    // topology before optional device drivers. No PCI command writes,
    // BAR mapping, device init or implicit quantum/cloud connection.
    #[cfg(all(target_arch="x86_64",target_os="none"))]
    {
        use crate::{hardware_inventory as hw,hardware_pcie as topo};
        need(hw::inspect_cpu(&hw::native::BootCpu).is_ok(),
            b"IndianOS: FATAL unsupported x86-64 CPU capabilities\n\0");
        match topo::native::detect_boot(){
            Ok(profile)=>{
                let mut report=[0u8;320];
                need(topo::format_report(&profile,&mut report).is_ok(),
                    b"IndianOS: FATAL HD1 hardware report buffer\n\0");
                unsafe{serial_write(report.as_ptr().cast())};
                // HD2 re-probes immutable PCI identity fields, WITHOUT
                // loading unsigned drivers or enabling MMIO/bus mastering.
                let mut ids=crate::hardware_driver_policy::native::ReadOnlyIds;
                let preflight=crate::hardware_driver_policy::preflight(
                    &profile.inventory,&mut ids);
                let mut hd2=[0u8;160];
                need(crate::hardware_driver_policy::format_report(
                    &preflight,&mut hd2).is_ok(),
                    b"IndianOS: FATAL HD2 driver preflight report\n\0");
                unsafe{serial_write(hd2.as_ptr().cast())};
                // HD3B.1: real PCI capability headers are enumerated
                // on every boot. The virtio-gpu queue is NOT enabled:
                // DMA requires a trusted IOMMU and signed driver.
                let has_gpu=crate::hardware_virtio_gpu::native::probe(
                    &profile).is_ok();
                log(crate::hardware_virtio_gpu::status_line(has_gpu));
            },
            Err(_)=>{
                // CPU-only boot continues when an optional PCI bridge is
                // absent, malformed or cannot be probed safely.
                log(b"IndianOS HD0 CPU supported; GPU=unknown; NPU=unknown; QPU=unavailable; CPU fallback=enabled\n\0");
                log(b"IndianOS HD1 PCI topology unavailable; no optional accelerator driver activated\n\0");
                log(b"IndianOS HD2 driver catalog=unavailable; signed candidates=0; GPU/NPU drivers=not activated; QPU=unavailable; CPU fallback=enabled\n\0");
                log(crate::hardware_virtio_gpu::status_line(false));
            }
        }
    }
    // HD3A: no driver activation without authenticated firmware roots,
    // real IOMMU isolation, and a tested user-mode driver runtime.
    log(crate::hardware_driver_stage::boot_driver_status());
    #[cfg(feature="test-r041-workspace")]
    {
        need(crate::batch7_workspace::bounded_workspace_smoke(),
             b"IndianOS: FATAL R041 workspace read/write/revocation smoke\n\0");
        log(b"IndianOS: R041 RAM workspace terminal write/read/revocation PASSED\n\0");
        need(crate::batch7_workspace::bounded_developer_workstation_smoke(),
             b"IndianOS: FATAL R017 developer workstation guest smoke\n\0");
        log(b"IndianOS: R017 workstation RAM project editing PASSED\n\0");
        need(crate::workstation_r019::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R019 developer workstation integrated workflow\n\0");
        log(b"IndianOS: R019 developer workstation edit-build-stage-approval PASSED\n\0");
        need(crate::workstation_r020::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R020 developer workstation real-file session smoke\n\0");
        log(b"IndianOS: R020 developer workstation session-edit-build-windows PASSED\n\0");
        need(crate::workstation_r021::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R021 developer workstation full workspace smoke\n\0");
        log(b"IndianOS: R021 developer workstation autosave-lint-build-test PASSED\n\0");
        need(crate::workstation_r022::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R022 developer workstation source-workflow guest smoke\n\0");
        log(b"IndianOS: R022 developer workstation source-edit-build-release PASSED\n\0");
        need(crate::workstation_r023::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R023 real developer workstation guest acceptance\n\0");
        log(b"IndianOS: R023 real source terminal-test-release workflow PASSED\n\0");
        need(crate::workstation_r024::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R024 live file-manager-editor-terminal guest smoke\n\0");
        log(b"IndianOS: R024 live file-manager-editor-terminal developer workstation PASSED\n\0");
        need(crate::workstation_r025::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R025 developer-workstation project-build-debug guest smoke\n\0");
        log(b"IndianOS: R025 developer-workstation project-build-debug acceptance PASSED\n\0");
        need(crate::workstation_r026::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R026 integrated workstation QEMU acceptance\n\0");
        log(b"IndianOS: R026 real-workstation project editor terminal build debug PASSED\n\0");
        need(crate::workstation_r027::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R027 integrated real source workstation acceptance\n\0");
        log(b"IndianOS: R027 real source editor terminal build debug acceptance PASSED\n\0");
        need(crate::workstation_r028::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R028 real developer-workstation guest acceptance\n\0");
        log(b"IndianOS: R028 real workstation project editor terminal build debug PASSED\n\0");
        need(crate::workstation_r029::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R029 real guest workstation acceptance\n\0");
        log(b"IndianOS: R029 real guest editor terminal build debugger layout PASSED\n\0");
        need(crate::workstation_r030::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R030 real IDE project terminal build/debug smoke\n\0");
        log(b"IndianOS: R030 developer workstation real-file integration PASSED\n\0");
        need(crate::workstation_r031::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R031 workstation integrated guest acceptance\n\0");
        log(b"IndianOS: R031 workstation real source editor terminal release debug PASSED\n\0");
        need(crate::workstation_r032::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R032 workstation full integration guest smoke\n\0");
        log(b"IndianOS: R032 workstation projects editor terminal build debug PASSED\n\0");
        need(crate::workstation_r033::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R033 workstation guest integration\n\0");
        log(b"IndianOS: R033 workstation file terminal debug workspace checks PASSED\n\0");
        need(crate::workstation_r034::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R034 workstation integrated acceptance\n\0");
        log(b"IndianOS: R034 workstation project editor terminal debugger PASSED\n\0");
        need(crate::workstation_r035::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R035 integrated workstation guest acceptance\n\0");
        log(b"IndianOS: R035 integrated editor terminal build debug guest PASSED\n\0");
        need(crate::workstation_r036::agent_20::smoke().is_ok(),
             b"IndianOS: FATAL R036 integrated workstation acceptance\n\0");
        log(b"IndianOS: R036 project editor terminal build debug PASSED\n\0");
    }
    unsafe{boot_draw_status();}
    #[cfg(feature="test-r029-userspace")]
    {
        need(crate::gui::user_surface_start(),
             b"IndianOS: FATAL R029 ring3 surface server unavailable\n\0");
    }
    #[cfg(all(feature="test-r029-desktop",not(feature="test-r029-userspace")))]
    {
        log(b"IndianOS: R029 QEMU graphical desktop start\n\0");
        need(crate::gui::run(),
            b"IndianOS: FATAL R029 compositor or interactive input failed\n\0");
        log(b"IndianOS: R029 desktop shutdown completed\n\0");
    }
    #[cfg(feature="test-irq-keyboard")]
    {
        need(crate::console::init(),
             b"IndianOS: FATAL R014.2 framebuffer text console unavailable\n\0");
        log(b"IndianOS: R014.2 framebuffer text console ready\n\0");
    }
    #[cfg(feature="test-ata-disk")]
    {
        use crate::block::{BlockDevice, BlockError, SECTOR_BYTES};
        log(b"IndianOS: R015 ATA disk validation begin\n\0");
        // Only enabled for an isolated QEMU guest with a disposable test disk.
        let mut disk=unsafe{crate::ata_pio::AtaPio::probe()}.unwrap_or_else(|_|{
            log(b"IndianOS: FATAL R015 ATA probe failed\n\0");halt()
        });
        need(disk.sector_count()>=16,b"IndianOS: FATAL R015 ATA capacity\n\0");
        log(b"IndianOS: R015 ATA disk detected\n\0");
        let mut original=[0u8;SECTOR_BYTES];
        need(disk.read_sector(8,&mut original).is_ok(),
             b"IndianOS: FATAL R015 ATA initial read\n\0");
        let mut pattern=[0u8;SECTOR_BYTES];
        for (i,byte) in pattern.iter_mut().enumerate(){
            *byte=(i as u8).wrapping_mul(37).wrapping_add(0x5a);
        }
        // Distinguish failed SELECT/DRQ, data transfer and cache flush in
        // disposable QEMU without retrying an ambiguous partial write.
        let write_result=disk.write_sector(8,&pattern);
        if write_result.is_err() {
            let report=disk.failure_diagnostic();
            unsafe{serial_write(report.as_ptr().cast())};
        }
        need(write_result.is_ok(),b"IndianOS: FATAL R015 ATA write\n\0");
        let mut actual=[0u8;SECTOR_BYTES];
        need(disk.read_sector(8,&mut actual).is_ok() && actual==pattern,
             b"IndianOS: FATAL R015 ATA readback mismatch\n\0");
        need(disk.read_sector(disk.sector_count(),&mut actual)==Err(BlockError::OutOfRange),
             b"IndianOS: FATAL R015 ATA bounds check\n\0");
        need(disk.write_sector(8,&original).is_ok(),
             b"IndianOS: FATAL R015 ATA restore\n\0");
        log(b"IndianOS: R015 ATA disk read write restore PASSED\n\0");
        // R027: QEMU disposable IDE disk ONLY. The test runner creates
        // a 32-sector temporary file and checks every byte after this test.
        // No normal boot or physical drive can enter this feature path.
        use crate::block::BlockWindow;
        use crate::tinyfs::{TinyFs, FsError};
        const VFS_START: u64 = 16;
        const VFS_SIZE: usize = 5;
        need(disk.sector_count() >= VFS_START + VFS_SIZE as u64,
             b"IndianOS: FATAL R027 disk too small\n\0");
        let mut saved = [[0u8; SECTOR_BYTES]; VFS_SIZE];
        for i in 0..VFS_SIZE {
            need(disk.read_sector(VFS_START + i as u64, &mut saved[i]).is_ok(),
                 b"IndianOS: FATAL R027 snapshot read failed\n\0");
        }
        let mut neighbor = [0u8; SECTOR_BYTES];
        need(disk.read_sector(VFS_START - 1, &mut neighbor).is_ok(),
             b"IndianOS: FATAL R027 neighbor read failed\n\0");
        {
            let window = BlockWindow::new(&mut disk, VFS_START, VFS_SIZE as u64)
                .unwrap_or_else(|_| { log(b"IndianOS: FATAL R027 window\n\0"); halt() });
            let mut fs = TinyFs::format(window)
                .unwrap_or_else(|_| { log(b"IndianOS: FATAL R027 format\n\0"); halt() });
            need(fs.create_path("//kernel/./", b"IndianOS persistent QEMU file").is_ok(),
                 b"IndianOS: FATAL R027 create\n\0");
            need(fs.create_path("/second", b"separate file").is_ok(),
                 b"IndianOS: FATAL R027 second create\n\0");
            need(fs.create_path("/../escape", b"bad") == Err(FsError::InvalidName),
                 b"IndianOS: FATAL R027 traversal\n\0");
            let mut readback = [0u8; SECTOR_BYTES];
            need(fs.read_path("/kernel", &mut readback) == Ok(29) &&
                 &readback[..29] == &b"IndianOS persistent QEMU file"[..],
                 b"IndianOS: FATAL R027 readback\n\0");
            let mut fs = TinyFs::mount(fs.into_device())
                .unwrap_or_else(|_| { log(b"IndianOS: FATAL R027 remount\n\0"); halt() });
            readback.fill(0);
            need(fs.read_path("/./second", &mut readback) == Ok(13) &&
                 &readback[..13] == &b"separate file"[..],
                 b"IndianOS: FATAL R027 remount readback\n\0");
            need(fs.delete_path("/kernel").is_ok() &&
                 fs.read_path("/kernel", &mut readback) == Err(FsError::NotFound),
                 b"IndianOS: FATAL R027 delete\n\0");
            need(fs.create_path("/replacement", b"reused").is_ok(),
                 b"IndianOS: FATAL R027 reuse\n\0");
        }
        for i in 0..VFS_SIZE {
            need(disk.write_sector(VFS_START + i as u64, &saved[i]).is_ok(),
                 b"IndianOS: FATAL R027 snapshot restore\n\0");
        }
        let mut after = [0u8; SECTOR_BYTES];
        need(disk.read_sector(VFS_START - 1, &mut after).is_ok() && after == neighbor,
             b"IndianOS: FATAL R027 neighbor corruption\n\0");
        for i in 0..VFS_SIZE {
            need(disk.read_sector(VFS_START + i as u64, &mut after).is_ok() &&
                 after == saved[i],
                 b"IndianOS: FATAL R027 restore mismatch\n\0");
        }
        log(b"IndianOS: R027 TinyFs ATA QEMU create remount delete restore PASSED\n\0");

    }
    #[cfg(feature="test-r027-durable")]
    {
        use crate::block::{BlockDevice,BlockWindow,SECTOR_BYTES};
        use crate::durablefs::{DurableFs,FsError,MAX_FILE_BYTES,MIN_SECTORS};
        // The host test creates an EXCLUSIVE 128-sector disposable raw disk.
        // There is no automatic filesystem mounting in ordinary boots.
        const FIRST:u64=24;
        const COUNT:u64=100;
        log(b"IndianOS: R027 persistent QEMU ATA disk probe begin\n\0");
        let mut disk=unsafe{crate::ata_pio::AtaPio::probe()}.unwrap_or_else(|_|{
            log(b"IndianOS: FATAL R027 ATA IDENTIFY failed\n\0");halt()
        });
        need(disk.sector_count()==128 && COUNT>=MIN_SECTORS,
             b"IndianOS: FATAL R027 unexpected disposable disk capacity\n\0");
        log(b"IndianOS: R027 ATA LBA28 primary-master discovered, 128 sectors\n\0");
        let mut left=[0u8;SECTOR_BYTES];
        let mut right=[0u8;SECTOR_BYTES];
        need(disk.read_sector(FIRST-1,&mut left).is_ok() &&
             disk.read_sector(FIRST+COUNT,&mut right).is_ok(),
             b"IndianOS: FATAL R027 neighbor snapshot failed\n\0");
        let mut meta_a=[0u8;SECTOR_BYTES];
        let mut meta_b=[0u8;SECTOR_BYTES];
        need(disk.read_sector(FIRST,&mut meta_a).is_ok() &&
             disk.read_sector(FIRST+1,&mut meta_b).is_ok(),
             b"IndianOS: FATAL R027 initial superblock read failed\n\0");
        let is_blank=meta_a.iter().all(|&b|b==0) && meta_b.iter().all(|&b|b==0);
        {
            let window=BlockWindow::new(&mut disk,FIRST,COUNT).unwrap_or_else(|_|{
                log(b"IndianOS: FATAL R027 invalid block partition\n\0");halt()
            });
            let mut fs=if is_blank {
                DurableFs::format_blank(window).unwrap_or_else(|_|{
                    log(b"IndianOS: FATAL R027 format of blank test disk failed\n\0");halt()
                })
            }else{
                DurableFs::mount(window).unwrap_or_else(|_|{
                    // Important: never format if an existing disk is corrupt.
                    log(b"IndianOS: FATAL R027 existing filesystem invalid; no reformat\n\0");halt()
                })
            };
            let mut large=[0u8;MAX_FILE_BYTES];
            let original_len=1701usize;
            let updated_len=1923usize;
            if is_blank {
                for (i,b) in large[..original_len].iter_mut().enumerate(){
                    *b=(i%251) as u8;
                }
                need(fs.create_path("/large",&large[..original_len]).is_ok() &&
                     fs.create_path("/note",b"keep across boots").is_ok() &&
                     fs.create_path("/phase",b"phase1").is_ok(),
                     b"IndianOS: FATAL R027 first boot create failed\n\0");
                log(b"IndianOS: R027 disk phase1 formatted and multi-sector file committed\n\0");
            }else{
                let mut phase=[0u8;16];
                let phase_len=fs.read_path("/phase",&mut phase).unwrap_or_else(|_|{
                    log(b"IndianOS: FATAL R027 phase marker unreadable\n\0");halt()
                });
                let read_len=fs.read_path("/large",&mut large).unwrap_or_else(|_|{
                    log(b"IndianOS: FATAL R027 multi-sector file unreadable\n\0");halt()
                });
                let mut note=[0u8;32];
                need(fs.read_path("/note",&mut note)==Ok(17) &&
                     &note[..17]==b"keep across boots",
                     b"IndianOS: FATAL R027 unrelated file changed\n\0");
                let original=read_len==original_len &&
                    large[..read_len].iter().enumerate().all(|(i,&b)|b==(i%251) as u8);
                let updated=read_len==updated_len &&
                    large[..read_len].iter().enumerate().all(|(i,&b)|b==((i*7)%253) as u8);
                if phase_len==6 && &phase[..6]==b"phase1" && original{
                    // Boot 2: checksum-verified data survived a genuine reboot.
                    for (i,b) in large[..updated_len].iter_mut().enumerate(){
                        *b=((i*7)%253) as u8;
                    }
                    need(fs.overwrite_path("/large",&large[..updated_len]).is_ok() &&
                         fs.overwrite_path("/phase",b"phase2").is_ok(),
                         b"IndianOS: FATAL R027 boot2 overwrite failed\n\0");
                    log(b"IndianOS: R027 disk phase2 reboot persistence and multi-sector overwrite PASSED\n\0");
                }else if phase_len==6 && &phase[..6]==b"phase1" && updated {
                    // A deliberately torn newest metadata copy exposes the
                    // previous complete commit; never silently format.
                    need(fs.overwrite_path("/phase",b"phase2").is_ok(),
                         b"IndianOS: FATAL R027 metadata recovery commit failed\n\0");
                    log(b"IndianOS: R027 disk torn metadata fallback recovered in QEMU\n\0");
                }else if phase_len==6 && &phase[..6]==b"phase2" && updated{
                    log(b"IndianOS: R027 disk phase3 reboot-verified durable overwrite PASSED\n\0");
                }else{
                    log(b"IndianOS: FATAL R027 inconsistent metadata and payload phase\n\0");halt()
                }
            }
        }
        let mut after=[0u8;SECTOR_BYTES];
        need(disk.read_sector(FIRST-1,&mut after).is_ok() && after==left &&
             disk.read_sector(FIRST+COUNT,&mut after).is_ok() && after==right,
             b"IndianOS: FATAL R027 wrote outside isolated disk window\n\0");
        log(b"IndianOS: R027 isolated ATA block window boundaries PASSED\n\0");
    }
    log(b"IndianOS: milestone 001 complete\n\0");

    need(unsafe{x86_64_exceptions_init()},
         b"IndianOS: FATAL exception table installation failed\n\0");
    log(b"IndianOS: exception handlers ready\n\0");
    need(unsafe{pmm_initialize(boot_memory_region_count(),
                      Some(boot_memory_region_at),ptr::null_mut())},
         b"IndianOS: FATAL physical memory initialization failed\n\0");
    need(unsafe{pmm_self_test()},
         b"IndianOS: FATAL physical memory self-test failed\n\0");
    log(b"IndianOS: physical memory manager ready\n\0");
    #[cfg(feature="normal-desktop")]
    {
        need(crate::kernel_heap::initialize(),
            b"IndianOS: FATAL kernel heap, arena or shared-zero initialization failed\n\0");
        log(b"IndianOS: kernel heap BSP admission ready\n\0");
        log(b"IndianOS: kernel noncontiguous virtual arena ready\n\0");
        log(b"IndianOS: kernel shared zero page ready\n\0");
    }
    #[cfg(feature="test-r114-epoch")]
    {
        // QEMU-exclusive disposable 64-sector primary-master image, seeded
        // independently by the test harness. Ordinary boots NEVER enter this.
        // A deterministic test profile digest is not a firmware trust root.
        use crate::block::{BlockDevice,BlockWindow};
        use crate::agent_08_boot_slot::Slot;
        use crate::r114_boot_epoch::{self,TrustedBootMeasurement};
        struct QemuFixture;
        impl TrustedBootMeasurement for QemuFixture {
            fn read_verified(&self)->Result<[u8;32],r114_boot_epoch::Error>{
                Ok([0x42;32]) // test-only trust fixture, never production
            }
        }
        // QEMU-only adapter to exercise the *same* three-authority
        // PID1 launch verifier against a real, persistent IDE partition.
        // Limine has not authenticated these constants, so this is NOT
        // a production TPM/UEFI root or signed physical boot slot.
        struct QemuBootPolicy {
            floor:r114_boot_epoch::SealedBootFloor,
            slot:Slot,
            selected:usize,
            measurement:[u8;32],
        }
        impl TrustedBootMeasurement for QemuBootPolicy {
            fn read_verified(&self)->Result<[u8;32],r114_boot_epoch::Error>{
                Ok(self.measurement)
            }
        }
        impl r114_boot_epoch::AuthenticatedPid1Platform for QemuBootPolicy {
            fn read_sealed_floor(&self)
                ->Result<r114_boot_epoch::SealedBootFloor,r114_boot_epoch::Error>{
                Ok(self.floor)
            }
            fn read_bootloader_selected_slot(&self)
                ->Result<(usize,Slot),r114_boot_epoch::Error>{
                Ok((self.selected,self.slot))
            }
        }
        let mut disk=unsafe{crate::ata_pio::AtaPio::probe()}.unwrap_or_else(|_|{
            log(b"IndianOS: FATAL R114 QEMU epoch disk not found\n\0");halt()
        });
        need(disk.sector_count()==64,
             b"IndianOS: FATAL R114 refused non-disposable drive geometry\n\0");
        let mut region=BlockWindow::new(&mut disk,40,2).unwrap_or_else(|_|{
            log(b"IndianOS: FATAL R114 epoch selected window invalid\n\0");halt()
        });
        let prior=r114_boot_epoch::current_epoch(&mut region).unwrap_or_else(|_|{
            log(b"IndianOS: FATAL R114 epoch journal not preprovisioned\n\0");halt()
        });
        let slot=Slot{valid_metadata:true,committed:true,version:9,
                      attempts_remaining:2};
        // A pinned floor is a test-only fixture here, not an attested
        // production bootloader measurement or rollback-proof TPM counter.
        let floor=r114_boot_epoch::SealedBootFloor{
            minimum_epoch:prior,
            minimum_journal_generation:20,
            expected_slot:0,
            minimum_slot_version:9,
            expected_measurement:[0x42;32],
        };
        let saved=r114_boot_epoch::advance_epoch_guarded(
            &mut region,&QemuFixture,prior,0,slot,21,floor);
        let verified=saved.is_ok_and(|r|
            r.epoch==prior+1 &&
            r114_boot_epoch::recovery_receipt(
                &mut region,&QemuFixture,r.epoch,0,slot,21)==Ok(r) &&
            // A read-only journal observation must also authenticate the
            // exact same trust fixture before printing the QEMU success.
            r114_boot_epoch::observe_verified_epoch(
                &mut region,&QemuFixture)==Ok(r) &&
            r114_boot_epoch::observe_with_sealed_floor(
                &mut region,&QemuFixture,
                r114_boot_epoch::SealedBootFloor{
                    minimum_epoch:r.epoch,
                    minimum_journal_generation:21,
                    expected_slot:0,
                    minimum_slot_version:9,
                    expected_measurement:[0x42;32],
                })==Ok(r) &&
            {
                let trusted_floor=r114_boot_epoch::SealedBootFloor{
                    minimum_epoch:r.epoch,
                    minimum_journal_generation:21,
                    expected_slot:0,
                    minimum_slot_version:9,
                    expected_measurement:[0x42;32],
                };
                let trusted=QemuBootPolicy{
                    floor:trusted_floor,slot,selected:0,
                    measurement:[0x42;32],
                };
                let admitted=r114_boot_epoch::authorize_verified_pid1(
                    &mut region,&trusted)
                    .is_ok_and(|proof|
                        proof.epoch()==r.epoch &&
                        proof.journal_generation()==r.journal_generation &&
                        proof.selected_slot()==0 &&
                        proof.slot_version()==slot.version);
                // Actually execute the negative authority controls INSIDE
                // the OVMF guest, against its pre-provisioned ATA journal.
                // They must not modify any disk bytes, as the external
                // QEMU harness verifies after every cold boot.
                let rollback=QemuBootPolicy{
                    floor:r114_boot_epoch::SealedBootFloor{
                        minimum_epoch:r.epoch+1,..trusted_floor
                    },..trusted};
                let forged_slot=QemuBootPolicy{selected:1,..trusted};
                let forged_measurement=QemuBootPolicy{
                    measurement:[0x7f;32],..trusted};
                admitted &&
                r114_boot_epoch::authorize_verified_pid1(
                    &mut region,&rollback).is_err() &&
                r114_boot_epoch::authorize_verified_pid1(
                    &mut region,&forged_slot).is_err() &&
                r114_boot_epoch::authorize_verified_pid1(
                    &mut region,&forged_measurement).is_err()
            }
        );
        need(verified,b"IndianOS: FATAL R118 QEMU PID1 boot authority denied\n\0");
        log(b"IndianOS: R118 QEMU PID1 boot authority negative controls PASSED\n\0");
        log(b"IndianOS: R118 QEMU PID1 boot handoff contract PASSED\n\0");
        log(b"IndianOS: R114 QEMU boot epoch advanced and recovery receipt verified\n\0");
    }
    #[cfg(feature="test-r028-network")]
    {
        log(b"IndianOS: R028 legacy virtio-net PCI probe begin\n\0");
        let mut nic=unsafe{crate::virtio_net::VirtioNet::probe()}
            .unwrap_or_else(|_|{
                log(b"IndianOS: FATAL R028 PCI virtio-net probe or DMA setup\n\0");
                halt()
            });
        log(b"IndianOS: R028 legacy virtio-net DMA queues initialized\n\0");
        #[cfg(feature="test-r136-nic-irq")]
        {
            if !unsafe{nic.enable_irq_notifications()}{
                let _=nic.close();
                need(false,b"IndianOS: FATAL R136 exclusive NIC IRQ admission failed\n\0");
                halt();
            }
            log(b"IndianOS: R136 exclusive legacy NIC IRQ11 notifications armed\n\0");
        }
        let result=crate::network::run_demo(&mut nic,log);
        #[cfg(feature="test-r136-nic-irq")]
        let irq_proved=crate::nic_interrupt::notifications()>0;
        // Even failed protocol probes must reset the NIC before any PMM DMA
        // frame can be returned. Never report network PASS after an uncertain
        // reset or silently release pages while the device may still DMA.
        need(nic.close(),b"IndianOS: FATAL R114 virtio-net DMA stop readback failed\n\0");
        log(b"IndianOS: R114 virtio-net reset and PCI bus-master shutdown verified PASSED\n\0");
        #[cfg(feature="test-r136-nic-irq")]
        {
            need(irq_proved,b"IndianOS: FATAL R136 no actual NIC IRQ notification\n\0");
            log(b"IndianOS: R136 actual NIC IRQ observed and masked before DMA release PASSED\n\0");
        }
        need(result.is_ok(),b"IndianOS: FATAL R028 ARP ICMP UDP DNS or TCP exchange\n\0");
        log(b"IndianOS: R028 QEMU virtio-net end-to-end network client PASSED\n\0");
        #[cfg(feature="test-r136-nic-irq")]
        halt();
    }

    #[cfg(feature="test-ud2")]
    {
        log(b"IndianOS: triggering intentional UD2\n\0");
        unsafe{asm!("ud2",options(nomem,nostack))};
    }
    log(b"IndianOS: milestone 002 complete\n\0");

    need(unsafe{vmm_boot_self_test()},
         b"IndianOS: FATAL virtual memory self-test failed\n\0");
    log(b"IndianOS: detached virtual memory manager ready\n\0");
    log(b"IndianOS: milestone 003 complete\n\0");
    let mut paging=CpuState::default();
    need(unsafe{x86_64_paging_detect(&mut paging)},
         b"IndianOS: FATAL paging capability discovery failed\n\0");
    log(b"IndianOS: paging capabilities inspected\n\0");
    if unsafe{paging_preflight(&paging)} {
        log(b"IndianOS: shadow paging preflight passed\n\0");
    } else {
        log(b"IndianOS: shadow paging switch not permitted\n\0");
    }
    #[cfg(feature="test-shadow")]
    {
        need(unsafe{x86_64_paging_shadow_switch_test()},
             b"IndianOS: FATAL shadow CR3 switch failed\n\0");
        log(b"IndianOS: shadow CR3 switched and restored\n\0");
    }
    log(b"IndianOS: milestone 004 complete\n\0");
    need(unsafe{indianos_program_self_test() && indianos_syscall_self_test()},
         b"IndianOS: FATAL user image contract self-test failed\n\0");
    log(b"IndianOS: ELF64 user-image validation ready\n\0");
    log(b"IndianOS: syscall ABI metadata validation ready\n\0");
    log(b"IndianOS: milestone 005 foundation complete\n\0");
    #[cfg(all(feature="test-m2-disk-exec",target_arch="x86_64",target_os="none"))]
    {
        let stage=crate::m2_guest_qemu::run().unwrap_or_else(|_|{
            log(b"IndianOS: FATAL M2 disk native ring3 lifecycle\n\0");halt()
        });
        log(b"IndianOS: M2 Phase 4D QEMU simulated monotonic boot gate VERIFIED\n\0");
        log(b"IndianOS: M2 real Ed25519 boot policy and package signature VERIFIED\n\0");
        match stage{
          1=>log(b"IndianOS: M2 disk boot1 installed ELF v1 executed\n\0"),
          2=>log(b"IndianOS: M2 disk boot2 upgraded ELF v2 executed\n\0"),
          3=>log(b"IndianOS: M2 disk boot3 rolled-back ELF v1 executed\n\0"),
          4=>log(b"IndianOS: M2 disk boot4 removed app and rejected exec\n\0"),
          _=>{log(b"IndianOS: FATAL M2 unexpected boot phase\n\0");halt()}
        }
        log(b"IndianOS: M2 persisted ring3 package lifecycle PASSED\n\0");
        halt()
    }
    let (init,init_size)=module(b"/bin/init\0").unwrap_or_else(||{
        log(b"IndianOS: FATAL initramfs /bin/init is unavailable or invalid\n\0");
        recover_init(b"IndianOS recovery: reason=init-unavailable-or-invalid\n\0")
    });
    log(b"IndianOS: read-only initramfs /bin/init validated\n\0");
    if !unsafe{user_image_boot_stage_test(init,init_size)}{
        log(b"IndianOS: FATAL detached user-image staging failed\n\0");
        recover_init(b"IndianOS recovery: reason=init-staging-failed\n\0")
    }
    log(b"IndianOS: initramfs /bin/init staged and released safely\n\0");

    #[cfg(feature="normal-desktop")]
    {
        let files=module(b"/bin/files\0").unwrap_or_else(||
            recover_init(b"IndianOS recovery: reason=desktop-service-unavailable\n\0"));
        let terminal=module(b"/bin/terminal\0").unwrap_or_else(||
            recover_init(b"IndianOS recovery: reason=desktop-service-unavailable\n\0"));
        let compositor=module(b"/bin/compositor\0").unwrap_or_else(||
            recover_init(b"IndianOS recovery: reason=desktop-service-unavailable\n\0"));
        let images=[(init,init_size),files,terminal,compositor];
        // The initramfs parser supplies validated, live boot-module slices.
        let bytes=images.map(|(address,length)|unsafe{
            core::slice::from_raw_parts(address,length)});
        if !desktop_service_images_valid(bytes){
            recover_init(b"IndianOS recovery: reason=desktop-service-invalid\n\0")
        }
        log(b"IndianOS normal desktop: service images validated\n\0");
        let selection=module(b"/etc/desktop-volume\0").and_then(|(address,length)|{
            desktop_volume_selection(unsafe{core::slice::from_raw_parts(address,length)})
        }).unwrap_or_else(||recover_init(
            b"IndianOS recovery: reason=desktop-volume-selection-invalid\n\0"));
        if !crate::user_runtime::runtime_prepare_selected_volume(selection){
            recover_init(b"IndianOS recovery: reason=desktop-storage-unavailable\n\0")
        }
        log(b"IndianOS normal desktop: selected storage admitted\n\0");
        // One retry per boot, without resetting selected-volume identity,
        // quotas, file tokens or monotonic process generations. A clean
        // shutdown never restarts; uncertain I/O or teardown fails closed.
        for attempt in 0..=1 {
            if !crate::gui::user_surface_start(){
                recover_init(b"IndianOS recovery: reason=desktop-display-unavailable\n\0")
            }
            log(b"IndianOS normal desktop: starting four ring3 services\n\0");
            let clean=unsafe{x86_64_desktop_session_run(init,init_size,files.0,files.1,
                terminal.0,terminal.1,compositor.0,compositor.1)};
            if clean{break;}
            if attempt==1 {
                log(b"IndianOS normal desktop: restart budget exhausted\n\0");
                recover_init(b"IndianOS recovery: reason=desktop-session-failed\n\0")
            }
            if !crate::user_runtime::runtime_revalidate_desktop_restart(selection){
                recover_init(b"IndianOS recovery: reason=desktop-session-failed\n\0")
            }
            log(b"IndianOS normal desktop: restarting retired service session\n\0");
        }
        log(b"IndianOS normal desktop: services stopped and resources reclaimed\n\0");
        #[cfg(all(target_arch="x86_64",target_os="none"))]
        if let Some(firmware)=desktop_power{
            use crate::desktop_firmware::PowerAction;
            let action=crate::user_runtime::take_desktop_power_action();
            if action!=PowerAction::SessionOnly{
                log(match action{
                    PowerAction::Restart=>b"IndianOS G8: guest firmware restart requested\n\0",
                    PowerAction::PowerOff=>b"IndianOS G8: guest firmware power-off requested\n\0",
                    PowerAction::SessionOnly=>unreachable!(),
                });
                crate::desktop_firmware::transition(firmware,action);
                // An I/O instruction can retire just before the emulator
                // handles its queued transition; avoid a spurious fallback.
                for _ in 0..65536{core::hint::spin_loop();}
                log(b"IndianOS G8: firmware returned; entering read-only recovery\n\0");
            }
        }

        recover_init(b"IndianOS recovery: reason=desktop-session-stopped\n\0")
    }

    #[cfg(all(feature="test-shell",not(feature="test-r026"),not(feature="test-r029-userspace")))]
    {
        // Scripted ring-3 init -> validated spawn -> distinct worker lifetime.
        log(b"IndianOS: R013 init shell begin\n\0");
        #[cfg(feature="test-irq-keyboard")]
        {
            need(crate::input::enable_irq1(),
                 b"IndianOS: FATAL R014.2 PS/2 IRQ1 initialization failed\n\0");
            log(b"IndianOS: R014.2 IRQ1 keyboard controller armed\n\0");
        }
        let mut table=ProcessTable::empty();
        need(unsafe{indianos_process_table_init(&mut table)},
             b"IndianOS: FATAL R013 process table init\n\0");
        let init_pcb=unsafe{indianos_process_create(&mut table)};
        need(!init_pcb.is_null() && unsafe{(*init_pcb).pid}==1,
             b"IndianOS: FATAL R013 PID1 allocation\n\0");
        need(unsafe{x86_64_user_process_run(init_pcb,init,init_size) &&
                    indianos_process_success(init_pcb)},
             b"IndianOS: FATAL R013 init shell failed\n\0");
        #[cfg(feature="test-irq-keyboard")]
        {
            need(crate::input::irq_count()>0,
                 b"IndianOS: FATAL R014.2 no physical PS/2 IRQ1 delivered\n\0");
            log(b"IndianOS: R014.2 PS/2 IRQ1 delivery verified\n\0");
        }
        need(unsafe{indianos_r013_take_worker_request()},
             b"IndianOS: FATAL R013 no worker spawn request\n\0");
        log(b"IndianOS: R013 launching /bin/worker\n\0");
        let (worker,worker_size)=module(b"/bin/worker\0").unwrap_or_else(||{
            log(b"IndianOS: FATAL R013 worker missing in initramfs\n\0");
            halt()
        });
        let child=unsafe{indianos_process_create(&mut table)};
        need(!child.is_null() && unsafe{(*child).pid}==2,
             b"IndianOS: FATAL R013 PID2 allocation\n\0");
        need(unsafe{x86_64_user_process_run(child,worker,worker_size) &&
                    indianos_process_success(child)},
             b"IndianOS: FATAL R013 worker failed or leaked frames\n\0");
        log(b"IndianOS: R013 worker exited and reaped\n\0");
        log(b"IndianOS: R013 shell session complete\n\0");
    }

    #[cfg(feature="test-scheduler")]
    {
        let (worker,worker_size)=module(b"/bin/worker\0").unwrap_or_else(||{
            log(b"IndianOS: FATAL M009 worker executable not found\n\0");
            halt()
        });
        #[cfg(feature="preempt")]
        log(b"IndianOS: R024 APIC preemptive scheduler experiment begin\n\0");
        #[cfg(feature="test-r030-ondevice")]
        need(crate::r030_ondevice::bootstrap(),
             b"IndianOS: FATAL R030.1 blank or existing bounded drive failed\n\0");
        #[cfg(feature="test-r030-ondevice")]
        log(b"IndianOS: R030.1 verified durable filesystem mounted in QEMU\n\0");
        #[cfg(feature="test-r026")]
        log(b"IndianOS: R026 persistent init shell and on-demand worker begin\n\0");
        #[cfg(all(not(feature="preempt"),feature="test-r025"))]
        log(b"IndianOS: R025 complete syscall services test begin\n\0");
        #[cfg(all(not(feature="preempt"),feature="test-ipc",not(feature="test-r025")))]
        log(b"IndianOS: R025 secure syscall IPC test begin\n\0");
        #[cfg(feature="test-r031-boot-desktop")]
        log(b"IndianOS: R031.1 boot service starting graphical session automatically\n\0");
        #[cfg(feature="test-r029-multiprocess")]
        log(b"IndianOS: R029.3 two isolated graphical processes begin\n\0");
        #[cfg(all(not(feature="preempt"),not(feature="test-ipc"),not(feature="test-r026"),not(feature="test-r029-multiprocess")))]
        log(b"IndianOS: M009 cooperative scheduler experiment begin\n\0");
        #[cfg(feature="test-r029-desktop-suite")]
        {
            let (terminal,terminal_size)=module(b"/bin/terminal\0").unwrap_or_else(||{
                log(b"IndianOS: FATAL /bin/terminal missing\n\0");halt()
            });
            need(unsafe{x86_64_r029_desktop_suite_run(init,init_size,worker,worker_size,terminal,terminal_size)},
                 b"IndianOS: FATAL R029.5-7 desktop integration failed\n\0");
        }
        #[cfg(not(feature="test-r029-desktop-suite"))]
        need(unsafe{x86_64_m009_schedule_run(init,init_size,worker,worker_size)},
             b"IndianOS: FATAL M009 cooperative context test failed\n\0");
        #[cfg(feature="test-r030-ondevice")]
        log(b"IndianOS: R030.1-2 persistent files and native app lifecycle PASSED\n\0");
        #[cfg(feature="test-r031-vfs")]
        log(b"IndianOS: R031.3 HIERARCHICAL VFS, ATOMIC RENAME AND REBOOT RECOVERY PASSED\n\0");
        #[cfg(feature="test-r026")]
        log(b"IndianOS: R026 persistent interactive shell session complete\n\0");
        #[cfg(feature="test-r029-multiprocess")]
        {
            need(crate::gui::user_surface_verified(),
                 b"IndianOS: FATAL R029.3 window ownership or teardown\n\0");
            #[cfg(feature="test-r031-supervisor")]
            log(b"IndianOS: R031.2 SERVICE RESTART AND CAPABILITY REVOCATION PASSED\n\0");
            #[cfg(all(feature="test-r031-boot-desktop",not(feature="test-r031-supervisor")))]
            log(b"IndianOS: R031.1 automatic boot-to-desktop services and shutdown PASSED\n\0");
            #[cfg(all(feature="test-r029-desktop-suite",not(feature="test-r031-boot-desktop")))]
            log(b"IndianOS: R029.5-7 integrated three-process GUI, IPC and launcher PASSED\n\0");
            #[cfg(not(feature="test-r029-desktop-suite"))]
            log(b"IndianOS: R029.3 independent PID1 Files and PID2 Terminal GUI PASSED\n\0");
        }
        #[cfg(all(not(feature="test-r026"),not(feature="test-r029-multiprocess")))]
        log(b"IndianOS: M009 scheduler experiment complete\n\0");
    }

    #[cfg(feature="test-processes")]
    {
        log(b"IndianOS Rust: M008 starting worker lookup\n\0");
        let (worker,worker_size)=module(b"/bin/worker\0").unwrap_or_else(||{
            log(b"IndianOS: FATAL second user executable missing\n\0");
            halt()
        });
        log(b"IndianOS Rust: M008 worker lookup succeeded; initializing PCB table\n\0");
        let mut table=ProcessTable::empty();
        need(unsafe{indianos_process_table_init(&mut table)},
             b"IndianOS: FATAL process table initialization failed\n\0");
        log(b"IndianOS Rust: M008 PCB table initialized; creating PIDs\n\0");
        let first=unsafe{indianos_process_create(&mut table)};
        log(b"IndianOS Rust: M008 first PID returned\n\0");
        let second=unsafe{indianos_process_create(&mut table)};
        log(b"IndianOS Rust: M008 second PID returned\n\0");
        if first.is_null() || second.is_null() ||
            unsafe{(*first).pid}!=1 || unsafe{(*second).pid}!=2 {
            log(b"IndianOS: FATAL process ID assignment failed\n\0");halt()
        }
        log(b"IndianOS: M008 sequential process launch begin\n\0");
        need(unsafe{x86_64_user_process_run(first,init,init_size) &&
               indianos_process_success(first)},
             b"IndianOS: FATAL first process did not exit and reap\n\0");
        need(unsafe{x86_64_user_process_run(second,worker,worker_size) &&
               indianos_process_success(second)},
             b"IndianOS: FATAL second process did not exit and reap\n\0");
        log(b"IndianOS: M008 two independent processes exited and reaped\n\0");
    }

    #[cfg(all(not(feature="test-r029-multiprocess"),
              any(feature="test-ring3",feature="test-fault-guard",
                  feature="test-fault-supervisor")))]
    {
        need(unsafe{x86_64_user_demo_run(init,init_size)},
             b"IndianOS: FATAL ring-3 user program experiment failed\n\0");
        #[cfg(any(feature="test-fault-guard",feature="test-fault-supervisor"))]
        log(b"IndianOS: user fault isolation experiment complete\n\0");
        #[cfg(not(any(feature="test-fault-guard",feature="test-fault-supervisor")))]
        log(b"IndianOS: ring-3 user program experiment complete\n\0");
        #[cfg(feature="test-r029-userspace")]
        {
            need(crate::gui::user_surface_verified(),
                b"IndianOS: FATAL R029 ring3 surface lifecycle incomplete\n\0");
            log(b"IndianOS: R029 ring3 command-owned two-window surfaces PASSED\n\0");
        }
    }
    #[cfg(feature="normal-init")]
    {
        log(b"IndianOS: normal boot starting native PID1\n\0");
        // This production normal-init profile does not enable the R031
        // writable Files experiment or the R028 network development path.
        // Explicit UART evidence is consumed by the real QEMU negative test.
        #[cfg(all(not(feature="test-r031-vfs"),not(feature="test-r028-network")))]
        log(b"IndianOS normal boot negative-control: experimental writable VFS and NIC disabled\n\0");

        let mut table=ProcessTable::empty();
        if !unsafe{indianos_process_table_init(&mut table)} {
            recover_init(b"IndianOS recovery: reason=pid1-table-failed\n\0")
        }
        let init_pcb=unsafe{indianos_process_create(&mut table)};
        if init_pcb.is_null() || unsafe{(*init_pcb).pid}!=1 {
            recover_init(b"IndianOS recovery: reason=pid1-allocation-failed\n\0")
        }
        let clean=unsafe{x86_64_user_process_run(init_pcb,init,init_size) &&
                         indianos_process_success(init_pcb)};
        if !clean {
            recover_init(b"IndianOS recovery: reason=pid1-failed\n\0")
        }
        log(b"IndianOS: normal PID1 exited and resources reclaimed\n\0");
        recover_init(b"IndianOS recovery: reason=pid1-stopped\n\0")
    }
    #[cfg(feature="test-pagefault")]
    {
        log(b"IndianOS: triggering intentional page fault\n\0");
        unsafe {
            asm!("mov rax, qword ptr [rax]",
                 inout("rax")0x0000_7fff_0000_0000u64=>_,
                 options(nostack,readonly));
        }
    }
    halt()
}

#[cfg(test)]
mod recovery_tests{
    use super::*;
    #[cfg(feature="normal-desktop")]
    fn desktop_config()->[u8;64]{
        let mut config=[0;64];config[..8].copy_from_slice(b"INDVOL01");
        config[16..32].fill(1);config[32..48].fill(2);
        config[48..56].copy_from_slice(&40u64.to_le_bytes());
        config[56..64].copy_from_slice(&100u64.to_le_bytes());config
    }
    #[cfg(feature="normal-desktop")]
    #[test]fn desktop_selection_requires_complete_canonical_explicit_identity(){
        let config=desktop_config();let selection=desktop_volume_selection(&config).unwrap();
        assert_eq!(selection.partition.index,0);assert_eq!(selection.partition.start,40);
        assert_eq!(selection.partition.sectors,100);assert_eq!(selection.disk_guid,[1;16]);
        assert_eq!(selection.unique_partition_guid,[2;16]);
        assert!(desktop_volume_selection(&config[..63]).is_none());
        let mut long=config.to_vec();long.push(0);
        assert!(desktop_volume_selection(&long).is_none());
        for offset in [0,12]{
            let mut invalid=config;invalid[offset]^=0xff;
            assert!(desktop_volume_selection(&invalid).is_none());
        }
        for range in [16..32,32..48,48..56,56..64]{
            let mut invalid=config;invalid[range].fill(0);
            assert!(desktop_volume_selection(&invalid).is_none());
        }
        let mut invalid=config;invalid[8..12].copy_from_slice(&128u32.to_le_bytes());
        assert!(desktop_volume_selection(&invalid).is_none());
        let mut invalid=config;invalid[48..56].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(desktop_volume_selection(&invalid).is_none());
    }
    #[cfg(feature="normal-desktop")]
    fn desktop_elf()->std::vec::Vec<u8>{
        let mut image=std::vec![0;4097];
        image[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        image[16..18].copy_from_slice(&2u16.to_le_bytes());
        image[18..20].copy_from_slice(&62u16.to_le_bytes());
        image[20..24].copy_from_slice(&1u32.to_le_bytes());
        image[24..32].copy_from_slice(&crate::syscall::USER_MIN.to_le_bytes());
        image[32..40].copy_from_slice(&64u64.to_le_bytes());
        image[52..54].copy_from_slice(&64u16.to_le_bytes());
        image[54..56].copy_from_slice(&56u16.to_le_bytes());
        image[56..58].copy_from_slice(&1u16.to_le_bytes());
        image[64..68].copy_from_slice(&1u32.to_le_bytes());
        image[68..72].copy_from_slice(&5u32.to_le_bytes());
        image[72..80].copy_from_slice(&4096u64.to_le_bytes());
        image[80..88].copy_from_slice(&crate::syscall::USER_MIN.to_le_bytes());
        image[96..104].copy_from_slice(&1u64.to_le_bytes());
        image[104..112].copy_from_slice(&4096u64.to_le_bytes());
        image[112..120].copy_from_slice(&4096u64.to_le_bytes());image[4096]=0xc3;image
    }
    #[cfg(feature="normal-desktop")]
    #[test]fn desktop_preflight_validates_all_four_services_before_admission(){
        let valid=desktop_elf();assert!(desktop_service_images_valid([&valid;4]));
        let invalid=[0u8;64];
        for slot in 0..4{
            let mut services=[valid.as_slice();4];services[slot]=&invalid;
            assert!(!desktop_service_images_valid(services));
        }
        let mut writable_code=valid.clone();writable_code[68]=7;
        assert!(!desktop_service_images_valid([&valid,&valid,&valid,&writable_code]));
        assert!(!desktop_service_images_valid([&valid,&valid,&valid,&valid[..4096]]));
    }
    fn feed(line:&mut RecoveryLine,bytes:&[u8])->std::vec::Vec<RecoveryCommand>{
        bytes.iter().filter_map(|b|line.feed(*b)).collect()
    }
    #[test]fn recovery_commands_are_bounded_and_explicit(){
        let mut line=RecoveryLine::new();
        assert_eq!(feed(&mut line,b" help \r\nstatus\nhalt\r"),
            [RecoveryCommand::Help,RecoveryCommand::Status,RecoveryCommand::Halt]);
        assert_eq!(feed(&mut line,b"\n\r\n"),[]);
        assert_eq!(feed(&mut line,b"write /boot x\nreboot\nHELP\n"),
            [RecoveryCommand::Unknown;3]);
    }
    #[test]fn recovery_editing_and_capacity_boundary(){
        let mut line=RecoveryLine::new();
        assert_eq!(feed(&mut line,b"\x08\x7fstatux\x08s\n"),[RecoveryCommand::Status]);
        let mut full=[b' ';RECOVERY_LINE_BYTES];full[..4].copy_from_slice(b"help");
        assert!(feed(&mut line,&full).is_empty());
        assert_eq!(line.feed(b'\n'),Some(RecoveryCommand::Help));
    }
    #[test]fn recovery_overflow_and_controls_poison_whole_line(){
        for bad in [0,1,9,27,128,255]{
            let mut line=RecoveryLine::new();
            assert_eq!(line.feed(bad),None);
            assert_eq!(feed(&mut line,b"\x08halt\nstatus\n"),
                [RecoveryCommand::Rejected,RecoveryCommand::Status]);
        }
        let mut line=RecoveryLine::new();
        assert!(feed(&mut line,&[b' ';RECOVERY_LINE_BYTES+1]).is_empty());
        assert_eq!(feed(&mut line,b"\x08halt\r\nhelp\n"),
            [RecoveryCommand::Rejected,RecoveryCommand::Help]);
    }
}
