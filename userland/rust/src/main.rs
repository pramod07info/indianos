//! Native freestanding Rust IndianOS user applications.
//!
//! These do NOT call Linux or any host system APIs. The user/kernel ABI is
//! RAX=0 query, 1 write, 2 exit, 3 voluntary yield, RDI/RSI arguments and
//! software interrupt INT 0x80. The image is x86-64 ET_EXEC at 0x400000.
//! All variants remain QEMU-only tests until the kernel is hardened.
#![no_std]
#![no_main]

#[cfg(feature="slint-about")]
extern crate alloc;
#[cfg(feature="slint-about")]
#[path="../../../experiments/slint-panel/src/about.rs"]
mod slint_about;

use core::arch::asm;
use core::panic::PanicInfo;
#[cfg(feature="test-fpu-context")]
mod desktop_fpu_probe;
#[cfg(any(feature="test-blocking-lock",feature="test-g7-native-files",feature="test-g6-two-writers"))]
mod desktop_lock_probe;
#[cfg(feature="normal-init")]
mod bootstrap;
#[cfg(any(feature="shell",feature="interactive",feature="r026-shell"))]
mod shell;
#[cfg(any(any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-terminal",feature="desktop-terminal")))]
#[path = "ui/terminal/terminal_line.rs"]
mod terminal_line;
#[cfg(any(feature="r031-files-shell",feature="desktop-init",feature="r031-files-terminal",feature="desktop-terminal",feature="desktop-files"))]
#[path = "ui/terminal/terminal_fs.rs"]
mod terminal_fs;
#[cfg(feature="desktop-files")]
#[path = "ui/files/files_browser.rs"]
mod files_browser;
#[cfg(feature="desktop-files")]
#[path = "ui/files/files_browser_view.rs"]
mod files_browser_view;
#[cfg(feature="desktop-files")]
#[path = "ui/files/files_browser_runtime.rs"]
mod files_browser_runtime;
#[cfg(any(feature="desktop-init",test))]
#[path = "ui/terminal/terminal_broker.rs"]
mod terminal_broker;
#[cfg(any(feature="desktop-init",feature="desktop-terminal"))]
#[path = "ui/notes/long_document/mod.rs"]
mod long_document;
#[cfg(feature="desktop-init")]
#[path="ui/shared/desktop_launch.rs"]
mod desktop_launch;
#[cfg(feature="desktop-terminal")]
#[path = "ui/notes/desktop_notes.rs"]
mod desktop_notes;
#[cfg(feature="desktop-compositor")]
#[path = "ui/shell/desktop_window.rs"]
mod desktop_window;
#[cfg(feature="desktop-compositor")]
#[path = "ui/shared/files_browser_layout.rs"]
mod files_compositor_layout;
#[cfg(feature="desktop-init")]
#[path = "ui/shared/desktop_startup.rs"]
mod desktop_startup;
#[cfg(all(feature="desktop-init",feature="test-slint-panel-input"))]
#[path="../../../experiments/slint-panel/src/input.rs"]
mod slint_input;
#[cfg(all(feature="desktop-init",feature="test-slint-panel-timers"))]
#[path="../../../experiments/slint-panel/src/clock.rs"]
mod slint_clock;
#[cfg(all(feature="desktop-init",feature="test-slint-panel-timers"))]
fn desktop_slint_timer(timer:&mut slint_clock::Pending, command:&[u8], front:u32){
    let command_tick=call(slint_clock::SYSCALL_TICKS,0,0);
    if command_tick==u64::MAX{exit(230);}
    suite_send(2,command);
    let mut response=[0u8;72];
    let len=terminal_receive(2,&mut response);
    let body=&response[8..8+len];
    let label:&[u8]=if body==b"TIMERDONE"&&command==b"W"{
        b"desktop Slint timer completed".as_slice()
    }else if body==b"TIMERCANCEL"&&command==b"T"{
        timer.set(None);b"desktop Slint timer canceled"
    }else if command==b"T"{
        let Some(due)=slint_clock::decode_deadline(body,call(slint_clock::SYSCALL_TICKS,0,0))else{exit(230);};
        timer.set(Some(due));b"desktop Slint timer armed"
    }else{exit(230);};
    if desktop_present(front)!=0{exit(230);}
    let tick=if body.starts_with(b"TIME")&&body.len()==12{command_tick}else{call(slint_clock::SYSCALL_TICKS,0,0)};
    if tick==u64::MAX{exit(230);}
    let mut line=*b"desktop Slint clock tick=0x0000000000000000";
    let offset=line.len()-16;
    for i in 0..16{line[offset+i]=b"0123456789abcdef"[((tick>>((15-i)*4))&15) as usize];}
    write(&line);
    write(label);
}

#[cfg(all(feature="desktop-init",feature="test-slint-panel-timers"))]
fn desktop_slint_rejected_update(){
    suite_send(2,b"X");
    let mut response=[0u8;72];
    let len=terminal_receive(2,&mut response);
    if &response[8..8+len]!=b"PIXELSAFE"||desktop_present(1)!=0{exit(230);}
    write(b"desktop Slint rejected update retained accepted surface");
}

#[cfg(all(feature="desktop-init",feature="test-slint-panel-input"))]
static mut SLINT_ORIGIN: Option<(u16,u16)> = None;
#[cfg(all(feature="desktop-init",feature="test-slint-panel-input"))]
fn desktop_slint_input(event:slint_input::Event){
    let (wire,n)=event.encode();
    suite_send(2,&wire[..n]);
    let mut response=[0u8;72];
    let len=terminal_receive(2,&mut response);
    let active=match &response[8..8+len]{b"SLINTON"=>true,b"SLINTOFF"=>false,_=>exit(230)};
    if desktop_present(1)!=0{exit(230);}
    write(if active{b"desktop Slint action committed: active"}else{b"desktop Slint action committed: idle"});
}

#[cfg(feature="desktop-files")]
#[path = "ui/files/files_read_lease.rs"]
mod files_read_lease;
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
#[path="../../../rust/kernel_core/src/gui_protocol.rs"]
mod gui_protocol;
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
#[path = "ui/shared/desktop_pixels.rs"]
mod desktop_pixels;
#[cfg(any(feature="desktop-init",feature="desktop-compositor",feature="desktop-files",feature="desktop-terminal"))]
#[path="../../../rust/kernel_core/src/pixel_protocol.rs"]
mod pixel_protocol;
#[cfg(any(feature="desktop-init",feature="desktop-compositor",feature="desktop-files",feature="desktop-terminal"))]
#[path="../../../rust/kernel_core/src/compositor_pixels.rs"]
mod compositor_pixels;

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! { exit(125) }
#[inline(always)]
fn call(number:u64,arg0:u64,arg1:u64)->u64 {
    let result:u64;
    unsafe {
        asm!("int 0x80",
             inlateout("rax") number=>result,
             in("rdi") arg0, in("rsi") arg1,
             options(nostack));
    }
    result
}
fn write(data:&[u8]){
    if call(1,data.as_ptr() as u64,data.len() as u64)!=data.len() as u64 {
        exit(1)
    }
}
fn yield_now(){
    if call(3,0,0)!=0 {exit(2)}
}
fn exit(status:u64)->! {
    let _=call(2,status,0);
    loop{unsafe{asm!("pause", options(nomem,nostack,preserves_flags))}}
}
// Separate CPU-bound timer fixture. No yield/syscall occurs while seeded
// x87/XMM/control state is live; only the hardware timer can switch tasks.
#[cfg(all(feature="test-preempt-fpu",any(feature="preempt-a",feature="preempt-b")))]
core::arch::global_asm!(r#"
.text
.global indianos_preempt_fpu_spin
.type indianos_preempt_fpu_spin,@function
indianos_preempt_fpu_spin:
    subq $64, %rsp
    fnstcw 0(%rsp)
    stmxcsr 4(%rsp)
    movq %rdi, 8(%rsp)
    movl %edi, %eax
    andl $3, %eax
    shll $10, %eax
    orl $0x37f, %eax
    movw %ax, 48(%rsp)
    movl %edi, %eax
    andl $3, %eax
    shll $13, %eax
    orl $0x1f80, %eax
    movl %eax, 52(%rsp)
    fninit
    fldcw 48(%rsp)
    ldmxcsr 52(%rsp)
    fildq 8(%rsp)
    movq 8(%rsp), %xmm0
    movq 8(%rsp), %xmm15
    movl $400000000, %ecx
.global indianos_preempt_fpu_busy_begin
indianos_preempt_fpu_busy_begin:
2:  decq %rcx
    jnz 2b
.global indianos_preempt_fpu_busy_end
indianos_preempt_fpu_busy_end:
    fistpq 16(%rsp)
    movq %xmm0, 24(%rsp)
    movq %xmm15, 32(%rsp)
    fnstcw 40(%rsp)
    stmxcsr 44(%rsp)
    movq 8(%rsp), %rax
    cmpq %rax, 16(%rsp)
    jne 4f
    cmpq %rax, 24(%rsp)
    jne 4f
    cmpq %rax, 32(%rsp)
    jne 4f
    movzwl 48(%rsp), %eax
    cmpw %ax, 40(%rsp)
    jne 4f
    movl 52(%rsp), %eax
    cmpl %eax, 44(%rsp)
    jne 4f
    movl $1, %eax
    jmp 5f
4:  xorl %eax, %eax
5:  fninit
    fldcw 0(%rsp)
    ldmxcsr 4(%rsp)
    addq $64, %rsp
    retq
.size indianos_preempt_fpu_spin, .-indianos_preempt_fpu_spin
"#,options(att_syntax));
#[cfg(all(feature="test-preempt-fpu",any(feature="preempt-a",feature="preempt-b")))]
unsafe extern "C"{fn indianos_preempt_fpu_spin(seed:u64)->u64;}
#[cfg(any(feature="preempt-a",feature="preempt-b"))]
fn spin_cpu_bound(seed:u64)->bool{
    #[cfg(feature="test-preempt-fpu")]
    {unsafe{indianos_preempt_fpu_spin(seed)==1}}
    #[cfg(not(feature="test-preempt-fpu"))]
    {
        let _=seed;let mut counter:u64=400_000_000;
        unsafe{asm!("2:","dec {counter}","jnz 2b",counter=inout(reg)counter,options(nostack,nomem));}
        let _=counter;true
    }
}



#[cfg(any(feature="ipc-a",feature="ipc-b"))]
fn ipc_send(receiver:u32, data:&[u8]){
    if data.len()>64 {exit(60);}
    let mut packet=[0u8;68];
    packet[..4].copy_from_slice(&receiver.to_le_bytes());
    packet[4..4+data.len()].copy_from_slice(data);
    if call(8,packet.as_ptr() as u64,(4+data.len()) as u64)!=0 {exit(61);}
}
#[cfg(any(feature="ipc-a",feature="ipc-b",feature="r025-a",feature="r025-b"))]
fn ipc_receive(expected_sender:u32,expected_data:&[u8]){
    let mut packet=[0xa5u8;72];
    let n=call(9,packet.as_mut_ptr() as u64,packet.len() as u64);
    if n!=(8+expected_data.len()) as u64 {exit(62);}
    if u32::from_le_bytes(packet[..4].try_into().unwrap())!=expected_sender ||
       u32::from_le_bytes(packet[4..8].try_into().unwrap())!=expected_data.len() as u32 ||
       &packet[8..8+expected_data.len()]!=expected_data ||
       packet[8+expected_data.len()..].iter().any(|&b|b!=0) {exit(63);}
}

// R025 full integration: users obtain only their own kernel-issued tokens.
// No application can mint a token or choose its authenticated sender identity.
#[cfg(any(feature="r025-a",feature="r025-b"))]
const FILE_BASE:u64=0x10000;
#[cfg(any(feature="r025-a",feature="r025-b"))]
fn r025_token(resource:u64)->u64{
    let token=call(10,resource,0);
    if token==u64::MAX||token==0{exit(69)}
    token
}
#[cfg(any(feature="r025-a",feature="r025-b"))]
fn r025_send(receiver:u32,token:u64,data:&[u8]){
    if data.len()>64{exit(70);}
    let mut packet=[0u8;76];
    packet[..4].copy_from_slice(&receiver.to_le_bytes());
    packet[4..12].copy_from_slice(&token.to_le_bytes());
    packet[12..12+data.len()].copy_from_slice(data);
    if call(8,packet.as_ptr() as u64,(12+data.len()) as u64)!=0{exit(71);}
}
#[cfg(any(feature="r025-a",feature="r025-b"))]
fn r025_file(operation:u64,token:u64,path:&[u8],address:u64,length:u64)->u64{
    if path.is_empty()||path.len()>=24{exit(72);}
    let mut descriptor=[0u8;48];
    descriptor[..8].copy_from_slice(&token.to_le_bytes());
    descriptor[8..8+path.len()].copy_from_slice(path);
    descriptor[32..40].copy_from_slice(&address.to_le_bytes());
    descriptor[40..48].copy_from_slice(&length.to_le_bytes());
    call(operation,descriptor.as_ptr() as u64,48)
}
#[cfg(any(feature="r025-a",feature="r025-b"))]
fn r025_create(token:u64,path:&[u8],data:&[u8]){
    if r025_file(11,token,path,data.as_ptr() as u64,data.len() as u64)!=0{exit(73);}
}
#[cfg(any(feature="r025-a",feature="r025-b"))]
fn r025_read(token:u64,path:&[u8],expected:&[u8]){
    let mut output=[0xccu8;64];
    let n=r025_file(12,token,path,output.as_mut_ptr() as u64,output.len() as u64);
    if n!=expected.len() as u64||&output[..expected.len()]!=expected{exit(74);}
}
#[cfg(any(feature="r025-a",feature="r025-b"))]
fn r025_delete(token:u64,path:&[u8]){
    if r025_file(13,token,path,0,0)!=0{exit(75);}
}

#[cfg(any(feature="interactive",feature="r026-shell"))]
static mut LAST_COMMAND:[u8;64]=[0;64];
#[cfg(any(feature="interactive",feature="r026-shell"))]
static mut LAST_LEN:usize=0;
#[cfg(any(feature="interactive",feature="r026-shell"))]
fn read_line(buffer:&mut [u8;64])->usize{
    let mut used=0usize;
    loop{
        let mut byte=[0u8;1];
        let count=call(6,byte.as_mut_ptr() as u64,1);
        if count==0 {core::hint::spin_loop();continue;}
        if count!=1 {exit(40);}
        match byte[0] {
            b'\n'=>return used,
            0x10=>{
                // Recall the last complete command into the bounded buffer.
                let len=unsafe{LAST_LEN};
                if len<=buffer.len(){
                    buffer[..len].copy_from_slice(unsafe{&LAST_COMMAND[..len]});
                    used=len;
                }
            },
            0x0e=>{buffer.fill(0);used=0;},
            8=>{used=used.saturating_sub(1);},
            32..=126=> {
                if used<buffer.len(){buffer[used]=byte[0];used+=1;}
            }
            _=>{}
        }
    }
}
#[cfg(any(feature="interactive",feature="r026-shell"))]
fn interactive_shell()->!{
    #[cfg(feature="r026-shell")]
    write(b"R026 persistent interactive shell ready");
    #[cfg(not(feature="r026-shell"))]
    write(b"R014 interactive shell ready");
    loop {
        write(b"indianos> ");
        let mut line=[0u8;64];
        let count=read_line(&mut line);
        if count>0{
            unsafe{
                LAST_COMMAND[..count].copy_from_slice(&line[..count]);
                LAST_LEN=count;
            }
        }
        match shell::parse(&line[..count]){
            Some(shell::Command::Help)=>
                write(b"R014 shell: commands help ps run /bin/worker exit"),
            Some(shell::Command::Ps)=>{
                if call(4,0,0)!=1 {exit(41);}
                #[cfg(feature="r026-shell")]
                {
                    let state=call(16,2,0);
                    match state {
                        1=>write(b"R026 shell: ps PID1 RUNNING PID2 NOT_STARTED"),
                        4=>write(b"R026 shell: ps PID1 RUNNING PID2 REAPED"),
                        _=>exit(42),
                    }
                }
                #[cfg(not(feature="r026-shell"))]
                write(b"R014 shell: ps PID 1 RUNNING");
            },
            Some(shell::Command::RunWorker)=>{
                #[cfg(feature="r026-shell")]
                {
                    if call(5,1,0)!=0{
                        write(b"R026 shell: duplicate worker launch rejected");
                    }else{
                        write(b"R026 shell: worker started; yielding to scheduler");
                        yield_now();
                        if call(17,2,0)!=1{exit(43);}
                        write(b"R026 shell: resumed after worker completion");
                    }
                }
                #[cfg(not(feature="r026-shell"))]
                {
                    if call(5,1,0)!=0 {
                        write(b"R014 shell: worker request rejected");
                    }else{
                        write(b"R014 shell: worker queued for after exit");
                    }
                }
            },
            Some(shell::Command::WaitWorker)=>{
                #[cfg(feature="r026-shell")]
                if call(17,2,0)==1{
                    write(b"R026 shell: wait /bin/worker completed");
                }else{exit(44);}
                #[cfg(not(feature="r026-shell"))]
                write(b"R014 shell: unknown command");
            },
            Some(shell::Command::Version)=>write(b"R015 IndianOS Rust userland shell v0.15"),
            Some(shell::Command::History)=>{
                write(b"R015 shell: history (one-entry recall with Up arrow)");
            },
            Some(shell::Command::Exit)=>{
                #[cfg(feature="r026-shell")]
                write(b"R026 shell: user requested shutdown");
                #[cfg(not(feature="r026-shell"))]
                write(b"R014 shell: exit");
                exit(0);
            },
            None=>write(b"R014 shell: unknown command"),
        }
    }
}

// Separate ring-3 application: owns *commands* for Files and Terminal,
// not a physical framebuffer pointer or a kernel window-data structure.
#[cfg(any(feature="r029-client",feature="r029-files",feature="r029-terminal",
          feature="r029-frame-server",feature="r029-frame-client",
          feature="r029-suite-shell",feature="r029-suite-files",feature="r029-suite-terminal",
          feature="r031-shell",feature="r031-files",feature="r031-terminal",
          any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-app",feature="desktop-files"),any(feature="r031-files-terminal",feature="desktop-terminal"),
          feature="r031-supervisor-shell",feature="r031-supervisor-files",feature="r031-supervisor-terminal"))]
fn r029_command(window:u32,kind:u32,x:u16,y:u16,width:u16,height:u16,
    rgb:u32,text:&[u8])->[u8;64]
{
    let mut wire=[0u8;64];
    wire[..4].copy_from_slice(b"R29U");
    wire[4..8].copy_from_slice(&1u32.to_le_bytes());
    wire[8..12].copy_from_slice(&window.to_le_bytes());
    wire[12..16].copy_from_slice(&kind.to_le_bytes());
    wire[16..18].copy_from_slice(&x.to_le_bytes());
    wire[18..20].copy_from_slice(&y.to_le_bytes());
    wire[20..22].copy_from_slice(&width.to_le_bytes());
    wire[22..24].copy_from_slice(&height.to_le_bytes());
    wire[24..28].copy_from_slice(&rgb.to_le_bytes());
    wire[32..32+text.len()].copy_from_slice(text);
    wire
}
#[cfg(any(feature="r029-client",feature="r029-files",feature="r029-terminal",
          feature="r029-frame-server",feature="r029-frame-client",
          feature="r029-suite-shell",feature="r029-suite-files",feature="r029-suite-terminal",
          feature="r031-shell",feature="r031-files",feature="r031-terminal",
          any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-app",feature="desktop-files"),any(feature="r031-files-terminal",feature="desktop-terminal"),
          feature="r031-supervisor-shell",feature="r031-supervisor-files",feature="r031-supervisor-terminal"))]
fn r029_draw(cmd:&[u8;64]){
    if call(18,cmd.as_ptr() as u64,64)!=0{exit(91);}
    #[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
    if !app_pixel_upload(cmd,false,0){exit(91);}
}
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
#[repr(C, align(4096))]
struct AppCanvas {
    lower: [u8; 4096],
    pixels: [u32; APP_CANVAS_PIXELS],
    upper: [u8; 4096],
}
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
const APP_CANVAS_PIXELS: usize = pixel_protocol::NATIVE_CANVAS_WIDTH *
    pixel_protocol::NATIVE_CANVAS_HEIGHT;
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
static mut APP_CANVAS: AppCanvas = AppCanvas {
    lower: [0; 4096], pixels: [0; APP_CANVAS_PIXELS], upper: [0; 4096],
};
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
static mut APP_PIXEL_STATE:desktop_pixels::State=desktop_pixels::State::new(0);
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
static mut APP_PIXELS_REGISTERED:bool=false;
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
static mut APP_PIXELS_COMMITTED:bool=false;
#[cfg(any(feature="desktop-init",feature="desktop-compositor",feature="desktop-files",feature="desktop-terminal"))]
fn app_pixel_call(request:pixel_protocol::Request)->u64{
    let wire=request.wire();call(39,wire.as_ptr() as u64,64)
}
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
fn app_pixel_register(window:u32)->bool{
    use pixel_protocol::{Request, REGISTER_CANVAS, PUBLISH_CANVAS};
    let lower = unsafe { core::ptr::addr_of!(APP_CANVAS.lower) } as u64;
    let payload = unsafe { core::ptr::addr_of!(APP_CANVAS.pixels) } as u64;
    let upper = unsafe { core::ptr::addr_of!(APP_CANVAS.upper) } as u64;
    let mut request = Request::new(REGISTER_CANVAS, window);
    request.lower = lower;
    request.address = payload;
    request.upper = upper;
    request.bytes = upper - payload;
    request.width = pixel_protocol::NATIVE_CANVAS_WIDTH as u16;
    request.height = pixel_protocol::NATIVE_CANVAS_HEIGHT as u16;
    request.token = u64::from(request.width) * 4;
    let mut before_registration = Request::new(PUBLISH_CANVAS, window);
    before_registration.width = 1;
    before_registration.height = 1;
    if app_pixel_call(before_registration) != u64::MAX { return false; }
    let mut invalid_stride = request;
    invalid_stride.token -= 4;
    if app_pixel_call(invalid_stride) != u64::MAX || app_pixel_call(request) != 0 ||
       call(1, lower, 1) != u64::MAX || call(1, upper, 1) != u64::MAX ||
       app_pixel_call(request) != u64::MAX { return false; }
    let pixels = unsafe { &*core::ptr::addr_of!(APP_CANVAS.pixels) };
    if pixels.iter().any(|&pixel| pixel != 0) { return false; }
    write(if window==1{b"desktop Files private pixel scratch guards verified"}
          else{b"desktop Terminal private pixel scratch guards verified"});
    let mut foreign = Request::new(PUBLISH_CANVAS, 3-window);
    foreign.width = 1;
    foreign.height = 1;
    let mut outside = foreign;
    outside.window = window;
    outside.x = request.width;
    if app_pixel_call(foreign) != u64::MAX || app_pixel_call(outside) != u64::MAX {
        return false;
    }
    write(if window==1{b"desktop Files pixel authority and transaction denials verified"}
          else{b"desktop Terminal pixel authority and transaction denials verified"});
    unsafe{APP_PIXEL_STATE=desktop_pixels::State::new(window);APP_PIXELS_REGISTERED=true;}
    true
}
#[cfg(any(feature="desktop-files",feature="desktop-terminal"))]
fn app_pixel_upload(command:&[u8;64],document:bool,highlight:u32)->bool{
    use pixel_protocol::{Request, PUBLISH_CANVAS};
    let window=match call(4,0,0){2=>1,3=>2,_=>return false};
    if !unsafe{APP_PIXELS_REGISTERED}&&!app_pixel_register(window){return false;}
    let mut next=unsafe{APP_PIXEL_STATE};
    #[cfg(feature="desktop-terminal")]
    let dirty=if document{next.prepare_document_highlight(command,highlight)}else if highlight==0{next.prepare(command)}else{return false};
    #[cfg(not(feature="desktop-terminal"))]
    let dirty=if document||highlight!=0{return false;}else{next.prepare(command)};
    let Some(dirty)=dirty else{return false;};
    let payload = unsafe { &mut *core::ptr::addr_of_mut!(APP_CANVAS.pixels) };
    if !next.raster_canvas(dirty, payload, pixel_protocol::NATIVE_CANVAS_WIDTH) {
        return false;
    }
    let mut publish = Request::new(PUBLISH_CANVAS, window);
    publish.x = dirty.x;
    publish.y = dirty.y;
    publish.width = dirty.width;
    publish.height = dirty.height;
    if app_pixel_call(publish) != 0 { return false; }
    unsafe{APP_PIXEL_STATE=next;}
    if !unsafe{APP_PIXELS_COMMITTED}{
        // Invalidate a later row after changing an earlier pixel. The
        // framebuffer checks still expect the original successfully published fill.
        if dirty.height < 2 { return false; }
        let first = usize::from(dirty.y) * pixel_protocol::NATIVE_CANVAS_WIDTH + usize::from(dirty.x);
        let later = first + pixel_protocol::NATIVE_CANVAS_WIDTH;
        let saved = [payload[first], payload[later]];
        payload[first] = 0xffff_00ff;
        payload[later] = 0x0100_0000;
        let refused = app_pixel_call(publish) == u64::MAX;
        payload[first] = saved[0];
        payload[later] = saved[1];
        if !refused { return false; }
        write(if window==1{b"desktop Files ring3 raster pixels committed"}
              else{b"desktop Terminal ring3 raster pixels committed"});
        unsafe{APP_PIXELS_COMMITTED=true;}
    }
    true
}
#[cfg(any(feature="r029-client",feature="r029-files",feature="r029-terminal",
          feature="r029-frame-server",feature="r029-frame-client",
          feature="r029-suite-shell",feature="r029-suite-files",feature="r029-suite-terminal",
          feature="r031-shell",feature="r031-files",feature="r031-terminal",
          any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-app",feature="desktop-files"),any(feature="r031-files-terminal",feature="desktop-terminal"),
          feature="r031-supervisor-shell",feature="r031-supervisor-files",feature="r031-supervisor-terminal"))]
