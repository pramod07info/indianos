#![no_std]
#![no_main]
extern crate alloc;

use alloc::{boxed::Box, rc::Rc};
use core::{
    alloc::{GlobalAlloc, Layout},
    arch::asm,
    cell::UnsafeCell,
    time::Duration,
};
use slint::platform::{
    software_renderer::{LineBufferProvider, MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
    Key, Platform, PointerEventButton, WindowAdapter, WindowEvent,
};
slint::include_modules!();
#[path = "../../../rust/kernel_core/src/pixel_protocol.rs"]
mod pixel_protocol;
use pixel_protocol::{Request, ABORT, BEGIN, COMMIT, REGISTER, SCRATCH_BYTES, TILE};

mod input;
#[cfg(feature="timed")]
mod clock;
#[cfg(feature="timed")]
mod heap_probe;
use input::{Event, HEIGHT, WIDTH};
// Share the native Files client geometry: PID4 inspects the first badge
// row, which must stay outside the Slint panel and retained decorations.
#[path = "../../../userland/rust/src/ui/shared/files_browser_layout.rs"]
#[allow(dead_code)]
mod files_layout;
const BADGE_Y: usize = files_layout::OVERLAY_HEIGHT as usize;
const FRAME_HEIGHT: usize = BADGE_Y + 4;
const _: () = assert!(BADGE_Y >= HEIGHT);
const WINDOW: u32 = 1;
const PAGE: usize = SCRATCH_BYTES as usize;
const _: () = assert!(WIDTH <= pixel_protocol::TILE_PIXELS as usize);

#[repr(C, align(4096))]
struct Upload {
    lower: [u8; PAGE],
    pixels: [u32; PAGE / 4],
    upper: [u8; PAGE],
}
static mut UPLOAD: Upload = Upload { lower: [0; PAGE], pixels: [0; PAGE / 4], upper: [0; PAGE] };

const HEAP: usize = 64 * 1024;
#[repr(align(4096))]
struct Arena(UnsafeCell<[u8; HEAP]>);
struct PanelAllocator { arena: Arena, heap: UnsafeCell<linked_list_allocator::Heap> }

// PID2 is single-threaded, and no interrupt or other process enters its allocator.
// Only _start initializes the independent writable arena.
unsafe impl Sync for PanelAllocator {}
unsafe impl GlobalAlloc for PanelAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { &mut *self.heap.get() }.allocate_first_fit(layout)
            .map_or(core::ptr::null_mut(), |ptr| ptr.as_ptr())
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if let Some(ptr) = core::ptr::NonNull::new(ptr) {
            unsafe { (&mut *self.heap.get()).deallocate(ptr, layout) };
        }
    }
}
#[global_allocator]
static ALLOC: PanelAllocator = PanelAllocator {
    arena: Arena(UnsafeCell::new([0; HEAP])),
    heap: UnsafeCell::new(linked_list_allocator::Heap::empty()),
};

