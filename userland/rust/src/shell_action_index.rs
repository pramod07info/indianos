//! Bounded index of actions the existing desktop can actually perform.
pub(crate) const PAGE_SIZE:usize=4;
pub(crate) const QUERY_LIMIT:usize=16;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) enum Target { Files, Terminal, Settings, Appearance, Accessibility, Display, Shortcuts }
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) struct Command {
 pub(crate) target:Target,
 pub(crate) label:&'static [u8],
 pub(crate) category:&'static [u8],
 keywords:&'static [u8],
}
const INDEX:[Command;7]=[
 Command{target:Target::Files,label:b"OPEN FILES",category:b"APP",keywords:b"FILE MANAGER BROWSE FOLDER"},
 Command{target:Target::Terminal,label:b"OPEN TERMINAL",category:b"APP",keywords:b"CONSOLE SHELL COMMAND LINE"},
 Command{target:Target::Settings,label:b"OPEN SETTINGS",category:b"VIEW",keywords:b"PREFERENCES CONFIG"},
 Command{target:Target::Appearance,label:b"APPEARANCE",category:b"VIEW",keywords:b"THEME COLOR PALETTE"},
 Command{target:Target::Accessibility,label:b"ACCESSIBILITY",category:b"VIEW",keywords:b"CONTRAST POINTER FOCUS"},
 Command{target:Target::Display,label:b"DISPLAY WINDOWS",category:b"VIEW",keywords:b"RESOLUTION TILE LAYOUT"},
 Command{target:Target::Shortcuts,label:b"SHORTCUTS",category:b"VIEW",keywords:b"KEYBOARD KEYS GUIDE HELP"},
];
fn trim_spaces(q:&[u8])->&[u8]{
 let first=q.iter().position(|&b|b!=b' ').unwrap_or(q.len());
 let tail=&q[first..];
 &tail[..tail.iter().rposition(|&b|b!=b' ').map_or(0,|i|i+1)]
}
fn contains(hay:&[u8],needle:&[u8])->bool{
 needle.is_empty()||hay.windows(needle.len()).any(|bytes|bytes==needle)
}
fn score(row:Command,query:&[u8])->u8{
 let q=trim_spaces(query);
 if q.is_empty(){return 1;}
 if !q.split(|&b|b==b' ').filter(|w|!w.is_empty()).all(|w|
     contains(row.label,w)||contains(row.keywords,w)||contains(row.category,w)){return 0;}
 if row.label==q{4}
 else if row.label.starts_with(q){3}
 else if contains(row.label,q){2}
 else{1}
}

#[derive(Clone)]
pub(crate) struct Palette{
 bytes:[u8;QUERY_LIMIT],len:usize,ranked:[Option<Command>;INDEX.len()],count:usize,page:usize,
}
impl Palette{
 pub(crate) fn new()->Self{
  let mut p=Self{bytes:[0;QUERY_LIMIT],len:0,ranked:[None;INDEX.len()],count:0,page:0};
  p.refresh();p
 }
 pub(crate) fn query(&self)->&[u8]{&self.bytes[..self.len]}
 pub(crate) fn count(&self)->usize{self.count}
 pub(crate) fn key(&mut self,key:u8){
  match key{
   0=>{self.bytes.fill(0);self.len=0;},
   8|127 if self.len>0=>{self.len-=1;self.bytes[self.len]=0;},
   b if self.len<QUERY_LIMIT&&(b.is_ascii_alphanumeric()||b==b' ')=>{
    self.bytes[self.len]=b.to_ascii_uppercase();self.len+=1;
   },
   _=>return,
  }
  self.page=0;
  self.refresh();
 }
 fn refresh(&mut self){
  self.ranked.fill(None);self.count=0;
  for weight in (1..=4).rev(){
   for entry in INDEX{
    if score(entry,self.query())==weight{
     self.ranked[self.count]=Some(entry);
     self.count+=1;
    }
   }
  }
 }
 pub(crate) fn item(&self,slot:usize)->Option<Command>{
  if slot>=PAGE_SIZE{return None;}
  self.ranked.get(self.page*PAGE_SIZE+slot).copied().flatten()
 }
 pub(crate) fn single(&self)->Option<Command>{
  if self.count==1{self.item(0)}else{None}
 }
 pub(crate) fn can_page(&self,forward:bool)->bool{
  if forward{(self.page+1)*PAGE_SIZE<self.count}else{self.page>0}
 }
 pub(crate) fn move_page(&mut self,forward:bool)->bool{
  if !self.can_page(forward){return false;}
  self.page=if forward{self.page+1}else{self.page-1};
  true
 }
 /// The index is intentionally under ten entries: all digits fit this compact status.
 pub(crate) fn page_status(&self)->[u8;15]{
  let mut display=*b"0 RESULTS  0/0 ";
  display[0]+=self.count as u8;
  if self.count>0{
   display[11]+=(self.page+1) as u8;
   display[13]+=self.count.div_ceil(PAGE_SIZE) as u8;
  }
  display
 }
}
