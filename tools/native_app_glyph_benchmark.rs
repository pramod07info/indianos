//! Same production retained client renderer before and after row lookup change.
//! Host-only; each iteration measures actual damage scanlines and retains an
//! exact full-pixel checksum, not a QEMU or system-wide speed estimate.
#![allow(dead_code)]
#[path="../rust/kernel_core/src/gui_protocol.rs"] mod gui_protocol;
#[path="../rust/kernel_core/src/pixel_protocol.rs"] mod pixel_protocol;
#[path="../userland/rust/src/ui/shared/desktop_pixels.rs"] mod raster;
use gui_protocol::{FILL,TEXT};
use raster::{State,Dirty};
use std::{hint::black_box,time::Instant};
fn command(op:u32,x:u16,y:u16,w:u16,h:u16,color:u32,text:&[u8])->[u8;64]{
 let mut b=[0u8;64];b[..4].copy_from_slice(b"R29U");b[4..8].copy_from_slice(&1u32.to_le_bytes());
 b[8..12].copy_from_slice(&2u32.to_le_bytes());b[12..16].copy_from_slice(&op.to_le_bytes());
 for(at,value)in [(16,x),(18,y),(20,w),(22,h)]{b[at..at+2].copy_from_slice(&value.to_le_bytes());}
 b[24..28].copy_from_slice(&color.to_le_bytes());b[32..32+text.len()].copy_from_slice(text);b
}
fn main(){
 for (name,doc,highlight) in [("legacy",false,false),("document",true,false),("selected",true,true)]{
  let mut state=State::new(2);
  assert!(state.prepare(&command(FILL,0,0,320,200,0x141e34,b"")).is_some());
  for (index,text) in [b"AbcDefGHijKLmNoPqRstUv".as_slice(),b"wXyZ 1234567890 !@#$%",b"\x26*()-_+=[]{}|:;<>?,./",b"Native notes field"].iter().enumerate(){
   let y=[123,143,162,181][index];let cmd=command(TEXT,24,y,270,14,0xffffff,text);
   if doc&&index<3{
    let mask=if highlight&&index==1{0x3ffe}else{0};
    assert!(state.prepare_document_highlight(&cmd,mask).is_some());
   }else{assert!(state.prepare(&cmd).is_some());}
  }
  let dirty=Dirty{x:24,y:123,width:270,height:72};let mut canvas=vec![0u32;320*200];
  let mut digest=0u64;let start=Instant::now();
  for i in 0..2000usize{
   assert!(state.raster_canvas(dirty,black_box(&mut canvas),320));
   digest=digest.rotate_left(7)^u64::from(canvas[123*320+24+(i*17)%(72*320-24)]);
  }
  let elapsed=start.elapsed().as_micros();
  for &p in &canvas{digest=digest.wrapping_mul(16777619)^u64::from(p);}
  println!("{name} {} {elapsed}",black_box(digest));
 }
}
