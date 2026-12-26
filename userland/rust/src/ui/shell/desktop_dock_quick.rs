//! Model for the Home Canvas dock's session-only Quick Actions menu.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum Category { Apps, Files, Terminal, Settings }
#[derive(Clone,Copy)]
pub(super) enum Position { Center, Top, Bottom }
#[derive(Clone,Copy)]
pub(super) enum Action {
 Apps, Search, Appearance, Focus(u8), Place(u8,Position), Tile, Minimize, Settings, Access, Display, Help,
}
use self::{Action as A, Category as C, Position as P};
const APPS:&[(&[u8],A)]=&[
 (b"OPEN APPS",A::Apps),(b"FIND AN APP",A::Search),(b"OPEN APPEARANCE",A::Appearance),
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
 #[test]
 fn keyboard_skips_disabled_actions_and_wraps() {
  let mut m=Menu::new(C::Files);m.focus=7;
  assert_eq!(m.next(false,|a|!matches!(a,A::Tile)),0);
  m.focus=0;
  assert_eq!(m.next(true,|a|!matches!(a,A::Tile)),7);
 }
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum Pin { Empty, Files, Terminal, Search, Appearance, Help, Settings }
impl Pin {
 const ALL:[Self;7]=[Self::Empty,Self::Files,Self::Terminal,Self::Search,Self::Appearance,Self::Help,Self::Settings];
 pub(super) fn label(self)->&'static [u8]{
  match self{Self::Empty=>b"EMPTY",Self::Files=>b"FILES",Self::Terminal=>b"TERMINAL",Self::Search=>b"APP SEARCH",
   Self::Appearance=>b"APPEARANCE",Self::Help=>b"GUIDED HELP",Self::Settings=>b"SETTINGS"}
 }
 pub(super) fn action(self)->Option<Action>{
  Some(match self{Self::Empty=>return None,Self::Files=>A::Focus(1),Self::Terminal=>A::Focus(2),
   Self::Search=>A::Search,Self::Appearance=>A::Appearance,Self::Help=>A::Help,Self::Settings=>A::Settings})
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
 pub(super) open:bool,pub(super) focus:usize,pub(super) editor:Option<usize>
}
#[derive(Clone,Copy)]
pub(super) enum PinNav{Stay,Back,Launch(Action)}
impl Pins{
 pub(super) fn new()->Self{Self{values:[Pin::Files,Pin::Terminal],undo:None,
  #[cfg(not(feature="slint-about"))] redo:None,
  #[cfg(not(feature="slint-about"))] draft:Pin::Empty,
  open:false,focus:0,editor:None}}
 pub(super) fn close(&mut self){self.open=false;self.editor=None;self.focus=0;}
 pub(super) fn show(&mut self){self.open=true;self.focus=0;self.editor=None;}
 fn change(&mut self,values:[Pin;2]){
  if self.values!=values{
   self.undo=Some(self.values);self.values=values;
   #[cfg(not(feature="slint-about"))] { self.redo=None; }
  }
 }
 pub(super) fn count(self)->usize{
  if self.editor.is_some(){if cfg!(feature="slint-about"){4}else{5}}
  else{if cfg!(feature="slint-about"){8}else{9}}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn draft(self)->Pin{self.draft}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn cancel_draft(&mut self){
  if let Some(slot)=self.editor.take(){self.focus=slot+2;}
 }
 pub(super) fn enabled(self,i:usize)->bool{
  if i>=self.count(){return false;}
  if self.editor.is_some(){return true;}
  match i{0|1=>self.values[i]!=Pin::Empty,6=>self.undo.is_some(),
   #[cfg(not(feature="slint-about"))] 8=>self.redo.is_some(),
   _=>true}
 }
 pub(super) fn label(self,i:usize)->&'static [u8]{
  if self.editor.is_some(){
   #[cfg(feature="slint-about")]
   return [b"PREVIOUS".as_slice(),b"NEXT",b"UNPIN THIS SLOT",b"DONE"].get(i).copied().unwrap_or(b"");
   #[cfg(not(feature="slint-about"))]
   return [b"PREVIOUS".as_slice(),b"NEXT",b"UNPIN PREVIEW",b"APPLY PIN",b"CANCEL"].get(i).copied().unwrap_or(b"");
  }
  match i{0|1=>self.values[i].label(),2=>b"EDIT LEFT",3=>b"EDIT RIGHT",4=>b"WORK PRESET",
   5=>b"START PRESET",6=>b"UNDO CHANGE",7=>b"BACK QUICK",#[cfg(not(feature="slint-about"))] 8=>b"REDO",_=>b""}
 }
 pub(super) fn next(self,back:bool)->usize{
  let n=self.count();let mut i=self.focus;
  for _ in 0..n{i=(i+if back{n-1}else{1})%n;if self.enabled(i){return i;}}
  self.focus
 }
 pub(super) fn activate(&mut self,i:usize)->PinNav{
  if !self.enabled(i){return PinNav::Stay;}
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
   4=>self.change([Pin::Files,Pin::Terminal]),
   5=>self.change([Pin::Help,Pin::Settings]),
   6=>if let Some(v)=self.undo.take(){
    #[cfg(not(feature="slint-about"))] {self.redo=Some(self.values);}
    self.values=v;
   },
   #[cfg(not(feature="slint-about"))] 8=>if let Some(v)=self.redo.take(){self.undo=Some(self.values);self.values=v;},
   7=>return PinNav::Back,
   _=>{},
  }
  PinNav::Stay
 }
}
pub(super) fn pin_cell(p:Rect,i:usize,editor:bool)->Rect{
 if editor{return Rect{x:p.x+9,y:p.y+56+27*i as i32,w:p.w-18,h:24};}
 #[cfg(not(feature="slint-about"))]
 if i==8{return Rect{x:p.x+231,y:p.y+2,w:68,h:23};}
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
  p.activate(5);assert!(matches!(p.activate(0),PinNav::Launch(A::Help)));
  assert!(matches!(p.activate(1),PinNav::Launch(A::Settings)));
  p.activate(4);assert!(matches!(p.activate(1),PinNav::Launch(A::Focus(2))));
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
  p.activate(6);p.activate(5);assert!(!p.enabled(8));
  assert_eq!(p.values,[Pin::Help,Pin::Settings]);
  p.activate(6);assert_eq!(p.values,[Pin::Files,Pin::Terminal]);
 }
 #[test]
 fn pin_controls_fit_narrow_desktop(){
  let q=panel(640,480);
  for editor in [true,false]{
   for i in 0..(if editor{if cfg!(feature="slint-about"){4}else{5}}else{if cfg!(feature="slint-about"){8}else{9}}){
    let r=pin_cell(q,i,editor);
    assert!(q.hit(r.x as u16,r.y as u16)&&q.hit((r.x+r.w-1) as u16,(r.y+r.h-1) as u16));
    let count=if editor{if cfg!(feature="slint-about"){4}else{5}}else{if cfg!(feature="slint-about"){8}else{9}};
    for j in i+1..count{
     let b=pin_cell(q,j,editor);
     assert!(r.x+r.w<=b.x||b.x+b.w<=r.x||r.y+r.h<=b.y||b.y+b.h<=r.y);
    }
   }
  }
 }
}
