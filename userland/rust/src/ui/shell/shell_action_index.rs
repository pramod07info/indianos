//! Bounded index of actions the existing desktop can actually perform.
pub(crate) const PAGE_SIZE:usize=4;
pub(crate) const QUERY_LIMIT:usize=16;
// The native app search and command palette use the same bounded edit
// semantics. The optional Slint pilot retains its existing append-only input.
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) enum QueryChange{None,Cursor,Text,Rejected,Recovered}
#[cfg(not(feature="slint-about"))]
pub(crate) fn query_edit(bytes:&mut[u8;QUERY_LIMIT],len:&mut usize,cursor:&mut usize,rejected:&mut bool,key:u8)->QueryChange{
 let old=*cursor;
 match key{
  b'['=>*cursor=cursor.saturating_sub(1),
  b']'=>*cursor=(*cursor+1).min(*len),
  b'{'=>*cursor=0,
  b'}'=>*cursor=*len,
  8|127 if *rejected=>{*rejected=false;return QueryChange::Recovered;},
  8|127 if *cursor>0=>{
   bytes.copy_within(*cursor..*len,*cursor-1);
   *cursor-=1;*len-=1;bytes[*len]=0;return QueryChange::Text;
  },
  b if (b.is_ascii_alphanumeric()||b==b' ')&&*rejected=>return QueryChange::None,
  b if *len<QUERY_LIMIT&&(b.is_ascii_alphanumeric()||b==b' ')=>{
   bytes.copy_within(*cursor..*len,*cursor+1);
   bytes[*cursor]=b.to_ascii_uppercase();*len+=1;*cursor+=1;return QueryChange::Text;
  },
  b if b.is_ascii_alphanumeric()||b==b' '=>{*rejected=true;return QueryChange::Rejected;},
  _=>return QueryChange::None,
 }
 if old==*cursor{QueryChange::None}else{QueryChange::Cursor}
}
#[cfg(not(feature="slint-about"))]
pub(crate) fn query_delete_word(bytes:&mut[u8;QUERY_LIMIT],len:&mut usize,cursor:&mut usize){
 let end=*cursor;let mut start=end;
 while start>0&&bytes[start-1]==b' '{start-=1;}
 while start>0&&bytes[start-1]!=b' '{start-=1;}
 while start>0&&bytes[start-1]==b' '{start-=1;}
 bytes.copy_within(end..*len,start);
 *len-=end-start;*cursor=start;bytes[*len..].fill(0);
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) enum Target { Files, Terminal, Settings, Appearance, Accessibility, Display, Shortcuts, About,
 #[cfg(not(feature="slint-about"))] Organizer,
 #[cfg(not(feature="slint-about"))] Status,
 #[cfg(not(feature="slint-about"))] WindowGuide,
 #[cfg(not(feature="slint-about"))] ScreenCheck,
 #[cfg(not(feature="slint-about"))]
 LayoutReview,
 #[cfg(not(feature="slint-about"))]
 Checkpoint,
 #[cfg(not(feature="slint-about"))] ThemeStudio,
 #[cfg(not(feature="slint-about"))] ThemeRecipes,
 #[cfg(not(feature="slint-about"))] DesktopTour,
 #[cfg(not(feature="slint-about"))] AccessTools,
 #[cfg(not(feature="slint-about"))] DisplayTools,
 #[cfg(not(feature="slint-about"))] WindowOverlap,
 #[cfg(not(feature="slint-about"))] Notes,
 #[cfg(not(feature="slint-about"))] Calculator,
 #[cfg(not(feature="slint-about"))] Converter,
 #[cfg(not(feature="slint-about"))] Capacity,
 #[cfg(not(feature="slint-about"))] DockQuick,
 #[cfg(not(feature="slint-about"))] DockPins,
 #[cfg(not(feature="slint-about"))] HindiLabels,
 #[cfg(not(feature="slint-about"))] SessionChanges,
 #[cfg(not(feature="slint-about"))] FocusLayout,
 #[cfg(not(feature="slint-about"))] DecimalMode,
 #[cfg(not(feature="slint-about"))] WindowVisibility,
 #[cfg(not(feature="slint-about"))] UnitConversions,
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) struct Command {
 pub(crate) target:Target,
 pub(crate) label:&'static [u8],
 pub(crate) category:&'static [u8],
 keywords:&'static [u8],
}
#[cfg(not(feature="slint-about"))]
impl Command {
 pub(crate) fn aliases(self)->&'static [u8]{self.keywords}
 pub(crate) fn effect(self)->&'static [u8]{if self.target==Target::Notes{b"OPENS NOTES IF IDLE"}else if self.target==Target::Capacity{b"BYTE CONVERSION ONLY"}else if self.category==b"APP"{b"FOCUSES EXISTING APP"}else{b"OPENS VIEW ONLY"}}
}
const INDEX_SIZE:usize=if cfg!(feature="slint-about"){8}else{32};
#[cfg(not(feature="slint-about"))] const _:()=assert!(INDEX_SIZE<=u8::MAX as usize);
const INDEX:[Command;INDEX_SIZE]=[
 Command{target:Target::Files,label:b"OPEN FILES",category:b"APP",keywords:b"FILE MANAGER BROWSE FOLDER DOCUMENTS"},
 Command{target:Target::Terminal,label:b"OPEN TERMINAL",category:b"APP",keywords:b"CONSOLE SHELL COMMAND LINE PROMPT"},
 Command{target:Target::Settings,label:b"OPEN SETTINGS",category:b"VIEW",keywords:b"PREFERENCES CONFIG"},
 Command{target:Target::Appearance,label:b"APPEARANCE",category:b"VIEW",keywords:b"THEME COLOR PALETTE"},
 Command{target:Target::Accessibility,label:b"ACCESSIBILITY",category:b"VIEW",keywords:b"CONTRAST POINTER FOCUS"},
 Command{target:Target::Display,label:b"DISPLAY WINDOWS",category:b"VIEW",keywords:b"RESOLUTION TILE LAYOUT"},
 Command{target:Target::Shortcuts,label:b"SHORTCUTS",category:b"VIEW",keywords:b"KEYBOARD KEYS GUIDE HELP"},
 Command{target:Target::About,label:b"ABOUT INDIANOS",category:b"VIEW",keywords:b"SYSTEM INFO RELEASE SCOPE"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::Organizer,label:b"WINDOW ORGANIZER",category:b"VIEW",keywords:b"ARRANGE PLACEMENT MOVE"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::Status,label:b"DESKTOP STATUS",category:b"VIEW",keywords:b"STATUS TRAY DIAGNOSTICS"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::WindowGuide,label:b"WINDOW GUIDE",category:b"VIEW",keywords:b"DESKTOP FIT INSTRUCTIONS"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::ScreenCheck,label:b"SCREEN CHECK",category:b"VIEW",keywords:b"TONES SAMPLE"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::LayoutReview,label:b"REVIEW SAVED",category:b"VIEW",keywords:b"SAVED POSITIONS REFERENCE"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::Checkpoint,label:b"CHECKPOINT",category:b"VIEW",keywords:b"DESKTOP SNAPSHOT COMPARE"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::ThemeStudio,label:b"THEME STUDIO",category:b"VIEW",keywords:b"STYLE WORKSHOP"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::ThemeRecipes,label:b"THEME RECIPES",category:b"VIEW",keywords:b"RECIPE SHELF"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::DesktopTour,label:b"DESKTOP TOUR",category:b"VIEW",keywords:b"LESSONS WALKTHROUGH"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::AccessTools,label:b"ACCESS TOOLS",category:b"VIEW",keywords:b"ADVANCED AIDS"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::DisplayTools,label:b"DISPLAY TOOLS",category:b"VIEW",keywords:b"GRID SPOTLIGHT"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::WindowOverlap,label:b"WINDOW OVERLAP",category:b"VIEW",keywords:b"LIVE MAP WORK AREA USAGE FREE AREA"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::Notes,label:b"OPEN NOTES",category:b"APP",keywords:b"TEXT EDITOR JOURNAL"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::Calculator,label:b"CALCULATOR",category:b"VIEW",keywords:b"ARITHMETIC INTEGER MATH"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::Converter,label:b"CONVERTER",category:b"VIEW",keywords:b"RADIX HEX BINARY BITS DURATION SECONDS OCTAL BASES"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::Capacity,label:b"DATA SIZE",category:b"VIEW",keywords:b"CAPACITY BYTE UNITS"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::DockQuick,label:b"DOCK QUICK",category:b"VIEW",keywords:b"DOCK MORE ACTIONS"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::DockPins,label:b"DOCK PINS",category:b"VIEW",keywords:b"SLOTS PINNING"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::HindiLabels,label:b"HINDI LABELS",category:b"VIEW",keywords:b"LANGUAGE DEVANAGARI PILOT BILINGUAL"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::SessionChanges,label:b"SESSION CHANGES",category:b"VIEW",keywords:b"DESKTOP HISTORY ACTIVITY EVENTS"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::FocusLayout,label:b"FOCUS LAYOUT",category:b"VIEW",keywords:b"SOLO SINGLE APP WORKSPACE"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::DecimalMode,label:b"DECIMAL MODE",category:b"VIEW",keywords:b"FRACTIONS TEMPERATURE METRIC PERCENT DISCOUNT"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::WindowVisibility,label:b"WINDOW VISIBILITY",category:b"VIEW",keywords:b"HIDE SHOW MINIMIZE RESTORE"},
 #[cfg(not(feature="slint-about"))]
 Command{target:Target::UnitConversions,label:b"UNIT CONVERSIONS",category:b"VIEW",keywords:b"MEASURE MASS VOLUME PRESSURE ENERGY"},

];
fn trim_spaces(q:&[u8])->&[u8]{
 let first=q.iter().position(|&b|b!=b' ').unwrap_or(q.len());
 let tail=&q[first..];
 &tail[..tail.iter().rposition(|&b|b!=b' ').map_or(0,|i|i+1)]
}
fn contains(hay:&[u8],needle:&[u8])->bool{
 needle.is_empty()||hay.windows(needle.len()).any(|bytes|bytes==needle)
}
// The same per-word source is used for eligibility and the preview label.
// Precedence picks a title match first when a word occurs in multiple fields.
#[cfg(not(feature="slint-about"))]
fn word_source(row:Command,word:&[u8],aliases:bool)->u8{
 if contains(row.label,word){1}
 else if aliases&&contains(row.keywords,word){2}
 else if aliases&&contains(row.category,word){4}
 else{0}
}
fn score(row:Command,query:&[u8],matching:u8,aliases:bool)->u8{
 let q=trim_spaces(query);
 if q.is_empty(){return 1;}
 if matching==1{return if row.label.starts_with(q){3}else{0};}
 if matching==2{return if row.label==q{4}else{0};}
 #[cfg(not(feature="slint-about"))]
 if !q.split(|&b|b==b' ').filter(|w|!w.is_empty()).all(|w|
     word_source(row,w,aliases)!=0){return 0;}
 #[cfg(feature="slint-about")]
 if !q.split(|&b|b==b' ').filter(|w|!w.is_empty()).all(|w|
     contains(row.label,w)||(aliases&&(contains(row.keywords,w)||contains(row.category,w)))){return 0;}
 if row.label==q{4}
 else if row.label.starts_with(q){3}
 else if contains(row.label,q){2}
 else{1}
}

