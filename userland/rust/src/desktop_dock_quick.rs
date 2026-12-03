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
 (b"DISPLAY AND WINDOWS",A::Display),(b"KEYBOARD SHORTCUTS",A::Help),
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
