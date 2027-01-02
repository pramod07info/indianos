//! Model for the Home Canvas dock's session-only Quick Actions menu.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum Category { Apps, Files, Terminal, Settings }
#[derive(Clone,Copy)]
pub(super) enum Position { Center, Top, Bottom }
#[derive(Clone,Copy)]
pub(super) enum Action {
 Apps, Search, Appearance, Focus(u8), Place(u8,Position), Tile, Minimize, Settings, Access, Display, Help,
 #[cfg(not(feature="slint-about"))] Tools,
 #[cfg(not(feature="slint-about"))] Recent,
 #[cfg(not(feature="slint-about"))] Status,
 #[cfg(not(feature="slint-about"))] Favorites,
 #[cfg(not(feature="slint-about"))] FocusLayout,
 #[cfg(not(feature="slint-about"))] DecimalMode,
 #[cfg(not(feature="slint-about"))] WindowVisibility,
 #[cfg(not(feature="slint-about"))] Calculator,
 #[cfg(not(feature="slint-about"))] Converter,
 #[cfg(not(feature="slint-about"))] Capacity,
 #[cfg(not(feature="slint-about"))] UnitConversions,
}
use self::{Action as A, Category as C, Position as P};
const APPS:&[(&[u8],A)]=&[
 (b"OPEN APPS",A::Apps),(b"FIND AN APP",A::Search),(b"OPEN APPEARANCE",A::Appearance),
 #[cfg(not(feature="slint-about"))]
 (b"DESKTOP TOOLS",A::Tools),
 #[cfg(not(feature="slint-about"))]
 (b"RECENT COMMANDS",A::Recent),
];
const FILES:&[(&[u8],A)]=&[
 (b"FOCUS FILES",A::Focus(1)),(b"CENTER FILES",A::Place(1,P::Center)),
 (b"FILES TOP LEFT",A::Place(1,P::Top)),(b"FILES BOTTOM LEFT",A::Place(1,P::Bottom)),
 (b"TILE BOTH WINDOWS",A::Tile),
];
const TERMINAL:&[(&[u8],A)]=&[
 (b"FOCUS TERMINAL",A::Focus(2)),(b"MINIMIZE TERMINAL",A::Minimize),
 (b"CENTER TERMINAL",A::Place(2,P::Center)),(b"TERMINAL TOP RIGHT",A::Place(2,P::Top)),
 (b"TERMINAL BOTTOM RIGHT",A::Place(2,P::Bottom)),
];
const SETTINGS:&[(&[u8],A)]=&[
 (b"SETTINGS HOME",A::Settings),(b"ACCESSIBILITY",A::Access),
 (b"DISPLAY AND WINDOWS",A::Display),(b"GUIDED HELP",A::Help),
 #[cfg(not(feature="slint-about"))]
 (b"DESKTOP STATUS",A::Status),
];
pub(super) const TABS:[(&[u8],C);4]=[(b"APPS",C::Apps),(b"FILES",C::Files),(b"TERM",C::Terminal),(b"SET",C::Settings)];
impl Category {
 pub(super) fn items(self)->&'static [(&'static [u8],Action)] {
  match self { C::Apps=>APPS,C::Files=>FILES,C::Terminal=>TERMINAL,C::Settings=>SETTINGS }
 }
}
#[derive(Clone,Copy)]
pub(super) struct Menu { pub(super) category:Category, pub(super) focus:usize }
impl Menu {
 pub(super) fn new(category:Category)->Self{Self{category,focus:TABS.len()}}
 pub(super) fn next(self,back:bool,enabled:impl Fn(Action)->bool)->usize{
  let count=TABS.len()+self.category.items().len();
  let mut slot=self.focus;
  for _ in 0..count {
   slot=if back {(slot+count-1)%count} else {(slot+1)%count};
   if slot<TABS.len() || enabled(self.category.items()[slot-TABS.len()].1) {return slot;}
  }
  self.focus
 }
}
#[derive(Clone,Copy)]
pub(super) struct Rect { pub(super) x:i32,pub(super) y:i32,pub(super) w:i32,pub(super) h:i32 }
impl Rect {
 pub(super) fn hit(self,x:u16,y:u16)->bool{
  (self.x..self.x+self.w).contains(&i32::from(x)) && (self.y..self.y+self.h).contains(&i32::from(y))
 }
}
// Native quick rows are smaller than the general launcher. Keep every
// glyph inside its existing hit target, including a 12-letter pin preset.
#[cfg(not(feature="slint-about"))]
pub(super) fn row_label(row:&mut super::SceneRow<'_>,q:Rect,pad:i32,text:&[u8],large:bool,ink:u32){
 let top=q.y+if large{(q.h-21)/2}else{5};
 fitted_label(row,q.x+pad,top,q.w-2*pad,text,large,ink);
}
// Shared fit policy for native controls with different row heights and
// insets. Keep full-size normal glyphs if they fit, condense spacing only
// when necessary, and preserve full labels on the enlarged text path.
#[cfg(not(feature="slint-about"))]
pub(super) fn fitted_label(row:&mut super::SceneRow<'_>,left:i32,top:i32,usable:i32,text:&[u8],large:bool,ink:u32){
 let scale=if large&&text.len() as i32*18<=usable{3}else{2};
 let pitch=if text.len() as i32*scale*6<=usable{scale*6}else{scale*5+1};
 let vertical=if large{3}else{2};
 if !large&&pitch==12{row.text(left,top,text,ink);return;}
 if large&&pitch==scale*6{
  // Reuse the existing native accessibility renderer whenever the full
  // label fits; only the narrow condensed-pitch case needs special layout.
  super::desktop_accessibility_extra::label(row,left,top,usable,text,ink);
  return;
 }
 let dy=row.y-top;
 if !(0..7*vertical).contains(&dy){return;}
 for (i,&ch) in text.iter().enumerate(){
  let x=left+i as i32*pitch;
  if x+5*scale>left+usable{break;}
  let bits=super::font::glyph(ch)[(dy/vertical)as usize];
  for bit in 0..5{
   if bits&(1<<(4-bit))!=0{row.fill(x+bit*scale,row.y,scale,1,ink);}
  }
 }
}
#[cfg(not(feature="slint-about"))]
pub(super) fn focus_cue(row:&mut super::SceneRow<'_>,q:Rect,outline:bool,strong:bool,large:bool,lower:bool,cue:u32,dark:u32){
 if outline{
  row.fill(q.x,q.y,q.w,1,cue);row.fill(q.x,q.y+q.h-2,q.w,2,cue);
  row.fill(q.x,q.y+1,2,q.h-3,dark);row.fill(q.x+1,q.y+1,1,q.h-3,cue);
  row.fill(q.x+q.w-2,q.y+1,2,q.h-3,dark);row.fill(q.x+q.w-2,q.y+1,1,q.h-3,cue);
 }else if strong{
  // Bottom cue does not cover either 14px or enlarged 21px glyphs.
  let band=if large{2}else{4};
  row.fill(q.x,q.y+q.h-band,q.w,band,cue);
 }else if large||lower{row.fill(q.x,q.y+q.h-2,q.w,2,cue);}
 else{row.fill(q.x,q.y,q.w,3,cue);}
}
pub(super) fn panel(width:u16,height:u16)->Rect {
 Rect { x:i32::from(width)-326,y:i32::from(height)-247,w:306,h:202 }
}
pub(super) fn cell(p:Rect,i:usize)->Rect{
 if i<TABS.len(){Rect{x:p.x+9+73*i as i32,y:p.y+27,w:66,h:23}}
 else{Rect{x:p.x+9,y:p.y+56+27*(i-TABS.len()) as i32,w:p.w-18,h:24}}
}