// Ordinary native Apps Search shares the actual app route metadata and
// matcher. No separate alias table or command execution is introduced.
#[cfg(not(feature="slint-about"))]
pub(crate) fn app_search_mask(query:&[u8])->u8{
 let mut mask=0;
 for entry in INDEX{
  if entry.category!=b"APP"||score(entry,query,0,true)==0{continue;}
  mask|=match entry.target{Target::Files=>1,Target::Terminal=>2,Target::Notes=>4,_=>0};
 }
 mask
}

// Offer a wider search only when the same real index has a matching view.
#[cfg(not(feature="slint-about"))]
pub(crate) fn has_view_match(query:&[u8])->bool{
 !trim_spaces(query).is_empty()&&INDEX.iter().any(|row|row.category==b"VIEW"&&score(*row,query,0,true)>0)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Refine { Scope, Match, Sort, Alias, Word, Reset, First, Last, UndoClear,
 #[cfg(not(feature="slint-about"))] RecoverRules,
 #[cfg(not(feature="slint-about"))] Relax,
}
// Session-only explicit query recall. Static result IDs are never stored in
// the history; replay always runs the same current index and filter policy.
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) struct QuerySnapshot{
 bytes:[u8;QUERY_LIMIT],len:u8,cursor:u8,scope:u8,matching:u8,sort:u8,aliases:bool,rejected:bool,
}
#[cfg(not(feature="slint-about"))]
impl QuerySnapshot{
 pub(crate) fn query(&self)->&[u8]{&self.bytes[..usize::from(self.len)]}
 pub(crate) fn summary(self)->([u8;26],usize){
  let words=[ [b"ALL".as_slice(),b"APPS",b"VIEWS"][self.scope as usize],
   [b"SMART".as_slice(),b"PREFIX",b"EXACT"][self.matching as usize],
   [b"BEST".as_slice(),b"A-Z",b"Z-A"][self.sort as usize],
   if self.aliases{b"ALIAS".as_slice()}else{b"NO ALIAS"} ];
  let mut out=[b' ';26];let mut n=0;
  for word in words{if n>0{n+=1;}out[n..n+word.len()].copy_from_slice(word);n+=word.len();}
  (out,n)
 }
}
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Default)]
pub(crate) struct QueryHistory{items:[Option<QuerySnapshot>;4]}
#[cfg(not(feature="slint-about"))]
impl QueryHistory{
 pub(crate) fn item(&self,slot:usize)->Option<QuerySnapshot>{self.items.get(slot).copied().flatten()}
 pub(crate) fn remember(&mut self,entry:QuerySnapshot){
  if entry.rejected||trim_spaces(entry.query()).is_empty(){return;}
  let last=self.items.iter().position(|&value|value==Some(entry)).unwrap_or(3);
  self.items.copy_within(..last,1);self.items[0]=Some(entry);
 }
 pub(crate) fn clear(&mut self){self.items.fill(None);}
}
#[derive(Clone)]
pub(crate) struct Palette{
 bytes:[u8;QUERY_LIMIT],len:usize,count:usize,page:usize,
 #[cfg(feature="slint-about")] ranked:[Option<Command>;INDEX.len()],
 // Only stable static catalog IDs are retained in native result slots.
 // The command itself is recovered from INDEX after a count check.
 #[cfg(not(feature="slint-about"))] ranked:[u8;INDEX.len()],
 scope:u8, matching:u8, sort:u8, aliases:bool, before_clear:Option<([u8;QUERY_LIMIT],usize)>,
 #[cfg(not(feature="slint-about"))] cursor:usize,
 #[cfg(not(feature="slint-about"))] before_clear_cursor:usize,
 #[cfg(not(feature="slint-about"))] rejected:bool,
 #[cfg(not(feature="slint-about"))] before_clear_rejected:bool,
 #[cfg(not(feature="slint-about"))] previous_edit:Option<([u8;QUERY_LIMIT],usize,usize,bool)>,
 #[cfg(not(feature="slint-about"))] edit_undone:bool,
 #[cfg(not(feature="slint-about"))]
 previous_rules:Option<(u8,u8,u8,bool)>,
 #[cfg(not(feature="slint-about"))]
 rules_undone:bool,
 #[cfg(not(feature="slint-about"))] relaxation:Option<Relaxation>,
 #[cfg(not(feature="slint-about"))] review:bool,
 #[cfg(not(feature="slint-about"))] preview:Option<Command>,
}
impl Palette{
 pub(crate) fn new()->Self{
  let mut p=Self{bytes:[0;QUERY_LIMIT],len:0,count:0,page:0,scope:0,matching:0,sort:0,aliases:true,before_clear:None,
   #[cfg(feature="slint-about")] ranked:[None;INDEX.len()],
   #[cfg(not(feature="slint-about"))] ranked:[0;INDEX.len()],
   #[cfg(not(feature="slint-about"))] cursor:0,
   #[cfg(not(feature="slint-about"))] before_clear_cursor:0,
   #[cfg(not(feature="slint-about"))] rejected:false,
   #[cfg(not(feature="slint-about"))] before_clear_rejected:false,
   #[cfg(not(feature="slint-about"))] previous_edit:None,
   #[cfg(not(feature="slint-about"))] edit_undone:false,
   #[cfg(not(feature="slint-about"))] previous_rules:None,
   #[cfg(not(feature="slint-about"))] rules_undone:false,
   #[cfg(not(feature="slint-about"))] relaxation:None,
   #[cfg(not(feature="slint-about"))] review:false,
   #[cfg(not(feature="slint-about"))] preview:None};
  p.refresh();p
 }
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn review_mode(&self)->bool{self.review}
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn toggle_review(&mut self){if self.preview.is_none(){self.review=!self.review;}}
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn preview(&self)->Option<Command>{self.preview}
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn preview_match_reason(&self)->Option<&'static [u8]>{
  let row=self.preview?;
  if !self.has_ranked(row){return None;}
  let query=trim_spaces(self.query());
  if query.is_empty(){return Some(b"NO QUERY");}
  if row.label==query{return Some(b"EXACT MATCH");}
  if row.label.starts_with(query){return Some(b"PREFIX MATCH");}
  let sources=query.split(|&b|b==b' ').filter(|w|!w.is_empty())
   .fold(0,|mask,w|mask|word_source(row,w,self.aliases));
  Some(match sources{
   1=>b"TITLE MATCH",
   2=>b"ALIAS MATCH",
   4=>b"TYPE MATCH",
   _=>b"MIXED MATCH",
  })
 }
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn select(&mut self,command:Command)->Option<Command>{
  if self.preview.is_some() || !self.has_ranked(command){return None;}
  if self.review{self.preview=Some(command);None}else{Some(command)}
 }
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn preview_recent(&mut self, command:Command) {
  // The shell supplies a committed route from the same static index.
  // Recent actions always require the existing separate Open confirmation.
  if self.preview.is_none()&&INDEX.contains(&command){self.preview=Some(command);}
 }
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn cancel_preview(&mut self){self.preview=None;}
 pub(crate) fn query(&self)->&[u8]{&self.bytes[..self.len]}
 pub(crate) fn count(&self)->usize{self.count}
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn snapshot(&self)->QuerySnapshot{
  QuerySnapshot{bytes:self.bytes,len:self.len as u8,cursor:self.cursor as u8,scope:self.scope,matching:self.matching,sort:self.sort,aliases:self.aliases,rejected:self.rejected}
 }
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn successful_query(&self,command:Command)->Option<QuerySnapshot>{
  if self.rejected||trim_spaces(self.query()).is_empty()||!self.has_ranked(command){return None;}
  let mut saved=self.snapshot();saved.cursor=saved.len;Some(saved)
 }
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn recall_query(&mut self,saved:QuerySnapshot){
  self.bytes=saved.bytes;self.len=usize::from(saved.len);self.cursor=usize::from(saved.cursor);
  self.scope=saved.scope;self.matching=saved.matching;self.sort=saved.sort;
  self.aliases=saved.aliases;self.rejected=saved.rejected;
  self.preview=None;self.page=0;self.before_clear=None;self.previous_edit=None;
  self.edit_undone=false;self.previous_rules=None;self.rules_undone=false;self.refresh();
 }

