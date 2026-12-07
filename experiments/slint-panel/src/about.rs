//! Ring-3 PID4-only About card. No IPC, new window, or kernel authority.
use alloc::{boxed::Box, rc::Rc};
use core::{alloc::{GlobalAlloc, Layout}, cell::UnsafeCell, ptr::NonNull, time::Duration};
use slint::{
    platform::{software_renderer::{LineBufferProvider, MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel}, Platform, WindowAdapter},
    ComponentHandle, PhysicalSize, PlatformError,
};

slint::include_modules!();

pub const WIDTH: usize = 300;
pub const HEIGHT: usize = 73;
const HEAP_BYTES: usize = 32 * 1024;

#[repr(align(4096))]
struct Arena(UnsafeCell<[u8; HEAP_BYTES]>);
struct Allocator { arena: Arena, heap: UnsafeCell<linked_list_allocator::Heap> }
// This opt-in PID4 binary and its allocator are single-threaded. Neither
// interrupts nor any other process can call this guest's allocator.
unsafe impl Sync for Allocator {}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { &mut *self.heap.get() }.allocate_first_fit(layout)
            .map_or(core::ptr::null_mut(), NonNull::as_ptr)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if let Some(ptr) = NonNull::new(ptr) {
            unsafe { &mut *self.heap.get() }.deallocate(ptr, layout);
        }
    }
}
#[global_allocator]
static ALLOC: Allocator = Allocator {
    arena: Arena(UnsafeCell::new([0; HEAP_BYTES])),
    heap: UnsafeCell::new(linked_list_allocator::Heap::empty()),
};

struct AboutPlatform(Rc<MinimalSoftwareWindow>);
impl Platform for AboutPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }

    fn duration_since_start(&self) -> Duration { Duration::ZERO }
}

const MAX_DISTINCT_ROWS: usize = 12;
struct CardPixels {
    rows: [[Rgb565Pixel; WIDTH]; MAX_DISTINCT_ROWS],
    row_slot: [u8; HEIGHT],
    distinct: usize,
    next: usize,
    valid: bool,
}

impl LineBufferProvider for &mut CardPixels {
    type TargetPixel = Rgb565Pixel;

    fn process_line(&mut self, y: usize, range: core::ops::Range<usize>,
                    draw: impl FnOnce(&mut [Self::TargetPixel])) {
        if !self.valid || y != self.next || y >= HEIGHT || range != (0..WIDTH) {
            self.valid = false;
            return;
        }
        let mut line = [Rgb565Pixel(0); WIDTH];
        draw(&mut line);
        let slot = match self.rows[..self.distinct].iter().position(|row| *row == line) {
            Some(slot) => slot,
            None if self.distinct < MAX_DISTINCT_ROWS => {
                let slot = self.distinct;
                self.rows[slot] = line;
                self.distinct += 1;
                slot
            }
            None => {
                self.valid = false;
                return;
            }
        };
        self.row_slot[y] = slot as u8;
        self.next += 1;
    }
}

struct Cache {
    initialized: bool,
    ready: bool,
    visible: bool,
    pixels: CardPixels,
}
static mut CARD: Cache = Cache {
    initialized: false, ready: false, visible: false,
    pixels: CardPixels {
        rows: [[Rgb565Pixel(0); WIDTH]; MAX_DISTINCT_ROWS],
        row_slot: [0; HEIGHT],
        distinct: 0,
        next: 0,
        valid: true,
    },
};

fn render_card(pixels: &mut CardPixels) -> Option<bool> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(AboutPlatform(window.clone()))).ok()?;
    window.set_size(PhysicalSize::new(WIDTH as u32, HEIGHT as u32));
    let screen = AboutIdentity::new().ok()?;
    screen.show().ok()?;
    window.draw_if_needed(|renderer| { renderer.render_by_line(&mut *pixels); });
    screen.hide().ok()?;
    Some(pixels.valid && pixels.next == HEIGHT)
}

/// Prepare once on demand, then reuse identical pixels on subsequent opens.
/// Returns an entry/exit heap sample for the QEMU oracle, not per redraw.
pub fn prepare(visible: bool) -> Option<(&'static [u8], usize)> {
    // Only the compositor calls this, between row passes, without re-entry.
    let card = unsafe { &mut *core::ptr::addr_of_mut!(CARD) };
    if visible && !card.initialized {
        card.initialized = true;
        unsafe { (&mut *ALLOC.heap.get()).init(ALLOC.arena.0.get().cast(), HEAP_BYTES) };
        card.ready = matches!(render_card(&mut card.pixels), Some(true));
        if !card.ready { return Some((b"fallback", 0)); }
    }
    let visible = visible && card.ready;
    if visible == card.visible { return None; }
    card.visible = visible;
    let used = unsafe { &*ALLOC.heap.get() }.used();
    Some((if visible { b"open" } else { b"closed" }, used))
}

pub fn draw_row(y: usize, target: &mut [u32], color: impl Fn(u32, u32, u32) -> u32) {
    // Render never mutates the cache while a row is being read.
    let card = unsafe { &*core::ptr::addr_of!(CARD) };
    if !card.visible || y >= HEIGHT || target.len() != WIDTH { return; }
    for (dst, &Rgb565Pixel(rgb)) in target.iter_mut().zip(&card.pixels.rows[usize::from(card.pixels.row_slot[y])]) {
        let r = u32::from(rgb >> 11);
        let g = u32::from((rgb >> 5) & 63);
        let b = u32::from(rgb & 31);
        *dst = color((r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2));
    }
}
