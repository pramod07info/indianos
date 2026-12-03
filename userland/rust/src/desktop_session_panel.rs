//! Native session menu. It stages consent; only PID1 owns power and disk sync.
use super::{LauncherAction,LauncherChoice};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum Power { End, Restart, Off }
impl Power{
 fn index(self)->u8{match self{Self::End=>0,Self::Restart=>1,Self::Off=>2}}
 pub(super) fn label(self)->&'static [u8]{
  match self{Self::End=>b"END SESSION",Self::Restart=>b"RESTART",Self::Off=>b"POWER OFF"}
 }
}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) enum Page{
 Menu, Confirm(Power), Armed(Power), Approved(Power),
}
#[derive(Clone,Copy)]
pub(super) enum Action{Select(Power),Back,Cancel,Arm}
impl Page{
 pub(super) fn mode(self)->u8{
  match self{Self::Menu=>5,Self::Confirm(p)=>6+p.index(),Self::Armed(p)=>9+p.index(),Self::Approved(p)=>12+p.index()}
 }
 pub(super) fn choices(self)->&'static [LauncherChoice]{
  match self{Self::Menu=>&MENU,Self::Confirm(_)=>&CONFIRM,Self::Armed(_)=>&ARMED,Self::Approved(_)=>&ARMED}
 }
 pub(super) fn select(self,action:Action)->Self{
  match (self,action){
   (Self::Menu,Action::Select(p))=>Self::Confirm(p),
   (Self::Confirm(p),Action::Arm)=>Self::Armed(p),
   (Self::Confirm(_)|Self::Armed(_),Action::Cancel)=>Self::Menu,
   (other,_)=>other,
  }
 }
 pub(super) fn advance(self,key:u8)->Self{
  match (self,key){
   (Self::Confirm(p),b'y')=>Self::Armed(p),
   (Self::Armed(p),b'p')=>Self::Approved(p),
   (Self::Confirm(_)|Self::Armed(_),8|127)=>Self::Menu,
   (other,_)=>other,
  }
 }
 pub(super) fn selected_power(self)->Option<Power>{
  match self{
   Self::Menu=>None,
   Self::Confirm(p)|Self::Armed(p)|Self::Approved(p)=>Some(p),
  }
 }
}
use self::{Action::*,Power::*};
const fn item(y:i32,a:Action,label:&'static [u8])->LauncherChoice{
 ((32,y,316,30),LauncherAction::Session(a),label,b"")
}
const MENU:[LauncherChoice;4]=[
 item(202,Back,b"BACK TO APPS"),
 item(166,Select(End),b"END SESSION"),
 item(130,Select(Restart),b"RESTART"),
 item(94,Select(Off),b"POWER OFF"),
];
const CONFIRM:[LauncherChoice;2]=[item(164,Cancel,b"CANCEL"),item(128,Arm,b"ARM ACTION")];
const ARMED:[LauncherChoice;1]=[item(164,Cancel,b"CANCEL")];

#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn each_action_requires_two_distinct_keys_after_selection(){
  for (p,mode) in [(End,6),(Restart,7),(Off,8)]{
   let prompt=Page::Menu.select(Select(p));
   assert_eq!(prompt.mode(),mode);
   assert_eq!(prompt.advance(b'p'),prompt);
   assert_eq!(prompt.advance(b'\n'),prompt);
   let armed=prompt.advance(b'y');
   assert_eq!(armed.mode(),mode+3);
   assert_eq!(armed.advance(b'y'),armed);
   assert_eq!(armed.advance(b'p').mode(),mode+6);
   assert_eq!(armed.select(Cancel),Page::Menu);
   assert_eq!(armed.advance(8),Page::Menu);
  }
 }
 #[test]
 fn pointer_arming_cannot_submit_power(){
  let prompt=Page::Menu.select(Select(Restart));
  let armed=prompt.select(Arm);
  assert_eq!(armed.select(Arm),armed);
  assert_eq!(Page::Menu.advance(b'p'),Page::Menu);
  assert_eq!(armed.advance(b'q'),armed);
 }
}