 #[cfg(not(feature="slint-about"))]
 pub(crate) fn next_rule_preview(&self,action:Refine)->Option<[u8;15]>{
  if self.preview.is_some()||self.rejected{return None;}
  let (mut scope,mut matching,mut aliases)=(self.scope,self.matching,self.aliases);
  let label:&[u8]=match action{
   Refine::Scope=>{scope=(scope+1)%3;[b"ALL".as_slice(),b"APPS",b"VIEWS"][scope as usize]},
   Refine::Match=>{matching=(matching+1)%3;[b"SMART".as_slice(),b"PREFIX",b"EXACT"][matching as usize]},
   Refine::Alias=>{aliases=!aliases;if aliases{b"ON"}else{b"OFF"}},
   _=>return None,
  };
  // Same index, score and scope policy as the live ranked results.
  let count=INDEX.iter().filter(|&&entry|scope_allows(entry,scope)&&score(entry,self.query(),matching,aliases)>0).count();
  let mut out=[b' ';15];out[..5].copy_from_slice(b"NEXT ");
  out[5..5+label.len()].copy_from_slice(label);
  let end=6+label.len();out[end]=b'0'+(count/10)as u8;out[end+1]=b'0'+(count%10)as u8;
  Some(out)
 }

 #[cfg(not(feature="slint-about"))]
 pub(crate) fn cursor(&self)->usize{self.cursor}
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn rejected(&self)->bool{self.rejected}
 #[cfg(not(feature="slint-about"))]
 pub(crate) fn place_cursor(&mut self,position:usize){
  if self.preview.is_none(){self.cursor=position.min(self.len);}
 }
 pub(crate) fn key(&mut self,key:u8){
  #[cfg(not(feature="slint-about"))]
  {
   if self.preview.is_some(){return;}
   if key==0{
    if self.len>0{self.before_clear=Some((self.bytes,self.len));self.before_clear_cursor=self.cursor;self.before_clear_rejected=self.rejected;}
    self.bytes.fill(0);self.len=0;self.cursor=0;self.rejected=false;self.previous_edit=None;self.edit_undone=false;
   }else{
    let prior=(self.bytes,self.len,self.cursor,self.rejected);
    match query_edit(&mut self.bytes,&mut self.len,&mut self.cursor,&mut self.rejected,key){
     QueryChange::Text=>{self.previous_edit=Some(prior);self.edit_undone=false;},
     QueryChange::Rejected|QueryChange::Recovered=>{},
     _=>return,
    }
   }
  }
  #[cfg(feature="slint-about")]
  match key{
   0=>{if self.len>0{self.before_clear=Some((self.bytes,self.len));}self.bytes.fill(0);self.len=0;},
   8|127 if self.len>0=>{self.len-=1;self.bytes[self.len]=0;},
   b if self.len<QUERY_LIMIT&&(b.is_ascii_alphanumeric()||b==b' ')=>{
    self.bytes[self.len]=b.to_ascii_uppercase();self.len+=1;
   },
   _=>return,
  }
  self.page=0;
  self.refresh();
 }
 #[cfg(not(feature="slint-about"))]
 fn ranked_at(&self,index:usize)->Option<Command>{
  if index>=self.count{return None;}
  INDEX.get(usize::from(*self.ranked.get(index)?)).copied()
 }
 #[cfg(not(feature="slint-about"))]
 fn has_ranked(&self,command:Command)->bool{
  self.ranked[..self.count].iter().any(|&id|INDEX[usize::from(id)]==command)
 }
 fn refresh(&mut self){
  self.count=0;
  #[cfg(feature="slint-about")] self.ranked.fill(None);
  #[cfg(not(feature="slint-about"))]
  if self.rejected{self.relaxation=None;return;}
  #[cfg(feature="slint-about")]
  for weight in (1..=4).rev(){
   for entry in INDEX{
    let app=entry.category==b"APP";
    if (self.scope==1&&!app)||(self.scope==2&&app){continue;}
    if score(entry,self.query(),self.matching,self.aliases)==weight{
     self.ranked[self.count]=Some(entry);self.count+=1;
    }
   }
  }
  #[cfg(not(feature="slint-about"))]
  {
   // One score per eligible catalog record. Walk the compact weight lanes
   // in the previous descending order, retaining catalog order for ties.
   let mut weights=[0u8;INDEX.len()];
   for (id,entry) in INDEX.into_iter().enumerate(){
    if scope_allows(entry,self.scope){weights[id]=score(entry,self.query(),self.matching,self.aliases);}
   }
   for weight in (1..=4).rev(){
    for (id,value) in weights.into_iter().enumerate(){
     if value==weight{self.ranked[self.count]=id as u8;self.count+=1;}
    }
   }
  }
  if self.sort!=0{
   let asc=self.sort==1;
   // Stable insertion sort on bounded fixed entries, no allocation.
   for i in 1..self.count{
    let mut j=i;
    while j>0{
     #[cfg(feature="slint-about")] let (Some(a),Some(b))=(self.ranked[j-1],self.ranked[j]) else{break;};
     #[cfg(not(feature="slint-about"))] let (a,b)=(INDEX[usize::from(self.ranked[j-1])],INDEX[usize::from(self.ranked[j])]);
     if (asc&&a.label<=b.label)||(!asc&&a.label>=b.label){break;}
     self.ranked.swap(j-1,j);j-=1;
    }
   }
  }
  #[cfg(not(feature="slint-about"))]
  {self.relaxation=self.find_relaxation();}
 }
 pub(crate) fn refined(&self)->bool{self.scope!=0||self.matching!=0||self.sort!=0||!self.aliases}
 pub(crate) fn full(&self)->bool{self.len==QUERY_LIMIT}
 pub(crate) fn label(&self,a:Refine)->&'static [u8]{
  match a{
   Refine::Scope=>[b"SCOPE ALL".as_slice(),b"SCOPE APPS",b"SCOPE VIEWS"][self.scope as usize],
   Refine::Match=>[b"MATCH SMART".as_slice(),b"MATCH PREFIX",b"MATCH EXACT"][self.matching as usize],
   Refine::Sort=>[b"ORDER BEST".as_slice(),b"ORDER A TO Z",b"ORDER Z TO A"][self.sort as usize],
   Refine::Alias=>if self.aliases{b"ALIASES ON"}else{b"ALIASES OFF"},
   Refine::Word=>b"DELETE WORD",Refine::Reset=>b"RESET FILTER",
   Refine::First=>b"FIRST PAGE",Refine::Last=>b"LAST PAGE",
   Refine::UndoClear=>{
    #[cfg(not(feature="slint-about"))] {
     if self.len>0&&self.before_clear.is_some(){return b"SWAP QUERIES";}
     if self.before_clear.is_none()&&self.previous_edit.is_some(){return if self.edit_undone{b"REDO EDIT"}else{b"UNDO EDIT"};}
    }
    b"UNDO CLEAR"
   },
   #[cfg(not(feature="slint-about"))]
   Refine::RecoverRules=>if self.rules_undone{b"REDO FILTER"}else{b"UNDO FILTER"},
   #[cfg(not(feature="slint-about"))]
   Refine::Relax=>b"RELAX FILTER",
  }
 }
 pub(crate) fn enabled(&self,a:Refine)->bool{
  match a{
   Refine::Word=>{
    #[cfg(not(feature="slint-about"))] {self.cursor>0}
    #[cfg(feature="slint-about")] {self.len>0}
   },
   Refine::Reset=>self.refined(),
   Refine::First=>self.can_page(false),Refine::Last=>self.can_page(true),
   Refine::UndoClear=>{
    #[cfg(not(feature="slint-about"))] {self.before_clear.is_some()||self.previous_edit.is_some()}
    #[cfg(feature="slint-about")] {self.before_clear.is_some()}
   },
   #[cfg(not(feature="slint-about"))]
   Refine::RecoverRules=>self.previous_rules.is_some(),
   #[cfg(not(feature="slint-about"))]
   Refine::Relax=>self.relaxation.is_some(),_=>true}
 }
 pub(crate) fn refine(&mut self,a:Refine){
  if !self.enabled(a){return;}
  #[cfg(not(feature="slint-about"))]
  if matches!(a,Refine::Scope|Refine::Match|Refine::Sort|Refine::Alias|Refine::Reset|Refine::Relax){
   self.previous_rules=Some((self.scope,self.matching,self.sort,self.aliases));
   self.rules_undone=false;
  }
  match a{
   Refine::Scope=>self.scope=(self.scope+1)%3,
   Refine::Match=>self.matching=(self.matching+1)%3,
   Refine::Sort=>self.sort=(self.sort+1)%3,
   Refine::Alias=>self.aliases=!self.aliases,
   Refine::Word=>{
    #[cfg(not(feature="slint-about"))] {
     let prior=(self.bytes,self.len,self.cursor,self.rejected);
     query_delete_word(&mut self.bytes,&mut self.len,&mut self.cursor);
     if (self.bytes,self.len)!= (prior.0,prior.1){self.rejected=false;self.previous_edit=Some(prior);self.edit_undone=false;}
    }
    #[cfg(feature="slint-about")]
    {
     while self.len>0&&self.bytes[self.len-1]==b' '{self.len-=1;}
     while self.len>0&&self.bytes[self.len-1]!=b' '{self.len-=1;}
     while self.len>0&&self.bytes[self.len-1]==b' '{self.len-=1;}
     self.bytes[self.len..].fill(0);
    }
   },
   Refine::Reset=>{self.scope=0;self.matching=0;self.sort=0;self.aliases=true;},
   Refine::First=>{self.page=0;return;},
   Refine::Last=>{self.page=self.count.div_ceil(PAGE_SIZE).saturating_sub(1);return;},
   Refine::UndoClear=>{if let Some((bytes,len))=self.before_clear.take(){
    #[cfg(not(feature="slint-about"))] {
     // Restoring a cleared query from an empty field stays single-use.
     // If a new query is already typed, swap instead of discarding work.
     let saved_cursor=self.before_clear_cursor;let saved_rejected=self.before_clear_rejected;
     if self.len>0{self.before_clear=Some((self.bytes,self.len));self.before_clear_cursor=self.cursor;self.before_clear_rejected=self.rejected;}
     self.cursor=saved_cursor.min(len);self.rejected=saved_rejected;self.previous_edit=None;self.edit_undone=false;
    }
    self.bytes=bytes;self.len=len;
   }else{
    #[cfg(not(feature="slint-about"))]
    if let Some((bytes,len,cursor,rejected))=self.previous_edit{
     self.previous_edit=Some((self.bytes,self.len,self.cursor,self.rejected));
     self.bytes=bytes;self.len=len;self.cursor=cursor.min(len);self.rejected=rejected;self.edit_undone=!self.edit_undone;
    }
   }},
   #[cfg(not(feature="slint-about"))]
   Refine::Relax=>{
    if let Some(plan)=self.relaxation{(self.scope,self.matching,self.aliases)=self.relaxed_rules(plan.mask);}
   },
   #[cfg(not(feature="slint-about"))]
   Refine::RecoverRules=>{
    if let Some((scope,matching,sort,aliases))=self.previous_rules{
     self.previous_rules=Some((self.scope,self.matching,self.sort,self.aliases));
     (self.scope,self.matching,self.sort,self.aliases)=(scope,matching,sort,aliases);
     self.rules_undone=!self.rules_undone;
    }
   },
  }
  self.page=0;self.refresh();
 }
 pub(crate) fn item(&self,slot:usize)->Option<Command>{
  if slot>=PAGE_SIZE{return None;}
  #[cfg(feature="slint-about")] {self.ranked.get(self.page*PAGE_SIZE+slot).copied().flatten()}
  #[cfg(not(feature="slint-about"))] {self.ranked_at(self.page*PAGE_SIZE+slot)}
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
 /// Keep the compact field stable for one- and two-digit result counts.
 pub(crate) fn page_status(&self)->[u8;15]{
  #[cfg(feature="slint-about")]
  let mut display={let mut field=*b"0 RESULTS  0/0 ";field[0]+=self.count as u8;field};
  #[cfg(not(feature="slint-about"))]
  let mut display=if self.count<10{
   let mut field=*b"0 RESULTS  0/0 ";
   field[0]+=self.count as u8;field
  }else{
   let mut field=*b"00 RESULTS 0/0 ";
   field[0]+=(self.count/10) as u8;field[1]+=(self.count%10) as u8;field
  };
  if self.count>0{
   display[11]+=(self.page+1) as u8;
   display[13]+=self.count.div_ceil(PAGE_SIZE) as u8;
  }
  display
 }
}

