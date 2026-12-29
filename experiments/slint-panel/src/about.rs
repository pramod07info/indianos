//! Ring-3 PID4-only Settings cards. No IPC, new window, or kernel authority.
use alloc::{boxed::Box, rc::Rc};
use core::{alloc::{GlobalAlloc, Layout}, cell::UnsafeCell, ptr::NonNull, time::Duration};
use slint::{
    platform::{software_renderer::{LineBufferProvider, MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel}, Platform, WindowAdapter},
    ComponentHandle, PhysicalSize, PlatformError,
};

slint::include_modules!();

#[path = "heap_probe.rs"]
mod heap_probe;
#[path = "row_cache.rs"]
mod row_cache;
use row_cache::Row;
pub const WIDTH: usize = row_cache::WIDTH;
const HEIGHT: usize = 73;
pub const SHORTCUTS_HEIGHT: usize = 24;
pub const DISPLAY_HEIGHT: usize = 39;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Card { About, Shortcuts, Display }
impl Card { fn index(self) -> usize { match self { Self::About=>0, Self::Shortcuts=>1, Self::Display=>2 } } }

#[derive(Clone, Copy)]
pub enum State { Open, Closed, Fallback }
pub type Event = (Card, State, usize);
/// Measurements of the intentional, bounded pressure pass, separate from
/// the normal cards' allocator high-water mark.
pub type PressureReceipt = (usize, usize, usize, usize);
const HEAP_BYTES: usize = 32 * 1024;
const COLD_HEAP: usize = usize::MAX; // Distinct from every valid arena occupancy.

#[repr(align(4096))]
struct Arena(UnsafeCell<[u8; HEAP_BYTES]>);
// Separate the aligned backing bytes from allocator metadata: embedding
// metadata in a 4096-aligned struct rounds its static size up by one page.
// Only this single-threaded Ring 3 compositor can initialize/use the arena.
unsafe impl Sync for Arena {}
static ARENA: Arena = Arena(UnsafeCell::new([0; HEAP_BYTES]));
struct Allocator { heap: UnsafeCell<linked_list_allocator::Heap>, peak: UnsafeCell<usize> }
// This opt-in PID4 binary and its allocator are single-threaded. Neither
// interrupts nor any other process can call this guest's allocator.
unsafe impl Sync for Allocator {}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if unsafe { *self.peak.get() } == COLD_HEAP { return core::ptr::null_mut(); }
        let heap = unsafe { &mut *self.heap.get() };
        let Ok(ptr) = heap.allocate_first_fit(layout) else { return core::ptr::null_mut(); };
        let peak = unsafe { &mut *self.peak.get() };
        *peak = (*peak).max(heap.used());
        ptr.as_ptr()
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if let Some(ptr) = NonNull::new(ptr) {
            unsafe { &mut *self.heap.get() }.deallocate(ptr, layout);
        }
    }
}
#[global_allocator]
static ALLOC: Allocator = Allocator {
    heap: UnsafeCell::new(linked_list_allocator::Heap::empty()),
    peak: UnsafeCell::new(COLD_HEAP),
};

struct SettingsPlatform(Rc<MinimalSoftwareWindow>);
impl Platform for SettingsPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }

    fn duration_since_start(&self) -> Duration { Duration::ZERO }
}

const MAX_DISTINCT_ROWS: usize = 12;
struct CardPixels {
    rows: [Row; MAX_DISTINCT_ROWS],
    row_slot: [[u8; HEIGHT]; 3],
    kind: Card,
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
        let Some(encoded) = Row::encode(line.iter().map(|pixel| pixel.0)) else {
            self.valid = false;
            return;
        };
        let slot = match self.rows[..self.distinct].iter().position(|row| *row == encoded) {
            Some(slot) => slot,
            None if self.distinct < MAX_DISTINCT_ROWS => {
                let slot = self.distinct;
                self.rows[slot] = encoded;
                self.distinct += 1;
                slot
            }
            None => {
                self.valid = false;
                return;
            }
        };
        self.row_slot[self.kind.index()][y] = slot as u8;
        self.next += 1;
    }
}

struct Cache {
    initialized: bool,
    ready: [bool; 3],
    requested: Option<Card>,
    visible: Option<Card>,
    pixels: CardPixels,
    pressure: Option<PressureReceipt>,
}
static mut CARD: Cache = Cache {
    initialized: false, ready: [false; 3], requested: None, visible: None, pressure: None,
    pixels: CardPixels {
        rows: [Row::EMPTY; MAX_DISTINCT_ROWS],
        row_slot: [[0; HEIGHT]; 3],
        kind: Card::About,
        distinct: 0,
        next: 0,
        valid: true,
    },
};

