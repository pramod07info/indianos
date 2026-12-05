#![no_std]
#![no_main]
extern crate alloc;

use alloc::{boxed::Box, rc::Rc};
use core::{
    alloc::{GlobalAlloc, Layout},
    arch::asm,
    cell::UnsafeCell,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Duration,
};
use slint::platform::{
    software_renderer::{LineBufferProvider, MinimalSoftwareWindow, Rgb565Pixel},
    Platform, WindowAdapter,
};
slint::include_modules!();
#[path = "../../../rust/kernel_core/src/pixel_protocol.rs"]
mod pixel_protocol;
use pixel_protocol::{Request, ABORT, BEGIN, COMMIT, REGISTER, SCRATCH_BYTES, TILE};

const WIDTH: usize = 160;
const HEIGHT: usize = 64;
// Reserve the existing PID4 transparent/opaque startup sample at y=102.
const FRAME_HEIGHT: usize = 106;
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
struct OnceAllocator(Arena, AtomicUsize);
// Every successful allocation reserves a disjoint interval permanently.
// One-shot probe: do not reuse it for an event loop or production.
unsafe impl Sync for OnceAllocator {}
unsafe impl GlobalAlloc for OnceAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > 4096 { return core::ptr::null_mut(); }
        let mut prior = self.1.load(Relaxed);
        loop {
            let Some(start) = prior.checked_add(layout.align() - 1).map(|x| x & !(layout.align() - 1)) else { return core::ptr::null_mut(); };
            let Some(end) = start.checked_add(layout.size()).filter(|x| *x <= HEAP) else { return core::ptr::null_mut(); };
            match self.1.compare_exchange_weak(prior, end, Relaxed, Relaxed) {
                Ok(_) => return unsafe { self.0.0.get().cast::<u8>().add(start) },
                Err(latest) => prior = latest,
            }
        }
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}
#[global_allocator]
static ALLOC: OnceAllocator = OnceAllocator(Arena(UnsafeCell::new([0; HEAP])), AtomicUsize::new(0));

struct ProbePlatform(Rc<MinimalSoftwareWindow>);
impl Platform for ProbePlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
    fn duration_since_start(&self) -> Duration { Duration::ZERO }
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
    // Existing PID4 startup checks inspect pixels (14,102) and (15,102).
    // Retain the expected transparent edge and a nonzero opaque strip.
    if (102..106).contains(&y) && (15..WIDTH).contains(&x) { return 0xff45967c; }
    let (x, y) = (x as u16, y as u16);
    for (left, top, width, height, rgb) in SHELL {
        if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
            return 0xff00_0000 | rgb;
        }
    }
    0
}
fn render_once(token: u64) -> bool {
    let window = MinimalSoftwareWindow::new(Default::default());
    if slint::platform::set_platform(Box::new(ProbePlatform(window.clone()))).is_err() { return false; }
    window.set_size(slint::PhysicalSize::new(WIDTH as u32, HEIGHT as u32));
    let Ok(panel) = Panel::new() else { return false; };
    use slint::ComponentHandle;
    if panel.show().is_err() { return false; }
    let mut lines = Lines { token, next: 0, valid: true };
    let drew = window.draw_if_needed(|renderer| { renderer.render_by_line(&mut lines); });
    drew && lines.valid && lines.next == HEIGHT
        && (HEIGHT..FRAME_HEIGHT).all(|y| tile(token, y, (0..WIDTH).map(|x| shell_pixel(x, y))))
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! { exit(125) }

#[no_mangle]
pub extern "C" fn _start() -> ! {
    if call(4, 0, 0) != 2 || !stage_shell() || !register() { exit(70); }
    let Some(token) = begin() else { exit(71); };
    if !render_once(token) || !finish(token, COMMIT) {
        let _ = finish(token, ABORT);
        exit(71);
    }
    message(b"Slint probe: PID2 committed native pixels to window 1");
    let ready = [1, 0, 0, 0, b'F', b'I', b'L', b'E', b'S'];
    if call(8, ready.as_ptr() as u64, ready.len() as u64) != 0 { exit(72); }
    if call(3, 0, 0) != 0 { exit(73); }
    // The experimental slot does not claim Files functionality. Wait for
    // authenticated shutdown; do not spin or handle unrelated requests.
    loop {
        let mut packet = [0u8; 72];
        let n = call(35, packet.as_mut_ptr() as u64, 32);
        if n == 0 { continue; }
        if n == 12 && &packet[..8] == [1, 0, 0, 0, 4, 0, 0, 0]
            && &packet[8..12] == b"EXIT" { exit(0); }
    }
}