#[cfg(all(test,not(feature="slint-about")))]
mod query_history_contract{
 use super::*;
 fn typed(query:&[u8])->Palette{let mut p=Palette::new();for &b in query{p.key(b);}p}
 #[test]
 fn successful_queries_retain_four_distinct_rules_and_never_capture_invalid_or_blank(){
  let mut history=QueryHistory::default();
  let blank=Palette::new();assert!(blank.successful_query(INDEX[0]).is_none());
  let mut invalid=typed(b"12345678901234567");assert!(invalid.rejected());
  assert!(invalid.successful_query(INDEX[0]).is_none());
  invalid.recall_query(blank.snapshot());assert!(!invalid.rejected());
  let mut p=typed(b"CONSOLE");let command=p.single().unwrap();
  assert!(p.successful_query(INDEX[0]).is_none());p.place_cursor(2);
  let first=p.successful_query(command).unwrap();assert_eq!(first.cursor,first.len);
  history.remember(first);history.remember(first);assert!(history.item(1).is_none());
  p.refine(Refine::Sort);let second=p.successful_query(command).unwrap();history.remember(second);
  assert_eq!(history.item(0),Some(second));assert_eq!(history.item(1),Some(first));
  for q in [b"HELP".as_slice(),b"JOURNAL",b"WORK AREA USAGE"]{
   let p=typed(q);history.remember(p.successful_query(p.single().unwrap()).unwrap());
  }
  assert_eq!(history.items.iter().flatten().count(),4);assert!(!history.items.contains(&Some(first)));
  assert_eq!(history.item(0).unwrap().query(),b"WORK AREA USAGE");history.clear();assert!(history.item(0).is_none());
 }
 #[test]
 fn recall_recomputes_exact_results_preserving_review_preference_and_no_route(){
  let mut source=typed(b"OPEN");source.refine(Refine::Scope);source.refine(Refine::Sort);
  let saved=source.successful_query(source.item(0).unwrap()).unwrap();
  let mut dest=typed(b"CONSOLE");dest.toggle_review();
  assert_eq!(dest.select(dest.single().unwrap()),None);assert!(dest.preview().is_some());
  dest.recall_query(saved);assert!(dest.preview().is_none()&&dest.review_mode());
  assert_eq!(dest.snapshot(),saved);assert_eq!(dest.count(),source.count());
  for i in 0..dest.count(){assert_eq!(dest.ranked_at(i),source.ranked_at(i));}
  assert!(!dest.enabled(Refine::UndoClear));assert!(!dest.enabled(Refine::RecoverRules));
  for scope in 0..3{for matching in 0..3{for sort in 0..3{for aliases in [true,false]{
   let mut snap=saved;snap.scope=scope;snap.matching=matching;snap.sort=sort;snap.aliases=aliases;
   let (label,n)=snap.summary();assert!(n<=label.len());assert!(label[..n].iter().all(|b|b.is_ascii_graphic()||*b==b' '));
  }}}}
 }
}

