//! Native Settings help pages. This module owns no window, device, or filesystem state.
use super::{LauncherAction,LauncherChoice,SettingsPage};

pub(super) const TAB:u8=1;
pub(super) const UP:u8=2;
pub(super) const DOWN:u8=4;
pub(super) const ENTER:u8=8;
pub(super) const CLICK:u8=16;
pub(super) const MOVE:u8=32;
pub(super) const COMPLETE:u8=TAB|UP|DOWN|ENTER|CLICK|MOVE;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Page{Start,Practice(u8),Status,Access}

#[derive(Clone,Copy)]
pub(super) enum Action{Open(Page),Home,Apps,Search,Target,Restart}

use self::Action::{Open,Home,Apps,Search,Target,Restart};
use self::LauncherAction::{Help,Focus,Settings,SettingsBack};

const fn row(bottom:i32,action:LauncherAction,label:&'static [u8])->LauncherChoice{
 ((32,bottom,316,28),action,label,b"")
}
pub(super) const TOPICS:[LauncherChoice;5]=[
 row(230,Help(Open(Page::Start)),b"GETTING STARTED"),
 row(196,Help(Open(Page::Practice(0))),b"KEY AND POINTER PRACTICE"),
 row(162,Help(Open(Page::Status)),b"DESKTOP STATUS"),
 row(128,Help(Open(Page::Access)),b"ACCESSIBILITY STATUS"),
 row(94,SettingsBack,b"BACK TO SETTINGS"),
];
const START:[LauncherChoice;5]=[
 row(230,Help(Apps),b"OPEN APPS"),
 row(196,Help(Search),b"FIND AN APP"),
 row(162,Focus(1),b"SHOW FILES"),
 row(128,Focus(2),b"SHOW OR RESTORE TERMINAL"),
 row(94,Help(Home),b"BACK TO SHORTCUTS"),
];
const PRACTICE:[LauncherChoice;3]=[
 row(153,Help(Target),b"TRY ENTER OR CLICK HERE"),
 row(120,Help(Restart),b"RESET PRACTICE"),
 row(87,Help(Home),b"BACK TO SHORTCUTS"),
];
const STATUS:[LauncherChoice;2]=[
 row(121,Settings(SettingsPage::Display),b"OPEN DISPLAY SETTINGS"),
 row(87,Help(Home),b"BACK TO SHORTCUTS"),
];
const ACCESS:[LauncherChoice;2]=[
 row(121,Settings(SettingsPage::Accessibility),b"OPEN ACCESSIBILITY"),
 row(87,Help(Home),b"BACK TO SHORTCUTS"),
];
pub(super) fn choices(page:Page)->&'static [LauncherChoice]{match page{
 Page::Start=>&START,Page::Practice(_)=>&PRACTICE,Page::Status=>&STATUS,Page::Access=>&ACCESS,
}}
pub(super) fn heading(page:Page)->&'static [u8]{match page{
 Page::Start=>b"GETTING STARTED",Page::Practice(_)=>b"INPUT PRACTICE",
 Page::Status=>b"DESKTOP STATUS",Page::Access=>b"ACCESSIBILITY STATUS",
}}
pub(super) fn topic_index(page:Page)->usize{match page{
 Page::Start=>0,Page::Practice(_)=>1,Page::Status=>2,Page::Access=>3,
}}
pub(super) fn keyboard_bit(key:u8)->u8{match key{
 b'\t'=>TAB,0x10=>UP,0x0e=>DOWN,_=>0,
}}
pub(super) fn practice_line(pass:u8,offset:usize)->&'static [u8]{match offset{
 0=>if pass&COMPLETE==COMPLETE{b"PRACTICE COMPLETE"}else{b"TRY KEYS AND TARGET BELOW"},
 1=>if pass&TAB!=0{b"TAB OK"}else{b"TAB WAITING"},
 2=>if pass&UP!=0{b"UP OK"}else{b"UP WAITING"},
 3=>if pass&DOWN!=0{b"DOWN OK"}else{b"DOWN WAITING"},
 4=>if pass&ENTER!=0{b"ENTER OK"}else{b"ENTER WAITING"},
 5=>if pass&CLICK!=0{b"CLICK OK"}else{b"CLICK WAITING"},
 _=>if pass&MOVE!=0{b"MOVE OK"}else{b"MOVE WAITING"},
}}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn progress_requires_every_distinct_input(){
  assert_eq!(practice_line(COMPLETE^CLICK,0),b"TRY KEYS AND TARGET BELOW");
  assert_eq!(practice_line(COMPLETE,0),b"PRACTICE COMPLETE");
  assert_eq!(practice_line(COMPLETE^MOVE,6),b"MOVE WAITING");
  for (key,flag) in [(b'\t',TAB),(0x10,UP),(0x0e,DOWN),(b'\n',0),(b'q',0)]{
   assert_eq!(keyboard_bit(key),flag);
  }
 }
 fn manager()->super::super::Manager{
  let mut b=[0u8;64];b[..4].copy_from_slice(b"IWM1");b[4..8].copy_from_slice(&1u32.to_le_bytes());
  b[8..10].copy_from_slice(&800u16.to_le_bytes());b[10..12].copy_from_slice(&600u16.to_le_bytes());b[12]=1;
  for (at,x,y) in [(16,45u16,75u16),(32,360,260)]{
   for (offset,value) in [(0,x),(2,y),(4,320),(6,240)]{
    b[at+offset..at+offset+2].copy_from_slice(&value.to_le_bytes());
   }
   b[at+8]=1;
  }
  super::super::Manager::new(&b).unwrap()
 }
 fn click(m:&mut super::super::Manager,x:u16,y:u16){
  let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();
  assert!(m.control(&[b'M',xl,xh,yl,yh,1]).is_some());
  assert!(m.control(&[b'M',xl,xh,yl,yh,0]).is_some());
 }
 fn shortcuts(m:&mut super::super::Manager){
  click(m,460,575);
  click(m,100,435);
  assert!(m.settings==Some(SettingsPage::Shortcuts));
 }
 #[test]fn practice_tracks_real_events_and_preserves_foreground(){
  let mut m=manager();
  shortcuts(&mut m);
  click(&mut m,100,414);
  assert!(m.settings==Some(SettingsPage::Guide(Page::Practice(0))));
  for key in [b'\t',0x10,0x0e,b'\n']{m.control(&[b'K',key]).unwrap();}
  assert!(m.settings==Some(SettingsPage::Guide(Page::Practice(TAB|UP|DOWN|ENTER))));
  click(&mut m,100,459);
  assert!(m.settings==Some(SettingsPage::Guide(Page::Practice(COMPLETE))));
  assert_eq!(m.front(),1);
  click(&mut m,100,491);
  assert!(m.settings==Some(SettingsPage::Guide(Page::Practice(0))));
  click(&mut m,100,526);
  assert!((m.settings,m.launcher_focus)==(Some(SettingsPage::Shortcuts),Some(1)));
  assert!(m.control(b"K\n").is_some());
  assert!(m.settings==Some(SettingsPage::Guide(Page::Practice(0))));
 }
 #[test]fn help_actions_use_the_real_app_search_and_settings_routes(){
  let mut m=manager();
  shortcuts(&mut m);
  click(&mut m,100,380);
  assert!(m.settings==Some(SettingsPage::Guide(Page::Start)));
  click(&mut m,100,414);
  assert_eq!((m.front(),m.launcher_mode()),(1,2));
  m.control(b"Ka").unwrap();
  shortcuts(&mut m);
  click(&mut m,100,448);
  assert!(m.settings==Some(SettingsPage::Guide(Page::Status)));
  click(&mut m,100,492);
  assert!(m.settings==Some(SettingsPage::Display));
 }
 #[test]fn geometry_stays_inside_the_existing_small_settings_panel(){
  for entries in [&TOPICS[..],&START[..],&PRACTICE[..],&STATUS[..],&ACCESS[..]]{
   for ((x,bottom,width,height),_,label,_) in entries{
    assert!(*x>=20&&x+width<=360&&*bottom<=251&&bottom-height>=42);
    assert!(label.len()*12<=(*width-20) as usize);
   }
  }
 }
}

