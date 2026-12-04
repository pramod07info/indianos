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
 Menu, Guide, Topic(Topic), Confirm(Power), Armed(Power), Approved(Power),
}
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) enum Topic{End,Restart,Off,Input}
impl Topic{
 pub(super) fn heading(self)->&'static [u8]{match self{
  Self::End=>b"END SESSION GUIDE",Self::Restart=>b"RESTART GUIDE",
  Self::Off=>b"POWER OFF GUIDE",Self::Input=>b"INPUT SAFETY",
 }}
 pub(super) fn notes(self)->[&'static [u8];4]{match self{
  Self::End=>[b"ENDS THE CURRENT SESSION",b"APPS CLOSE",b"DISK SYNC IS REQUIRED",b"CANCEL KEEPS SESSION OPEN"],
  Self::Restart=>[b"RESTART REQUESTS A REBOOT",b"APPS CLOSE BEFORE REBOOT",b"DISK SYNC IS REQUIRED",b"REQUIRES FIRMWARE SUPPORT"],
  Self::Off=>[b"POWER OFF REQUESTS STOP",b"APPS CLOSE BEFORE STOP",b"DISK SYNC IS REQUIRED",b"REQUIRES FIRMWARE SUPPORT"],
  Self::Input=>[b"CANCEL IS THE DEFAULT",b"Y ARMS THE ACTION",b"P CONFIRMS ONLY WHEN ARMED",b"MOUSE NEVER SUBMITS POWER"],
 }}
}
#[derive(Clone,Copy)]
pub(super) enum Action{Select(Power),Back,Cancel,Arm,Disarm,Guide,Read(Topic),Return}
impl Page{
 pub(super) fn mode(self)->u8{
  match self{Self::Menu|Self::Guide|Self::Topic(_)=>5,Self::Confirm(p)=>6+p.index(),Self::Armed(p)=>9+p.index(),Self::Approved(p)=>12+p.index()}
 }
 pub(super) fn choices(self)->&'static [LauncherChoice]{
  match self{Self::Menu=>&MENU,Self::Guide=>&GUIDE,Self::Topic(_)=>&TOPIC,Self::Confirm(_)=>&CONFIRM,Self::Armed(_)=>&ARMED,Self::Approved(_)=>&ARMED}
 }
 pub(super) fn select(self,action:Action)->Self{
  match (self,action){
   (Self::Menu,Action::Select(p))=>Self::Confirm(p),
   (Self::Menu,Action::Guide)=>Self::Guide,
   (Self::Guide,Action::Read(topic))=>Self::Topic(topic),
   (Self::Topic(_),Action::Return)=>Self::Guide,
   (Self::Guide,Action::Return)=>Self::Menu,
   (Self::Confirm(p),Action::Arm)=>Self::Armed(p),
   (Self::Armed(p),Action::Disarm)=>Self::Confirm(p),
   (Self::Confirm(_)|Self::Armed(_),Action::Cancel)=>Self::Menu,
   (other,_)=>other,
  }
 }
 pub(super) fn advance(self,key:u8)->Self{
  match (self,key){
   (Self::Confirm(p),b'y')=>Self::Armed(p),
   (Self::Armed(p),b'p')=>Self::Approved(p),
   (Self::Confirm(_)|Self::Armed(_),8|127)=>Self::Menu,
   (Self::Topic(_),8|127)=>Self::Guide,
   (Self::Guide,8|127)=>Self::Menu,
   (other,_)=>other,
  }
 }
 pub(super) fn selected_power(self)->Option<Power>{
  match self{
   Self::Menu|Self::Guide|Self::Topic(_)=>None,
   Self::Confirm(p)|Self::Armed(p)|Self::Approved(p)=>Some(p),
  }
 }
}
use self::{Action::*,Power::*};
const fn item(y:i32,a:Action,label:&'static [u8])->LauncherChoice{
 ((32,y,316,30),LauncherAction::Session(a),label,b"")
}
const MENU:[LauncherChoice;5]=[
 ((32,202,164,30),LauncherAction::Session(Back),b"BACK TO APPS",b""),
 item(166,Select(End),b"END SESSION"),
 item(130,Select(Restart),b"RESTART"),
 item(94,Select(Off),b"POWER OFF"),
 ((200,202,148,30),LauncherAction::Session(Action::Guide),b"POWER GUIDE",b""),
];
const GUIDE:[LauncherChoice;5]=[
 item(222,Return,b"BACK TO SESSION"),
 item(188,Read(Topic::End),b"ABOUT END SESSION"),
 item(154,Read(Topic::Restart),b"ABOUT RESTART"),
 item(120,Read(Topic::Off),b"ABOUT POWER OFF"),
 item(86,Read(Topic::Input),b"INPUT SAFETY"),
];
const TOPIC:[LauncherChoice;1]=[item(144,Return,b"BACK TO GUIDE")];
const CONFIRM:[LauncherChoice;2]=[item(164,Cancel,b"CANCEL"),item(128,Arm,b"ARM ACTION")];
const ARMED:[LauncherChoice;2]=[item(164,Cancel,b"CANCEL"),item(128,Disarm,b"DISARM")];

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
 fn guide_never_arms_and_disarm_requires_a_fresh_approval(){
  let guide=Page::Menu.select(Action::Guide);
  for t in [Topic::End,Topic::Restart,Topic::Off,Topic::Input]{
   let view=guide.select(Read(t));
   assert_eq!(view.mode(),5);
   assert_eq!(view.advance(b'y').advance(b'p'),view);
   assert_eq!(view.select(Return),guide);
   assert_eq!(view.advance(127),guide);
  }
  assert_eq!(guide.select(Return),Page::Menu);
  assert_eq!(guide.advance(8),Page::Menu);
  let confirm=Page::Menu.select(Select(Off));
  let disarmed=confirm.advance(b'y').select(Disarm);
  assert_eq!(disarmed,confirm);
  assert_eq!(disarmed.advance(b'p'),confirm);
  assert_eq!(disarmed.advance(b'y').advance(b'p'),Page::Approved(Off));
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