#[cfg(all(test,not(feature="slint-about")))]
mod packed_rank_contract {
 use super::*;
 fn reference(query:&[u8],scope:u8,matching:u8,sort:u8,aliases:bool)->Vec<Command>{
  let mut expected=Vec::new();
  for weight in (1..=4).rev(){for entry in INDEX{
   if scope_allows(entry,scope)&&score(entry,query,matching,aliases)==weight{expected.push(entry);}
  }}
  if sort!=0{expected.sort_by(|a,b|if sort==1{a.label.cmp(b.label)}else{b.label.cmp(a.label)});}
  expected
 }
 #[test]
 fn packed_ranking_matches_original_complete_stable_catalog_model(){
  let mut queries=vec![Vec::new(),b" ".to_vec(),b"NO SUCH VIEW".to_vec(),b"VIEW CONTRAST".to_vec(),b"TERMINAL SHELL".to_vec()];
  for command in INDEX{
   for text in [command.label,command.keywords]{
    queries.push(text[..text.len().min(QUERY_LIMIT)].to_vec());
    for word in text.split(|&b|b==b' '){
     let n=word.len().min(QUERY_LIMIT);
     for i in 1..=n{queries.push(word[..i].to_vec());}
    }
   }
  }
  queries.sort();queries.dedup();
  let mut p=Palette::new();
  for query in &queries{
   p.bytes.fill(0);p.bytes[..query.len()].copy_from_slice(query);p.len=query.len();p.cursor=p.len;
   for scope in 0..3{for matching in 0..3{for sort in 0..3{for aliases in [true,false]{
    p.scope=scope;p.matching=matching;p.sort=sort;p.aliases=aliases;p.page=0;p.refresh();
    let expected=reference(query,scope,matching,sort,aliases);
    assert_eq!(p.count,expected.len(),"query={query:?} scope={scope} matching={matching} sort={sort} aliases={aliases}");
    assert_eq!((0..p.count).map(|i|p.ranked_at(i).unwrap()).collect::<Vec<_>>(),expected);
    for i in 0..INDEX.len(){assert_eq!(p.has_ranked(INDEX[i]),expected.contains(&INDEX[i]));}
    for page in 0..expected.len().div_ceil(PAGE_SIZE).max(1){
     p.page=page;for slot in 0..PAGE_SIZE{assert_eq!(p.item(slot),expected.get(page*PAGE_SIZE+slot).copied());}
    }
    assert_eq!(p.ranked_at(p.count),None);
   }}}}
  }
  p.rejected=true;p.refresh();assert_eq!(p.count(),0);assert!(p.ranked_at(0).is_none());assert!(!p.has_ranked(INDEX[0]));
 }
 #[test]
 fn rejected_and_replaced_query_cannot_reuse_stale_catalog_ids(){
  let mut p=Palette::new();assert!(p.has_ranked(INDEX[0]));
  for &b in b"WORK AREA USAGE"{p.key(b);}
  let row=p.single().unwrap();assert_eq!(row.target,Target::WindowOverlap);
  p.key(b'X');p.key(b'Y');assert!(p.rejected());assert_eq!(p.count(),0);
  assert_eq!(p.select(row),None);assert!(p.preview().is_none());
  p.key(8);p.key(8);assert_eq!(p.single(),Some(row));
  p.key(0);for &b in b"CONSOLE"{p.key(b);}
  assert_eq!(p.single().unwrap().target,Target::Terminal);assert_eq!(p.select(row),None);
 }
}

