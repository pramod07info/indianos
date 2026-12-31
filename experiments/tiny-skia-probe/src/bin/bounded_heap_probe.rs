//! Host execution of the same pinned heap implementation used by the opt-in
//! Slint pilot. No IndianOS process, timer, framebuffer, or kernel authority.
use indianos_tiny_skia_probe::{candidate_rect,candidate_rounded,scalar_rect,BYTES};
use std::{alloc::{GlobalAlloc,Layout,System},cell::UnsafeCell,hint::black_box,ptr::NonNull,sync::atomic::{AtomicBool,Ordering::Relaxed}};

const ARENA_BYTES:usize=32*1024;
#[repr(align(4096))]
struct Arena(UnsafeCell<[u8;ARENA_BYTES]>);
unsafe impl Sync for Arena {}
static ARENA:Arena=Arena(UnsafeCell::new([0;ARENA_BYTES]));

struct Allocator { heap:UnsafeCell<linked_list_allocator::Heap>, peak:UnsafeCell<usize> }
// This isolated host driver launches no other threads; only the draw call
// executes while the alternate allocator is active. All startup and output
// allocations use System. Every arena allocation is released before return.
unsafe impl Sync for Allocator {}
static ACTIVE:AtomicBool=AtomicBool::new(false);
#[global_allocator]
static ALLOCATOR:Allocator=Allocator{heap:UnsafeCell::new(linked_list_allocator::Heap::empty()),peak:UnsafeCell::new(0)};

unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self,layout:Layout)->*mut u8 {
        if !ACTIVE.load(Relaxed){return unsafe{System.alloc(layout)};}
        let heap=unsafe{&mut *self.heap.get()};
        let Ok(pointer)=heap.allocate_first_fit(layout) else {return core::ptr::null_mut();};
        let peak=unsafe{&mut *self.peak.get()};
        *peak=(*peak).max(heap.used());
        pointer.as_ptr()
    }
    unsafe fn dealloc(&self,pointer:*mut u8,layout:Layout){
        let start=ARENA.0.get().cast::<u8>() as usize;
        if (start..start+ARENA_BYTES).contains(&(pointer as usize)){
            if let Some(pointer)=NonNull::new(pointer){
                unsafe{(&mut *self.heap.get()).deallocate(pointer,layout);}
            }
        }else{
            unsafe{System.dealloc(pointer,layout);}
        }
    }
}

fn main(){
    const ITERATIONS:usize=300;
    // Buffer and output belong to the host allocator; the candidate's
    // temporary path allocations alone exercise the bounded arena.
    let mut pixels=vec![0;BYTES];
    unsafe{(&mut *ALLOCATOR.heap.get()).init(ARENA.0.get().cast::<u8>(),ARENA_BYTES);}
    let methods:[(&str,fn(&mut [u8])->bool);3]=[
        ("scalar_rect",scalar_rect),("candidate_rect",candidate_rect),("candidate_rounded",candidate_rounded)
    ];
    for (name,draw) in methods {
        unsafe{*ALLOCATOR.peak.get()=0;}
        for _ in 0..ITERATIONS{
            pixels.fill(0);
            ACTIVE.store(true,Relaxed);
            let ok=draw(black_box(&mut pixels));
            ACTIVE.store(false,Relaxed);
            assert!(ok);
            assert_eq!(unsafe{(&*ALLOCATOR.heap.get()).used()},0,"retained arena occupancy for {name}");
        }
        let peak=unsafe{*ALLOCATOR.peak.get()};
        let free=unsafe{(&*ALLOCATOR.heap.get()).free()};
        println!("method={name} frames={ITERATIONS} caller_buffer_bytes={BYTES} arena_bytes={ARENA_BYTES} peak_used_bytes={peak} final_used_bytes=0 final_free_bytes={free}");
    }
}
