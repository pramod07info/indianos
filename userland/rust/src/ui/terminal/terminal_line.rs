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
 Filesystem(crate::terminal_fs::Command),Delegated(crate::terminal_fs::Command),Local(LocalReply),Notes,Invalid,Leave}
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
 fn from_text(text:&[u8])->Self{
  let mut out=Self::EMPTY;out.len=text.len();out.bytes[..out.len].copy_from_slice(text);out
 }
 fn load(self,line:&mut Line){line.bytes=self.bytes;line.len=self.len;}
}

// Fixed examples only: this is an editor aid, not a dispatch path.
#[derive(Clone,Copy)]
struct GuideEntry{example:&'static [u8],why:&'static [u8],read_only:bool}
const GUIDE:[GuideEntry;12]=[
 GuideEntry{example:b"cat",why:b"READ THE SHARED NOTE",read_only:true},
 GuideEntry{example:b"cat readme",why:b"READ A NAMED FILE",read_only:true},
 GuideEntry{example:b"ls",why:b"LIST SHARED FILES",read_only:true},
 GuideEntry{example:b"stat",why:b"SHOW NOTE SIZE",read_only:true},
 GuideEntry{example:b"write text",why:b"REPLACE SHARED NOTE",read_only:false},
 GuideEntry{example:b"touch note",why:b"CREATE AN EMPTY FILE",read_only:false},
 GuideEntry{example:b"mkdir work",why:b"CREATE A DIRECTORY",read_only:false},
 GuideEntry{example:b"mv note copy",why:b"RENAME A FILE",read_only:false},
 GuideEntry{example:b"rm note",why:b"REMOVE A FILE",read_only:false},
 GuideEntry{example:b"put note=hello",why:b"SET NAMED FILE DATA",read_only:false},
 GuideEntry{example:b"patch note 0=x",why:b"CHANGE EXISTING BYTES",read_only:false},
 GuideEntry{example:b"edit note 0=x",why:b"EDIT A GRANTED FILE",read_only:false},
];
#[derive(Clone,Copy,PartialEq,Eq)]
enum GuideScope{Any,Read,Change}
#[derive(Clone,Copy)]
struct GuideRules{query:Draft,scope:GuideScope,picked:Option<usize>}
struct CommandGuide{query:Draft,picked:Option<usize>,pinned:Option<usize>,scope:GuideScope,previous:Option<GuideRules>,previous_pin:Option<Option<usize>>}
impl CommandGuide{
 const EMPTY:Self=Self{query:Draft::EMPTY,picked:None,pinned:None,scope:GuideScope::Any,previous:None,previous_pin:None};
 fn matches(&self,entry:&GuideEntry)->bool{
  if (self.scope==GuideScope::Read&&!entry.read_only)||(self.scope==GuideScope::Change&&entry.read_only){return false;}
  let query=self.query.text();
  query.is_empty()||[entry.example,entry.why].iter().any(|text|
   text.windows(query.len()).any(|part|part.eq_ignore_ascii_case(query)))
 }
 fn change_rules(&mut self,query:Draft,scope:GuideScope,keep_selection:bool){
  if query!=self.query||scope!=self.scope{
   self.previous=Some(GuideRules{query:self.query,scope:self.scope,picked:self.picked});
  }
  self.query=query;self.scope=scope;
  if !keep_selection||!self.picked.is_some_and(|i|self.matches(&GUIDE[i])){
   self.picked=GUIDE.iter().position(|entry|self.matches(entry));
  }
 }
 fn search(&mut self,query:&[u8]){
  self.change_rules(Draft::from_text(query),self.scope,false);
 }
 fn set_scope(&mut self,scope:GuideScope){self.change_rules(self.query,scope,true);}
 fn reset(&mut self){self.change_rules(Draft::EMPTY,GuideScope::Any,false);}
 fn undo(&mut self)->bool{
  let Some(previous)=self.previous.take()else{return false;};
  self.query=previous.query;self.scope=previous.scope;self.picked=previous.picked;true
 }
 fn select_position(&mut self,position:usize)->Option<&'static [u8]>{
  let index=(0..GUIDE.len()).filter(|&i|self.matches(&GUIDE[i])).nth(position.checked_sub(1)?)?;
  self.picked=Some(index);Some(GUIDE[index].example)
 }
 fn change_pin(&mut self,pin:Option<usize>)->bool{
  if self.pinned==pin{return false;}
  self.previous_pin=Some(self.pinned);self.pinned=pin;true
 }
 fn undo_pin(&mut self)->bool{
  let Some(previous)=self.previous_pin.take()else{return false;};
  self.pinned=previous;true
 }
 fn boundary(&mut self,first:bool)->Option<&'static [u8]>{
  self.picked=if first{GUIDE.iter().position(|entry|self.matches(entry))}
   else{GUIDE.iter().rposition(|entry|self.matches(entry))};
  self.picked().map(|entry|entry.example)
 }
 fn position(&self)->[u8;14]{
  let mut result=*b"GUIDE 00 OF 00";
  let count=GUIDE.iter().filter(|entry|self.matches(entry)).count();
  let current=self.picked.map_or(0,|i|GUIDE[..=i].iter().filter(|entry|self.matches(entry)).count());
  for (offset,n) in [(6,current),(12,count)]{
   result[offset]=b'0'+(n/10) as u8;result[offset+1]=b'0'+(n%10) as u8;
  }
  result
 }
 fn step(&mut self,forward:bool)->Option<&'static [u8]>{
  let current=self.picked?;
  let next=if forward{(current+1..GUIDE.len()).find(|&i|self.matches(&GUIDE[i]))}
           else{(0..current).rev().find(|&i|self.matches(&GUIDE[i]))};
  if let Some(i)=next{self.picked=Some(i);Some(GUIDE[i].example)}
  else if forward{Some(b"LAST GUIDE MATCH")}else{Some(b"FIRST GUIDE MATCH")}
 }
 fn picked(&self)->Option<&'static GuideEntry>{self.picked.and_then(|i|GUIDE.get(i))}
}

