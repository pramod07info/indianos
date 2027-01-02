//! Native Files bounded snapshot ranking benchmark; no disk or open call.
//! Baseline and candidate compile the exact same real navigation sequence.
#![allow(dead_code,unused_imports)]
#[path="../userland/rust/src/ui/files/files_browser.rs"] mod files_browser;
#[path="../userland/rust/src/ui/terminal/terminal_fs.rs"] mod terminal_fs;
use files_browser::{Browser,Order,Scope,Match,ViewChoice,Entry};
use std::{hint::black_box,time::Instant};
fn record(d:&mut u64,e:Option<Entry>){
 if let Some(e)=e{
  *d=d.wrapping_mul(16777619)^u64::from(e.directory);
  for &ch in e.name.as_bytes(){*d=d.wrapping_mul(16777619)^u64::from(ch);}
 }else{*d=d.wrapping_mul(16777619)^255;}
}
fn main(){
 let listing=b"f:r02\nf:R2\nd:doc\nf:r10\nf:a.txt\nf:b.TXT\nf:r1\nd:Z\n";
 for (label,order,query) in [("natural",Order::NaturalAscending,b"".as_slice()),("casefold",Order::FoldedDescending,b"r"),("extension",Order::ExtensionAscending,b"") ]{
  let mut b=Browser::new();b.refresh(black_box(listing)).unwrap();b.choose_view(ViewChoice::Order(order));
  for &ch in query{b.filter_key(ch);}
  b.set_scope(Scope::Folders);b.save_view();b.set_scope(Scope::All);
  b.remember();
  let start=Instant::now();let mut digest=0;
  for i in 0..20_000usize{
   b.move_by(if i%7==0{-4}else{1});
   let (rows,first,total)=b.page();
   for entry in rows{record(&mut digest,entry);}
   let (rank,count,all)=b.stats();
   let (preview,preview_count)=b.order_preview(Order::NamesDescending);
   digest=digest.wrapping_mul(16777619)^(first+total*31+rank*97+count*127+all*257+preview*509+preview_count*1021)as u64;
   record(&mut digest,b.selected());
   for value in b.overview_counts().into_iter().chain(b.view_impact().unwrap()){
    digest=digest.wrapping_mul(16777619)^value as u64;
   }
   for shown in [false,true]{
    let (count,item)=b.view_impact_entry(shown,i%3).unwrap();
    digest=digest.wrapping_mul(16777619)^count as u64;record(&mut digest,item);
   }
   digest=digest.wrapping_mul(16777619)^u64::from(b.mark_visible());
  }
  println!("{label} {} {}",black_box(digest),start.elapsed().as_micros());
 }
}
