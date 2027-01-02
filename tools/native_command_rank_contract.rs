//! Exact host receipts from the real bounded native command palette.
//! Compare the entire emitted sequence; no guest or app execution claim.
#![allow(dead_code)]
#[path="../userland/rust/src/ui/shell/shell_action_index.rs"] mod palette;
use palette::{Palette,Refine};
use std::io::{self,Write};
fn text(bytes:&[u8])->&str{std::str::from_utf8(bytes).unwrap()}
fn main()->io::Result<()>{
 let mut out=io::BufWriter::new(io::stdout().lock());let mut sets=0usize;
 for query in [b"".as_slice(),b"OPEN",b"FILE",b"CONSOLE",b"APP",b"VIEW",b"WORK AREA USAGE",b"FREE AREA",
             b"STYLE WORKSHOP",b"JOURNAL",b"NO SUCH VIEW",b"TERMINAL SHELL",b"  CONVERTER ",b"DISPLAY",
             b"12345678901234567"]{
  for scope in 0..3{for matching in 0..3{for sort in 0..3{for aliases in [true,false]{
   let mut p=Palette::new();for &b in query{p.key(b);}
   for _ in 0..scope{p.refine(Refine::Scope);}for _ in 0..matching{p.refine(Refine::Match);}
   for _ in 0..sort{p.refine(Refine::Sort);}if !aliases{p.refine(Refine::Alias);}
   writeln!(out,"Q|{}|{scope}|{matching}|{sort}|{}|{}|{}",text(p.query()),u8::from(aliases),u8::from(p.rejected()),p.count())?;
   for action in [Refine::Scope,Refine::Match,Refine::Alias]{
    match p.next_rule_preview(action){Some(v)=>writeln!(out,"NEXT|{}",text(&v))?,None=>writeln!(out,"NEXT|NONE")?}
   }
   match p.relaxation(){Some(r)=>writeln!(out,"RELAX|{}|{}",text(r.label()),text(&r.count_label()))?,None=>writeln!(out,"RELAX|NONE")?}
   p.toggle_review();
   loop{
    writeln!(out,"PAGE|{}",text(&p.page_status()))?;
    for slot in 0..4{
     if let Some(c)=p.item(slot){
      assert!(p.select(c).is_none());
      let reason=p.preview_match_reason().unwrap_or(b"NONE");
      writeln!(out,"ROW|{}|{}|{}|{}|{}",c.target as u8,text(c.label),text(c.category),text(c.aliases()),text(reason))?;
      p.cancel_preview();
     }else{writeln!(out,"ROW|NONE")?;}
    }
    if !p.move_page(true){break;}
   }
   writeln!(out,"END")?;sets+=1;
  }}}}
 }
 out.flush()?;eprintln!("{sets} complete native command rank sets");Ok(())
}