struct ProbePlatform {
    window: Rc<MinimalSoftwareWindow>,
    #[cfg(feature="timed")]
    last: core::cell::Cell<u64>,
}
impl Platform for ProbePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        #[cfg(feature="timed")]
        {
            if let Some(ms) = clock::millis(call(clock::SYSCALL_TICKS, 0, 0)) {
                self.last.set(self.last.get().max(ms));
            }
            Duration::from_millis(self.last.get())
        }
        #[cfg(not(feature="timed"))]
        Duration::ZERO
    }
}
fn call(number: u64, arg0: u64, arg1: u64) -> u64 {
    let result;
    // This is the native IndianOS Ring-3 ABI, not a host system call.
    unsafe { asm!("int 0x80", inlateout("rax") number => result,
                 in("rdi") arg0, in("rsi") arg1, options(nostack)); }
    result
}
fn exit(status: u64) -> ! {
    let _ = call(2, status, 0);
    loop { core::hint::spin_loop(); }
}
fn message(bytes: &[u8]) {
    if call(1, bytes.as_ptr() as u64, bytes.len() as u64) != bytes.len() as u64 { exit(1); }
}
fn pixel(request: Request) -> u64 {
    let wire = request.wire();
    call(39, wire.as_ptr() as u64, wire.len() as u64)
}
fn register() -> bool {
    let mut r = Request::new(REGISTER, WINDOW);
    r.lower = unsafe { core::ptr::addr_of!(UPLOAD.lower) } as u64;
    r.address = unsafe { core::ptr::addr_of!(UPLOAD.pixels) } as u64;
    r.upper = unsafe { core::ptr::addr_of!(UPLOAD.upper) } as u64;
    r.bytes = SCRATCH_BYTES;
    pixel(r) == 0
}
fn begin() -> Option<u64> {
    let mut r = Request::new(BEGIN, WINDOW);
    r.width = WIDTH as u16;
    r.height = FRAME_HEIGHT as u16;
    let token = pixel(r);
    (token != 0 && token != u64::MAX).then_some(token)
}
fn tile(token: u64, y: usize, values: impl Iterator<Item = u32>) -> bool {
    // Only this PID2 dispatch accesses the scratch payload. End the Rust
    // borrow before the kernel copies it synchronously in the tile syscall.
    {
        let payload = unsafe { &mut *core::ptr::addr_of_mut!(UPLOAD.pixels) };
        for (output, value) in payload[..WIDTH].iter_mut().zip(values) { *output = value; }
    }
    let mut r = Request::new(TILE, WINDOW);
    r.y = y as u16;
    r.width = WIDTH as u16;
    r.height = 1;
    r.address = unsafe { core::ptr::addr_of!(UPLOAD.pixels) } as u64;
    r.bytes = (WIDTH * 4) as u64;
    r.token = token;
    pixel(r) == 0
}
fn finish(token: u64, operation: u32) -> bool {
    let mut r = Request::new(operation, WINDOW);
    r.token = token;
    pixel(r) == 0
}
// Five visible retained shell decorations meet the existing desktop readiness
// contract. They are all outside the Slint rectangle and cannot fake its pixels.
const SHELL: [(u16, u16, u16, u16, u32); 5] = [
        (0u16, 68u16, 160u16, 4u16, 0x005c6f87u32),
        (0, 76, 32, 4, 0x00b7c5d5), (40, 76, 32, 4, 0x00b7c5d5),
        (80, 76, 32, 4, 0x00b7c5d5), (120, 76, 32, 4, 0x00b7c5d5),
];
fn stage_shell() -> bool {
    for (x, y, w, h, rgb) in SHELL {
        let mut wire = [0u8; 64];
        wire[..4].copy_from_slice(b"R29U");
        wire[4..8].copy_from_slice(&1u32.to_le_bytes());
        wire[8..12].copy_from_slice(&WINDOW.to_le_bytes());
        wire[12..16].copy_from_slice(&1u32.to_le_bytes());
        for (at, value) in [(16, x), (18, y), (20, w), (22, h)] {
            wire[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        wire[24..28].copy_from_slice(&rgb.to_le_bytes());
        if call(18, wire.as_ptr() as u64, 64) != 0 { return false; }
    }
    true
}
struct Lines { token: u64, next: usize, valid: bool }
impl LineBufferProvider for &mut Lines {
    type TargetPixel = Rgb565Pixel;
    fn process_line(&mut self, y: usize, range: core::ops::Range<usize>,
                    draw: impl FnOnce(&mut [Self::TargetPixel])) {
        if !self.valid || y != self.next || y >= HEIGHT || range != (0..WIDTH) {
            self.valid = false;
            return;
        }
        let mut line = [Rgb565Pixel(0); WIDTH];
        draw(&mut line);
        self.valid = tile(self.token, y, line.into_iter().map(|value| {
            let word = u32::from(value.0);
            let (r, g, b) = (word >> 11, (word >> 5) & 63, word & 31);
            0xff00_0000 | ((r << 3 | r >> 2) << 16)
                | ((g << 2 | g >> 4) << 8) | (b << 3 | b >> 2)
        }));
        self.next += 1;
    }
}
fn shell_pixel(x: usize, y: usize) -> u32 {
    // PID4 startup checks inspect (14, BADGE_Y) and (15, BADGE_Y).
    // Retain the expected transparent edge and a nonzero opaque strip.
    if (BADGE_Y..FRAME_HEIGHT).contains(&y) && (15..WIDTH).contains(&x) { return 0xff45967c; }
    let (x, y) = (x as u16, y as u16);
    for (left, top, width, height, rgb) in SHELL {
        if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
            return 0xff00_0000 | rgb;
        }
    }
    0
}
fn redraw(window: &MinimalSoftwareWindow) -> bool {
    let Some(token) = begin() else { return false; };
    let mut lines = Lines { token, next: 0, valid: true };
    let drew = window.draw_if_needed(|renderer| { renderer.render_by_line(&mut lines); });
    if drew && lines.valid && lines.next == HEIGHT
        && (HEIGHT..FRAME_HEIGHT).all(|y| tile(token, y, (0..WIDTH).map(|x| shell_pixel(x, y))))
        && finish(token, COMMIT) { return true; }
    let _ = finish(token, ABORT);
    false
}

/// Do not publish a substitute image. Stage a visible partial row, reject
/// duplicate/out-of-order and invalid-alpha rows, reject incomplete commit,
/// abort and reject the stale token. Only the previously accepted surface
/// may then be presented by the existing PID4 compositor.
#[cfg(feature="timed")]
fn rejected_update_preserves_surface() -> bool {
    const Y: usize = 20;
    let mut request = Request::new(BEGIN, WINDOW);
    request.y = Y as u16;
    request.width = WIDTH as u16;
    request.height = 2;
    let token = pixel(request);
    if token == 0 || token == u64::MAX { return false; }

    let staged = tile(token, Y, core::iter::repeat(0xffff00ff));
    let duplicate_rejected = !tile(token, Y, core::iter::repeat(0xff000000));
    let invalid_alpha_rejected = !tile(token, Y + 1, core::iter::repeat(0x7fffffff));
    let incomplete_rejected = !finish(token, COMMIT);
    let aborted = finish(token, ABORT);
    let stale_commit_rejected = !finish(token, COMMIT);
    let stale_abort_rejected = !finish(token, ABORT);
    let stale_tile_rejected = !tile(token, Y, core::iter::repeat(0xffff00ff));
    staged && duplicate_rejected && invalid_alpha_rejected && incomplete_rejected &&
        aborted && stale_commit_rejected && stale_abort_rejected && stale_tile_rejected
}


fn dispatch(window: &MinimalSoftwareWindow, event: Event) -> bool {
    use slint::LogicalPosition;
    let pair = match event {
        Event::Enter => [WindowEvent::KeyPressed { text: Key::Return.into() },
                         WindowEvent::KeyReleased { text: Key::Return.into() }],
        Event::Click(x, y) => {
            let position = LogicalPosition::new(f32::from(x), f32::from(y));
            let button = PointerEventButton::Left;
            [WindowEvent::PointerPressed { position, button },
             WindowEvent::PointerReleased { position, button }]
        }
    };
    pair.into_iter().all(|event| window.try_dispatch_event(event).is_ok())
}
fn to_broker(payload: &[u8]) -> bool {
    let mut packet = [0u8; 16];
    if payload.len()>12 { return false; }
    packet[0] = 1;
    packet[4..4 + payload.len()].copy_from_slice(payload);
    call(8, packet.as_ptr() as u64, (4 + payload.len()) as u64) == 0
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! { exit(125) }

#[no_mangle]
pub extern "C" fn _start() -> ! {
    if call(4, 0, 0) != 2 || !stage_shell() || !register() { exit(70); }
    unsafe { (&mut *ALLOC.heap.get()).init(ALLOC.arena.0.get().cast::<u8>(), HEAP) };
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    if slint::platform::set_platform(Box::new(ProbePlatform {
        window: window.clone(),
        #[cfg(feature="timed")]
        last: core::cell::Cell::new(0),
    })).is_err() { exit(71); }
    window.set_size(slint::PhysicalSize::new(WIDTH as u32, HEIGHT as u32));
    let Ok(panel) = Panel::new() else { exit(71); };
    use slint::ComponentHandle;
    if panel.show().is_err() || !redraw(&window) { exit(71); }
    #[cfg(feature="timed")]
    {
        // Pressure the real allocator while the Slint platform and component
        // remain live. No panic, allocation-error handler or broker call is
        // needed during the raw fallible probe. Subsequent physical redraws
        // in this same guest must still pass the existing pixel assertions.
        if !heap_probe::exhaust_and_recover(&ALLOC, || unsafe { (&*ALLOC.heap.get()).used() }) {
            exit(81);
        }
        message(b"Slint probe: PID2 bounded heap exhausted and recovered");
    }
    message(b"Slint probe: PID2 committed native pixels to window 1");
    if !to_broker(b"FILES") { exit(72); }
    if call(3, 0, 0) != 0 { exit(73); }
    #[cfg(feature="timed")]
    let timer = slint::Timer::default();
    // Wait in IPC; never poll input hardware or claim file-service functionality.
    loop {
        let mut packet = [0u8; 72];
        let n = call(35, packet.as_mut_ptr() as u64, 32);
        if !(8..=72).contains(&n) || packet[..4] != [1, 0, 0, 0] { continue; }
        let body = &packet[8..n as usize];
        if u32::from_le_bytes(packet[4..8].try_into().unwrap()) as usize != body.len() { continue; }
        if body == b"EXIT" { exit(0); }
        #[cfg(feature="timed")]
        if body == b"X" {
            if !rejected_update_preserves_surface() || !to_broker(b"PIXELSAFE") { exit(82); }
            continue;
        }
        #[cfg(feature="timed")]
        if matches!(body, b"T" | b"W") {
            panel_timer(body, &timer, &panel, &window);
            continue;
        }
        let Some(event) = Event::decode(body) else { continue; };
        let before = panel.get_active();
        if !dispatch(&window, event) { exit(74); }
        let after = panel.get_active();
        if before == after || !redraw(&window) { exit(75); }
        let ack = if after { b"SLINTON".as_slice() } else { b"SLINTOFF" };
        if !to_broker(ack) { exit(76); }
    }
}

#[cfg(feature="timed")]
fn panel_timer(body: &[u8], timer: &slint::Timer, panel: &Panel, window: &MinimalSoftwareWindow) {
    use slint::ComponentHandle;
    const WAIT: Duration = Duration::from_millis(clock::INTERVAL_TICKS * clock::MILLIS_PER_TICK);
    if body == b"W" {
        if panel.get_timer_phase() == 1 {
            slint::platform::update_timers_and_animations();
            if panel.get_timer_phase() != 2 || !redraw(window) { exit(80); }
        } else if panel.get_timer_phase() != 2 {
            exit(77);
        }
        if !to_broker(b"TIMERDONE") { exit(80); }
    } else if panel.get_timer_phase() == 1 {
        timer.stop();
        panel.set_timer_phase(0);
        if !redraw(window) || !to_broker(b"TIMERCANCEL") { exit(79); }
    } else {
        if clock::millis(call(clock::SYSCALL_TICKS, 0, 0)).is_none() { exit(77); }
        let weak = panel.as_weak();
        timer.start(slint::TimerMode::SingleShot, WAIT, move || {
            if let Some(panel) = weak.upgrade() {
                panel.set_timer_phase(2);
                message(b"Slint native timer callback fired");
            }
        });
        // Sample after starting the Slint timer, so even rounding cannot
        // schedule the broker's wake before the real timer deadline.
        let Some(due) = clock::deadline(call(clock::SYSCALL_TICKS, 0, 0)) else { exit(77); };
        panel.set_timer_phase(1);
        if !redraw(window) || !to_broker(&clock::encode_deadline(due)) { exit(78); }
    }
}
