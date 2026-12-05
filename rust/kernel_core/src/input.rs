//! R014: bounded polling console input for single-core QEMU/OVMF.
//! COM1 receives bytes from QEMU -serial stdio; legacy PS/2 set-1 keyboard
//! has a physical-only desktop ingress and an optional single-BSP IRQ1 path.
//! No untrusted byte is interpreted as an escape sequence.
use core::arch::asm;
use core::sync::atomic::{AtomicU64,Ordering};
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
unsafe extern "C" {fn serial_write(message:*const core::ffi::c_char);}

#[inline(always)]
unsafe fn inb(port:u16)->u8 {
    let value:u8;
    unsafe{asm!("in al, dx",out("al")value,in("dx")port,options(nomem,nostack,preserves_flags));}
    value
}
#[inline(always)]
unsafe fn outb(port:u16,value:u8){
    unsafe{asm!("out dx, al",in("dx")port,in("al")value,options(nomem,nostack,preserves_flags));}
}
const COM1:u16=0x3f8;
const PS2_STATUS:u16=0x64;
const PS2_DATA:u16=0x60;
const KEYMAP:[u8;128]={
    let mut a=[0;128];
    a[2]=b'1';a[3]=b'2';a[4]=b'3';a[5]=b'4';a[6]=b'5';
    a[7]=b'6';a[8]=b'7';a[9]=b'8';a[10]=b'9';a[11]=b'0';
    a[12]=b'-';a[13]=b'=';a[14]=8;a[15]=b'\t';
    a[16]=b'q';a[17]=b'w';a[18]=b'e';a[19]=b'r';a[20]=b't';
    a[21]=b'y';a[22]=b'u';a[23]=b'i';a[24]=b'o';a[25]=b'p';
    a[26]=b'[';a[27]=b']';a[28]=b'\n';
    a[30]=b'a';a[31]=b's';a[32]=b'd';a[33]=b'f';a[34]=b'g';
    a[35]=b'h';a[36]=b'j';a[37]=b'k';a[38]=b'l';a[39]=b';';
    a[40]=b'\'';a[41]=b'\x60';a[43]=b'\\';
    a[44]=b'z';a[45]=b'x';a[46]=b'c';a[47]=b'v';a[48]=b'b';
    a[49]=b'n';a[50]=b'm';a[51]=b',';a[52]=b'.';a[53]=b'/';
    a[57]=b' ';
    a
};
const SHIFTED:[u8;128]={
    let mut a=KEYMAP;
    a[2]=b'!';a[3]=b'@';a[4]=b'#';a[5]=b'$';a[6]=b'%';
    a[7]=b'^';a[8]=b'&';a[9]=b'*';a[10]=b'(';a[11]=b')';
    a[12]=b'_';a[13]=b'+';a[26]=b'{';a[27]=b'}';
    a[39]=b':';a[40]=b'"';a[41]=b'~';a[43]=b'|';
    a[51]=b'<';a[52]=b'>';a[53]=b'?';
    a
};
/// Bounded, stateful Set-1 decoder for the actual legacy 8042 keyboard.
/// Only committed make codes become characters. Ctrl/Alt modified keys do
/// not accidentally perform the unmodified GUI/Terminal shortcut.
#[derive(Default)]
pub(crate) struct ScanDecoder{
    shift_left:bool,shift_right:bool,caps:bool,caps_down:bool,extended:bool,
    ctrl_left:bool,ctrl_right:bool,alt_left:bool,alt_right:bool,
    pause_remaining:u8,
}
impl ScanDecoder{
    /// A discarded primary transfer may have been a modifier break or prefix.
    /// Keep the committed lock choice, but forget all untrustworthy held and
    /// multi-byte state. The discarded byte never produces input.
    fn feed_transfer(&mut self,status:u8,code:u8)->Option<u8>{
        if status&1==0 || status&0x20!=0{return None;}
        if lost_keyboard_transfer(status,code){
            let caps=self.caps;
            *self=Self::default();
            self.caps=caps;
            return None;
        }
        self.feed(code)
    }