fn r029_wait_for_host(){
    let mut byte=[0u8;1];
    for _ in 0..80_000_000 {
        if call(6,byte.as_mut_ptr() as u64,1)==1{
            if byte[0]==b'g'{return;}
            exit(92);
        }
        core::hint::spin_loop();
    }
    exit(93)
}
#[cfg(feature="r029-client")]
fn r029_demo()->!{
    if call(4,0,0)!=1 || call(20,0,0)!=(2u64<<24){exit(94);}
    write(b"R029 ring3: user compositor client ready");
    r029_wait_for_host();
    r029_draw(&r029_command(1,1,15,102,220,32,0x0045967c,&[]));
    r029_draw(&r029_command(1,2,20,109,252,14,0x00ffffff,b"RING3 FILES CONTENT"));
    write(b"R029 ring3: Files content rendered by usermode syscall");
    r029_wait_for_host();
    r029_draw(&r029_command(2,1,20,175,270,32,0x003e589f,&[]));
    r029_draw(&r029_command(2,2,24,181,240,14,0x00ffffff,b"RING3 TERMINAL READY"));
    write(b"R029 ring3: Terminal content rendered by usermode syscall");
    r029_wait_for_host();
    let mut ev=[0xa5u8;16];
    if call(21,ev.as_mut_ptr() as u64,16)!=0 ||
       ev!=[0xa5u8;16] || call(21,0,16)!=u64::MAX {exit(98);}
    if call(19,1,0)!=0 || call(19,3,0)!=u64::MAX ||
       call(20,0,0)!=(1u64<<24|1u64<<16|2u64<<8|2u64) {exit(95);}
    if call(21,ev.as_mut_ptr() as u64,15)!=u64::MAX ||
       call(21,ev.as_mut_ptr() as u64,16)!=16 ||
       &ev[..12]!=&[1,0,0,0,1,0,0,0,1,0,0,0] ||
       &ev[12..]!=&[0,0,0,0] ||
       call(21,ev.as_mut_ptr() as u64,16)!=0 {exit(99);}
    write(b"R029 ring3: authenticated window focus event delivered");
    let mut invalid=r029_command(1,1,1200,900,400,300,0x00445566,&[]);
    if call(18,invalid.as_ptr() as u64,64)!=u64::MAX ||
       call(18,0,64)!=u64::MAX ||
       call(18,0xffff_ffff_8000_0000,64)!=u64::MAX ||
       call(18,invalid.as_ptr() as u64,63)!=u64::MAX {exit(96);}
    invalid[0]=0;
    if call(18,invalid.as_ptr() as u64,64)!=u64::MAX ||
       call(20,1,0)!=u64::MAX ||
       call(20,0,0)!=(1u64<<24|1u64<<16|2u64<<8|2u64) {exit(97);}
    write(b"R029 ring3: isolated drawing bounds and forged pointers rejected");
    #[cfg(feature="r029-physical")]
    {
        let mut physical=[0u8;16];
        let mut received=false;
        for _ in 0..8_000_000 {
            match call(21,physical.as_mut_ptr() as u64,16){
                0=>core::hint::spin_loop(),
                16=>{
                    let seq=u32::from_le_bytes(physical[..4].try_into().unwrap());
                    let window=u32::from_le_bytes(physical[4..8].try_into().unwrap());
                    let kind=u32::from_le_bytes(physical[8..12].try_into().unwrap());
                    if seq!=2||window!=2||kind!=2||physical[12..]!=[0;4] {
                        exit(100);
                    }
                    received=true;break;
                }
                _=>exit(101),
            }
        }
        if !received||call(20,0,0)>>24!=2 {exit(102);}
        write(b"R029 ring3: physical PS2 mouse focus event delivered");
    }
    r029_wait_for_host();
    write(b"R029 ring3: user surface client exited cleanly");
    exit(0)
}

// R029.3: distinct freestanding ELF images; neither program may draw the
// other process's surface. The kernel never accepts an asserted PID from wire.
#[cfg(any(feature="r029-files",feature="r029-terminal"))]
fn r029_app()->!{
    #[cfg(feature="r029-files")]
    let (pid,owned,foreign,color,title)=(1u64,1u32,2u32,0x0045967cu32,&b"FILES PID1"[..]);
    #[cfg(feature="r029-terminal")]
    let (pid,owned,foreign,color,title)=(2u64,2u32,1u32,0x003e589fu32,&b"TERMINAL PID2"[..]);
    if call(4,0,0)!=pid||call(20,1,0)!=u64::MAX{exit(110);}
    let invalid=r029_command(foreign,1,12,110,180,30,color,&[]);
    if call(18,invalid.as_ptr() as u64,64)!=u64::MAX||
       call(19,foreign as u64,0)!=u64::MAX||
       call(18,0,64)!=u64::MAX{exit(111);}
    #[cfg(feature="r029-files")]
    write(b"R029.3 PID1 Files ready");
    #[cfg(feature="r029-terminal")]
    write(b"R029.3 PID2 Terminal ready");
    r029_wait_for_host();
    let y=if owned==1{102u16}else{175u16};
    r029_draw(&r029_command(owned,1,15,y,264,32,color,&[]));
    r029_draw(&r029_command(owned,2,18,y+6,240,14,0x00ffffff,title));
    #[cfg(feature="r029-files")]
    write(b"R029.3 PID1 Files rendered own surface");
    #[cfg(feature="r029-terminal")]
    write(b"R029.3 PID2 Terminal rendered own surface");
    yield_now();
    #[cfg(feature="r029-files")]
    write(b"R029.3 PID1 ready for focus");
    #[cfg(feature="r029-terminal")]
    write(b"R029.3 PID2 ready for focus");
    r029_wait_for_host();
    if call(19,owned as u64,0)!=0||
       call(19,foreign as u64,0)!=u64::MAX{exit(112);}
    let mut event=[0u8;16];
    if call(21,0,16)!=u64::MAX||
       call(21,event.as_mut_ptr() as u64,15)!=u64::MAX||
       call(21,event.as_mut_ptr() as u64,16)!=16{exit(113);}
    let sequence=u32::from_le_bytes(event[..4].try_into().unwrap());
    let window=u32::from_le_bytes(event[4..8].try_into().unwrap());
    let kind=u32::from_le_bytes(event[8..12].try_into().unwrap());
    if sequence!=owned||window!=owned||kind!=1||event[12..]!=[0;4]||
       call(21,event.as_mut_ptr() as u64,16)!=0{exit(114);}
    #[cfg(feature="r029-files")]
    {
        write(b"R029.3 PID1 isolated focus event");
        yield_now();
        write(b"R029.3 PID1 closed its own GUI service");
        exit(0);
    }
    #[cfg(feature="r029-terminal")]
    {
        write(b"R029.3 PID2 awaiting actual PS2 input");
        let mut received=false;
        for _ in 0..15_000_000{
            match call(21,event.as_mut_ptr() as u64,16){
                0=>core::hint::spin_loop(),
                16=>{
                    let seq=u32::from_le_bytes(event[..4].try_into().unwrap());
                    let win=u32::from_le_bytes(event[4..8].try_into().unwrap());
                    let kind=u32::from_le_bytes(event[8..12].try_into().unwrap());
                    if seq!=3||win!=2||kind!=2||event[12..]!=[0;4]{exit(115);}
                    received=true;break;
                },
                _=>exit(116),
            }
        }
        if !received||(call(20,0,0)>>24)!=2{exit(117);}
        write(b"R029.3 PID2 received real PS2 mouse event");
        yield_now();
        if call(19,1,0)!=u64::MAX||call(20,0,0)==u64::MAX{exit(118);}
        write(b"R029.3 PID2 retained its independent GUI surface");
        exit(0);
    }
}
// R029.4: separate frame-server and client ELF images, each with its own
// virtual address space. PID2 publishes commands but cannot present pixels.
#[cfg(feature="r029-frame-server")]
fn r029_frame_server()->!{
    if call(4,0,0)!=1 || call(22,0,0)!=0 || call(23,1,0)!=u64::MAX{
        exit(130);
    }
    let forbidden=r029_command(2,1,15,120,100,20,0x00bb2211,&[]);
    if call(18,forbidden.as_ptr() as u64,64)!=u64::MAX{exit(131);}
    write(b"R029.4 frame server PID1 ready");
    r029_wait_for_host();
    r029_draw(&r029_command(1,1,15,102,264,32,0x0045967c,&[]));
    r029_draw(&r029_command(1,2,18,109,240,14,0x00ffffff,b"USER FRAME SERVER"));
    write(b"R029.4 Files surface queued, not presented");
    yield_now();
    write(b"R029.4 frame server ready for first present");
    r029_wait_for_host();
    if call(22,0,0)!=(2|(2<<8)) ||
       call(23,0,0)!=u64::MAX || call(23,1,0)!=0 ||
       call(22,0,0)!=(2|(2<<8)|(1<<16)){exit(132);}
    write(b"R029.4 first user-scheduled frame presented");
    yield_now();
    write(b"R029.4 frame server ready for second present");
    r029_wait_for_host();
    if call(22,0,0)!=(2|(2<<8)|(1<<16)) ||
       call(23,2,0)!=0 ||
       call(22,0,0)!=(2|(2<<8)|(2<<16)) ||
       call(23,1,0)!=u64::MAX {exit(133);}
    write(b"R029.4 second user-scheduled frame presented");
    exit(0);
}
#[cfg(feature="r029-frame-client")]
fn r029_frame_client()->!{
    if call(4,0,0)!=2 || call(22,0,0)!=u64::MAX ||
       call(23,2,0)!=u64::MAX{exit(134);}
    let foreign=r029_command(1,1,16,102,120,20,0x00ff0000,&[]);
    if call(18,foreign.as_ptr() as u64,64)!=u64::MAX ||
       call(19,1,0)!=u64::MAX {exit(135);}
    write(b"R029.4 client PID2 ready");
    r029_wait_for_host();
    r029_draw(&r029_command(2,1,20,175,264,32,0x003e589f,&[]));
    r029_draw(&r029_command(2,2,24,181,240,14,0x00ffffff,b"FRAME CLIENT PID2"));
    write(b"R029.4 Terminal queued, no framebuffer draw");
    yield_now();
    write(b"R029.4 client waiting for real PS2 event");
    let mut event=[0u8;16];
    let mut arrived=false;
    for _ in 0..18_000_000 {
        match call(21,event.as_mut_ptr() as u64,16) {
            0=>core::hint::spin_loop(),
            16=>{
                let seq=u32::from_le_bytes(event[..4].try_into().unwrap());
                let window=u32::from_le_bytes(event[4..8].try_into().unwrap());
                let kind=u32::from_le_bytes(event[8..12].try_into().unwrap());
                if seq!=1||window!=2||kind!=2||event[12..]!=[0;4]{
                    exit(136);
                }
                arrived=true;break;
            },
            _=>exit(137),
        }
    }
    if !arrived||(call(20,0,0)>>24)!=2 {exit(138);}
    write(b"R029.4 physical PS2 event queued without kernel present");
    yield_now();
    if call(22,0,0)!=u64::MAX || call(23,2,0)!=u64::MAX ||
       call(18,foreign.as_ptr() as u64,64)!=u64::MAX ||
       call(20,0,0)==u64::MAX {exit(139);}
    write(b"R029.4 client survived independent compositor teardown");
    exit(0);
}
// Integrated R029.5-7: PID1 desktop controller, PID2 Files, PID3 Terminal.
// All clients are distinct protected x86-64 ELF64 images.
#[cfg(any(feature="desktop-compositor",feature="r029-suite-shell",feature="r029-suite-files",feature="r029-suite-terminal",
          feature="r031-shell",feature="r031-files",feature="r031-terminal",
          any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-app",feature="desktop-files"),any(feature="r031-files-terminal",feature="desktop-terminal"),
          feature="r031-supervisor-shell",feature="r031-supervisor-files",feature="r031-supervisor-terminal"))]
fn suite_send(dst:u32,bytes:&[u8]){
    if bytes.len()>64{exit(140);}
    let mut packet=[0u8;68];
    packet[..4].copy_from_slice(&dst.to_le_bytes());
    packet[4..4+bytes.len()].copy_from_slice(bytes);
    if call(8,packet.as_ptr() as u64,(bytes.len()+4) as u64)!=0{exit(141);}
}
#[cfg(any(feature="desktop-compositor",feature="r029-suite-shell",feature="r029-suite-files",feature="r029-suite-terminal",
          feature="r031-shell",feature="r031-files",feature="r031-terminal",
          any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-app",feature="desktop-files"),any(feature="r031-files-terminal",feature="desktop-terminal"),
          feature="r031-supervisor-shell",feature="r031-supervisor-files",feature="r031-supervisor-terminal"))]