#[derive(Clone,Copy)]
struct Scratch{value:Draft,undo:Option<Draft>,redo:Option<Draft>}
impl Scratch{
 const EMPTY:Self=Self{value:Draft::EMPTY,undo:None,redo:None};
 fn replace(&mut self,next:Draft)->bool{
  if self.value==next{return false;}
  self.undo=Some(self.value);self.value=next;self.redo=None;true
 }
 fn step(&mut self,redo:bool)->bool{
  if redo{
   let Some(next)=self.redo.take()else{return false;};
   self.undo=Some(self.value);self.value=next;
  }else{
   let Some(next)=self.undo.take()else{return false;};
   self.redo=Some(self.value);self.value=next;
  }
  true
 }
}

/// Only the graphical production Terminal opts into these local actions.
/// The shared broker parser remains unchanged and authorized by PID1.
pub struct DeskEditor{
 line:Line, history:[Draft;HISTORY], count:usize,
 selection:Option<usize>, draft:Draft,
 scratch:Scratch, history_query:Draft, history_match:Option<usize>, removed:Option<Draft>, guide:CommandGuide,
}
impl DeskEditor{
 pub const fn new()->Self{
  Self{line:Line::new(),history:[Draft::EMPTY;HISTORY],count:0,
       selection:None,draft:Draft::EMPTY,scratch:Scratch::EMPTY,
       history_query:Draft::EMPTY,history_match:None,removed:None,guide:CommandGuide::EMPTY}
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
  self.history_match=None;self.removed=None;
 }
 fn prefix(entry:&[u8],prefix:&[u8])->bool{
  entry.get(..prefix.len()).is_some_and(|start|start.eq_ignore_ascii_case(prefix))
 }
 fn recall(&mut self,older:bool)->Action{
  if self.line.overflow{return Action::Invalid;}
  if older{
   let before=self.selection.unwrap_or(self.count);
   let draft=if self.selection.is_some(){self.draft}else{Draft::of(&self.line)};
   let found=(0..before).rev().find(|&i|Self::prefix(self.history[i].text(),draft.text()));
   if let Some(i)=found{
    self.draft=draft;self.selection=Some(i);self.history[i].load(&mut self.line);
   }else if self.selection.is_none(){
    return Self::local(if self.count==0{b"NO READ HISTORY"}else{b"NO PREFIX MATCH"});
   }
  }else if let Some(current)=self.selection{
   if let Some(i)=(current+1..self.count).find(|&i|Self::prefix(self.history[i].text(),self.draft.text())){
    self.selection=Some(i);self.history[i].load(&mut self.line);
   }else{
    self.draft.load(&mut self.line);self.reset_recall();
   }
  }
  Action::Changed
 }
 fn help(command:&[u8])->Option<&'static [u8]>{
  match command{
   b"help"|b"?"=>Some(b"HELP KEYS READ GUIDE"),
   b"help keys"=>Some(b"UP DOWN HIST TAB EXIT"),
   b"help read"=>Some(b"CAT LS STAT CAT NAME"),
   b"help files"=>Some(b"TOUCH MKDIR MV RM"),
   b"help write"=>Some(b"WRITE TEXT PUT NAME=X"),
   b"help edit"=>Some(b"PATCH OR EDIT N 0=X"),
   b"help history"=>Some(b"HISTORY LAST CLEAR"),
   b"help recall"=>Some(b"HISTORY FIND LOAD UNDO"),
   b"help review"=>Some(b"REVIEW CMD NO IO"),
   b"help limits"=>Some(b"32 INPUT 20 NOTE BYTES"),
   b"help local"=>Some(b"PWD ECHO CLEAR"),
   b"help draft"=>Some(b"DRAFT SAVE SHOW LOAD"),
   b"help guide"=>Some(b"GUIDE ALL FIND COUNT"),
   b"help pin"=>Some(b"GUIDE PIN USE UNPIN"),
   b"help scope"=>Some(b"GUIDE READ CHANGE ANY"),
   b"help browse"=>Some(b"GUIDE FIRST LAST POS"),
   b"help rules"=>Some(b"GUIDE QUERY SCOPE UNDO"),
   b"help pick"=>Some(b"GUIDE PICK 1-12 CLEAR"),
   b"help pinundo"=>Some(b"GUIDE PINPREV PINUNDO"),
   b"help pinforget"=>Some(b"GUIDE PINFORGET"),
   b"help notes"=>Some(b"TYPE NOTES FOR EDITOR"),
   b"help tools"=>Some(b"CHECKNAME CALC MEASURE"),
   b"help checkname"=>Some(b"CHECKNAME OR CHECKEDIT"),
   b"help calc"=>Some(b"CALC A ADD B"),
   b"help measure"=>Some(b"MEASURE TEXT"),
   b"help utilities"=>Some(b"RADIX DURATION LOCATE"),
   b"help radix"=>Some(b"RADIX 255 OR 0XFF"),
   b"help duration"=>Some(b"DURATION SECONDS"),
   b"help locate"=>Some(b"LOCATE NEEDLE=TEXT"),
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
 fn history_search(&mut self,advance:bool)->Action{
  let query=self.history_query.text();
  if query.is_empty(){return Self::local(b"NO HISTORY QUERY");}
  let before=if advance{self.history_match.unwrap_or(self.count)}else{self.count};
  if let Some(i)=(0..before).rev().find(|&i|Self::history_contains(self.history[i],query)){
   self.history_match=Some(i);Self::local(self.history[i].text())
  }else{Self::local(if self.history_match.is_some(){b"NO OLDER MATCH"}else{b"NO HISTORY MATCH"})}
 }
 fn history_newer(&mut self)->Action{
  let query=self.history_query.text();
  if query.is_empty(){return Self::local(b"NO HISTORY QUERY");}
  let Some(current)=self.history_match else{return Self::local(b"NO HISTORY MATCH");};
  if let Some(i)=(current+1..self.count).find(|&i|Self::history_contains(self.history[i],query)){
   self.history_match=Some(i);Self::local(self.history[i].text())
  }else{Self::local(b"NO NEWER MATCH")}
 }
 fn history_stage(&mut self,index:Option<usize>)->Action{
  let Some(i)=index.filter(|&i|i<self.count)else{return Self::local(b"NO HISTORY SELECTION");};
  let entry=self.history[i];
  if Self::inspect(entry.text())!=b"SYNTAX OK: READ"{return Self::local(b"READ COMMANDS ONLY");}
  self.clear();entry.load(&mut self.line);Action::Changed
 }
 fn history_contains(entry:Draft,query:&[u8])->bool{
  !query.is_empty()&&entry.text().windows(query.len()).any(|part|part.eq_ignore_ascii_case(query))
 }
 fn guide_can_stage(entry:&GuideEntry)->bool{
  entry.read_only&&Self::inspect(entry.example)==b"SYNTAX OK: READ"
 }
 fn stage_guide_example(&mut self,entry:&GuideEntry)->Action{
  // The next explicit Enter must still go through normal dispatch.
  if !Self::guide_can_stage(entry){return Self::local(b"READ EXAMPLES ONLY");}
  self.clear();Draft::from_text(entry.example).load(&mut self.line);
  Action::Changed
 }
 fn guide_tools(&mut self,text:&[u8])->Option<Action>{
  let reply:&[u8]=match text{
   b"guide"=>b"GUIDE ALL FIND COUNT",
   b"guide all"=>{self.guide.reset();self.guide.picked()?.example},
   b"guide read"|b"guide change"|b"guide any"=>{
    self.guide.set_scope(match text{b"guide read"=>GuideScope::Read,b"guide change"=>GuideScope::Change,_=>GuideScope::Any});
    self.guide.picked().map_or(b"NO GUIDE MATCH".as_slice(),|entry|entry.example)
   },
   b"guide scope"=>match self.guide.scope{GuideScope::Any=>b"ALL EXAMPLES",GuideScope::Read=>b"READ EXAMPLES ONLY",GuideScope::Change=>b"CHANGE EXAMPLES ONLY"},
   b"guide query"=>{
    let query=self.guide.query.text();
    return Some(Self::local(if query.is_empty(){b"NO GUIDE QUERY"}else{query}));
   },
   b"guide undo"=>if self.guide.undo(){b"GUIDE SEARCH RESTORED"}else{b"NO GUIDE RECOVERY"},
   b"guide clear"=>{
    self.guide.change_rules(Draft::EMPTY,self.guide.scope,true);
    self.guide.picked().map_or(b"NO GUIDE MATCH".as_slice(),|entry|entry.example)
   },
   b"guide forget"=>if self.guide.previous.take().is_some(){b"GUIDE RECOVERY CLEARED"}else{b"NO GUIDE RECOVERY"},
   b"guide first"=>self.guide.boundary(true).unwrap_or(b"NO GUIDE MATCH"),
   b"guide last"=>self.guide.boundary(false).unwrap_or(b"NO GUIDE MATCH"),
   b"guide pos"=>return Some(Self::local(&self.guide.position())),
   b"guide kind"=>self.guide.picked().map_or(b"NO GUIDE MATCH".as_slice(),|entry|if entry.read_only{b"READ ONLY EXAMPLE"}else{b"REFERENCE ONLY"}),
   b"guide find"|b"guide find "=>b"GUIDE FIND NEEDS TEXT",
   b"guide next"=>self.guide.step(true).unwrap_or(b"NO GUIDE MATCH"),
   b"guide back"=>self.guide.step(false).unwrap_or(b"NO GUIDE MATCH"),
   b"guide show"=>self.guide.picked().map_or(b"NO GUIDE MATCH".as_slice(),|entry|entry.example),
   b"guide why"=>self.guide.picked().map_or(b"NO GUIDE MATCH".as_slice(),|entry|entry.why),
   b"guide count"=>{
    let n=GUIDE.iter().filter(|entry|self.guide.matches(entry)).count() as u8;
    let mut label=*b"GUIDE MATCHES 00";
    let end=if n<10{label[14]=b'0'+n;15}else{label[14]=b'0'+n/10;label[15]=b'0'+n%10;16};
    return Some(Self::local(&label[..end]));
   },
   b"guide load"=>{
    let Some(entry)=self.guide.picked()else{return Some(Self::local(b"NO GUIDE MATCH"));};
    return Some(self.stage_guide_example(entry));
   },
   b"guide pin"=>{
    let Some(index)=self.guide.picked else{return Some(Self::local(b"NO GUIDE MATCH"));};
    if !Self::guide_can_stage(&GUIDE[index]){b"READ EXAMPLES ONLY"}
    else if self.guide.change_pin(Some(index)){b"EXAMPLE PINNED"}
    else{b"ALREADY PINNED"}
   },
   b"guide pinned"=>self.guide.pinned.map_or(b"NO PINNED EXAMPLE".as_slice(),|i|GUIDE[i].example),
   b"guide use"=>{
    let Some(index)=self.guide.pinned else{return Some(Self::local(b"NO PINNED EXAMPLE"));};
    return Some(self.stage_guide_example(&GUIDE[index]));
   },
   b"guide unpin"=>{
    if self.guide.change_pin(None){b"EXAMPLE UNPINNED"}else{b"NO PINNED EXAMPLE"}
   },
   b"guide pinprev"=>match self.guide.previous_pin{
    Some(Some(index))=>GUIDE[index].example,Some(None)=>b"NO PRIOR PIN",None=>b"NO PIN RECOVERY"
   },
   b"guide pinundo"=>if self.guide.undo_pin(){b"GUIDE PIN RESTORED"}else{b"NO PIN RECOVERY"},
   b"guide pinforget"=>if self.guide.previous_pin.take().is_some(){b"PIN RECOVERY CLEARED"}else{b"NO PIN RECOVERY"},
   b"guide pick"=>b"USE GUIDE PICK 1-12",
   _=>{
    if let Some(number)=text.strip_prefix(b"guide pick "){
     let position=match number{
      [k @ b'1'..=b'9']=>usize::from(*k-b'0'),
      [b'1',k @ b'0'..=b'2']=>10+usize::from(*k-b'0'),
      _=>return Some(Self::local(b"USE GUIDE PICK 1-12")),
     };
     return Some(Self::local(self.guide.select_position(position).unwrap_or(b"NO SUCH GUIDE RESULT")));
    }
    let query=text.strip_prefix(b"guide find ")?;
    if query.iter().all(|&byte|byte==b' '){return Some(Self::local(b"GUIDE FIND NEEDS TEXT"));}
    self.guide.search(query);
    self.guide.picked().map_or(b"NO GUIDE MATCH".as_slice(),|entry|entry.example)
   },
  };
  Some(Self::local(reply))
 }
 // These utilities report local facts and never return a broker action.
 fn put_decimal(out:&mut[u8],mut value:u32)->usize{
  let mut digits=[0;10];let mut start=digits.len();
  loop{
   start-=1;digits[start]=b'0'+(value%10) as u8;value/=10;
   if value==0{break;}
  }
  let n=digits.len()-start;out[..n].copy_from_slice(&digits[start..]);n
 }
 fn preflight_name(name:&[u8],delegated:bool)->Action{
  let limit=if delegated{DELEGATED_NAME_MAX}else{21-b"/shared/".len()};
  Self::local(if name.len()>limit{
   if delegated{b"EDIT NAME TOO LONG"}else{b"SHARED NAME TOO LONG"}
  }else if crate::terminal_fs::Name::parse(name).is_none(){b"INVALID FILE NAME"}
  else if delegated{b"VALID EDIT NAME"}else{b"VALID SHARED NAME"})
 }
 fn calculator(input:&[u8])->Action{
  fn integer(bytes:&[u8])->Option<i32>{core::str::from_utf8(bytes).ok()?.parse().ok()}
  let mut parts=input.split(|&b|b==b' ').filter(|s|!s.is_empty());
  let a=parts.next().and_then(integer);let op=parts.next();let b=parts.next().and_then(integer);
  let (Some(a),Some(op),Some(b),None)=(a,op,b,parts.next())else{
   return Self::local(b"USE CALC A ADD B");
  };
  let value=match op{
   b"add"=>a.checked_add(b),b"sub"=>a.checked_sub(b),b"mul"=>a.checked_mul(b),
   b"div"|b"rem" if b==0=>return Self::local(b"DIVIDE BY ZERO"),
   b"div"=>a.checked_div(b),b"rem"=>a.checked_rem(b),
   _=>return Self::local(b"ADD SUB MUL DIV REM"),
  };
  let Some(value)=value else{return Self::local(b"NUMBER OUT OF RANGE");};
  let mut out=[0;22];out[..7].copy_from_slice(b"RESULT ");
  let mut i=7;if value<0{out[i]=b'-';i+=1;}
  i+=Self::put_decimal(&mut out[i..],value.unsigned_abs());Self::local(&out[..i])
 }
 fn meter(input:&[u8])->Action{
  let words=input.split(|&b|b==b' ').filter(|word|!word.is_empty()).count();
  let mut out=[0;22];out[..6].copy_from_slice(b"BYTES ");
  let mut i=6+Self::put_decimal(&mut out[6..],input.len() as u32);
  out[i..i+7].copy_from_slice(b" WORDS ");i+=7;
  i+=Self::put_decimal(&mut out[i..],words as u32);Self::local(&out[..i])
 }
 // All three deliberately consume only the submitted literal, not live
 // time, filesystem data, or history. Failures are local replies too.
 fn unsigned_digits(input:&[u8],base:u32)->Option<u32>{
  if input.is_empty(){return None;}
  input.iter().try_fold(0u32,|value,&byte|{
   let digit=char::from(byte).to_digit(base)?;
   value.checked_mul(base)?.checked_add(digit)
  })
 }
 fn radix(input:&[u8])->Action{
  let hex=input.strip_prefix(b"0x").or_else(||input.strip_prefix(b"0X"));
  let Some(value)=Self::unsigned_digits(hex.unwrap_or(input),if hex.is_some(){16}else{10}) else{
   return Self::local(b"USE U32 DEC OR HEX");
  };
  let mut out=[0u8;22];
  if hex.is_some(){
   out[..4].copy_from_slice(b"DEC ");
   let used=4+Self::put_decimal(&mut out[4..],value);
   Self::local(&out[..used])
  }else{
   out[..4].copy_from_slice(b"HEX ");
   const DIGITS:&[u8;16]=b"0123456789ABCDEF";
   let mut start=out.len();let mut rest=value;
   loop{start-=1;out[start]=DIGITS[(rest&15) as usize];rest>>=4;if rest==0{break;}}
   let used=out.len()-start;out.copy_within(start..,4);
   Self::local(&out[..4+used])
  }
 }
 fn duration(input:&[u8])->Action{
  let Some(seconds)=Self::unsigned_digits(input,10)else{return Self::local(b"USE U32 SECONDS");};
  let mut out=[0;22];
  let mut n=Self::put_decimal(&mut out,seconds/3600);
  for (unit,value) in [(b"H ",seconds/60%60),(b"M ",seconds%60)]{
   out[n..n+2].copy_from_slice(unit);n+=2;
   n+=Self::put_decimal(&mut out[n..],value);
  }
  out[n]=b'S';Self::local(&out[..n+1])
 }
 fn locate(input:&[u8])->Action{
  let Some(split)=input.iter().position(|&b|b==b'=')else{return Self::local(b"USE LOCATE TERM=TEXT");};
  let (needle,tail)=input.split_at(split);let haystack=&tail[1..];
  if needle.is_empty()||haystack.is_empty(){return Self::local(b"NEED TERM AND TEXT");}
  let mut hits=haystack.windows(needle.len()).enumerate().filter(|(_,window)|*window==needle);
  let Some((first,_))=hits.next()else{return Self::local(b"NO LITERAL MATCH");};
  let mut out=[0;22];out[..6].copy_from_slice(b"FIRST ");
  let mut n=6+Self::put_decimal(&mut out[6..],(first+1) as u32);
  out[n..n+6].copy_from_slice(b" HITS ");n+=6;
  n+=Self::put_decimal(&mut out[n..],(hits.count()+1) as u32);
  Self::local(&out[..n])
 }
 fn terminal_utility(text:&[u8])->Option<Action>{
  if let Some(name)=text.strip_prefix(b"checkname "){Some(Self::preflight_name(name,false))}
  else if let Some(name)=text.strip_prefix(b"checkedit "){Some(Self::preflight_name(name,true))}
  else if let Some(expr)=text.strip_prefix(b"calc "){Some(Self::calculator(expr))}
  else if let Some(input)=text.strip_prefix(b"measure "){Some(Self::meter(input))}
  else if let Some(input)=text.strip_prefix(b"radix "){Some(Self::radix(input))}
  else if let Some(input)=text.strip_prefix(b"duration "){Some(Self::duration(input))}
  else if let Some(input)=text.strip_prefix(b"locate "){Some(Self::locate(input))}
  else{match text{
   b"checkname"|b"checkedit"=>Some(Self::local(b"ENTER A FILE NAME")),
   b"calc"=>Some(Self::local(b"USE CALC A ADD B")),
   b"measure"=>Some(Self::local(b"MEASURE TEXT")),
   b"radix"=>Some(Self::local(b"RADIX 255 OR 0XFF")),
   b"duration"=>Some(Self::local(b"DURATION SECONDS")),
   b"locate"=>Some(Self::local(b"LOCATE NEEDLE=TEXT")),
   _=>None,
  }}
 }
 fn local_tools(&mut self,text:&[u8])->Option<Action>{
  let reply: &[u8]=match text{
   b"history first"=>{
    if self.count==0{b"NO READ HISTORY".as_slice()}else{return Some(Self::local(self.history[0].text()));}
   },
   b"history next"=>return Some(self.history_search(true)),
   b"history back"=>return Some(self.history_newer()),
   b"history newest"=>return Some(self.history_search(false)),
   b"history show"=>{
    return Some(Self::local(self.history_match.filter(|&i|i<self.count)
       .map_or(b"NO HISTORY MATCH".as_slice(),|i|self.history[i].text())));
   },
   b"history reset"=>{
    self.history_query=Draft::EMPTY;self.history_match=None;b"HISTORY SEARCH RESET"
   },
   b"history load"=>return Some(self.history_stage(self.history_match)),
   b"history undo"=>{
    if let Some(entry)=self.removed.take(){
     // Removal always makes room for one; any new distinct submission expires it.
     self.history[self.count]=entry;self.count+=1;self.history_match=None;b"HISTORY DROP UNDONE"
    }else{b"NO HISTORY UNDO"}
   },
   b"history forget"=>{
    if self.removed.take().is_some(){b"HISTORY UNDO FORGOTTEN"}else{b"NO HISTORY UNDO"}
   },
   b"history matches"=>{
    let q=self.history_query.text();
    if q.is_empty(){b"NO HISTORY QUERY".as_slice()}else{
     let count=self.history[..self.count].iter().filter(|&&entry|Self::history_contains(entry,q)).count();
     let mut label=*b"HISTORY MATCHES 0";label[16]+=count as u8;return Some(Self::local(&label));
    }
   },
   b"history drop"=>{
    if self.count==0{b"NO READ HISTORY"}else{
     self.count-=1;self.removed=Some(self.history[self.count]);self.history[self.count]=Draft::EMPTY;self.history_match=None;b"LATEST ENTRY REMOVED"
    }
   },
   b"draft show"=>{
    if self.scratch.value.len==0{b"NO SAVED DRAFT"}else{return Some(Self::local(self.scratch.value.text()));}
   },
   b"draft load"=>{
    if self.scratch.value.len==0{b"NO SAVED DRAFT"}else{
     self.clear();self.scratch.value.load(&mut self.line);return Some(Action::Changed);
    }
   },
   b"draft size"=>{
    let len=self.scratch.value.len as u8;
    let mut label=*b"DRAFT BYTES 00";label[12]+=len/10;label[13]+=len%10;return Some(Self::local(&label));
   },
   b"draft check"=>{
    if self.scratch.value.len==0{b"NO SAVED DRAFT"}else{Self::inspect(self.scratch.value.text())}
   },
   b"draft clear"=>{
    if self.scratch.replace(Draft::EMPTY){b"DRAFT CLEARED".as_slice()}else{b"NO SAVED DRAFT"}
   },
   b"draft undo"=>{
    if self.scratch.step(false){b"DRAFT CHANGE UNDONE".as_slice()}else{b"NO DRAFT UNDO"}
   },
   b"draft redo"=>{
    if self.scratch.step(true){b"DRAFT CHANGE REDONE".as_slice()}else{b"NO DRAFT REDO"}
   },
   b"draft upper"|b"draft lower"|b"draft trim"=>{
    let current=self.scratch.value;let mut next=current;
    if current.len==0{return Some(Self::local(b"NO SAVED DRAFT"));}
    if text==b"draft trim"{
     let first=current.text().iter().position(|&k|k!=b' ').unwrap_or(current.len);
     let end=current.text().iter().rposition(|&k|k!=b' ').map_or(first,|i|i+1);
     next=Draft::from_text(&current.text()[first..end]);
    }else if text==b"draft upper"{next.bytes[..next.len].make_ascii_uppercase();}
    else{next.bytes[..next.len].make_ascii_lowercase();}
    if self.scratch.replace(next){b"DRAFT UPDATED".as_slice()}else{b"DRAFT UNCHANGED"}
   },
   _=>{
    if let Some(query)=text.strip_prefix(b"history find "){
     if query.is_empty(){return Some(Self::local(b"NO HISTORY QUERY"));}
     self.history_query=Draft::from_text(query);self.history_match=None;
     return Some(self.history_search(false));
    }
    if let Some(index)=text.strip_prefix(b"history load "){
     if let [k @ b'1'..=b'6']=index{
      return Some(self.history_stage(Some(usize::from(*k-b'1'))));
     }
     return Some(Self::local(b"USE HISTORY LOAD 1-6"));
    }
    if let Some(index)=text.strip_prefix(b"history "){
     if let [k @ b'1'..=b'6']=index{
      let i=usize::from(*k-b'1');
      return Some(Self::local(if i<self.count{self.history[i].text()}else{b"NO SUCH HISTORY ENTRY"}));
     }
    }
    if let Some(saved)=text.strip_prefix(b"draft save "){
     if saved.is_empty()||saved.len()>MAX_NOTE{b"DRAFT LIMIT 20 BYTES".as_slice()}
     else if self.scratch.replace(Draft::from_text(saved)){b"DRAFT SAVED".as_slice()}else{b"DRAFT UNCHANGED"}
    }else if let Some(tail)=text.strip_prefix(b"draft append "){
     let mut next=self.scratch.value;
     if tail.is_empty()||next.len+tail.len()>MAX_NOTE{b"DRAFT LIMIT 20 BYTES".as_slice()}else{
      next.bytes[next.len..next.len+tail.len()].copy_from_slice(tail);next.len+=tail.len();
      self.scratch.replace(next);b"DRAFT APPENDED"
     }
    }else{return None;}
   }
  };
  Some(Self::local(reply))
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
  if !self.line.overflow{
   if let Some(action)=Self::terminal_utility(text).or_else(||self.guide_tools(text)).or_else(||self.local_tools(text)){
    if action!=Action::Changed{self.clear();}
    return action;
   }
  }
  let action=if self.line.overflow{
   self.line.feed(byte)
  }else if text==b"notes"{
   Action::Notes
  }else if let Some(topic)=Self::help(text){
   Self::local(topic)
  }else if text==b"history"{
   let mut report=*b"READ HISTORY: 0";
   report[14]=b'0'+self.count as u8;Self::local(&report)
  }else if text==b"history clear"{
   self.history.fill(Draft::EMPTY);self.count=0;self.history_query=Draft::EMPTY;
   self.history_match=None;self.removed=None;Self::local(b"HISTORY CLEARED")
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
