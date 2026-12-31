//! Link-only diagnostic for the existing x86_64 freestanding target.
//! Never included in a boot image or assigned a production PID/canvas.
#![cfg_attr(target_os="none",no_std)]
#![cfg_attr(target_os="none",no_main)]

#[cfg(not(target_os="none"))]
fn main(){
    eprintln!("This diagnostic is for freestanding ELF link inspection only.");
}

#[cfg(target_os="none")]
mod target {
    use core::{alloc::{GlobalAlloc,Layout},arch::asm,cell::UnsafeCell,ptr::NonNull};
    #[cfg(not(feature="tile-link"))]
    use indianos_tiny_skia_probe::{candidate_rect,candidate_rounded,BYTES as RASTER_BYTES,WIDTH as RASTER_WIDTH};
    #[cfg(feature="tile-link")]
    use indianos_tiny_skia_probe::{candidate_rect_tile as candidate_rect,candidate_rounded_tile as candidate_rounded,TILE_BYTES as RASTER_BYTES,TILE_WIDTH as RASTER_WIDTH};
    const ARENA_BYTES:usize=32*1024;
    #[repr(align(4096))]
    struct Arena(UnsafeCell<[u8;ARENA_BYTES]>);
    #[repr(align(4096))]
    struct Raster(UnsafeCell<[u8;RASTER_BYTES]>);
    unsafe impl Sync for Arena {}
    unsafe impl Sync for Raster {}
    static ARENA:Arena=Arena(UnsafeCell::new([0;ARENA_BYTES]));
    static RASTER:Raster=Raster(UnsafeCell::new([0;RASTER_BYTES]));

    struct Allocator{heap:UnsafeCell<linked_list_allocator::Heap>}
    // Single entry point, no threads, handlers, window registration or input.
    unsafe impl Sync for Allocator {}
    #[global_allocator]
    static ALLOCATOR:Allocator=Allocator{heap:UnsafeCell::new(linked_list_allocator::Heap::empty())};
    unsafe impl GlobalAlloc for Allocator{
        unsafe fn alloc(&self,layout:Layout)->*mut u8{
            unsafe{(&mut *self.heap.get()).allocate_first_fit(layout)}
                .map_or(core::ptr::null_mut(),|p|p.as_ptr())
        }
        unsafe fn dealloc(&self,pointer:*mut u8,layout:Layout){
            if let Some(pointer)=NonNull::new(pointer){
                unsafe{(&mut *self.heap.get()).deallocate(pointer,layout);}
            }
        }
    }

    // Existing native process exit ABI (not a Linux host system call).
    // No window, pixel upload, device, file, or raw-input requests.
    fn exit(status:u64)->!{
        let _returned:u64;
        unsafe{asm!("int 0x80",inlateout("rax") 2u64=>_returned,in("rdi") status,in("rsi") 0u64,options(nostack));}
        loop{core::hint::spin_loop();}
    }
    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo<'_>)->!{exit(125)}

    #[no_mangle]
    pub extern "C" fn _start()->!{
        unsafe{(&mut *ALLOCATOR.heap.get()).init(ARENA.0.get().cast::<u8>(),ARENA_BYTES);}
        let pixels=unsafe{&mut *RASTER.0.get()};
        if !candidate_rect(pixels){exit(1);}
        #[cfg(not(feature="tile-link"))]
        let inside=((60*RASTER_WIDTH+60)*4) as usize;
        #[cfg(feature="tile-link")]
        let inside=((20*RASTER_WIDTH+20)*4) as usize;
        if pixels[inside..inside+4]!=[38,53,80,255]{exit(2);}
        pixels.fill(0);
        if !candidate_rounded(pixels){exit(3);}
        if pixels[inside..inside+4]!=[38,53,80,255]||pixels[0..4]!=[0,0,0,0]{exit(4);}
        #[cfg(feature="tile-flatten-link")]
        {
            use indianos_tiny_skia_probe::{flatten::flatten_row,TILE_WIDTH};
            let background=[[77,88,99];TILE_WIDTH as usize];
            let mut row=[[0;3];TILE_WIDTH as usize];
            for (i,source) in pixels.chunks_exact(TILE_WIDTH as usize*4).enumerate(){
                if flatten_row(source,&background,&mut row).is_err(){exit(6);}
                if i==0&&row!=background{exit(7);}
                if i==20&&row[20]!=[38,53,80]{exit(8);}
            }
        }
        if unsafe{(&*ALLOCATOR.heap.get()).used()}!=0{exit(5);}
        exit(0)
    }
}