pub(super) fn draw(scene:&mut super::SceneRow<'_>,h:i32,manager:&super::Manager,page:Page,ink:u32){
 match page{
  Page::Start=>scene.text(42,h-248,b"A APPS  G SET  S SEARCH",ink),
  Page::Practice(pass)=>{
   scene.text(42,h-245,practice_line(pass,0),ink);
   for i in 0..6{
    scene.text(if i%2==0{42}else{202},h-225+20*(i/2) as i32,practice_line(pass,i+1),ink);
   }
  },
  Page::Status=>{
   let frame=&manager.frame;
   let (size,n)=super::resolution_label(frame.width,frame.height);
   let (pointer,pn)=super::resolution_label(frame.pointer_x,frame.pointer_y);
   scene.text(42,h-245,b"DISPLAY",ink);
   scene.text(158,h-245,&size[..n],ink);
   scene.text(42,h-225,b"POINTER",ink);
   scene.text(158,h-225,&pointer[..pn],ink);
   scene.text(42,h-205,if frame.front==1{b"FILES ACTIVE"}else{b"TERMINAL ACTIVE"},ink);
   scene.text(42,h-185,if frame.windows[1].minimized{b"TERMINAL HIDDEN"}else{b"TERMINAL VISIBLE"},ink);
   let layout:&[u8]=if manager.floating.is_some(){b"WINDOWS TILED"}
    else if super::tile_layout(frame).is_some(){b"WINDOWS FLOATING"}
    else{b"NO TILE AT THIS SIZE"};
   scene.text(42,h-165,layout,ink);
  },
  Page::Access=>{
   for (offset,flag,on,off) in [
    (245,super::WIDE_POINTER,b"LARGE POINTER ON".as_slice(),b"LARGE POINTER OFF".as_slice()),
    (225,super::MONO_POINTER,b"MONO POINTER ON",b"MONO POINTER OFF"),
    (205,super::HIGH_CONTRAST,b"HIGH CONTRAST ON",b"HIGH CONTRAST OFF"),
    (185,super::STRONG_FOCUS,b"STRONG FOCUS ON",b"STRONG FOCUS OFF"),
    (165,super::FLAT_WALLPAPER,b"FLAT WALLPAPER ON",b"FLAT WALLPAPER OFF"),
   ]{
    scene.text(42,h-offset,if manager.access&flag!=0{on}else{off},ink);
   }
  },
 }
}
