//! Deterministic native PID2 field oracle for host profile comparison.
//! This exercises the production read-only model/field renderer, not QEMU.
#![allow(dead_code,unused_imports)]
#[path="../userland/rust/src/ui/files/files_browser.rs"]
mod files_browser;
#[path="../userland/rust/src/ui/files/files_browser_view.rs"]
mod files_browser_view;
#[path="../userland/rust/src/ui/terminal/terminal_fs.rs"]
mod terminal_fs;
use files_browser::{Browser,Scope};
use files_browser_view::{Field,ListingStatus,Page,extra_fields};
use std::io::{self,Write};
fn emit(out:&mut impl Write, fields:[Field;files_browser_view::FIELD_ROWS.len()])->io::Result<()> {
 for field in fields {
  let b=field.bytes();
  out.write_all(&[b.len()as u8])?;
  out.write_all(b)?;
 }
 Ok(())
}
fn main()->io::Result<()> {
 let mut out=io::BufWriter::new(io::stdout().lock());
 let fixture=b"f:file2\nf:file10\nf:Alpha.TXT\nd:docs\nf:z\n";
 let mut count=0u32;
 for order in 0..9 { for scope in [Scope::All,Scope::Files,Scope::Folders] {
  for matching in 0..4 {for query in [b"".as_slice(),b"file",b"TXT",b"docs",b"missing"] {
   let mut b=Browser::new();let st=ListingStatus::refresh(&mut b,fixture);
   assert!(st==ListingStatus::Ready);
   b.remember();b.toggle_shortlist();b.save_view();
   for _ in 0..order {b.cycle_order();}
   for _ in 0..matching {b.cycle_matching();}
   b.set_scope(scope);
   for &key in query {b.filter_key(key);}
   for delta in [0,1,2,-1,-4]{
    b.move_by(delta);
    for edit in [false,true]{
     emit(&mut out,files_browser_view::fields(&b,st,edit,b" "))?;
     count+=1;
    }
    emit(&mut out,extra_fields::render(&b,Page::Details))?;count+=1;
    emit(&mut out,files_browser_view::overview_fields(&b,st))?;count+=1;
    for page in 0..3 {emit(&mut out,files_browser_view::sort_mode_fields(&b,st,page))?;count+=1;}
    emit(&mut out,files_browser_view::bookmark_fields(&b,st,b" "))?;count+=1;
    emit(&mut out,files_browser_view::shortlist_fields(&b,st,b" "))?;count+=1;
    emit(&mut out,files_browser_view::saved_view_fields(&b,st,b" "))?;count+=1;
    emit(&mut out,files_browser_view::saved_view_preview_fields(&b,st))?;count+=1;
    emit(&mut out,files_browser_view::saved_view_criteria_fields(&b))?;count+=1;
    emit(&mut out,files_browser_view::saved_view_impact_fields(&b,st))?;count+=1;
   }
   // Exact retained saved view, then potentially stale selections.
   let _=b.apply_view();
   emit(&mut out,files_browser_view::fields(&b,st,false,b" "))?;count+=1;
   let st=ListingStatus::refresh(&mut b,b"f:../bad\n");
   assert!(st==ListingStatus::Unavailable);
   emit(&mut out,files_browser_view::fields(&b,st,false,b" "))?;count+=1;
  }}
 }}
 out.flush()?;
 eprintln!("{count} native Files field sets");
 Ok(())
}