#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn menu_rectangles_stay_inside_narrow_viewport_and_do_not_overlap() {
  let p=panel(640,480);
  assert!(p.x>=0 && p.y>=48 && p.y+p.h<480-42);
  for i in 0..9 {
   let a=cell(p,i);
   assert!(p.hit(a.x as u16,a.y as u16));
   assert!(p.hit((a.x+a.w-1) as u16,(a.y+a.h-1) as u16));
   for j in i+1..9 {let b=cell(p,j);assert!(a.x+a.w<=b.x||b.x+b.w<=a.x||a.y+a.h<=b.y||b.y+b.h<=a.y);}
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn native_quick_and_pin_labels_fit_complete_cells_with_live_focus(){
  use super::super::{font,SceneRow};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let p=panel(width,height);
   let mut cells=Vec::new();
   for category in [C::Apps,C::Files,C::Terminal,C::Settings]{
    for (slot,&(label,_)) in category.items().iter().enumerate(){cells.push((cell(p,slot+TABS.len()),6,label));}
   }
   for (slot,label) in [b"RESTORE POSITIONS".as_slice(),b"TILING UNAVAILABLE",b"RESTORE BEFORE MOVING",b"TERMINAL IS MINIMIZED",b"RESTORE TERMINAL"].into_iter().enumerate(){cells.push((cell(p,slot+4),6,label));}
   let mut pins=Pins::new();pins.show();
   for i in 0..pins.count(){cells.push((pin_cell(p,i,false),4,pins.label(i)));}
   pins.activate(2);
   for i in 0..pins.count(){cells.push((pin_cell(p,i,true),4,pins.label(i)));}
   pins.activate(4);pins.activate(0);pins.activate(9);
   for i in 0..pins.count(){cells.push((pins.rect(p,i),4,pins.label(i)));}
   for &pin in Pin::ALL{cells.push((pin_cell(p,0,false),4,pin.label()));}
   for (q,pad,label) in cells{
    let available=q.w-2*pad;
    for large in [false,true]{
     // Header Redo remains compact in actual render.
     let large=large&&q.w!=68;
     let scale=if large&&label.len() as i32*18<=available{3}else{2};
     let pitch=if label.len() as i32*6*scale<=available{6*scale}else{5*scale+1};
     let vertical=if large{3}else{2};
     let top=q.y+if large{(q.h-21)/2}else{5};
     assert!((label.len() as i32-1)*pitch+5*scale<=available,"clipped {label:?}");
     for y in q.y..q.y+q.h{
      let mut actual=vec![0u32;width as usize];
      let mut row=SceneRow{y,pixels:&mut actual};
      row_label(&mut row,q,pad,label,large,0xffffff);
      focus_cue(&mut row,q,true,true,large,false,0x69d8ff,0x10131c);
      for x in 0..i32::from(width){
       let dx=x-q.x-pad;let dy=y-top;
       let expected=dx>=0&&dy>=0&&dy<7*vertical&&((dx/pitch)as usize)<label.len()&&dx%pitch<scale*5&&
         font::glyph(label[(dx/pitch)as usize])[(dy/vertical)as usize]&(1<<(4-(dx%pitch)/scale))!=0;
       assert_eq!(actual[x as usize]==0xffffff,expected,"label {label:?}, x {x}, y {y}, large {large}");
       if x<q.x||x>=q.x+q.w{assert_eq!(actual[x as usize],0);}
      }
     }
    }
   }
  }
 }
 #[test]
 fn keyboard_skips_disabled_actions_and_wraps() {
  let mut m=Menu::new(C::Files);m.focus=7;
  assert_eq!(m.next(false,|a|!matches!(a,A::Tile)),0);
  m.focus=0;
  assert_eq!(m.next(true,|a|!matches!(a,A::Tile)),7);
 }
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum Pin { Empty, Files, Terminal, Search, Appearance, Help, Settings,
 #[cfg(not(feature="slint-about"))] Tools,
 #[cfg(not(feature="slint-about"))] Calculator,
 #[cfg(not(feature="slint-about"))] Converter,
 #[cfg(not(feature="slint-about"))] Capacity,
 #[cfg(not(feature="slint-about"))] Recent,
 #[cfg(not(feature="slint-about"))] Status,
 #[cfg(not(feature="slint-about"))] Favorites,
 #[cfg(not(feature="slint-about"))] FocusLayout,
 #[cfg(not(feature="slint-about"))] DecimalMode,
 #[cfg(not(feature="slint-about"))] WindowVisibility,
 #[cfg(not(feature="slint-about"))] UnitConversions,
}
impl Pin {
 // Preserve the existing forward order, appending native utilities.
 const ALL:&'static [Self]=&[Self::Empty,Self::Files,Self::Terminal,Self::Search,Self::Appearance,Self::Help,Self::Settings,
  #[cfg(not(feature="slint-about"))] Self::Tools,
  #[cfg(not(feature="slint-about"))] Self::Calculator,
  #[cfg(not(feature="slint-about"))] Self::Converter,
  #[cfg(not(feature="slint-about"))] Self::Capacity,
  #[cfg(not(feature="slint-about"))] Self::Recent,
  #[cfg(not(feature="slint-about"))] Self::Status,
  #[cfg(not(feature="slint-about"))] Self::Favorites,
  #[cfg(not(feature="slint-about"))] Self::FocusLayout,
  #[cfg(not(feature="slint-about"))] Self::DecimalMode,
  #[cfg(not(feature="slint-about"))] Self::WindowVisibility,
  #[cfg(not(feature="slint-about"))] Self::UnitConversions,
 ];
 pub(super) fn label(self)->&'static [u8]{
  match self{Self::Empty=>b"EMPTY",Self::Files=>b"FILES",Self::Terminal=>b"TERMINAL",Self::Search=>b"APP SEARCH",
   Self::Appearance=>b"APPEARANCE",Self::Help=>b"GUIDED HELP",Self::Settings=>b"SETTINGS",
   #[cfg(not(feature="slint-about"))] Self::Tools=>b"TOOLS",
   #[cfg(not(feature="slint-about"))] Self::Calculator=>b"CALCULATOR",
   #[cfg(not(feature="slint-about"))] Self::Converter=>b"CONVERTER",
   #[cfg(not(feature="slint-about"))] Self::Capacity=>b"DATA SIZE",
   #[cfg(not(feature="slint-about"))] Self::Recent=>b"RECENT",
   #[cfg(not(feature="slint-about"))] Self::Status=>b"STATUS",
   #[cfg(not(feature="slint-about"))] Self::Favorites=>b"FAVORITES",
   #[cfg(not(feature="slint-about"))] Self::FocusLayout=>b"FOCUS LAYOUT",
   #[cfg(not(feature="slint-about"))] Self::DecimalMode=>b"DECIMAL MODE",
   #[cfg(not(feature="slint-about"))] Self::WindowVisibility=>b"VISIBILITY",
   #[cfg(not(feature="slint-about"))] Self::UnitConversions=>b"UNIT TOOLS",
  }
 }
 pub(super) fn action(self)->Option<Action>{
  Some(match self{Self::Empty=>return None,Self::Files=>A::Focus(1),Self::Terminal=>A::Focus(2),
   Self::Search=>A::Search,Self::Appearance=>A::Appearance,Self::Help=>A::Help,Self::Settings=>A::Settings,
   #[cfg(not(feature="slint-about"))] Self::Tools=>A::Tools,
   #[cfg(not(feature="slint-about"))] Self::Calculator=>A::Calculator,
   #[cfg(not(feature="slint-about"))] Self::Converter=>A::Converter,
   #[cfg(not(feature="slint-about"))] Self::Capacity=>A::Capacity,
   #[cfg(not(feature="slint-about"))] Self::Recent=>A::Recent,
   #[cfg(not(feature="slint-about"))] Self::Status=>A::Status,
   #[cfg(not(feature="slint-about"))] Self::Favorites=>A::Favorites,
   #[cfg(not(feature="slint-about"))] Self::FocusLayout=>A::FocusLayout,
   #[cfg(not(feature="slint-about"))] Self::DecimalMode=>A::DecimalMode,
   #[cfg(not(feature="slint-about"))] Self::WindowVisibility=>A::WindowVisibility,
   #[cfg(not(feature="slint-about"))] Self::UnitConversions=>A::UnitConversions,
  })
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn for_command(target:super::CommandTarget)->Option<Self>{
  use super::CommandTarget as T;
  // Only routes with identical existing quick-action semantics. Notes
  // and other unsupported views cannot acquire a pin or new launch path.
  Some(match target{
   T::Files=>Self::Files,T::Terminal=>Self::Terminal,T::Settings=>Self::Settings,
   T::Appearance=>Self::Appearance,T::Shortcuts=>Self::Help,T::Status=>Self::Status,
   T::Calculator=>Self::Calculator,T::Converter=>Self::Converter,T::Capacity=>Self::Capacity,
   T::FocusLayout=>Self::FocusLayout,T::DecimalMode=>Self::DecimalMode,T::WindowVisibility=>Self::WindowVisibility,T::UnitConversions=>Self::UnitConversions,
   _=>return None,
  })
 }
 fn cycle(self,back:bool)->Self{
  let i=Self::ALL.iter().position(|&p|p==self).unwrap_or(0);
  Self::ALL[(i+if back{Self::ALL.len()-1}else{1})%Self::ALL.len()]
 }
}
pub(super) const PIN_ENTRY:usize=16;
pub(super) fn pin_entry(p:Rect)->Rect{Rect{x:p.x+235,y:p.y+2,w:64,h:23}}
#[derive(Clone,Copy)]
pub(super) struct Pins{
 pub(super) values:[Pin;2],undo:Option<[Pin;2]>,
 #[cfg(not(feature="slint-about"))] redo:Option<[Pin;2]>,
 #[cfg(not(feature="slint-about"))] draft:Pin,
 #[cfg(not(feature="slint-about"))] pub(super) pair_preview:Option<u8>,
 pub(super) open:bool,pub(super) focus:usize,pub(super) editor:Option<usize>
}
#[derive(Clone,Copy)]
pub(super) enum PinNav{Stay,Back,Launch(Action)}
impl Pins{
 pub(super) fn new()->Self{Self{values:[Pin::Files,Pin::Terminal],undo:None,
  #[cfg(not(feature="slint-about"))] redo:None,
  #[cfg(not(feature="slint-about"))] draft:Pin::Empty,
  #[cfg(not(feature="slint-about"))] pair_preview:None,
  open:false,focus:0,editor:None}}
 pub(super) fn close(&mut self){self.open=false;self.editor=None;self.focus=0;#[cfg(not(feature="slint-about"))]{self.pair_preview=None;}}
 pub(super) fn show(&mut self){self.open=true;self.focus=0;self.editor=None;
  #[cfg(not(feature="slint-about"))] {self.pair_preview=None;}
  #[cfg(not(feature="slint-about"))] {if !self.enabled(self.focus){self.focus=self.next(false);}}
 }
 fn change(&mut self,values:[Pin;2]){
  if self.values!=values{
   self.undo=Some(self.values);self.values=values;
   #[cfg(not(feature="slint-about"))] { self.redo=None; }
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn assign_route(&mut self,slot:usize,route:Pin){
  if slot<2&&route!=Pin::Empty{let mut v=self.values;v[slot]=route;self.change(v);}
 }
 pub(super) fn count(self)->usize{
  #[cfg(not(feature="slint-about"))]
  if self.pair_preview.is_some(){return 2;}
  if self.editor.is_some(){if cfg!(feature="slint-about"){4}else{5}}
  else{if cfg!(feature="slint-about"){8}else{10}}
 }
 pub(super) fn rect(self,p:Rect,i:usize)->Rect{
  #[cfg(not(feature="slint-about"))]
  if self.pair_preview.is_some(){return Rect{x:p.x+9+145*i as i32,y:p.y+139,w:139,h:27};}
  pin_cell(p,i,self.editor.is_some())
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn draft(self)->Pin{self.draft}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn cancel_draft(&mut self){
  if let Some(origin)=self.pair_preview.take(){self.focus=usize::from(origin);}
  if let Some(slot)=self.editor.take(){self.focus=slot+2;}
 }
 pub(super) fn enabled(self,i:usize)->bool{
  if i>=self.count(){return false;}
  #[cfg(not(feature="slint-about"))]
  if let Some(next)=self.proposed_pair(){return i==0||self.values!=next;}
  if self.editor.is_some(){return true;}
  match i{0|1=>self.values[i]!=Pin::Empty,6=>self.undo.is_some(),
   #[cfg(not(feature="slint-about"))] 8=>self.redo.is_some(),
   #[cfg(not(feature="slint-about"))] 9=>self.values[0]!=self.values[1],
   _=>true}
 }
 pub(super) fn label(self,i:usize)->&'static [u8]{
  #[cfg(not(feature="slint-about"))]
  if let Some(origin)=self.pair_preview{return [b"CANCEL".as_slice(),if origin==9{b"SWAP PINS"}else{b"APPLY PRESET"}].get(i).copied().unwrap_or(b"");}
  if self.editor.is_some(){
   #[cfg(feature="slint-about")]
   return [b"PREVIOUS".as_slice(),b"NEXT",b"UNPIN THIS SLOT",b"DONE"].get(i).copied().unwrap_or(b"");
   #[cfg(not(feature="slint-about"))]
   return [b"PREVIOUS".as_slice(),b"NEXT",b"UNPIN PREVIEW",b"APPLY PIN",b"CANCEL"].get(i).copied().unwrap_or(b"");
  }
  match i{0|1=>self.values[i].label(),2=>b"EDIT LEFT",3=>b"EDIT RIGHT",4=>b"WORK PRESET",
   5=>b"START PRESET",6=>b"UNDO CHANGE",7=>b"BACK QUICK",#[cfg(not(feature="slint-about"))] 8=>b"REDO",#[cfg(not(feature="slint-about"))] 9=>b"SWAP",_=>b""}
 }
 pub(super) fn next(self,back:bool)->usize{
  let n=self.count();let mut i=self.focus;
  for _ in 0..n{i=(i+if back{n-1}else{1})%n;if self.enabled(i){return i;}}
  self.focus
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn proposed_pair(self)->Option<[Pin;2]>{
  Some(match self.pair_preview?{4=>[Pin::Files,Pin::Terminal],5=>[Pin::Help,Pin::Settings],
   9=>[self.values[1],self.values[0]],_=>return None})
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn pair_heading(self)->Option<&'static [u8]>{
  Some(match self.pair_preview?{4=>b"WORK PRESET?",5=>b"START PRESET?",9=>b"SWAP PINS?",_=>return None})
 }
 pub(super) fn activate(&mut self,i:usize)->PinNav{
  if !self.enabled(i){return PinNav::Stay;}
  #[cfg(not(feature="slint-about"))]
  if let (Some(origin),Some(next))=(self.pair_preview,self.proposed_pair()){
   if i==1{self.change(next);}
   self.pair_preview=None;self.focus=usize::from(origin);return PinNav::Stay;
  }
  if let Some(slot)=self.editor{
   #[cfg(feature="slint-about")]
   {
    if i==3{self.editor=None;self.focus=slot+2;return PinNav::Stay;}
    let mut v=self.values;
    v[slot]=if i==2{Pin::Empty}else{v[slot].cycle(i==0)};
    self.change(v);
   }
   #[cfg(not(feature="slint-about"))]
   {
    if i==3||i==4{
     if i==3{let mut v=self.values;v[slot]=self.draft;self.change(v);}
     self.editor=None;self.focus=slot+2;
    }else{self.draft=if i==2{Pin::Empty}else{self.draft.cycle(i==0)};}
   }
   return PinNav::Stay;
  }
  match i{
   0|1=>{if let Some(a)=self.values[i].action(){return PinNav::Launch(a);}},
   2|3=>{self.editor=Some(i-2);self.focus=0;
    #[cfg(not(feature="slint-about"))] {self.draft=self.values[i-2];}
   },
   #[cfg(feature="slint-about")] 4=>self.change([Pin::Files,Pin::Terminal]),
   #[cfg(feature="slint-about")] 5=>self.change([Pin::Help,Pin::Settings]),
   #[cfg(not(feature="slint-about"))] 4|5=>{self.pair_preview=Some(i as u8);self.focus=0;return PinNav::Stay;},
   6=>if let Some(v)=self.undo.take(){
    #[cfg(not(feature="slint-about"))] {self.redo=Some(self.values);}
    self.values=v;
   },
   #[cfg(not(feature="slint-about"))] 8=>if let Some(v)=self.redo.take(){self.undo=Some(self.values);self.values=v;},
   #[cfg(not(feature="slint-about"))] 9=>{self.pair_preview=Some(9);self.focus=0;return PinNav::Stay;},
   7=>return PinNav::Back,
   _=>{},
  }
  #[cfg(not(feature="slint-about"))] {if !self.enabled(self.focus){self.focus=self.next(false);}}
  PinNav::Stay
 }
}
pub(super) fn pin_cell(p:Rect,i:usize,editor:bool)->Rect{
 if editor{return Rect{x:p.x+9,y:p.y+56+27*i as i32,w:p.w-18,h:24};}
 #[cfg(not(feature="slint-about"))]
 if i==8{return Rect{x:p.x+231,y:p.y+2,w:68,h:23};}
 #[cfg(not(feature="slint-about"))]
 if i==9{return Rect{x:p.x+155,y:p.y+2,w:68,h:23};}
 let col=i%2;let row=i/2;
 Rect{x:p.x+9+145*col as i32,y:p.y+48+34*row as i32,w:139,h:27}
}

#[cfg(test)]
mod pin_tests{
 use super::*;
 #[test]
 fn pin_settings_are_independent_and_live_only_for_session(){
  let mut p=Pins::new();p.show();p.activate(2);p.activate(2);p.activate(3);
  assert_eq!(p.values,[Pin::Empty,Pin::Terminal]);
  assert!(!p.enabled(0));assert!(matches!(p.activate(0),PinNav::Stay));
  p.close();p.show();assert_eq!(p.values[0],Pin::Empty);
  p.activate(6);assert_eq!(p.values,[Pin::Files,Pin::Terminal]);
  p.activate(5);#[cfg(not(feature="slint-about"))] p.activate(1);assert!(matches!(p.activate(0),PinNav::Launch(A::Help)));
  assert!(matches!(p.activate(1),PinNav::Launch(A::Settings)));
  p.activate(4);#[cfg(not(feature="slint-about"))] p.activate(1);assert!(matches!(p.activate(1),PinNav::Launch(A::Focus(2))));
  assert_eq!(Pins::new().values,[Pin::Files,Pin::Terminal]);
 }
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn pin_draft_cancel_close_and_undo_redo_are_atomic(){
  let mut p=Pins::new();p.show();p.activate(2);p.activate(1);p.activate(1);
  assert_eq!(p.draft(),Pin::Search);assert_eq!(p.values,[Pin::Files,Pin::Terminal]);
  p.activate(4);assert_eq!(p.values,[Pin::Files,Pin::Terminal]);assert!(!p.enabled(6));
  p.activate(2);p.activate(2);p.close();p.show();
  assert_eq!(p.values,[Pin::Files,Pin::Terminal]);assert!(!p.enabled(6));
  p.activate(2);p.activate(1);p.activate(1);p.activate(3);
  assert_eq!(p.values,[Pin::Search,Pin::Terminal]);assert!(p.enabled(6));
  p.activate(6);assert_eq!(p.values,[Pin::Files,Pin::Terminal]);assert!(p.enabled(8));
  p.activate(2);p.activate(3);assert!(p.enabled(8)); // No-op apply preserves redo.
  p.activate(8);assert_eq!(p.values,[Pin::Search,Pin::Terminal]);assert!(p.enabled(6));
  p.activate(6);p.activate(5);p.activate(1);assert!(!p.enabled(8));
  assert_eq!(p.values,[Pin::Help,Pin::Settings]);
  p.activate(6);assert_eq!(p.values,[Pin::Files,Pin::Terminal]);
 }
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn pin_focus_recovers_when_a_slot_or_one_shot_control_is_disabled(){
  let mut p=Pins::new();p.show();
  p.activate(2);p.activate(2);p.activate(3); // Left is empty.
  p.close();p.show();assert_eq!(p.focus,1);assert!(p.enabled(p.focus));
  p.focus=6;p.activate(6);assert_eq!(p.values,[Pin::Files,Pin::Terminal]);
  assert!(!p.enabled(6));assert_eq!(p.focus,7);
  p.focus=8;p.activate(8);assert_eq!(p.values,[Pin::Empty,Pin::Terminal]);
  assert!(!p.enabled(8));assert_eq!(p.focus,9);
  assert!(p.enabled(p.focus));
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn swap_preview_is_atomic_cancelable_and_one_undoable_edit(){
  let mut p=Pins::new();p.show();
  let initial=p.values;
  p.activate(9);assert!(p.pair_preview==Some(9));assert_eq!(p.focus,0);assert_eq!(p.values,initial);
  assert_eq!(p.count(),2);assert_eq!(p.label(0),b"CANCEL");assert_eq!(p.label(1),b"SWAP PINS");
  p.activate(0);assert!(p.pair_preview.is_none());assert_eq!(p.values,initial);assert!(!p.enabled(6));
  p.activate(9);p.cancel_draft();assert!(p.pair_preview.is_none());assert_eq!(p.focus,9);assert_eq!(p.values,initial);
  p.activate(9);p.close();p.show();assert_eq!(p.values,initial);
  p.activate(9);p.activate(1);assert_eq!(p.values,[initial[1],initial[0]]);assert!(p.pair_preview.is_none());
  assert_eq!(p.focus,9);assert!(p.enabled(6));assert!(!p.enabled(8));
  p.activate(6);assert_eq!(p.values,initial);assert!(p.enabled(8));
  p.activate(9);p.activate(0);assert!(p.enabled(8)); // cancel preserves redo
  p.activate(8);assert_eq!(p.values,[initial[1],initial[0]]);
  p.activate(2);p.activate(2);p.activate(3); // Empty can be swapped too.
  assert_eq!(p.values,[Pin::Empty,Pin::Files]);
  p.activate(9);p.activate(1);assert_eq!(p.values,[Pin::Files,Pin::Empty]);
  p.activate(6);assert_eq!(p.values,[Pin::Empty,Pin::Files]);
  p.values=[Pin::Files,Pin::Files];
  assert!(!p.enabled(9));assert!(matches!(p.activate(9),PinNav::Stay));assert!(p.pair_preview.is_none());
 }

 #[cfg(not(feature="slint-about"))]
 #[test]fn work_and_start_presets_preview_both_destinations_and_recover_as_one_edit(){
  let mut p=Pins::new();p.show();let original=p.values;
  p.activate(4);assert_eq!(p.proposed_pair(),Some(original));assert!(!p.enabled(1));
  p.activate(0);assert!(!p.enabled(6));assert_eq!(p.focus,4);
  p.activate(5);assert_eq!(p.proposed_pair(),Some([Pin::Help,Pin::Settings]));
  assert_eq!(p.values,original);assert_eq!(p.focus,0);
  assert_eq!(p.label(1),b"APPLY PRESET");p.cancel_draft();
  assert_eq!(p.values,original);assert_eq!(p.focus,5);
  p.activate(5);p.activate(1);assert_eq!(p.values,[Pin::Help,Pin::Settings]);assert!(p.enabled(6));
  p.activate(6);assert_eq!(p.values,original);assert!(p.enabled(8));
  p.activate(4);assert!(!p.enabled(1));p.activate(0);assert!(p.enabled(8));
  p.activate(8);assert_eq!(p.values,[Pin::Help,Pin::Settings]);
  p.activate(4);p.activate(1);assert_eq!(p.values,original);
  p.activate(6);assert_eq!(p.values,[Pin::Help,Pin::Settings]);
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn swap_view_uses_live_slots_and_keyboard_pointer_without_launching(){
  use super::super::{Manager,font,HIGH_CONTRAST,desktop_accessibility_extra::LARGE_LABELS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&w.to_le_bytes());wire[10..12].copy_from_slice(&h.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&100u16.to_le_bytes());wire[50..52].copy_from_slice(&100u16.to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;let p=panel(w,h);
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   click(&mut m,550,h-24);click(&mut m,(p.x+265)as u16,(p.y+13)as u16);assert!(m.dock_pins.open);
   let before=m.dock_pins.values;let front=m.front();
   click(&mut m,(p.x+185)as u16,(p.y+13)as u16);
   assert!(m.dock_pins.pair_preview==Some(9));assert_eq!(m.dock_pins.focus,0);
   m.control(b"M\x64\x00\x64\x00\x00").unwrap();
   for (large,vertical) in [(false,2),(true,3)]{
    if large{m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (x,top,label) in [(p.x+9,p.y+46,b"FILES".as_slice()),(p.x+154,p.y+46,b"TERMINAL"),(p.x+9,p.y+96,b"TERMINAL"),(p.x+154,p.y+96,b"FILES")]{
      let span=139;let scale=if large&&label.len()*18<=span{3}else{2};let pitch=if scale*6*label.len()<=span{6*scale}else{5*scale+1};
      for dy in 0..7*vertical{
       let mut row=vec![0;usize::from(w)];m.render_row((top+dy as i32)as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..span{let (i,bit)=(dx/pitch,dx%pitch);let on=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/vertical]&(1<<(4-bit/scale))!=0;
        assert_eq!(row[x as usize+dx]==ink,on,"{w} {large} {access} {label:?} {dx},{dy}");}
      }
     }
    }
   }
   m.control(b"K\n").unwrap();assert!(m.dock_pins.pair_preview.is_none());assert_eq!(m.dock_pins.values,before);
   m.control(b"K\n").unwrap();assert!(m.dock_pins.pair_preview==Some(9));
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();assert_eq!(m.dock_pins.values,[before[1],before[0]]);
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);
   click(&mut m,(p.x+65)as u16,(p.y+150)as u16);assert_eq!(m.dock_pins.values,before);
   click(&mut m,(p.x+260)as u16,(p.y+13)as u16);assert_eq!(m.dock_pins.values,[before[1],before[0]]);
   assert!(m.dock_pins.open);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);
  }
 }

 #[test]
 fn pin_controls_fit_narrow_desktop(){
  let q=panel(640,480);
  for editor in [true,false]{
   for i in 0..(if editor{if cfg!(feature="slint-about"){4}else{5}}else{if cfg!(feature="slint-about"){8}else{10}}){
    let r=pin_cell(q,i,editor);
    assert!(q.hit(r.x as u16,r.y as u16)&&q.hit((r.x+r.w-1) as u16,(r.y+r.h-1) as u16));
    let count=if editor{if cfg!(feature="slint-about"){4}else{5}}else{if cfg!(feature="slint-about"){8}else{10}};
    for j in i+1..count{
     let b=pin_cell(q,j,editor);
     assert!(r.x+r.w<=b.x||b.x+b.w<=r.x||r.y+r.h<=b.y||b.y+b.h<=r.y);
    }
   }
  }
 }
}
