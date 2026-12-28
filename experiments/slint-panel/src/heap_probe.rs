//! Bounded, fallible allocation-pressure probe for the disposable PID2 lab.
//! This does not deliberately panic or change the ordinary desktop allocator.
use core::{alloc::{GlobalAlloc, Layout}, ptr};

const BLOCK: usize = 4096;
const SLOTS: usize = 16;
const LAYOUT: Layout = match Layout::from_size_align(BLOCK, 16) {
    Ok(layout) => layout,
    Err(_) => panic!("invalid probe layout"),
};

/// Allocate at most 16 held blocks from the 64 KiB lab arena and require a
/// real failed allocation. Free every successful block even on validation
/// failure, preserving the live application's original heap occupancy.
/// The caller must provide an exclusive allocator and its exact used count.
pub fn exhaust_and_recover(allocator: &impl GlobalAlloc, used: impl Fn() -> usize) -> bool {
    let before = used();
    let mut held = [ptr::null_mut::<u8>(); SLOTS];
    let mut count = 0;
    let mut rejected = false;
    let mut intact = true;
    // Safety: each allocation uses LAYOUT; no pointers escape, and every
    // successful pointer is returned once with that same layout.
    unsafe {
        for slot in &mut held {
            let p = allocator.alloc(LAYOUT);
            if p.is_null() {
                rejected = true;
                break;
            }
            *slot = p;
            // Endpoints are distinct across blocks and cannot overlap live
            // Slint allocations if the underlying allocator is correct.
            p.write_volatile(0x80 | count as u8);
            p.add(BLOCK - 1).write_volatile(0x40 | count as u8);
            count += 1;
        }
        if !rejected {
            // A full arena must reject one additional block. Never retain
            // more than the configured sixteen blocks.
            let extra = allocator.alloc(LAYOUT);
            rejected = extra.is_null();
            if !rejected { allocator.dealloc(extra, LAYOUT); }
        }
        for (index, &p) in held[..count].iter().enumerate() {
            intact &= p.read_volatile() == (0x80 | index as u8);
            intact &= p.add(BLOCK - 1).read_volatile() == (0x40 | index as u8);
        }
        for &p in held[..count].iter().rev() { allocator.dealloc(p, LAYOUT); }
        let reclaimed = used() == before;
        let retry = allocator.alloc(LAYOUT);
        let recovered = !retry.is_null();
        if recovered { allocator.dealloc(retry, LAYOUT); }
        count > 0 && rejected && intact && reclaimed && recovered && used() == before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{alloc::System, cell::Cell};

    // Test probe behavior independently of guest scheduling. The actual
    // linked-list allocator is exercised by the guest, not this test double.
    struct Bounded {
        limit: usize,
        used: Cell<usize>,
        failures: Cell<usize>,
        allocs: Cell<usize>,
        frees: Cell<usize>,
        reject_retry: bool,
    }
    unsafe impl GlobalAlloc for Bounded {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if self.used.get() + layout.size() > self.limit ||
                self.reject_retry && self.failures.get() != 0 {
                self.failures.set(self.failures.get() + 1);
                return ptr::null_mut();
            }
            let p = unsafe { System.alloc(layout) };
            if !p.is_null() {
                self.used.set(self.used.get() + layout.size());
                self.allocs.set(self.allocs.get() + 1);
            }
            p
        }
        unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
            unsafe { System.dealloc(p, layout) };
            self.used.set(self.used.get() - layout.size());
            self.frees.set(self.frees.get() + 1);
        }
    }
    fn bounded(limit: usize, used: usize, reject_retry: bool) -> Bounded {
        Bounded { limit, used: Cell::new(used), failures: Cell::new(0),
            allocs: Cell::new(0), frees: Cell::new(0), reject_retry }
    }
    #[test]
    fn live_allocations_survive_exhaustion_and_retry() {
        let a = bounded(16 * BLOCK, 3 * BLOCK, false);
        assert!(exhaust_and_recover(&a, || a.used.get()));
        assert_eq!(a.used.get(), 3 * BLOCK);
        assert_eq!(a.failures.get(), 1);
        assert_eq!(a.allocs.get(), 14); // 13 held, one retry.
        assert_eq!(a.allocs.get(), a.frees.get());
    }
    #[test]
    fn exact_capacity_requires_failed_extra_attempt() {
        let a = bounded(16 * BLOCK, 0, false);
        assert!(exhaust_and_recover(&a, || a.used.get()));
        assert_eq!(a.failures.get(), 1);
        assert_eq!(a.allocs.get(), 17);
        assert_eq!(a.allocs.get(), a.frees.get());
    }
    #[test]
    fn implausibly_large_arena_does_not_pass_and_stays_bounded() {
        let a = bounded(32 * BLOCK, 0, false);
        assert!(!exhaust_and_recover(&a, || a.used.get()));
        assert_eq!(a.allocs.get(), 18);
        assert_eq!(a.allocs.get(), a.frees.get());
        assert_eq!(a.used.get(), 0);
    }
    #[test]
    fn initial_rejection_or_failed_retry_cannot_pass() {
        let full = bounded(BLOCK, BLOCK, false);
        assert!(!exhaust_and_recover(&full, || full.used.get()));
        assert_eq!(full.used.get(), BLOCK);
        let a = bounded(4 * BLOCK, BLOCK, true);
        assert!(!exhaust_and_recover(&a, || a.used.get()));
        assert_eq!(a.allocs.get(), a.frees.get());
        assert_eq!(a.used.get(), BLOCK);
    }
}
