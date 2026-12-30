//! Host-only requested-byte allocation observations; does not prove the
//! IndianOS guest allocator or reserve a production memory budget.
use indianos_tiny_skia_probe::{candidate_rect,candidate_rounded,scalar_rect,BYTES};
use std::{alloc::{GlobalAlloc,Layout,System},hint::black_box,sync::atomic::{AtomicUsize,Ordering::Relaxed}};

struct Counted;
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static ALLOCS:AtomicUsize=AtomicUsize::new(0);
static FREES:AtomicUsize=AtomicUsize::new(0);

// Delegate every allocation to the real host allocator. Requested live
// bytes are not allocator metadata, physical RSS, or a guest heap limit.
// GlobalAlloc's default realloc uses the counted alloc/copy/dealloc path.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self,layout:Layout)->*mut u8 {
        let pointer=unsafe{System.alloc(layout)};
        if !pointer.is_null(){
            let live=LIVE.fetch_add(layout.size(),Relaxed)+layout.size();
            PEAK.fetch_max(live,Relaxed);
            ALLOCS.fetch_add(1,Relaxed);
        }
        pointer
    }
    unsafe fn dealloc(&self,pointer:*mut u8,layout:Layout){
        LIVE.fetch_sub(layout.size(),Relaxed);
        FREES.fetch_add(1,Relaxed);
        unsafe{System.dealloc(pointer,layout)};
    }
}
#[global_allocator]
static ALLOCATOR:Counted=Counted;

fn main(){
    const ITERATIONS:usize=300;
    // The caller-owned fixed raster buffer is explicitly excluded from
    // temporary drawing heap observations.
    let mut pixels=vec![0;BYTES];
    let methods:[(&str,fn(&mut [u8])->bool);3]=[
        ("scalar_rect",scalar_rect),("candidate_rect",candidate_rect),("candidate_rounded",candidate_rounded)
    ];
    for (name,draw) in methods{
        let baseline=LIVE.load(Relaxed);
        let before_alloc=ALLOCS.load(Relaxed);
        let before_free=FREES.load(Relaxed);
        PEAK.store(baseline,Relaxed);
        for _ in 0..ITERATIONS{
            pixels.fill(0);
            assert!(draw(black_box(&mut pixels)));
            black_box(&pixels);
            assert_eq!(LIVE.load(Relaxed),baseline,"temporary allocations survived draw {name}");
        }
        let peak=PEAK.load(Relaxed)-baseline;
        let calls=ALLOCS.load(Relaxed)-before_alloc;
        let frees=FREES.load(Relaxed)-before_free;
        assert_eq!(calls,frees,"unbalanced allocation count for {name}");
        println!("method={name} frames={ITERATIONS} caller_buffer_bytes={BYTES} temporary_peak_requested_bytes={peak} alloc_calls={calls} free_calls={frees} retained_requested_bytes=0");
    }
}