#[cfg(test)]
mod refinements {
 use super::*;
 fn typed(p:&mut Palette,q:&[u8]){for &b in q{p.key(b);}}
 #[test]
 fn scope_and_order_do_not_duplicate_commands(){
  let mut p=Palette::new();p.refine(Refine::Scope);
  assert_eq!(p.count(),if cfg!(feature="slint-about"){2}else{3});
  assert_eq!(p.item(0).unwrap().target,Target::Files);
  p.refine(Refine::Scope);
  assert_eq!(p.count(),if cfg!(feature="slint-about"){6}else{29});
  p.refine(Refine::Sort);
  assert_eq!(p.item(0).unwrap().target,Target::About);
  p.refine(Refine::Sort);
  #[cfg(not(feature="slint-about"))]
  assert_eq!(p.item(0).unwrap().target,Target::WindowVisibility);
  #[cfg(feature="slint-about")]
  assert_eq!(p.item(0).unwrap().target,Target::Shortcuts);
  p.refine(Refine::Last);assert!(p.can_page(false));
  #[cfg(not(feature="slint-about"))]
  {assert_eq!(p.item(0).unwrap().target,Target::About);assert!(p.item(1).is_none());assert!(p.move_page(false));assert_eq!(p.item(0).unwrap().target,Target::Calculator);assert_eq!(p.item(1).unwrap().target,Target::Appearance);assert_eq!(p.item(2).unwrap().target,Target::Accessibility);assert_eq!(p.item(3).unwrap().target,Target::AccessTools);}
  #[cfg(feature="slint-about")]
  {assert_eq!(p.item(1).unwrap().target,Target::About);assert!(p.item(2).is_none());}
  p.refine(Refine::First);assert!(!p.can_page(false));
 }
 #[test]
 fn matching_modes_aliases_and_word_delete_keep_scope(){
  let mut p=Palette::new();typed(&mut p,b"help");
  assert_eq!(p.single().unwrap().target,Target::Shortcuts);
  p.refine(Refine::Alias);assert_eq!(p.count(),0);
  p.refine(Refine::Reset);assert_eq!(p.count(),1);assert_eq!(p.query(),b"HELP");
  p.key(0);typed(&mut p,b"open file");
  p.refine(Refine::Match);assert_eq!(p.single().unwrap().target,Target::Files);
  p.refine(Refine::Match);assert_eq!(p.count(),0);
  p.refine(Refine::Word);assert_eq!(p.query(),b"OPEN");assert_eq!(p.count(),0);
  p.refine(Refine::Match);assert_eq!(p.count(),if cfg!(feature="slint-about"){3}else{4});
 }
 #[test]
 fn clear_can_be_undone_without_resetting_filters(){
  let mut p=Palette::new();p.refine(Refine::Scope);
  typed(&mut p,b"open terminal");p.key(0);
  assert_eq!(p.count(),if cfg!(feature="slint-about"){2}else{3});
  p.refine(Refine::UndoClear);
  assert_eq!(p.single().unwrap().target,Target::Terminal);
  assert!(!p.enabled(Refine::UndoClear));
  p.key(0);typed(&mut p,b"12345678901234567");assert!(p.full());
  assert_eq!(p.query(),b"1234567890123456");
 }
}

#[cfg(all(test,not(feature="slint-about")))]
mod recovery {
 use super::*;
 #[test]
 fn recover_rules_replays_only_last_edit_and_preserves_current_query(){
  let mut p=Palette::new();
  assert!(!p.enabled(Refine::RecoverRules));
  for &b in b"help"{p.key(b);}
  p.refine(Refine::Scope); // APP excludes Help.
  assert_eq!(p.count(),0);
  p.refine(Refine::RecoverRules);
  assert_eq!(p.single().unwrap().target,Target::Shortcuts);
  assert_eq!(p.label(Refine::RecoverRules),b"REDO FILTER");
  p.refine(Refine::RecoverRules);
  assert_eq!(p.count(),0);
  assert_eq!(p.label(Refine::RecoverRules),b"UNDO FILTER");
  p.refine(Refine::Reset);
  p.refine(Refine::RecoverRules);
  assert_eq!(p.count(),0);
  p.key(0);
  for &b in b"files"{p.key(b);}
  p.refine(Refine::RecoverRules);
  assert_eq!(p.query(),b"FILES");
  assert_eq!(p.single().unwrap().target,Target::Files);
  p.refine(Refine::UndoClear);
  assert_eq!(p.query(),b"HELP");
  assert_eq!(p.single().unwrap().target,Target::Shortcuts);
 }
 #[test]
 fn new_rule_edit_supersedes_redo_and_recovery_resets_page(){
  let mut p=Palette::new();
  p.refine(Refine::Sort);
  p.refine(Refine::RecoverRules);
  p.refine(Refine::Alias);
  assert_eq!(p.label(Refine::RecoverRules),b"UNDO FILTER");
  p.refine(Refine::Last);
  assert!(p.can_page(false));
  p.refine(Refine::RecoverRules);
  assert!(!p.can_page(false));
  assert_eq!(p.label(Refine::Sort),b"ORDER BEST");
  assert_eq!(p.label(Refine::Alias),b"ALIASES ON");
 }
}