fn suite_receive(sender:u32,payload:&[u8]){
    let mut response=[0u8;72];
    let len=call(9,response.as_mut_ptr() as u64,72);
    if len!=(payload.len()+8) as u64||
       u32::from_le_bytes(response[..4].try_into().unwrap())!=sender||
       u32::from_le_bytes(response[4..8].try_into().unwrap())!=payload.len() as u32||
       &response[8..8+payload.len()]!=payload {exit(142);}
}
#[cfg(feature="r029-suite-shell")]
fn suite_shell()->!{
    if call(4,0,0)!=1 ||call(22,0,0)!=0||call(24,7,0)!=u64::MAX{exit(143);}
    write(b"R029.5 PID1 desktop shell ready");
    r029_wait_for_host();
    yield_now();
    suite_receive(2,b"FILES");
    suite_receive(3,b"TERMINAL");
    if call(22,0,0)!=(2|(2<<8))||call(23,1,0)!=0{exit(144);}
    write(b"R029.5 IPC joined apps and first frame rendered");
    r029_wait_for_host();
    if call(24,6,0)!=0||call(23,1,0)!=0{exit(145);}
    write(b"R029.7 launcher opened");
    r029_wait_for_host();
    if call(24,6,0)!=0||call(24,2,0)!=0||call(23,2,0)!=0{exit(146);}
    write(b"R029.7 launcher closed and Terminal focused");
    r029_wait_for_host();
    if call(24,3,0)!=0||call(24,4,0)!=0||call(23,1,0)!=0{exit(147);}
    write(b"R029.7 Files moved, Terminal minimized");
    r029_wait_for_host();
    if call(24,5,0)!=0||call(23,2,0)!=0||call(23,2,0)!=u64::MAX{exit(148);}
    write(b"R029.7 Terminal restored, fifth frame committed");
    suite_send(2,b"EXIT");
    write(b"R029.5 three-process suite awaiting physical pointer");
    yield_now();
    write(b"R029.7 desktop shell exit");
    exit(0);
}
#[cfg(feature="r029-suite-files")]
fn suite_files()->!{
    if call(4,0,0)!=2||call(22,0,0)!=u64::MAX||
       call(23,1,0)!=u64::MAX||call(24,6,0)!=u64::MAX{exit(149);}
    let foreign=r029_command(2,1,16,100,100,30,0x00ff0000,&[]);
    if call(18,foreign.as_ptr() as u64,64)!=u64::MAX{exit(150);}
    r029_draw(&r029_command(1,1,15,102,264,32,0x0045967c,&[]));
    r029_draw(&r029_command(1,2,18,109,180,14,0x00ffffff,b"FILES PID2"));
    suite_send(1,b"FILES");
    write(b"R029.5 PID2 Files surface staged");
    yield_now();
    suite_receive(1,b"EXIT");
    if call(18,foreign.as_ptr() as u64,64)!=u64::MAX{exit(151);}
    write(b"R029.5 PID2 Files exited and grants revoked");
    exit(0);
}
#[cfg(feature="r029-suite-terminal")]
fn suite_terminal()->!{
    if call(4,0,0)!=3||call(22,0,0)!=u64::MAX||
       call(23,2,0)!=u64::MAX||call(24,6,0)!=u64::MAX{exit(152);}
    let foreign=r029_command(1,1,16,100,100,30,0x00ff0000,&[]);
    if call(18,foreign.as_ptr() as u64,64)!=u64::MAX{exit(153);}
    r029_draw(&r029_command(2,1,20,175,270,32,0x003e589f,&[]));
    r029_draw(&r029_command(2,2,24,181,180,14,0x00ffffff,b"TERMINAL PID3"));
    suite_send(1,b"TERMINAL");
    write(b"R029.5 PID3 Terminal surface staged");
    yield_now();
    write(b"R029.6 PID3 waiting for physical PS2 focus");
    let mut ev=[0u8;16];let mut received=false;
    for _ in 0..18_000_000 {
        match call(21,ev.as_mut_ptr() as u64,16){
            0=>core::hint::spin_loop(),
            16=>{
                let target=u32::from_le_bytes(ev[4..8].try_into().unwrap());
                let kind=u32::from_le_bytes(ev[8..12].try_into().unwrap());
                if target!=2||kind!=2 {exit(154);}
                received=true;break;
            }
            _=>exit(155),
        }
    }
    if !received{exit(156);}
    write(b"R029.6 PID3 authenticated physical input delivered");
    exit(0);
}
// R030.1/30.2 on-device QEMU-only bounded persistent file ABI.
// The syscall carries a validated 48-byte descriptor; no app can pass a
// forged kernel process ID or a host filesystem path to the disk driver.
#[cfg(feature="r030-ondevice-init")]
fn r030_file(op:u64,path:&[u8],data:&mut [u8],used:usize)->u64{
    if path.len()<2||path.len()>=24||data.len()>256||used>data.len(){
        exit(201);
    }
    let mut desc=[0u8;48];
    desc[..path.len()].copy_from_slice(path);
    if matches!(op,1|2|3){
        desc[24..32].copy_from_slice(&(data.as_ptr() as u64).to_le_bytes());
        desc[32..40].copy_from_slice(&(if op==2{data.len()}else{used} as u64).to_le_bytes());
    }
    call(30,op,desc.as_ptr() as u64)
}
#[cfg(feature="r030-ondevice-init")]
fn r030_exec()->!{
    if call(4,0,0)!=1 ||call(31,9,0)!=u64::MAX{exit(202);}
    let mut phase=[0u8;4];
    let size=r030_file(2,b"/phase",&mut phase,0);
    let stage=if size==u64::MAX{0}else if size==1 && (b'1'..=b'3').contains(&phase[0]){
        phase[0]-b'0'
    }else{exit(203)};
    let mut note=[0u8;32];
    match stage{
        0=>{
            if call(31,0,0)!=0 ||call(5,1,0)!=u64::MAX{exit(204);}
            note[..5].copy_from_slice(b"HELLO");
            if r030_file(1,b"/note",&mut note,5)!=0{exit(205);}
            if call(31,1,0)!=1 ||call(31,1,0)!=u64::MAX{exit(206);}
            phase[0]=b'1';
            if r030_file(1,b"/phase",&mut phase,1)!=0{exit(207);}
            write(b"R030.1 first boot persistent note created; R030.2 app v1 installed");
        }
        1=>{
            if call(31,0,0)!=1 || r030_file(2,b"/note",&mut note,0)!=5||
               &note[..5]!=b"HELLO"{exit(208);}
            if call(31,2,0)!=2||call(31,2,0)!=u64::MAX{exit(209);}
            phase[0]=b'2';
            if r030_file(3,b"/phase",&mut phase,1)!=0{exit(210);}
            write(b"R030.1 reboot persisted user file; R030.2 upgraded installed app to v2");
        }
        2=>{
            if call(31,0,0)!=2 || call(31,3,0)!=1 ||
               call(31,3,0)!=u64::MAX{exit(211);}
            phase[0]=b'3';
            if r030_file(3,b"/phase",&mut phase,1)!=0{exit(212);}
            write(b"R030.2 previously installed app rollback to v1 persisted");
        }
        3=>{
            if call(31,0,0)!=1 ||r030_file(2,b"/note",&mut note,0)!=5||
               &note[..5]!=b"HELLO"{exit(213);}
            write(b"R030.1 disk note survived fourth QEMU reboot");
        }
        _=>exit(214)
    }
    if call(5,1,0)!=0 {exit(215);}
    write(b"R030.2 verified allowlisted native ELF scheduled by PID1");
    yield_now();
    if call(17,2,0)!=1{exit(216);}
    if stage==3{
        if call(31,4,0)!=0 ||call(31,0,0)!=0 ||call(5,1,0)!=u64::MAX{
            exit(217);
        }
        // File ACL denies writes into internal app records.
        if r030_file(1,b"/app",&mut note,5)!=u64::MAX{exit(218);}
        if r030_file(4,b"/note",&mut note,0)!=0{exit(219);}
        write(b"R030.2 native app removed; launch denied; user file deleted");
    }else if call(31,0,0)!=(if stage==1{2}else{1}){exit(220);}
    write(b"R030.1-2 ring3 lifecycle clean on persistent QEMU volume");
    exit(0);
}
// R031.9 Files runs in its own PID2; it cannot enumerate /etc or
// access raw storage. A narrow read-only syscall lists /shared; file
// data is read using the existing process-owned file capability ABI.
#[cfg(any(feature="r031-files-app",feature="desktop-files"))]
fn files_shared_listing(data:&mut [u8;256])->usize{
    let mut desc=[0u8;64];
    desc[..7].copy_from_slice(b"/shared");
    desc[48..56].copy_from_slice(&(data.as_mut_ptr() as u64).to_le_bytes());
    desc[56..64].copy_from_slice(&72u64.to_le_bytes());
    let count=call(34,1,desc.as_ptr() as u64);
    #[cfg(not(feature="desktop-files"))]
    if count!=9||&data[..9]!=b"f:readme\n"{exit(200);}
    #[cfg(feature="desktop-files")]
    if count>72||data[..count as usize].iter().any(|b|*b!=b'\n'&&!(0x20..=0x7e).contains(b))||
       (count>0&&data[count as usize-1]!=b'\n'){exit(200);}
    // PID2 cannot enumerate any private location.
    desc[..8].copy_from_slice(b"/etc\0\0\0\0");
    if call(34,1,desc.as_ptr() as u64)!=u64::MAX{exit(201);}
    // Exact guest ring-3 negative controls. All attempts must fail BEFORE
    // data reaches the native /shared filesystem. The same PID still reads
    // its allowed file immediately after these attempts, proving isolation.
    if call(34,1,u64::MAX)!=u64::MAX{exit(221);}
    desc[..24].fill(0);
    desc[..14].copy_from_slice(b"/shared/../etc");
    if call(34,1,desc.as_ptr() as u64)!=u64::MAX{exit(222);}
    desc[..24].fill(0);
    desc[..8].copy_from_slice(b"/sharedx");
    if call(34,1,desc.as_ptr() as u64)!=u64::MAX{exit(223);}
    desc[..24].fill(0);
    desc[..8].copy_from_slice(b"/shared\0");
    desc[48..56].copy_from_slice(&u64::MAX.to_le_bytes());
    if call(34,1,desc.as_ptr() as u64)!=u64::MAX{exit(224);}
    if file_handle_call(1,b"/shared/readme",0,3,data,0)!=u64::MAX{exit(225);}
    if file_handle_call(1,b"/shared/../etc/big",0,1,data,0)!=u64::MAX{exit(226);}
    // R117: these addresses are fixed by the kernel's ProgramPlan for
    // this x86-64 user ABI. Exercise actual INT 0x80 file and directory
    // descriptor copies, including the unmapped stack guard and a partial
    // descriptor that crosses USER_TOP. All calls must fail before disk I/O.
    const USER_TOP:u64=0x0000_7fff_f000_0000;
    const STACK_BYTES:u64=64*1024;
    const PAGE_BYTES:u64=4096;
    let guard=USER_TOP-STACK_BYTES-PAGE_BYTES;
    for address in [
        guard,guard+PAGE_BYTES-32,USER_TOP-32,USER_TOP,
        u64::MAX-31,
    ]{
        if call(33,1,address)!=u64::MAX{exit(243);}
        if call(34,1,address)!=u64::MAX{exit(244);}
    }
    write(b"R117 QEMU PID2 stack guard and crossing descriptor pointers denied");
    write(b"R114 PID2 ring3 invalid pointer, private path and denied write blocked");
    count as usize
}
#[cfg(any(feature="r031-files-app",feature="desktop-files"))]
fn files_shared_content(data:&mut [u8;256])->usize{
    let token=file_handle_call(1,b"/shared/readme",0,1,data,0);
    #[cfg(feature="desktop-files")]
    if token==u64::MAX||token==0{data[..18].copy_from_slice(b"README UNAVAILABLE");return 18;}
    if token==u64::MAX||token==0{exit(202);}
    #[cfg(feature="desktop-files")]
    {
        let abi=file_handle_call(37,b"",0,0,data,0);
        if abi&0xffff!=1||(abi>>16)&0xffff!=64||(abi>>32)&3!=3{exit(254);}
        if file_handle_call(34,b"",token,0,data,0)!=0||
           file_handle_call(35,b"",token,0,data,0)!=u64::MAX{exit(254);}
        if (abi>>32)&4==0||file_handle_call(38,b"",token,0o777,data,0)!=u64::MAX{exit(254);}
        if (abi>>32)&64==0||file_handle_call(27,b"",token,0,data,0)!=u64::MAX{exit(254);}
        write(b"desktop Files denied unauthorized permission mutation");
    }
    let count=file_handle_call(2,b"",token,0,data,72);
    #[cfg(feature="desktop-files")]
    {
        // Keep the shared lease through the real content read, rather than
        // testing lock acquisition and dropping it before protected I/O.
        if file_handle_call(36,b"",token,0,data,0)!=0{
            write(if count==u64::MAX{b"desktop Files content read failed before unlock"}
                  else{b"desktop Files content read succeeded but unlock failed"});
            exit(254);
        }
        write(b"desktop Files verified filesystem ABI and owned range-lock lifecycle");
    }
    if file_handle_call(5,b"",token,0,data,0)!=0{exit(203);}
    #[cfg(feature="desktop-files")]
    if count==0{data[..10].copy_from_slice(b"EMPTY FILE");return 10;}
    if count==0||count>20{exit(204);}
    let bytes=&data[..count as usize];
    if bytes.iter().any(|b|!(0x20..=0x7e).contains(b)){exit(205);}
    write(if bytes==b"HELLO INDIANOS"{
        b"R031.9 Files displayed HELLO INDIANOS from persistent volume"
    }else if bytes==b"FILE UPDATED"{
        b"R031.9 Files displayed FILE UPDATED from persistent volume"
    }else{b"R051 Files rendered persisted Terminal content"});
    count as usize
}
// Match the normal desktop's pale Files canvas; the legacy demo keeps white ink.
#[cfg(feature="desktop-files")]
const FILES_INK:u32=0x00243754;
#[cfg(all(feature="r031-files-app",not(feature="desktop-files")))]
const FILES_INK:u32=0x00ffffff;
#[cfg(feature="desktop-files")]
static mut FILES_READ_LEASE:files_read_lease::ReadLease=files_read_lease::ReadLease::new();
#[cfg(feature="desktop-files")]
fn files_read_lease_status(operation:u32){
    let lease=unsafe{FILES_READ_LEASE};let held=lease.held();
    r029_draw(&r029_command(1,operation,18,211,240,14,FILES_INK,
        if held{b"READ LOCKED"}else{b"UNLOCKED"}));
}
#[cfg(feature="desktop-files")]
fn files_close_read_lease(token:u64)->bool{
    let mut data=[0u8;256];
    let unlocked=file_handle_call(36,b"",token,0,&mut data,0)==0;
    // CLOSE uses the cached capability path: it must not need a live disk.
    let closed=file_handle_call(5,b"",token,0,&mut data,0)==0;
    unlocked&&closed
}
#[cfg(feature="desktop-files")]
fn files_acquire_read_lease()->bool{
    let current=unsafe{FILES_READ_LEASE};
    if current.held(){return false;}
    let mut data=[0u8;256];
    if !files_read_lease::ReadLease::supports_abi(
        file_handle_call(37,b"",0,0,&mut data,0)){return false;}
    let token=file_handle_call(1,b"/shared/readme",0,1,&mut data,0);
    if token==0||token==u64::MAX{return false;}
    if file_handle_call(34,b"",token,0,&mut data,0)!=0{
        let _=file_handle_call(5,b"",token,0,&mut data,0);return false;
    }
    let length=file_handle_call(25,b"",token,0,&mut data,72);
    let mut lease=files_read_lease::ReadLease::new();
    if length>20||!lease.capture(token,&data[..length as usize]){
        let _=files_close_read_lease(token);return false;
    }
    unsafe{FILES_READ_LEASE=lease;}
    write(b"desktop Files read lease acquired");true
}
#[cfg(feature="desktop-files")]
fn files_release_read_lease()->bool{
    let token=files_take_read_lease();
    if token==0{return false;}
    let released=files_close_read_lease(token);
    if released{write(b"desktop Files read lease released");}
    else{write(b"desktop Files read lease authority lost");}
    released
}
#[cfg(feature="desktop-files")]
fn files_take_read_lease()->u64{
    let mut lease=unsafe{FILES_READ_LEASE};let token=lease.clear();
    unsafe{FILES_READ_LEASE=lease;}token
}
#[cfg(feature="desktop-files")]
fn files_verify_read_lease()->bool{
    let lease=unsafe{FILES_READ_LEASE};
    if !lease.held(){return true;}
    let mut data=[0u8;256];
    let token=lease.token();
    let read=file_handle_call(25,b"",token,0,&mut data,72);
    let snapshot_ok=read<=20&&lease.verifies(token,&data[..read as usize]);
    let first=if snapshot_ok{file_handle_call(2,b"",token,0,&mut data,1)}else{u64::MAX};
    let cursor_ok=first<=1&&lease.verifies_cursor(token,&data[..first as usize]);
    let restored=cursor_ok&&file_handle_call(4,b"",token,0,&mut data,0)==0;
    if snapshot_ok&&cursor_ok&&restored{
        write(b"desktop Files positioned read preserved cursor");
        write(b"desktop Files retained read lease verified after refresh");true
    }else{
        let _=files_take_read_lease();
        let _=files_close_read_lease(token);
        files_read_lease_status(3);
        write(b"desktop Files read lease authority lost");false
    }
}
#[cfg(feature="desktop-files")]
fn files_directory_field(data:&[u8],operation:u32){
    let mut text=[0u8;22];
    let len=if data.is_empty(){text[..5].copy_from_slice(b"EMPTY");5}else{
        let len=data.len().min(22);
        for (out,byte) in text[..len].iter_mut().zip(data){*out=if *byte==b'\n'{b' '}else{*byte};}
        if data.len()>22{text[19..22].copy_from_slice(b"...");}len
    };
    r029_draw(&r029_command(1,operation,18,163,264,14,FILES_INK,&text[..len]));
}
#[cfg(any(feature="r031-files-app",feature="desktop-files"))]
fn files_gui_initial(){
    let mut data=[0u8;256];
    let listing=files_shared_listing(&mut data);
    r029_draw(&r029_command(1,2,18,140,204,14,FILES_INK,b"/shared"));
    #[cfg(not(feature="desktop-files"))]
    r029_draw(&r029_command(1,2,18,163,156,14,0x00ffffff,b"f:readme"));
    #[cfg(feature="desktop-files")]
    files_directory_field(&data[..listing],2);
    #[cfg(not(feature="desktop-files"))]let _=listing;
    let len=files_shared_content(&mut data);
    r029_draw(&r029_command(1,2,18,190,240,14,FILES_INK,&data[..len]));
    #[cfg(feature="desktop-files")]
    files_read_lease_status(2);
    write(b"R031.9 real file and directory contents rendered into Files window");
}
#[cfg(any(feature="r031-files-app",feature="desktop-files"))]
fn files_gui_refresh(){
    let mut data=[0u8;256];
    let listing=files_shared_listing(&mut data);
    #[cfg(feature="desktop-files")]files_directory_field(&data[..listing],3);
    #[cfg(not(feature="desktop-files"))]let _=listing;
    let len=files_shared_content(&mut data);
    // Replace the existing field; repeated saves do not consume new slots.
    r029_draw(&r029_command(1,3,18,190,240,14,FILES_INK,&data[..len]));
    write(b"R031.9 Files refreshed on-disk content after desktop IPC");
}
#[cfg(any(feature="r031-files-shell",feature="desktop-init"))]
fn shell_prepare_shared_data(){
    let mut data=[0u8;256];
    let count=vfs_call(4,b"/shared/readme",b"",&mut data,0);
    if count==u64::MAX{
        if vfs_call(8,b"/shared",b"",&mut data,0)==u64::MAX &&
           vfs_call(1,b"/shared",b"",&mut data,0)!=0{exit(207);}
        data[..14].copy_from_slice(b"HELLO INDIANOS");
        if vfs_call(3,b"/shared/readme",b"",&mut data,14)!=0{exit(208);}
        write(b"R031.9 PID1 provisioned persistent /shared/readme for GUI");
    }else if (1..=20).contains(&count)&&
             data[..count as usize].iter().all(|b|(0x20..=0x7e).contains(b)){
        write(b"R031.9 PID1 mounted existing persistent /shared/readme");
    }else{exit(209);}
    // PID1 can use the root VFS, but PID2 cannot read private files.
    if vfs_call(8,b"/shared",b"",&mut data,0)!=9||
       &data[..9]!=b"f:readme\n"{exit(210);}
}
#[cfg(any(any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-terminal",feature="desktop-terminal")))]
fn terminal_receive(sender:u32,out:&mut[u8;72])->usize{
    loop{
        // Authenticated cooperative wait, not an unbounded userland poll loop.
        let n=call(35,out.as_mut_ptr() as u64,32);
        if n==0{continue;}
        if !(8..=72).contains(&n)||
           u32::from_le_bytes(out[..4].try_into().unwrap())!=sender{exit(216);}
        let size=u32::from_le_bytes(out[4..8].try_into().unwrap()) as usize;
        if size>64||n!=size as u64+8{exit(217);}
        return size;
    }
}
#[cfg(feature="desktop-init")]
fn desktop_files_browser(key:u8,front:u32)->bool{
    desktop_files_pane(&[b'V',key],front)
}
#[cfg(feature="desktop-init")]
fn desktop_files_pane(request:&[u8],front:u32)->bool{
    suite_send(2,request);
    let mut reply=[0u8;72];
    let n=terminal_receive(2,&mut reply);
    let open=match &reply[8..8+n]{b"VIEWOPEN"=>true,b"VIEWCLOSED"=>false,_=>exit(216)};
    if desktop_present(front)!=0{exit(216);}
    open
}
#[cfg(feature="desktop-init")]
fn desktop_files_browser_action(request:&[u8],front:u32,open:&mut bool){
    let was_open=*open;
    *open=desktop_files_pane(request,front);
    write(match (was_open,*open){
        (false,true)=>b"desktop Files browser opened".as_slice(),
        (true,false)=>b"desktop Files browser closed".as_slice(),
        _=>b"desktop Files browser action acknowledged".as_slice(),
    });
}
#[cfg(feature="desktop-init")]
fn desktop_child_kind(name:&terminal_fs::Name)->Option<u8>{
    let mut data=[0u8;256];let n=vfs_call(8,b"/shared",b"",&mut data,0);
    if n>64{return None;}
    for record in data[..n as usize].split(|b|*b==b'\n'){
        if record.len()>=3&&record[1]==b':'&&&record[2..]==name.as_bytes(){
            return match record[0]{b'f'=>Some(b'f'),b'd'=>Some(b'd'),_=>None};
        }
    }
    None
}
#[cfg(feature="desktop-init")]
fn desktop_named_command(command:terminal_fs::Command){
    use terminal_fs::Command;
    let mut path=[0u8;24];let mut target=[0u8;24];let mut data=[0u8;256];
    let result=match command{
        Command::Read(name)=>{
            let len=name.path(&mut path);let n=vfs_call(4,&path[..len],b"",&mut data,0);
            let mut reply=[0u8;terminal_fs::MAX_DATA+1];
            let message=terminal_fs::named_text_reply(&data,n,&mut reply);
            suite_send(3,message);
            if message.first()==Some(&b'D'){write(b"desktop broker read named selected-volume file");}
            return;
        },
        Command::Touch(name)=>{let len=name.path(&mut path);vfs_call(3,&path[..len],b"",&mut data,0)},
        Command::CreateNote{name,bytes,len}=>{
            // Create with initial bytes in one existing VFS transaction.
            // Duplicate names are rejected by VFS; there is no replace fallback.
            let path_len=name.path(&mut path);
            data[..usize::from(len)].copy_from_slice(&bytes[..usize::from(len)]);
            vfs_call(3,&path[..path_len],b"",&mut data,usize::from(len))
        },
        Command::Mkdir(name)=>{let len=name.path(&mut path);vfs_call(1,&path[..len],b"",&mut data,0)},
        Command::Remove(name)=>{
            let Some(kind)=desktop_child_kind(&name)else{suite_send(3,b"E");return;};
            let len=name.path(&mut path);vfs_call(if kind==b'd'{2}else{6},&path[..len],b"",&mut data,0)
        },
        Command::Move{from,to}=>{
            let Some(kind)=desktop_child_kind(&from)else{suite_send(3,b"E");return;};
            let len=from.path(&mut path);let target_len=to.path(&mut target);
            vfs_call(if kind==b'd'{9}else{7},&path[..len],&target[..target_len],&mut data,0)
        },
        Command::Patch{name,offset,bytes,len}=>{
            let abi=file_handle_call(37,b"",0,0,&mut data,0);
            // Feature discovery is additive; never emulate this request by
            // replacing the file or changing its descriptor cursor.
            if abi&0xffff!=1||(abi>>16)&0xffff!=64||(abi>>32)&112!=112{
                suite_send(3,b"E");return;
            }
            let path_len=name.path(&mut path);
            let token=file_handle_call(1,&path[..path_len],0,3,&mut data,0);
            if token==0||token==u64::MAX{suite_send(3,b"E");return;}
            data[..len as usize].copy_from_slice(&bytes[..len as usize]);
            let count=file_handle_call(26,b"",token,offset as u64,&mut data,len as usize);
            // fsync is descriptor-bound; success requires the real device
            // barrier, not merely CLOSE or a successful metadata write.
            let synced=count==len as u64&&
                file_handle_call(27,b"",token,0,&mut data,0)!=u64::MAX;
            // Even a rejected write must release its cached descriptor.
            let closed=file_handle_call(5,b"",token,0,&mut data,0);
            if !synced||closed!=0{suite_send(3,b"E");return;}
            write(b"desktop broker native descriptor fsync completed");
            write(b"desktop broker positioned write committed");0
        },
        Command::Put{name,bytes,len}=>{
            let path_len=name.path(&mut path);data[..len as usize].copy_from_slice(&bytes[..len as usize]);
            vfs_call(5,&path[..path_len],b"",&mut data,len as usize)
        },
    };
    if result!=0{suite_send(3,b"E");return;}
    desktop_publish_named_mutation(b"O");
}
#[cfg(feature="desktop-init")]
fn desktop_refresh_files(){
    suite_send(2,b"REFRESH");let mut updated=[0u8;72];let n=terminal_receive(2,&mut updated);
    if &updated[8..8+n]!=b"UPDATED"{exit(218);}
}
#[cfg(feature="desktop-init")]
fn desktop_publish_named_mutation(reply:&[u8]){
    // Publication is complete before any redraw; a failed syscall is never
    // retried or turned into a different mutation based on a generic error.
    desktop_refresh_files();
    suite_send(3,reply);write(b"desktop broker committed named selected-volume mutation and refreshed Files");
}
#[cfg(any(feature="desktop-init",feature="desktop-terminal"))]
fn desktop_send_fragmented(peer:u32,family:long_document::fragmented_transport::Family,
    frames:impl IntoIterator<Item=[u8;long_document::WIRE_BYTES]>)->bool{
    long_document::fragmented_transport::send_acked(family,frames,|frame,ack|{
        suite_send(peer,frame);
        let mut response=[0u8;72];let n=terminal_receive(peer,&mut response);
        ack.matches(&response[8..8+n])
    })
}
#[cfg(feature="desktop-terminal")]
fn desktop_receive_fragmented(
    family:long_document::fragmented_transport::Family,
    accept:impl FnMut(&[u8;long_document::WIRE_BYTES])->Option<bool>)->bool{
    use core::cell::Cell;
    let peer_error=Cell::new(false);
    let complete=long_document::fragmented_transport::receive_acked(family,||{
        let mut response=[0u8;72];let n=terminal_receive(1,&mut response);
        if &response[8..8+n]==b"E"{peer_error.set(true);return None;}
        response[8..8+n].try_into().ok()
    },accept,|ack|suite_send(1,ack));
    if !complete&&!peer_error.get(){
        // Cancel a malformed stream instead of reporting partial text or
        // success. The broker will fail closed on this interrupted receipt.
        suite_send(1,b"E");
    }
    complete
}
#[cfg(feature="desktop-terminal")]
fn desktop_execute_large(request:long_document::large_request::Request,ids:&mut long_document::large_request::Ids)->long_document::large_request::Reply{
    use long_document::{large_request::{Request,Reply},fragmented::{Packets},
        fragmented_transport::Family,fragmented_read::{Query,ReadReceipt},
        fragmented_receipt::{Receipt,Outcome},snapshot::Snapshot};
    match request{
        Request::Read(query)=>{
            let Some(wire)=ids.next().and_then(|id|Query::new(query.name(),id))else{return Reply::Read(query,Snapshot::Unavailable);};
            suite_send(1,&wire.encode());
            let mut read=ReadReceipt::new(wire);
            let complete=desktop_receive_fragmented(Family::Read,|packet|
                read.observe(packet).then(||read.is_complete()));
            Reply::Read(query,if complete{read.finish()}else{Snapshot::Unavailable})
        },
        Request::Write(mutation)=>{
            let header=mutation.header();let mode=header.mode();let name=header.name();
            let Some(id)=ids.next()else{return Reply::Write(mutation,Outcome::Uncertain);};
            let bytes=mutation.bytes();
            let packets=Packets::new(mode,name,id,bytes).expect("immutable mutation");
            if !desktop_send_fragmented(1,Family::Mutation,packets){
                return Reply::Write(mutation,Outcome::Uncertain);
            }
            let mut receipt=Receipt::new(mode,name,id,bytes).expect("immutable mutation");
            let complete=desktop_receive_fragmented(Family::Receipt,|packet|
                receipt.observe(packet).then(||receipt.is_complete()));
            Reply::Write(mutation,if complete{receipt.finish()}else{Outcome::Uncertain})
        }
    }
}
#[cfg(feature="desktop-init")]
fn desktop_snapshot_document(name:terminal_fs::Name)->long_document::snapshot::Snapshot{
    use long_document::snapshot::{Probe,Snapshot};
    let mut path=[0u8;24];let len=name.path(&mut path);let mut buffer=[0u8;256];
    // Only the selected shared leaf and a held read-only descriptor.
    // Probe requires actual EOF (even at the exact capacity) and close.
    let token=file_handle_call(1,&path[..len],0,1,&mut buffer,0);
    if token==0||token==u64::MAX{return Snapshot::Unavailable;}
    let mut probe=Probe::new();
    while let Some(amount)=probe.next_capacity(){
        let count=file_handle_call(2,b"",token,0,&mut buffer,amount);
        if !probe.observe(count,&buffer){break;}
    }
    let closed=file_handle_call(5,b"",token,0,&mut buffer,0)==0;
    probe.finish(closed)
}
#[cfg(feature="desktop-init")]
fn desktop_long_query(query:long_document::fragmented_read::Query){
    use long_document::{fragmented_read::ReplyPackets,fragmented_transport::Family};
    let snapshot=desktop_snapshot_document(query.name());
    if !desktop_send_fragmented(3,Family::Read,ReplyPackets::new(query,&snapshot)){
        // Do not reinterpret an interrupted stream as another command.
        write(b"desktop broker rejected interrupted long read response");
        exit(219);
    }
    write(b"desktop broker complete bounded descriptor snapshot");
}
#[cfg(feature="desktop-init")]
fn desktop_long_mutation(ready:long_document::fragmented::ReadyDocument){
    use long_document::{fragmented::Mode,fragmented_receipt::ReceiptPackets,fragmented_transport::Family};
    let header=ready.header();let bytes=ready.bytes();
    let mut path=[0u8;24];let mut data=[0u8;256];
    let len=header.name().path(&mut path);data[..bytes.len()].copy_from_slice(bytes);
    // The staged whole document is the only VFS call. Same selected leaf
    // and PID1 create/replace authority as existing Notes. No fallback.
    let op=if header.mode()==Mode::Create{3}else{5};
    let success=vfs_call(op,&path[..len],b"",&mut data,bytes.len())==0;
    if success{desktop_refresh_files();}
    let packets=ReceiptPackets::new(header.mode(),header.name(),header.id(),bytes,success)
        .expect("validated complete document");
    if !desktop_send_fragmented(3,Family::Receipt,packets){
        write(b"desktop broker interrupted long mutation receipt");exit(219);
    }
    if success{write(b"desktop broker committed complete fragmented named mutation and refreshed Files");}
}
#[cfg(feature="desktop-init")]
fn desktop_long_document(request:long_document::Request){
    use long_document::{Request,ReadReply,receipt::MutationReceipt};
    let mut path=[0u8;24];let mut data=[0u8;256];
    match request{
        Request::Read(name)=>{
            let len=name.path(&mut path);
            let n=vfs_call(4,&path[..len],b"",&mut data,0);
            let reply=ReadReply::from_read(&data,n).encode();
            suite_send(3,&reply);
            write(b"desktop broker longer document read attempted");
        },
        Request::Create(name,body)|Request::Replace(name,body)=>{
            // The same shared-leaf Name, selected-volume operations and
            // existing PID1 authority as legacy Notes; no partial writes,
            // arbitrary paths, authority changes or create-to-replace fallback.
            let path_len=name.path(&mut path);
            let bytes=body.as_bytes();
            data[..bytes.len()].copy_from_slice(bytes);
            let op=if matches!(request,Request::Create(_, _)){3}else{5};
            let result=vfs_call(op,&path[..path_len],b"",&mut data,bytes.len());
            let reply=MutationReceipt::new(request,result==0).expect("validated request").encode();
            if result==0{desktop_publish_named_mutation(&reply);}
            else{suite_send(3,&reply);}
        }
    }
}
#[cfg(any(feature="r031-files-shell",feature="desktop-init"))]
fn terminal_exchange(byte:u8,begin:bool)->bool{
    terminal_exchange_with_start(byte,begin,None)
}
#[cfg(any(feature="r031-files-shell",feature="desktop-init"))]
fn terminal_exchange_with_start(byte:u8,begin:bool,start:Option<&[u8]>)->bool{
    #[cfg(feature="desktop-init")]
    let mut exchange=terminal_broker::Exchange::new(byte,begin);
    if begin{
        suite_send(3,start.unwrap_or(if cfg!(feature="desktop-init")&&byte==b'n'{b"N"}else{b"B"}));
    }else{suite_send(3,&[b'K',byte]);}
    let mut response=[0u8;72];
    loop{
        let len=terminal_receive(3,&mut response);
        let message=&response[8..8+len];
        #[cfg(feature="desktop-init")]
        if message.starts_with(b"N3"){
            // Collection reserves this turn's one authenticated physical
            // Enter request before any frame is accepted. No other message
            // may borrow that admission or cause a partial VFS operation.
            use long_document::fragmented_exchange::Collection;
            let Some(mut collected)=Collection::begin(&mut exchange,message)else{
                suite_send(3,b"E");continue;
            };
            let complete=collected.receive_remaining(||{
                let mut packet=[0u8;72];let n=terminal_receive(3,&mut packet);
                packet[8..8+n].try_into().ok()
            },|ack|suite_send(3,ack));
            if !complete{suite_send(3,b"E");continue;}
            let ready=collected.take_ready().expect("complete transaction");
            drop(collected);
            desktop_long_mutation(ready);
            continue;
        }
        #[cfg(feature="desktop-init")]
        match exchange.observe(message){
            Ok(terminal_broker::Decision::Complete(editing))=>return editing,
            Ok(terminal_broker::Decision::Dispatch)=>{},
            Ok(terminal_broker::Decision::Denied)=>{
                suite_send(3,b"E");
                write(b"desktop broker denied filesystem request outside submitted Enter");
                continue;
            },
            Err(())=>{
                write(b"desktop broker rejected duplicate or invalid transaction reply");
                exit(219);
            },
        }
        match message{
            b"A"=>return true,
            b"C"=>return false,
            b"L"=>{
                // PID3 supplies no path: only this broker's shared directory.
                let mut data=[0u8;256];
                let n=vfs_call(8,b"/shared",b"",&mut data,0);
                let mut text=[0u8;terminal_line::MAX_NOTE];
                let rendered=if n<=64{
                    terminal_line::directory_text(&data[..n as usize],&mut text)
                }else{None};
                if let Some(size)=rendered{
                    let mut reply=[0u8;21];reply[0]=b'L';
                    reply[1..1+size].copy_from_slice(&text[..size]);
                    suite_send(3,&reply[..1+size]);
                    write(b"R055 PID1 listed persistent shared directory through bounded broker");
                }else{suite_send(3,b"E");}
            },
            #[cfg(feature="desktop-init")]
            message if message==terminal_fs::shared_listing::CATALOG_REQUEST=>{
                use terminal_fs::shared_listing::{self, CATALOG_LIMIT, CATALOG_REPLY};
                // The existing Enter transaction grants one request, with no
                // caller-selected path and no filesystem mutation.
                let mut data=[0u8;256];
                let n=vfs_call(8,b"/shared",b"",&mut data,0);
                if n<=CATALOG_LIMIT as u64&&shared_listing::parse(&data[..n as usize]).is_ok(){
                    let mut reply=[0u8;64];reply[0]=CATALOG_REPLY;
                    reply[1..1+n as usize].copy_from_slice(&data[..n as usize]);
                    suite_send(3,&reply[..1+n as usize]);
                    write(b"desktop Notes received complete shared names");
                }else{suite_send(3,b"E");}
            },
            b"S"=>{
                let mut data=[0u8;256];
                let n=vfs_call(4,b"/shared/readme",b"",&mut data,0);
                if n>terminal_line::MAX_NOTE as u64{suite_send(3,b"E");}
                else{
                    // This fixed-note stat reports actual readable byte length,
                    // not unrelated metadata or an unvalidated client value.
                    let reply=[b'S',b'0'+(n/10) as u8,b'0'+(n%10) as u8];
                    suite_send(3,&reply);
                    write(b"R055 PID1 measured persistent note through bounded broker");
                }
            },
            #[cfg(feature="desktop-init")]
            message if message.starts_with(b"Q3")=>{
                if let Some(query)=long_document::fragmented_read::Query::decode(message){desktop_long_query(query);}
                else{suite_send(3,b"E");}
            },
            #[cfg(feature="desktop-init")]
            message if message.starts_with(b"N2")=>{
                // This branch is only reached after the existing authenticated
                // PID3 exchange admits one physical Enter transaction.
                if let Some(request)=long_document::decode(message){desktop_long_document(request);}
                else{suite_send(3,b"E");}
            },
            message if message.first()==Some(&b'F')=>{
                #[cfg(feature="desktop-init")]
                if let Some(command)=terminal_fs::decode(message){desktop_named_command(command);}
                else{suite_send(3,b"E");}
                #[cfg(not(feature="desktop-init"))]
                suite_send(3,b"E");
            },
            b"R"=>{
                let mut data=[0u8;256];
                let n=vfs_call(4,b"/shared/readme",b"",&mut data,0);
                if !(1..=20).contains(&n)||
                   data[..n as usize].iter().any(|b|!(0x20..=0x7e).contains(b)){
                    suite_send(3,b"E");
                }else{
                    let mut reply=[0u8;21];reply[0]=b'D';
                    reply[1..1+n as usize].copy_from_slice(&data[..n as usize]);
                    suite_send(3,&reply[..1+n as usize]);
                    write(b"R051 PID1 read Terminal note through bounded file broker");
                }
            },
            _ if (2..=21).contains(&len)&&message[0]==b'W'&&
                 message[1..].iter().all(|b|(0x20..=0x7e).contains(b))=>{
                // The sender cannot supply a path, PID, descriptor or pointer.
                // This broker grants only overwrite of its one shared note.
                let mut data=[0u8;256];data[..len-1].copy_from_slice(&message[1..]);
                if vfs_call(5,b"/shared/readme",b"",&mut data,len-1)!=0{
                    suite_send(3,b"E");continue;
                }
                suite_send(2,b"REFRESH");
                let mut updated=[0u8;72];
                let n=terminal_receive(2,&mut updated);
                if &updated[8..8+n]!=b"UPDATED"{exit(218);}
                suite_send(3,b"O");
                write(b"R051 PID1 committed authenticated Terminal note and refreshed Files");
            },
            _=>exit(219),
        }
    }
}
#[cfg(any(feature="r031-files-terminal",feature="desktop-terminal"))]
fn terminal_field(text:&[u8]){
    r029_draw(&r029_command(2,3,24,181,270,14,0x00ffffff,text));
}
#[cfg(feature="desktop-terminal")]
fn paint_notes(notes: Option<&desktop_notes::Notes>, registered: &mut bool) {
    let fields=notes.map_or([&b" "[..];4],desktop_notes::Notes::fields);
    let document_rows=notes.map_or([false;3],desktop_notes::Notes::document_rows);
    let selection=notes.map_or([0;3],desktop_notes::Notes::selection_masks);
    let kind=if *registered {3} else {2};
    for (i, y) in desktop_notes::menu_layout::FIELD_ROWS[..3].iter().copied().enumerate(){
        let label=if fields[i].is_empty(){b" "}else{fields[i]};
        let command=r029_command(2,kind,desktop_notes::menu_layout::FIELD_X,y,
            desktop_notes::menu_layout::FIELD_WIDTH,desktop_notes::menu_layout::FIELD_HEIGHT,0x00ffffff,label);
        if document_rows[i]{
            // Retain the existing validated GUI field and upload only the
            // private PID3 canvas. Document typography is a Ring-3 style.
            if call(18,command.as_ptr() as u64,64)!=0||!app_pixel_upload(&command,true,selection[i]){exit(91);}
        }else{r029_draw(&command);}
    }
    *registered=true;
    terminal_field(fields[3]);
}