    pub(crate) fn feed(&mut self,code:u8)->Option<u8>{
        if self.pause_remaining>0{
            self.pause_remaining-=1;
            return None;
        }
        // Pause sends E1 1D 45 E1 9D C5, NOT a character or Ctrl.
        if code==0xe1{
            self.extended=false;
            self.pause_remaining=5;
            return None;
        }
        if code==0xe0{
            self.extended=true;
            return None;
        }
        let released=code&0x80!=0;
        let key=code&0x7f;
        if self.extended{
            self.extended=false;
            match key{
                0x1d=>{self.ctrl_right=!released;return None;},
                0x38=>{self.alt_right=!released;return None;},
                // Extended cursor keys are the existing bounded shell
                // history codes, not printable input or ANSI escapes.
                0x48 if !released&&!self.modifiers_active()=>return Some(0x10),
                0x50 if !released&&!self.modifiers_active()=>return Some(0x0e),
                // Keypad Enter and Slash remain usable in the native shell.
                0x1c if !released&&!self.modifiers_active()=>return Some(b'\n'),
                0x35 if !released&&!self.modifiers_active()=>return Some(b'/'),
                _=>return None,
            }
        }
        match key{
            0x2a=>{self.shift_left=!released;return None;},
            0x36=>{self.shift_right=!released;return None;},
            0x1d=>{self.ctrl_left=!released;return None;},
            0x38=>{self.alt_left=!released;return None;},
            0x3a=>{
                if !released&&!self.caps_down{self.caps=!self.caps;}
                self.caps_down=!released;
                return None;
            },
            _=>{},
        }
        if released||self.modifiers_active(){return None;}
        let shift=self.shift_left||self.shift_right;
        let mut byte=if shift{SHIFTED[key as usize]}else{KEYMAP[key as usize]};
        // Shift and CapsLock combine via XOR only for letters.
        if byte.is_ascii_alphabetic() && (shift!=self.caps){
            byte=byte.to_ascii_uppercase();
        }
        filter(byte)
    }
    fn modifiers_active(&self)->bool{
        self.ctrl_left||self.ctrl_right||self.alt_left||self.alt_right
    }
}
pub(crate) fn filter(b:u8)->Option<u8>{
    match b {
        b'\r'|b'\n'=>Some(b'\n'),
        b'\t'=>Some(b'\t'), // Bounded Terminal editing/completion control.
        8|127=>Some(8),
        0x10|0x0e=>Some(b), // R015 history navigation
        32..=126=>Some(b),
        _=>None,
    }
}
/// A physical transfer was lost. Consumers must reject the current command,
/// not interpret the remaining bytes as a shortened, valid request.
pub(crate) const INPUT_LOST:u8=0;
struct PhysicalDecoder{scan:ScanDecoder,quarantined:bool}
impl PhysicalDecoder{
    const fn new()->Self{Self{scan:ScanDecoder{
    shift_left:false,shift_right:false,caps:false,caps_down:false,extended:false,
    ctrl_left:false,ctrl_right:false,alt_left:false,alt_right:false,
    pause_remaining:0
    },quarantined:false}}
    fn feed_transfer(&mut self,status:u8,code:u8)->Option<u8>{
        if status&1==0||status&0x20!=0{return None;}
        let byte=self.scan.feed_transfer(status,code);
        if lost_keyboard_transfer(status,code){
            if self.quarantined{return None;}
            self.quarantined=true;return Some(INPUT_LOST);
        }
        if self.quarantined{
            if byte==Some(b'\n'){self.quarantined=false;return byte;}
            return None;
        }
        byte
    }
}
static mut PHYSICAL:PhysicalDecoder=PhysicalDecoder::new();
/// Start a fresh trusted desktop input session with IF=0 on the single BSP.
/// Discard software input from the old service without consuming AUX data or
/// changing AUX configuration. Normal Desktop first masks both input IRQs.
/// Physical provenance stays live.
pub(crate) fn reset_physical_session(){
    #[cfg(feature="normal-desktop")]
    disable_desktop_irqs();
    unsafe{PHYSICAL=PhysicalDecoder::new();}
    #[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
    unsafe{QUEUE=KeyboardQueue::new();}
}
/// Counts physical bytes AFTER a valid 8042 keyboard make-code has been
/// consumed. Serial/UART input does not affect this counter.
static PS2_KEYS_ACCEPTED:AtomicU64=AtomicU64::new(0);
pub(crate) fn physical_keys_accepted()->u64{
    PS2_KEYS_ACCEPTED.load(Ordering::Relaxed)
}
#[cfg(not(test))]
fn mark_physical_key(byte:u8)->u8{
    if PS2_KEYS_ACCEPTED.fetch_add(1,Ordering::Relaxed)==0{
        unsafe extern "C" {fn serial_write(message:*const core::ffi::c_char);}
        unsafe{
            serial_write(b"IndianOS: R047 genuine PS2 keyboard byte accepted by kernel input\n\0"
                .as_ptr().cast());
        }
    }
    byte
}
#[cfg(test)]
fn mark_physical_key(byte:u8)->u8{
    PS2_KEYS_ACCEPTED.fetch_add(1,Ordering::Relaxed);
    byte
}
/// Read only error-free set-1 bytes from the primary PS/2 controller port.
fn valid_keyboard_status(status:u8)->bool{
    status&0x01!=0 && status&0xe0==0 // OBF, !AUX, !timeout, !parity
}
/// Set-1 devices report an overrun/key-detection error with 00 or FF even
/// when the controller itself reports a clean transfer. A lost scan code can
/// splice a command or strand a modifier, so this has the same cancellation
/// contract as parity/timeout. AUX payload bytes are never keyboard errors.
fn lost_keyboard_transfer(status:u8,code:u8)->bool{
    status&0x21==0x01&&(!valid_keyboard_status(status)||matches!(code,0x00|0xff))
}
#[cfg(any(test,feature="test-irq-keyboard",feature="normal-desktop"))]
const QUEUE_SIZE:usize=128;
#[cfg(any(test,feature="test-irq-keyboard",feature="normal-desktop"))]
struct KeyboardQueue{bytes:[u8;QUEUE_SIZE],read:usize,write:usize,quarantined:bool}
#[cfg(any(test,feature="test-irq-keyboard",feature="normal-desktop"))]
impl KeyboardQueue{
    const fn new()->Self{Self{bytes:[0;QUEUE_SIZE],read:0,write:0,quarantined:false}}
    fn push(&mut self,byte:u8){
        if self.quarantined{
            if byte!=b'\n'{return;}
            // A loss marker occupies at most one slot while quarantined.
            self.bytes[self.write]=byte;self.write=(self.write+1)%QUEUE_SIZE;
            self.quarantined=false;return;
        }
        let next=(self.write+1)%QUEUE_SIZE;
        if next==self.read{
            // Never execute an old prefix after silently dropping its suffix
            // or delimiter. Discard pending text and publish loss explicitly.
            self.bytes.fill(0);self.read=0;self.write=1;
            self.bytes[0]=INPUT_LOST;self.quarantined=true;
            if byte==b'\n'{self.push(byte);}
            return;
        }
        self.bytes[self.write]=byte;self.write=next;
    }
    fn pop(&mut self)->Option<u8>{
        if self.read==self.write{return None;}
        let byte=self.bytes[self.read];self.bytes[self.read]=0;
        self.read=(self.read+1)%QUEUE_SIZE;Some(byte)
    }
}
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
static mut QUEUE:KeyboardQueue=KeyboardQueue::new();
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
static IRQ_EVENTS:AtomicU64=AtomicU64::new(0);
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
static mut IRQ_ACTIVE:bool=false;
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
static mut REPORTED_PS2_PENDING:bool=false;

