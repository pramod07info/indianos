//! Optional native desktop status tray; only compositor-owned facts enter it.
use super::{SceneRow, WindowFrame};
#[cfg(not(feature="slint-about"))]
use super::focus_layout::ReferenceState;

#[derive(Clone,Copy)]
pub(super) struct Snapshot {
 pub width:u16,pub height:u16,pub front:u8,pub windows:[WindowFrame;2],
 pub tiled:bool,pub pointer:(u16,u16),pub primary:bool,
 pub large_pointer:bool,pub mono_pointer:bool,pub contrast:bool,pub palette:&'static [u8],
 pub aids:u16,pub large_labels:bool,pub focus_outline:bool,pub cool_focus:bool,
 #[cfg(not(feature="slint-about"))] pub focus_reference:ReferenceState,
 #[cfg(not(feature="slint-about"))] pub access_flags:(u8,u16,u16),
}
#[derive(Clone,Copy,PartialEq,Eq,Default)]
pub(super) enum Pin{#[default] Active,Layout,Pointer,WorkArea,Visible,Palette,Resolution}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Page{Overview,Windows,Display,Input,Pins,Diagnostics,Geometry,Visual,Bounds,Checkpoint,CompareWindows,CompareDisplay,CompareVisual,
 #[cfg(not(feature="slint-about"))] SessionChanges,
 #[cfg(not(feature="slint-about"))] HistoryOptions,
 #[cfg(not(feature="slint-about"))] HistorySummary,
 #[cfg(not(feature="slint-about"))] HistoryGroup(u8),
 #[cfg(not(feature="slint-about"))] SessionChangeDetail,
 #[cfg(not(feature="slint-about"))] ConfirmSessionClear,
 #[cfg(not(feature="slint-about"))] CompareHeldInput,
 #[cfg(not(feature="slint-about"))] PointerEdges,
 #[cfg(not(feature="slint-about"))] CompareFocus,
 #[cfg(not(feature="slint-about"))] CompareFiles,
 #[cfg(not(feature="slint-about"))] CompareTerminal,
 #[cfg(not(feature="slint-about"))] ComparePointer,
 #[cfg(not(feature="slint-about"))] CompareAids,
 #[cfg(not(feature="slint-about"))] CompareAidGroup(u8),
}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Action{Open(Page),Back,Freeze,Resume,#[cfg(not(feature="slint-about"))] FocusLayout,#[cfg(not(feature="slint-about"))] BeginSessionClear,#[cfg(not(feature="slint-about"))] InspectSessionChange(u8),#[cfg(not(feature="slint-about"))] StepSessionAid(bool),#[cfg(not(feature="slint-about"))] StepSessionEntry(bool),#[cfg(not(feature="slint-about"))] ToggleHistory,#[cfg(not(feature="slint-about"))] ConfirmSessionClear,#[cfg(not(feature="slint-about"))] CancelSessionClear,SetPin(Pin),ResetPin,CaptureCheckpoint,ClearCheckpoint,#[cfg(not(feature="slint-about"))] UndoCheckpoint,#[cfg(not(feature="slint-about"))] RedoCheckpoint,#[cfg(not(feature="slint-about"))] UndoPin,#[cfg(not(feature="slint-about"))] RedoPin,Close}
#[derive(Clone,Copy)]
struct Button{label:&'static [u8],action:Action}
const HOME:[Button;7]=[
 Button{label:b"WINDOW DETAILS",action:Action::Open(Page::Windows)},
 Button{label:b"DISPLAY",action:Action::Open(Page::Display)},
 Button{label:b"INPUT",action:Action::Open(Page::Input)},
 Button{label:b"PIN A READOUT",action:Action::Open(Page::Pins)},
 Button{label:b"HOLD SNAPSHOT",action:Action::Freeze},
 Button{label:b"CLOSE",action:Action::Close},
 Button{label:b"DIAGNOSTICS",action:Action::Open(Page::Diagnostics)},
];
#[cfg(not(feature="slint-about"))]
const HOME_NATIVE:[Button;8]=[
 HOME[0],HOME[1],HOME[2],HOME[3],HOME[4],HOME[5],HOME[6],
 Button{label:b"UNDO PIN",action:Action::UndoPin},
];
const DETAIL:[Button;3]=[
 Button{label:b"BACK",action:Action::Back},
 Button{label:b"HOLD SNAPSHOT",action:Action::Freeze},
 Button{label:b"CLOSE",action:Action::Close},
];
#[cfg(not(feature="slint-about"))]
const WINDOW_DETAILS:[Button;4]=[
 DETAIL[0],DETAIL[1],DETAIL[2],Button{label:b"FOCUS LAYOUT",action:Action::FocusLayout},
];
#[cfg(not(feature="slint-about"))]
const POINTER_EDGES:Button=Button{label:b"POINTER EDGES",action:Action::Open(Page::PointerEdges)};
#[cfg(not(feature="slint-about"))]
const LIVE_INPUT:[Button;4]=[DETAIL[0],DETAIL[1],DETAIL[2],POINTER_EDGES];
#[cfg(not(feature="slint-about"))]
const HELD_INPUT:[Button;5]=[
 DETAIL[0],DETAIL[1],DETAIL[2],
 Button{label:b"COMPARE INPUT",action:Action::Open(Page::CompareHeldInput)},
 POINTER_EDGES,
];
const PINS:[Button;8]=[
 Button{label:b"PIN LAYOUT",action:Action::SetPin(Pin::Layout)},
 Button{label:b"PIN POINTER",action:Action::SetPin(Pin::Pointer)},
 Button{label:b"PIN WORK AREA",action:Action::SetPin(Pin::WorkArea)},
 Button{label:b"PIN VISIBLE",action:Action::SetPin(Pin::Visible)},
 Button{label:b"RESET PIN",action:Action::ResetPin},
 Button{label:b"BACK",action:Action::Back},
 Button{label:b"PIN PALETTE",action:Action::SetPin(Pin::Palette)},
 Button{label:b"PIN RESOLUTION",action:Action::SetPin(Pin::Resolution)},
];
const DIAGNOSTICS:[Button;6]=[
 Button{label:b"BACK",action:Action::Back},
 Button{label:b"DISPLAY EDGES",action:Action::Open(Page::Geometry)},
 Button{label:b"VISUAL AIDS",action:Action::Open(Page::Visual)},
 Button{label:b"WINDOW EDGES",action:Action::Open(Page::Bounds)},
 Button{label:b"HOLD SNAPSHOT",action:Action::Freeze},
 Button{label:b"CHECKPOINT",action:Action::Open(Page::Checkpoint)},
];
#[cfg(not(feature="slint-about"))]
const DIAGNOSTICS_NATIVE:[Button;8]=[
 DIAGNOSTICS[0],DIAGNOSTICS[1],DIAGNOSTICS[2],DIAGNOSTICS[3],DIAGNOSTICS[4],DIAGNOSTICS[5],
 Button{label:b"SESSION CHANGES",action:Action::Open(Page::SessionChanges)},
 Button{label:b"HISTORY OPTIONS",action:Action::Open(Page::HistoryOptions)},
];
const CHECKPOINT:[Button;6]=[
 Button{label:b"BACK",action:Action::Back},
 Button{label:b"SET CHECKPOINT",action:Action::CaptureCheckpoint},
 Button{label:b"COMPARE WINDOWS",action:Action::Open(Page::CompareWindows)},
 Button{label:b"COMPARE DISPLAY",action:Action::Open(Page::CompareDisplay)},
 Button{label:b"COMPARE VISUAL",action:Action::Open(Page::CompareVisual)},
 Button{label:b"CLEAR CHECKPT",action:Action::ClearCheckpoint},
];
#[cfg(not(feature="slint-about"))]
const CHECKPOINT_NATIVE:[Button;8]=[
 CHECKPOINT[0],CHECKPOINT[1],CHECKPOINT[2],CHECKPOINT[3],CHECKPOINT[4],CHECKPOINT[5],
 Button{label:b"UNDO REFERENCE",action:Action::UndoCheckpoint},
 Button{label:b"REDO REFERENCE",action:Action::RedoCheckpoint},
];
const COMPARE:[Button;2]=[
 Button{label:b"BACK",action:Action::Back},
 Button{label:b"CLOSE",action:Action::Close},
];
#[cfg(not(feature="slint-about"))]
const SESSION_HISTORY:[Button;7]=[
 COMPARE[0],COMPARE[1],Button{label:b"CLEAR CHANGES",action:Action::BeginSessionClear},
 Button{label:b"DETAIL 1",action:Action::InspectSessionChange(0)},
 Button{label:b"DETAIL 2",action:Action::InspectSessionChange(1)},
 Button{label:b"DETAIL 3",action:Action::InspectSessionChange(2)},
 Button{label:b"DETAIL 4",action:Action::InspectSessionChange(3)},
];
#[cfg(not(feature="slint-about"))]
const HISTORY_OPTIONS:[Button;4]=[
 COMPARE[0],COMPARE[1],Button{label:b"PAUSE HISTORY",action:Action::ToggleHistory},
 Button{label:b"CHANGE SUMMARY",action:Action::Open(Page::HistorySummary)},
];
#[cfg(not(feature="slint-about"))]
const HISTORY_GROUPS:[Button;5]=[
 COMPARE[0],COMPARE[1],
 Button{label:b"WINDOW AND FOCUS",action:Action::Open(Page::HistoryGroup(0))},
 Button{label:b"APPEARANCE",action:Action::Open(Page::HistoryGroup(1))},
 Button{label:b"ACCESS AND LABELS",action:Action::Open(Page::HistoryGroup(2))},
];
#[cfg(not(feature="slint-about"))]
const GROUP_ENTRIES:[Button;6]=[
 COMPARE[0],COMPARE[1],SESSION_HISTORY[3],SESSION_HISTORY[4],SESSION_HISTORY[5],SESSION_HISTORY[6],
];
#[cfg(not(feature="slint-about"))]
const SESSION_AID_PAGES:[Button;4]=[
 COMPARE[0],COMPARE[1],Button{label:b"PREVIOUS",action:Action::StepSessionAid(true)},Button{label:b"NEXT",action:Action::StepSessionAid(false)},
];
#[cfg(not(feature="slint-about"))]
const SESSION_ENTRY_PAGES:[Button;4]=[
 COMPARE[0],COMPARE[1],Button{label:b"NEWER ENTRY",action:Action::StepSessionEntry(true)},Button{label:b"OLDER ENTRY",action:Action::StepSessionEntry(false)},
];
#[cfg(not(feature="slint-about"))]
const SESSION_AID_ENTRY_PAGES:[Button;6]=[
 SESSION_AID_PAGES[0],SESSION_AID_PAGES[1],SESSION_AID_PAGES[2],SESSION_AID_PAGES[3],SESSION_ENTRY_PAGES[2],SESSION_ENTRY_PAGES[3],
];
#[cfg(not(feature="slint-about"))]
const SESSION_CONFIRM:[Button;2]=[
 Button{label:b"CANCEL",action:Action::CancelSessionClear},
 Button{label:b"CLEAR",action:Action::ConfirmSessionClear},
];
#[cfg(not(feature="slint-about"))]
const SESSION_STALE:[Button;1]=[SESSION_CONFIRM[0]];
#[cfg(not(feature="slint-about"))]
const WINDOW_COMPARE:[Button;5]=[
 COMPARE[0],COMPARE[1],
 Button{label:b"FILES VALUES",action:Action::Open(Page::CompareFiles)},
 Button{label:b"TERM VALUES",action:Action::Open(Page::CompareTerminal)},
 Button{label:b"FOCUS LAYOUT",action:Action::Open(Page::CompareFocus)},
];
#[cfg(not(feature="slint-about"))]
const AID_GROUPS:[Button;8]=[
 COMPARE[0],COMPARE[1],
 Button{label:b"POINTER MARKS",action:Action::Open(Page::CompareAidGroup(0))},
 Button{label:b"POINTER FOCUS",action:Action::Open(Page::CompareAidGroup(1))},
 Button{label:b"FOCUS LABELS",action:Action::Open(Page::CompareAidGroup(2))},
 Button{label:b"DESKTOP AIDS",action:Action::Open(Page::CompareAidGroup(3))},
 Button{label:b"MENU TITLE AIDS",action:Action::Open(Page::CompareAidGroup(4))},
 Button{label:b"WINDOW AIDS",action:Action::Open(Page::CompareAidGroup(5))},
];
#[cfg(not(feature="slint-about"))]
const VISUAL_COMPARE:[Button;4]=[
 COMPARE[0],COMPARE[1],
 Button{label:b"POINTER VALUES",action:Action::Open(Page::ComparePointer)},
 Button{label:b"AID VALUES",action:Action::Open(Page::CompareAids)},
];

#[cfg(not(feature="slint-about"))]
type AidMasks=(u8,u16,u16);
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,PartialEq,Eq)]
struct AidChange { before:AidMasks,after:AidMasks }
#[cfg(not(feature="slint-about"))]
impl AidChange {
 // Standard flags and all advanced/reading flags use their existing
 // authoritative control definitions. Only actual changed bits are shown.
 fn each(self,mut f:impl FnMut(&'static [u8],bool,bool)){
  for (label,mask) in [(b"WIDE POINTER".as_slice(),super::WIDE_POINTER),(b"MONO POINTER",super::MONO_POINTER),
   (b"HIGH CONTRAST",super::HIGH_CONTRAST),(b"STRONG FOCUS",super::STRONG_FOCUS),(b"FLAT WALLPAPER",super::FLAT_WALLPAPER)]{
   let before=self.before.0&mask!=0;let after=self.after.0&mask!=0;if before!=after{f(label,before,after);}
  }
  for group in 0..6{
   let (_,fields)=super::desktop_accessibility_extra::checkpoint_group(group);
   for &(label,reading,mask) in fields{
    let (before,after)=if reading{(self.before.2,self.after.2)}else{(self.before.1,self.after.1)};
    let before=before&mask!=0;let after=after&mask!=0;if before!=after{f(label,before,after);}
   }
  }
 }
 fn pages(self)->u8{let mut n=0;self.each(|_,_,_|n+=1);(n+3)/4}
}
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,PartialEq,Eq)]
struct SessionChange { aids:Option<AidChange>,style:Option<(super::appearance_studio::StyleSpec,super::appearance_studio::StyleSpec)>,kind:&'static [u8],value:&'static [u8],previous:Option<&'static [u8]>,movement:Option<((u16,u16),(u16,u16))> }

#[derive(Clone,Default)]
pub(super) struct Tray {
 page:Option<Page>,
 focus:Option<usize>,
 frozen:Option<Snapshot>,
 checkpoint:Option<Snapshot>,
 #[cfg(not(feature="slint-about"))] checkpoint_undo:Option<Option<Snapshot>>,
 #[cfg(not(feature="slint-about"))] checkpoint_redo:Option<Option<Snapshot>>,
 pin:Pin,
 #[cfg(not(feature="slint-about"))] pin_undo:Option<Pin>,
 #[cfg(not(feature="slint-about"))] pin_redo:Option<Pin>,
 #[cfg(not(feature="slint-about"))] changes:[Option<SessionChange>;4],
 #[cfg(not(feature="slint-about"))] clear_candidate:Option<[Option<SessionChange>;4]>,
 #[cfg(not(feature="slint-about"))] detail_entry:Option<(u8,SessionChange)>,
 #[cfg(not(feature="slint-about"))] detail_group:Option<u8>,
 #[cfg(not(feature="slint-about"))] aid_page:u8,
 #[cfg(not(feature="slint-about"))] history_paused:bool,
}
const WIDTH:i32=420;
const HEIGHT:i32=322;
const TOP:i32=55;
pub(super) const BAR_READOUT_WIDTH:i32=205;

impl Tray{
 pub fn is_open(&self)->bool{self.page.is_some()}
 pub fn open(&mut self){self.page=Some(Page::Overview);self.focus=None;self.frozen=None;
  #[cfg(not(feature="slint-about"))] {self.clear_candidate=None;self.detail_entry=None;self.detail_group=None;self.aid_page=0;}
 }
 pub fn close(&mut self){self.page=None;self.focus=None;self.frozen=None;
  #[cfg(not(feature="slint-about"))] {self.clear_candidate=None;self.detail_entry=None;self.detail_group=None;self.aid_page=0;}
 }
 // A committed compositor transition, not a raw input packet. Only a
 // fixed vocabulary of actual shell state is retained; no user text,
 // filesystem content, external event, or invented timestamp.
 #[cfg(not(feature="slint-about"))]
 pub(super) fn record_change(&mut self,kind:&'static [u8],value:&'static [u8]){
  self.push_change(SessionChange{aids:None,style:None,kind,value,previous:None,movement:None});
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn record_move(&mut self,kind:&'static [u8],from:(u16,u16),to:(u16,u16)){
  if from!=to{self.push_change(SessionChange{aids:None,style:None,kind,value:b"MOVED",previous:None,movement:Some((from,to))});}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn record_transition(&mut self,kind:&'static [u8],before:&'static [u8],after:&'static [u8]){
  if before!=after{self.push_change(SessionChange{aids:None,style:None,kind,value:after,previous:Some(before),movement:None});}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn record_style(&mut self,before:super::appearance_studio::StyleSpec,after:super::appearance_studio::StyleSpec){
  if before!=after{self.push_change(SessionChange{aids:None,style:Some((before,after)),kind:b"STYLE",value:b"APPLIED",previous:None,movement:None});}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn record_aids(&mut self,before:AidMasks,after:AidMasks){
  let change=AidChange{before,after};
  if change.pages()!=0{self.push_change(SessionChange{aids:Some(change),style:None,kind:b"VISUAL AIDS",value:b"CHANGED",previous:None,movement:None});}
 }
 #[cfg(not(feature="slint-about"))]
 fn detail_aids(&self)->Option<AidChange>{self.detail_entry.and_then(|(_,entry)|entry.aids)}
 #[cfg(not(feature="slint-about"))]
 fn adjacent_session_entry(&self,newer:bool)->Option<(u8,SessionChange)>{
  let (index,entry)=self.detail_entry?;
  if self.page!=Some(Page::SessionChangeDetail)||self.changes.get(usize::from(index)).copied().flatten()!=Some(entry){return None;}
  let mut next=index;
  loop{
   next=if newer{next.checked_sub(1)?}else{next.checked_add(1)?};
   let candidate=self.changes.get(usize::from(next)).copied().flatten()?;
   if self.detail_group.is_none_or(|group|Self::change_group(candidate)==group){return Some((next,candidate));}
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn push_change(&mut self,change:SessionChange){
  if self.history_paused{return;}
  self.changes.copy_within(..3,1);self.changes[0]=Some(change);
  if self.page==Some(Page::ConfirmSessionClear){self.clear_candidate=None;self.focus=None;}
  if self.page==Some(Page::SessionChangeDetail){self.detail_entry=None;self.aid_page=0;self.focus=None;}
  if self.page==Some(Page::SessionChanges)&&self.focus.is_some_and(|i|i>=3){self.focus=None;}
  if matches!(self.page,Some(Page::HistoryGroup(_)))&&self.focus.is_some_and(|i|i>=2){self.focus=None;}
 }
 #[cfg(not(feature="slint-about"))]
 fn change_group(entry:SessionChange)->u8{
  if entry.aids.is_some()||matches!(entry.kind,b"HINDI LABELS"|b"HINDI TITLES"|b"VISUAL AIDS"){2}
  else if entry.style.is_some()||matches!(entry.kind,b"THEME"|b"STYLE"){1}else{0}
 }
 #[cfg(not(feature="slint-about"))]
 fn group_entries(&self,group:u8)->impl Iterator<Item=(u8,SessionChange)>+'_{
  self.changes.iter().enumerate().filter_map(move |(i,entry)|entry.filter(|e|Self::change_group(*e)==group).map(|e|(i as u8,e)))
 }
 #[cfg(not(feature="slint-about"))]
 fn group_lines(&self,group:u8)->[Line;4]{
  let mut rows=[Line::new();4];
  for (row,(index,entry)) in rows.iter_mut().zip(self.group_entries(group)){
   row.number(u16::from(index)+1);row.push(b" ");row.push(entry.kind);row.push(b" ");row.push(entry.value);
  }
  if self.group_entries(group).next().is_none(){
   rows[0].push(b"NO RETAINED MATCHES");rows[1].push(b"SESSION ONLY  NO DISK");
  }
  rows
 }
 #[cfg(not(feature="slint-about"))]
 fn history_summary_lines(&self)->[Line;4]{
  let mut counts=[0u16;3];
  for entry in self.changes.iter().flatten(){
   counts[usize::from(Self::change_group(*entry))]+=1;
  }
  let mut rows=[Line::new();4];
  rows[0].push(b"WINDOW AND FOCUS  ");rows[0].number(counts[0]);
  rows[1].push(b"APPEARANCE  ");rows[1].number(counts[1]);
  rows[2].push(b"ACCESS AND LABELS  ");rows[2].number(counts[2]);
  rows[3].number(counts.into_iter().sum());rows[3].push(b" RETAINED  SESSION ONLY");
  rows
 }
 #[cfg(not(feature="slint-about"))]
 fn history_option_lines(&self)->[Line;4]{
  let mut rows=[Line::new();4];
  rows[0].push(if self.history_paused{b"TRACKING PAUSED"}else{b"TRACKING ON"});
  rows[1].number(self.changes.iter().flatten().count() as u16);rows[1].push(b" RETAINED ENTRIES");
  rows[2].push(if self.history_paused{b"RESUME ONLY FUTURE ACTIONS"}else{b"PAUSE KEEPS CURRENT"});
  rows[3].push(b"SESSION ONLY  NO DISK");
  rows
 }
 #[cfg(not(feature="slint-about"))]
 fn session_detail_title(&self)->Line{
  let mut title=Line::new();
  if let Some(aids)=self.detail_aids(){
   title.push(b"AIDS ");title.number(u16::from(self.aid_page)+1);
   title.push(b" OF ");title.number(u16::from(aids.pages()));
  }else if self.detail_entry.is_some_and(|(_,entry)|entry.style.is_some()){
   title.push(b"STYLE CHANGE");
  }else{title.push(b"CHANGE DETAIL");}
  // The retained entry ordinal is separate from a multi-page aid detail.
  // Do not invent an index if a new change invalidated the detail.
  if let Some((index,entry))=self.detail_entry{
   if self.changes.get(usize::from(index)).copied().flatten()==Some(entry){
    title.push(b"  ENTRY ");title.number(u16::from(index)+1);
    title.push(b"/");title.number(self.changes.iter().flatten().count() as u16);
   }
  }
  title
 }
 #[cfg(not(feature="slint-about"))]
 fn session_detail_lines(&self)->[Line;4]{
  let mut rows=[Line::new();4];
  let Some((index,entry))=self.detail_entry else{
   rows[0].push(b"SESSION HISTORY CHANGED");rows[1].push(b"RETURN TO CURRENT ENTRIES");rows[2].push(b"NO WINDOW CHANGE");return rows;
  };
  if let Some(change)=entry.aids{
   let start=usize::from(self.aid_page)*4;let mut index=0;
   change.each(|label,before,after|{
    if index>=start&&index<start+4{
     let row=&mut rows[index-start];row.push(label);row.push(if before{b" ON"}else{b" OFF"});row.push(if after{b" TO ON"}else{b" TO OFF"});
    }index+=1;
   });
   return rows;
  }
  if let Some((before,after))=entry.style{
   for (i,(old,new)) in before.status_tokens().into_iter().zip(after.status_tokens()).enumerate(){
    if i==0{rows[i].push(b"ACCENT ");}
    rows[i].push(old);rows[i].push(b" TO ");rows[i].push(new);
   }
   return rows;
  }
  rows[0].number(u16::from(index)+1);rows[0].push(b" ");rows[0].push(entry.kind);rows[0].push(b" ");rows[0].push(entry.value);
  if let Some((from,to))=entry.movement{
   rows[1].push(b"FROM X Y  ");rows[1].pair(from,b" ");
   rows[2].push(b"TO X Y    ");rows[2].pair(to,b" ");
  }else if let Some(before)=entry.previous{
   rows[1].push(b"BEFORE  ");rows[1].push(before);
   rows[2].push(b"AFTER   ");rows[2].push(entry.value);
  }else{rows[1].push(b"ACCEPTED SHELL STATE");rows[2].push(b"NO POSITION RECORDED");}
  rows[3].push(b"READ ONLY  SESSION ONLY");
  rows
 }
 #[cfg(not(feature="slint-about"))]
 fn clear_is_current(&self)->bool{self.changes[0].is_some()&&self.clear_candidate==Some(self.changes)}
 #[cfg(not(feature="slint-about"))]
 fn clear_session_lines(&self)->[Line;4]{
  let mut rows=[Line::new();4];
  if !self.clear_is_current(){
   rows[0].push(b"SESSION HISTORY CHANGED");rows[1].push(b"REVIEW CURRENT ENTRIES");rows[2].push(b"NOTHING CLEARED");
   return rows;
  }
  rows[0].push(b"CLEAR ");rows[0].number(self.changes.iter().flatten().count() as u16);rows[0].push(b" SESSION ENTRIES");
  rows[1].push(b"NO FILES OR SETTINGS CHANGE");rows[2].push(b"NO UNDO");rows[3].push(b"CANCEL KEEPS CURRENT");
  rows
 }
 #[cfg(not(feature="slint-about"))]
 fn session_lines(&self)->[Line;4]{
  let mut rows=[Line::new();4];
  if self.changes[0].is_none(){
   rows[0].push(b"NO SESSION CHANGES");rows[1].push(b"COMPOSITOR ACTIONS ONLY");
   rows[2].push(b"NO EXTERNAL NOTIFICATIONS");rows[3].push(b"SESSION ONLY");
   return rows;
  }
  for (i,entry) in self.changes.into_iter().enumerate(){
   if let Some(change)=entry{
    rows[i].number(i as u16+1);rows[i].push(b" ");rows[i].push(change.kind);rows[i].push(b" ");rows[i].push(change.value);
   }else if i==3{rows[i].push(b"SESSION ONLY");}
  }
  rows
 }
 fn left(width:u16)->i32{i32::from(width)-WIDTH-14}
 pub(super) fn row_visible(y:u16)->bool{(TOP..TOP+HEIGHT).contains(&i32::from(y))}
 pub fn bar_hit(width:u16,x:u16,y:u16)->bool{
  i32::from(x)>=i32::from(width)-BAR_READOUT_WIDTH&&y<47
 }
 pub fn panel_hit(width:u16,x:u16,y:u16)->bool{
  let left=Self::left(width);
  (left..left+WIDTH).contains(&i32::from(x))&&(TOP..TOP+HEIGHT).contains(&i32::from(y))
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn held_for_focus_review(&self)->Option<Snapshot>{self.frozen}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn return_from_focus_review(&mut self,held:Option<Snapshot>){
  self.open();self.page=Some(Page::Windows);self.frozen=held;self.focus=Some(3);
 }
 fn controls(&self)->&'static [Button]{
  match self.page{#[cfg(feature="slint-about")] Some(Page::Overview)=>&HOME,
   #[cfg(not(feature="slint-about"))] Some(Page::Overview)=>&HOME_NATIVE,Some(Page::Pins)=>&PINS,
   #[cfg(feature="slint-about")] Some(Page::Diagnostics)=>&DIAGNOSTICS,
   #[cfg(not(feature="slint-about"))] Some(Page::Diagnostics)=>&DIAGNOSTICS_NATIVE,
   #[cfg(not(feature="slint-about"))] Some(Page::SessionChanges)=>if self.changes[0].is_some(){&SESSION_HISTORY[..3+self.changes.iter().flatten().count()]}else{&COMPARE},
   #[cfg(not(feature="slint-about"))] Some(Page::HistoryOptions)=>&HISTORY_OPTIONS,
   #[cfg(not(feature="slint-about"))] Some(Page::HistorySummary)=>&HISTORY_GROUPS,
   #[cfg(not(feature="slint-about"))] Some(Page::HistoryGroup(group))=>&GROUP_ENTRIES[..2+self.group_entries(group).count()],
   #[cfg(not(feature="slint-about"))] Some(Page::SessionChangeDetail)=>{
    let adjacent=self.detail_entry.is_some()&&self.detail_group.map_or(self.changes[1].is_some(),|g|self.group_entries(g).count()>1);
    if self.detail_aids().is_some_and(|a|a.pages()>1){
     if adjacent{&SESSION_AID_ENTRY_PAGES}else{&SESSION_AID_PAGES}
    }else if adjacent{&SESSION_ENTRY_PAGES}else{&COMPARE}
   },
   #[cfg(not(feature="slint-about"))] Some(Page::ConfirmSessionClear)=>if self.clear_is_current(){&SESSION_CONFIRM}else{&SESSION_STALE},#[cfg(feature="slint-about")] Some(Page::Checkpoint)=>&CHECKPOINT,
   #[cfg(not(feature="slint-about"))] Some(Page::Checkpoint)=>&CHECKPOINT_NATIVE,
   #[cfg(not(feature="slint-about"))] Some(Page::CompareAids)=>&AID_GROUPS,#[cfg(not(feature="slint-about"))] Some(Page::CompareWindows)=>&WINDOW_COMPARE,
   #[cfg(not(feature="slint-about"))] Some(Page::CompareVisual)=>&VISUAL_COMPARE,
   #[cfg(feature="slint-about")] Some(Page::CompareWindows|Page::CompareVisual)=>&COMPARE,
   Some(Page::CompareDisplay)=>&COMPARE,
   #[cfg(not(feature="slint-about"))] Some(Page::Windows)=>&WINDOW_DETAILS,
   #[cfg(not(feature="slint-about"))] Some(Page::Input) if self.frozen.is_some()=>&HELD_INPUT,
   #[cfg(not(feature="slint-about"))] Some(Page::Input)=>&LIVE_INPUT,
   #[cfg(not(feature="slint-about"))] Some(Page::CompareHeldInput)=>&COMPARE,
   #[cfg(not(feature="slint-about"))] Some(Page::CompareFocus|Page::CompareFiles|Page::CompareTerminal|Page::ComparePointer|Page::CompareAidGroup(_))=>&COMPARE,
   Some(_)=>&DETAIL,None=>&[]}
 }
 fn button_action(&self,button:Button)->Action{
  #[cfg(not(feature="slint-about"))]
  if button.action==Action::UndoPin&&self.pin_undo.is_none()&&self.pin_redo.is_some(){return Action::RedoPin;}
  if button.action==Action::Freeze&&self.frozen.is_some(){Action::Resume}else{button.action}
 }
 fn button_origin(slot:usize)->(i32,i32){(12+(slot%2) as i32*200,TOP+161+(slot/2) as i32*37)}
 pub fn click(&mut self,width:u16,x:u16,y:u16)->Option<Action>{
  let gx=i32::from(x)-Self::left(width);
  let gy=i32::from(y);
  let (i,b)=self.controls().iter().copied().enumerate().find(|(i,_)|{
   let (left,top)=Self::button_origin(*i);
   (left..left+194).contains(&gx)&&(top..top+30).contains(&gy)
  })?;
  self.focus=Some(i);Some(self.button_action(b))
 }
 pub fn advance(&mut self,back:bool){
  let count=self.controls().len();if count==0{return;}
  self.focus=Some(match self.focus{
   None if back=>count-1,None=>0,
   Some(i) if back=>(i+count-1)%count,
   Some(i)=>(i+1)%count,
  });
 }
 pub fn focused(&self)->Option<Action>{Some(self.button_action(*self.controls().get(self.focus?)?))}
 pub fn apply(&mut self,action:Action,live:Snapshot){
  match action{
   Action::Open(page)=>{
    #[cfg(not(feature="slint-about"))]
    if page==Page::CompareHeldInput&&(self.frozen.is_none()||self.page!=Some(Page::Input)){return;}
    #[cfg(not(feature="slint-about"))]
    if page==Page::PointerEdges&&self.page!=Some(Page::Input){return;}
    #[cfg(not(feature="slint-about"))]
    if matches!(page,Page::HistoryGroup(g) if g>2||self.page!=Some(Page::HistorySummary)){return;}
    self.page=Some(page);self.focus=None;
    #[cfg(not(feature="slint-about"))] {self.clear_candidate=None;self.detail_entry=None;self.detail_group=None;self.aid_page=0;}
   },
   #[cfg(not(feature="slint-about"))]
   Action::InspectSessionChange(index)=>{
    let group=if let Some(Page::HistoryGroup(group))=self.page{Some(group)}else{None};
    let entry=if let Some(group)=group{self.group_entries(group).nth(usize::from(index))}
     else if self.page==Some(Page::SessionChanges){self.changes.get(usize::from(index)).copied().flatten().map(|e|(index,e))}else{None};
    if let Some(entry)=entry{
     self.detail_entry=Some(entry);self.detail_group=group;self.aid_page=0;self.page=Some(Page::SessionChangeDetail);self.focus=None;
    }
   },
   #[cfg(not(feature="slint-about"))]
   Action::StepSessionAid(back)=>{
    if self.page==Some(Page::SessionChangeDetail){
     if let Some(aids)=self.detail_aids(){
      if back{self.aid_page=self.aid_page.saturating_sub(1);}else{self.aid_page=(self.aid_page+1).min(aids.pages().saturating_sub(1));}
     }
    }
   },
   #[cfg(not(feature="slint-about"))]
   Action::StepSessionEntry(newer)=>{
    // Preview only; never applies a previous shell state. Invalidation
    // removes identity and navigation rather than redirecting to another row.
    if let Some(entry)=self.adjacent_session_entry(newer){
     self.detail_entry=Some(entry);self.aid_page=0;
     self.focus=self.controls().iter().position(|b|b.action==action);
    }
   },
   #[cfg(not(feature="slint-about"))]
   Action::ToggleHistory=>{
    // Explicit activation in History Options only. No clearing, latent
    // buffer, backfill or event for changing this preference.
    if self.page==Some(Page::HistoryOptions){self.history_paused=!self.history_paused;}
   },
   #[cfg(not(feature="slint-about"))]
   Action::BeginSessionClear=>{
    if self.page==Some(Page::SessionChanges)&&self.changes[0].is_some(){
     self.clear_candidate=Some(self.changes);self.page=Some(Page::ConfirmSessionClear);self.focus=None;
    }
   },
   #[cfg(not(feature="slint-about"))]
   Action::CancelSessionClear=>{
    if self.page==Some(Page::ConfirmSessionClear){
     self.clear_candidate=None;self.page=Some(Page::SessionChanges);self.focus=if self.changes[0].is_some(){Some(2)}else{Some(0)};
    }
   },
   #[cfg(not(feature="slint-about"))]
   Action::ConfirmSessionClear=>{
    if self.page==Some(Page::ConfirmSessionClear)&&self.clear_is_current(){
     self.changes=[None;4];self.clear_candidate=None;self.page=Some(Page::SessionChanges);self.focus=None;
    }
   },
   Action::Back=>{
    let prior=self.page;
    self.page=Some(match prior{
     Some(Page::Geometry|Page::Visual|Page::Bounds|Page::Checkpoint)=>Page::Diagnostics,
     #[cfg(not(feature="slint-about"))] Some(Page::SessionChanges|Page::HistoryOptions)=>Page::Diagnostics,
     #[cfg(not(feature="slint-about"))] Some(Page::HistorySummary)=>Page::HistoryOptions,
     #[cfg(not(feature="slint-about"))] Some(Page::HistoryGroup(_))=>Page::HistorySummary,
     #[cfg(not(feature="slint-about"))] Some(Page::SessionChangeDetail) if self.detail_group.is_some()=>Page::HistoryGroup(self.detail_group.unwrap()),
     #[cfg(not(feature="slint-about"))] Some(Page::ConfirmSessionClear|Page::SessionChangeDetail)=>Page::SessionChanges,
     Some(Page::CompareWindows|Page::CompareDisplay|Page::CompareVisual)=>Page::Checkpoint,
     #[cfg(not(feature="slint-about"))] Some(Page::CompareHeldInput|Page::PointerEdges)=>Page::Input,
     #[cfg(not(feature="slint-about"))]
     Some(Page::CompareFocus|Page::CompareFiles|Page::CompareTerminal)=>Page::CompareWindows,
     #[cfg(not(feature="slint-about"))]
     Some(Page::ComparePointer|Page::CompareAids)=>Page::CompareVisual,
     #[cfg(not(feature="slint-about"))] Some(Page::CompareAidGroup(_))=>Page::CompareAids,
     _=>Page::Overview,
    });
    self.focus=self.controls().iter().position(|b|match b.action{Action::Open(page)=>prior==Some(page),_=>false});
    #[cfg(not(feature="slint-about"))]
    if prior==Some(Page::ConfirmSessionClear){self.clear_candidate=None;self.focus=if self.changes[0].is_some(){Some(2)}else{Some(0)};}
    #[cfg(not(feature="slint-about"))]
    if prior==Some(Page::SessionChangeDetail){
     self.aid_page=0;let entry=self.detail_entry.take();
     self.focus=if let Some(group)=self.detail_group.take(){
      entry.and_then(|e|self.group_entries(group).position(|item|item==e)).map(|i|i+2)
     }else{entry.map(|(i,_)|usize::from(i)+3)};
    }
   },
   Action::Freeze=>{self.frozen=Some(live);},
   Action::Resume=>{
    self.frozen=None;
    #[cfg(not(feature="slint-about"))] {
     if self.page==Some(Page::CompareHeldInput){self.page=Some(Page::Input);}
     if self.focus.is_some_and(|i|i>=self.controls().len()){self.focus=Some(1);}
    }
   },
   Action::SetPin(pin)=>self.change_pin(pin),
   Action::ResetPin=>self.change_pin(Pin::Active),
   #[cfg(not(feature="slint-about"))]
   Action::UndoPin=>{if self.page==Some(Page::Overview){if let Some(prior)=self.pin_undo.take(){self.pin_redo=Some(self.pin);self.pin=prior;}}},
   #[cfg(not(feature="slint-about"))]
   Action::RedoPin=>{if self.page==Some(Page::Overview){if let Some(next)=self.pin_redo.take(){self.pin_undo=Some(self.pin);self.pin=next;}}},
   Action::CaptureCheckpoint=>{
    #[cfg(not(feature="slint-about"))] {
     if self.checkpoint.is_some_and(|prior|same_reference(prior,live)){return;}
     self.checkpoint_undo=Some(self.checkpoint);self.checkpoint_redo=None;
    }
    self.checkpoint=Some(live);
   },
   Action::ClearCheckpoint=>{
    #[cfg(not(feature="slint-about"))] {
     if self.checkpoint.is_none(){return;}
     self.checkpoint_undo=Some(self.checkpoint);self.checkpoint_redo=None;
    }
    self.checkpoint=None;
   },
   #[cfg(not(feature="slint-about"))]
   Action::UndoCheckpoint=>{if let Some(prior)=self.checkpoint_undo.take(){self.checkpoint_redo=Some(self.checkpoint);self.checkpoint=prior;}},
   #[cfg(not(feature="slint-about"))]
   Action::RedoCheckpoint=>{if let Some(next)=self.checkpoint_redo.take(){self.checkpoint_undo=Some(self.checkpoint);self.checkpoint=next;}},
   #[cfg(not(feature="slint-about"))] Action::FocusLayout=>{}, // Manager opens the existing live review.
   Action::Close=>self.close(),
  }
 }
 fn change_pin(&mut self,pin:Pin){
  if self.pin==pin{return;}
  #[cfg(not(feature="slint-about"))] {self.pin_undo=Some(self.pin);self.pin_redo=None;}
  self.pin=pin;
 }
 #[cfg(not(feature="slint-about"))]
 fn overview_lines(&self,shown:Snapshot,live:Snapshot)->[Line;4]{
  let mut lines=details(Page::Overview,shown,self.pin);
  match self.focused(){
   Some(Action::UndoPin)=>{
    lines[3]=Line::new();
    if let Some(prior)=self.pin_undo{
     lines[3].push(b"UNDO TO ");lines[3].push(Self::pin_readout(prior,live).bytes());
    }else{lines[3].push(b"NO PIN UNDO");}
   },
   Some(Action::RedoPin)=>{
    lines[3]=Line::new();
    if let Some(next)=self.pin_redo{lines[3].push(b"REDO TO ");lines[3].push(Self::pin_readout(next,live).bytes());}
   },_=>{},
  }
  lines
 }
 pub fn readout(&self,live:Snapshot)->Line{Self::pin_readout(self.pin,live)}
 fn pin_readout(pin:Pin,live:Snapshot)->Line{
  let mut line=Line::new();
  match pin{
   Pin::Active=>line.push(if live.front==1{b"FILES ACTIVE"}else{b"TERMINAL ACTIVE"}),
   Pin::Layout=>{
    #[cfg(not(feature="slint-about"))]
    if live.focus_reference==ReferenceState::Ready{
     line.push(if live.front==1{b"FOCUS FILES"}else{b"FOCUS TERMINAL"});
     return line;
    }
    line.push(if live.tiled{b"TILED LAYOUT"}else{b"FLOATING LAYOUT"});
   },
   Pin::Pointer=>{line.push(b"XY ");line.pair(live.pointer,b" ");},
   Pin::WorkArea=>{line.push(b"AREA ");line.pair((live.width,live.height.saturating_sub(90)),b" X ");},
   Pin::Visible=>{line.number(live.visible());line.push(b" VISIBLE");},
   Pin::Palette=>line.push(live.palette),
   Pin::Resolution=>line.pair((live.width,live.height),b" X "),
  }
  line
 }
 #[cfg(not(feature="slint-about"))]
 fn pin_preview(&self,live:Snapshot)->[Line;4]{
  let mut lines=details(Page::Pins,live,self.pin);
  lines[2]=Line::new();lines[2].push(b"NOW ");lines[2].push(self.readout(live).bytes());
  let target=match self.focused(){Some(Action::SetPin(pin))=>Some(pin),Some(Action::ResetPin)=>Some(Pin::Active),_=>None};
  if let Some(pin)=target{
   lines[3].push(b"NEXT ");lines[3].push(Self::pin_readout(pin,live).bytes());
  }else{lines[3].push(b"TAB TO PREVIEW");}
  lines
 }
 pub fn render<const CULL:bool>(&self,row:&mut SceneRow<'_>,live:Snapshot,colors:[u32;8],#[cfg(not(feature="slint-about"))] cool:u32){
  let cull=CULL&&!cfg!(feature="slint-about");
  let Some(page)=self.page else{return;};
  let [shell,line,title,ink,button,white,accent,outline]=colors;
  let shown=self.frozen.unwrap_or(live);
  let left=Self::left(live.width);
  row.fill(left,TOP,WIDTH,HEIGHT,line);
  row.fill(left+1,TOP+1,WIDTH-2,HEIGHT-2,shell);
  row.fill(left+9,TOP+10,WIDTH-18,31,title);
  #[cfg(not(feature="slint-about"))]
  let detail_title=if page==Page::SessionChangeDetail{self.session_detail_title()}else{Line::new()};
  let title:&[u8]=match page{
   Page::Overview=>b"DESKTOP STATUS",Page::Windows=>b"WINDOW DETAILS",
   Page::Display=>b"DISPLAY STATUS",Page::Input=>b"INPUT STATUS",Page::Pins=>b"PIN A READOUT",
   Page::Diagnostics=>b"STATUS DIAGNOSTICS",Page::Geometry=>b"DISPLAY EDGES",
   #[cfg(not(feature="slint-about"))] Page::SessionChanges=>b"SESSION CHANGES",
   #[cfg(not(feature="slint-about"))] Page::HistoryOptions=>b"HISTORY OPTIONS",
   #[cfg(not(feature="slint-about"))] Page::HistorySummary=>b"CHANGE SUMMARY",
   #[cfg(not(feature="slint-about"))] Page::HistoryGroup(group)=>match group{0=>b"WINDOW AND FOCUS",1=>b"APPEARANCE",_=>b"ACCESS AND LABELS"},
   #[cfg(not(feature="slint-about"))] Page::SessionChangeDetail=>detail_title.bytes(),
   #[cfg(not(feature="slint-about"))] Page::ConfirmSessionClear=>b"CLEAR CHANGES?",
   Page::Visual=>b"VISUAL AIDS",Page::Bounds=>b"WINDOW EDGES",
   Page::Checkpoint=>b"DESKTOP CHECKPOINT",Page::CompareWindows=>b"COMPARE WINDOWS",
   Page::CompareDisplay=>b"COMPARE DISPLAY",Page::CompareVisual=>b"COMPARE VISUAL",
   #[cfg(not(feature="slint-about"))] Page::CompareHeldInput=>b"COMPARE INPUT",
   #[cfg(not(feature="slint-about"))] Page::PointerEdges=>b"POINTER EDGES",
   #[cfg(not(feature="slint-about"))] Page::CompareFocus=>b"FOCUS AND LAYOUT",
   #[cfg(not(feature="slint-about"))] Page::CompareFiles=>b"FILES VALUES",
   #[cfg(not(feature="slint-about"))] Page::CompareTerminal=>b"TERMINAL VALUES",
   #[cfg(not(feature="slint-about"))] Page::ComparePointer=>b"POINTER VALUES",
   #[cfg(not(feature="slint-about"))] Page::CompareAids=>b"VISUAL AID VALUES",
   #[cfg(not(feature="slint-about"))] Page::CompareAidGroup(group)=>super::desktop_accessibility_extra::checkpoint_group(group).0,
  };
  #[cfg(not(feature="slint-about"))]
  if live.large_labels{
   super::desktop_accessibility_extra::label(row,left+16,TOP+15,300,title,ink);
  }else{row.text(left+16,TOP+18,title,ink);}
  #[cfg(feature="slint-about")]
  row.text(left+16,TOP+18,title,ink);
  let comparison=matches!(page,Page::Checkpoint|Page::CompareWindows|Page::CompareDisplay|Page::CompareVisual);
  #[cfg(not(feature="slint-about"))]
  let comparison=comparison||matches!(page,Page::CompareFocus|Page::CompareFiles|Page::CompareTerminal|Page::ComparePointer|Page::CompareAids|Page::CompareAidGroup(_));
  let badge=if !comparison&&self.frozen.is_some(){b"HELD"}else{b"LIVE"};
  #[cfg(not(feature="slint-about"))]
  let badge:&[u8]=if matches!(page,Page::SessionChanges|Page::HistoryOptions|Page::HistorySummary|Page::HistoryGroup(_)|Page::SessionChangeDetail|Page::ConfirmSessionClear){if self.history_paused{b"PAUSED"}else{b"SESSION"}}else if page==Page::CompareHeldInput{b"BOTH"}else if page==Page::Pins{b"LIVE"}else{badge};
  row.text(left+326,TOP+18,badge,ink);
  // These four detail labels use at most 21 pixels of height each.
  // Formatting them for unrelated panel rows is pure wasted work.
  if !cull||(TOP+55..TOP+55+3*23+21).contains(&row.y){
  let lines=if comparison{checkpoint_details(page,self.checkpoint,live)}else{details(page,shown,self.pin)};
  #[cfg(not(feature="slint-about"))]
  let lines=if page==Page::SessionChanges{self.session_lines()}else if page==Page::HistoryOptions{self.history_option_lines()}else if page==Page::HistorySummary{self.history_summary_lines()}else if let Page::HistoryGroup(group)=page{self.group_lines(group)}else if page==Page::SessionChangeDetail{self.session_detail_lines()}else if page==Page::ConfirmSessionClear{self.clear_session_lines()}else if page==Page::CompareHeldInput{held_input_details(self.frozen,live)}else if page==Page::Pins{self.pin_preview(live)}else if page==Page::Overview{self.overview_lines(shown,live)}else{lines};
  for (i,l) in lines.iter().enumerate(){
   let y=TOP+55+i as i32*23;
   #[cfg(not(feature="slint-about"))]
   if live.large_labels{
    // Real live preferences control presentation, even for held data.
    super::desktop_accessibility_extra::label(row,left+16,y,WIDTH-24,l.bytes(),ink);
   }else{row.text(left+16,y,l.bytes(),ink);}
   #[cfg(feature="slint-about")]
   row.text(left+16,y,l.bytes(),ink);
  }
  }
  for (i,b) in self.controls().iter().copied().enumerate(){
   let (bx,by)=Self::button_origin(i);
   if cull&&!(by..by+30).contains(&row.y){continue;}
   let active=matches!(b.action,Action::SetPin(pin) if pin==self.pin);
   #[cfg(feature="slint-about")]
   row.fill(left+bx,by,194,30,if active{button}else{line});
   #[cfg(not(feature="slint-about"))]
   {
    // High Contrast's line token is light; white glyphs on it are
    // unreadable. Keep a light edge but place text on dark title fill.
    row.fill(left+bx,by,194,30,if active{button}else{line});
    if !active&&live.contrast{row.fill(left+bx+1,by+1,192,28,colors[2]);}
   }
   let label:&[u8]=match self.button_action(b){
    Action::Resume=>b"RESUME LIVE",
    Action::CaptureCheckpoint if self.checkpoint.is_some()=>b"REPLACE CHECKPT",
    #[cfg(not(feature="slint-about"))] Action::UndoCheckpoint if self.checkpoint_undo.is_none()=>b"NO UNDO",
    #[cfg(not(feature="slint-about"))] Action::RedoCheckpoint if self.checkpoint_redo.is_none()=>b"NO REDO",
    #[cfg(not(feature="slint-about"))] Action::UndoPin if self.pin_undo.is_none()=>b"NO PIN UNDO",
    #[cfg(not(feature="slint-about"))] Action::RedoPin=>b"REDO PIN",
    #[cfg(not(feature="slint-about"))] Action::ToggleHistory if self.history_paused=>b"RESUME HISTORY",
    #[cfg(not(feature="slint-about"))] Action::StepSessionAid(true) if self.aid_page==0=>b"NO PREVIOUS",
    #[cfg(not(feature="slint-about"))] Action::StepSessionAid(false) if self.detail_aids().is_none_or(|a|self.aid_page+1>=a.pages())=>b"NO NEXT",
    #[cfg(not(feature="slint-about"))] Action::StepSessionEntry(true) if self.adjacent_session_entry(true).is_none()=>b"NO NEWER",
    #[cfg(not(feature="slint-about"))] Action::StepSessionEntry(false) if self.adjacent_session_entry(false).is_none()=>b"NO OLDER",
    _=>b.label,
   };
   #[cfg(feature="slint-about")]
   row.text(left+bx+8,by+8,label,if active{white}else{ink});
   #[cfg(not(feature="slint-about"))]
   if live.large_labels{
    super::desktop_accessibility_extra::label(row,left+bx+6,by+4,182,label,if active{white}else{ink});
   }else{row.text(left+bx+8,by+8,label,if active{white}else{ink});}
   if self.focus==Some(i){
    #[cfg(feature="slint-about")]
    {row.fill(left+bx,by,194,3,accent);row.fill(left+bx,by+3,194,2,outline);}
    #[cfg(not(feature="slint-about"))]
    {
     let cue=if live.cool_focus{cool}else{accent};
     if live.focus_outline{
      row.fill(left+bx,by,194,1,cue);
      row.fill(left+bx,by+28,194,2,cue);
      row.fill(left+bx,by+1,2,27,outline);
      row.fill(left+bx+1,by+1,1,27,cue);
      row.fill(left+bx+192,by+1,2,27,outline);
      row.fill(left+bx+192,by+1,1,27,cue);
     }else if live.large_labels{
      row.fill(left+bx,by+28,194,2,cue);
     }else{
      let band=if live.access_flags.0&super::STRONG_FOCUS!=0{5}else{3};
      row.fill(left+bx,by,194,band,cue);row.fill(left+bx,by+band,194,2,outline);
     }
    }
   }
  }
 }
}

impl Snapshot{
 fn visible(self)->u16{self.windows.iter().filter(|w|!w.minimized).count() as u16}
 fn state(self,slot:usize)->&'static [u8]{
  if self.windows[slot].minimized{b"MINIMIZED"}
  else if usize::from(self.front-1)==slot{b"ACTIVE"}else{b"VISIBLE"}
 }
}

#[derive(Clone,Copy)]
pub(super) struct Line{buf:[u8;33],len:usize}
impl Line{
 fn new()->Self{Self{buf:[0;33],len:0}}
 fn push(&mut self,text:&[u8]){
  let n=text.len().min(self.buf.len()-self.len);
  self.buf[self.len..self.len+n].copy_from_slice(&text[..n]);self.len+=n;
 }
 fn number(&mut self,value:u16){
  let mut digit=[0;5];
  let n=super::bare_decimal(value,&mut digit);
  self.push(&digit[..n]);
 }
 fn pair(&mut self,values:(u16,u16),separator:&[u8]){
  self.number(values.0);self.push(separator);self.number(values.1);
 }
 pub fn bytes(&self)->&[u8]{&self.buf[..self.len]}
}
fn details(page:Page,s:Snapshot,pin:Pin)->[Line;4]{
 let mut rows=[Line::new();4];
 match page{
  Page::Overview=>{
   rows[0].push(b"ACTIVE APP  ");rows[0].push(if s.front==1{b"FILES"}else{b"TERMINAL"});
   rows[1].push(b"VISIBLE WINDOWS  ");rows[1].number(s.visible());
   rows[2].push(b"LAYOUT  ");rows[2].push(if s.tiled{b"TILED"}else{b"FLOATING"});
   #[cfg(feature="slint-about")]
   rows[3].push(b"TAB OR ARROWS  ENTER SELECT");
   #[cfg(not(feature="slint-about"))]
   rows[3].push(match s.focus_reference{
    ReferenceState::None=>b"TAB OR ARROWS  ENTER SELECT",
    ReferenceState::Ready=>b"FOCUS RESTORE READY",
    ReferenceState::Stale=>b"FOCUS REFERENCE STALE",
   });
  },
  Page::Windows=>{
   for (slot,name) in [(0,b"FILES".as_slice()),(1,b"TERMINAL".as_slice())]{
    rows[slot*2].push(name);rows[slot*2].push(b"  ");rows[slot*2].push(s.state(slot));
    let w=s.windows[slot];let l=&mut rows[slot*2+1];
    l.push(b"XY ");l.pair((w.x,w.y),b" ");l.push(b"  SIZE ");l.pair((w.width,w.height),b"X");
   }
  },
  Page::Display=>{
   rows[0].push(b"FRAMEBUFFER  ");rows[0].pair((s.width,s.height),b" X ");
   rows[1].push(b"WORK AREA  ");rows[1].pair((s.width,s.height.saturating_sub(90)),b" X ");
   rows[2].push(b"WORK AREA STARTS AT Y 48");
   rows[3].push(b"PALETTE  ");rows[3].push(s.palette);
  },
  Page::Input=>{
   rows[0].push(b"POINTER XY  ");rows[0].pair(s.pointer,b" ");
   rows[1].push(b"PRIMARY BUTTON  ");rows[1].push(if s.primary{b"DOWN"}else{b"RELEASED"});
   rows[2].push(b"POINTER  ");rows[2].push(if s.large_pointer{b"LARGE"}else{b"STANDARD"});
   rows[2].push(if s.mono_pointer{b"  MONO"}else{b"  COLOR"});
   rows[3].push(b"SHELL CONTRAST  ");rows[3].push(if s.contrast{b"HIGH"}else{b"THEME"});
  },
  #[cfg(not(feature="slint-about"))]
  Page::PointerEdges=>{
   let (x,y)=s.pointer;
   if x>=s.width||y>=s.height||s.height<90{
    rows[0].push(b"POINTER OUT OF FRAME");
   }else{
    rows[0].push(b"LEFT ");rows[0].number(x);rows[0].push(b"  RIGHT ");rows[0].number(s.width-1-x);
    rows[1].push(b"TOP ");rows[1].number(y);rows[1].push(b"  BOTTOM ");rows[1].number(s.height-1-y);
    rows[2].push(b"REGION  ");rows[2].push(if y<48{b"TOP BAR".as_slice()}else if y>=s.height-42{b"BOTTOM BAR"}else{b"WORK AREA"});
    rows[3].push(b"PIXELS FROM FRAME EDGES");
   }
  },
  Page::Pins=>{
   rows[0].push(b"TOP BAR SHOWS LIVE DATA");
   rows[1].push(b"CURRENT PIN  ");rows[1].push(match pin{
    Pin::Active=>b"ACTIVE APP",Pin::Layout=>b"LAYOUT",Pin::Pointer=>b"POINTER",
    Pin::WorkArea=>b"WORK AREA",Pin::Visible=>b"WINDOW COUNT",
    Pin::Palette=>b"PALETTE",Pin::Resolution=>b"RESOLUTION",
   });
   rows[2].push(b"PINS LAST FOR THIS SESSION");
  },
  #[cfg(not(feature="slint-about"))] Page::SessionChanges|Page::HistoryOptions|Page::HistorySummary|Page::HistoryGroup(_)|Page::SessionChangeDetail|Page::ConfirmSessionClear=>{},
  Page::Diagnostics=>{
   rows[0].push(b"DISPLAY  VISUAL AIDS  WINDOWS");
   rows[1].push(b"READOUTS ONLY  NO SETTINGS CHANGE");
   rows[2].push(b"A HOLD USES ONE SNAPSHOT");
   rows[3].push(b"TOP BAR PINS STAY LIVE");
  },
  Page::Geometry=>{
   rows[0].push(b"FRAME LAST PIXEL  ");rows[0].pair((s.width.saturating_sub(1),s.height.saturating_sub(1)),b" ");
   rows[1].push(b"WORK TOP  ");rows[1].number(48);
   rows[2].push(b"WORK BOTTOM  ");rows[2].number(s.height.saturating_sub(43));
   rows[3].push(b"BARS  TOP 48  BOTTOM 42");
  },
  Page::Visual=>{
   rows[0].push(b"ADVANCED AIDS  ");rows[0].number(s.aids);
   rows[1].push(b"LARGE LABELS  ");rows[1].push(if s.large_labels{b"ON"}else{b"OFF"});
   rows[2].push(b"FOCUS OUTLINE  ");rows[2].push(if s.focus_outline{b"ON"}else{b"OFF"});
   rows[3].push(b"FOCUS COLOR  ");rows[3].push(if s.cool_focus{b"COOL"}else{b"DEFAULT"});
  },
  Page::Checkpoint|Page::CompareWindows|Page::CompareDisplay|Page::CompareVisual=>{},
  #[cfg(not(feature="slint-about"))]
  Page::CompareHeldInput|Page::CompareFocus|Page::CompareFiles|Page::CompareTerminal|Page::ComparePointer|Page::CompareAids|Page::CompareAidGroup(_)=>{},
  Page::Bounds=>{
   for (slot,name) in [(0,b"FILES".as_slice()),(1,b"TERMINAL".as_slice())]{
    let w=s.windows[slot];let first=&mut rows[2*slot];
    first.push(name);first.push(b"  ");first.push(s.state(slot));
    let last=&mut rows[2*slot+1];last.push(b"RIGHT ");last.number(w.x.saturating_add(w.width).saturating_sub(1));
    last.push(b"  BOTTOM ");last.number(w.y.saturating_add(w.height).saturating_sub(1));
   }
  },
 }
 rows
}

// A transient held input comparison is separate from the desktop checkpoint.
#[cfg(not(feature="slint-about"))]
fn held_input_details(held:Option<Snapshot>,live:Snapshot)->[Line;4]{
 let mut rows=[Line::new();4];
 let Some(held)=held else{rows[0].push(b"HOLD INPUT FIRST");return rows;};
 for (row,label,state) in [(0,b"HELD XY  ".as_slice(),held),(2,b"LIVE XY  ".as_slice(),live)]{
  rows[row].push(label);rows[row].pair(state.pointer,b" ");
  rows[row+1].push(if row==0{b"HELD BUTTON  "}else{b"LIVE BUTTON  "});
  rows[row+1].push(if state.primary{b"DOWN"}else{b"RELEASED"});
 }
 rows
}

// A checkpoint is an explicit session reference, independent of the transient Hold
// view. Pointer motion/button state is deliberately excluded from comparisons.
fn window_geometry_equal(a:WindowFrame,b:WindowFrame)->bool{
 a.x==b.x&&a.y==b.y&&a.width==b.width&&a.height==b.height
}
#[cfg(not(feature="slint-about"))]
fn same_reference(a:Snapshot,b:Snapshot)->bool{
 a.width==b.width&&a.height==b.height&&a.front==b.front&&a.tiled==b.tiled&&a.palette==b.palette
  &&a.windows.iter().zip(b.windows.iter()).all(|(&x,&y)|window_geometry_equal(x,y)&&x.minimized==y.minimized)
  &&a.large_pointer==b.large_pointer&&a.mono_pointer==b.mono_pointer&&a.contrast==b.contrast
  &&a.access_flags==b.access_flags&&a.aids==b.aids&&a.large_labels==b.large_labels
  &&a.focus_outline==b.focus_outline&&a.cool_focus==b.cool_focus
}
fn change_line(row:&mut Line,label:&[u8],changed:bool){
 row.push(label);
 row.push(if changed{b"  CHANGED"}else{b"  SAME"});
}
fn checkpoint_details(page:Page,reference:Option<Snapshot>,live:Snapshot)->[Line;4]{
 let mut rows=[Line::new();4];
 let Some(old)=reference else{
  rows[0].push(b"NO CHECKPOINT");
  rows[1].push(b"SET CHECKPOINT FIRST");
  rows[2].push(b"SESSION ONLY  NO DISK WRITES");
  return rows;
 };
 let focus=old.front!=live.front;
 let layout=old.tiled!=live.tiled;
 let visibility=old.windows.iter().zip(live.windows.iter()).any(|(a,b)|a.minimized!=b.minimized);
 let geometry=old.windows.iter().zip(live.windows.iter()).any(|(&a,&b)|!window_geometry_equal(a,b));
 let resolution=(old.width,old.height)!=(live.width,live.height);
 let palette=old.palette!=live.palette;
 let pointer_style=old.large_pointer!=live.large_pointer||old.mono_pointer!=live.mono_pointer;
 let contrast=old.contrast!=live.contrast;
 let labels=old.large_labels!=live.large_labels;
 let aids=old.aids!=live.aids||old.focus_outline!=live.focus_outline||old.cool_focus!=live.cool_focus;
 #[cfg(not(feature="slint-about"))]
 let aids=aids||old.access_flags!=live.access_flags;
 match page{
  Page::Checkpoint=>{
   change_line(&mut rows[0],b"WINDOWS",focus||layout||visibility||geometry);
   change_line(&mut rows[1],b"DISPLAY",resolution||palette);
   change_line(&mut rows[2],b"VISUAL AIDS",pointer_style||contrast||labels||aids);
   rows[3].push(b"REFERENCE FOR THIS SESSION");
  },
  Page::CompareWindows=>{
   change_line(&mut rows[0],b"ACTIVE APP",focus);
   change_line(&mut rows[1],b"LAYOUT",layout);
   change_line(&mut rows[2],b"VISIBILITY",visibility);
   change_line(&mut rows[3],b"POSITIONS OR SIZE",geometry);
  },
  Page::CompareDisplay=>{
   rows[0].push(b"SAVED ");rows[0].pair((old.width,old.height),b" X ");
   rows[1].push(b"LIVE  ");rows[1].pair((live.width,live.height),b" X ");
   rows[2].push(b"SAVED ");rows[2].push(old.palette);
   rows[3].push(b"LIVE  ");rows[3].push(live.palette);
  },
  Page::CompareVisual=>{
   change_line(&mut rows[0],b"POINTER STYLE",pointer_style);
   change_line(&mut rows[1],b"CONTRAST",contrast);
   change_line(&mut rows[2],b"LARGE LABELS",labels);
   change_line(&mut rows[3],b"OTHER VISUAL AIDS",aids);
  },
  #[cfg(not(feature="slint-about"))]
  Page::CompareFocus=>{
   for (i,s,prefix) in [(0,old,b"SAVED ".as_slice()),(1,live,b"LIVE  ".as_slice())]{
    rows[i].push(prefix);rows[i].push(if s.front==1{b"FILES"}else{b"TERMINAL"});
    rows[i].push(if s.tiled{b" TILED"}else{b" FLOATING"});
    rows[i+2].push(prefix);rows[i+2].number(s.visible());rows[i+2].push(b" VISIBLE");
   }
  },
  #[cfg(not(feature="slint-about"))]
  Page::CompareFiles|Page::CompareTerminal=>{
   let slot=usize::from(page==Page::CompareTerminal);
   for (i,s,prefix) in [(0,old,b"SAVED ".as_slice()),(2,live,b"LIVE  ".as_slice())]{
    rows[i].push(prefix);rows[i].push(s.state(slot));
    let w=s.windows[slot];
    let line=&mut rows[i+1];line.push(b"XY ");line.pair((w.x,w.y),b" ");
    line.push(b" SIZE ");line.pair((w.width,w.height),b"X");
   }
  },
  #[cfg(not(feature="slint-about"))]
  Page::ComparePointer=>{
   for (i,s,prefix) in [(0,old,b"SAVED ".as_slice()),(1,live,b"LIVE  ".as_slice())]{
    rows[i].push(prefix);rows[i].push(if s.large_pointer{b"LARGE"}else{b"STANDARD"});
    rows[i].push(if s.mono_pointer{b" MONO"}else{b" COLOR"});
    rows[i+2].push(prefix);rows[i+2].push(if s.contrast{b"HIGH CONTRAST"}else{b"THEME CONTRAST"});
   }
  },
  #[cfg(not(feature="slint-about"))]
  Page::CompareAids=>{
   for (i,s,prefix) in [(0,old,b"SAVED ".as_slice()),(1,live,b"LIVE  ".as_slice())]{
    rows[i].push(prefix);rows[i].push(b"AIDS ");rows[i].number(s.aids);
    rows[i].push(b" READING ");rows[i].number(s.access_flags.2.count_ones() as u16);
    rows[i+2].push(prefix);rows[i+2].push(if s.large_labels{b"LABEL ON"}else{b"LABEL OFF"});
    rows[i+2].push(if s.focus_outline{b" EDGE ON"}else{b" EDGE OFF"});
    rows[i+2].push(if s.cool_focus{b" COOL"}else{b" DEFAULT"});
   }
  },
  #[cfg(not(feature="slint-about"))]
  Page::CompareAidGroup(group)=>{
   let (_,fields)=super::desktop_accessibility_extra::checkpoint_group(group);
   for (row,&(label,reading,mask)) in rows.iter_mut().zip(fields.iter()){
    let (saved,current)=if reading{(old.access_flags.2,live.access_flags.2)}else{(old.access_flags.1,live.access_flags.1)};
    row.push(label);row.push(if saved&mask!=0{b" ON"}else{b" OFF"});
    row.push(if current&mask!=0{b" TO ON"}else{b" TO OFF"});
   }
  },
  _=>{},
 }
 rows
}

#[cfg(test)]
mod tests {
 use super::*;
 fn snapshot()->Snapshot{
  Snapshot{width:640,height:480,front:1,tiled:false,pointer:(11,99),primary:false,
   large_pointer:false,mono_pointer:false,contrast:false,palette:b"CRYSTAL LIGHT",
   aids:0,large_labels:false,focus_outline:false,cool_focus:false,
   #[cfg(not(feature="slint-about"))] focus_reference:ReferenceState::None,
   #[cfg(not(feature="slint-about"))] access_flags:(0,0,0),windows:[
    WindowFrame{x:12,y:61,width:340,height:230,minimized:false},
    WindowFrame{x:28,y:70,width:340,height:230,minimized:true},
   ]}
 }
 #[test]fn reports_only_real_committed_state(){
  let mut s=snapshot();
  let rows=details(Page::Windows,s,Pin::Active);
  assert_eq!(rows[0].bytes(),b"FILES  ACTIVE");
  assert_eq!(rows[1].bytes(),b"XY 12 61  SIZE 340X230");
  assert_eq!(rows[2].bytes(),b"TERMINAL  MINIMIZED");
  assert_eq!(details(Page::Display,s,Pin::Active)[1].bytes(),b"WORK AREA  640 X 390");
  assert_eq!(details(Page::Input,s,Pin::Active)[0].bytes(),b"POINTER XY  11 99");
  s.windows[1].minimized=false;s.front=2;s.tiled=true;
  assert_eq!(details(Page::Overview,s,Pin::Active)[1].bytes(),b"VISIBLE WINDOWS  2");
  assert_eq!(details(Page::Overview,s,Pin::Active)[2].bytes(),b"LAYOUT  TILED");
 }
 #[test]fn snapshot_hold_does_not_freeze_pinned_live_data(){
  let mut t=Tray::default();let mut s=snapshot();t.open();t.apply(Action::Freeze,s);
  s.pointer=(275,163);s.primary=true;
  t.apply(Action::SetPin(Pin::Pointer),s);
  assert_eq!(t.readout(s).bytes(),b"XY 275 163");
  assert!(t.frozen.is_some_and(|held|held.pointer==(11,99)&&!held.primary));
  t.apply(Action::Resume,s);assert!(t.frozen.is_none());t.close();
  assert!(!t.is_open());assert_eq!(t.readout(s).bytes(),b"XY 275 163");
  t.apply(Action::ResetPin,s);assert_eq!(t.readout(s).bytes(),b"FILES ACTIVE");
 }

 #[cfg(not(feature="slint-about"))]
 #[test]fn pin_undo_preview_is_live_single_use_and_independent_of_references(){
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut t=Tray::default();let mut held=snapshot();held.width=width;held.height=height;
   let mut live=held;live.pointer=(40,99);live.front=2;
   t.open();t.apply(Action::CaptureCheckpoint,held);t.apply(Action::Freeze,held);
   t.apply(Action::SetPin(Pin::Pointer),live);t.apply(Action::ResetPin,live);t.apply(Action::ResetPin,live);
   assert!(t.pin_undo==Some(Pin::Pointer));
   t.advance(true);assert!(t.focused()==Some(Action::UndoPin));
   assert_eq!(t.overview_lines(held,live)[3].bytes(),b"UNDO TO XY 40 99");
   assert_eq!(t.readout(live).bytes(),b"TERMINAL ACTIVE");
   live.pointer=(12,88);
   assert_eq!(t.overview_lines(held,live)[3].bytes(),b"UNDO TO XY 12 88");
   for contrast in [false,true]{
    live.contrast=contrast;live.large_labels=contrast;
    let ink=if contrast{0xffffff}else{0x263550};
    let colors=[0xdee5fa,0x95a3bc,0xdde4f7,ink,0x523e9d,0xffffff,0xf79f3c,0x10131c];
    let line=t.overview_lines(held,live)[3];let x=Tray::left(width)+16;let top=TOP+124;
    let scale=if contrast{3}else{2};
    for dy in 0..7*scale{
     let mut pixels=vec![0;usize::from(width)];t.render::<true>(&mut SceneRow{y:top+dy as i32,pixels:&mut pixels},live,colors,0x69d8ff);
     for dx in 0..396{
      let ch=dx/(scale*6);let local=dx%(scale*6);
      let expected=ch<line.bytes().len()&&local<scale*5&&(super::super::font::glyph(line.bytes()[ch])[dy/scale]&(1<<(4-local/scale)))!=0;
      assert_eq!(pixels[x as usize+dx]==ink,expected);
     }
    }
   }
   t.apply(t.focused().unwrap(),live);assert_eq!(t.readout(live).bytes(),b"XY 12 88");
   assert!(t.pin_undo.is_none());assert!(t.focused()==Some(Action::RedoPin));
   assert_eq!(t.overview_lines(held,live)[3].bytes(),b"REDO TO TERMINAL ACTIVE");
   assert_eq!(t.frozen.unwrap().pointer,held.pointer);assert_eq!(t.checkpoint.unwrap().front,held.front);
   t.apply(Action::UndoPin,live);assert_eq!(t.readout(live).bytes(),b"XY 12 88");
   t.apply(Action::SetPin(Pin::Pointer),live);assert!(t.pin_redo.is_some());
   t.apply(t.focused().unwrap(),live);assert_eq!(t.readout(live).bytes(),b"TERMINAL ACTIVE");
   assert!(t.pin_redo.is_none());assert!(t.focused()==Some(Action::UndoPin));
   t.apply(t.focused().unwrap(),live);assert_eq!(t.readout(live).bytes(),b"XY 12 88");
   t.apply(Action::SetPin(Pin::Layout),live);t.apply(Action::SetPin(Pin::Palette),live);t.close();t.open();
   let (x,y)=Tray::button_origin(7);
   let action=t.click(width,(Tray::left(width)+x+8) as u16,(y+10) as u16).unwrap();
   assert!(action==Action::UndoPin);t.apply(action,live);assert!(t.pin==Pin::Layout);
   assert!(t.frozen.is_none()&&t.checkpoint.is_some()&&t.pin_undo.is_none());
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn pin_preview_is_live_and_does_not_commit_on_focus(){
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut t=Tray::default();let mut old=snapshot();old.width=width;old.height=height;
   t.open();t.apply(Action::Freeze,old);t.apply(Action::CaptureCheckpoint,old);
   t.apply(Action::Open(Page::Pins),old);
   let mut live=old;live.front=2;live.pointer=(211,133);live.tiled=true;
   assert_eq!(t.pin_preview(live)[2].bytes(),b"NOW TERMINAL ACTIVE");
   assert_eq!(t.pin_preview(live)[3].bytes(),b"TAB TO PREVIEW");
   t.advance(false);
   assert_eq!(t.pin_preview(live)[3].bytes(),b"NEXT TILED LAYOUT");
   assert_eq!(t.readout(live).bytes(),b"TERMINAL ACTIVE");
   t.advance(false);
   assert_eq!(t.pin_preview(live)[3].bytes(),b"NEXT XY 211 133");
   live.pointer=(12,88);
   assert_eq!(t.pin_preview(live)[3].bytes(),b"NEXT XY 12 88");
   for contrast in [false,true]{
    live.contrast=contrast;live.large_labels=contrast;
    let ink=if contrast{0xffffff}else{0x263550};
    let colors=[0xdee5fa,0x95a3bc,0xdde4f7,ink,0x523e9d,0xffffff,0xf79f3c,0x10131c];
    let lines=t.pin_preview(live);
    for (i,label) in lines.iter().enumerate().skip(2){
     let top=TOP+55+i as i32*23;let x=Tray::left(width)+16;
     let scale=if contrast&&label.bytes().len()*18<=396{3}else{2};
     for dy in 0..7*scale{
      let mut pixels=vec![0;usize::from(width)];
      t.render::<true>(&mut SceneRow{y:top+dy as i32,pixels:&mut pixels},live,colors,0x69d8ff);
      for dx in 0..396{
       let ch=dx/(scale*6);let local=dx%(scale*6);
       let expected=ch<label.bytes().len()&&local<scale*5&&(super::super::font::glyph(label.bytes()[ch])[dy/scale]&(1<<(4-local/scale)))!=0;
       assert_eq!(pixels[x as usize+dx]==ink,expected,"pin preview {width} {i} {dy} {dx}");
      }
     }
    }
   }
   t.apply(t.focused().unwrap(),live);assert_eq!(t.readout(live).bytes(),b"XY 12 88");
   for _ in 0..3{t.advance(false);}
   assert!(t.focused()==Some(Action::ResetPin));assert_eq!(t.pin_preview(live)[3].bytes(),b"NEXT TERMINAL ACTIVE");
   t.advance(false);assert!(t.focused()==Some(Action::Back));t.apply(Action::Back,live);
   assert_eq!(t.readout(live).bytes(),b"XY 12 88");assert_eq!(t.frozen.unwrap().pointer,old.pointer);
   assert_eq!(t.checkpoint.unwrap().front,old.front);
   t.close();assert_eq!(t.readout(live).bytes(),b"XY 12 88");
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn compare_held_input_is_read_only_and_reuses_the_transient_snapshot(){
  for width in [640u16,1280]{
   let mut held=snapshot();held.width=width;held.height=if width==640{480}else{800};
   let mut current=held;current.pointer=(width-1,current.height-1);current.primary=true;
   let mut tray=Tray::default();tray.open();tray.apply(Action::Open(Page::Input),held);
   assert_eq!(tray.controls().len(),4);
   tray.apply(Action::Open(Page::CompareHeldInput),current);assert!(tray.page==Some(Page::Input));
   tray.apply(Action::CaptureCheckpoint,held);
   tray.apply(Action::Freeze,held);assert_eq!(tray.controls().len(),5);
   let (x,y)=Tray::button_origin(3);let x=Tray::left(width)+x;
   let action=tray.click(width,(x+12)as u16,(y+15)as u16).unwrap();
   assert!(action==Action::Open(Page::CompareHeldInput));tray.apply(action,current);
   assert_eq!(tray.controls().len(),2);
   let lines=held_input_details(tray.frozen,current);
   assert_eq!(lines[0].bytes(),b"HELD XY  11 99");
   assert_eq!(lines[1].bytes(),b"HELD BUTTON  RELEASED");
   let expected=format!("LIVE XY  {} {}",width-1,current.height-1);
   assert_eq!(lines[2].bytes(),expected.as_bytes());
   assert_eq!(lines[3].bytes(),b"LIVE BUTTON  DOWN");
   for ink in [0x263550,0xffffff]{
    let colors=[0xdee5fa,0x95a3bc,0xdde4f7,ink,0x523e9d,0xffffff,0xf79f3c,0x10131c];
    let x=Tray::left(width)+16;
    for (i,label) in lines.iter().enumerate(){
     let top=TOP+55+i as i32*23;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(width)];tray.render::<true>(&mut SceneRow{y,pixels:&mut actual},current,colors,0x69d8ff);
      let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x,top,label.bytes(),ink);
      assert!(actual[x as usize..x as usize+336].iter().zip(expected[x as usize..x as usize+336].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
     }
    }
   }
   tray.advance(false);assert!(tray.focused()==Some(Action::Back));tray.apply(Action::Back,current);
   assert!(tray.page==Some(Page::Input));assert!(tray.focused()==Some(Action::Open(Page::CompareHeldInput)));
   assert_eq!(tray.frozen.unwrap().pointer,held.pointer);assert_eq!(tray.checkpoint.unwrap().pointer,held.pointer);
   tray.apply(Action::Resume,current);assert_eq!(tray.controls().len(),4);
   tray.close();assert!(tray.frozen.is_none());assert!(tray.checkpoint.is_some());
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn pointer_edges_report_exact_held_or_live_bounds_and_regions(){
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut held=snapshot();held.width=width;held.height=height;held.pointer=(width-1,48);
   let mut live=held;live.pointer=(0,height-42);
   let mut tray=Tray::default();tray.open();tray.apply(Action::Open(Page::PointerEdges),held);
   assert!(tray.page==Some(Page::Overview));
   tray.apply(Action::Open(Page::Input),held);
   tray.apply(Action::CaptureCheckpoint,held);tray.apply(Action::Freeze,held);
   let (x,y)=Tray::button_origin(4);let action=tray.click(width,(Tray::left(width)+x+8) as u16,(y+10) as u16).unwrap();
   assert!(action==Action::Open(Page::PointerEdges));tray.apply(action,live);
   let shown=details(Page::PointerEdges,tray.frozen.unwrap_or(live),tray.pin);
   assert_eq!(shown[0].bytes(),format!("LEFT {}  RIGHT 0",width-1).as_bytes());
   assert_eq!(shown[1].bytes(),format!("TOP 48  BOTTOM {}",height-49).as_bytes());
   assert_eq!(shown[2].bytes(),b"REGION  WORK AREA");
   for ink in [0x263550,0xffffff]{
    let colors=[0xdee5fa,0x95a3bc,0xdde4f7,ink,0x523e9d,0xffffff,0xf79f3c,0x10131c];
    let x=Tray::left(width)+16;
    for (i,label) in shown.iter().enumerate(){
     let top=TOP+55+i as i32*23;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(width)];tray.render::<true>(&mut SceneRow{y,pixels:&mut actual},live,colors,0x69d8ff);
      let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x,top,label.bytes(),ink);
      assert!(actual[x as usize..x as usize+336].iter().zip(expected[x as usize..x as usize+336].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
     }
    }
   }
   tray.apply(Action::Back,live);assert!(tray.focused()==Some(Action::Open(Page::PointerEdges)));
   assert_eq!(tray.frozen.unwrap().pointer,held.pointer);assert_eq!(tray.checkpoint.unwrap().pointer,held.pointer);
   tray.apply(Action::Resume,live);tray.apply(Action::Open(Page::PointerEdges),live);
   let shown=details(Page::PointerEdges,live,tray.pin);
   assert_eq!(shown[0].bytes(),format!("LEFT 0  RIGHT {}",width-1).as_bytes());
   assert_eq!(shown[1].bytes(),format!("TOP {}  BOTTOM 41",height-42).as_bytes());
   assert_eq!(shown[2].bytes(),b"REGION  BOTTOM BAR");
   for (y,label) in [(0,b"REGION  TOP BAR".as_slice()),(47,b"REGION  TOP BAR"),(48,b"REGION  WORK AREA"),(height-43,b"REGION  WORK AREA"),(height-42,b"REGION  BOTTOM BAR"),(height-1,b"REGION  BOTTOM BAR")]{
    live.pointer=(0,y);assert_eq!(details(Page::PointerEdges,live,tray.pin)[2].bytes(),label);
   }
   live.pointer=(width,0);assert_eq!(details(Page::PointerEdges,live,tray.pin)[0].bytes(),b"POINTER OUT OF FRAME");
   tray.apply(Action::Back,live);assert!(tray.focused()==Some(Action::Open(Page::PointerEdges)));
   assert_eq!(tray.readout(live).bytes(),b"FILES ACTIVE");
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn tray_accessibility_reads_live_preferences_without_mutating_held_data(){
  for width in [640u16,1280]{
   let mut current=snapshot();current.width=width;current.height=if width==640{480}else{800};
   let mut tray=Tray::default();tray.open();tray.apply(Action::Freeze,current);
   current.large_labels=true;current.focus_outline=true;current.cool_focus=true;
   current.contrast=true;current.front=2;current.pointer=(23,45);
   tray.advance(false);
   let colors=[0x0a0c12,0xb4c3da,0x161c24,0xffffff,0x1a3260,0xffffff,0xf79f3c,0x10131c];
   let left=Tray::left(width);let (x,y)=Tray::button_origin(0);
   let (x,y)=(left+x,y);
   let draw=|row_y:i32|{let mut row=vec![0;usize::from(width)];tray.render::<true>(&mut SceneRow{y:row_y,pixels:&mut row},current,colors,0x69d8ff);row};
   assert_eq!(draw(y)[(x+90)as usize],0x69d8ff);
   assert_eq!(draw(y+28)[(x+90)as usize],0x69d8ff);
   assert_eq!(draw(y+15)[(x+1)as usize],0x69d8ff);
   assert_eq!(draw(y+25)[(x+190)as usize],0x161c24);
   // Independently compare each complete enlarged glyph, no clipped title,
   // held readout still says Files even when actual focus is Terminal.
   for (px,py,w,label) in [(left+16,TOP+15,300,b"DESKTOP STATUS".as_slice()),
      (left+16,TOP+55,WIDTH-24,b"ACTIVE APP  FILES"),
      (x+6,y+4,182,b"WINDOW DETAILS")]{
    let scale=if label.len() as i32*18<=w{3}else{2};
    assert!(label.len() as i32*6*scale<=w);
    for dy in 0..21{
     let actual=draw(py+dy);
     for dx in 0..w{
      let i=(dx/(scale*6))as usize;let local=dx%(scale*6);
      let expected=i<label.len()&&local<scale*5&&(super::super::font::glyph(label[i])[(dy/3)as usize]&(1<<(4-local/scale)))!=0;
      assert_eq!(actual[(px+dx)as usize]==0xffffff,expected,"label {label:?} row {dy} col {dx}");
     }
    }
   }
   assert!(tray.focused()==Some(Action::Open(Page::Windows)));
   assert_eq!(tray.frozen.unwrap().front,1);
   assert!(tray.click(width,(x+90)as u16,(y+15)as u16)==Some(Action::Open(Page::Windows)));
   tray.apply(Action::Open(Page::Windows),current);
   assert_eq!(tray.frozen.unwrap().front,1);
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn real_session_changes_are_bounded_read_only_and_ignore_pointer_motion(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width/2).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();assert_eq!(m.status_tray.session_lines()[0].bytes(),b"NO SESSION CHANGES");
   m.control(b"K2").unwrap();m.control(b"Km").unwrap();m.control(b"Kr").unwrap();m.control(b"Kr").unwrap();
   m.control(b"Ka").unwrap();m.control(b"Kt").unwrap();m.control(b"Ka").unwrap();
   let expected=[b"1 THEME DARK".as_slice(),b"2 TERMINAL VISIBLE",b"3 FOCUS TERMINAL",b"4 TERMINAL HIDDEN"];
   for (line,label) in m.status_tray.session_lines().iter().zip(expected){assert_eq!(line.bytes(),label);}
   let before=m.status_tray.changes;let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();
   m.control(&[b'M',a,b,c,d,0]).unwrap();assert!(m.control(b"bad").is_none());assert!(m.status_tray.changes==before);
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
    for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   let left=Tray::left(width) as u16;
   click(&mut m,width-90,22);click(&mut m,left+78,339);click(&mut m,left+78,339);
   assert!(m.status_tray.page==Some(Page::SessionChanges));
   m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink,large) in [(0,0xecf6ff,false),(HIGH_CONTRAST,0xffffff,false),(HIGH_CONTRAST,0xffffff,true)]{
    m.access=access;if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (i,label) in expected.into_iter().enumerate(){
     let top=110+23*i as u16;let start=usize::from(left+16);let span=396;
     for y in top..top+if large{21}else{14}{
      let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut oracle=vec![0;usize::from(width)];let mut row=SceneRow{y:y as i32,pixels:&mut oracle};
      if large{desktop_accessibility_extra::label(&mut row,start as i32,top as i32,span as i32,label,ink);}
      else{row.text(start as i32,top as i32,label,ink);}
      assert!(actual[start..start+span].iter().zip(&oracle[start..start+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{width} {label:?} {y}");
     }
    }
   }
   // Inspect actual prior state, not an inferred inverse of the new label.
   click(&mut m,left+247,262);
   assert_eq!(m.status_tray.session_detail_lines()[0].bytes(),b"1 THEME DARK");
   assert_eq!(m.status_tray.session_detail_lines()[1].bytes(),b"BEFORE  LIGHT");
   assert_eq!(m.status_tray.session_detail_lines()[2].bytes(),b"AFTER   DARK");
   click(&mut m,left+78,226);
   click(&mut m,left+78,302);
   assert_eq!(m.status_tray.session_detail_lines()[1].bytes(),b"BEFORE  HIDDEN");
   assert_eq!(m.status_tray.session_detail_lines()[2].bytes(),b"AFTER   VISIBLE");
   click(&mut m,left+78,226);
   click(&mut m,left+247,302);
   assert_eq!(m.status_tray.session_detail_lines()[1].bytes(),b"BEFORE  FILES");
   assert_eq!(m.status_tray.session_detail_lines()[2].bytes(),b"AFTER   TERMINAL");
   click(&mut m,left+78,226);
   assert!(m.status_tray.changes==before);
   click(&mut m,left+78,226);assert!(m.status_tray.focused()==Some(Action::Open(Page::SessionChanges)));
   click(&mut m,width-90,22);assert!(!m.status_tray.is_open());assert!(m.status_tray.changes==before);
   let reset=Manager::new(&m.wire()).unwrap();assert_eq!(reset.status_tray.session_lines()[0].bytes(),b"NO SESSION CHANGES");
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn session_changes_coalesce_committed_drag_and_ignore_return_to_origin(){
  use super::super::Manager;
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width/2).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();
   let pointer=|m:&mut Manager,x:u16,y:u16,buttons:u8|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,buttons]).unwrap();};
   pointer(&mut m,65,85,1);pointer(&mut m,85,95,1);pointer(&mut m,95,100,1);
   assert!(m.status_tray.changes.iter().all(Option::is_none));
   pointer(&mut m,95,100,0);
   assert_eq!(m.status_tray.session_lines()[0].bytes(),b"1 FILES MOVED");
   assert!(m.status_tray.changes[1].is_none());
   let before=m.status_tray.changes;
   pointer(&mut m,95,100,1);pointer(&mut m,110,110,1);pointer(&mut m,95,100,1);pointer(&mut m,95,100,0);
   assert!(m.status_tray.changes==before);
   // Existing keyboard placement records once, not when its boundary is hit.
   m.control(b"Kh").unwrap();assert_eq!(m.status_tray.session_lines()[0].bytes(),b"1 FILES MOVED");
   assert_eq!(m.status_tray.session_lines()[1].bytes(),b"2 FILES MOVED");
   assert!(m.status_tray.changes[2].is_none());
   // An unfinished drag cancelled by an explicit key still retains any
   // geometry already accepted, but release cannot add a duplicate.
   pointer(&mut m,115,100,1);pointer(&mut m,125,110,1);
   m.control(b"K1").unwrap();let cancelled=m.status_tray.changes;
   assert_eq!(m.status_tray.session_lines()[2].bytes(),b"3 FILES MOVED");
   pointer(&mut m,125,110,0);assert!(m.status_tray.changes==cancelled);
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn session_movement_detail_is_exact_read_only_and_invalidates_on_new_transition(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width/2).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();
   m.control(b"Kh").unwrap();
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   let left=Tray::left(width) as u16;
   click(&mut m,width-90,22);click(&mut m,left+78,339);click(&mut m,left+78,339);
   assert_eq!(m.status_tray.controls().len(),4);let history=m.status_tray.changes;let frame=m.frame.windows;
   let live=m.status_snapshot();m.status_tray.apply(Action::InspectSessionChange(3),live);
   assert!(m.status_tray.page==Some(Page::SessionChanges)); // absent entry
   for _ in 0..4{m.control(b"K\t").unwrap();}
   assert!(m.status_tray.focused()==Some(Action::InspectSessionChange(0)));m.control(b"K\n").unwrap();
   assert!(m.status_tray.page==Some(Page::SessionChangeDetail));
   for (access,ink,large) in [(0,0x263550,false),(HIGH_CONTRAST,0xffffff,false),(HIGH_CONTRAST,0xffffff,true)]{
    m.access=access;if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (i,label) in [b"1 FILES MOVED".as_slice(),b"FROM X Y  45 75",b"TO X Y    65 75",b"READ ONLY  SESSION ONLY"].into_iter().enumerate(){
     assert_eq!(m.status_tray.session_detail_lines()[i].bytes(),label);
     let top=110+23*i as u16;let start=usize::from(left+16);let span=396;
     for y in top..top+if large{21}else{14}{
      let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut oracle=vec![0;usize::from(width)];let mut row=SceneRow{y:y as i32,pixels:&mut oracle};
      if large{desktop_accessibility_extra::label(&mut row,start as i32,top as i32,span as i32,label,ink);}else{row.text(start as i32,top as i32,label,ink);}
      assert!(actual[start..start+span].iter().zip(&oracle[start..start+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{width} {label:?} {y}");
     }
    }
   }
    assert!(m.status_tray.changes==history);assert!(m.frame.windows==frame);
    click(&mut m,left+78,226);assert!(m.status_tray.focused()==Some(Action::InspectSessionChange(0)));
    click(&mut m,left+247,262);assert!(m.status_tray.page==Some(Page::SessionChangeDetail));
    m.status_tray.record_move(b"FILES",(45,75),(65,75)); // identical visible event is still a different entry
    assert_eq!(m.status_tray.session_detail_lines()[0].bytes(),b"SESSION HISTORY CHANGED");
    click(&mut m,left+78,226);assert!(m.status_tray.focused().is_none());
    assert_eq!(m.status_tray.controls().len(),5);
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn style_history_detail_records_only_applied_values_and_keeps_the_shell_unchanged(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width/2).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let original=m.style;
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   m.control(b"Ka").unwrap();click(&mut m,84,height-90);click(&mut m,84,height-57);click(&mut m,245,height-102);
   click(&mut m,245,height-184);click(&mut m,100,height-157);click(&mut m,245,height-157);click(&mut m,100,height-130);
   assert!(m.style==original);assert!(m.status_tray.changes.iter().all(Option::is_none));
   click(&mut m,245,height-102);assert!(m.style!=original);
   assert_eq!(m.status_tray.session_lines()[0].bytes(),b"1 STYLE APPLIED");
   assert!(m.status_tray.changes[1].is_none());
   m.control(b"Ka").unwrap();
   let left=Tray::left(width) as u16;
   click(&mut m,width-90,22);click(&mut m,left+78,339);click(&mut m,left+78,339);
   let history=m.status_tray.changes;let style=m.style;let windows=m.frame.windows;
   click(&mut m,left+247,262);assert!(m.status_tray.page==Some(Page::SessionChangeDetail));
   for (access,ink,large) in [(0,0x263550,false),(HIGH_CONTRAST,0xffffff,false),(HIGH_CONTRAST,0xffffff,true)]{
    m.access=access;if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (i,label) in [b"ACCENT AMBER TO MINT".as_slice(),b"WALL GRAD TO WALL REVERSE",b"CHROME STD TO CHROME CRISP",b"DOCK STD TO DOCK QUIET"].into_iter().enumerate(){
     assert_eq!(m.status_tray.session_detail_lines()[i].bytes(),label);
     let top=110+23*i as u16;let start=usize::from(left+16);let span=396;
     for y in top..top+if large{21}else{14}{
      let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut oracle=vec![0;usize::from(width)];let mut row=SceneRow{y:y as i32,pixels:&mut oracle};
      if large{desktop_accessibility_extra::label(&mut row,start as i32,top as i32,span as i32,label,ink);}else{row.text(start as i32,top as i32,label,ink);}
      assert!(actual[start..start+span].iter().zip(&oracle[start..start+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{width} {label:?} {y}");
     }
    }
   }
   click(&mut m,left+78,226);assert!(m.status_tray.focused()==Some(Action::InspectSessionChange(0)));
   assert!(m.status_tray.changes==history);assert!(m.style==style);assert!(m.frame.windows==windows);
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn session_aid_detail_preserves_actual_applied_preset_and_pages_changed_bits(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width/2).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   click(&mut m,460,height-25);click(&mut m,115,height-237);click(&mut m,275,height-274);
   click(&mut m,110,height-124);click(&mut m,110,height-148); // window clarity preview
   assert!(m.access_tools.reviewing_preset());
   assert!(m.status_tray.changes.iter().all(Option::is_none));assert_eq!(m.access_tools.checkpoint_masks(),(0,0));
   click(&mut m,270,height-68);
   assert_eq!(m.status_tray.session_lines()[0].bytes(),b"1 VISUAL AIDS CHANGED");
   assert_eq!(m.access_tools.checkpoint_masks().1.count_ones(),5);
   assert!(m.status_tray.changes[1].is_none());
   m.control(b"Ka").unwrap();
   let left=Tray::left(width) as u16;
   click(&mut m,width-90,22);click(&mut m,left+78,339);click(&mut m,left+78,339);
   let history=m.status_tray.changes;let masks=m.access_tools.checkpoint_masks();let geometry=m.frame.windows;
   click(&mut m,left+247,262);
   assert!(m.status_tray.page==Some(Page::SessionChangeDetail));assert_eq!(m.status_tray.detail_aids().unwrap().pages(),2);
   for page in 0..2{
    assert_eq!(m.status_tray.aid_page,page);
    let labels=if page==0{[b"TITLE CONTRAST OFF TO ON".as_slice(),b"BOLD TITLES OFF TO ON",b"TITLE BUTTON EDGE OFF TO ON",b"WINDOW EDGE OFF TO ON"]}
     else{[b"FILES PATH CONTRAST OFF TO ON".as_slice(),b"",b"",b""]};
    for (access,ink,large) in [(0,0x263550,false),(HIGH_CONTRAST,0xffffff,false),(HIGH_CONTRAST,0xffffff,true)]{
     m.access=access;if m.access_tools.large_labels()!=large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
     for (i,label) in labels.into_iter().enumerate(){
      assert_eq!(m.status_tray.session_detail_lines()[i].bytes(),label);
      let top=110+23*i as u16;let start=usize::from(left+16);let span=396;
      for y in top..top+if large{21}else{14}{
       let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       let mut oracle=vec![0;usize::from(width)];let mut row=SceneRow{y:y as i32,pixels:&mut oracle};
       if large{desktop_accessibility_extra::label(&mut row,start as i32,top as i32,span as i32,label,ink);}else{row.text(start as i32,top as i32,label,ink);}
       assert!(actual[start..start+span].iter().zip(&oracle[start..start+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{width} {label:?} {y}");
      }
     }
    }
    if page==0{click(&mut m,left+247,262);}
   }
   click(&mut m,left+247,262);assert_eq!(m.status_tray.aid_page,1); // next ends safely
   click(&mut m,left+78,262);assert_eq!(m.status_tray.aid_page,0);
   assert!(m.status_tray.changes==history);assert!(m.frame.windows==geometry);assert_eq!(m.access_tools.checkpoint_masks().1,masks.1);
   m.status_tray.record_aids((0,0,0),(0,0,0));assert!(m.status_tray.changes==history);
   m.status_tray.record_aids((0,0,0),(HIGH_CONTRAST,0,0));
   assert_eq!(m.status_tray.session_detail_lines()[0].bytes(),b"SESSION HISTORY CHANGED");assert_eq!(m.status_tray.controls().len(),2);
   click(&mut m,left+78,226);assert!(m.status_tray.focused().is_none());
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn adjacent_session_detail_navigation_is_read_only_bounded_and_stale_safe(){
  use super::super::{Manager,HIGH_CONTRAST};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width/2).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();
   m.status_tray.record_transition(b"FOCUS",b"FILES",b"TERMINAL");
   m.status_tray.record_move(b"FILES",(45,75),(65,75));
   m.status_tray.record_aids((0,0,0),(31,0,0));
   let history=m.status_tray.changes;let windows=m.frame.windows;
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   let left=Tray::left(width) as u16;
   click(&mut m,width-90,22);click(&mut m,left+78,339);click(&mut m,left+78,339);click(&mut m,left+247,262);
   assert!(m.status_tray.page==Some(Page::SessionChangeDetail));
   assert_eq!(m.status_tray.detail_entry.unwrap().0,0);
   assert_eq!(m.status_tray.session_detail_title().bytes(),b"AIDS 1 OF 2  ENTRY 1/3");
   assert_eq!(m.status_tray.controls().len(),6);
   assert!(m.status_tray.adjacent_session_entry(true).is_none());
   click(&mut m,left+247,262);assert_eq!(m.status_tray.aid_page,1);
   assert_eq!(m.status_tray.session_detail_title().bytes(),b"AIDS 2 OF 2  ENTRY 1/3");
   click(&mut m,left+247,299); // older entry, resets per-entry page
   assert_eq!(m.status_tray.detail_entry.unwrap().0,1);assert_eq!(m.status_tray.aid_page,0);
   assert_eq!(m.status_tray.session_detail_lines()[0].bytes(),b"2 FILES MOVED");
   assert_eq!(m.status_tray.session_detail_title().bytes(),b"CHANGE DETAIL  ENTRY 2/3");
   assert!(m.status_tray.focused()==Some(Action::StepSessionEntry(false)));
   m.control(b"K\n").unwrap(); // same focused action from the keyboard
   assert_eq!(m.status_tray.detail_entry.unwrap().0,2);
   assert_eq!(m.status_tray.session_detail_lines()[0].bytes(),b"3 FOCUS TERMINAL");
   assert_eq!(m.status_tray.session_detail_title().bytes(),b"CHANGE DETAIL  ENTRY 3/3");
   m.control(b"K\n").unwrap();assert_eq!(m.status_tray.detail_entry.unwrap().0,2); // no wrap
   click(&mut m,left+78,262);assert_eq!(m.status_tray.detail_entry.unwrap().0,1);
   click(&mut m,left+78,262);assert_eq!(m.status_tray.detail_entry.unwrap().0,0);
   assert_eq!(m.status_tray.aid_page,0);assert!(m.status_tray.focused()==Some(Action::StepSessionEntry(true)));
   assert!(m.status_tray.changes==history);assert!(m.frame.windows==windows);
   m.access=HIGH_CONTRAST;
   m.status_tray.record_change(b"LAYOUT",b"TILED");
   assert_eq!(m.status_tray.session_detail_lines()[0].bytes(),b"SESSION HISTORY CHANGED");
   let live=m.status_snapshot();m.status_tray.apply(Action::StepSessionEntry(false),live);
   assert!(m.status_tray.detail_entry.is_none());assert_eq!(m.status_tray.controls().len(),2);
   assert_eq!(m.status_tray.session_detail_title().bytes(),b"CHANGE DETAIL");
   click(&mut m,left+78,226);assert!(m.status_tray.focused().is_none());
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn history_pause_is_explicit_preserves_prior_entries_and_does_not_backfill(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width/2).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();
   m.control(b"K2").unwrap();let history=m.status_tray.changes;assert_eq!(m.status_tray.session_lines()[0].bytes(),b"1 FOCUS TERMINAL");
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   let left=Tray::left(width) as u16;
   click(&mut m,width-90,22);click(&mut m,left+78,339);click(&mut m,left+247,339);
   assert!(m.status_tray.page==Some(Page::HistoryOptions));assert!(!m.status_tray.history_paused);
   assert!(m.status_tray.focused().is_none());
   for _ in 0..3{m.control(b"K\t").unwrap();}
   assert!(m.status_tray.focused()==Some(Action::ToggleHistory));assert!(!m.status_tray.history_paused);
   m.control(b"K\n").unwrap();assert!(m.status_tray.history_paused);
   assert!(m.status_tray.changes==history);assert_eq!(m.status_tray.history_option_lines()[2].bytes(),b"RESUME ONLY FUTURE ACTIONS");
   for (access,ink,large) in [(0,0x263550,false),(HIGH_CONTRAST,0xffffff,false),(HIGH_CONTRAST,0xffffff,true)]{
    m.access=access;if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (i,label) in [b"TRACKING PAUSED".as_slice(),b"1 RETAINED ENTRIES",b"RESUME ONLY FUTURE ACTIONS",b"SESSION ONLY  NO DISK"].into_iter().enumerate(){
     let top=110+23*i as u16;let start=usize::from(left+16);let span=396;
     for y in top..top+if large{21}else{14}{
      let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut oracle=vec![0;usize::from(width)];let mut row=SceneRow{y:y as i32,pixels:&mut oracle};
      if large{desktop_accessibility_extra::label(&mut row,start as i32,top as i32,span as i32,label,ink);}else{row.text(start as i32,top as i32,label,ink);}
      assert!(actual[start..start+span].iter().zip(&oracle[start..start+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{width} {label:?} {y}");
     }
    }
   }
   click(&mut m,width-90,22);assert!(!m.status_tray.is_open());
   m.control(b"K1").unwrap();m.control(b"K2").unwrap();assert_eq!(m.front(),2);assert!(m.status_tray.changes==history);
   click(&mut m,width-90,22);click(&mut m,left+78,339);click(&mut m,left+247,339);
   assert!(m.status_tray.history_paused);click(&mut m,left+78,262);assert!(!m.status_tray.history_paused);
   assert!(m.status_tray.changes==history);
   click(&mut m,left+78,226);assert!(m.status_tray.focused()==Some(Action::Open(Page::HistoryOptions)));
   click(&mut m,width-90,22);m.control(b"K1").unwrap();
   assert_eq!(m.status_tray.session_lines()[0].bytes(),b"1 FOCUS FILES");
   assert_eq!(m.status_tray.session_lines()[1].bytes(),b"2 FOCUS TERMINAL");assert!(m.status_tray.changes[2].is_none());
   let replaced=Manager::new(&m.wire()).unwrap();assert!(!replaced.status_tray.history_paused);assert!(replaced.status_tray.changes.iter().all(Option::is_none));
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn history_summary_counts_only_retained_accepted_entries_without_mutation(){
  let live=snapshot();let mut tray=Tray::default();
  tray.record_move(b"FILES",(1,2),(3,4));
  tray.record_transition(b"THEME",b"LIGHT",b"DARK");
  tray.record_transition(b"HINDI LABELS",b"OFF",b"ON");
  tray.record_transition(b"FOCUS",b"FILES",b"TERMINAL");
  tray.record_move(b"TERMINAL",(4,4),(4,4));
  let original=tray.changes;
  tray.open();tray.apply(Action::Open(Page::HistoryOptions),live);
  for _ in 0..4{tray.advance(false);}
  assert!(tray.focused()==Some(Action::Open(Page::HistorySummary)));
  tray.apply(tray.focused().unwrap(),live);
  let rows=tray.history_summary_lines();
  assert_eq!(rows[0].bytes(),b"WINDOW AND FOCUS  2");
  assert_eq!(rows[1].bytes(),b"APPEARANCE  1");
  assert_eq!(rows[2].bytes(),b"ACCESS AND LABELS  1");
  assert_eq!(rows[3].bytes(),b"4 RETAINED  SESSION ONLY");
  assert!(tray.changes==original);
  tray.apply(Action::Back,live);
  assert!(tray.focused()==Some(Action::Open(Page::HistorySummary)));
  tray.apply(Action::ToggleHistory,live);
  tray.record_transition(b"THEME",b"DARK",b"LIGHT");
  assert!(tray.changes==original);
  tray.apply(Action::ToggleHistory,live);
  tray.record_transition(b"THEME",b"DARK",b"LIGHT");
  assert_eq!(tray.history_summary_lines()[0].bytes(),b"WINDOW AND FOCUS  1");
  assert_eq!(tray.history_summary_lines()[1].bytes(),b"APPEARANCE  2");
  tray.apply(Action::Open(Page::SessionChanges),live);tray.apply(Action::BeginSessionClear,live);
  tray.apply(Action::ConfirmSessionClear,live);
  assert_eq!(tray.history_summary_lines()[3].bytes(),b"0 RETAINED  SESSION ONLY");
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn grouped_history_details_preserve_original_ordinals_and_refuse_stale_selection(){
  let live=snapshot();let mut tray=Tray::default();
  tray.record_transition(b"THEME",b"LIGHT",b"DARK");
  tray.record_transition(b"FOCUS",b"FILES",b"TERMINAL");
  tray.record_transition(b"HINDI LABELS",b"OFF",b"ON");
  tray.record_transition(b"THEME",b"DARK",b"LIGHT");
  let original=tray.changes;
  tray.open();tray.apply(Action::Open(Page::HistorySummary),live);
  tray.apply(Action::Open(Page::HistoryGroup(1)),live);
  assert_eq!(tray.group_lines(1)[0].bytes(),b"1 THEME LIGHT");
  assert_eq!(tray.group_lines(1)[1].bytes(),b"4 THEME DARK");
  assert_eq!(tray.controls().len(),4);
  tray.apply(Action::InspectSessionChange(2),live);assert!(tray.page==Some(Page::HistoryGroup(1)));
  tray.apply(Action::InspectSessionChange(0),live);
  assert_eq!(tray.session_detail_lines()[0].bytes(),b"1 THEME LIGHT");
  tray.apply(Action::StepSessionEntry(false),live);
  assert_eq!(tray.session_detail_lines()[0].bytes(),b"4 THEME DARK");
  assert!(tray.adjacent_session_entry(false).is_none());
  tray.apply(Action::Back,live);
  assert!(tray.focused()==Some(Action::InspectSessionChange(1)));
  assert!(tray.changes==original);
  tray.apply(Action::InspectSessionChange(1),live);
  tray.record_transition(b"FOCUS",b"TERMINAL",b"FILES");
  assert!(tray.detail_entry.is_none());assert!(tray.adjacent_session_entry(true).is_none());
  tray.apply(Action::Back,live);assert!(tray.page==Some(Page::HistoryGroup(1)));assert!(tray.focused().is_none());
  assert_eq!(tray.group_lines(1)[0].bytes(),b"2 THEME LIGHT");
  tray.apply(Action::Back,live);assert!(tray.focused()==Some(Action::Open(Page::HistoryGroup(1))));
  tray.apply(Action::Open(Page::HistoryGroup(8)),live);assert!(tray.page==Some(Page::HistorySummary));
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn clearing_session_changes_requires_fresh_explicit_consent_and_has_no_hidden_copy(){
  let live=snapshot();let mut tray=Tray::default();
  for _ in 0..4{tray.record_change(b"STYLE",b"APPLIED");}
  tray.open();tray.apply(Action::Open(Page::Diagnostics),live);tray.apply(Action::Open(Page::SessionChanges),live);
  let original=tray.changes;
  tray.apply(Action::BeginSessionClear,live);assert!(tray.page==Some(Page::ConfirmSessionClear));
  assert!(tray.focused().is_none());assert_eq!(tray.clear_session_lines()[0].bytes(),b"CLEAR 4 SESSION ENTRIES");
  tray.apply(Action::CancelSessionClear,live);assert!(tray.changes==original);assert!(tray.focused()==Some(Action::BeginSessionClear));
  tray.apply(Action::BeginSessionClear,live);
  // Even an identical visible label represents a new accepted transition;
  // it must invalidate the earlier user review, not erase new history.
  tray.record_change(b"STYLE",b"APPLIED");assert!(tray.changes==original);
  assert!(!tray.clear_is_current());assert!(tray.focused().is_none());assert_eq!(tray.controls().len(),1);
  assert_eq!(tray.clear_session_lines()[0].bytes(),b"SESSION HISTORY CHANGED");
  tray.apply(Action::ConfirmSessionClear,live);assert!(tray.changes==original);
  tray.apply(Action::CancelSessionClear,live);tray.apply(Action::BeginSessionClear,live);
  tray.advance(false);assert!(tray.focused()==Some(Action::CancelSessionClear));
  tray.advance(false);assert!(tray.focused()==Some(Action::ConfirmSessionClear));
  tray.apply(Action::ConfirmSessionClear,live);assert!(tray.changes.iter().all(Option::is_none));
  assert!(tray.clear_candidate.is_none());assert_eq!(tray.controls().len(),2);
  assert_eq!(tray.session_lines()[0].bytes(),b"NO SESSION CHANGES");tray.close();tray.open();
  assert!(tray.changes.iter().all(Option::is_none));
 }
 #[test]fn hit_navigation_wrap_and_return_restore_the_correct_entry(){
  let mut t=Tray::default();let s=snapshot();
  assert!(Tray::bar_hit(640,450,18));
  assert!(!Tray::bar_hit(640,450,48));assert!(!Tray::bar_hit(640,300,18));
  t.open();t.advance(true);
  #[cfg(feature="slint-about")] assert!(t.focused()==Some(Action::Open(Page::Diagnostics)));
  #[cfg(not(feature="slint-about"))] assert!(t.focused()==Some(Action::UndoPin));
  t.advance(false);assert!(t.focused()==Some(Action::Open(Page::Windows)));
  t.apply(Action::Open(Page::Input),s);t.advance(false);assert!(t.focused()==Some(Action::Back));
  t.apply(Action::Back,s);assert!(t.focused()==Some(Action::Open(Page::Input)));
  assert!(t.click(640,440,254)==Some(Action::Open(Page::Pins)));
 }
 #[test]fn diagnostic_leaf_returns_to_its_source_and_new_pins_stay_live(){
  let mut t=Tray::default();let mut now=snapshot();t.open();
  t.apply(Action::Open(Page::Diagnostics),now);t.apply(Action::Freeze,now);
  now.aids=3;now.large_labels=true;now.focus_outline=true;now.cool_focus=true;
  t.apply(Action::Open(Page::Visual),now);
  assert_eq!(details(Page::Visual,t.frozen.unwrap_or(now),Pin::Active)[0].bytes(),b"ADVANCED AIDS  0");
  t.apply(Action::Back,now);
  assert!(t.focused()==Some(Action::Open(Page::Visual)));
  t.apply(Action::Back,now);
  assert!(t.focused()==Some(Action::Open(Page::Diagnostics)));
  t.apply(Action::SetPin(Pin::Resolution),now);
  assert_eq!(t.readout(now).bytes(),b"640 X 480");
  t.apply(Action::SetPin(Pin::Palette),now);now.palette=b"CRYSTAL DARK";
  assert_eq!(t.readout(now).bytes(),b"CRYSTAL DARK");
  let rows=details(Page::Bounds,now,Pin::Active);
  assert_eq!(rows[1].bytes(),b"RIGHT 351  BOTTOM 290");
  assert_eq!(rows[3].bytes(),b"RIGHT 367  BOTTOM 299");
 }
 #[test]fn checkpoint_survives_close_but_hold_does_not_and_tracks_live_changes(){
  let mut t=Tray::default();let mut now=snapshot();t.open();
  assert_eq!(checkpoint_details(Page::Checkpoint,t.checkpoint,now)[0].bytes(),b"NO CHECKPOINT");
  t.apply(Action::Open(Page::Diagnostics),now);t.apply(Action::Open(Page::Checkpoint),now);
  t.apply(Action::Freeze,now);
  now.pointer=(200,100);now.primary=true;
  t.apply(Action::CaptureCheckpoint,now);
  t.close();assert!(t.frozen.is_none());assert!(t.checkpoint.is_some());
  t.open();now.pointer=(201,101);now.primary=false;
  assert_eq!(checkpoint_details(Page::Checkpoint,t.checkpoint,now)[0].bytes(),b"WINDOWS  SAME");
  now.front=2;now.windows[1].minimized=false;now.windows[0].x+=1;
  let rows=checkpoint_details(Page::CompareWindows,t.checkpoint,now);
  assert_eq!(rows[0].bytes(),b"ACTIVE APP  CHANGED");
  assert_eq!(rows[1].bytes(),b"LAYOUT  SAME");
  assert_eq!(rows[2].bytes(),b"VISIBILITY  CHANGED");
  assert_eq!(rows[3].bytes(),b"POSITIONS OR SIZE  CHANGED");
  now.palette=b"CRYSTAL DARK";now.contrast=true;now.large_pointer=true;
  let rows=checkpoint_details(Page::Checkpoint,t.checkpoint,now);
  assert_eq!(rows[0].bytes(),b"WINDOWS  CHANGED");
  assert_eq!(rows[1].bytes(),b"DISPLAY  CHANGED");
  assert_eq!(rows[2].bytes(),b"VISUAL AIDS  CHANGED");
  let rows=checkpoint_details(Page::CompareDisplay,t.checkpoint,now);
  assert_eq!(rows[2].bytes(),b"SAVED CRYSTAL LIGHT");
  assert_eq!(rows[3].bytes(),b"LIVE  CRYSTAL DARK");
  let rows=checkpoint_details(Page::CompareVisual,t.checkpoint,now);
  assert_eq!(rows[0].bytes(),b"POINTER STYLE  CHANGED");
  assert_eq!(rows[1].bytes(),b"CONTRAST  CHANGED");
  t.apply(Action::CaptureCheckpoint,now);
  assert_eq!(checkpoint_details(Page::Checkpoint,t.checkpoint,now)[2].bytes(),b"VISUAL AIDS  SAME");
  t.apply(Action::ClearCheckpoint,now);assert!(t.checkpoint.is_none());
  assert!(Tray::default().checkpoint.is_none());
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn checkpoint_values_are_exact_and_never_apply_reference(){
  let old=snapshot();let mut live=old;
  live.front=2;live.tiled=true;live.windows[1].minimized=false;
  live.windows[0].x=0;live.windows[0].y=48;live.windows[0].width=320;
  let rows=checkpoint_details(Page::CompareFiles,Some(old),live);
  assert_eq!(rows[0].bytes(),b"SAVED ACTIVE");
  assert_eq!(rows[1].bytes(),b"XY 12 61 SIZE 340X230");
  assert_eq!(rows[2].bytes(),b"LIVE  VISIBLE");
  assert_eq!(rows[3].bytes(),b"XY 0 48 SIZE 320X230");
  let rows=checkpoint_details(Page::CompareTerminal,Some(old),live);
  assert_eq!(rows[0].bytes(),b"SAVED MINIMIZED");
  assert_eq!(rows[2].bytes(),b"LIVE  ACTIVE");
  let rows=checkpoint_details(Page::CompareFocus,Some(old),live);
  assert_eq!(rows[0].bytes(),b"SAVED FILES FLOATING");
  assert_eq!(rows[1].bytes(),b"LIVE  TERMINAL TILED");
  assert_eq!(rows[2].bytes(),b"SAVED 1 VISIBLE");
  assert_eq!(rows[3].bytes(),b"LIVE  2 VISIBLE");
  live.large_pointer=true;live.mono_pointer=true;live.contrast=true;
  live.large_labels=true;live.focus_outline=true;live.cool_focus=true;
  live.aids=3;live.access_flags=(7,7,3);
  let rows=checkpoint_details(Page::ComparePointer,Some(old),live);
  assert_eq!(rows[0].bytes(),b"SAVED STANDARD COLOR");
  assert_eq!(rows[1].bytes(),b"LIVE  LARGE MONO");
  assert_eq!(rows[2].bytes(),b"SAVED THEME CONTRAST");
  assert_eq!(rows[3].bytes(),b"LIVE  HIGH CONTRAST");
  let rows=checkpoint_details(Page::CompareAids,Some(old),live);
  assert_eq!(rows[0].bytes(),b"SAVED AIDS 0 READING 0");
  assert_eq!(rows[1].bytes(),b"LIVE  AIDS 3 READING 2");
  assert_eq!(rows[2].bytes(),b"SAVED LABEL OFF EDGE OFF DEFAULT");
  assert_eq!(rows[3].bytes(),b"LIVE  LABEL ON EDGE ON COOL");
  let mut tray=Tray::default();tray.open();tray.apply(Action::CaptureCheckpoint,old);
  tray.apply(Action::Freeze,old);
  for (page,parent) in [(Page::CompareFiles,Page::CompareWindows),
   (Page::CompareTerminal,Page::CompareWindows),(Page::CompareFocus,Page::CompareWindows),
   (Page::ComparePointer,Page::CompareVisual),(Page::CompareAids,Page::CompareVisual)]{
   assert_eq!(checkpoint_details(page,None,live)[0].bytes(),b"NO CHECKPOINT");
   tray.apply(Action::Open(page),live);
   tray.apply(Action::Back,live);
   assert!(tray.page==Some(parent));
   assert!(tray.focused()==Some(Action::Open(page)));
   assert_eq!(tray.checkpoint.unwrap().front,old.front);
   assert_eq!(tray.frozen.unwrap().front,old.front);
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn equal_aid_counts_cannot_hide_changed_flags_or_reading_preferences(){
  let mut old=snapshot();old.aids=1;old.access_flags=(0,1,1);
  let mut live=old;live.access_flags=(0,2,2);
  assert_eq!(old.aids,live.aids);
  assert_eq!(checkpoint_details(Page::Checkpoint,Some(old),live)[2].bytes(),b"VISUAL AIDS  CHANGED");
  assert_eq!(checkpoint_details(Page::CompareVisual,Some(old),live)[3].bytes(),b"OTHER VISUAL AIDS  CHANGED");
  live.access_flags=old.access_flags;
  live.pointer=(2,3);live.primary=true;
  assert_eq!(checkpoint_details(Page::Checkpoint,Some(old),live)[2].bytes(),b"VISUAL AIDS  SAME");
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn detail_pages_render_exact_values_in_both_viewports_and_contrasts(){
  for width in [640u16,1280]{
   let mut live=snapshot();live.width=width;live.height=if width==640{480}else{800};
   live.front=2;live.windows[1].minimized=false;live.access_flags=(1,3,3);
   let mut t=Tray::default();t.open();t.apply(Action::CaptureCheckpoint,snapshot());
   t.apply(Action::Freeze,snapshot()); // Details still compare actual live state.
   for page in [Page::CompareFiles,Page::CompareTerminal,Page::CompareFocus,Page::ComparePointer,Page::CompareAids,Page::CompareAidGroup(0),Page::CompareAidGroup(1),Page::CompareAidGroup(2),Page::CompareAidGroup(3),Page::CompareAidGroup(4),Page::CompareAidGroup(5)]{
    t.apply(Action::Open(page),live);
    let rows=checkpoint_details(page,t.checkpoint,live);
    for ink in [0x263550,0xffffff]{
     let colors=[0xdee5fa,0x95a3bc,0xdde4f7,ink,0x523e9d,0xffffff,0xf79f3c,0x10131c];
     let x=Tray::left(width)+16;
     for (i,label) in rows.iter().enumerate(){
      let top=TOP+55+i as i32*23;
      assert!(x+label.bytes().len() as i32*12<=Tray::left(width)+WIDTH-1);
      for y in top..top+14{
       let mut actual=vec![0;usize::from(width)];
       t.render::<true>(&mut SceneRow{y,pixels:&mut actual},live,colors,0x69d8ff);
       let mut expected=vec![0;usize::from(width)];
       SceneRow{y,pixels:&mut expected}.text(x,top,label.bytes(),ink);
       let end=x as usize+label.bytes().len()*12;
       assert!(actual[x as usize..end].iter().zip(expected[x as usize..end].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
      }
     }
    }
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn named_aid_groups_cover_every_actual_flag_and_return_to_origin(){
  let mut old=snapshot();old.access_flags=(0,1,1);
  let mut live=old;live.access_flags=(0,2,2);
  let mut seen=(0u16,0u16);
  let mut t=Tray::default();t.open();t.apply(Action::CaptureCheckpoint,old);
  for group in 0..6{
   let page=Page::CompareAidGroup(group);
   let (_,fields)=super::super::desktop_accessibility_extra::checkpoint_group(group);
   for &(_,reading,mask) in fields{
    let prior=if reading{&mut seen.1}else{&mut seen.0};
    assert_eq!(*prior&mask,0);*prior|=mask;
   }
   t.apply(Action::Open(Page::CompareAids),live);t.apply(Action::Open(page),live);
   t.apply(Action::Back,live);assert!(t.focused()==Some(Action::Open(page)));
   assert_eq!(checkpoint_details(page,None,live)[0].bytes(),b"NO CHECKPOINT");
  }
  assert_eq!(seen,(0xfff,0x3ff));
  let rows=checkpoint_details(Page::CompareAidGroup(0),Some(old),live);
  assert_eq!(rows[0].bytes(),b"LOCATOR ON TO OFF");
  assert_eq!(rows[1].bytes(),b"AXIS GUIDES OFF TO ON");
  assert_eq!(rows[2].bytes(),b"ARROW OFF TO OFF");
  let rows=checkpoint_details(Page::CompareAidGroup(3),Some(old),live);
  assert_eq!(rows[0].bytes(),b"DIM WALLPAPER ON TO OFF");
  assert_eq!(rows[1].bytes(),b"TOP BAR CONTRAST OFF TO ON");
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn checkpoint_reference_undo_is_single_use_and_never_changes_live(){
  let old=snapshot();let mut live=old;live.front=2;
  let mut t=Tray::default();t.open();t.apply(Action::CaptureCheckpoint,old);
  t.apply(Action::UndoCheckpoint,live);assert!(t.checkpoint.is_none());
  t.apply(Action::CaptureCheckpoint,old);t.apply(Action::CaptureCheckpoint,live);
  t.apply(Action::Freeze,old);t.close();t.open();
  let mut motion=live;motion.pointer=(400,100);motion.primary=true;
  t.apply(Action::CaptureCheckpoint,motion); // no meaningful reference change
  t.apply(Action::UndoCheckpoint,motion);assert_eq!(t.checkpoint.unwrap().front,1);
  assert!(t.checkpoint_undo.is_none());t.apply(Action::UndoCheckpoint,motion);
  assert_eq!(t.checkpoint.unwrap().front,1);
  t.apply(Action::ClearCheckpoint,live);t.apply(Action::ClearCheckpoint,live);
  assert!(t.checkpoint.is_none());t.apply(Action::UndoCheckpoint,live);
  assert_eq!(t.checkpoint.unwrap().front,1);
  assert_eq!(checkpoint_details(Page::Checkpoint,t.checkpoint,live)[0].bytes(),b"WINDOWS  CHANGED");
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn checkpoint_redo_restores_exact_reference_including_empty_without_replaying_live(){
  let old=snapshot();let mut live=old;live.front=2;
  let mut t=Tray::default();t.open();
  t.apply(Action::SetPin(Pin::Resolution),old);
  t.apply(Action::Freeze,old);
  t.apply(Action::CaptureCheckpoint,old);
  t.apply(Action::CaptureCheckpoint,live);
  t.apply(Action::UndoCheckpoint,live);assert_eq!(t.checkpoint.unwrap().front,1);
  let mut motion=old;motion.pointer=(300,100);motion.primary=true;
  t.apply(Action::CaptureCheckpoint,motion); // identical reference retains redo.
  assert_eq!(t.checkpoint_redo.unwrap().unwrap().front,2);
  t.apply(Action::RedoCheckpoint,motion);assert_eq!(t.checkpoint.unwrap().front,2);
  assert!(t.checkpoint_redo.is_none());
  t.apply(Action::ClearCheckpoint,live);t.apply(Action::UndoCheckpoint,live);
  assert_eq!(t.checkpoint.unwrap().front,2);assert!(matches!(t.checkpoint_redo,Some(None)));
  t.apply(Action::RedoCheckpoint,live);assert!(t.checkpoint.is_none());
  t.apply(Action::UndoCheckpoint,live);assert_eq!(t.checkpoint.unwrap().front,2);
  t.apply(Action::CaptureCheckpoint,old);assert!(t.checkpoint_redo.is_none());
  assert_eq!(t.frozen.unwrap().front,1);assert!(t.pin==Pin::Resolution);
  assert_eq!(checkpoint_details(Page::Checkpoint,t.checkpoint,live)[0].bytes(),b"WINDOWS  CHANGED");
 }
 #[test]fn checkpoint_navigation_returns_to_origin_and_preserves_pin(){
  let mut t=Tray::default();let s=snapshot();t.open();
  t.apply(Action::SetPin(Pin::Resolution),s);
  t.apply(Action::Open(Page::Diagnostics),s);
  t.apply(Action::Open(Page::Checkpoint),s);
  t.apply(Action::Open(Page::CompareVisual),s);
  t.apply(Action::Back,s);
  assert!(t.focused()==Some(Action::Open(Page::CompareVisual)));
  t.apply(Action::Back,s);
  assert!(t.focused()==Some(Action::Open(Page::Checkpoint)));
  assert_eq!(t.readout(s).bytes(),b"640 X 480");
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn manager_snapshots_actual_aid_identity_and_reading_flags(){
  use super::super::{DesktopFrame,Manager};
  let s=snapshot();
  let wire=DesktopFrame{width:s.width,height:s.height,front:s.front,launcher:false,
   windows:s.windows,pointer_x:10,pointer_y:20}.wire();
  let mut m=Manager::new(&wire).unwrap();
  let mut focus=None;
  m.access_tools.apply(139,&mut focus); // Locator aid
  m.access_tools.apply(160,&mut focus); // Backdrop reading aid
  let old=m.status_snapshot();
  m.status_tray.apply(Action::CaptureCheckpoint,old);
  m.access_tools.apply(139,&mut focus);
  m.access_tools.apply(140,&mut focus); // Swap Locator for Axis Guides.
  m.access_tools.apply(160,&mut focus);
  m.access_tools.apply(161,&mut focus); // Swap Backdrop for Top Bar.
  let live=m.status_snapshot();
  assert_eq!(old.aids,live.aids);
  assert_eq!(old.access_flags.2.count_ones(),live.access_flags.2.count_ones());
  assert_ne!(old.access_flags,live.access_flags);
  assert_eq!(checkpoint_details(Page::Checkpoint,m.status_tray.checkpoint,live)[2].bytes(),b"VISUAL AIDS  CHANGED");
  assert_eq!(m.wire(),wire);
 }
 #[test]fn manager_uses_existing_modal_wire_and_drops_backdrop_press(){
  use super::super::{DesktopFrame,Manager};
  let s=snapshot();
  let wire=DesktopFrame{width:s.width,height:s.height,front:s.front,launcher:false,
   windows:s.windows,pointer_x:10,pointer_y:20}.wire();
  let mut m=Manager::new(&wire).unwrap();
  let pointer=|m:&mut Manager,x:u16,y:u16,b:u8|{
   let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();
   assert!(m.control(&[b'M',xl,xh,yl,yh,b]).is_some());
  };
  pointer(&mut m,540,18,1);pointer(&mut m,540,18,0);
  assert_eq!(m.launcher_mode(),4);
  m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
  assert!(m.status_tray.page==Some(Page::Windows));
  pointer(&mut m,140,90,1);
  assert_eq!(m.launcher_mode(),0);
  pointer(&mut m,245,155,1);pointer(&mut m,245,155,0);
  assert_eq!(&m.wire()[12..48],&wire[12..48]);
 }

 #[test]fn top_bar_tray_and_organizer_do_not_share_modal_state(){
  use super::super::{DesktopFrame,Manager,OrganizerPage};
  let s=snapshot();
  let wire=DesktopFrame{width:s.width,height:s.height,front:s.front,launcher:false,
   windows:s.windows,pointer_x:10,pointer_y:20}.wire();
  let mut m=Manager::new(&wire).unwrap();
  let pointer=|m:&mut Manager,x:u16,y:u16,b:u8|{
   let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();
   assert!(m.control(&[b'M',xl,xh,yl,yh,b]).is_some());
  };
  pointer(&mut m,540,18,1);pointer(&mut m,540,18,0);
  assert!(m.status_tray.is_open());assert_eq!(m.organizer.page,None);
  pointer(&mut m,602,455,1);pointer(&mut m,602,455,0);
  assert!(!m.status_tray.is_open());assert_eq!(m.organizer.page,Some(OrganizerPage::Home));
  pointer(&mut m,540,18,1); // Dismiss Organizer without opening a different modal.
  pointer(&mut m,541,18,1); // A held press must not reopen anything.
  assert_eq!(m.launcher_mode(),0);
  assert_eq!(m.organizer.page,None);
  pointer(&mut m,541,18,0);pointer(&mut m,541,18,1);pointer(&mut m,541,18,0);
  assert!(m.status_tray.is_open());assert_eq!(m.organizer.page,None);
  m.control(b"Ka").unwrap();
  assert_eq!(&m.wire()[12..48],&wire[12..48]);
 }

 #[cfg(not(feature="slint-about"))]
 #[test]fn focus_reference_status_is_truthful_and_window_details_opens_only_the_existing_live_review(){
  use super::super::{DesktopFrame,Manager,OrganizerPage};
  for (w,h) in [(640,480),(1280,800)]{
   let s=snapshot();
   let mut m=Manager::new(&DesktopFrame{width:w,height:h,front:1,launcher:false,
    windows:s.windows,pointer_x:10,pointer_y:20}.wire()).unwrap();
   let click=|m:&mut Manager,x:u16,y:u16|{
    let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();
    assert!(m.control(&[b'M',xl,xh,yl,yh,1]).is_some());
    assert!(m.control(&[b'M',xl,xh,yl,yh,0]).is_some());
   };
   assert_eq!(m.status_snapshot().focus_reference,ReferenceState::None);
   click(&mut m,602,h-24);click(&mut m,94,h-72);
   click(&mut m,278,h-255);click(&mut m,278,h-72);
   let focused=m.frame.windows;
   assert_eq!(m.status_snapshot().focus_reference,ReferenceState::Ready);
   assert_eq!(details(Page::Overview,m.status_snapshot(),Pin::Active)[3].bytes(),b"FOCUS RESTORE READY");
   m.control(b"Ka").unwrap();click(&mut m,w-100,18);
   let left=Tray::left(w);
   let (x,y)=Tray::button_origin(0);click(&mut m,(left+x+30)as u16,(y+12)as u16);
   assert!(m.status_tray.page==Some(Page::Windows));
   let before=m.status_snapshot();m.status_tray.apply(Action::Freeze,before);
   let (x,y)=Tray::button_origin(3);click(&mut m,(left+x+30)as u16,(y+12)as u16);
   assert!(!m.status_tray.is_open());assert_eq!(m.organizer.page,Some(OrganizerPage::FocusMode));
   assert_eq!(m.frame.windows,focused);assert_eq!(m.frame.front,2);
   assert!(!m.organizer.focus_layout.has_review());
   click(&mut m,94,h-255);assert!(m.organizer.focus_layout.has_review());
   click(&mut m,94,h-72);
   assert!(m.status_tray.page==Some(Page::Windows));assert_eq!(m.status_tray.focus,Some(3));
   assert_eq!(m.status_tray.frozen.unwrap().windows,before.windows);
   assert_eq!(m.frame.windows,focused);assert!(!m.organizer.focus_layout.has_review());
   m.control(b"Ka").unwrap();click(&mut m,w-100,18);
   let held=m.status_snapshot();m.status_tray.apply(Action::Freeze,held);
   m.control(&[b'P',1]).unwrap();
   let live=m.status_snapshot();assert_eq!(live.focus_reference,ReferenceState::Stale);
   assert_eq!(details(Page::Overview,live,Pin::Active)[3].bytes(),b"FOCUS REFERENCE STALE");
   assert_eq!(details(Page::Overview,m.status_tray.frozen.unwrap(),Pin::Active)[3].bytes(),b"FOCUS RESTORE READY");
  }
 }

 #[cfg(not(feature="slint-about"))]
 #[test]fn pinned_layout_readout_uses_only_the_live_valid_focus_reference(){
  let mut tray=Tray::default();let mut s=snapshot();tray.open();tray.apply(Action::SetPin(Pin::Layout),s);
  assert_eq!(tray.readout(s).bytes(),b"FLOATING LAYOUT");
  s.focus_reference=ReferenceState::Ready;assert_eq!(tray.readout(s).bytes(),b"FOCUS FILES");
  tray.apply(Action::Freeze,s);
  s.front=2;assert_eq!(tray.readout(s).bytes(),b"FOCUS TERMINAL");
  assert_eq!(tray.frozen.unwrap().front,1);
  s.focus_reference=ReferenceState::Stale;s.windows[0].minimized=false;s.windows[1].minimized=false;
  assert_eq!(tray.readout(s).bytes(),b"FLOATING LAYOUT");
  s.tiled=true;assert_eq!(tray.readout(s).bytes(),b"TILED LAYOUT");
  assert_eq!(tray.frozen.unwrap().focus_reference,ReferenceState::Ready);
 }

}