// Native-only zero-result aid. A plan is derived from the *same* bounded
// command index, scope gate and score function that populate real results.
// No query rewrite, sort change, secondary search implementation or launch.
#[cfg(not(feature="slint-about"))]
fn scope_allows(entry:Command,scope:u8)->bool{
 let app=entry.category==b"APP";
 scope==0||(scope==1&&app)||(scope==2&&!app)
}
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) struct Relaxation{mask:u8,count:u8}
#[cfg(not(feature="slint-about"))]
impl Relaxation{
 pub(crate) fn label(self)->&'static [u8]{
  match self.mask{
   1=>b"ALLOW ALL SCOPE",2=>b"USE SMART MATCH",4=>b"ENABLE ALIASES",
   3=>b"ALL SCOPE + SMART MATCH",5=>b"ALL SCOPE + ALIASES",
   6=>b"SMART MATCH + ALIASES",_=>b"ALL + SMART + ALIASES",
  }
 }
 pub(crate) fn count_label(self)->[u8;18]{
  let mut label=*b"RECOVER 00 RESULTS";label[8]+=self.count/10;label[9]+=self.count%10;label
 }
}
#[cfg(not(feature="slint-about"))]
impl Palette{
 pub(crate) fn relaxation(&self)->Option<Relaxation>{self.relaxation}
 fn relaxed_rules(&self,mask:u8)->(u8,u8,bool){
  (if mask&1!=0{0}else{self.scope},if mask&2!=0{0}else{self.matching},self.aliases||mask&4!=0)
 }
 fn find_relaxation(&self)->Option<Relaxation>{
  if self.count!=0||trim_spaces(self.query()).is_empty(){return None;}
  let active=u8::from(self.scope!=0)|u8::from(self.matching!=0)*2|u8::from(!self.aliases)*4;
  // All nonempty subsets ordered by number of actually changed rules;
  // within a tie favor retaining scope, then retaining matching mode.
  for mask in [4u8,2,1,6,5,3,7]{
   if mask&active!=mask{continue;}
   let (scope,matching,aliases)=self.relaxed_rules(mask);
   let count=INDEX.iter().filter(|&&entry|scope_allows(entry,scope)&&score(entry,self.query(),matching,aliases)!=0).count();
   if count!=0{return Some(Relaxation{mask,count:count as u8});}
  }
  None
 }
}
#[cfg(all(test,not(feature="slint-about")))]
mod zero_result_recovery{
 use super::*;
 #[test]
 fn minimal_relaxation_restores_alias_only_and_keeps_scope_sort_query(){
  let mut p=Palette::new();p.refine(Refine::Scope);p.refine(Refine::Scope);
  p.refine(Refine::Sort);p.refine(Refine::Alias);
  for &c in b"help"{p.key(c);}
  assert_eq!(p.count(),0);
  assert_eq!(p.relaxation(),Some(Relaxation{mask:4,count:1}));
  assert_eq!(p.relaxation().unwrap().label(),b"ENABLE ALIASES");
  p.refine(Refine::Relax);
  assert_eq!(p.single().unwrap().target,Target::Shortcuts);
  assert_eq!(p.query(),b"HELP");assert_eq!(p.label(Refine::Sort),b"ORDER A TO Z");
  assert_eq!(p.label(Refine::Scope),b"SCOPE VIEWS");
  assert!(!p.enabled(Refine::Relax));
  p.refine(Refine::RecoverRules);assert_eq!(p.count(),0);
  assert_eq!(p.relaxation(),Some(Relaxation{mask:4,count:1}));
  p.refine(Refine::RecoverRules);assert_eq!(p.count(),1);
 }
 #[test]
 fn strict_multi_rule_plan_no_match_and_query_edits_recompute(){
  let mut p=Palette::new();p.refine(Refine::Scope);p.refine(Refine::Scope);
  p.refine(Refine::Match);p.refine(Refine::Match);p.refine(Refine::Alias);
  for &c in b"journal"{p.key(c);}
  assert_eq!(p.relaxation(),Some(Relaxation{mask:7,count:1}));
  assert_eq!(p.relaxation().unwrap().count_label(),*b"RECOVER 01 RESULTS");
  p.refine(Refine::Relax);assert_eq!(p.single().unwrap().target,Target::Notes);
  p.refine(Refine::RecoverRules);assert!(p.enabled(Refine::Relax));
  p.key(b'X');assert!(p.relaxation().is_none());p.refine(Refine::Relax);
  assert_eq!(p.count(),0);assert_eq!(p.query(),b"JOURNALX");
  p.key(8);assert!(p.relaxation().is_some());
 }
}