#[cfg(feature="desktop-terminal")]
fn finish_notes_session(notes:&mut Option<desktop_notes::Notes>,recent:&mut desktop_notes::Recents,
                        registered:&mut bool,editing:&mut bool){
    let Some(form)=notes.take()else{exit(222);};
    *recent=form.recents();
    *editing=false;
    paint_notes(None,registered);
    terminal_field(b"TERMINAL READY N NOTES");
    suite_send(1,b"C");
}

#[cfg(any(feature="desktop-terminal",feature="test-g6-two-writers"))]
fn terminal_edit_call(path:&[u8],ticket:u64,offset:u64,input:&[u8])->u64{
    let mut wire=[0u8;64];
    if path.len()>=24{return u64::MAX;}
    wire[..path.len()].copy_from_slice(path);
    wire[24..32].copy_from_slice(&ticket.to_le_bytes());
    wire[32..40].copy_from_slice(&offset.to_le_bytes());
    if !input.is_empty(){
        wire[40..48].copy_from_slice(&(input.as_ptr() as u64).to_le_bytes());
        wire[48..56].copy_from_slice(&(input.len() as u64).to_le_bytes());
    }
    call(42,u64::from(ticket!=0),wire.as_ptr() as u64)
}
#[cfg(any(feature="r031-files-terminal",feature="desktop-terminal"))]
fn terminal_service(){
    use terminal_line::Action;
    #[cfg(feature="desktop-terminal")]
    let mut line=terminal_line::DeskEditor::new();
    #[cfg(not(feature="desktop-terminal"))]
    let mut line=terminal_line::Line::new();
    let mut editing=false;
    #[cfg(feature="desktop-terminal")]
    let mut admission_probed=false;
    #[cfg(feature="desktop-terminal")]
    let (mut notes, mut notes_registered)=(None::<desktop_notes::Notes>,false);
    #[cfg(feature="desktop-terminal")]
    let mut recent_notes=desktop_notes::Recents::new();
    #[cfg(feature="desktop-terminal")]
    let mut large_ids=long_document::large_request::Ids::new();
    let mut response=[0u8;72];
    loop{
        let len=terminal_receive(1,&mut response);
        match &response[8..8+len]{
            b"EXIT"=>break,
            #[cfg(all(feature="desktop-terminal",feature="test-g6-two-writers"))]
            b"DUAL"=>desktop_lock_probe::verify_independent_writers(false),
            begin if matches!(begin,b"B"|b"N") ||
                cfg!(feature="desktop-terminal") && begin.starts_with(b"FNOTE")=>{
                let open_notes=begin==b"N";
                #[cfg(feature="desktop-terminal")]
                let from_files=if let Some(name)=begin.strip_prefix(b"FNOTE"){
                    if editing { exit(222); }
                    let Some(name)=terminal_fs::Name::parse(name)else{exit(222);};
                    let Some(form)=desktop_notes::Notes::from_files(recent_notes,name)else{exit(222);};
                    Some(form)
                } else {None};
                #[cfg(feature="desktop-terminal")]
                if !admission_probed{
                    // Authenticated PID3 still has no submitted command on B.
                    // Probe the real broker with a mutation before allowing
                    // ordinary editing; it must reject without touching disk.
                    suite_send(1,b"WUNAUTHORIZED");
                    let n=terminal_receive(1,&mut response);
                    if &response[8..8+n]!=b"E"{exit(223);}
                    write(b"desktop Terminal unsolicited filesystem mutation denied");
                    admission_probed=true;
                }
                line.clear();editing=true;
                #[cfg(feature="desktop-terminal")]
                if open_notes||from_files.is_some(){
                    notes=from_files.or_else(||Some(desktop_notes::Notes::with_recents(recent_notes)));
                    paint_notes(notes.as_ref(),&mut notes_registered);
                    suite_send(1,b"A");
                    continue;
                }
                let _=open_notes;
                terminal_field(b"> ");suite_send(1,b"A");
            },
            #[cfg(feature="desktop-terminal")]
            [kind @ (b'P'|b'T'),value]=>{
                // T is a precise client cell, not a keyboard event. Legacy
                // controls are resolved only against PID3's current page.
                let key=if *kind==b'P'{Some(*value)}
                    else{desktop_notes::menu_layout::text_cell_candidate(*value)};
                if editing&&key==Some(desktop_notes::menu_layout::CLOSE_MENU)&&
                    notes.as_mut().is_some_and(desktop_notes::Notes::menu_close_from_pointer){
                    finish_notes_session(&mut notes,&mut recent_notes,&mut notes_registered,&mut editing);
                }else if editing&&*kind==b'T'&&notes.as_mut().is_some_and(|form|form.long_text_pointer(*value)){
                    paint_notes(notes.as_ref(),&mut notes_registered);
                    write(b"desktop Notes longer local pointer acknowledged");
                    suite_send(1,b"A");
                }else if editing&&notes.as_mut().is_some_and(|form|key.is_some_and(|key|form.menu_pointer(key))){
                    paint_notes(notes.as_ref(),&mut notes_registered);
                    suite_send(1,b"A");
                }else{suite_send(1,b"I");}
            },
            message if message.len()==2&&message[0]==b'K'&&editing=>{
                #[cfg(feature="desktop-terminal")]
                if let Some(form)=notes.as_mut(){
                    match form.key(message[1]){
                        desktop_notes::Action::Close=>{
                            finish_notes_session(&mut notes,&mut recent_notes,&mut notes_registered,&mut editing);
                            continue;
                        },
                        desktop_notes::Action::Submit(command)=>{
                            let mut request=[0u8;64];
                            let Some(n)=terminal_fs::encode(command,&mut request)else{exit(220);};
                            suite_send(1,&request[..n]);
                            let len=terminal_receive(1,&mut response);
                            form.reply(&response[8..8+len]);
                        },
                        desktop_notes::Action::LargeSubmit(request)=>{
                            form.reply_large(desktop_execute_large(request,&mut large_ids));
                        },
                        desktop_notes::Action::LongSubmit(request)=>{
                            let Some(packet)=long_document::encode(request)else{exit(220);};
                            suite_send(1,&packet);
                            let len=terminal_receive(1,&mut response);
                            form.reply_long(&response[8..8+len]);
                        },
                        desktop_notes::Action::ListShared=>{
                            suite_send(1,terminal_fs::shared_listing::CATALOG_REQUEST);
                            let len=terminal_receive(1,&mut response);
                            form.reply(&response[8..8+len]);
                        },
                        desktop_notes::Action::Paint=>{},
                    }
                    paint_notes(Some(form),&mut notes_registered);
                    suite_send(1,b"A");
                    continue;
                }
                match line.feed(message[1]){
                    #[cfg(feature="desktop-terminal")]
                    Action::Notes=>{
                        notes=Some(desktop_notes::Notes::with_recents(recent_notes));
                        paint_notes(notes.as_ref(),&mut notes_registered);
                        suite_send(1,b"A");
                    },
                    Action::Changed=>{
                        let mut display=[0;22];let n=line.display(&mut display);
                        terminal_field(&display[..n]);suite_send(1,b"A");
                    },
                    Action::Leave=>{
                        editing=false;terminal_field(if cfg!(feature="desktop-terminal"){b"TERMINAL READY N NOTES"}else{b"TERMINAL READY"});suite_send(1,b"C");
                    },
                    Action::Local(reply)=>{
                        terminal_field(reply.bytes());suite_send(1,b"A");
                    },
                    Action::Invalid=>{
                        terminal_field(b"INVALID COMMAND");suite_send(1,b"A");
                    },
                    action=>{
                        match action{
                            Action::Read=>suite_send(1,b"R"),
                            Action::List=>suite_send(1,b"L"),
                            Action::Stat=>suite_send(1,b"S"),
                            Action::Filesystem(command)=>{
                                #[cfg(feature="desktop-terminal")]
                                {
                                    let mut request=[0u8;64];
                                    let Some(n)=terminal_fs::encode(command,&mut request)else{exit(220);};
                                    suite_send(1,&request[..n]);
                                }
                                #[cfg(not(feature="desktop-terminal"))]
                                {let _=command;terminal_field(b"INVALID COMMAND");suite_send(1,b"A");continue;}
                            },
                            Action::Delegated(terminal_fs::Command::Patch{name,offset,bytes,len})=>{
                                #[cfg(feature="desktop-terminal")]
                                {
                                    let mut path=[0u8;24];let prefix=b"/shared/terminal/";
                                    let end=prefix.len()+name.as_bytes().len();
                                    let Some(leaf)=path.get_mut(prefix.len()..end)
                                        .filter(|_|name.as_bytes().len()<=terminal_line::DELEGATED_NAME_MAX)
                                    else{
                                        terminal_field(b"INVALID COMMAND");suite_send(1,b"A");continue;
                                    };
                                    leaf.copy_from_slice(name.as_bytes());
                                    path[..prefix.len()].copy_from_slice(prefix);
                                    let ticket=terminal_edit_call(&path[..end],0,0,&[]);
                                    if ticket!=u64::MAX&&terminal_edit_call(&path[..end],ticket,u64::from(offset),&bytes[..usize::from(len)])==0{
                                        terminal_field(b"SAVED");
                                        write(b"desktop Terminal committed direct scoped edit");
                                    }else{terminal_field(b"IO ERROR");}
                                }
                                #[cfg(not(feature="desktop-terminal"))]
                                {let _=(name,offset,bytes,len);terminal_field(b"INVALID COMMAND");}
                                suite_send(1,b"A");continue;
                            },
                            Action::Write{bytes,len}=>{
                                let mut request=[0u8;21];request[0]=b'W';
                                request[1..1+len].copy_from_slice(&bytes[..len]);
                                suite_send(1,&request[..1+len]);
                            },
                            _=>exit(220),
                        }
                        let size=terminal_receive(1,&mut response);
                        match &response[8..8+size]{
                            b"O"=>terminal_field(b"SAVED"),
                            b"XL" | b"XB"=>{
                                #[cfg(feature="desktop-terminal")]
                                terminal_field(if &response[8..8+size]==b"XL"{b"FILE OVER 20 BYTES"}else{b"NOT PLAIN TEXT"});
                                #[cfg(not(feature="desktop-terminal"))]
                                terminal_field(b"IO ERROR");
                            },
                            b"E"=>{
                                terminal_field(b"IO ERROR");
                                #[cfg(feature="desktop-terminal")]
                                write(b"desktop Terminal filesystem request failed");
                            },
                            data if (1..=21).contains(&data.len())&&data[0]==b'L'&&
                                data[1..].iter().all(|b|(0x20..=0x7e).contains(b))=>{
                                terminal_field(if data.len()==1{b"EMPTY DIRECTORY"}else{&data[1..]});
                                let mut text=[0u8;64];let prefix=b"R055 Terminal directory: ";
                                text[..prefix.len()].copy_from_slice(prefix);
                                text[prefix.len()..prefix.len()+data.len()-1].copy_from_slice(&data[1..]);
                                write(&text[..prefix.len()+data.len()-1]);
                            },
                            data if data.len()==3&&data[0]==b'S'&&
                                data[1].is_ascii_digit()&&data[2].is_ascii_digit()&&
                                (data[1]-b'0')*10+data[2]-b'0'<=20=>{
                                let mut text=*b"00 BYTES";text[..2].copy_from_slice(&data[1..]);
                                terminal_field(&text);
                                let mut report=*b"R055 Terminal stat: 00 BYTES";
                                report[20..22].copy_from_slice(&data[1..]);write(&report);
                            },
                            data if (1..=21).contains(&data.len())&&data[0]==b'D'&&
                                data[1..].iter().all(|b|(0x20..=0x7e).contains(b))=>{
                                terminal_field(if data.len()==1{b"EMPTY FILE"}else{&data[1..]});
                                write(b"R051 Terminal displayed brokered persistent note");
                                let prefix=b"R051 Terminal readback: ";
                                let mut readback=[0u8;64];
                                readback[..prefix.len()].copy_from_slice(prefix);
                                let end=prefix.len()+data.len()-1;
                                readback[prefix.len()..end].copy_from_slice(&data[1..]);
                                write(&readback[..end]);
                            },
                            _=>exit(221),
                        }
                        suite_send(1,b"A");
                    },
                }
            },
            _=>exit(222),
        }
    }
}
// Guest-visible local UDP syscall 36. The claim is intentionally supplied
// from userspace and must be compared to the independently authenticated PCB.
#[cfg(any(any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-app",feature="desktop-files"),any(feature="r031-files-terminal",feature="desktop-terminal")))]
fn local_udp(op:u64,claimed:u32,source:u16,destination:u16,
             address:u64,length:usize)->u64 {
 let mut descriptor=[0u8;64];
 descriptor[..4].copy_from_slice(&claimed.to_le_bytes());
 descriptor[8..10].copy_from_slice(&source.to_le_bytes());
 descriptor[10..12].copy_from_slice(&destination.to_le_bytes());
 descriptor[12..16].copy_from_slice(&(length as u32).to_le_bytes());
 descriptor[16..24].copy_from_slice(&address.to_le_bytes());
 call(36,op,descriptor.as_ptr() as u64)
}
#[cfg(any(any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-app",feature="desktop-files")))]
fn local_bind(pid:u32,source:u16){
 if local_udp(1,pid,source,0,0,0)!=0{exit(229);}
}
#[cfg(any(any(feature="r031-files-shell",feature="desktop-init"),any(feature="r031-files-app",feature="desktop-files")))]
fn local_send(pid:u32,source:u16,destination:u16,payload:&[u8]){
 if local_udp(2,pid,source,destination,payload.as_ptr() as u64,
              payload.len())!=0{exit(230);}
}
// The normal session routes policy to PID4 through authenticated IPC.
#[cfg(feature="desktop-init")]
fn desktop_startup_handshakes(){
    let mut startup=desktop_startup::Startup::default();
    loop{
        let mut packet=[0u8;72];
        // Cooperative receive lets a delayed service run. The kernel's
        // startup budget owns timeout/recovery, not an empty nonblocking read.
        let n=call(35,packet.as_mut_ptr() as u64,32);
        if n==0{continue;}
        if n>72{exit(142);}
        match startup.observe(&packet[..n as usize]){
            Ok(true)=>return,Ok(false)=>{},Err(())=>exit(142),
        }
    }
}
#[cfg(any(feature="desktop-init",feature="desktop-compositor"))]
fn desktop_receive(sender:u32,out:&mut[u8;72])->usize{
    loop{
        let n=call(35,out.as_mut_ptr() as u64,32);
        if n==0{continue;}
        if !(8..=72).contains(&n)||u32::from_le_bytes(out[..4].try_into().unwrap())!=sender{exit(244);}
        let len=u32::from_le_bytes(out[4..8].try_into().unwrap()) as usize;
        if len>64||n!=len as u64+8{exit(245);}
        return len;
    }
}
#[cfg(feature="desktop-init")]
fn desktop_pointer_ack(pointer:u64){
    let mut line=*b"desktop physical pointer x=0x00000000 y=0x00000000 buttons=0x00000000";
    for (offset,value) in [(29,pointer&0xffff),(42,(pointer>>16)&0xffff),(61,(pointer>>32)&1)]{
        for i in 0..8{line[offset+i]=b"0123456789abcdef"[((value>>((7-i)*4))&15) as usize];}
    }
    write(&line);
}
#[cfg(feature="desktop-init")]
static mut DESKTOP_REQUEST_SEQUENCE:u64=0;
#[cfg(feature="desktop-init")]
fn desktop_control(request:&[u8])->(u32,u8){
    #[cfg(feature="test-slint-panel-input")]
    unsafe{SLINT_ORIGIN=None;}
    if request.len()>6{exit(246);}
    let sequence=unsafe{
        let Some(next)=DESKTOP_REQUEST_SEQUENCE.checked_add(1)else{exit(246);};
        DESKTOP_REQUEST_SEQUENCE=next;next
    };
    let mut command=[0u8;15];command[0]=b'S';command[1..9].copy_from_slice(&sequence.to_le_bytes());
    command[9..9+request.len()].copy_from_slice(request);suite_send(4,&command[..9+request.len()]);
    let mut replayed=false;
    for _ in 0..16{
        let mut reply=[0u8;72];let n=desktop_receive(4,&mut reply);let message=&reply[8..8+n];
        if n==20&&&message[..10]==b"COMPOSITOR"{
            let committed=u64::from_le_bytes(message[10..18].try_into().unwrap());
            if committed>sequence||!matches!(message[18],1|2)||message[19]>11||replayed{exit(246);}
            replayed=true;
            if committed==sequence{return (message[18] as u32,message[19]);}
            if committed.checked_add(1)!=Some(sequence){exit(246);}
            suite_send(4,&command[..9+request.len()]);continue;
        }
        if n!=if cfg!(feature="test-slint-panel-input"){15}else{11}||message[0]!=b'A'||!matches!(message[9],1|2){exit(246);}
        let result=message[10];
        if result==desktop_launch::OPEN_NOTES{
            if message[9]!=2||!desktop_launch::notes_input(request){exit(246);}
        }else if matches!(result,desktop_launch::FILES_NOTES_PRESS|desktop_launch::FILES_BROWSE_PRESS|desktop_launch::FILES_READER_PRESS|desktop_launch::FILES_FIRST_PRESS|desktop_launch::FILES_FILTER_PRESS)||
            desktop_launch::files_row_result(result).is_some(){
            if message[9]!=1||!desktop_launch::files_action_press(request){exit(246);}
        }else if desktop_launch::notes_menu_action(result).is_some()||
                  desktop_launch::notes_text_cell_result(result).is_some(){
            if message[9]!=2||!desktop_launch::files_action_press(request){exit(246);}
        }else if result!=desktop_launch::UTILITY_INPUT&&(result>14||result>=12&&request!=b"Vp"){exit(246);}
        let acknowledged=u64::from_le_bytes(message[1..9].try_into().unwrap());
        if acknowledged==sequence{
            #[cfg(feature="test-slint-panel-input")]
            if message[9]==1&&message[10]==0&&message[11..15]!=[255;4]{
                let x=u16::from_le_bytes([message[11],message[12]]);
                let y=u16::from_le_bytes([message[13],message[14]]);
                unsafe{SLINT_ORIGIN=Some((x,y));}
            }
            return (message[9] as u32,message[10]);
        }
        if acknowledged>sequence{exit(246);}
    }
    exit(246)
}
#[cfg(any(feature="r031-shell",feature="r031-supervisor-shell",feature="r031-files-shell",feature="desktop-init"))]
fn desktop_present(front:u32)->u64{
    #[cfg(feature="desktop-init")]{if !(1..=2).contains(&front){return u64::MAX;}desktop_control(&[b'P',front as u8]);0}
    #[cfg(not(feature="desktop-init"))]{call(23,front as u64,0)}
}
#[cfg(any(feature="r031-shell",feature="r031-supervisor-shell",feature="r031-files-shell",feature="desktop-init"))]
fn desktop_key(key:u8)->u64{
    #[cfg(feature="desktop-init")]{desktop_control(&[b'K',key]);0}
    #[cfg(not(feature="desktop-init"))]{let action=match key{b'1'=>1,b'2'=>2,b'h'=>3,b'm'=>4,b'r'=>5,b'a'=>6,_=>return u64::MAX};call(24,action,0)}
}
#[cfg(any(feature="desktop-init",feature="desktop-compositor",feature="desktop-files",feature="desktop-terminal"))]
fn compositor_read(request: compositor_pixels::Request) -> Option<[u8; compositor_pixels::REPLY_BYTES]> {
    let mut wire = request.wire();
    (call(37, compositor_pixels::OPERATION, wire.as_mut_ptr() as u64) == 0).then_some(wire)
}

