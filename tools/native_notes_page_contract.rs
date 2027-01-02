//! Exact page and selection receipts from the actual native editor.
//! Unlike the nonempty navigation receipt, page rows may legitimately be
//! empty. Store their exact lengths, document-face bits and selection masks.
#![allow(dead_code,unused_imports)]
#[path="../userland/rust/src/ui/terminal/terminal_fs.rs"] mod terminal_fs;
#[path="../userland/rust/src/ui/notes/long_document/mod.rs"] mod long_document;
use long_document::{Name,editor::{Action,LargeEditor}};
use std::io::{self,Write};
fn emit(out:&mut impl Write,e:&LargeEditor)->io::Result<()>{
    for f in e.fields(){assert!(f.len()<=22&&f.iter().all(|&b|(32..=126).contains(&b)));out.write_all(&[f.len() as u8])?;out.write_all(f)?;}
    let face=e.document_rows().into_iter().enumerate().fold(0u8,|mask,(i,on)|mask|(u8::from(on)<<i));
    out.write_all(&[face])?;
    for mask in e.selection_masks(){out.write_all(&mask.to_le_bytes())?;}
    Ok(())
}
fn paint(e:&mut LargeEditor,key:u8){assert_eq!(e.key(key),Action::Paint);}
fn journey(out:&mut impl Write,mut e:LargeEditor,body:&[u8],rows:usize)->io::Result<usize>{
    let mut count=0;
    let mut frame=|e:&LargeEditor|{assert_eq!(e.bytes(),body);count+=1;emit(out,e)};
    // Inspect every page, including a terminal empty line, and the bounded
    // last-page no-op. No physical save confirmation is ever issued.
    paint(&mut e,b'\n');frame(&e)?;
    for _ in 0..rows.div_ceil(2){paint(&mut e,0x0e);frame(&e)?;}
    for _ in 0..rows.div_ceil(2){paint(&mut e,0x10);frame(&e)?;}
    paint(&mut e,b'\t');frame(&e)?;
    paint(&mut e,0x10);paint(&mut e,b's');frame(&e)?;
    for _ in 0..rows+1{paint(&mut e,0x0e);frame(&e)?;}
    for _ in 0..rows+1{paint(&mut e,0x10);frame(&e)?;}
    assert!(e.pointer_cell(1,1));frame(&e)?;
    // Whole-document selection on every dense, wide and mixed fixture.
    paint(&mut e,b'a');frame(&e)?;
    paint(&mut e,b'\t');frame(&e)?;paint(&mut e,b'\t');frame(&e)?;
    Ok(count)
}
fn word_and_replace(out:&mut impl Write,name:Name)->io::Result<usize>{
    let body=b"alpha beta\n gamma";
    let mut e=LargeEditor::open_large(name,false,body).unwrap();
    let mut count=0;
    let mut frame=|e:&LargeEditor|{count+=1;emit(out,e)};
    paint(&mut e,0x10);paint(&mut e,b'g');frame(&e)?;
    paint(&mut e,b'w');frame(&e)?;paint(&mut e,b'w');frame(&e)?;
    paint(&mut e,b'b');frame(&e)?;paint(&mut e,b'\t');frame(&e)?;
    assert_eq!(e.bytes(),body);
    paint(&mut e,b's');for _ in 0..5{paint(&mut e,b'r');}frame(&e)?;
    paint(&mut e,b'c');frame(&e)?;
    paint(&mut e,b's');for _ in 0..6{paint(&mut e,b'r');}frame(&e)?;
    paint(&mut e,b'p');assert_eq!(e.bytes(),b"alphaalpha gamma");frame(&e)?;
    paint(&mut e,b'u');assert_eq!(e.bytes(),body);frame(&e)?;
    Ok(count)
}
fn main()->io::Result<()>{
    let name=Name::parse(b"draft").unwrap();let mut out=io::BufWriter::new(io::stdout().lock());
    let dense=[b'\n';256];let wide=[b'W';256];let mut mixed=[b'm';256];
    for i in (7..256).step_by(8){mixed[i]=b'\n';}
    let mut count=0;
    for (body,rows) in [(&dense[..],257),(&wide[..],13),(&mixed[..],33),(b"abcdefghijklmnopqrst\nsecond  \n".as_slice(),3)]{
        count+=journey(&mut out,LargeEditor::open_large(name,true,body).unwrap(),body,rows)?;
    }
    count+=word_and_replace(&mut out,name)?;
    out.flush()?;eprintln!("{count} exact native Notes page/selection records");Ok(())
}
