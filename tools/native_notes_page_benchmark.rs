//! Host-only paired benchmark of actual native multiline Notes interaction.
//! Compare identical source built against a pinned baseline and candidate.
//! Deterministic checksums cover every emitted field and selection mask.
#![allow(dead_code,unused_imports)]
#[path="../userland/rust/src/ui/terminal/terminal_fs.rs"]
mod terminal_fs;
#[path="../userland/rust/src/ui/notes/long_document/mod.rs"]
mod long_document;
use long_document::{Name,editor::{Action,LargeEditor}};
use std::{hint::black_box,time::Instant};

fn record(e:&LargeEditor,digest:&mut u64){
    for field in e.fields(){
        *digest=digest.wrapping_mul(16777619)^(field.len() as u64);
        for &byte in field{*digest=digest.wrapping_mul(16777619)^u64::from(byte);}
    }
    for mask in e.selection_masks(){*digest=digest.wrapping_mul(16777619)^u64::from(mask);}
}
fn main(){
    let dense=[b'\n';256];let wide=[b'W';256];
    let mut mixed=[b'm';256];for index in (7..256).step_by(8){mixed[index]=b'\n';}
    let name=Name::parse(b"draft").unwrap();
    for (label,body) in [("dense",&dense[..]),("wide",&wide[..]),("mixed",&mixed[..])]{
        let mut editor=LargeEditor::open_large(name,true,black_box(body)).unwrap();
        let start=Instant::now();let mut digest=0u64;
        for _ in 0..1500{
            // Read-only selection, vertical moves and exact pointer cell;
            // Tab returns to Tools and then to Edit.
            for key in [0x10,b's',0x0e,0x0e,0x10]{
                assert_eq!(editor.key(black_box(key)),Action::Paint);record(&editor,&mut digest);
            }
            assert!(editor.pointer_cell(1,1));record(&editor,&mut digest);
            for key in [b'\t',b'\t',b'\n',0x0e,0x10,b'\t']{
                assert_eq!(editor.key(black_box(key)),Action::Paint);record(&editor,&mut digest);
            }
            assert_eq!(editor.bytes(),body);
        }
        println!("{label} {} {}",black_box(digest),start.elapsed().as_micros());
    }
}
