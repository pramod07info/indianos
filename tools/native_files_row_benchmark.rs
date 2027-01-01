//! Explicit host microbenchmark of production native Reader navigation.
//! Compile the same source against two revisions with an identical rustc
//! profile; compare the deterministic checksum before interpreting timings.
//! This is not a QEMU or physical device performance claim.
#![allow(dead_code,unused_imports)]
#[path="../userland/rust/src/ui/files/files_browser.rs"] mod files_browser;
#[path="../userland/rust/src/ui/terminal/terminal_fs.rs"] mod terminal_fs;
use files_browser::reader::{Reader,JumpUnit};
use std::{hint::black_box,time::Instant};
fn main(){
    let mut mixed=[b'x';128];for i in (6..128).step_by(7){mixed[i]=b'\n';}
    let dense=[b'\n';128];let wide=[b'w';128];let binary:[u8;128]=core::array::from_fn(|i|i as u8);
    for (name,bytes) in [("dense",dense.as_slice()),("wide",wide.as_slice()),("mixed",mixed.as_slice()),("hex",binary.as_slice())]{
        let mut reader=Reader::new();reader.load(black_box(bytes),false);
        let (_,count)=reader.spans();let start=Instant::now();let mut checksum=0u64;
        for i in 0..40_000usize{
            reader.move_by(if i%31==0{-128}else{1});
            let selected=black_box(reader.selected_offset());
            reader.set_page_scope(true);let page=reader.tools.page_scope.unwrap();
            reader.choose_jump(JumpUnit::Row);
            let rank=1+(i%count);
            for d in rank.to_string().bytes(){reader.digit(d);}
            let target=black_box(reader.jump_target().unwrap());
            checksum=checksum.wrapping_add((selected*257+usize::from(page.start)*17+usize::from(page.end)*7+target)as u64);
        }
        println!("{name} {} {}",checksum,start.elapsed().as_micros());
    }
}