#[cfg(all(test,not(feature="slint-about")))]
mod query_edit_tests{
 use super::*;
 fn typed(p:&mut Palette,q:&[u8]){for &b in q{p.key(b);}}
 #[test]
 fn insertion_and_backspace_preserve_the_suffix_and_bound_the_buffer(){
  let mut p=Palette::new();typed(&mut p,b"hlep");
  p.key(b'{');p.key(b']');p.key(b']');p.key(8);p.key(b']');p.key(b'l');
  assert_eq!(p.query(),b"HELP");assert_eq!(p.cursor(),3);
  assert_eq!(p.single().unwrap().target,Target::Shortcuts);
  p.key(b'}');p.key(0);p.refine(Refine::UndoClear);
  assert_eq!(p.query(),b"HELP");assert_eq!(p.cursor(),4);
  p.key(b'{');p.key(8);assert_eq!(p.query(),b"HELP");
  p.key(0);typed(&mut p,b"1234567890123456");p.place_cursor(2);
  p.key(b'z');assert_eq!(p.query(),b"1234567890123456");assert_eq!(p.cursor(),2);assert!(p.rejected());
  p.key(8);assert!(!p.rejected());assert_eq!(p.query(),b"1234567890123456");
  p.key(8);p.key(b'z');assert_eq!(p.query(),b"1Z34567890123456");
  assert_eq!(p.cursor(),2);assert!(p.full());
 }
 #[test]
 fn rejected_command_query_cannot_select_a_prefix_and_recovery_preserves_its_guard(){
  let mut p=Palette::new();typed(&mut p,b"visibility      ");
  let original=p.single().unwrap();assert_eq!(original.target,Target::WindowVisibility);
  p.key(b'x');assert!(p.rejected());assert_eq!(p.count(),0);assert!(p.single().is_none());assert!(p.item(0).is_none());assert!(p.select(original).is_none());
  assert!(p.relaxation().is_none());assert!(p.next_rule_preview(Refine::Scope).is_none());
  p.refine(Refine::Scope);assert!(p.rejected());assert_eq!(p.count(),0);p.refine(Refine::RecoverRules);
  p.place_cursor(2);p.key(b'Y');assert_eq!(p.query(),b"VISIBILITY      ");assert_eq!(p.cursor(),2);
  p.key(0);assert!(!p.rejected());assert!(p.count()>1);
  p.refine(Refine::UndoClear);assert!(p.rejected());assert_eq!(p.cursor(),2);assert!(p.single().is_none());
  p.key(8);assert!(!p.rejected());assert_eq!(p.query(),b"VISIBILITY      ");assert_eq!(p.cursor(),2);
  assert_eq!(p.single(),Some(original));
  let mut p=Palette::new();typed(&mut p,b"visibility      x");assert!(p.rejected());
  p.refine(Refine::UndoClear);assert!(!p.rejected());assert_eq!(p.query().len(),15);
  p.refine(Refine::UndoClear);assert!(p.rejected());assert!(p.single().is_none());
  p.refine(Refine::Word);assert!(!p.rejected());assert!(p.query().is_empty());
 }
 #[test]
 fn query_swap_preserves_both_carets_rules_and_results_until_explicit_clear(){
  let mut p=Palette::new();p.refine(Refine::Scope);p.refine(Refine::Scope);
  typed(&mut p,b"help");p.place_cursor(2);p.key(0);
  assert_eq!(p.label(Refine::UndoClear),b"UNDO CLEAR");
  typed(&mut p,b"grid");p.place_cursor(1);let current=p.count();
  assert_eq!(p.label(Refine::UndoClear),b"SWAP QUERIES");
  p.refine(Refine::UndoClear);assert_eq!(p.query(),b"HELP");assert_eq!(p.cursor(),2);
  assert_eq!(p.single().unwrap().target,Target::Shortcuts);
  p.refine(Refine::UndoClear);assert_eq!(p.query(),b"GRID");assert_eq!(p.cursor(),1);assert_eq!(p.count(),current);
  assert_eq!(p.label(Refine::Scope),b"SCOPE VIEWS");
  p.key(0);p.refine(Refine::UndoClear);assert_eq!(p.query(),b"GRID");assert_eq!(p.cursor(),1);
  assert!(!p.enabled(Refine::UndoClear));
 }
 #[test]
 fn next_rule_preview_uses_exact_live_ranking_and_is_read_only(){
  for query in [b"".as_slice(),b"help",b"open",b"grid",b"not a route"]{
   let mut p=Palette::new();typed(&mut p,query);
   for _ in 0..3{
    for action in [Refine::Scope,Refine::Match,Refine::Alias]{
     let before=(p.query().to_vec(),p.cursor(),p.page_status(),p.scope,p.matching,p.aliases);
     let preview=p.next_rule_preview(action).unwrap();
     let mut changed=p.clone();changed.refine(action);
     let label=core::str::from_utf8(&preview).unwrap().trim();
     assert_eq!(label.split(' ').last().unwrap().parse::<usize>().unwrap(),changed.count());
     assert_eq!((p.query().to_vec(),p.cursor(),p.page_status(),p.scope,p.matching,p.aliases),before);
     p.refine(action);
    }
   }
  }
 }
 #[test]
 fn undo_and_redo_text_edits_restore_exact_caret_without_changing_rules(){
  let mut p=Palette::new();typed(&mut p,b"HELP");p.place_cursor(2);p.key(b'x');
  p.refine(Refine::Scope);p.refine(Refine::Scope);
  assert_eq!(p.query(),b"HEXLP");assert_eq!(p.cursor(),3);assert_eq!(p.label(Refine::UndoClear),b"UNDO EDIT");
  p.refine(Refine::UndoClear);assert_eq!(p.query(),b"HELP");assert_eq!(p.cursor(),2);
  assert_eq!(p.single().unwrap().target,Target::Shortcuts);assert_eq!(p.label(Refine::UndoClear),b"REDO EDIT");
  p.refine(Refine::UndoClear);assert_eq!(p.query(),b"HEXLP");assert_eq!(p.cursor(),3);
  p.key(8);assert_eq!(p.query(),b"HELP");assert_eq!(p.label(Refine::UndoClear),b"UNDO EDIT");
  p.refine(Refine::UndoClear);assert_eq!(p.query(),b"HEXLP");
  p.key(0);typed(&mut p,b"GRID");assert_eq!(p.label(Refine::UndoClear),b"SWAP QUERIES");
  p.refine(Refine::UndoClear);assert_eq!(p.query(),b"HEXLP");assert_eq!(p.label(Refine::Scope),b"SCOPE VIEWS");
  p.key(0);p.refine(Refine::UndoClear);assert!(!p.enabled(Refine::UndoClear));
 }
 #[test]
 fn cursor_motion_preserves_page_and_rules_and_delete_word_keeps_right_text(){
  let mut p=Palette::new();typed(&mut p,b"view");p.refine(Refine::Scope);p.refine(Refine::Scope);
  p.refine(Refine::Last);let page=p.page_status();assert!(p.can_page(false));
  p.place_cursor(2);p.key(b'[');assert_eq!(p.page_status(),page);
  assert_eq!(p.label(Refine::Scope),b"SCOPE VIEWS");
  p.key(0);typed(&mut p,b"system info");
  p.place_cursor(6);p.key(0);p.refine(Refine::UndoClear);
  assert_eq!(p.query(),b"SYSTEM INFO");assert_eq!(p.cursor(),6);
  p.refine(Refine::Word);assert_eq!(p.query(),b" INFO");assert_eq!(p.cursor(),0);
  assert!(!p.enabled(Refine::Word));assert_eq!(p.label(Refine::Scope),b"SCOPE VIEWS");
 }
 #[test]
 fn review_ignores_caret_movement_and_editing_until_back(){
  let mut p=Palette::new();typed(&mut p,b"help");p.place_cursor(2);
  let target=p.single().unwrap();p.toggle_review();assert!(p.select(target).is_none());
  p.place_cursor(0);typed(&mut p,b"{]x");p.key(8);
  assert_eq!(p.query(),b"HELP");assert_eq!(p.cursor(),2);assert_eq!(p.preview(),Some(target));
  p.cancel_preview();p.key(b']');assert_eq!(p.cursor(),3);
 }
}


#[cfg(all(test,not(feature="slint-about")))]
mod match_reason {
 use super::*;
 #[test]
 fn everyday_app_terms_reuse_exact_existing_app_routes(){
  for (query,target,mask) in [
   (b"DOCUMENTS".as_slice(),Target::Files,1),
   (b"COMMAND PROMPT",Target::Terminal,2),
   (b"TEXT EDITOR",Target::Notes,4),
   (b"JOURNAL",Target::Notes,4),
  ]{
   assert_eq!(app_search_mask(query),mask);
   let mut p=Palette::new();for &b in query{p.key(b);}
   let route=p.single().unwrap();assert_eq!(route.target,target);
   p.toggle_review();assert_eq!(p.select(route),None);
   assert_eq!(p.preview_match_reason(),Some(b"ALIAS MATCH".as_slice()));
   p.cancel_preview();p.refine(Refine::Alias);assert_eq!(p.count(),0);
  }
  for unsupported in [b"WORD PROCESSOR".as_slice(),b"WEB BROWSER",b"SPREADSHEET"]{
   assert_eq!(app_search_mask(unsupported),0);
  }
 }
 #[test]
 fn preview_reasons_come_from_the_active_ranked_index_and_not_a_second_search(){
  for (query,target,reason) in [
   (b"".as_slice(),Target::Files,b"NO QUERY".as_slice()),
   (b"  CONVERTER ",Target::Converter,b"EXACT MATCH"),
   (b"OPEN TER",Target::Terminal,b"PREFIX MATCH"),
   (b"TERMINAL",Target::Terminal,b"TITLE MATCH"),
   (b"CONSOLE",Target::Terminal,b"ALIAS MATCH"),
   (b"APP",Target::Terminal,b"TYPE MATCH"),
   (b"TERMINAL SHELL",Target::Terminal,b"MIXED MATCH"),
   (b"VIEW CONTRAST",Target::Accessibility,b"MIXED MATCH"),
  ]{
   let mut p=Palette::new();
   for &b in query{p.key(b);}
   let row=(0..p.count()).filter_map(|i|p.ranked_at(i)).find(|r|r.target==target).unwrap();
   p.toggle_review();assert_eq!(p.select(row),None);
   assert_eq!(p.preview_match_reason(),Some(reason));
   assert_eq!(p.query(),query);
   p.key(b'x');assert_eq!(p.preview_match_reason(),Some(reason));
   p.cancel_preview();assert_eq!(p.preview_match_reason(),None);
  }
  let mut p=Palette::new();for &b in b"CONSOLE"{p.key(b);}
  p.refine(Refine::Alias);assert_eq!(p.count(),0);
  p.preview_recent(INDEX[1]);assert_eq!(p.preview_match_reason(),None);
  p.cancel_preview();p.refine(Refine::Alias);p.refine(Refine::Match);
  assert_eq!(p.count(),0);
 }
}
