//! Bounded native Terminal editor and fixed shared-note command protocol.
//! This userland parser grants no filesystem authority; PID1 independently
//! validates every resulting request before its existing file syscall.
pub const CAPACITY:usize=32;
pub const MAX_NOTE:usize=20;
// The native HierVfs path limit is 21 bytes including the leading slash.
pub const DELEGATED_NAME_MAX:usize=21-b"/shared/terminal/".len();
/// PID1 must apply current compositor focus even when an editor session is
/// suspended. Keeping a line open grants no authority over another window's
/// physical keyboard input. Enter starts editing only in the Terminal.
pub fn accepts_input(front:u32,editing:bool,key:u8)->bool{
 front==2&&(editing||key==b'\n')
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action{Changed,Read,List,Stat,Write{bytes:[u8;MAX_NOTE],len:usize},
 Filesystem(crate::terminal_fs::Command),Delegated(crate::terminal_fs::Command),Local(LocalReply),Invalid,Leave}
pub struct Line{bytes:[u8;CAPACITY],len:usize,overflow:bool}
impl Line{
 pub const fn new()->Self{Self{bytes:[0;CAPACITY],len:0,overflow:false}}
 pub fn clear(&mut self){self.bytes.fill(0);self.len=0;self.overflow=false;}
 pub fn display(&self,out:&mut[u8;22])->usize{
  out.fill(0);out[..2].copy_from_slice(b"> ");
  let start=self.len.saturating_sub(20);
  out[2..2+self.len-start].copy_from_slice(&self.bytes[start..self.len]);
  2+self.len-start
 }
 pub fn feed(&mut self,byte:u8)->Action{
  match byte{
   b'\t'=>{self.clear();Action::Leave},
   8|127=>{if self.len>0{self.len-=1;self.bytes[self.len]=0;}Action::Changed},
   b'\r'|b'\n'=>{
    let action=if self.overflow{Action::Invalid}
     else if &self.bytes[..self.len]==b"cat"{Action::Read}
     else if &self.bytes[..self.len]==b"ls"{Action::List}
     else if &self.bytes[..self.len]==b"stat"{Action::Stat}
     else if self.bytes[..self.len].starts_with(b"write "){
      let data=&self.bytes[6..self.len];
      if data.is_empty()||data.len()>MAX_NOTE{Action::Invalid}else{
       let mut bytes=[0;MAX_NOTE];bytes[..data.len()].copy_from_slice(data);
       Action::Write{bytes,len:data.len()}
      }
     }else if let Some(tail)=self.bytes[..self.len].strip_prefix(b"edit "){
      match crate::terminal_fs::parse_patch(tail){
       Some(command @ crate::terminal_fs::Command::Patch{name,..}) if name.as_bytes().len()<=DELEGATED_NAME_MAX=>Action::Delegated(command),
       _=>Action::Invalid,
      }
     }else if let Some(command)=crate::terminal_fs::parse(&self.bytes[..self.len]){
      Action::Filesystem(command)
     }else{Action::Invalid};
    self.clear();action
   },
   0x20..=0x7e=>{
    if self.len<CAPACITY{self.bytes[self.len]=byte;self.len+=1;}
    else{self.overflow=true;}
    Action::Changed
   },
   _=>{
    // A transport loss/control byte cannot splice a valid command. Keep the
    // entire line poisoned until Enter or an explicit editor cancellation.
    self.bytes.fill(0);self.len=0;self.overflow=true;Action::Invalid
   },
  }
 }
}


const HISTORY:usize=6;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct LocalReply{bytes:[u8;22],len:usize}
impl LocalReply{
 fn new(text:&[u8])->Self{
  debug_assert!(!text.is_empty()&&text.len()<=22);
  let mut out=Self{bytes:[0;22],len:text.len()};
  out.bytes[..text.len()].copy_from_slice(text);out
 }
 pub fn bytes(&self)->&[u8]{&self.bytes[..self.len]}
}
#[derive(Clone,Copy,PartialEq,Eq)]
struct Draft{bytes:[u8;CAPACITY],len:usize}
impl Draft{
 const EMPTY:Self=Self{bytes:[0;CAPACITY],len:0};
 fn of(line:&Line)->Self{Self{bytes:line.bytes,len:line.len}}
 fn text(&self)->&[u8]{&self.bytes[..self.len]}
 fn load(self,line:&mut Line){line.bytes=self.bytes;line.len=self.len;}
}

/// Only the graphical production Terminal opts into these local actions.
/// The shared broker parser remains unchanged and authorized by PID1.
pub struct DeskEditor{
 line:Line, history:[Draft;HISTORY], count:usize,
 selection:Option<usize>, draft:Draft,
}
impl DeskEditor{
 pub const fn new()->Self{
  Self{line:Line::new(),history:[Draft::EMPTY;HISTORY],count:0,
       selection:None,draft:Draft::EMPTY}
 }
 pub fn clear(&mut self){self.line.clear();self.reset_recall();}
 fn reset_recall(&mut self){self.selection=None;self.draft=Draft::EMPTY;}
 pub fn display(&self,out:&mut[u8;22])->usize{self.line.display(out)}
 fn local(text:&[u8])->Action{Action::Local(LocalReply::new(text))}
 fn remember(&mut self,submitted:Draft){
  if self.count>0&&self.history[self.count-1]==submitted{return;}
  if self.count==HISTORY{
   self.history.copy_within(1..HISTORY,0);
  }else{self.count+=1;}
  self.history[self.count-1]=submitted;
 }
 fn recall(&mut self,older:bool)->Action{
  if self.line.overflow{return Action::Invalid;}
  if older{
   let before=self.selection.unwrap_or(self.count);
   let draft=if self.selection.is_some(){self.draft}else{Draft::of(&self.line)};
   let found=(0..before).rev().find(|&i|self.history[i].text().starts_with(draft.text()));
   if let Some(i)=found{
    self.draft=draft;self.selection=Some(i);self.history[i].load(&mut self.line);
   }else if self.selection.is_none(){
    return Self::local(if self.count==0{b"NO READ HISTORY"}else{b"NO PREFIX MATCH"});
   }
  }else if let Some(current)=self.selection{
   if let Some(i)=(current+1..self.count).find(|&i|self.history[i].text().starts_with(self.draft.text())){
    self.selection=Some(i);self.history[i].load(&mut self.line);
   }else{
    self.draft.load(&mut self.line);self.reset_recall();
   }
  }
  Action::Changed
 }
 fn help(command:&[u8])->Option<&'static [u8]>{
  match command{
   b"help"|b"?"=>Some(b"HELP KEYS READ FILES"),
   b"help keys"=>Some(b"UP DOWN HIST TAB EXIT"),
   b"help read"=>Some(b"CAT LS STAT CAT NAME"),
   b"help files"=>Some(b"TOUCH MKDIR MV RM"),
   b"help write"=>Some(b"WRITE TEXT PUT NAME=X"),
   b"help edit"=>Some(b"PATCH OR EDIT N 0=X"),
   b"help history"=>Some(b"HISTORY LAST CLEAR"),
   b"help review"=>Some(b"REVIEW CMD NO IO"),
   b"help limits"=>Some(b"32 INPUT 20 NOTE BYTES"),
   b"help local"=>Some(b"PWD ECHO CLEAR"),
   _=>None,
  }
 }
 fn inspect(command:&[u8])->&'static [u8]{
  use crate::terminal_fs::Command;
  let mut syntax=Line::new();
  for &b in command{syntax.feed(b);}
  match syntax.feed(b'\n'){
   Action::Read|Action::List|Action::Stat|Action::Filesystem(Command::Read(_))=>b"SYNTAX OK: READ",
   Action::Write{..}|Action::Filesystem(Command::Put{..}|Command::Patch{..})=>b"SYNTAX OK: WRITE",
   Action::Filesystem(Command::Move{..}|Command::Remove(_))=>b"SYNTAX OK: CHANGE PATH",
   Action::Filesystem(Command::Touch(_)|Command::Mkdir(_))=>b"SYNTAX OK: CREATE",
   Action::Delegated(_)=>b"SYNTAX OK: SCOPED EDIT",
   _=>b"INVALID SYNTAX",
  }
 }
 pub fn feed(&mut self,byte:u8)->Action{
  match byte{
   0x10=>return self.recall(true),
   0x0e=>return self.recall(false),
   b'\n'|b'\r'=>{},
   _=>{self.reset_recall();return self.line.feed(byte);},
  }
  let submitted=Draft::of(&self.line);
  let text=submitted.text();
  let action=if self.line.overflow{
   self.line.feed(byte)
  }else if let Some(topic)=Self::help(text){
   Self::local(topic)
  }else if text==b"history"{
   let mut report=*b"READ HISTORY: 0";
   report[14]=b'0'+self.count as u8;Self::local(&report)
  }else if text==b"history clear"{
   self.history.fill(Draft::EMPTY);self.count=0;Self::local(b"HISTORY CLEARED")
  }else if text==b"history last"{
   if self.count==0{Self::local(b"NO READ HISTORY")}
   else{Self::local(self.history[self.count-1].text())}
  }else if text==b"pwd"{
   Self::local(b"/SHARED")
  }else if text==b"clear"{
   Self::local(b" ")
  }else if let Some(echo)=text.strip_prefix(b"echo "){
   Self::local(if echo.is_empty()||echo.len()>MAX_NOTE{b"ECHO LIMIT 20 BYTES"}else{echo})
  }else if let Some(candidate)=text.strip_prefix(b"review "){
   Self::local(Self::inspect(candidate))
  }else if text.is_empty(){
   Self::local(b"> ")
  }else{
   self.line.feed(byte)
  };
  if matches!(action,Action::Read|Action::List|Action::Stat
    |Action::Filesystem(crate::terminal_fs::Command::Read(_))){
   self.remember(submitted);
  }
  self.clear();action
 }
}

/// Convert one bounded directory response into printable IPC text. Reject
/// incomplete records/control bytes rather than displaying an ambiguous prefix.
pub fn directory_text(source:&[u8],out:&mut[u8;MAX_NOTE])->Option<usize>{
 out.fill(0);
 if source.is_empty(){return Some(0);}
 if source.len()>MAX_NOTE+1||source.last()!=Some(&b'\n'){return None;}
 let size=source.len()-1;
 if source[..size].iter().any(|b|*b!=b'\n'&&!(0x20..=0x7e).contains(b)){return None;}
 for (dst,src) in out[..size].iter_mut().zip(&source[..size]){
  *dst=if *src==b'\n'{b' '}else{*src};
 }
 Some(size)
}