#[cfg(any(feature="desktop-init",feature="desktop-files",feature="desktop-terminal"))]
fn compositor_read_denied() -> bool {
    // INFO has no token or geometry to invalidate: a valid owned destination
    // distinguishes lack of compositor authority from a malformed request.
    let mut info=[0u8;64];
    if call(37,8,info.as_mut_ptr() as u64)!=u64::MAX{return false;}
    compositor_read(compositor_pixels::Request {
        window: 1, x: 0, y: 0, count: 0, generation: 0,
    }).is_none()
}

#[cfg(feature="desktop-compositor")]
fn compose_desktop_row(
    manager: &desktop_window::Manager, screen: (u16, u16), row: &mut [u32], scratch: &mut [u32],
) -> Option<()> {
    use compositor_pixels::{Request, HEADER_BYTES, OPAQUE, ROW_PIXELS};
    let mut snapshots = [None; 2];
    for (slot, snapshot) in snapshots.iter_mut().enumerate() {
        if manager.client_origin(slot).is_none() { continue; }
        let query = Request { window: slot as u16 + 1, x: 0, y: 0, count: 0, generation: 0 };
        let info = compositor_read(query)?;
        let generation = u64::from_le_bytes(info[..8].try_into().ok()?);
        let width = u16::from_le_bytes(info[8..10].try_into().ok()?);
        let height = u16::from_le_bytes(info[10..12].try_into().ok()?);
        *snapshot = Some((query, info, generation, (width, height)));
    }
    manager.compose_row::<ROW_PIXELS>(screen, row, scratch, |screen, strip| {
        let mut layers = [[None; ROW_PIXELS]; 2];
        let mut destinations = [0; 2];
        for (slot, pixels) in layers.iter_mut().enumerate() {
            let Some((query, info, generation, dimensions)) = &snapshots[slot] else { continue; };
            let Some(span) = manager.client_read_span(slot, screen, strip.len() as u16, *dimensions)
                else { continue; };
            let request = Request { x: span.x, y: span.y, count: span.count, generation: *generation, ..*query };
            let reply = compositor_read(request)?;
            if reply[..HEADER_BYTES] != info[..HEADER_BYTES] { return None; }
            destinations[slot] = i32::from(span.destination);
            for (out, bytes) in pixels.iter_mut().zip(reply[HEADER_BYTES..].chunks_exact(8))
                .take(usize::from(span.count)) {
                let value = u64::from_le_bytes(bytes.try_into().ok()?);
                *out = match value {
                    0 => None,
                    value if value >> 32 == OPAQUE >> 32 => Some(value as u32),
                    _ => return None,
                };
            }
        }
        manager.compose_screen_strip(screen, destinations, &mut layers, strip);
        Some(())
    })
}

#[cfg(feature="desktop-compositor")]
fn verify_client_snapshots(manager: &desktop_window::Manager) -> bool {
    use compositor_pixels::{Request, HEADER_BYTES, OPAQUE};
    use desktop_window::{compose_client_row, ClientSpan};
    let mut colors = [0; 2];
    // Probe the first badge row (transparent x=14, opaque x=15), not
    // the upper browser strip. PID2 and PID4 must use identical geometry.
    let files_badge_y = files_compositor_layout::OVERLAY_HEIGHT;
    for (window, x, y) in [(1, 14, files_badge_y), (2, 19, 175)] {
        let query = Request { window, x: 0, y: 0, count: 0, generation: 0 };
        let Some(info) = compositor_read(query) else { return false; };
        let generation = u64::from_le_bytes(info[..8].try_into().unwrap());
        let width = u16::from_le_bytes(info[8..10].try_into().unwrap());
        let height = u16::from_le_bytes(info[10..12].try_into().unwrap());
        if generation == 0 || width <= x + 1 || height <= y { return false; }
        let read = Request { window, x, y, count: 2, generation };
        let Some(row) = compositor_read(read) else { return false; };
        let transparent = u64::from_le_bytes(row[HEADER_BYTES..HEADER_BYTES + 8].try_into().unwrap());
        let opaque = u64::from_le_bytes(row[HEADER_BYTES + 8..HEADER_BYTES + 16].try_into().unwrap());
        if row[..HEADER_BYTES] != info[..HEADER_BYTES] || transparent != 0 ||
           opaque >> 32 != OPAQUE >> 32 || opaque as u32 == 0 ||
           compositor_read(Request { generation: generation ^ (1 << 63), ..read }).is_some() ||
           compositor_read(Request { x: width - 1, ..read }).is_some() {
            return false;
        }
        colors[usize::from(window) - 1] = opaque as u32;
    }
    // Compose a private strip using actual app pixels arranged to exercise
    // both front-window precedence and a transparent pixel over the rear.
    // Sample each app in the foreground on a private copy. On compact
    // displays the opaque front window can cover the rear canary row.
    // This changes neither presented state nor the overlap check below.
    for (slot, x, y) in [(0, 15, files_badge_y), (1, 20, 175)] {
        let mut foreground = manager.clone();
        if foreground.control(&[b'P', slot as u8 + 1]).is_none() { return false; }
        let Some((left, top)) = foreground.client_origin(slot) else { return false; };
        const PROBE_PIXELS: usize = compositor_pixels::ROW_PIXELS * 2 + 1;
        let mut row = [0; PROBE_PIXELS];
        let mut scratch = [0; PROBE_PIXELS];
        if compose_desktop_row(&foreground, (left + x, top + y), &mut row, &mut scratch).is_none() ||
           row.iter().any(|&pixel| pixel != colors[slot]) { return false; }
    }
    let terminal_front = manager.front() == 2;
    let front = usize::from(terminal_front);
    let rear = 1 - front;
    let mut layers = [[None, Some(colors[0]), None], [None, Some(colors[1]), None]];
    layers[rear][0] = Some(colors[rear]);
    let [files, terminal] = &layers;
    let mut strip = [0; 3];
    compose_client_row(terminal_front, [
        ClientSpan { x: 0, pixels: files },
        ClientSpan { x: 0, pixels: terminal },
    ], &mut strip);
    colors[0] != colors[1] && strip == [colors[rear], colors[front], 0]
}
#[cfg(feature="desktop-compositor")]
static mut DESKTOP_FRAME_ROW:[u32;1600]=[0;1600];
#[cfg(feature="desktop-compositor")]
fn frame_packet(width:u16,height:u16,token:u64,epoch:u64,sequence:u64)->[u8;128]{
    let mut wire=[0u8;128];wire[..4].copy_from_slice(b"IFR1");
    wire[4..6].copy_from_slice(&width.to_le_bytes());wire[6..8].copy_from_slice(&height.to_le_bytes());
    wire[12..16].copy_from_slice(&1u32.to_le_bytes());
    wire[16..24].copy_from_slice(&token.to_le_bytes());wire[24..32].copy_from_slice(&epoch.to_le_bytes());
    wire[48..56].copy_from_slice(&sequence.to_le_bytes());wire
}
#[cfg(feature="desktop-compositor")]
fn frame_info()->Option<[u8;64]>{
    let mut info=[0u8;64];
    (call(37,8,info.as_mut_ptr() as u64)==0).then_some(info)
}
/// Production row uploader. Its stable symbol also permits an external
/// debugger to interrupt a real in-progress frame without a guest fault API.
#[cfg(feature="desktop-compositor")]
#[no_mangle]
#[inline(never)]
pub extern "C" fn indianos_desktop_frame_row(packet:*mut u8)->u64{
    call(37,5,packet as u64)
}
#[cfg(feature="desktop-compositor")]
fn frame_clock()->Option<u64>{
    let info=frame_info()?;Some(u64::from_le_bytes(info[56..64].try_into().ok()?))
}
#[cfg(feature="desktop-compositor")]
fn frame_metrics(cycles:u64,calls:u64,pixels:u64){
    let mut message=*b"desktop PID4 frame metrics cycles=0x0000000000000000 calls=0x0000000000000000 pixels=0x0000000000000000";
    for (offset,value) in [(36,cycles),(61,calls),(87,pixels)]{
        for i in 0..16{message[offset+i]=b"0123456789abcdef"[((value>>((15-i)*4))&15) as usize];}
    }
    write(&message);
}
#[cfg(feature="desktop-compositor")]
fn present_desktop_frame(manager:&desktop_window::Manager,epoch:u64,sequence:u64,masks:[u32;3])->bool{
    use compositor_pixels::{Request,HEADER_BYTES,OPAQUE};
    // Include cold Slint cache preparation in this frame's existing timing.
    let Some(started)=frame_clock()else{return false;};
    #[cfg(feature="slint-about")]
    let settings_events = slint_about::prepare(manager.slint_settings_card());
    let (width,height)=manager.dimensions();
    let mut calls=1u64;
    for _ in 0..3{
       let mut snapshots=[None;2];
        for (slot,snapshot) in snapshots.iter_mut().enumerate(){
            let q=Request{window:slot as u16+1,x:0,y:0,count:0,generation:0};
            calls+=1;let Some(reply)=compositor_read(q)else{return false;};
            *snapshot=Some((q,reply,u64::from_le_bytes(reply[..8].try_into().unwrap()),
                (u16::from_le_bytes(reply[8..10].try_into().unwrap()),u16::from_le_bytes(reply[10..12].try_into().unwrap()))));
        }
        let mut begin=frame_packet(width,height,0,epoch,sequence);
        begin[64..].copy_from_slice(&manager.wire());calls+=1;
        if call(37,4,begin.as_mut_ptr() as u64)!=0{continue;}
        let token=u64::from_le_bytes(begin[16..24].try_into().unwrap());
        if token==0{return false;}
        let mut succeeded=true;
        for y in 0..height{
            let row=unsafe{&mut *core::ptr::addr_of_mut!(DESKTOP_FRAME_ROW)};
            let row=&mut row[..usize::from(width)];
            let rendered=manager.render_row(y,row,masks,|slot,screen,out|{
                let (query,info,generation,dimensions)=snapshots[slot]?;
                let Some(span)=manager.client_read_span(slot,screen,out.len() as u16,dimensions)else{return Some(());};
                let mut done=0u16;
                while done<span.count{
                    let count=(span.count-done).min(compositor_pixels::BULK_PIXELS as u16);
                    let mut wire=[0u8;compositor_pixels::BULK_REPLY_BYTES];
                    let request=Request{x:span.x+done,y:span.y,count,generation,..query};
                    wire[..24].copy_from_slice(&request.wire()[..24]);calls+=1;
                    if call(37,3,wire.as_mut_ptr() as u64)!=0||wire[..HEADER_BYTES]!=info[..HEADER_BYTES]{return None;}
                    for (i,bytes) in wire[HEADER_BYTES..].chunks_exact(8).take(usize::from(count)).enumerate(){
                        let pixel=u64::from_le_bytes(bytes.try_into().ok()?);
                        match pixel{
                            0=>{},value if value>>32==OPAQUE>>32=>out[usize::from(span.destination+done)+i]=value as u32,
                            _=>return None,
                        }
                    }
                    done+=count;
                }
                Some(())
            });
            if rendered.is_none(){succeeded=false;break;}
            let mut packet=frame_packet(width,height,token,epoch,sequence);
            packet[8..10].copy_from_slice(&y.to_le_bytes());packet[10..12].copy_from_slice(&width.to_le_bytes());
            packet[32..40].copy_from_slice(&(row.as_ptr() as u64).to_le_bytes());
            packet[40..48].copy_from_slice(&(u64::from(width)*4).to_le_bytes());calls+=1;
            if indianos_desktop_frame_row(packet.as_mut_ptr())!=0{succeeded=false;break;}
        }
        let mut packet=frame_packet(width,height,token,epoch,sequence);
        let committed=if succeeded{calls+=1;call(37,6,packet.as_mut_ptr() as u64)}else{u64::MAX};
        if committed==0{
            calls+=1;let Some(finished)=frame_clock()else{return false;};
            frame_metrics(finished.wrapping_sub(started),calls,u64::from(width)*u64::from(height));
            #[cfg(feature="slint-about")]
            if let Some((used,reclaimed,ordinary,pressure))=slint_about::take_pressure(){
                let mut line=*b"desktop PID4 allocator pressure used=0x0000 reclaimed=0x0000 ordinary=0x0000 pressure=0x0000";
                for (offset,value) in [(39,used),(56,reclaimed),(72,ordinary),(88,pressure)]{
                    for i in 0..4{line[offset+i]=b"0123456789abcdef"[(value>>(12-i*4))&15];}
                }
                write(&line);
            }
            #[cfg(feature="slint-about")]
            for (card, state, used) in settings_events.into_iter().flatten() {
                use slint_about::{Card,State};
                let (mut line, offset) = match card {
                    Card::About=>(*b"desktop PID4 Slint About              heap=0x0000 peak=0x0000",25),
                    Card::Shortcuts=>(*b"desktop PID4 Slint Shortcuts          heap=0x0000 peak=0x0000",29),
                    Card::Display=>(*b"desktop PID4 Slint Display            heap=0x0000 peak=0x0000",27),
                };
                let state: &[u8] = match state {
                    State::Open=>b"open",State::Closed=>b"closed",State::Fallback=>b"fallback",
                };
                line[offset..offset+state.len()].copy_from_slice(state);
                let end=line.len();
                let peak=slint_about::peak();
                for i in 0..4 {
                    line[end-16+i] = b"0123456789abcdef"[(used >> (12-i*4)) & 15];
                    line[end-4+i] = b"0123456789abcdef"[(peak >> (12-i*4)) & 15];
                }
                write(&line);
            }
            write(b"desktop PID4 full frame published");return true;
        }
        calls+=1;let _=call(37,7,packet.as_mut_ptr() as u64);
    }
    false
}

#[cfg(feature="desktop-compositor")]
fn desktop_compositor()->!{
    #[cfg(feature="test-slint-panel-timers")]
    {
        if call(43,0,0)!=u64::MAX{exit(247);}
        write(b"desktop compositor denied Slint clock capability");
    }
    if call(4,0,0)!=4||call(6,0,1)!=u64::MAX||call(22,0,0)!=u64::MAX||
       call(23,1,0)!=u64::MAX||call(24,1,0)!=u64::MAX||
       call(38,0,0)!=u64::MAX||call(38,1,0)!=u64::MAX{exit(247);}
    let mut denied=[0u8;64];denied[..14].copy_from_slice(b"/shared/readme");
    let mut byte=0u8;
    if call(6,core::ptr::addr_of_mut!(byte) as u64,1)!=u64::MAX||
       call(32,4,denied.as_ptr() as u64)!=u64::MAX||call(33,1,denied.as_ptr() as u64)!=u64::MAX{exit(247);}
    write(b"desktop compositor denied input and filesystem authority");
    let mut app_request=pixel_protocol::Request::new(pixel_protocol::BEGIN,1);
    app_request.width=1;app_request.height=1;
    if app_pixel_call(app_request)!=u64::MAX{exit(247);}
    write(b"desktop compositor denied app pixel authority");
    let Some(info)=frame_info()else{exit(248);};
    let epoch=u64::from_le_bytes(info[24..32].try_into().unwrap());
    let sequence=u64::from_le_bytes(info[32..40].try_into().unwrap());
    let old_token=u64::from_le_bytes(info[40..48].try_into().unwrap());
    let old_epoch=u64::from_le_bytes(info[48..56].try_into().unwrap());
    let masks=[8,12,16].map(|at|u32::from_le_bytes(info[at..at+4].try_into().unwrap()));
    let mut state=[0u8;64];
    if epoch==0||call(37,0,state.as_mut_ptr() as u64)!=0{exit(248);}
    let Some(mut manager)=desktop_window::Manager::new(&state)else{exit(249);};
    if info[..4]!=state[8..12]{exit(249);}
    write(b"desktop compositor PID4 ready");
    let mut snapshots_verified=false;let mut ready=false;
    if old_epoch!=0{
        if info[20]&1!=0{manager.quarantine_pointer();}
        let (width,height)=manager.dimensions();
        let mut stale=frame_packet(width,height,old_token,old_epoch,sequence);
        if old_token==0||call(37,6,stale.as_mut_ptr() as u64)!=u64::MAX||
           call(37,7,stale.as_mut_ptr() as u64)!=u64::MAX{exit(251);}
        // The interrupted request may have been the next uncommitted
        // sequence. Replay its real token/epoch with that sequence too.
        let Some(pending_sequence)=sequence.checked_add(1)else{exit(251);};
        stale[48..56].copy_from_slice(&pending_sequence.to_le_bytes());
        if call(37,7,stale.as_mut_ptr() as u64)!=u64::MAX{exit(251);}
        // A genuinely current token with an old epoch must fail, while the
        // same abort with the current epoch succeeds. This distinguishes
        // generation rejection from an intrinsically invalid request.
        let mut fresh=frame_packet(width,height,0,epoch,sequence);
        fresh[64..].copy_from_slice(&manager.wire());
        if call(37,4,fresh.as_mut_ptr() as u64)!=0{exit(251);}
        let fresh_token=u64::from_le_bytes(fresh[16..24].try_into().unwrap());
        let mut wrong=frame_packet(width,height,fresh_token,old_epoch,sequence);
        if call(37,7,wrong.as_mut_ptr() as u64)!=u64::MAX{exit(251);}
        wrong[24..32].copy_from_slice(&epoch.to_le_bytes());
        if call(37,7,wrong.as_mut_ptr() as u64)!=0{exit(251);}
        write(b"desktop PID4 stale frame authority denied");
        if !verify_client_snapshots(&manager){exit(251);}
        snapshots_verified=true;
        write(b"desktop PID4 composed a private row from committed client snapshots");
        if !present_desktop_frame(&manager,epoch,sequence,masks)||call(38,2,epoch)!=0{exit(251);}
        ready=true;
        let mut hello=[0u8;20];hello[..10].copy_from_slice(b"COMPOSITOR");
        hello[10..18].copy_from_slice(&sequence.to_le_bytes());hello[18]=manager.front();
        hello[19]=manager.launcher_mode();suite_send(1,&hello);
    }else{suite_send(1,b"COMPOSITOR");}
    let mut order=desktop_window::FrameOrder::new(sequence);
    loop{
        let mut request=[0u8;72];let len=desktop_receive(1,&mut request);let message=&request[8..8+len];
        if message==b"EXIT"{
            #[cfg(feature="test-desktop-shutdown-stall")]
            {write(b"desktop shutdown fixture withholding STOPPED");loop{yield_now();}}
            #[cfg(not(feature="test-desktop-shutdown-stall"))]
            {suite_send(1,b"STOPPED");yield_now();write(b"desktop compositor PID4 stopped");exit(0);}
        }
        if !(11..=15).contains(&len)||message[0]!=b'S'{exit(250);}
        let next=u64::from_le_bytes(message[1..9].try_into().unwrap());
        let Some(delivery)=order.classify(next)else{exit(250);};
        if delivery==desktop_window::Delivery::Next{
            let mut desired=manager.clone();if desired.control(&message[9..]).is_none(){exit(250);}
            if !snapshots_verified{
                if !verify_client_snapshots(&desired){exit(251);}
                snapshots_verified=true;write(b"desktop PID4 composed a private row from committed client snapshots");
            }
            if !present_desktop_frame(&desired,epoch,next,masks){exit(251);}
            if !order.publish(next){exit(251);}
            manager=desired;
            if !ready{if call(38,2,epoch)!=0{exit(251);}ready=true;}
        }
        let mut ack=[0u8;if cfg!(feature="test-slint-panel-input"){15}else{11}];ack[0]=b'A';ack[1..9].copy_from_slice(&next.to_le_bytes());ack[9]=manager.front();
        ack[10]=manager.acknowledgement_mode();
        #[cfg(feature="test-slint-panel-input")]
        {
            ack[11..15].fill(255);
            if ack[9]==1&&ack[10]==0{
                if let Some((x,y))=manager.client_origin(0){
                    ack[11..13].copy_from_slice(&x.to_le_bytes());
                    ack[13..15].copy_from_slice(&y.to_le_bytes());
                }
            }
        }
        suite_send(1,&ack);
    }
}