/// Caller runs with IF=0 (IDT interrupt gate, single BSP). Queue producer
/// is IRQ1, queue consumer is the READ syscall's synchronous trap handler.
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
fn enqueue(ch:u8) {
    unsafe{(&mut *core::ptr::addr_of_mut!(QUEUE)).push(ch);}
}
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
fn dequeue()->Option<u8>{
    unsafe{(&mut *core::ptr::addr_of_mut!(QUEUE)).pop()}
}
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
fn io_wait(){unsafe{outb(0x80,0)}}
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
fn wait_input()->bool{
    for _ in 0..100_000{
        if unsafe{inb(PS2_STATUS)}&2==0{return true;}
    }
    false
}
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
fn wait_output()->Option<u8>{
    for _ in 0..100_000{
        if unsafe{inb(PS2_STATUS)}&1!=0{
            return Some(unsafe{inb(PS2_DATA)});
        }
    }
    None
}
// Reserve one supervisor-only virtual page for local-APIC MMIO. Limine's
// HHDM need not map reserved device memory (0xFEE00000), so directly
// dereferencing APIC_BASE + HHDM can fault. Page-table frames themselves
// are ordinary PMM RAM and are reachable through the HHDM.
#[cfg(all(any(feature="test-irq-keyboard",feature="normal-desktop"),not(feature="test-slint-session-clock")))]
unsafe fn map_local_apic(physical:u64)->Option<*mut u32>{
    const MASK:u64=0x000f_ffff_ffff_f000;
    const VA:u64=0xffff_fe00_0000_0000;
    const PRESENT_WRITE:u64=0x003;
    unsafe extern "C" {fn pmm_allocate_frame(out:*mut u64)->bool;}
    if physical&0xfff!=0{return None;}
    let mut offset=0u64;
    if !unsafe{crate::boot::boot_hhdm_offset(&mut offset)}{return None;}
    let cr3:u64;
    unsafe{asm!("mov {}, cr3",out(reg)cr3,options(nostack,nomem,preserves_flags));}
    let mut table=cr3&MASK;
    // Walk PML4, PDPT, PD, creating only missing intermediate tables.
    // VA lies in the kernel half and is inherited by user CR3 clones.
    for shift in [39u64,30,21]{
        let idx=((VA>>shift)&511) as usize;
        let entry=unsafe{((table+offset) as *mut u64).add(idx)};
        let value=unsafe{core::ptr::read_volatile(entry)};
        if value&1!=0{
            if value&(1<<7)!=0{return None;} // huge page: cannot descend
            table=value&MASK;
        }else{
            let mut frame=0u64;
            if !unsafe{pmm_allocate_frame(&mut frame)}||frame==0||frame&0xfff!=0{return None;}
            let page=frame.checked_add(offset)? as *mut u64;
            for i in 0..512{unsafe{core::ptr::write_volatile(page.add(i),0);}}
            unsafe{core::ptr::write_volatile(entry,frame|PRESENT_WRITE);}
            table=frame;
        }
    }
    let pte=unsafe{((table+offset) as *mut u64).add(((VA>>12)&511) as usize)};
    let old=unsafe{core::ptr::read_volatile(pte)};
    if old&1!=0 && old&MASK!=physical{return None;}
    // PCD + PWT for uncached device access; never user-accessible.
    unsafe{
        core::ptr::write_volatile(pte,physical|PRESENT_WRITE|0x18);
        asm!("invlpg [{}]",in(reg)VA,options(nostack,preserves_flags));
    }
    Some(VA as *mut u32)
}
/// Legacy PIC/PS2 initialization is opt-in, uniprocessor and must occur
/// after IDT 0x21 is ready, with IF masked. Other PIC IRQs stay masked.
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
pub(crate) fn enable_irq1()->bool{
    // The PIC-only QEMU CPU profile has no IA32_APIC_BASE MSR; probing
    // the APIC CPUID bit avoids #GP from unconditional RDMSR.
    if unsafe{core::arch::x86_64::__cpuid(1)}.edx&(1<<9)!=0{
        let mut apic_lo:u32;
        let apic_hi:u32;
        unsafe{asm!("rdmsr",in("ecx")0x1bu32,
            out("eax")apic_lo,out("edx")apic_hi,options(nostack,preserves_flags));}
        if apic_lo&(1<<10)!=0{return false;} // x2APIC requires separate routing
        // OVMF leaves the local APIC active. The 8259 output is wired
        // to LINT0 (ExtINT), not directly to CPU INTR. Disabling the
        // APIC breaks firmware on some QEMU CPU profiles; configure the
        // architectural virtual-wire route instead.
        if apic_lo&(1<<11)!=0{
            let base=((apic_hi as u64)<<32)|((apic_lo as u64)&0xffff_f000);
            #[cfg(not(feature="test-slint-session-clock"))]
            let Some(apic)=(unsafe{map_local_apic(base)})else{return false;};
            // The optional timer and PS/2 virtual wire use the same
            // validated UC page, never separate aliases of the APIC.
            #[cfg(feature="test-slint-session-clock")]
            let Some(apic)=(unsafe{crate::timer::slint_clock_input_page(base)})else{return false;};
            unsafe{
                let svr=core::ptr::read_volatile(apic.add(0xf0/4));
                let svr=if cfg!(feature="normal-desktop"){(svr&!0xff)|0xff}else{svr};
                core::ptr::write_volatile(apic.add(0xf0/4),svr|0x100);
                #[cfg(feature="normal-desktop")]
                {
                    let max_lvt=(core::ptr::read_volatile(apic.add(0x30/4))>>16)&0xff;
                    for (index,register) in [(0u32,0x320),(1,0x330),(2,0x340),(4,0x360),(5,0x370)]{
                        if index<=max_lvt{
                            let value=core::ptr::read_volatile(apic.add(register/4));
                            core::ptr::write_volatile(apic.add(register/4),value|(1<<16));
                        }
                    }
                }
                // LINT0 ExtINT, physical destination, unmasked.
                core::ptr::write_volatile(apic.add(0x350/4),0x700);
            }
        }
    }
    unsafe{
        outb(0x20,0x11);io_wait();outb(0xa0,0x11);io_wait();
        outb(0x21,0x20);io_wait();outb(0xa1,0x28);io_wait();
        outb(0x21,0x04);io_wait();outb(0xa1,0x02);io_wait();
        outb(0x21,0x01);io_wait();outb(0xa1,0x01);io_wait();
        let (master,slave)=pic_input_masks(cfg!(feature="normal-desktop"));
        outb(0x21,master);outb(0xa1,slave);
        // Complete any stale in-service state carried across firmware boot.
        // During single-core setup IF is disabled; no handler is active.
        for _ in 0..8{outb(0xa0,0x20);outb(0x20,0x20);io_wait();}
        outb(0x22,0x70);io_wait();outb(0x23,0);io_wait();
    }
    // Firmware may leave an unread scan code. If a stale byte holds OBF
    // high, later QEMU sendkey events cannot assert a new IRQ1 edge.
    // Disable port 1 before reading the controller configuration.
    if !wait_input(){return false;}
    #[cfg(feature="normal-desktop")]
    {
        // F4 was acknowledged before IRQ arming. Pause AUX clock while the
        // controller command-byte reply uses the same shared output port.
        unsafe{outb(PS2_STATUS,0xa7);}
        if !wait_input(){return false;}
    }
    unsafe{outb(PS2_STATUS,0xad);}
    for _ in 0..32 {
        if unsafe{inb(PS2_STATUS)}&1==0{break;}
        let _=unsafe{inb(PS2_DATA)};
    }
    if !wait_input(){return false;}
    unsafe{outb(PS2_STATUS,0x20);}
    let Some(conf)=wait_output()else{return false;};
    if !wait_input(){return false;}
    unsafe{outb(PS2_STATUS,0x60);}
    if !wait_input(){return false;}
    // IRQ1 on, translation to set-1 on, PS/2 port 1 clock enabled.
    let config=if cfg!(feature="normal-desktop"){(conf|0x43)&!0x30}else{(conf|0x41)&!0x10};
    unsafe{outb(PS2_DATA,config);}
    if !wait_input(){return false;}
    unsafe{outb(PS2_STATUS,0xae);}
    if !wait_input(){return false;}
    // Drop any controller responses from firmware/programming.
    for _ in 0..32{
        if unsafe{inb(PS2_STATUS)}&1==0{break;}
        let _=unsafe{inb(PS2_DATA)};
    }
    // Scan codes arriving through the PS/2 controller must be read by IRQ1.
    unsafe{QUEUE=KeyboardQueue::new();PHYSICAL=PhysicalDecoder::new();IRQ_ACTIVE=true;}
    IRQ_EVENTS.store(0,Ordering::Relaxed);
    true
}
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
pub(crate) fn irq_count()->u64{IRQ_EVENTS.load(Ordering::Relaxed)}
#[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
#[no_mangle]
pub extern "C" fn x86_64_keyboard_irq_dispatch(){
    let before=IRQ_EVENTS.fetch_add(1,Ordering::Relaxed);
    if before==0 {
        let message:&[u8]=if cfg!(feature="normal-desktop"){
            b"IndianOS: G5 normal IRQ1 delivered\n\0"
        }else{b"IndianOS: R014.2 IRQ1 first interrupt delivered\n\0"};
        unsafe {serial_write(message.as_ptr().cast());}
    }
    #[cfg(feature="normal-desktop")]
    drain_desktop_controller();
    #[cfg(not(feature="normal-desktop"))]
    {
    let status=unsafe{inb(PS2_STATUS)};
    if status&1!=0&&status&0x20==0 {
        let code=unsafe{inb(PS2_DATA)};
        if let Some(ch)=unsafe{(&mut *core::ptr::addr_of_mut!(PHYSICAL)).feed_transfer(status,code)}{
            enqueue(ch);
        }
    }
    }
    unsafe{outb(0x20,0x20);} // specific master PIC EOI
}
/// Only keyboard IRQ1, slave cascade IRQ2 and mouse IRQ12 are admitted.
#[cfg(any(test,feature="test-irq-keyboard",feature="normal-desktop"))]
fn pic_input_masks(mouse:bool)->(u8,u8){if mouse{(0xf9,0xef)}else{(0xfd,0xff)}}
#[cfg(feature="normal-desktop")]
pub(crate) fn enable_desktop_irqs()->bool{
    crate::ps2_mouse::reset_irq_session();
    MOUSE_IRQ_EVENTS.store(0,Ordering::Relaxed);
    KEY_IRQ_BYTES.store(0,Ordering::Relaxed);MOUSE_IRQ_PACKETS.store(0,Ordering::Relaxed);
    if !enable_irq1(){disable_desktop_irqs();return false;}
    true
}
/// Caller holds IF=0. Recovery must never leave input IRQs targeting retired
/// service state, or let the polling controller command path race an ISR.
#[cfg(feature="normal-desktop")]
pub(crate) fn disable_desktop_irqs(){
    unsafe{outb(0x21,0xff);outb(0xa1,0xff);IRQ_ACTIVE=false;QUEUE=KeyboardQueue::new();}
    crate::ps2_mouse::reset_irq_session();
}
#[cfg(feature="normal-desktop")]
pub(crate) fn prepare_desktop_controller()->bool{
    disable_desktop_irqs();
    // Quiesce both device clocks before discarding the retired incarnation's
    // bytes. No live process owns input yet; recovery cannot splice a stale
    // modifier break, mouse press or command suffix into a replacement app.
    for command in [0xadu8,0xa7]{
        if !wait_input(){return false;}
        unsafe{outb(PS2_STATUS,command);}
    }
    if !wait_input(){return false;}
    for _ in 0..64{
        if unsafe{inb(PS2_STATUS)}&1==0{return true;}
        let _=unsafe{inb(PS2_DATA)};
    }
    (unsafe{inb(PS2_STATUS)})&1==0
}
#[cfg(feature="normal-desktop")]
fn drain_desktop_controller(){
    // IRQ1/12 share the controller's one output register. Route by AUX status
    // rather than assuming the interrupt vector owns the head byte. Otherwise
    // a mouse byte ahead of a keyboard byte can strand the keyboard's edge.
    drain_controller_with(||unsafe{inb(PS2_STATUS)},||unsafe{inb(PS2_DATA)},|status,byte|{
        if let Some(ch)=unsafe{(&mut *core::ptr::addr_of_mut!(PHYSICAL)).feed_transfer(status,byte)}{
            enqueue(ch);
            if ch!=INPUT_LOST&&KEY_IRQ_BYTES.fetch_add(1,Ordering::Relaxed)==0{
                unsafe{serial_write(b"IndianOS: G5 normal IRQ keyboard data queued\n\0".as_ptr().cast());}
            }
        }
    },|status,byte|{
            if crate::ps2_mouse::irq_transfer(status,byte)&&MOUSE_IRQ_PACKETS.fetch_add(1,Ordering::Relaxed)==0{
                unsafe{serial_write(b"IndianOS: G5 normal IRQ mouse packet queued\n\0".as_ptr().cast());}
            }
    });
}
#[cfg(any(test,feature="normal-desktop"))]
fn drain_controller_with<S,R,K,M>(mut status:S,mut read:R,mut keyboard:K,mut mouse:M)
where S:FnMut()->u8,R:FnMut()->u8,K:FnMut(u8,u8),M:FnMut(u8,u8){
    for _ in 0..32{
        let state=status();if state&1==0{break;}
        let byte=read();
        if state&0x20!=0{mouse(state,byte);}else{keyboard(state,byte);}
    }
}
#[cfg(feature="normal-desktop")]
static MOUSE_IRQ_EVENTS:AtomicU64=AtomicU64::new(0);
#[cfg(feature="normal-desktop")]
static KEY_IRQ_BYTES:AtomicU64=AtomicU64::new(0);
#[cfg(feature="normal-desktop")]
static MOUSE_IRQ_PACKETS:AtomicU64=AtomicU64::new(0);
#[cfg(feature="normal-desktop")]
#[no_mangle]
pub extern "C" fn x86_64_mouse_irq_dispatch(){
    if MOUSE_IRQ_EVENTS.fetch_add(1,Ordering::Relaxed)==0{
        unsafe{serial_write(b"IndianOS: G5 normal IRQ12 delivered\n\0".as_ptr().cast());}
    }
    drain_desktop_controller();
    // Slave EOI must precede the master's cascade EOI.
    unsafe{outb(0xa0,0x20);outb(0x20,0x20);}
}
/// Production bootstrap UART ingress preserves every byte. Error transfers
/// become a nonprinting poison byte so corruption cannot splice a command.
#[cfg(feature="normal-init")]
pub(crate) fn normal_boot_byte()->Option<u8>{
    let status=unsafe{inb(COM1+5)};
    if status&1==0{return None;}
    let byte=unsafe{inb(COM1)};
    Some(normal_uart_transfer(status,byte))
}
#[cfg(feature="normal-init")]
fn normal_uart_transfer(status:u8,byte:u8)->u8{
    if status&0x1e!=0{0}else{byte}
}
pub(crate) fn poll_byte()->Option<u8>{
    #[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
    if let Some(byte)=dequeue(){return Some(physical_delivery(byte));}

    // Bounded non-blocking UART polling; the shell performs its own wait.
    if unsafe{inb(COM1+5)}&1!=0{
        let b=unsafe{inb(COM1)};
        return filter(b);
    }
    poll_physical_byte()
}
fn physical_delivery(byte:u8)->u8{
    // Loss notification is not evidence of a successfully accepted make code.
    if byte==INPUT_LOST{byte}else{mark_physical_key(byte)}
}
/// Normal desktop ingress never inspects COM1. Both sources retain their own
/// byte ownership: AUX remains for Mouse, and an armed IRQ1 owns keyboard reads.
pub(crate) fn poll_physical_byte()->Option<u8>{
    #[cfg(feature="normal-desktop")]
    if unsafe{!IRQ_ACTIVE}{return None;}
    #[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
    if let Some(byte)=dequeue(){return Some(physical_delivery(byte));}
    #[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
    if unsafe{IRQ_ACTIVE}{
        #[cfg(not(feature="normal-desktop"))]
        {
        let status=unsafe{inb(PS2_STATUS)};
        if status&1!=0&&status&0x20==0&&unsafe{!REPORTED_PS2_PENDING}{
            unsafe{
                REPORTED_PS2_PENDING=true;
                serial_write(b"IndianOS: R014.2 PS/2 data pending without IRQ1\n\0".as_ptr().cast());
                let mask=inb(0x21);
                outb(0x20,0x0a);let irr=inb(0x20);
                outb(0x20,0x0b);let isr=inb(0x20);
                if mask&0x02!=0{
                    serial_write(b"IndianOS: R014.2 PIC IRQ1 masked\n\0".as_ptr().cast());
                }else{
                    serial_write(b"IndianOS: R014.2 PIC IRQ1 unmasked\n\0".as_ptr().cast());
                }
                if irr&0x02!=0{
                    serial_write(b"IndianOS: R014.2 PIC IRR IRQ1 pending\n\0".as_ptr().cast());
                }else{
                    serial_write(b"IndianOS: R014.2 PIC IRR IRQ1 absent\n\0".as_ptr().cast());
                }
                if isr&0x02!=0{
                    serial_write(b"IndianOS: R014.2 PIC ISR IRQ1 active\n\0".as_ptr().cast());
                }
                if isr&0x01!=0{
                    serial_write(b"IndianOS: R014.2 PIC ISR IRQ0 blocking\n\0".as_ptr().cast());
                }else{
                    serial_write(b"IndianOS: R014.2 PIC ISR IRQ0 clear\n\0".as_ptr().cast());
                }
            }
        }
        }
        return None; // only IRQ1 may drain the keyboard data register
    }
    let status=unsafe{inb(PS2_STATUS)};
    // Avoid accidentally consuming auxiliary PS/2 mouse packets.
    // Do not drain AUX (mouse) packets: the GUI PS/2 mouse broker owns
    // those bytes and must be able to consume a complete three-byte frame.
    if status&1!=0&&status&0x20==0{
        let code=unsafe{inb(PS2_DATA)};
        return unsafe{(&mut *core::ptr::addr_of_mut!(PHYSICAL)).feed_transfer(status,code)}
            .map(physical_delivery);
    }
    None
}
pub(crate) fn echo(byte:u8){
    #[cfg(any(feature="test-irq-keyboard",feature="normal-desktop"))]
    crate::console::echo(byte);
    fn send(ch:u8){
        for _ in 0..100_000 {
            if unsafe{inb(COM1+5)}&0x20!=0 {
                unsafe{outb(COM1,ch);}
                return;
            }
        }
    }
    match byte{
        8=>{send(8);send(b' ');send(8);}
        b'\n'=>{send(b'\r');send(b'\n');}
        32..=126=>send(byte),
        _=>{}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn normal_irq_controller_routes_mixed_bytes_once_and_bounds_a_stuck_stream(){
        let mut states=[0x21,0x01,0x61,0x81,0x00].into_iter();
        let mut bytes=[8,0x1e,0xff,0x30].into_iter();
        let mut keys=std::vec::Vec::new();let mut mouse=std::vec::Vec::new();
        drain_controller_with(||states.next().unwrap(),||bytes.next().unwrap(),
            |state,byte|keys.push((state,byte)),|state,byte|mouse.push((state,byte)));
        assert_eq!(keys,[(0x01,0x1e),(0x81,0x30)]);
        assert_eq!(mouse,[(0x21,8),(0x61,0xff)]);
        let mut reads=0;let mut routed=0;
        drain_controller_with(||0x21,||{reads+=1;8},|_,_|panic!("AUX stolen by keyboard"),|_,_|routed+=1);
        assert_eq!((reads,routed),(32,32));
        assert_eq!(pic_input_masks(true),(0xf9,0xef));
        assert_eq!(pic_input_masks(false),(0xfd,0xff));
    }
    #[test]
    fn ps2_set1_letters_case_and_release(){
        let mut keys=ScanDecoder::default();
        assert_eq!(keys.feed(0x1e),Some(b'a'));
        assert_eq!(keys.feed(0x9e),None);
        assert_eq!(keys.feed(0x2a),None);
        assert_eq!(keys.feed(0x1e),Some(b'A'));
        assert_eq!(keys.feed(0xaa),None);
        assert_eq!(keys.feed(0x3a),None);
        assert_eq!(keys.feed(0x1e),Some(b'A'));
        assert_eq!(keys.feed(0x2a),None);
        assert_eq!(keys.feed(0x1e),Some(b'a'));
    }
    #[test]
    fn irq_fifo_wraps_and_never_overwrites(){
        let mut queue=KeyboardQueue::new();
        for ch in 0..127u8{queue.push(ch);}
        let mut result=std::vec::Vec::new();
        while let Some(ch)=queue.pop(){result.push(ch);}
        assert_eq!(result.len(),127);
        assert_eq!(result[0],0);
        assert_eq!(result[126],126);
        assert_eq!(queue.pop(),None);
        queue.push(b'Z');assert_eq!(queue.pop(),Some(b'Z'));
    }
    #[test]
    fn lost_irq_suffix_is_never_replayed_as_a_shortened_command(){
        for delimiter_at_overflow in [false,true]{
            let mut queue=KeyboardQueue::new();
            for _ in 0..127{queue.push(b'x');}
            queue.push(if delimiter_at_overflow{b'\n'}else{b'e'});
            assert_eq!(queue.pop(),Some(INPUT_LOST));
            if !delimiter_at_overflow{
                for &byte in b"write forged\x08\t"{queue.push(byte);}
                assert_eq!(queue.pop(),None);
                queue.push(b'\n');
            }
            assert_eq!(queue.pop(),Some(b'\n'));
            assert_eq!(queue.pop(),None);
            for &byte in b"cat\n"{queue.push(byte);}
            for &byte in b"cat\n"{assert_eq!(queue.pop(),Some(byte));}
            assert_eq!(queue.pop(),None);
        }
    }
    #[test]
    fn queue_overflow_after_partial_consume_scrubs_old_and_new_fragments(){
        let mut queue=KeyboardQueue::new();
        for _ in 0..100{queue.push(b'a');}
        for _ in 0..80{assert_eq!(queue.pop(),Some(b'a'));}
        for _ in 0..108{queue.push(b'b');}
        assert_eq!(queue.pop(),Some(INPUT_LOST));
        assert_eq!(queue.pop(),None);
        queue.push(b'\n');assert_eq!(queue.pop(),Some(b'\n'));
        // A second loss, even before draining the new marker, stays bounded.
        for _ in 0..256{queue.push(b'c');}
        queue.push(b'\n');
        assert_eq!(queue.pop(),Some(INPUT_LOST));
        assert_eq!(queue.pop(),Some(b'\n'));assert_eq!(queue.pop(),None);
    }
    #[test]
    fn physical_corruption_cancels_text_until_an_unmodified_enter(){
        for bad in [0x41,0x81,0xc1]{
            let mut decoder=PhysicalDecoder::new();
            assert_eq!(decoder.feed_transfer(1,0x11),Some(b'w'));
            assert_eq!(decoder.feed_transfer(bad,0x13),Some(INPUT_LOST));
            assert_eq!(decoder.feed_transfer(bad,0x13),None);
            for code in [0x17,0x14,0x12,0x39,0x10,0x0e,0x0f]{
                assert_eq!(decoder.feed_transfer(1,code),None);
            }
            assert_eq!(decoder.feed_transfer(1,0x1d),None); // Ctrl press
            assert_eq!(decoder.feed_transfer(1,0x1c),None); // modified Enter
            assert_eq!(decoder.feed_transfer(1,0x9d),None);
            assert_eq!(decoder.feed_transfer(1,0x1c),Some(b'\n'));
            assert_eq!(decoder.feed_transfer(1,0x1e),Some(b'a'));
        }
    }
    #[test]
    fn device_overrun_cancels_partial_commands_and_requires_a_fresh_delimiter(){
        for overrun in [0x00,0xff]{
            let mut decoder=PhysicalDecoder::new();
            for code in [0x11,0x13,0x17]{
                assert!(decoder.feed_transfer(1,code).is_some()); // "wri"
            }
            assert_eq!(decoder.feed_transfer(1,overrun),Some(INPUT_LOST));
            assert_eq!(decoder.feed_transfer(1,overrun),None); // one marker per loss episode
            for code in [0x14,0x12,0x39,0x10,0x0e,0x0f]{
                assert_eq!(decoder.feed_transfer(1,code),None);
            }
            assert_eq!(decoder.feed_transfer(1,0x1d),None);
            assert_eq!(decoder.feed_transfer(1,0x1c),None); // Ctrl+Enter is not recovery
            assert_eq!(decoder.feed_transfer(1,0x9d),None);
            assert_eq!(decoder.feed_transfer(1,0x1c),Some(b'\n'));
            assert_eq!(decoder.feed_transfer(1,0x1e),Some(b'a'));
            assert_eq!(decoder.feed_transfer(1,overrun),Some(INPUT_LOST));
        }
    }
    #[test]
    fn device_error_resets_held_and_multibyte_state_but_preserves_caps_lock(){
        for overrun in [0x00,0xff]{
            for prefix in [0x2a,0x36,0x1d,0x38,0xe0,0xe1]{
                let mut decoder=PhysicalDecoder::new();
                assert_eq!(decoder.feed_transfer(1,0x3a),None);
                assert_eq!(decoder.feed_transfer(1,prefix),None);
                assert_eq!(decoder.feed_transfer(1,overrun),Some(INPUT_LOST));
                assert_eq!(decoder.feed_transfer(1,0x1c),Some(b'\n'));
                assert_eq!(decoder.feed_transfer(1,0x1e),Some(b'A'));
                // Lost CapsLock break cannot suppress the next genuine toggle.
                assert_eq!(decoder.feed_transfer(1,0x3a),None);
                assert_eq!(decoder.feed_transfer(1,0x1e),Some(b'a'));
            }
        }
    }
    #[test]
    fn device_error_classification_preserves_auxiliary_ownership(){
        for status in 0u8..=u8::MAX{
            for overrun in [0x00,0xff]{
                assert_eq!(lost_keyboard_transfer(status,overrun),status&0x21==1);
                if status&0x21!=1{
                    let mut decoder=PhysicalDecoder::new();
                    assert_eq!(decoder.feed_transfer(1,0x2a),None);
                    assert_eq!(decoder.feed_transfer(status,overrun),None);
                    assert_eq!(decoder.feed_transfer(1,0x1e),Some(b'A'));
                }
            }
        }
        // A valid Shift break shares the keyboard BAT-success byte; it is not
        // an overrun and must retain its ordinary Set-1 interpretation.
        let mut decoder=PhysicalDecoder::new();
        assert_eq!(decoder.feed_transfer(1,0x2a),None);
        assert_eq!(decoder.feed_transfer(1,0xaa),None);
        assert_eq!(decoder.feed_transfer(1,0x1e),Some(b'a'));
    }
    #[test]
    fn auxiliary_or_empty_transfers_cannot_poison_or_end_keyboard_quarantine(){
        let mut decoder=PhysicalDecoder::new();
        for status in [0,0x40,0x80,0x21,0x61,0xa1,0xe1]{
            assert_eq!(decoder.feed_transfer(status,0x1c),None);
        }
        assert_eq!(decoder.feed_transfer(1,0x1e),Some(b'a'));
        assert_eq!(decoder.feed_transfer(0x81,0x1e),Some(INPUT_LOST));
        for status in [0,0x21,0xe1]{assert_eq!(decoder.feed_transfer(status,0x1c),None);}
        assert_eq!(decoder.feed_transfer(1,0x1e),None);
        assert_eq!(decoder.feed_transfer(1,0x1c),Some(b'\n'));
        assert_eq!(decoder.feed_transfer(1,0x1e),Some(b'a'));
    }
    #[test]
    fn m1_r047_ctrl_and_alt_cannot_inject_unmodified_desktop_hotkeys(){
        let mut d=ScanDecoder::default();
        for (press,release) in [(0x1d,0x9d),(0x38,0xb8)]{
            assert_eq!(d.feed(press),None);
            for key in [0x1e,0x02,0x23,0x10,0x32,0x1c]{
                assert_eq!(d.feed(key),None,"hotkey {key:#x} must be blocked");
            }
            assert_eq!(d.feed(release),None);
            assert_eq!(d.feed(0x1e),Some(b'a'));
        }
    }
    #[test]
    fn m1_r047_extended_ctrl_alt_and_release_are_not_characters(){
        let mut d=ScanDecoder::default();
        for (down,up) in [(0x1d,0x9d),(0x38,0xb8)]{
            assert_eq!(d.feed(0xe0),None);assert_eq!(d.feed(down),None);
            assert_eq!(d.feed(0x30),None);
            assert_eq!(d.feed(0xe0),None);assert_eq!(d.feed(0x48),None);
            assert_eq!(d.feed(0xe0),None);assert_eq!(d.feed(up),None);
            assert_eq!(d.feed(0x30),Some(b'b'));
        }
    }
    #[test]
    fn m1_r047_pause_does_not_stick_ctrl_or_type_bogus_characters(){
        let mut d=ScanDecoder::default();
        for byte in [0xe1,0x1d,0x45,0xe1,0x9d,0xc5]{
            assert_eq!(d.feed(byte),None);
        }
        assert_eq!(d.feed(0x1e),Some(b'a'));
    }
    #[test]
    fn m1_r047_ps2_aux_parity_and_timeout_status_are_rejected(){
        for status in [0x00,0x20,0x21,0x41,0x81,0xc1,0xff]{
            assert!(!valid_keyboard_status(status));
        }
        for status in [0x01,0x03,0x11]{
            assert!(valid_keyboard_status(status));
        }
    }
    #[test]
    fn m1_r047_extended_keypad_enter_slash_and_break_discipline(){
        let mut d=ScanDecoder::default();
        for (scan,ch) in [(0x1c,b'\n'),(0x35,b'/'),(0x48,0x10),(0x50,0x0e)]{
            assert_eq!(d.feed(0xe0),None);
            assert_eq!(d.feed(scan),Some(ch));
            assert_eq!(d.feed(0xe0),None);
            assert_eq!(d.feed(scan|0x80),None);
        }
        assert_eq!(d.feed(0x1c),Some(b'\n'));
    }
    #[test]
    fn m1_r047_shift_caps_and_releases_are_balanced(){
        let mut d=ScanDecoder::default();
        assert_eq!(d.feed(0x2a),None);
        assert_eq!(d.feed(0x1e),Some(b'A'));
        assert_eq!(d.feed(0x36),None);
        assert_eq!(d.feed(0xaa),None);
        assert_eq!(d.feed(0x1e),Some(b'A'));
        assert_eq!(d.feed(0xb6),None);
        assert_eq!(d.feed(0x3a),None);
        assert_eq!(d.feed(0x1e),Some(b'A'));
        assert_eq!(d.feed(0xba),None);
        assert_eq!(d.feed(0x3a),None);
        assert_eq!(d.feed(0x1e),Some(b'a'));
        assert_eq!(d.feed(0x9e),None);
    }
    #[test]
    fn m1_r047_only_genuine_accepted_scan_codes_increment_physical_count(){
        let before=physical_keys_accepted();
        let mut d=ScanDecoder::default();
        for byte in [0x1d,0x1e,0x9e,0x9d,0xe0,0x48,0xe0,0xc8]{
            if let Some(ch)=d.feed(byte){assert_eq!(mark_physical_key(ch),ch);}
        }
        for status in [0x41,0x81,0x21]{
            if let Some(ch)=d.feed_transfer(status,0x1e){mark_physical_key(ch);}
        }
        assert_eq!(physical_keys_accepted(),before+1);
    }
    #[test]
    fn caps_typematic_toggles_once_per_press(){
        let mut d=ScanDecoder::default();
        for expected in [b'A',b'a']{
            for _ in 0..4{
                assert_eq!(d.feed_transfer(0x01,0x3a),None);
                assert_eq!(d.feed_transfer(0x01,0x1e),Some(expected));
            }
            assert_eq!(d.feed_transfer(0x01,0xba),None);
        }
    }
    #[test]
    fn corrupt_primary_transfers_release_stale_modifiers(){
        for status in [0x41,0x81,0xc1]{
            for prefix in [false,true]{
                for scan in [0x2a,0x36,0x1d,0x38]{
                    if prefix && (scan==0x2a||scan==0x36){continue;}
                    let mut d=ScanDecoder::default();
                    if prefix{assert_eq!(d.feed_transfer(1,0xe0),None);}
                    assert_eq!(d.feed_transfer(1,scan),None);
                    assert_eq!(d.feed_transfer(status,scan|0x80),None);
                    assert_eq!(d.feed_transfer(1,0x1e),Some(b'a'));
                    // Fresh Ctrl still blocks ordinary desktop shortcuts.
                    assert_eq!(d.feed_transfer(1,0x1d),None);
                    assert_eq!(d.feed_transfer(1,0x1e),None);
                }
            }
        }
    }
    #[test]
    fn corrupt_transfer_clears_prefix_pause_and_preserves_lock(){
        for status in [0x41,0x81]{
            for prefix in [0xe0,0xe1]{
                let mut d=ScanDecoder::default();
                assert_eq!(d.feed_transfer(1,0x3a),None);
                assert_eq!(d.feed_transfer(1,prefix),None);
                // Even a printable corrupt transfer cannot manufacture text.
                assert_eq!(d.feed_transfer(status,0x1e),None);
                assert_eq!(d.feed_transfer(1,0x1e),Some(b'A'));
                assert_eq!(d.feed_transfer(1,0xe0),None);
                assert_eq!(d.feed_transfer(1,0x48),Some(0x10));
            }
        }
    }
    #[test]
    fn aux_and_empty_status_do_not_change_keyboard_state(){
        let mut d=ScanDecoder::default();
        assert_eq!(d.feed_transfer(1,0xe0),None);
        for status in [0,0x40,0x80,0x21,0x61,0xa1,0xe1]{
            assert_eq!(d.feed_transfer(status,0x1e),None);
        }
        assert_eq!(d.feed_transfer(1,0x48),Some(0x10));
        assert_eq!(d.feed_transfer(1,0x2a),None);
        assert_eq!(d.feed_transfer(0xe1,0xaa),None);
        assert_eq!(d.feed_transfer(1,0x1e),Some(b'A'));
    }
    #[test]
    fn terminal_input_filters_controls(){
        assert_eq!(filter(b'\t'),Some(b'\t'));
        assert_eq!(filter(b'\r'),Some(b'\n'));
        assert_eq!(filter(127),Some(8));
        assert_eq!(filter(0x1b),None);
        assert_eq!(filter(0),None);
        assert_eq!(filter(b'/'),Some(b'/'));
        let mut keys=ScanDecoder::default();
        assert_eq!(keys.feed(0xe0),None);
        assert_eq!(keys.feed(0x48),Some(0x10));
        assert_eq!(keys.feed(0xe0),None);
        assert_eq!(keys.feed(0x50),Some(0x0e));
        assert_eq!(keys.feed(0x1c),Some(b'\n'));
        assert_eq!(keys.feed(0x0e),Some(8));
    }
    #[test]
    fn physical_tab_reaches_editor_without_leaking_modified_shortcuts(){
        let mut decoder=ScanDecoder::default();
        assert_eq!(decoder.feed_transfer(1,0x0f),Some(b'\t'));
        assert_eq!(decoder.feed_transfer(1,0x8f),None);
        assert_eq!(decoder.feed_transfer(1,0x1d),None);
        assert_eq!(decoder.feed_transfer(1,0x0f),None);
        assert_eq!(decoder.feed_transfer(1,0x9d),None);
        assert_eq!(decoder.feed_transfer(0x21,0x0f),None);
        assert_eq!(decoder.feed_transfer(0xc1,0x0f),None);
        assert_eq!(decoder.feed_transfer(1,0x0f),Some(b'\t'));
    }
}

#[cfg(all(test,feature="normal-init"))]
mod normal_uart_tests{
    use super::normal_uart_transfer;
    #[test]
    fn raw_uart_preserves_controls_and_poisons_line_errors(){
        for byte in 0..=255u8{
            assert_eq!(normal_uart_transfer(1,byte),byte);
            for error in [2,4,8,16]{assert_eq!(normal_uart_transfer(1|error,byte),0);}
        }
    }
}
