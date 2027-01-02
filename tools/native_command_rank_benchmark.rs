//! Host-only exact native command palette interaction benchmark.
//! The same source is compiled against the baseline and candidate; a
//! checksum covers complete ordered routes, query and page state.
#![allow(dead_code)]
#[path="../userland/rust/src/ui/shell/shell_action_index.rs"] mod palette;
use palette::{Palette,Refine};
use std::{hint::black_box,time::Instant};
fn record(p:&Palette,digest:&mut u64){
    for &byte in p.query().iter().chain(p.page_status().iter()){
        *digest=digest.wrapping_mul(16777619)^u64::from(byte);
    }
    for slot in 0..4{
        if let Some(command)=p.item(slot){
            // Label, category and target identity are the real route metadata.
            for &byte in command.label.iter().chain(command.category){
                *digest=digest.wrapping_mul(16777619)^u64::from(byte);
            }
            *digest=digest.wrapping_mul(16777619)^(command.target as u64);
        }else{*digest=digest.wrapping_mul(16777619)^255;}
    }
}
fn main(){
    println!("palette_size {}",std::mem::size_of::<Palette>());
    for (name,query) in [("broad",b"VIEW".as_slice()),("alias",b"WORK AREA USAGE"),("missing",b"NO SUCH VIEW"),("app",b"TERMINAL")]{
        let start=Instant::now();let mut digest=0u64;
        for _ in 0..300 {
            let mut p=Palette::new();record(&p,&mut digest);
            for &key in black_box(query){p.key(key);record(&p,&mut digest);}
            for rule in [Refine::Scope,Refine::Match,Refine::Alias,Refine::RecoverRules,Refine::Reset,Refine::Sort,Refine::Last,Refine::First]{
                p.refine(rule);record(&p,&mut digest);
            }
            p.key(0);record(&p,&mut digest);p.refine(Refine::UndoClear);record(&p,&mut digest);
        }
        println!("{name} {} {}",black_box(digest),start.elapsed().as_micros());
    }
}