#[cfg(feature="desktop-init")]
fn desktop_open_notes(prior_mode:u8,request:&[u8],terminal_edit:&mut bool){
    if !desktop_launch::notes_activation(prior_mode,request){exit(246);}
    if *terminal_edit{
        write(b"desktop Notes launcher kept active Terminal work");
        return;
    }
    // This opens the form using the existing begin exchange. The launcher
    // gesture is not delivered as an editor Enter or a filesystem command.
    *terminal_edit=terminal_exchange(b'n',true);
    if !*terminal_edit||desktop_present(2)!=0{exit(216);}
    write(b"desktop Notes opened from launcher");
}


#[cfg(feature="desktop-init")]
fn desktop_notes_menu_pointer(kind:u8,value:u8)->bool{
    // A distinct non-keyboard message cannot enter terminal_exchange,
    // which is the only broker path allowed to process storage requests.
    let may_close=(kind==b'P'&&value==b'C')||
        (kind==b'T'&&desktop_launch::notes_text_cell_may_close(value));
    suite_send(3,&[kind,value]);
    let mut reply=[0u8;72];let n=terminal_receive(3,&mut reply);
    match &reply[8..8+n]{
        b"A"=>{if desktop_present(2)!=0{exit(216);}write(b"desktop Notes menu pointer acknowledged");false},
        b"C" if may_close=>true,
        b"I"=>false,
        _=>exit(216),
    }
}
#[cfg(feature="desktop-init")]
fn desktop_files_notes(key:u8,busy:bool)->bool{
    // Query only PID2's validated foreground selection. The byte carries
    // no content and neither service receives a storage-eligible Enter.
    suite_send(2,&[b'V',key,u8::from(busy)]);
    let mut reply=[0u8;72];let n=terminal_receive(2,&mut reply);
    let body=&reply[8..8+n];
    if matches!(body,b"VIEWOPEN"|b"VIEWTOOL"){
        if desktop_present(1)!=0{exit(216);}
        write(if body==b"VIEWTOOL"{b"desktop Files Reader tool acknowledged"}else{b"desktop Files Notes action kept Files open"});
        return false;
    }
    let Some(raw)=body.strip_prefix(b"FNOTE")else{exit(216);};
    if busy||raw.len()>13||terminal_fs::Name::parse(raw).is_none(){exit(216);}
    if !terminal_exchange_with_start(b'n',true,Some(body))||desktop_present(2)!=0{exit(216);}
    write(b"desktop Files selected name presented for Notes confirmation");
    true
}

// R031.1: automatic boot-to-desktop QEMU session, real ring-3 PID1
// system-service policy. PID2 Files and PID3 Terminal are independent ELF
// images, never framebuffer-mapped; all chrome changes are capability checked.
#[cfg(any(feature="r031-shell",feature="r031-supervisor-shell",any(feature="r031-files-shell",feature="desktop-init")))]
fn r031_shell()->!{
    if call(4,0,0)!=1 ||call(22,0,0)!=(if cfg!(feature="desktop-init"){u64::MAX}else{0})||
       call(25,0,1)!=u64::MAX ||call(24,0,0)!=u64::MAX{exit(171);}
    #[cfg(feature="r031-supervisor-shell")]
    if call(26,0,0)!=0{exit(193);}
    #[cfg(feature="r031-files-shell")]
    shell_prepare_shared_data();
    #[cfg(feature="r031-files-shell")]
    {
        local_bind(1,5501);
        if local_udp(1,2,5501,0,0,0)!=u64::MAX{exit(231);}
        write(b"R114 PID1 ring3 forged UDP owner denied");
    }
    #[cfg(feature="desktop-init")]
    {
        let mut state=[0u8;64];
        if call(37,0,state.as_mut_ptr() as u64)!=u64::MAX||
           call(37,1,state.as_ptr() as u64)!=u64::MAX||!compositor_read_denied(){exit(252);}
        write(b"desktop PID1 denied compositor window authority");
        let mut app_request=pixel_protocol::Request::new(pixel_protocol::BEGIN,1);
        app_request.width=1;app_request.height=1;
        if app_pixel_call(app_request)!=u64::MAX{exit(252);}
        write(b"desktop broker denied app pixel authority");
        if call(38,1,0)!=u64::MAX||call(38,0,1)!=u64::MAX||
           call(38,2,0)!=u64::MAX{exit(254);}
        write(b"desktop PID1 denied premature and malformed lifecycle requests");
    }
    #[cfg(all(feature="desktop-init",feature="test-g6-two-writers"))]
    let writer_fixture=desktop_lock_probe::prepare_independent_writers();
    write(b"R031.1 init launching GUI services without test-driver keystrokes");
    yield_now();
    #[cfg(not(feature="desktop-init"))]
    suite_receive(2,b"FILES");
    #[cfg(feature="r031-files-shell")]
    {
        let mut received=[0u8;64];
        let n=local_udp(3,1,5501,0,received.as_mut_ptr() as u64,64);
        if n!=4||&received[..4]!=b"PING"{exit(232);}
        // R117 actual ring-3 two-process denial. PID1 cannot close PID2's
        // bound port by claiming PID2's identity, nor by substituting a
        // foreign source port while claiming itself. PONG must still arrive.
        if local_udp(4,2,5502,0,0,0)!=u64::MAX{exit(239);}
        if local_udp(4,1,5502,0,0,0)!=u64::MAX{exit(240);}
        write(b"R117 QEMU PID1 foreign PID2 UDP close attempts denied");
        local_send(1,5501,5502,b"PONG");
        write(b"R114 PID1 received PID2 UDP PING and replied");
        // Cooperative scheduler: give the peer a real dispatch opportunity
        // before init enters its continuous physical-input desktop loop.
        yield_now();
    }
    #[cfg(feature="r031-supervisor-shell")]
    {
        if call(26,0,0)!=4{exit(194);}
        write(b"R031.2 PID1 supervisor detected restarted Terminal PID4");
        yield_now();
        suite_receive(4,b"TERMINAL");
    }
    #[cfg(not(any(feature="r031-supervisor-shell",feature="desktop-init")))]
    suite_receive(3,b"TERMINAL");
    let expected_commands=if cfg!(any(feature="r031-files-shell",feature="desktop-init")){5|(2<<8)}
                          else{2|(2<<8)};
    #[cfg(not(feature="desktop-init"))]
    if call(22,0,0)!=expected_commands{exit(172);}
    #[cfg(feature="desktop-init")]
    desktop_startup_handshakes();
    if desktop_present(1)!=0{exit(172);}
    #[cfg(feature="desktop-init")]
    {
        if call(38,0,0)!=0||call(38,0,0)!=u64::MAX{exit(254);}
        write(b"normal desktop READY: PID1 broker PID2 Files PID3 Terminal PID4 compositor");
    }
    #[cfg(feature="r031-supervisor-shell")]
    write(b"R031.2 RESTORED DESKTOP READY: PID1 PID2 Files PID4 Terminal");
    #[cfg(not(feature="r031-supervisor-shell"))]
    write(b"R031.1 AUTOMATIC DESKTOP READY: PID1 shell PID2 Files PID3 Terminal");
    let mut front=1u32;
    let mut launcher=false;
    #[cfg(feature="desktop-init")]
    let mut launcher_mode=0u8;
    #[cfg(feature="desktop-init")]
    let mut files_browser_open=false;
    #[cfg(feature="desktop-init")]
    let mut notes_return_to_files=false;
    #[cfg(feature="desktop-init")]
    let mut session_input_guard=false;
    #[cfg(feature="desktop-init")]
    let mut switcher_open=false;
    #[cfg(all(feature="desktop-init",feature="test-slint-panel-input"))]
    let mut slint_pointer=slint_input::Pointer::default();
    #[cfg(all(feature="desktop-init",feature="test-slint-panel-timers"))]
    let mut slint_pending=slint_clock::Pending::default();

    let mut saw_pointer=false;
    let mut count=0u32;
    #[cfg(any(feature="r031-files-shell",feature="desktop-init"))]
    let mut terminal_edit=false;
    let mut iterations=0u32;
    loop{
        if !cfg!(feature="desktop-init") && iterations==300_000_000{exit(186);}
        iterations=iterations.saturating_add(1);
        #[cfg(all(feature="desktop-init",feature="test-slint-panel-timers"))]
        if slint_pending.is_armed(){
            let now=call(slint_clock::SYSCALL_TICKS,0,0);
            if slint_pending.take_due((now!=u64::MAX).then_some(now)){
                desktop_slint_timer(&mut slint_pending,b"W",front);
            }
        }

        let pointer=call(25,0,0);
        if pointer==u64::MAX{exit(173);}
        #[cfg(feature="desktop-init")]
        if pointer&(1u64<<33)!=0{
            let previous=front;
            // Track the compositor's committed state, including mouse-driven
            // launcher dismissal. A local keyboard-only toggle goes stale.
            let prior_mode=launcher_mode;
            let request=[b'M',pointer as u8,(pointer>>8) as u8,
                (pointer>>16) as u8,(pointer>>24) as u8,(pointer>>32) as u8];
            (front,launcher_mode)=desktop_control(&request);
            if launcher_mode==desktop_launch::OPEN_NOTES{
                launcher_mode=0;
                desktop_open_notes(prior_mode,&request,&mut terminal_edit);
            }else if let Some((kind,value))=desktop_launch::notes_menu_action(launcher_mode).map(|key|(b'P',key))
                .or_else(||desktop_launch::notes_text_cell_result(launcher_mode).map(|cell|(b'T',cell))){
                launcher_mode=0;
                if prior_mode==0&&previous==2&&front==2&&terminal_edit&&desktop_notes_menu_pointer(kind,value){
                    terminal_edit=false;
                    if notes_return_to_files{
                        notes_return_to_files=false;front=1;
                        write(b"desktop Notes returned to Files");
                    }
                    if desktop_present(front)!=0{exit(216);}
                    write(b"desktop Notes menu pointer closed");
                }
            }else if launcher_mode==desktop_launch::FILES_FILTER_PRESS{
                launcher_mode=0;
                if prior_mode==0&&previous==1&&front==1&&files_browser_open&&!cfg!(feature="test-slint-panel-input"){
                    files_browser_open=desktop_files_pane(b"FILTER",front);
                    write(b"desktop Files filter action acknowledged");
                }
            }else if launcher_mode==desktop_launch::FILES_READER_PRESS{
                launcher_mode=0;
                if prior_mode==0&&previous==1&&front==1&&files_browser_open&&!cfg!(feature="test-slint-panel-input"){
                    files_browser_open=desktop_files_pane(b"READER",front);
                    write(b"desktop Files Reader action acknowledged");
                }
            }else if let Some(row)=desktop_launch::files_row_result(launcher_mode){
                launcher_mode=0;
                if prior_mode==0&&previous==1&&front==1&&files_browser_open&&!cfg!(feature="test-slint-panel-input"){
                    files_browser_open=desktop_files_pane(&[b'J',row],front);
                    write(b"desktop Files pointer selection acknowledged");
                }
            }else if launcher_mode==desktop_launch::FILES_BROWSE_PRESS{
                launcher_mode=0;
                if prior_mode==0&&previous==1&&front==1&&!cfg!(feature="test-slint-panel-input"){
                    desktop_files_browser_action(b"BROWSE",front,&mut files_browser_open);
                }
            }else if matches!(launcher_mode,desktop_launch::FILES_NOTES_PRESS|desktop_launch::FILES_FIRST_PRESS){
                let key=if launcher_mode==desktop_launch::FILES_FIRST_PRESS{0xfe}else{0xff};
                launcher_mode=0;
                if prior_mode==0&&previous==1&&files_browser_open&&desktop_files_notes(key,terminal_edit){
                    terminal_edit=true;
                    notes_return_to_files=true;
                    front=2;
                }
            }
            launcher=launcher_mode!=0;
            if (5..=11).contains(&launcher_mode){session_input_guard=true;}
            #[cfg(feature="test-slint-panel-input")]
            let switcher_had_pointer=switcher_open;
            if switcher_open&&launcher_mode!=4{
                switcher_open=false;
                write(b"desktop Window Switcher pointer closed");
            }
            #[cfg(feature="test-slint-panel-input")]
            {
                let origin=if previous==1&&front==1&&!launcher&&!switcher_had_pointer{unsafe{SLINT_ORIGIN}}else{None};
                let position=(pointer as u16,(pointer>>16) as u16);
                let down=(pointer>>32)&1!=0;
                if let Some(event)=slint_pointer.update(position,down,origin){desktop_slint_input(event);}
            }
            desktop_pointer_ack(pointer);
            if front!=previous{
                write(if front==1{b"desktop physical focus: Files"}
                      else{b"desktop physical focus: Terminal"});
            }
            if !saw_pointer{write(b"R031.1 physical PS2 mouse event reached desktop service");saw_pointer=true;}
        }
        #[cfg(not(feature="desktop-init"))]
        if pointer&0x100!=0{
            let focused=(pointer&0xff) as u32;
            if focused==1||focused==2{
                front=focused;
                if desktop_present(front)!=0{exit(174);}
            }
            if !saw_pointer{
                write(b"R031.1 physical PS2 mouse event reached desktop service");
                saw_pointer=true;
            }
        }
        let mut byte=[0u8;1];
        match call(6,byte.as_mut_ptr() as u64,1){
            0=>{core::hint::spin_loop();continue;}
            1=>{},
            _=>exit(175),
        }
        #[cfg(feature="desktop-init")]
        if byte[0]==0{
            if switcher_open{
                (front,launcher_mode)=desktop_control(b"W\0");
                launcher=launcher_mode!=0;
                switcher_open=false;
                write(b"desktop Window Switcher canceled on input loss");
            }
            #[cfg(feature="test-slint-panel-input")]
            slint_pointer.cancel();
            if launcher_mode==2{
                (front,launcher_mode)=desktop_control(&[b'Q',0]);
                launcher=launcher_mode!=0;
            }
            if launcher_mode==desktop_launch::UTILITY_INPUT{
                (front,launcher_mode)=desktop_control(&[b'U',0]);
                launcher=launcher_mode!=0;
                write(b"desktop Utility canceled input");
            }

            if (5..=11).contains(&launcher_mode){
                (front,launcher_mode)=desktop_control(b"Ka");
                launcher=launcher_mode!=0;
                write(b"desktop Session canceled on input loss");
            }
            // Integrity loss invalidates a suspended editor too, without
            // granting it focus or forwarding any remaining key suffix.
            notes_return_to_files=false;
            if files_browser_open{
                files_browser_open=desktop_files_browser(0,front);
            }
            if terminal_edit{
                terminal_edit=terminal_exchange(0,false);
                if desktop_present(front)!=0{exit(216);}
            }
            write(b"desktop input loss invalidated pending Terminal command");
            continue;
        }
        #[cfg(feature="desktop-init")]
        {
            let open=!launcher&&byte[0]==b'\t'&&!files_browser_open&&!(front==2&&terminal_edit);
            if switcher_open||open{
                #[cfg(feature="test-slint-panel-input")]
                slint_pointer.cancel();
                let key=if open{Some(b'O')}else{match byte[0]{
                    b'\t'|b'\n'|b'1'|b'2'|b'a'|0x0e|0x10=>Some(byte[0]),_=>None,
                }};
                if let Some(key)=key{
                    (front,launcher_mode)=desktop_control(&[b'W',key]);
                    launcher=launcher_mode!=0;
                    switcher_open=launcher_mode==4;
                    write(match (key,switcher_open){
                        (b'O',true)=>b"desktop Window Switcher opened".as_slice(),
                        (b'\n',false)=>b"desktop Window Switcher activated",
                        (b'a',false)=>b"desktop Window Switcher canceled",
                        (_,true)=>b"desktop Window Switcher selection changed",
                        _=>b"desktop Window Switcher dismissed",
                    });
                }
                // The modal does not pass keystrokes to Terminal, Files,
                // global power shortcuts or an underlying desktop control.
                continue;
            }
        }
        #[cfg(feature="desktop-init")]
        let mut session_power_confirmed=false;
        #[cfg(not(feature="desktop-init"))]
        let session_power_confirmed=false;
        #[cfg(feature="desktop-init")]
        if launcher_mode==1&&byte[0]==b'j'{
            (front,launcher_mode)=desktop_control(b"Vj");
            launcher=launcher_mode!=0;
            session_input_guard=true;
            write(b"desktop Session controls opened");
            continue;
        }
        #[cfg(feature="desktop-init")]
        if (5..=11).contains(&launcher_mode){
            // The modal owns every queued printable byte while it is open.
            // In particular the legacy q/R/S and Terminal shortcuts are not forwarded.
            let input=byte[0];
            let before=launcher_mode;
            let key=match input{b'a'|b'\t'|b'\n'|0x0e|0x10|8|127|b'y'|b'p'=>Some(input),_=>None};
            if let Some(key)=key{
                let namespace=if matches!(key,b'y'|b'p'|8|127){b'V'}else{b'K'};
                (front,launcher_mode)=desktop_control(&[namespace,key]);
                launcher=launcher_mode!=0;
            }
            if input==b'p'&&(9..=11).contains(&before)&&launcher_mode==before+3{
                // PID1 alone can invoke the existing power selector. An authenticated
                // response for this exact physical P must agree with the armed action.
                // Compositor recovery discards both the staged consent and this event.
                (front,launcher_mode)=desktop_control(b"Ka");
                if launcher_mode!=0{
                    launcher=true;
                    write(b"desktop Session approval canceled");
                    continue;
                }
                launcher=false;
                byte[0]=match before{9=>b'q',10=>b'R',_=>b'S'};
                session_power_confirmed=true;
                write(b"desktop Session action explicitly approved");
            }else{
                write(b"desktop Session controls input acknowledged");
                continue;
            }
        }
        #[cfg(feature="desktop-init")]
        if launcher&&matches!(byte[0],b'\t'|b'\n'|0x0e|0x10){
            let prior_mode=launcher_mode;
            let request=[b'K',byte[0]];
            (front,launcher_mode)=desktop_control(&request);
            if launcher_mode==desktop_launch::OPEN_NOTES{
                launcher_mode=0;
                desktop_open_notes(prior_mode,&request,&mut terminal_edit);
            }
            launcher=launcher_mode!=0;
            write(if byte[0]==b'\n'{b"desktop Apps keyboard selection acknowledged"}
                  else{b"desktop Apps keyboard focus advanced"});
            continue;
        }
        #[cfg(feature="desktop-init")]
        if launcher_mode==1&&byte[0]==b'g'{
            (front,launcher_mode)=desktop_control(b"Kg");
            launcher=launcher_mode!=0;
            write(b"desktop Settings opened");
            continue;
        }
        #[cfg(feature="desktop-init")]
        if launcher_mode==desktop_launch::UTILITY_INPUT{
            // The utility owns physical printable input. History reviews
            // ignore it; no number/operator may become a focus or app key.
            if byte[0]==b'a'{
                (front,launcher_mode)=desktop_control(b"Ka");
                launcher=launcher_mode!=0;
                write(b"desktop Settings closed");
            }else if desktop_launch::utility_input(byte[0]){
                (front,launcher_mode)=desktop_control(&[b'U',byte[0]]);
                launcher=launcher_mode!=0;
                write(b"desktop Utility key acknowledged");
            }
            continue;
        }
        #[cfg(feature="desktop-init")]
        if launcher_mode==4{
            // Modal Settings must not send typing to an editor or to power actions.
            if byte[0]==b'a'{
                (front,launcher_mode)=desktop_control(b"Ka");
                launcher=launcher_mode!=0;
                write(b"desktop Settings closed");
            }
            continue;
        }
        #[cfg(feature="desktop-init")]
        if launcher_mode==1&&byte[0]==b's'{
            (front,launcher_mode)=desktop_control(b"Ks");
            launcher=launcher_mode!=0;
            write(b"desktop Apps search opened");
            continue;
        }
        #[cfg(feature="desktop-init")]
        if launcher_mode==2{
            // A modal search owns its physical input. In particular Q, R, S
            // and printable text never reach power shortcuts or Terminal.
            if byte[0].is_ascii_alphanumeric()||matches!(byte[0],b' '|b'['|b']'|b'{'|b'}'|8|127){
                (front,launcher_mode)=desktop_control(&[b'Q',byte[0]]);
                launcher=launcher_mode!=0;
                write(b"desktop Apps search query acknowledged");
            }
            continue;
        }
        #[cfg(feature="desktop-init")]
        if session_input_guard&&!session_power_confirmed{
            // A held power shortcut from the closed panel cannot escape to
            // the legacy UI. A subsequent ordinary key restores that path.
            if matches!(byte[0],b'q'|b'R'|b'S'){
                write(b"desktop Session trailing power key ignored");
                continue;
            }
            if byte[0]!=b'a'{session_input_guard=false;}
        }
        #[cfg(all(feature="desktop-init",feature="test-slint-panel-input"))]
        {
            #[cfg(feature="test-slint-panel-timers")]
            if !session_power_confirmed&&!launcher&&front==1&&byte[0]==b'x'{
                // Lab-only command; it can never arm a timer, enter Terminal,
                // or operate the ordinary desktop. Ignore while a timer runs.
                slint_pointer.cancel();
                if !slint_pending.is_armed(){desktop_slint_rejected_update();}
                continue;
            }
            #[cfg(feature="test-slint-panel-timers")]
            if !session_power_confirmed&&!launcher&&front==1&&byte[0]==b't'{
                desktop_slint_timer(&mut slint_pending,b"T",front);
                continue;
            }
            if !session_power_confirmed&&!launcher&&front==1&&byte[0]==b'\n'{
                desktop_slint_input(slint_input::Event::Enter);
                continue;
            }
            // The probe occupies the Files service slot but has no VFS commands.
            if matches!(byte[0],b'f')||front==1&&matches!(byte[0],b'v'|b'l'|b'u'){continue;}
            if matches!(byte[0],b'a'|b'1'|b'2'|b'h'|b'm'|b'r'){slint_pointer.cancel();}
        }
        #[cfg(feature="desktop-init")]
        if !session_power_confirmed&&!launcher&&front==1&&(files_browser_open||byte[0]==b'v'){
            // The Files pane receives only input from the foreground native shell.
            // Filter keystrokes never reach shutdown, Terminal, or lease shortcuts.
            let key=byte[0];
            if !key.is_ascii_alphanumeric()&&!matches!(key,b'\t'|b'\n'|8|127|0x0e|0x10|b'.'|b'_'|b'-'){
                continue;
            }
            if files_browser_open && key==b'd'{
                if desktop_files_notes(b'd',terminal_edit){
                    terminal_edit=true;
                    notes_return_to_files=true;
                    front=2;
                }
                write(b"desktop Files browser action acknowledged");
                continue;
            }
            desktop_files_browser_action(&[b'V',key],front,&mut files_browser_open);
            continue;
        }
        #[cfg(feature="desktop-init")]
        if terminal_edit&&front!=2{
            write(b"desktop Terminal editor suspended outside keyboard focus");
        }
        #[cfg(any(feature="r031-files-shell",feature="desktop-init"))]
        if !session_power_confirmed&&(if cfg!(feature="desktop-init"){
            (!launcher && front==2 && !terminal_edit && byte[0]==b'n') ||
            terminal_line::accepts_input(front,terminal_edit,byte[0])
        }else{terminal_edit || (front==2&&byte[0]==b'\n')}){
            let begin=!terminal_edit;
            terminal_edit=terminal_exchange(byte[0],begin);
            #[cfg(feature="desktop-init")]
            if !terminal_edit&&notes_return_to_files{
                notes_return_to_files=false;
                front=1;
                write(b"desktop Notes returned to Files");
            }
            #[cfg(feature="desktop-init")]
            let present=front;
            #[cfg(not(feature="desktop-init"))]
            let present=2;
            if desktop_present(present)!=0{exit(216);}
            write(b"R051 Terminal physical input acknowledged");
            continue;
        }
        match byte[0]{
            #[cfg(feature="desktop-init")]
            key @ (b'l'|b'u') if front==1=>{
                suite_send(2,if key==b'l'{b"HOLD"}else{b"RELEASE"});
                let mut response=[0u8;72];let n=terminal_receive(2,&mut response);
                match &response[8..8+n]{
                    b"LOCKED" if key==b'l'=>{},
                    b"RELEASED" if key==b'u'=>{},
                    b"LEASEERR"=>write(b"desktop Files read lease request denied"),
                    _=>exit(255),
                }
                if desktop_present(1)!=0{exit(216);}
                write(b"desktop Files read lease control acknowledged");
            }
            #[cfg(feature="desktop-init")]
            b't' if launcher&&!terminal_edit=>{
                if desktop_key(b't')!=0{exit(176);}
                write(b"desktop physical appearance preview acknowledged");
            }
            b'a'=>{
                #[cfg(feature="desktop-init")]
                { (front,launcher_mode)=desktop_control(b"Ka"); launcher=launcher_mode!=0; }
                #[cfg(not(feature="desktop-init"))]
                {
                    if desktop_key(b'a')!=0{exit(176);}
                    launcher=!launcher;
                }
                write(if launcher{b"R031.1 application launcher OPEN"}
                      else{b"R031.1 application launcher CLOSED"});
            }
            b'1'=>{
                if desktop_key(b'1')!=0{exit(177);}
                front=1;
                write(b"R031.1 user switched to Files app");
            }
            b'2'=>{
                if desktop_key(b'2')!=0{exit(178);}
                front=2;
                write(b"R031.1 user switched to Terminal app");
            }
            #[cfg(all(feature="desktop-init",feature="test-g6-two-writers"))]
            b'w'=>desktop_lock_probe::verify_independent_writers(writer_fixture),
            b'h'=>{
                if desktop_key(b'h')!=0{exit(179);}
                write(b"R031.1 Files window moved");
            }
            b'm'=>{
                if desktop_key(b'm')!=0{exit(180);}
                front=1;
                write(b"R031.1 Terminal minimized");
            }
            b'r'=>{
                if desktop_key(b'r')!=0{exit(181);}
                front=2;
                write(b"R031.1 Terminal restored");
            }
            #[cfg(any(feature="r031-files-shell",feature="desktop-init"))]
            b'f'=>{
                let mut data=[0u8;256];
                data[..12].copy_from_slice(b"FILE UPDATED");
                if vfs_call(5,b"/shared/readme",b"",&mut data,12)!=0{
                    #[cfg(feature="desktop-init")]
                    {write(b"desktop Files update refused by file service");continue;}
                    #[cfg(not(feature="desktop-init"))]
                    exit(211);
                }
                suite_send(2,b"REFRESH");
                yield_now();
                suite_receive(2,b"UPDATED");
                write(b"R031.9 desktop requested Files reload from persistent volume");
                if desktop_present(1)!=0{exit(212);}
            }
            key @ (b'q'|b'R'|b'S') if key==b'q'||cfg!(feature="desktop-init")=> {
                if !cfg!(feature="desktop-init") && (!saw_pointer||count<6){exit(182);}
                #[cfg(feature="desktop-init")]
                {
                    // Only a successful kernel-owned barrier can permit
                    // clean service exits; userland cannot forge the flag.
                    let action=match key{b'R'=>1,b'S'=>2,_=>0};
                    if call(38,1,action)!=0{
                        if action==0{write(b"desktop shutdown refused: selected volume sync failed");}
                        else{write(b"desktop power request refused: unavailable or selected volume sync failed");}
                        continue;
                    }
                    write(b"desktop selected volume synchronized");
                }
                if launcher{
                    if desktop_key(b'a')!=0{exit(183);}
                    launcher=false;
                }
                if desktop_key(b'2')!=0||desktop_present(2)!=0{exit(184);}
                suite_send(2,b"EXIT");
                #[cfg(feature="r031-supervisor-shell")]
                suite_send(4,b"EXIT");
                #[cfg(not(feature="r031-supervisor-shell"))]
                suite_send(3,b"EXIT");
                #[cfg(feature="desktop-init")]
                {
                    suite_send(4,b"EXIT");
                    let mut stopped=[0u8;72];
                    let size=desktop_receive(4,&mut stopped);
                    if &stopped[8..8+size]!=b"STOPPED"{exit(243);}
                }
                write(b"R031.1 shutdown requested: notifying Files and Terminal");
                yield_now();
                write(b"R031.1 session manager exiting after app services");
                exit(0);
            }
            _=>continue,
        }
        if desktop_present(front)!=0{exit(185);}
        count=count.saturating_add(1);
    }
}
#[cfg(any(feature="r031-files",feature="r031-supervisor-files",any(feature="r031-files-app",feature="desktop-files")))]
fn r031_files()->!{
    if call(4,0,0)!=2||call(22,0,0)!=u64::MAX||
       call(24,6,0)!=u64::MAX||call(25,0,0)!=u64::MAX{exit(187);}
    #[cfg(feature="desktop-files")]
    {
        let mut state=[0u8;64];let mut byte=0u8;
        if call(37,0,state.as_mut_ptr() as u64)!=u64::MAX||
           call(37,1,state.as_ptr() as u64)!=u64::MAX||
           call(6,core::ptr::addr_of_mut!(byte) as u64,1)!=u64::MAX||
           call(38,0,0)!=u64::MAX||call(38,1,0)!=u64::MAX||
           call(38,1,1)!=u64::MAX||call(38,1,2)!=u64::MAX||!compositor_read_denied(){exit(253);}
        write(b"desktop app denied compositor and physical input authority");
    }
    let foreign=r029_command(2,1,20,80,200,32,0x00ff0000,&[]);
    if call(18,foreign.as_ptr() as u64,64)!=u64::MAX{exit(188);}
    #[cfg(feature="desktop-files")]
    {
        r029_draw(&r029_command(1,1,files_browser_view::BADGE_X,files_browser_view::OVERLAY_HEIGHT,files_browser_view::BADGE_WIDTH,files_browser_view::BADGE_HEIGHT,0x0045967c,&[]));
        r029_draw(&r029_command(1,2,18,files_browser_view::BADGE_TEXT_Y,240,14,0x00ffffff,files_browser_view::BADGE_LABEL));
    }
    #[cfg(not(feature="desktop-files"))]
    {
        r029_draw(&r029_command(1,1,15,102,264,32,0x0045967c,&[]));
        r029_draw(&r029_command(1,2,18,109,240,14,0x00ffffff,b"FILES SERVICE PID2"));
    }
    #[cfg(any(feature="r031-files-app",feature="desktop-files"))]
    {
        files_gui_initial();
        #[cfg(not(feature="desktop-files"))]
        {
        local_bind(2,5502);
        if local_udp(1,1,5502,0,0,0)!=u64::MAX{exit(233);}
        if local_udp(1,2,5501,0,0,0)!=u64::MAX{exit(234);}
        local_send(2,5502,5501,b"PING");
        write(b"R114 PID2 forged UDP owner and source port denied");
        // A live PID1 port exists here. A forged PID1 close, or an
        // authenticated PID2 request naming PID1's port, must not evict it.
        if local_udp(4,1,5501,0,0,0)!=u64::MAX{exit(241);}
        if local_udp(4,2,5501,0,0,0)!=u64::MAX{exit(242);}
        write(b"R117 QEMU PID2 foreign PID1 UDP close attempts denied");
        }
    }
    suite_send(1,b"FILES");
    write(b"R031.1 Files service registered and running");
    yield_now();
    #[cfg(feature="r031-files-app")]
    {
        let mut response=[0u8;64];
        let mut received=false;
        for _ in 0..16 {
            let n=local_udp(3,2,5502,0,response.as_mut_ptr() as u64,64);
            if n==0{yield_now();continue;}
            if n!=4||&response[..4]!=b"PONG"{exit(235);}
            received=true;break;
        }
        if !received{exit(236);}
        write(b"R114 PID2 received isolated UDP PONG from PID1");
    }
    #[cfg(all(not(feature="r031-supervisor-files"),
              not(any(feature="r031-files-app",feature="desktop-files"))))]
    suite_receive(1,b"EXIT");
    #[cfg(any(feature="r031-files-app",feature="desktop-files"))]
    {
        #[cfg(feature="desktop-files")]
        let mut browse=files_browser_runtime::Pane::new();
        loop {
            let mut response=[0u8;72];
            let n=call(35,response.as_mut_ptr() as u64,32);
            if n==0{continue;}
            if n<8 ||u32::from_le_bytes(response[..4].try_into().unwrap())!=1 {
                exit(213);
            }
            let len=u32::from_le_bytes(response[4..8].try_into().unwrap()) as usize;
            if n!=len as u64+8 {exit(214);}
            match &response[8..8+len]{
                #[cfg(all(feature="desktop-files",feature="test-g6-two-writers"))]
                b"DUAL"=>desktop_lock_probe::verify_independent_writers(false),
                b"REFRESH"=>{
                    #[cfg(feature="desktop-files")]
                    if !files_verify_read_lease(){
                        suite_send(1,b"LEASELOST");continue;
                    }
                    files_gui_refresh();
                    #[cfg(feature="desktop-files")]
                    if browse.active{
                        browse.refresh();
                        if !browse.publish(){exit(91);}
                    }
                    suite_send(1,b"UPDATED");
                }
                #[cfg(feature="desktop-files")]
                [b'V',key @ (b'd'|0xff|0xfe),busy @ (0|1)]=>{
                    let tool=*key!=b'd'&&browse.reader_left_from_pointer(*key==0xfe);
                    let selection=if tool{None}else{browse.notes_handoff(*key==b'd',*busy==1)};
                    if !browse.active||!browse.publish(){exit(91);}
                    if tool{suite_send(1,b"VIEWTOOL");}
                    else if let Some(name)=selection{
                        let raw=name.as_bytes();
                        let mut reply=[0u8;18];
                        reply[..5].copy_from_slice(b"FNOTE");
                        reply[5..5+raw.len()].copy_from_slice(raw);
                        suite_send(1,&reply[..5+raw.len()]);
                    }else{suite_send(1,b"VIEWOPEN");}
                }
                #[cfg(feature="desktop-files")]
                b"FILTER"=>{
                    browse.filter_from_pointer();
                    if !browse.publish(){exit(91);}
                    suite_send(1,if browse.active{b"VIEWOPEN"}else{b"VIEWCLOSED"});
                }
                #[cfg(feature="desktop-files")]
                b"BROWSE"=>{
                    browse.toggle_browser_from_pointer();
                    if !browse.publish(){exit(91);}
                    suite_send(1,if browse.active{b"VIEWOPEN"}else{b"VIEWCLOSED"});
                }
                #[cfg(feature="desktop-files")]
                b"READER"=>{
                    browse.reader_footer_from_pointer();
                    if !browse.publish(){exit(91);}
                    suite_send(1,if browse.active{b"VIEWOPEN"}else{b"VIEWCLOSED"});
                }
                #[cfg(feature="desktop-files")]
                [b'J',row @ 0..=2]=>{
                    browse.select_visible_row(*row);
                    if !browse.publish(){exit(91);}
                    suite_send(1,if browse.active{b"VIEWOPEN"}else{b"VIEWCLOSED"});
                }
                #[cfg(feature="desktop-files")]
                [b'V',key]=>{
                    browse.key(*key);
                    if !browse.publish(){exit(91);}
                    suite_send(1,if browse.active{b"VIEWOPEN"}else{b"VIEWCLOSED"});
                }
                #[cfg(feature="desktop-files")]
                b"HOLD"=>{
                    let acquired=files_acquire_read_lease();
                    files_read_lease_status(3);
                    suite_send(1,if acquired{b"LOCKED"}else{b"LEASEERR"});
                }
                #[cfg(feature="desktop-files")]
                b"RELEASE"=>{
                    let released=files_release_read_lease();
                    files_read_lease_status(3);
                    suite_send(1,if released{b"RELEASED"}else{b"LEASEERR"});
                }
                b"EXIT"=>{
                    #[cfg(feature="desktop-files")]
                    {let _=files_release_read_lease();}
                    break;
                },
                _=>exit(215),
            }
        }
    }
    #[cfg(feature="r031-supervisor-files")]
    {
        let mut reply=[0u8;72];let mut delivered=false;
        for _ in 0..8{
            let n=call(9,reply.as_mut_ptr() as u64,72);
            if n==0{yield_now();continue;}
            if n!=12||u32::from_le_bytes(reply[..4].try_into().unwrap())!=1||
               u32::from_le_bytes(reply[4..8].try_into().unwrap())!=4||
               &reply[8..12]!=b"EXIT"{exit(195);}
            delivered=true;break;
        }
        if !delivered{exit(196);}
    }
    if call(18,foreign.as_ptr() as u64,64)!=u64::MAX{exit(189);}
    write(b"R031.1 Files service stopped and capabilities revoked");
    exit(0);
}
#[cfg(any(feature="r031-terminal",feature="r031-supervisor-terminal",any(feature="r031-files-terminal",feature="desktop-terminal")))]
fn r031_terminal()->!{
    let pid=call(4,0,0);
    #[cfg(feature="r031-supervisor-terminal")]
    if pid!=3&&pid!=4{exit(197);}
    #[cfg(not(feature="r031-supervisor-terminal"))]
    if pid!=3{exit(197);}
    if call(22,0,0)!=u64::MAX||
       call(24,6,0)!=u64::MAX||call(25,0,0)!=u64::MAX{exit(190);}
    #[cfg(feature="desktop-terminal")]
    {
        let mut state=[0u8;64];let mut byte=0u8;
        if call(37,0,state.as_mut_ptr() as u64)!=u64::MAX||
           call(37,1,state.as_ptr() as u64)!=u64::MAX||
           call(6,core::ptr::addr_of_mut!(byte) as u64,1)!=u64::MAX||
           call(38,0,0)!=u64::MAX||call(38,1,0)!=u64::MAX||!compositor_read_denied(){exit(253);}
        write(b"desktop app denied compositor and physical input authority");
    }
    let foreign=r029_command(1,1,20,80,200,32,0x00ff0000,&[]);
    if call(18,foreign.as_ptr() as u64,64)!=u64::MAX{exit(191);}
    #[cfg(feature="r031-supervisor-terminal")]
    if pid==3{
        r029_draw(&r029_command(2,1,20,175,270,32,0x003e589f,&[]));
        write(b"R031.2 Terminal PID3 raising real UD exception");
        unsafe{core::arch::asm!("ud2",options(noreturn));}
    }
    #[cfg(feature="r031-supervisor-terminal")]
    {
        if call(26,0,0)!=u64::MAX{exit(198);}
        let foreign=r029_command(1,1,20,80,200,20,0x00ff0000,&[]);
        if call(18,foreign.as_ptr() as u64,64)!=u64::MAX{exit(199);}
        write(b"R031.2 Terminal PID4 denied cross-process access");
    }
    r029_draw(&r029_command(2,1,20,175,270,32,0x003e589f,&[]));
    r029_draw(&r029_command(2,2,24,181,270,14,0x00ffffff,b"TERMINAL SERVICE PID3"));
    suite_send(1,b"TERMINAL");
    #[cfg(feature="r031-supervisor-terminal")]
    write(b"R031.2 replacement PID4 registered IPC and window after crash");
    #[cfg(any(feature="r031-files-terminal",feature="desktop-terminal"))]
    {
        // The actual PID3 process has no Files capability even when it can
        // draw its own window or send requests to the PID1 file broker.
        // Supply well-formed user descriptors to make this an AUTH test,
        // not merely a bad-pointer syscall-validation test.
        let mut file=[0u8;64];file[..14].copy_from_slice(b"/shared/readme");
        file[32..40].copy_from_slice(&1u64.to_le_bytes());
        if call(33,1,file.as_ptr() as u64)!=u64::MAX{exit(227);}
        let mut directory=[0u8;64];
        directory[..8].copy_from_slice(b"/shared\0");
        let mut data=[0u8;72];
        directory[48..56].copy_from_slice(&(data.as_mut_ptr() as u64).to_le_bytes());
        directory[56..64].copy_from_slice(&72u64.to_le_bytes());
        if call(34,1,directory.as_ptr() as u64)!=u64::MAX{exit(228);}
        write(b"R114 Terminal PID3 denied direct Files handles and directory syscall");
        #[cfg(feature="desktop-terminal")]
        {
            let mut positioned=[0u8;64];
            // QUERY has no handle to invalidate: this independently proves
            // absence of file-service authority, rather than a stale token.
            if call(33,37,positioned.as_ptr() as u64)!=u64::MAX{exit(227);}
            positioned[24..32].copy_from_slice(&1u64.to_le_bytes());
            positioned[40..48].copy_from_slice(&(data.as_mut_ptr() as u64).to_le_bytes());
            positioned[48..56].copy_from_slice(&1u64.to_le_bytes());
            if call(33,25,positioned.as_ptr() as u64)!=u64::MAX||
               call(33,26,positioned.as_ptr() as u64)!=u64::MAX{exit(227);}
            write(b"desktop Terminal denied direct positioned filesystem IO");
        }
        if local_udp(1,3,5502,0,0,0)!=u64::MAX{exit(237);}
        write(b"R114 Terminal PID3 denied UDP socket admission");
    }
    #[cfg(not(feature="r031-supervisor-terminal"))]
    write(b"R031.1 Terminal service registered and running");
    yield_now();
    #[cfg(any(feature="r031-files-terminal",feature="desktop-terminal"))]
    terminal_service();
    #[cfg(not(any(feature="r031-files-terminal",feature="desktop-terminal")))]
    suite_receive(1,b"EXIT");
    #[cfg(not(feature="desktop-terminal"))]
    {
    let mut event=[0u8;16];
    let n=call(21,event.as_mut_ptr() as u64,16);
    if n!=16 ||
       u32::from_le_bytes(event[4..8].try_into().unwrap())!=2||
       u32::from_le_bytes(event[8..12].try_into().unwrap())!=2{exit(192);}
    #[cfg(feature="r031-supervisor-terminal")]
    write(b"R031.2 replacement PID4 received owned PS2 focus");
    #[cfg(not(feature="r031-supervisor-terminal"))]
    write(b"R031.1 Terminal received owned physical focus notification");
    }
    exit(0);
}
// R031.3-R031.5: bounded VFS, five real QEMU boots and persistent range I/O.
// reuse the exact same scratch disk; step 3 deliberately corrupts its newest
// metadata copy, and step 4 verifies recovery from the older valid generation.
#[cfg(any(feature="r031-vfs-init",feature="r031-files-shell",feature="desktop-init",
          all(feature="test-g7-native-files",feature="desktop-files")))]
