//! Host-only benchmark of actual Manager control paths, not render/guest latency.
#![allow(dead_code)]
#[path="../userland/rust/src/ui/shell/desktop_window.rs"] mod policy;
use policy::Manager;
use std::{hint::black_box,time::Instant};
fn manager(w:u16,h:u16)->Manager {
    let mut b=[0;64];b[..4].copy_from_slice(b"IWM1");
    b[4..8].copy_from_slice(&1u32.to_le_bytes());
    b[8..10].copy_from_slice(&w.to_le_bytes());
    b[10..12].copy_from_slice(&h.to_le_bytes());b[12]=1;
    let (ww,wh,tx,ty)=if w==640{(338,294,266,121)}else{(627,400,617,335)};
    for (at,x,y) in [(16,45u16,75u16),(32,tx,ty)]{
        for (off,v) in [(0,x),(2,y),(4,ww),(6,wh)] {b[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}
        b[at+8]=1;
    }
    b[48..50].copy_from_slice(&(w/2).to_le_bytes());
    b[50..52].copy_from_slice(&(h/2).to_le_bytes());
    Manager::new(&b).expect("valid host fixture")
}
fn key(m:&mut Manager,byte:u8){m.control(&[b'K',byte]).expect("admitted host desktop key");}
fn query(m:&mut Manager,text:&[u8]){
    for &byte in text{m.control(&[b'Q',byte]).expect("admitted host desktop query");}
}
fn pointer(m:&mut Manager,x:u16,y:u16,buttons:u8){
    let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
    m.control(&[b'M',a,b,c,d,buttons]).expect("admitted host desktop pointer");
}
fn click(m:&mut Manager,x:u16,y:u16){pointer(m,x,y,1);pointer(m,x,y,0);}

fn main(){
    println!("manager_size {}",std::mem::size_of::<Manager>());
    for (w,h) in [(640u16,480u16),(1280,800)]{
        for (name,modal) in [("motion",false),("modal",true)]{
            let mut m=manager(w,h);
            if modal{key(&mut m,b'a');key(&mut m,b's');}
            let start=Instant::now();let mut digest=0u64;
            for i in 0..120_000u32{
                let x=((i*17)%u32::from(w)) as u16;
                let y=((i*29)%u32::from(h)) as u16;
                let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();
                let front=m.control(black_box(&[b'M',xl,xh,yl,yh,0])).expect("valid released motion");
                let frame=black_box(m.wire());
                digest=digest.rotate_left(5)^u64::from(front)^u64::from(u32::from_le_bytes(frame[48..52].try_into().unwrap()));
            }
            println!("{name}-{w} {} {}",black_box(digest),start.elapsed().as_micros());
        }
    }
}