fn initialize_cards(cache: &mut Cache) -> Option<()> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(SettingsPlatform(window.clone()))).ok()?;
    window.set_size(PhysicalSize::new(WIDTH as u32, HEIGHT as u32));
    let screen = SettingsCard::new().ok()?;
    screen.show().ok()?;

    // This is the opt-in PID4 test pilot, not the normal native compositor.
    // With the real platform and Settings component still live, require
    // fallible allocator rejection, intact blocks, exact reclamation and
    // successful retry. Fail closed to native fallback on any failure.
    let used = retained();
    let ordinary_peak = peak();
    if !heap_probe::exhaust_and_recover(&ALLOC, retained) { return None; }
    let reclaimed = retained();
    let pressure_peak = peak();
    if used != reclaimed || pressure_peak <= ordinary_peak { return None; }
    cache.pressure = Some((used, reclaimed, ordinary_peak, pressure_peak));
    // Retain the separate, actual stress high-water in the pressure receipt.
    // Resume measurement of ordinary card work at the previous ordinary
    // high-water so the displayed peak excludes this intentional test.
    unsafe { *ALLOC.peak.get() = ordinary_peak; }

    // Render each design exactly once after real pressure and reclamation. The row maps share the same
    // deduplicated table, so opening or switching never calls into Slint.
    let pixels = &mut cache.pixels;
    let mut ready = [false; 3];
    for kind in [Card::About, Card::Shortcuts, Card::Display] {
        let before = pixels.distinct;
        pixels.kind = kind;
        pixels.next = 0;
        pixels.valid = true;
        screen.set_mode(kind.index() as i32);
        window.request_redraw();
        window.draw_if_needed(|renderer| { renderer.render_by_line(&mut *pixels); });
        if pixels.valid && pixels.next == HEIGHT {
            ready[kind.index()] = true;
        } else {
            // The other card may still use any rows populated before this pass.
            pixels.distinct = before;
        }
    }
    screen.hide().ok()?;
    cache.ready = ready;
    Some(())
}

/// Return one pressure receipt only after a real committed frame.
pub fn take_pressure() -> Option<PressureReceipt> {
    let cache = unsafe { &mut *core::ptr::addr_of_mut!(CARD) };
    cache.pressure.take()
}

pub fn peak() -> usize {
    let peak = unsafe { *ALLOC.peak.get() };
    if peak == COLD_HEAP { 0 } else { peak }
}

fn retained() -> usize {
    unsafe { &*ALLOC.heap.get() }.used()
}

/// Share one adapter, reclaiming arena, and scanline cache across all cards.
/// Subsequent card visits only select a pre-rendered row map.
pub fn prepare(request: Option<Card>) -> [Option<Event>; 2] {
    // Only the compositor calls this, between row passes, without re-entry.
    let cache = unsafe { &mut *core::ptr::addr_of_mut!(CARD) };
    if request == cache.requested { return [None, None]; }
    cache.requested = request;
    let closed = cache.visible.take().map(|kind| (kind, State::Closed, retained()));
    let Some(kind) = request else { return [closed, None]; };
    if !cache.initialized {
        cache.initialized = true;
        unsafe {
            (&mut *ALLOC.heap.get()).init(ARENA.0.get().cast(), HEAP_BYTES);
            *ALLOC.peak.get() = 0;
        };
        let _ = initialize_cards(cache);
    }
    if !cache.ready[kind.index()] {
        return [closed, Some((kind, State::Fallback, retained()))];
    }
    cache.visible = Some(kind);
    [closed, Some((kind, State::Open, retained()))]
}

pub fn draw_row(kind: Card, y: usize, target: &mut [u32], color: impl Fn(u32, u32, u32) -> u32) -> bool {
    // Render never mutates the cache while a row is being read.
    let card = unsafe { &*core::ptr::addr_of!(CARD) };
    if card.visible != Some(kind) || y >= HEIGHT || target.len() != WIDTH { return false; }
    let slot = usize::from(card.pixels.row_slot[kind.index()][y]);
    let Some(row) = card.pixels.rows[..card.pixels.distinct].get(slot) else { return false; };
    row.paint(target, |rgb| {
        let r = u32::from(rgb >> 11);
        let g = u32::from((rgb >> 5) & 63);
        let b = u32::from(rgb & 31);
        color((r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2))
    })
}