fn vfs_call(action:u64,path:&[u8],target:&[u8],data:&mut [u8;256],used:usize)->u64{
    if path.is_empty()||path.len()>23||target.len()>23||used>data.len(){exit(230);}
    let mut descriptor=[0u8;64];
    descriptor[..path.len()].copy_from_slice(path);
    descriptor[24..24+target.len()].copy_from_slice(target);
    if matches!(action,3|4|5|8)&&!(action==3&&used==0){
        descriptor[48..56].copy_from_slice(&(data.as_mut_ptr() as u64).to_le_bytes());
        descriptor[56..64].copy_from_slice(&((if action==8{64}
               else if action==4{if cfg!(feature="desktop-init"){72}else{data.len()}}else{used}) as u64).to_le_bytes());
    }
    call(32,action,descriptor.as_ptr() as u64)
}
// R031.5 offsets use the previously reserved descriptor bytes [24..32].
// The copy-out ABI currently permits at most 72 user bytes per call.
#[cfg(feature="r031-vfs-init")]
fn vfs_call_at(action:u64,path:&[u8],offset:u64,
               data:&mut [u8;256],size:usize)->u64{
    if !matches!(action,10|11)||path.is_empty()||path.len()>23||
       size==0||size>72{exit(215);}
    let mut desc=[0u8;64];
    desc[..path.len()].copy_from_slice(path);
    desc[24..32].copy_from_slice(&offset.to_le_bytes());
    desc[48..56].copy_from_slice(&(data.as_mut_ptr() as u64).to_le_bytes());
    desc[56..64].copy_from_slice(&(size as u64).to_le_bytes());
    call(32,action,desc.as_ptr() as u64)
}
// R031.6-8: 64-byte descriptor-based native file manager API.
#[cfg(any(feature="r031-vfs-init",feature="desktop-init",feature="r031-files-app",feature="desktop-files"))]
fn file_handle_call(action:u64,path:&[u8],handle:u64,argument:u64,
                    data:&mut [u8;256],size:usize)->u64{
    if path.len()>23 || size>256{exit(205);}
    let mut desc=[0u8;64];
    desc[..path.len()].copy_from_slice(path);
    desc[24..32].copy_from_slice(&handle.to_le_bytes());
    desc[32..40].copy_from_slice(&argument.to_le_bytes());
    if matches!(action,2|3|25|26){
        desc[40..48].copy_from_slice(&(data.as_mut_ptr() as u64).to_le_bytes());
        desc[48..56].copy_from_slice(&(size as u64).to_le_bytes());
    }
    call(33,action,desc.as_ptr() as u64)
}
#[cfg(feature="r031-vfs-init")]
fn files_app_smoke(data:&mut [u8;256]){
    // R031.8: native application-style open/read/seek/write/close workflow.
    let fd=file_handle_call(1,b"/etc/big",0,3,data,0);
    if fd==u64::MAX||fd==0{exit(206);}
    if file_handle_call(2,b"",fd,0,data,16)!=16{exit(207);}
    for (i,b) in data[..16].iter().enumerate(){
        if *b!=(i as u8).wrapping_mul(17).wrapping_add(3){exit(208);}
    }
    if file_handle_call(4,b"",fd,512,data,0)!=512{exit(209);}
    if file_handle_call(2,b"",fd,0,data,4)!=4 ||
       &data[..4]!=b"PCH!"{exit(210);}
    if file_handle_call(4,b"",fd,512,data,0)!=512{exit(211);}
    data[..4].copy_from_slice(b"FILE");
    if file_handle_call(3,b"",fd,0,data,4)!=4{exit(212);}
    if file_handle_call(5,b"",fd,0,data,0)!=0{exit(213);}
    // A closed capability cannot be used or escalated.
    if file_handle_call(2,b"",fd,0,data,4)!=u64::MAX{exit(214);}
    let rd=file_handle_call(1,b"/etc/big",0,1,data,0);
    if rd==u64::MAX||rd==0||rd==fd{exit(215);}
    if file_handle_call(3,b"",rd,0,data,4)!=u64::MAX{exit(216);}
    if file_handle_call(4,b"",rd,512,data,0)!=512 ||
       file_handle_call(2,b"",rd,0,data,4)!=4 ||
       &data[..4]!=b"FILE"{exit(217);}
    if file_handle_call(5,b"",rd,0,data,0)!=0{exit(218);}
    write(b"R031.6-8 PID1 native filesystem handles, rights and close verified");
    // Exercise the live descriptor ABI, not just a host-side VFS helper.
    data[..8].copy_from_slice(b"FILEtail");
    if vfs_call(3,b"/etc/resize",b"",data,8)!=0{exit(179);}
    let resize=file_handle_call(1,b"/etc/resize",0,3,data,0);
    if resize==0||resize==u64::MAX{exit(180);}
    if file_handle_call(4,b"",resize,0,data,0)!=0{exit(181);}
    if file_handle_call(6,b"",resize,4,data,0)!=0{exit(182);}
    // Truncation preserves the cursor and the prefix at the old offset.
    if file_handle_call(2,b"",resize,0,data,4)!=4||&data[..4]!=b"FILE"{exit(183);}
    if file_handle_call(6,b"",resize,8,data,0)!=0{exit(184);}
    data[..4].fill(0xff);
    if file_handle_call(2,b"",resize,0,data,4)!=4||data[..4]!=[0;4]{exit(185);}
    if file_handle_call(6,b"",resize,2049,data,0)!=u64::MAX{exit(186);}
    if file_handle_call(6,b"",resize,8,data,0)!=0{exit(187);}
    if file_handle_call(5,b"",resize,0,data,0)!=0{exit(188);}
    if file_handle_call(6,b"",resize,0,data,0)!=u64::MAX{exit(189);}
    let readonly=file_handle_call(1,b"/etc/resize",0,1,data,0);
    if readonly==0||readonly==u64::MAX{exit(190);}
    if file_handle_call(6,b"",readonly,0,data,0)!=u64::MAX{exit(191);}
    if file_handle_call(4,b"",readonly,0,data,0)!=0{exit(192);}
    if file_handle_call(2,b"",readonly,0,data,8)!=8||
       &data[..4]!=b"FILE"||data[4..8]!=[0;4]{exit(193);}
    if file_handle_call(5,b"",readonly,0,data,0)!=0{exit(194);}
    write(b"M1 native truncate: prefix, zero extension, cursor and denied capabilities verified");
}
#[cfg(feature="r031-vfs-init")]
fn vfs_guest()->!{
    if call(4,0,0)!=1||call(32,0,0)!=u64::MAX{exit(231);}
    let mut data=[0u8;256];
    let n=vfs_call(4,b"/home/docs/phase",b"",&mut data,0);
    let stage=if n==u64::MAX{
        // The directory was deliberately removed in boot4. A durable
        // checkpoint inside its moved parent distinguishes boot5 from boot1.
        let checkpoint=vfs_call(4,b"/etc/archive/state",b"",&mut data,0);
        if checkpoint==u64::MAX{0}
        else if checkpoint==1&&data[0]==b'4'{4}
        else{exit(232)}
    }else if n==1 &&(b'1'..=b'3').contains(&data[0]){
        data[0]-b'0'
    }else{exit(232)};
    match stage{
        0=>{
            if call(31,0,0)!=0 ||call(31,1,0)!=1{exit(233);}
            if vfs_call(1,b"/etc",b"",&mut data,0)!=0 ||
               vfs_call(1,b"/home",b"",&mut data,0)!=0 ||
               vfs_call(1,b"/home/docs",b"",&mut data,0)!=0{exit(234);}
            if vfs_call(3,b"/absent/note",b"",&mut data,1)!=u64::MAX{
                exit(235);
            }
            data[..5].copy_from_slice(b"alpha");
            if vfs_call(3,b"/etc/config",b"",&mut data,5)!=0{exit(236);}
            data[..5].copy_from_slice(b"hello");
            if vfs_call(3,b"/home/docs/note",b"",&mut data,5)!=0{exit(237);}
            data[0]=b'1';
            if vfs_call(3,b"/home/docs/phase",b"",&mut data,1)!=0{exit(238);}
            let listing=vfs_call(8,b"/",b"",&mut data,0);
            if listing!=13||&data[..13]!=b"d:etc\nd:home\n"{exit(239);}
            write(b"R031.3 boot1 created directories, VFS files and persistent phase");
        }
        1=>{
            if call(31,0,0)!=1 ||
               vfs_call(4,b"/etc/config",b"",&mut data,0)!=5 ||
               &data[..5]!=b"alpha"{exit(240);}
            if vfs_call(7,b"/home/docs/note",b"/home/docs/memo",&mut data,0)!=0{
                exit(241);
            }
            data[..4].copy_from_slice(b"beta");
            if vfs_call(5,b"/etc/config",b"",&mut data,4)!=0{exit(242);}
            data[0]=b'2';
            if vfs_call(5,b"/home/docs/phase",b"",&mut data,1)!=0{exit(243);}
            write(b"R031.3 boot2 persisted atomic rename and overwritten file");
        }
        2=>{
            if call(31,0,0)!=1 ||
               vfs_call(4,b"/home/docs/memo",b"",&mut data,0)!=5 ||
               &data[..5]!=b"hello"{exit(244);}
            if vfs_call(7,b"/home/docs/memo",b"/home/memo",&mut data,0)!=0{
                exit(245);
            }
            data[0]=b'3';
            if vfs_call(5,b"/home/docs/phase",b"",&mut data,1)!=0{exit(246);}
            data[..4].copy_from_slice(b"beta");
            if vfs_call(5,b"/etc/config",b"",&mut data,4)!=0{exit(247);}
            write(b"R031.3 boot3 committed redundant data for tear-recovery injection");
        }
        3=>{
            if call(31,0,0)!=1 ||
               vfs_call(4,b"/etc/config",b"",&mut data,0)!=4 ||
               &data[..4]!=b"beta"{exit(248);}
            if vfs_call(4,b"/home/memo",b"",&mut data,0)!=5 ||
               &data[..5]!=b"hello"{exit(249);}
            if vfs_call(2,b"/home/docs",b"",&mut data,0)!=u64::MAX{
                exit(250); // cannot remove nonempty directory
            }
            if vfs_call(8,b"/home",b"",&mut data,0)!=14 ||
               &data[..14]!=b"d:docs\nf:memo\n"{exit(251);}
            if vfs_call(6,b"/home/docs/phase",b"",&mut data,0)!=0 ||
               vfs_call(2,b"/home/docs",b"",&mut data,0)!=0 ||
               vfs_call(6,b"/home/memo",b"",&mut data,0)!=0{exit(252);}
            // R031.4: this is a real PID1 ring3 directory-tree move.
            if vfs_call(9,b"/home",b"/etc/archive",&mut data,0)!=0{exit(228);}
            if vfs_call(8,b"/home",b"",&mut data,0)!=u64::MAX{exit(229);}
            // /etc/config must remain visible alongside the relocated tree.
            if vfs_call(8,b"/etc",b"",&mut data,0)!=19 ||
               &data[..19]!=b"d:archive\nf:config\n"{exit(225);}
            write(b"R031.4 ring3 atomic directory move and child enumeration verified");
            // Fill the same 2048-byte file via 32 bounded 64-byte writes.
            // Each write is a whole-image copy-on-write generation on disk.
            data[0]=0;
            if vfs_call(3,b"/etc/big",b"",&mut data,1)!=0{exit(216);}
            for chunk in 0..32usize{
                for j in 0..64usize{
                    data[j]=((chunk*64+j) as u8).wrapping_mul(17).wrapping_add(3);
                }
                if vfs_call_at(11,b"/etc/big",(chunk*64) as u64,&mut data,64)!=64{
                    exit(217);
                }
            }
            // An invalid overflow must not modify any existing file data.
            if vfs_call_at(11,b"/etc/big",2048,&mut data,64)!=u64::MAX{exit(218);}
            if vfs_call_at(10,b"/etc/big",500,&mut data,64)!=64{exit(219);}
            for j in 0..64usize{
                if data[j]!=((500+j) as u8).wrapping_mul(17).wrapping_add(3){exit(220);}
            }
            data[..4].copy_from_slice(b"PCH!");
            if vfs_call_at(11,b"/etc/big",512,&mut data,4)!=4{exit(222);}
            data[0]=b'4';
            if vfs_call(3,b"/etc/archive/state",b"",&mut data,1)!=0{exit(223);}
            write(b"R031.5 boot4 wrote two-kibibyte file using bounded range syscalls");
            write(b"R031.3 boot4 recovered torn metadata and deleted empty directory");
        }
        4=>{
            if call(31,0,0)!=1{exit(224);}
            // No formatting; read the same physical disk after a fifth boot.
            for chunk in 0..32usize{
                if vfs_call_at(10,b"/etc/big",(chunk*64) as u64,&mut data,64)!=64{
                    exit(226);
                }
                for j in 0..64usize{
                    let pos=chunk*64+j;
                    let expected=if (512..516).contains(&pos){b"PCH!"[pos-512]}
                        else{(pos as u8).wrapping_mul(17).wrapping_add(3)};
                    if data[j]!=expected{exit(227);}
                }
            }
            if vfs_call_at(10,b"/etc/big",2048,&mut data,64)!=0{exit(230);}
            if vfs_call_at(11,b"/etc/big",2047,&mut data,64)!=u64::MAX{
                exit(229);
            }
            // Non-ranged reads of 2048-byte files still reject small buffers.
            if vfs_call(4,b"/etc/big",b"",&mut data,0)!=u64::MAX{exit(214);}
            write(b"R031.5 boot5 verified durable two-kibibyte ranged read and patch");
            files_app_smoke(&mut data);
        }
        _=>exit(253)
    }
    native_child_wait();
    if call(17,2,0)!=1{exit(255);}
    if stage==4{
        if call(31,4,0)!=0{exit(213);}
        write(b"R031.3 VFS recovery complete; pre-staged worker uninstalled");
    }
    write(b"R031.3 verified persistent hierarchical storage and ring3 isolation");
    exit(0);
}
#[cfg(feature="r031-vfs-init")]
fn native_child_wait(){
    let mut status=[0xa5u8;64];let mut request=[0u8;64];
    request[..4].copy_from_slice(&[1,0,64,0]);request[4..8].copy_from_slice(&2u32.to_le_bytes());
    request[24..32].copy_from_slice(&(status.as_mut_ptr() as u64).to_le_bytes());
    if call(40,0,request.as_ptr() as u64)!=64||status[..4]!=[1,0,64,0]{write(b"native child wait initial query rejected");exit(252);}
    let generation=u64::from_le_bytes(status[8..16].try_into().unwrap());
    let Some(stale)=generation.checked_add(1)else{exit(252);};
    let original=status;request[8..16].copy_from_slice(&stale.to_le_bytes());
    if call(40,0,request.as_ptr() as u64)!=u64::MAX||status!=original{write(b"native child wait stale query changed output");exit(252);}
    request[8..16].copy_from_slice(&generation.to_le_bytes());
    request[16..24].copy_from_slice(&1u64.to_le_bytes());
    if call(40,1,request.as_ptr() as u64)!=0||status!=original{write(b"native child wait prelaunch timeout rejected or changed output");exit(252);}
    write(b"native PID1 child wait timed out before launch without consuming status");
    if call(5,1,0)!=0{exit(254);}
    write(b"R031.3 allowlisted worker started without VFS privileges");
    request[16..24].copy_from_slice(&32u64.to_le_bytes());
    let destination=status.as_mut_ptr() as u64;
    // USER_TOP - 64 KiB stack - one guard page, never a mapped stack slot.
    request[24..32].copy_from_slice(&0x0000_7fff_effe_f000u64.to_le_bytes());
    if call(40,1,request.as_ptr() as u64)!=u64::MAX||status!=original{exit(252);}
    request[24..32].copy_from_slice(&destination.to_le_bytes());
    request[63]=1;
    if call(40,1,request.as_ptr() as u64)!=u64::MAX||status!=original{exit(252);}
    request[63]=0;
    if call(40,1,request.as_ptr() as u64)!=64||
       status[4..8]!=2u32.to_le_bytes()||status[8..16]!=generation.to_le_bytes()||
       status[16..20]!=4i32.to_le_bytes()||status[20..24]!=1u32.to_le_bytes()||
       status[24..].iter().any(|&b|b!=0){exit(252);}
    let completed=status;
    if call(40,1,request.as_ptr() as u64)!=u64::MAX||status!=completed{exit(252);}
    write(b"native PID1 generation-bound child wait completed after cleanup; replay denied");
}
#[no_mangle]
pub extern "C" fn _start()->!{
    #[cfg(feature="test-blocking-lock")]
    desktop_lock_probe::verify();
    #[cfg(feature="test-g7-native-files")]
    desktop_lock_probe::verify_native_files();
    #[cfg(feature="test-fpu-context")]
    desktop_fpu_probe::verify();
    #[cfg(feature="desktop-compositor")]
    desktop_compositor();
    #[cfg(feature="r031-vfs-init")]
    vfs_guest();
    #[cfg(any(feature="r031-shell",feature="r031-supervisor-shell",any(feature="r031-files-shell",feature="desktop-init")))]
    r031_shell();
    #[cfg(any(feature="r031-files",feature="r031-supervisor-files",any(feature="r031-files-app",feature="desktop-files")))]
    r031_files();
    #[cfg(any(feature="r031-terminal",feature="r031-supervisor-terminal",any(feature="r031-files-terminal",feature="desktop-terminal")))]
    r031_terminal();
    #[cfg(feature="r030-ondevice-init")]
    r030_exec();
    #[cfg(any(feature="r030-ondevice-app",feature="r031-vfs-worker"))]
    {
        if call(4,0,0)!=2 || call(30,1,0)!=u64::MAX ||
           call(31,0,0)!=u64::MAX ||call(5,1,0)!=u64::MAX {exit(221);}
        // Even a valid descriptor cannot grant worker access to /etc.
        #[cfg(feature="r031-vfs-worker")]
        {
            let mut d=[0u8;64];
            d[..8].copy_from_slice(b"/etc/big");
            d[32..40].copy_from_slice(&1u64.to_le_bytes());
            if call(33,1,d.as_ptr() as u64)!=u64::MAX{exit(219);}
            write(b"R031.7 PID2 denied private VFS file via handle syscall");
            let mut status=[0xa5u8;64];d.fill(0);d[..4].copy_from_slice(&[1,0,64,0]);
            d[4..8].copy_from_slice(&2u32.to_le_bytes());
            d[24..32].copy_from_slice(&(status.as_mut_ptr() as u64).to_le_bytes());
            if call(40,0,d.as_ptr() as u64)!=u64::MAX||status!=[0xa5;64]{exit(219);}
            write(b"native PID2 denied supervisor process query");
        }
        write(b"R030.2 installed native ELF ran in isolated PID2 ring3");
        exit(0);
    }
    #[cfg(feature="r029-suite-shell")]
    suite_shell();
    #[cfg(feature="r029-suite-files")]
    suite_files();
    #[cfg(feature="r029-suite-terminal")]
    suite_terminal();
    #[cfg(feature="r029-frame-server")]
    r029_frame_server();
    #[cfg(feature="r029-frame-client")]
    r029_frame_client();
    #[cfg(any(feature="r029-files",feature="r029-terminal"))]
    r029_app();
    #[cfg(feature="r029-client")]
    r029_demo();
    #[cfg(feature="demo")]
    {
        write(b"Namaste from IndianOS user mode!");
        exit(0);
    }
    #[cfg(any(feature="interactive",feature="r026-shell"))]
    interactive_shell();
    #[cfg(feature="shell")]
    {
        write(b"R013 shell: IndianOS init started");
        for &line in shell::BOOT_SCRIPT {
            match shell::parse(line) {
                Some(shell::Command::Help) =>
                    write(b"R013 shell: commands: help ps run /bin/worker exit"),
                Some(shell::Command::Ps) => {
                    if call(4,0,0)!=1 {exit(30);}
                    write(b"R013 shell: ps PID 1 RUNNING");
                }
                Some(shell::Command::RunWorker) => {
                    if call(5,1,0)!=0 {exit(31);}
                    write(b"R013 shell: run /bin/worker accepted");
                }
                Some(shell::Command::WaitWorker)=>exit(34),
                Some(shell::Command::Version) => write(b"R015 IndianOS Rust userland shell v0.15"),
                Some(shell::Command::History) => write(b"R015 shell: history"),
                Some(shell::Command::Exit) => {
                    write(b"R013 shell: exit");
                    exit(0);
                }
                None => exit(32),
            }
        }
        exit(33);
    }
    #[cfg(feature="r026-worker")]
    {
        if call(4,0,0)!=2 || call(5,1,0)!=u64::MAX ||
           call(16,2,0)!=u64::MAX || call(17,2,0)!=u64::MAX{exit(56);}
        write(b"R026 /bin/worker ran in isolated ring-3 process");
        exit(0);
    }
    #[cfg(feature="worker")]
    {
        write(b"IndianOS worker process 2 completed");
        exit(0);
    }
    #[cfg(feature="r025-a")]
    {
        if call(4,0,0)!=1 || call(15,2,0)!=2 || call(15,3,0)!=u64::MAX{exit(76);}
        write(b"R025 PID1 process service validated");
        let send=r025_token(2);
        let file=r025_token(FILE_BASE+1);
        if call(10,FILE_BASE+2,0)!=u64::MAX{exit(77);}
        r025_create(file,b"/p1-note",b"owned-by-one");
        r025_read(file,b"/p1-note",b"owned-by-one");
        let mut foreign=[0xeeu8;64];
        if r025_file(12,file,b"/p2-note",foreign.as_mut_ptr() as u64,64)!=u64::MAX ||
           r025_file(12,file,b"/p1-note",0,64)!=u64::MAX ||
           r025_file(11,file,b"/p1-note/../p2-note",b"x".as_ptr() as u64,1)!=u64::MAX ||
           foreign.iter().any(|&b|b!=0xee){exit(78);}
        write(b"R025 PID1 isolated filesystem create/read verified");
        r025_send(2,send,b"cap-ping");
        write(b"R025 PID1 capability IPC ping sent");
        yield_now();
        ipc_receive(2,b"cap-pong");
        write(b"R025 PID1 authenticated IPC reply received");
        let mut forged=[0u8;13];
        forged[..4].copy_from_slice(&2u32.to_le_bytes());
        forged[4..12].copy_from_slice(&file.to_le_bytes());
        forged[12]=b'x';
        if call(8,forged.as_ptr() as u64,forged.len() as u64)!=u64::MAX ||
           call(10,FILE_BASE+2,0)!=u64::MAX ||
           call(8,0,12)!=u64::MAX{exit(79);}
        write(b"R025 PID1 invalid token and foreign resource rejected");
        r025_delete(file,b"/p1-note");
        if call(14,file,0)!=0 ||
           r025_file(11,file,b"/p1-new",b"x".as_ptr() as u64,1)!=u64::MAX {
           exit(80);
        }
        write(b"R025 PID1 file deletion and capability revocation verified");
        yield_now();
        write(b"R025 PID1 exited cleanly");
        exit(0);
    }
    #[cfg(feature="r025-b")]
    {
        if call(4,0,0)!=2 || call(15,1,0)!=2{exit(81);}
        write(b"R025 PID2 process service validated");
        let send=r025_token(1);
        let file=r025_token(FILE_BASE+2);
        ipc_receive(1,b"cap-ping");
        write(b"R025 PID2 authenticated IPC ping received");
        r025_create(file,b"/p2-note",b"owned-by-two");
        r025_read(file,b"/p2-note",b"owned-by-two");
        let mut denied=[0u8;64];
        if r025_file(12,file,b"/p1-note",denied.as_mut_ptr() as u64,64)!=u64::MAX ||
           r025_file(13,file,b"/p1-note",0,0)!=u64::MAX ||
           call(14,1,0)!=u64::MAX {exit(82);}
        write(b"R025 PID2 foreign filesystem and token access denied");
        r025_send(1,send,b"cap-pong");
        write(b"R025 PID2 capability IPC reply sent");
        yield_now();
        r025_read(file,b"/p2-note",b"owned-by-two");
        r025_delete(file,b"/p2-note");
        if call(14,file,0)!=0 ||
           r025_file(12,file,b"/p2-note",denied.as_mut_ptr() as u64,64)!=u64::MAX{
           exit(83);
        }
        write(b"R025 PID2 file deletion and rights teardown verified");
        yield_now();
        write(b"R025 PID2 exited cleanly");
        exit(0);
    }
    #[cfg(feature="ipc-a")]
    {
        if call(4,0,0)!=1 {exit(64);}
        let mut empty=[0xaau8;72];
        // Receiving an empty mailbox must not overwrite user memory.
        if call(9,empty.as_mut_ptr() as u64,72)!=0 ||
           empty.iter().any(|b|*b!=0xaa){exit(65);}
        ipc_send(2,b"ping-identity");
        write(b"R025 PID1 sent authenticated ping");
        yield_now();
        ipc_receive(2,b"pong-identity");
        write(b"R025 PID1 received authenticated reply");
        // Reject unknown destination and forbidden ring-3 pointers.
        let mut invalid=[0u8;8];
        invalid[..4].copy_from_slice(&99u32.to_le_bytes());
        if call(8,invalid.as_ptr() as u64,8)!=u64::MAX ||
           call(8,0,8)!=u64::MAX ||
           call(9,0,72)!=u64::MAX {exit(66);}
        write(b"R025 PID1 invalid destination and pointers denied");
        yield_now();
        write(b"R025 PID1 exited cleanly");
        exit(0);
    }
    #[cfg(feature="ipc-b")]
    {
        if call(4,0,0)!=2 {exit(67);}
        ipc_receive(1,b"ping-identity");
        write(b"R025 PID2 received authenticated ping");
        ipc_send(1,b"pong-identity");
        write(b"R025 PID2 sent authenticated reply");
        yield_now();
        let mut output=[0xccu8;72];
        if call(9,output.as_mut_ptr() as u64,72)!=0 ||
           output.iter().any(|b|*b!=0xcc){exit(68);}
        write(b"R025 PID2 empty queue is isolated");
        yield_now();
        write(b"R025 PID2 exited cleanly");
        exit(0);
    }
    #[cfg(feature="r030-demo-v1")]
    {
        write(b"R030 signed native package version 1 executed in ring-3");
        exit(0);
    }
    #[cfg(feature="r030-demo-v2")]
    {
        write(b"R030 signed native package version 2 executed in ring-3");
        exit(0);
    }
    #[cfg(feature="sched-a")]
    {
        write(b"M009 task A step 1");
        yield_now();
        write(b"M009 task A step 2");
        yield_now();
        write(b"M009 task A step 3");
        exit(0);
    }
    #[cfg(feature="sched-b")]
    {
        write(b"M009 task B step 1");
        yield_now();
        write(b"M009 task B step 2");
        yield_now();
        write(b"M009 task B step 3");
        exit(0);
    }
    #[cfg(feature="fault-guard")]
    {
        // The first stack guard page must not be readable at CPL3.
        unsafe { asm!("mov rax, qword ptr [rdi]",
            in("rdi") 0x0000_7fff_effe_f000u64,
            out("rax") _, options(nostack,readonly)); }
        exit(99);
    }
    #[cfg(feature="fault-supervisor")]
    {
        unsafe { asm!("mov rax, qword ptr [rdi]",
            in("rdi") 0xffff_ffff_8000_0000u64,
            out("rax") _, options(nostack,readonly)); }
        exit(99);
    }
    #[cfg(feature="preempt-a")]
    {
        write(b"M009 timer task A started");
        if !spin_cpu_bound(1){exit(126);}
        #[cfg(feature="test-preempt-fpu")]
        write(b"R024 timer task A x87 SSE control and registers retained");
        write(b"M009 timer task A finished");
        exit(0);
    }
    #[cfg(feature="preempt-b")]
    {
        write(b"M009 timer task B started");
        if !spin_cpu_bound(2){exit(126);}
        #[cfg(feature="test-preempt-fpu")]
        write(b"R024 timer task B x87 SSE control and registers retained");
        write(b"M009 timer task B finished");
        exit(0);
    }
    #[cfg(feature="normal-init")]
    bootstrap::run();
    // A harmless, valid ET_EXEC fixture for explicitly minimal image builds.
    // It must never be launched outside the opt-in test variants.
    #[cfg(not(any(
        feature="normal-init",feature="demo",feature="worker",feature="shell",feature="interactive",feature="sched-a",
        feature="sched-b",feature="ipc-a",feature="ipc-b",feature="r026-shell",feature="r026-worker",feature="r025-a",feature="r025-b",feature="fault-guard",feature="fault-supervisor",
        feature="preempt-a",feature="preempt-b",feature="r030-demo-v1",feature="r030-demo-v2"
    )))]
    loop {unsafe{asm!("pause",options(nomem,nostack,preserves_flags))}}
}
