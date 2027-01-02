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
pub(super) enum Page{Start,Practice(u8),Status,Access,Course,
 #[cfg(not(feature="slint-about"))] CourseIndex(u8),
 #[cfg(not(feature="slint-about"))] CourseReset,
 #[cfg(not(feature="slint-about"))] KeyGuide(bool),
 #[cfg(not(feature="slint-about"))] AccessDetail,
 #[cfg(not(feature="slint-about"))] HindiPilot,
}

#[derive(Clone,Copy)]
pub(super) enum Action{Open(Page),Home,Apps,Search,Target,Restart,Course,CourseBack,Previous,Next,Read,SkipUnread,Reset,Expand,Demo,
 #[cfg(not(feature="slint-about"))] IndexOpen,
 #[cfg(not(feature="slint-about"))] AppsTourBack,
 #[cfg(not(feature="slint-about"))] IndexPage(u8,bool),
 #[cfg(not(feature="slint-about"))] IndexBack,
 #[cfg(not(feature="slint-about"))] Lesson(u8),
 #[cfg(not(feature="slint-about"))] ConfirmReset,
 #[cfg(not(feature="slint-about"))] CancelReset,
 #[cfg(not(feature="slint-about"))] UndoReset,
 #[cfg(not(feature="slint-about"))] KeyGuideBack,
 #[cfg(not(feature="slint-about"))] InspectStatus,
 #[cfg(not(feature="slint-about"))] AccessDetailBack,
 #[cfg(not(feature="slint-about"))] HindiPilotBack,
 #[cfg(not(feature="slint-about"))] HindiAppsToggle,
 #[cfg(not(feature="slint-about"))] HindiTitlesToggle,
}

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
const START:[LauncherChoice;6]=[
 row(230,Help(Apps),b"OPEN APPS"),
 row(196,Help(Search),b"FIND AN APP"),
 row(162,Focus(1),b"SHOW FILES"),
 row(128,Focus(2),b"SHOW OR RESTORE TERMINAL"),
 ((32,94,128,28),Help(Home),b"BACK",b""),
 ((164,94,184,28),Help(Action::Course),b"DESKTOP TOUR",b""),
];
// Extend Getting Started without changing existing action indexes or the
// original left-hand Open Apps hit target. Reference pages are informational.
#[cfg(not(feature="slint-about"))]
const START_NATIVE:[LauncherChoice;8]=[
 ((32,230,154,28),Help(Apps),b"OPEN APPS",b""),
 START[1],START[2],START[3],START[4],START[5],
 ((194,230,154,28),Help(Open(Page::KeyGuide(false))),b"KEY GUIDE",b""),
 ((32,64,316,24),Help(Open(Page::HindiPilot)),b"HINDI LABEL PILOT",b""),
];
#[cfg(not(feature="slint-about"))]
pub(super) const KEY_GUIDE_SLOT:usize=6;
#[cfg(not(feature="slint-about"))]
pub(super) const HINDI_PILOT_SLOT:usize=7;
#[cfg(not(feature="slint-about"))]
const HINDI_PILOT:[LauncherChoice;5]=[
 ((32,164,316,36),Focus(1),b"FILES",b""),
 ((32,124,316,36),Settings(SettingsPage::Home),b"SETTINGS",b""),
 ((32,87,153,28),Help(Action::HindiPilotBack),b"BACK",b""),
 ((195,87,153,28),Help(Action::HindiAppsToggle),b"APPS: OFF",b""),
 ((32,193,316,27),Help(Action::HindiTitlesToggle),b"WINDOW TITLES: OFF",b""),
];
// फ़ाइलें: bounded, pre-shaped 1-bit rows derived from Noto Sans
// Devanagari Regular (SIL OFL 1.1). These are not reusable font
// metrics or a general Hindi input/shaping implementation.
// Reproduction and attribution: docs/DESKTOP.md.
#[cfg(not(feature="slint-about"))]
const HINDI_FILES_14:[u64;15]=[
 0x6e000000,0x58000000,0x10000000,0x30000000,0x7fffffff,0x100c3062,0x100fb062,0x1fc0b1e2,
 0x1640b262,0x124fb266,0x1048327c,0x10883360,0x1107b066,0xe0000,0,
];
#[cfg(not(feature="slint-about"))]
const HINDI_FILES_21:[u64;22]=[
 0x31e000000000,0x33c000000000,0x60000000000,0x40000000000,0xc0000000000,0xc0000000000,
 0x7fffffffffff,0x3fffffdfffff,0x1800300c0304,0x1c00300c0304,0x1f7c3f0c0304,
 0x1fee018c3f04,0x19c6018c770c,0x18c63f0c630c,0x1806760c63dc,0x180c600c63f8,
 0x181c600c6300,0x1838738c230c,0x18303f8c030c,0x3c00000c,0x70000000,0,
];
#[cfg(not(feature="slint-about"))]
const HINDI_SETTINGS_14:[u64;15]=[
 0,0x67838,0xcc60,0x18440,0x304c0,0x3ffffffff,0x88420c88,0x88420c88,0x8e438c8e,0xfe60ccfe,0x86604c86,0x84004c84,0x9800cc98,0x90078c90,0,
];
#[cfg(not(feature="slint-about"))]
const HINDI_SETTINGS_21:[u64;20]=[
 0x83e0000,0xcff03e0,0x9c18340,0x3818600,0x3018400,0x6018c00,0x7ffffffffffff,0x3fffffff7ffff,0xc3060c030c30,0xc3060c030c30,0xc3060f830c30,0xc3e701c30c3e,0xe7e780630e7e,0xfee780630fee,0xc0c300630c0c,0xc18200630c18,0xc30000e30c30,0xc6003fc30c60,0xcc001f830cc0,0,
];
#[cfg(not(feature="slint-about"))]
const HINDI_TERMINAL_14:[u64;14]=[
 0x73e00,0x1e300,0x18100,0x10100,0x1fffffffff,0x403022310,0x403022310,
 0x7f302231c,0x593f3f306,0x493323302,0x413022302,0x423020306,0x44302033c,0,
];
#[cfg(not(feature="slint-about"))]
const HINDI_TERMINAL_21:[u64;20]=[
 0x1e0fc000,0x1f7fe000,0x3e07000,0x3c03000,0x3003000,0x6003000,0x7fffffffffffff,
 0x3fffffffffffff,0x180060060860c0,0x1c0060060860c0,0x1f7c60060860f8,0x1fee600608601c,
 0x19c67fc61c6006,0x18c663c7fe6006,0x180661861e6006,0x180c60060c6006,
 0x181c600600600e,0x183860060063fc,0x183060060061f8,0,
];
#[cfg(not(feature="slint-about"))]
const HINDI_NOTES_14:[u64;18]=[
 0x1c0,0x300,0x200,0x200,0xfffffff,0x2208660,0x2208660,0x238e660,0x3f8367e,
 0x2181666,0x2101660,0x2603660,0x241e660,0,0x38000,0x60000,0x80000,0,
];
#[cfg(not(feature="slint-about"))]
const HINDI_NOTES_21:[u64;25]=[
 0,0x1e00,0x3800,0x2000,0x6000,0x6000,0x7ffffffffff,0x3ffffffffff,0xc30180c300,
 0xc30180c300,0xc301f0c300,0xc3e038c300,0xe7e00cc3fe,0xfee00cc31e,0xc0c00cc30c,
 0xc1800cc300,0xc3001cc300,0xc607f8c300,0xcc03f0c300,0,0x7800000,0xe000000,0x18000000,0x30000000,0,
];
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy)]
pub(super) enum HindiLabel{Files,Settings,Terminal,Notes}
#[cfg(not(feature="slint-about"))]
pub(super) fn hindi_app_label(target:super::CommandTarget)->Option<HindiLabel>{
 match target{
  super::CommandTarget::Files=>Some(HindiLabel::Files),
  super::CommandTarget::Terminal=>Some(HindiLabel::Terminal),
  super::CommandTarget::Notes=>Some(HindiLabel::Notes),
  _=>None,
 }
}
#[cfg(not(feature="slint-about"))]
fn hindi_mask(label:HindiLabel,large:bool)->(&'static [u64],i32){
 use HindiLabel::*;
 match (label,large){
  (Files,false)=>(&HINDI_FILES_14,31),(Files,true)=>(&HINDI_FILES_21,47),
  (Settings,false)=>(&HINDI_SETTINGS_14,34),(Settings,true)=>(&HINDI_SETTINGS_21,51),
  (Terminal,false)=>(&HINDI_TERMINAL_14,37),(Terminal,true)=>(&HINDI_TERMINAL_21,55),
  (Notes,false)=>(&HINDI_NOTES_14,28),(Notes,true)=>(&HINDI_NOTES_21,43),
 }
}
#[cfg(not(feature="slint-about"))]
pub(super) fn hindi_width(label:HindiLabel,large:bool)->i32{hindi_mask(label,large).1}
#[cfg(not(feature="slint-about"))]
pub(super) fn draw_hindi_label(scene:&mut super::SceneRow<'_>,x:i32,button_top:i32,button_rows:i32,label:HindiLabel,large:bool,ink:u32){
 let (rows,width)=hindi_mask(label,large);
 let top=button_top+(button_rows-rows.len() as i32)/2;
 let offset=scene.y-top;
 let Some(&bits)=usize::try_from(offset).ok().and_then(|i|rows.get(i))else{return;};
 for dx in 0..width{if bits&(1u64<<dx)!=0{scene.fill(x+dx,scene.y,1,1,ink);}}
}
#[cfg(not(feature="slint-about"))]
const KEY_GUIDE_FIRST:[LauncherChoice;2]=[
 ((32,106,154,28),Help(Action::KeyGuideBack),b"BACK",b""),
 ((194,106,154,28),Help(Open(Page::KeyGuide(true))),b"APPS KEYS",b""),
];
#[cfg(not(feature="slint-about"))]
const KEY_GUIDE_SECOND:[LauncherChoice;2]=[
 ((32,106,154,28),Help(Action::KeyGuideBack),b"BACK",b""),
 ((194,106,154,28),Help(Open(Page::KeyGuide(false))),b"DESK KEYS",b""),
];
// Twenty-one-row text needs a wider vertical rhythm. Move only the
// reference controls in Large Labels mode; other guide geometry is unchanged.
#[cfg(not(feature="slint-about"))]
const LARGE_KEY_GUIDE_FIRST:[LauncherChoice;2]=[
 ((32,88,154,28),KEY_GUIDE_FIRST[0].1,b"BACK",b""),
 ((194,88,154,28),KEY_GUIDE_FIRST[1].1,b"APPS KEYS",b""),
];
#[cfg(not(feature="slint-about"))]
const LARGE_KEY_GUIDE_SECOND:[LauncherChoice;2]=[
 ((32,88,154,28),KEY_GUIDE_SECOND[0].1,b"BACK",b""),
 ((194,88,154,28),KEY_GUIDE_SECOND[1].1,b"DESK KEYS",b""),
];
#[cfg(not(feature="slint-about"))]
pub(super) fn key_guide_choices(apps:bool,large:bool)->&'static [LauncherChoice]{
 match (apps,large){(false,false)=>&KEY_GUIDE_FIRST,(true,false)=>&KEY_GUIDE_SECOND,
  (false,true)=>&LARGE_KEY_GUIDE_FIRST,(true,true)=>&LARGE_KEY_GUIDE_SECOND}
}
#[cfg(not(feature="slint-about"))]
const DESKTOP_KEYS:[&[u8];7]=[
 b"IDLE DESKTOP ONLY",b"A  OPEN APPS",b"1  SHOW FILES",
 b"2  SHOW TERMINAL",b"M  MINIMIZE TERMINAL",b"R  RESTORE TERMINAL",
 b"TAB  WINDOW SWITCHER",
];
#[cfg(not(feature="slint-about"))]
const APPS_KEYS:[&[u8];7]=[
 b"WHILE APPS IS OPEN",b"G  SETTINGS   S  SEARCH",b"J  SESSION CONTROLS",
 b"TAB / ARROWS  FOCUS",b"ENTER  SELECT FOCUS",b"A  CLOSE APPS / SETTINGS",
 b"IN SEARCH: TYPE TO FILTER",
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
#[cfg(not(feature="slint-about"))]
const STATUS_NATIVE:[LauncherChoice;3]=[
 STATUS[0],
 ((32,87,154,28),Help(Home),b"BACK",b""),
 ((194,87,154,28),Help(Action::InspectStatus),b"STATUS TRAY",b""),
];
#[cfg(not(feature="slint-about"))]
pub(super) const STATUS_TRAY_SLOT:usize=2;
const ACCESS:[LauncherChoice;2]=[
 row(121,Settings(SettingsPage::Accessibility),b"OPEN ACCESSIBILITY"),
 row(87,Help(Home),b"BACK TO SHORTCUTS"),
];
#[cfg(not(feature="slint-about"))]
const ACCESS_NATIVE:[LauncherChoice;3]=[
 ACCESS[0],
 ((32,87,154,28),Help(Home),b"BACK",b""),
 ((194,87,154,28),Help(Open(Page::AccessDetail)),b"ADVANCED",b""),
];
#[cfg(not(feature="slint-about"))]
const ACCESS_DETAIL:[LauncherChoice;1]=[
 row(87,Help(Action::AccessDetailBack),b"BACK TO ACCESS STATUS"),
];
#[cfg(not(feature="slint-about"))]
pub(super) const ACCESS_DETAIL_SLOT:usize=2;
pub(super) fn choices(page:Page)->&'static [LauncherChoice]{match page{
 #[cfg(feature="slint-about")] Page::Start=>&START,
 #[cfg(not(feature="slint-about"))] Page::Start=>&START_NATIVE,
 #[cfg(not(feature="slint-about"))] Page::KeyGuide(apps)=>key_guide_choices(apps,false),
 Page::Practice(_)=>&PRACTICE,
 #[cfg(feature="slint-about")] Page::Status=>&STATUS,
 #[cfg(not(feature="slint-about"))] Page::Status=>&STATUS_NATIVE,
 #[cfg(feature="slint-about")] Page::Access=>&ACCESS,
 #[cfg(not(feature="slint-about"))] Page::Access=>&ACCESS_NATIVE,
 #[cfg(not(feature="slint-about"))] Page::AccessDetail=>&ACCESS_DETAIL,
 #[cfg(not(feature="slint-about"))] Page::HindiPilot=>&HINDI_PILOT,
 Page::Course=>&COURSE,
 #[cfg(not(feature="slint-about"))] Page::CourseIndex(index)=>match index{0=>&INDEX_FIRST,1=>&INDEX_SECOND,_=>&INDEX_THIRD},
 #[cfg(not(feature="slint-about"))] Page::CourseReset=>&COURSE_RESET,
}}
pub(super) fn heading(page:Page)->&'static [u8]{match page{
 Page::Start=>b"GETTING STARTED",Page::Practice(_)=>b"INPUT PRACTICE",
 Page::Status=>b"DESKTOP STATUS",Page::Access=>b"ACCESSIBILITY STATUS",
 #[cfg(not(feature="slint-about"))] Page::AccessDetail=>b"ADVANCED ACCESS",
 #[cfg(not(feature="slint-about"))] Page::HindiPilot=>b"HINDI LABEL PILOT",
 Page::Course=>b"DESKTOP TOUR",
 #[cfg(not(feature="slint-about"))] Page::CourseIndex(_)=>b"TOUR LESSON INDEX",
 #[cfg(not(feature="slint-about"))] Page::CourseReset=>b"RESET TOUR?",
 #[cfg(not(feature="slint-about"))] Page::KeyGuide(apps)=>if apps{b"APPS KEY GUIDE"}else{b"DESKTOP KEY GUIDE"},
}}
pub(super) fn topic_index(page:Page)->usize{match page{
 Page::Start=>0,Page::Practice(_)=>1,Page::Status=>2,Page::Access=>3,Page::Course=>0,
 #[cfg(not(feature="slint-about"))] Page::AccessDetail=>3,
 #[cfg(not(feature="slint-about"))] Page::CourseIndex(_)|Page::CourseReset|Page::KeyGuide(_)|Page::HindiPilot=>0,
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
 pub(super) fn manager()->super::super::Manager{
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
 #[cfg(not(feature="slint-about"))]
 #[test]fn hindi_pilot_draws_the_shaped_label_on_the_actual_files_button(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
    wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
    let mut m=Manager::new(&wire).unwrap();m.control(b"K2").unwrap();m.control(b"Ka").unwrap();
    m.settings=Some(SettingsPage::Guide(Page::Start));let windows=m.frame.windows;
    click(&mut m,100,height-52);assert!(m.settings==Some(SettingsPage::Guide(Page::HindiPilot)));assert_eq!(m.front(),2);
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    let (rows,n):(&[u64],usize)=if large{(&HINDI_FILES_21,47)}else{(&HINDI_FILES_14,31)};
    let top=height-164+(36-rows.len() as u16)/2;
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (i,&bits) in rows.iter().enumerate(){
      let mut pixels=vec![0;usize::from(width)];m.render_row(top+i as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..n{assert_eq!(pixels[160+dx]==ink,bits&(1<<dx)!=0,"{width} {large} {i} {dx}");}
     }
    }
    let (second,n):(&[u64],usize)=if large{(&HINDI_SETTINGS_21,51)}else{(&HINDI_SETTINGS_14,34)};
    let top=height-124+(36-second.len() as u16)/2;
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (i,&bits) in second.iter().enumerate(){
      let mut pixels=vec![0;usize::from(width)];m.render_row(top+i as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..n{assert_eq!(pixels[205+dx]==ink,bits&(1<<dx)!=0,"{width} {large} {i} {dx}");}
     }
    }
    click(&mut m,205,height-108);assert!(m.settings==Some(SettingsPage::Home));assert_eq!(m.front(),2);
    m.settings=Some(SettingsPage::Guide(Page::HindiPilot));
    click(&mut m,100,height-74);assert!(m.settings==Some(SettingsPage::Guide(Page::Start)));assert_eq!(m.launcher_focus,Some(HINDI_PILOT_SLOT));
    m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Guide(Page::HindiPilot)));
    m.control(b"K\t").unwrap();assert_eq!(m.front(),2);assert_eq!(m.frame.windows,windows);
    m.control(b"K\n").unwrap();assert_eq!(m.front(),1);assert!(!m.launcher_open());
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn bilingual_title_toggle_is_independent_bounded_and_restores_exact_english_pixels(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
    wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
    let mut m=Manager::new(&wire).unwrap();
    let park=|m:&mut Manager|{let [a,b]=(width-8).to_le_bytes();let [c,d]=48u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();};
    let lane=|m:&Manager,slot:usize,span:usize|{
     let w=m.frame.windows[slot];let x=w.x as usize+18+12*if slot==0{5}else{8}+12;
     let mut out=Vec::new();
     for dy in 0..32{let mut pixels=vec![0;usize::from(width)];m.render_row(w.y+2+dy,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();out.extend_from_slice(&pixels[x..x+span]);}
     out
    };
    let windows=m.frame.windows;
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    park(&mut m);
    let ordinary=lane(&m,0,47);
    m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Guide(Page::HindiPilot));m.launcher_focus=None;
    m.control(b"K\x10").unwrap(); // Up from no focus selects the last choice.
    assert_eq!(m.launcher_focus,Some(4));assert!(!m.hindi_title_preview&&!m.hindi_label_preview);
    m.control(b"K\n").unwrap();assert!(m.hindi_title_preview);assert!(!m.hindi_label_preview);
    m.control(b"Ka").unwrap();park(&mut m);
    for slot in 0..2{
     m.control(if slot==0{b"K1"}else{b"K2"}).unwrap();
     let (rows,n):(&[u64],usize)=match (slot,large){
      (0,false)=>(&HINDI_FILES_14,31),(0,true)=>(&HINDI_FILES_21,47),
      (1,false)=>(&HINDI_TERMINAL_14,37),_=>(&HINDI_TERMINAL_21,55)};
     for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
      m.access=access;let pixels=lane(&m,slot,n);let top=(32-rows.len())/2;
      for dy in 0..32{for dx in 0..n{
       let lit=dy>=top&&dy<top+rows.len()&&rows[dy-top]&(1<<dx)!=0;
       assert_eq!(pixels[dy*n+dx]==ink,lit,"title {slot} {width} {large} {dy} {dx}");
      }}
     }
    }
    m.access=0;m.control(b"K1").unwrap();park(&mut m);
    assert_ne!(lane(&m,0,47),ordinary);assert_eq!(m.frame.windows,windows);
    let restored=Manager::new(&m.wire()).unwrap();assert!(!restored.hindi_title_preview&&!restored.hindi_label_preview);
    m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Guide(Page::HindiPilot));
    click(&mut m,180,height-181);assert!(!m.hindi_title_preview&&!m.hindi_label_preview);
    m.control(b"Ka").unwrap();park(&mut m);assert_eq!(lane(&m,0,47),ordinary);
    // A short title must never draw into the title actions or client.
    m.frame.windows[1].width=180;m.control(b"K2").unwrap();park(&mut m);
    let short=|m:&Manager|{let mut out=Vec::new();let w=m.frame.windows[1];
     for dy in 0..35{let mut p=vec![0;usize::from(width)];m.render_row(w.y+dy,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();out.extend_from_slice(&p[w.x as usize..(w.x+w.width) as usize]);}out};
    let baseline=short(&m);m.hindi_title_preview=true;assert_eq!(short(&m),baseline);
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn bilingual_apps_toggle_is_session_only_and_suppresses_the_replaced_footer(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra,dock_quick};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
    wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
    let mut m=Manager::new(&wire).unwrap();m.control(b"Ka").unwrap();
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let park=|m:&mut Manager|{let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();};
    let frame=|m:&Manager|{let mut v=Vec::new();for y in (height-214..height-187).chain(height-177..height-145).chain(height-141..height-109).chain(height-104..height-72){
     let mut pixels=vec![0;usize::from(width)];m.render_row(y,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     v.extend_from_slice(&pixels[32..348]);
    }v};
    assert!(!m.hindi_label_preview);assert_eq!(m.settings_entry(),super::super::SETTINGS_ENTRY);park(&mut m);let original=frame(&m);
    m.settings=Some(SettingsPage::Guide(Page::Start));m.launcher_focus=None;park(&mut m);
    let top=height-64+if large{1}else{5};
    for y in top..top+if large{21}else{14}{
     let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];dock_quick::fitted_label(&mut super::super::SceneRow{y:y as i32,pixels:&mut expected},42,top as i32,296,b"HINDI LABEL PILOT",large,0x263550);
     // The rightmost 12px contains the separate Files icon in regular mode.
     assert!(actual[42..320].iter().zip(&expected[42..320]).all(|(&a,&b)|(a==0x263550)==(b==0x263550)));
    }
    click(&mut m,100,height-52);click(&mut m,245,height-74);assert!(m.hindi_label_preview);
    click(&mut m,100,height-74);click(&mut m,90,height-216);assert_eq!(m.launcher_mode(),1);park(&mut m);
    let (rows,n):(&[u64],usize)=if large{(&HINDI_FILES_21,47)}else{(&HINDI_FILES_14,31)};
    let top=height-177+(32-rows.len() as u16)/2;
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (i,&bits) in rows.iter().enumerate(){
      let mut pixels=vec![0;usize::from(width)];m.render_row(top+i as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..n{assert_eq!(pixels[210+dx]==ink,bits&(1<<dx)!=0,"{width} {large} {i} {dx}");}
     }
    }
    let terminal:(&[u64],usize)=if large{(&HINDI_TERMINAL_21,55)}else{(&HINDI_TERMINAL_14,37)};
    let notes:(&[u64],usize)=if large{(&HINDI_NOTES_21,43)}else{(&HINDI_NOTES_14,28)};
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (x,bottom,(rows,n)) in [(240,141,terminal),(302,104,notes)]{
      let top=height-bottom+(32-rows.len() as u16)/2;
      for (i,&bits) in rows.iter().enumerate(){
       let mut pixels=vec![0;usize::from(width)];m.render_row(top+i as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..n{assert_eq!(pixels[x+dx]==ink,bits&(1<<dx)!=0,"app {width} {large} {x} {i} {dx}");}
      }
     }
    }
    let restored=Manager::new(&m.wire()).unwrap();assert!(!restored.hindi_label_preview);
    let (settings,n):(&[u64],usize)=if large{(&HINDI_SETTINGS_21,51)}else{(&HINDI_SETTINGS_14,34)};
    assert_eq!(m.settings_entry(),(145,214,77,27));
    for access in [0,HIGH_CONTRAST]{
     m.access=access;let top=height-214+(27-settings.len() as u16)/2;
     for (i,&bits) in settings.iter().enumerate(){
      let mut pixels=vec![0;usize::from(width)];m.render_row(top+i as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..n{assert_eq!(pixels[169+dx]==0xffffff,bits&(1<<dx)!=0,"settings {width} {large} {i} {dx}");}
     }
    }
    click(&mut m,151,height-201);assert!(m.settings==Some(SettingsPage::Home));
    m.access=0;m.control(b"Ka").unwrap();m.control(b"Ka").unwrap();assert!(m.hindi_label_preview);
    m.settings=Some(SettingsPage::Guide(Page::HindiPilot));click(&mut m,245,height-74);assert!(!m.hindi_label_preview);
    click(&mut m,100,height-74);click(&mut m,90,height-216);park(&mut m);assert_eq!(m.launcher_mode(),1);
    assert_eq!(m.settings_entry(),super::super::SETTINGS_ENTRY);assert_eq!(frame(&m),original,"default menu must restore exact header and app pixels");
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn bilingual_app_search_labels_follow_visible_packed_rows_and_restore_english(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
    wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
    let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
    let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    let baseline=|m:&Manager|{let mut out=Vec::new();for y in height-141..height-45{
       let mut p=vec![0;usize::from(width)];m.render_row(y,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();out.extend_from_slice(&p[32..348]);
      }out};
    let english=baseline(&m);m.hindi_label_preview=true;
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (bottom,rows,label) in [(141,32,HindiLabel::Files),(104,32,HindiLabel::Terminal),(69,24,HindiLabel::Notes)]{
      let (mask,n)=hindi_mask(label,large&&rows>=27);let top=height-bottom+(rows-mask.len()as u16)/2;
      for (dy,&bits) in mask.iter().enumerate(){
       let mut pixels=vec![0;usize::from(width)];m.render_row(top+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..n as usize{assert_eq!(pixels[258+dx]==ink,bits&(1<<dx)!=0,"search {width} {large} {bottom} {dy} {dx}");}
      }
     }
    }
    m.access=0;m.hindi_label_preview=false;assert_eq!(baseline(&m),english);
    m.hindi_label_preview=true;
    for &key in b"journal"{m.control(&[b'Q',key]).unwrap();}
    let (mask,n)=hindi_mask(HindiLabel::Notes,large);let top=height-141+(32-mask.len()as u16)/2;
    for (dy,&bits) in mask.iter().enumerate(){
     let mut pixels=vec![0;usize::from(width)];m.render_row(top+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..n as usize{assert_eq!(pixels[258+dx]==0x263550,bits&(1<<dx)!=0,"packed Notes {width} {large} {dy} {dx}");}
    }
    assert!(!m.open_notes);assert_eq!(m.frame.windows,windows);
    let [xl,xh]=140u16.to_le_bytes();let [yl,yh]=(height-125).to_le_bytes();
    m.control(&[b'M',xl,xh,yl,yh,1]).unwrap();assert!(m.open_notes);
    assert!(!m.hindi_title_preview);
    let restored=Manager::new(&m.wire()).unwrap();assert!(!restored.hindi_label_preview);
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn bilingual_command_app_results_keep_english_intent_and_category_lane(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra,CommandTarget,font};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
    wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
    let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    m.hindi_label_preview=true;m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
    click(&mut m,260,height-240);
    let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    for (query,target,label,english) in [(b"file".as_slice(),CommandTarget::Files,HindiLabel::Files,b"OPEN FILES".as_slice()),
                                      (b"console",CommandTarget::Terminal,HindiLabel::Terminal,b"OPEN TERMINAL"),
                                      (b"journal",CommandTarget::Notes,HindiLabel::Notes,b"OPEN NOTES")]{
     click(&mut m,260,height-273);for &key in query{m.control(&[b'Q',key]).unwrap();}
     assert_eq!(m.command_palette().unwrap().item(0).unwrap().target,target);
     let (mask,n)=hindi_mask(label,large);let top=height-222+(28-mask.len()as u16)/2;
     for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
      m.access=access;
      for (dy,&bits) in mask.iter().enumerate(){
       let mut p=vec![0;usize::from(width)];m.render_row(top+dy as u16,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..n as usize{assert_eq!(p[216+dx]==ink,bits&(1<<dx)!=0,"command sample {width} {large} {dy} {dx}");}
      }
      // Indexed command labels retain their normal 12-cell font; the
      // bilingual mask never replaces English or the APP class.
      for (x,top,text) in [(42,height-217,english),(286,height-217,b"APP".as_slice())]{
       for dy in 0..14{
        let mut p=vec![0;usize::from(width)];m.render_row(top+dy as u16,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
        for dx in 0..text.len()*12{let i=dx/12;let d=dx%12;
         let lit=d<10&&font::glyph(text[i])[dy/2]&(1<<(4-d/2))!=0;
         assert_eq!(p[x+dx]==ink,lit,"English/category {width} {large} {text:?} {dy} {dx}");
        }
       }
      }
     }
    }
    m.access=0;click(&mut m,260,height-273);for &key in b"resolution"{m.control(&[b'Q',key]).unwrap();}
    let capture=|m:&Manager|{let mut out=Vec::new();for y in height-222..height-194{
     let mut p=vec![0;usize::from(width)];m.render_row(y,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();out.extend_from_slice(&p[32..348]);}out};
    let bilingual=capture(&m);m.hindi_label_preview=false;assert_eq!(capture(&m),bilingual);
    m.hindi_label_preview=true;click(&mut m,260,height-273);for &key in b"journal"{m.control(&[b'Q',key]).unwrap();}
    assert!(!m.open_notes);assert_eq!(m.frame.windows,windows);
    m.control(b"K\n").unwrap();assert!(m.open_notes);
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn bilingual_saved_app_routes_and_review_keep_exact_session_identity(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra,CommandTarget,font};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
    wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
    let mut m=Manager::new(&wire).unwrap();let original=m.frame.windows;
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();click(&mut m,260,height-240);
    let mut apps=[None;4];
    for (slot,query) in [b"file".as_slice(),b"console",b"journal"].into_iter().enumerate(){
     click(&mut m,260,height-273);for &key in query{m.control(&[b'Q',key]).unwrap();}
     apps[slot]=m.command_palette().unwrap().item(0);
    }
    assert_eq!(apps[..3].iter().map(|c|c.unwrap().target).collect::<Vec<_>>(),
               [CommandTarget::Files,CommandTarget::Terminal,CommandTarget::Notes]);
    m.recent_commands=apps;m.favorite_commands=apps;m.open_recent_commands();
    let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    for favorite in [false,true]{
     if favorite{click(&mut m,260,height-273);assert!(m.favorite_open());}
     let capture=|m:&Manager|{let mut out=Vec::new();for y in height-222..height-130{
      let mut p=vec![0;usize::from(width)];m.render_row(y,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();out.extend_from_slice(&p[32..348]);}out};
     m.access=0;m.hindi_label_preview=false;let english=capture(&m);m.hindi_label_preview=true;
     for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
      m.access=access;
      for (slot,label,english) in [(0,HindiLabel::Files,b"OPEN FILES".as_slice()),(1,HindiLabel::Terminal,b"OPEN TERMINAL"),(2,HindiLabel::Notes,b"OPEN NOTES")]{
       let bottom=222-slot*32;let (mask,n)=hindi_mask(label,large);let top=height-bottom+(28-mask.len()as u16)/2;
       for (dy,&bits) in mask.iter().enumerate(){
        let mut p=vec![0;usize::from(width)];m.render_row(top+dy as u16,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
        for dx in 0..n as usize{assert_eq!(p[216+dx]==ink,bits&(1<<dx)!=0,"saved app {favorite} {width} {large} {slot}");}
       }
       let sx=if large&&english.len()*18<=174{3}else{2};let sy=if large{3}else{2};
       let top=height-bottom+if large{3}else{5};
       for dy in 0..7*sy{
        let mut p=vec![0;usize::from(width)];m.render_row(top+dy as u16,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
        for dx in 0..english.len()*6*sx{let i=dx/(6*sx);let d=dx%(6*sx);
         assert_eq!(p[42+dx]==ink,d<5*sx&&font::glyph(english[i])[dy/sy]&(1<<(4-d/sx))!=0);
        }
       }
      }
     }
     m.access=0;m.hindi_label_preview=false;assert_eq!(capture(&m),english);m.hindi_label_preview=true;
     click(&mut m,100,height-144);assert_eq!(m.command_preview().unwrap().target,CommandTarget::Notes);
     assert!(!m.open_notes);assert_eq!(m.recent_commands,apps);assert_eq!(m.favorite_commands,apps);
     let (mask,n)=hindi_mask(HindiLabel::Notes,false);let top=height-249+(24-mask.len()as u16)/2;
     for (dy,&bits) in mask.iter().enumerate(){
      let mut p=vec![0;usize::from(width)];m.render_row(top+dy as u16,&mut p,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..n as usize{assert_eq!(p[280+dx]==0x263550,bits&(1<<dx)!=0,"review {favorite} {width} {large}");}
     }
     click(&mut m,100,height-80);assert!(m.command_preview().is_none());
     assert_eq!(m.frame.windows,original);assert!(!m.open_notes);
    }
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn key_guide_is_read_only_and_restores_start_focus(){
  let mut m=manager();shortcuts(&mut m);click(&mut m,100,380);
  let frame=m.frame.clone();let progress=m.help_course.snapshot();
  click(&mut m,250,380);
  assert!(m.settings==Some(SettingsPage::Guide(Page::KeyGuide(false))));
  m.control(b"K\x10").unwrap();m.control(b"K\n").unwrap();
  assert!(m.settings==Some(SettingsPage::Guide(Page::KeyGuide(true))));
  click(&mut m,250,505);
  assert!(m.settings==Some(SettingsPage::Guide(Page::KeyGuide(false))));
  m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
  assert!(m.settings==Some(SettingsPage::Guide(Page::Start)));
  assert_eq!(m.launcher_focus,Some(KEY_GUIDE_SLOT));
  assert_eq!(m.frame.front,frame.front);
  assert_eq!(m.help_course.snapshot(),progress);
  for label in DESKTOP_KEYS.into_iter().chain(APPS_KEYS){assert!(label.len()*12<=306);}
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn key_reference_renders_exact_glyphs_at_both_viewports(){
  use super::super::{DesktopFrame,Manager,WindowFrame,HIGH_CONTRAST,STRONG_FOCUS,font};
  let masks=[0xff0000,0xff00,0xff];
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let frame=DesktopFrame{width:w,height:h,front:1,launcher:false,
    windows:[WindowFrame{x:45,y:75,width:338,height:294,minimized:false},
    WindowFrame{x:w-340,y:h-359,width:338,height:294,minimized:false}],pointer_x:w-8,pointer_y:h/2};
   let mut m=Manager::new(&frame.wire()).unwrap();
   m.control(b"Ka").unwrap();m.control(b"Kg").unwrap();
   click(&mut m,100,h-165); // Shortcuts via existing Settings row.
   assert!(m.settings==Some(SettingsPage::Shortcuts));
   click(&mut m,100,h-216);click(&mut m,250,h-216);
   for (flag,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
    m.access=flag;
    for (apps,lines) in [(false,DESKTOP_KEYS),(true,APPS_KEYS)]{
     if m.settings!=Some(SettingsPage::Guide(Page::KeyGuide(apps))){click(&mut m,250,h-92);}
     m.control(&[b'M',(w-8) as u8,((w-8)>>8) as u8,(h/2) as u8,((h/2)>>8) as u8,0]).unwrap();
     for (i,label) in lines.into_iter().enumerate(){
      for dy in 0..14{
       let mut pixels=vec![0;usize::from(w)];
       m.render_row(h-249+20*i as u16+dy,&mut pixels,masks,|_,_,_|Some(())).unwrap();
       for dx in 0..300{let cell=dx/12;let bit=dx%12;let expected=cell<label.len()&&bit<10&&font::glyph(label[cell])[usize::from(dy)/2]&(1<<(4-bit/2))!=0;
        assert_eq!(pixels[42+dx]==ink,expected,"{w} {apps} {flag} {i} {dy} {dx}");}
      }
     }
    }
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn key_reference_large_labels_keep_every_glyph_and_hit_target(){
  use super::super::{DesktopFrame,Manager,WindowFrame,HIGH_CONTRAST,STRONG_FOCUS,font};
  let masks=[0xff0000,0xff00,0xff];
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let frame=DesktopFrame{width:w,height:h,front:1,launcher:false,
    windows:[WindowFrame{x:45,y:75,width:338,height:294,minimized:false},
    WindowFrame{x:w-340,y:h-359,width:338,height:294,minimized:false}],pointer_x:w-8,pointer_y:h/2};
   let mut m=Manager::new(&frame.wire()).unwrap();
   m.control(b"Ka").unwrap();m.control(b"Kg").unwrap();
   click(&mut m,100,h-165);click(&mut m,100,h-216);click(&mut m,250,h-216);
   // Toggle the actual compositor-owned Large Labels setting (same action
   // used by Access Tools). Reference page must not own a duplicate flag.
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   assert!(m.access_tools.large_labels());
   for (flag,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
    m.access=flag;
    for (apps,lines) in [(false,DESKTOP_KEYS),(true,APPS_KEYS)]{
     if m.settings!=Some(SettingsPage::Guide(Page::KeyGuide(apps))){click(&mut m,250,h-73);}
     assert!(m.settings==Some(SettingsPage::Guide(Page::KeyGuide(apps))));
     m.control(&[b'M',(w-8) as u8,((w-8)>>8) as u8,(h/2) as u8,((h/2)>>8) as u8,0]).unwrap();
     for (i,label) in lines.into_iter().enumerate(){
      let scale=if label.len()*18<=306{3}else{2};let pitch=scale*6;
      for dy in 0..21{
       let mut pixels=vec![0;usize::from(w)];
       m.render_row(h-249+23*i as u16+dy,&mut pixels,masks,|_,_,_|Some(())).unwrap();
       for dx in 0..306{let cell=dx/pitch;let bit=dx%pitch;let expected=cell<label.len()&&bit<5*scale&&font::glyph(label[cell])[usize::from(dy)/3]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[42+dx]==ink,expected,"{w} {apps} {flag} {i} {dy} {dx}");}
      }
     }
    }
   }
   click(&mut m,100,h-73);assert!(m.settings==Some(SettingsPage::Guide(Page::Start)));
   assert_eq!(m.launcher_focus,Some(KEY_GUIDE_SLOT));
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn status_guide_opens_existing_tray_and_returns_only_from_that_route(){
  let mut m=manager();shortcuts(&mut m);click(&mut m,100,448);
  assert!(m.settings==Some(SettingsPage::Guide(Page::Status)));
  let front=m.frame.front;let progress=m.help_course.snapshot();
  m.control(b"K\x10").unwrap();m.control(b"K\n").unwrap();
  assert!(m.status_tray.is_open());assert_eq!(m.status_from_help,Some(Page::Status));
  // Existing tray Close (index 5) restores the actual Help action only
  // for this origin. It must not activate a client or mutate Tour state.
  for _ in 0..6{m.control(b"K\t").unwrap();}
  m.control(b"K\n").unwrap();
  assert!(!m.status_tray.is_open());assert!(m.status_from_help.is_none());
  assert!(m.settings==Some(SettingsPage::Guide(Page::Status)));
  assert_eq!(m.launcher_focus,Some(STATUS_TRAY_SLOT));assert_eq!(m.frame.front,front);
  assert_eq!(m.help_course.snapshot(),progress);
  click(&mut m,250,526);assert!(m.status_tray.is_open());
  m.control(b"Ka").unwrap();assert!(m.status_from_help.is_none());assert!(!m.frame.launcher);
  // Normal independent tray still closes to desktop.
  click(&mut m,700,18);assert!(m.status_tray.is_open());
  for _ in 0..6{m.control(b"K\t").unwrap();}
  m.control(b"K\n").unwrap();assert!(!m.frame.launcher);assert!(m.settings.is_none());
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn access_detail_reads_effective_flags_and_preserves_navigation(){
  let mut m=manager();shortcuts(&mut m);click(&mut m,100,480);
  assert!(m.settings==Some(SettingsPage::Guide(Page::Access)));
  let front=m.frame.front;
  // Extra-large is an independent advanced flag, not WIDE_POINTER.
  m.access_tools.apply(super::super::desktop_accessibility_extra::XL,&mut m.launcher_focus);
  assert_eq!(m.access&super::super::WIDE_POINTER,0);assert!(m.status_snapshot().large_pointer);
  m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
  m.access_tools.apply(super::super::desktop_accessibility_extra::OUTLINE_FOCUS,&mut m.launcher_focus);
  m.access_tools.apply(super::super::desktop_accessibility_extra::COOL_ACCENT,&mut m.launcher_focus);
  m.access_tools.apply(super::super::desktop_accessibility_extra::READING_FLAGS,&mut m.launcher_focus);
  let before=m.access_tools.checkpoint_masks(); let status=m.status_snapshot();
  assert_eq!(status.aids,4);assert_eq!(status.access_flags.2.count_ones(),1);
  click(&mut m,250,526);assert!(m.settings==Some(SettingsPage::Guide(Page::AccessDetail)));
  m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
  assert!(m.settings==Some(SettingsPage::Guide(Page::Access)));
  assert_eq!(m.launcher_focus,Some(ACCESS_DETAIL_SLOT));
  assert_eq!(m.access_tools.checkpoint_masks(),before);assert_eq!(m.frame.front,front);
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn advanced_access_status_renders_live_exact_counts_with_large_labels(){
  use super::super::{DesktopFrame,Manager,WindowFrame,HIGH_CONTRAST,STRONG_FOCUS,font,desktop_accessibility_extra as aids};
  let masks=[0xff0000,0xff00,0xff];
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let frame=DesktopFrame{width:w,height:h,front:1,launcher:false,
    windows:[WindowFrame{x:45,y:75,width:338,height:294,minimized:false},
    WindowFrame{x:w-340,y:h-359,width:338,height:294,minimized:false}],pointer_x:w-8,pointer_y:h/2};
   let mut m=Manager::new(&frame.wire()).unwrap();
   m.control(b"Ka").unwrap();m.control(b"Kg").unwrap();
   click(&mut m,100,h-165);click(&mut m,100,h-114);
   for code in [aids::XL,aids::LARGE_LABELS,aids::OUTLINE_FOCUS,aids::COOL_ACCENT,aids::READING_FLAGS]{
    m.access_tools.apply(code,&mut m.launcher_focus);
   }
   assert!(m.status_snapshot().large_pointer);
   click(&mut m,250,h-73);
   assert!(m.settings==Some(SettingsPage::Guide(Page::AccessDetail)));
   m.control(&[b'M',(w-8) as u8,((w-8)>>8) as u8,(h/2) as u8,((h/2)>>8) as u8,0]).unwrap();
   for (flag,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
    m.access=flag;
    for (i,text) in [b"LARGE LABELS ON".as_slice(),b"FOCUS OUTLINE ON",b"COOL ACCENT ON",b"ADVANCED AIDS 4",b"READING AIDS 1"].into_iter().enumerate(){
     let scale=if text.len()*18<=306{3}else{2};let pitch=scale*6;
     for dy in 0..21{
      let mut pixels=vec![0;usize::from(w)];
      m.render_row(h-245+i as u16*26+dy,&mut pixels,masks,|_,_,_|Some(())).unwrap();
      for dx in 0..306{
       let (cell,bit)=(dx/pitch,dx%pitch);
       let on=cell<text.len()&&bit<5*scale&&font::glyph(text[cell])[usize::from(dy)/3]&(1<<(4-bit/scale))!=0;
       assert_eq!(pixels[42+dx]==ink,on,"{w} {flag} {i} {dy} {dx}");
      }
     }
    }
   }
  }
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
  Page::Course=>manager.help_course.draw(scene,h,ink,manager.access_tools.large_labels()),
  #[cfg(not(feature="slint-about"))] Page::CourseIndex(second)=>manager.help_course.draw_index(scene,h,ink,second),
  #[cfg(not(feature="slint-about"))] Page::CourseReset=>manager.help_course.draw_reset(scene,h,ink,manager.access_tools.large_labels()),
  Page::Start=>scene.text(42,h-248,b"A APPS  G SET  S SEARCH",ink),
  #[cfg(not(feature="slint-about"))] Page::HindiPilot=>{
   let large=manager.access_tools.large_labels();
   for (off,line) in [(249,b"NO HINDI INPUT YET".as_slice()),(221,b"ENGLISH ROUTES UNCHANGED")]{
    super::dock_quick::fitted_label(scene,42,h-off,306,line,large,ink);
   }
  },
  #[cfg(not(feature="slint-about"))] Page::KeyGuide(apps)=>{
   for (i,line) in (if apps{APPS_KEYS}else{DESKTOP_KEYS}).into_iter().enumerate(){
    if manager.access_tools.large_labels(){
     super::dock_quick::fitted_label(scene,42,h-249+23*i as i32,306,line,true,ink);
    }else{scene.text(42,h-249+20*i as i32,line,ink);}
   }
  },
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
   #[cfg(not(feature="slint-about"))]
   scene.text(42,h-145,if frame.windows[0].minimized{b"FILES HIDDEN"}else{b"FILES VISIBLE"},ink);
  },
  Page::Access=>{
   for (offset,flag,on,off) in [
    (245,manager.status_snapshot().large_pointer,b"LARGE POINTER ON".as_slice(),b"LARGE POINTER OFF".as_slice()),
    (225,manager.access&super::MONO_POINTER!=0,b"MONO POINTER ON",b"MONO POINTER OFF"),
    (205,manager.access&super::HIGH_CONTRAST!=0,b"HIGH CONTRAST ON",b"HIGH CONTRAST OFF"),
    (185,manager.access&super::STRONG_FOCUS!=0,b"STRONG FOCUS ON",b"STRONG FOCUS OFF"),
    (165,manager.access&super::FLAT_WALLPAPER!=0,b"FLAT WALLPAPER ON",b"FLAT WALLPAPER OFF"),
   ]{
    scene.text(42,h-offset,if flag{on}else{off},ink);
   }
  },
  #[cfg(not(feature="slint-about"))] Page::AccessDetail=>{
   let status=manager.status_snapshot();
   let lines=[
    if status.large_labels{b"LARGE LABELS ON".as_slice()}else{b"LARGE LABELS OFF".as_slice()},
    if status.focus_outline{b"FOCUS OUTLINE ON"}else{b"FOCUS OUTLINE OFF"},
    if status.cool_focus{b"COOL ACCENT ON"}else{b"COOL ACCENT OFF"},
   ];
   let large=status.large_labels;
   for (i,line) in lines.into_iter().enumerate(){
    super::dock_quick::fitted_label(scene,42,h-245+i as i32*26,306,line,large,ink);
   }
   for (i,(label,count)) in [(b"ADVANCED AIDS".as_slice(),status.aids),
      (b"READING AIDS".as_slice(),status.access_flags.2.count_ones() as u16)].into_iter().enumerate(){
    let mut buf=[0u8;19];let (digits,n)=super::desktop_capacity::decimal(u64::from(count));
    let end=label.len();buf[..end].copy_from_slice(label);buf[end]=b' ';
    buf[end+1..end+1+n].copy_from_slice(&digits[..n]);
    super::dock_quick::fitted_label(scene,42,h-167+i as i32*26,306,&buf[..end+1+n],large,ink);
   }
  },
 }
}

const fn pair(x:i32,bottom:i32,width:i32,action:Action,label:&'static [u8])->LauncherChoice {
 ((x,bottom,width,27),Help(action),label,b"")
}
#[cfg(feature="slint-about")]
const COURSE:[LauncherChoice;8]=course_rows();
#[cfg(not(feature="slint-about"))]
const COURSE:[LauncherChoice;9]={
 let rows=course_rows();
 [rows[0],rows[1],rows[2],rows[3],rows[4],rows[5],rows[6],rows[7],
  pair(194,70,154,Action::IndexOpen,b"LESSON LIST")]
};
#[cfg(not(feature="slint-about"))]
const COURSE_UNDO:[LauncherChoice;9]={
 let mut rows=COURSE;
 rows[7]=pair(194,99,154,Action::UndoReset,b"UNDO RESET");rows
};
#[cfg(not(feature="slint-about"))]
const COURSE_RESET:[LauncherChoice;2]=[
 pair(32,99,154,Action::CancelReset,b"CANCEL"),
 pair(194,99,154,Action::ConfirmReset,b"RESET TOUR"),
];
const fn course_rows()->[LauncherChoice;8]{[
 pair(32,192,154,Action::Previous,b"PREVIOUS"),
 pair(194,192,154,Action::Next,b"NEXT"),
 pair(32,161,154,Action::Read,b"TOGGLE READ"),
 pair(194,161,154,Action::SkipUnread,b"NEXT UNREAD"),
 pair(32,130,154,Action::Expand,b"DETAILS"),
 pair(194,130,154,Action::Demo,b"TRY IT"),
 pair(32,99,154,Action::CourseBack,b"BACK"),
 pair(194,99,154,Action::Reset,b"RESET TOUR"),
]}
const LESSONS:&[(&[u8],&[u8],&[u8])]=&[
 (b"APPLICATION LAUNCHER",b"A OPENS OR CLOSES APPS",b"TAB MOVES TO A CHOICE"),
 (b"APP SEARCH",b"S OPENS SEARCH FROM APPS",b"TYPE FILE OR TERMINAL"),
 (b"COMMAND PALETTE",b"COMMANDS IS IN APP SEARCH",b"TYPE HELP FOR SHORTCUTS"),
 (b"APPEARANCE",b"TRY A SESSION THEME",b"REVERT RESTORES LAST VIEW"),
 (b"DISPLAY AND WINDOWS",b"CHECK DISPLAY AND WINDOWS",b"TILE WHEN SPACE ALLOWS"),
 (b"ACCESSIBILITY",b"ACCESS TOOLS HAS MORE AIDS",b"RESET KEEPS YOUR THEME"),
 #[cfg(not(feature="slint-about"))]
 (b"FILES AND BOOKMARKS",b"V OPENS FILES BROWSER",b"Q REVIEWS A BOOKMARK"),
 #[cfg(not(feature="slint-about"))]
 (b"NOTES AND SAFE SAVING",b"FIND NOTES IN APP SEARCH",b"CONFIRM BEFORE SAVING"),
 #[cfg(not(feature="slint-about"))]
 (b"SESSION AND POWER",b"J OPENS SESSION FROM APPS",b"POWER NEEDS CONFIRMATION"),
 #[cfg(not(feature="slint-about"))]
 (b"DESKTOP TOOLS",b"TOOLS OPENS UTILITIES",b"MATH RADIX AND DATA SIZE"),
 #[cfg(not(feature="slint-about"))]
 (b"SESSION STATUS",b"TOP BAR SHOWS LIVE STATUS",b"REVIEW WITHOUT EDITING"),
 #[cfg(not(feature="slint-about"))]
 (b"WINDOW ORGANIZER",b"PAIR FIT REVIEWS POSITIONS",b"BACK CANCELS A PREVIEW"),
 #[cfg(not(feature="slint-about"))]
 (b"WINDOW VISIBILITY",b"HIDE OR SHOW WITHOUT CLOSE",b"UNDO VIS RESTORES STATE"),
];
// The index reuses the authoritative lesson titles and read mask. It changes
// only the lesson cursor on explicit selection, never opens a demo or marks read.
#[cfg(not(feature="slint-about"))]
const fn lesson_row(slot:u8,top:i32)->LauncherChoice{
 row(top,Help(Action::Lesson(slot)),LESSONS[slot as usize].0)
}
#[cfg(not(feature="slint-about"))]
const INDEX_FIRST:[LauncherChoice;7]=[
 lesson_row(0,250),lesson_row(1,218),lesson_row(2,186),lesson_row(3,154),lesson_row(4,122),
 pair(32,90,154,Action::IndexPage(1,false),b"NEXT PAGE"),
 pair(194,90,154,Action::IndexBack,b"BACK TOUR"),
];
#[cfg(not(feature="slint-about"))]
const INDEX_SECOND:[LauncherChoice;8]=[
 lesson_row(5,250),lesson_row(6,218),lesson_row(7,186),lesson_row(8,154),lesson_row(9,122),
 pair(32,90,100,Action::IndexPage(0,true),b"PREV"),
 pair(140,90,100,Action::IndexPage(2,false),b"NEXT"),
 pair(248,90,100,Action::IndexBack,b"BACK"),
];
#[cfg(not(feature="slint-about"))]
const INDEX_THIRD:[LauncherChoice;5]=[
 lesson_row(10,250),lesson_row(11,218),lesson_row(12,186),
 pair(32,90,154,Action::IndexPage(1,true),b"PREV PAGE"),
 pair(194,90,154,Action::IndexBack,b"BACK TOUR"),
];
#[cfg(not(feature="slint-about"))]
pub(super) const INDEX_OPEN_SLOT:usize=8;
#[cfg(not(feature="slint-about"))]
pub(super) fn index_slot(lesson:u8)->(u8,usize){(lesson/5,usize::from(lesson%5))}
#[cfg(feature="slint-about")]
type ReadMask=u8;
#[cfg(not(feature="slint-about"))]
type ReadMask=u16;
const ALL:ReadMask=(1<<LESSONS.len())-1;
#[derive(Clone,Copy,Debug)]
pub(super) struct Course{lesson:u8,read:ReadMask,expanded:bool,
 #[cfg(not(feature="slint-about"))] reset_undo:Option<(u8,ReadMask,bool)>,
}
impl Course{
 pub(super) const fn new()->Self{Self{lesson:0,read:0,expanded:false,#[cfg(not(feature="slint-about"))] reset_undo:None}}
 pub(super) fn lesson(self)->u8{self.lesson}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn course_choices(self)->&'static [LauncherChoice]{if self.reset_undo.is_some(){&COURSE_UNDO}else{&COURSE}}
 #[cfg(not(feature="slint-about"))]
 fn snapshot(self)->(u8,ReadMask,bool){(self.lesson,self.read,self.expanded)}
 #[cfg(not(feature="slint-about"))]
 fn draw_reset(self,scene:&mut super::SceneRow<'_>,h:i32,ink:u32,large:bool){
  if large{
   use super::dock_quick::fitted_label;
   fitted_label(scene,42,h-250,306,b"RESET SESSION PROGRESS",true,ink);
   fitted_label(scene,42,h-226,306,LESSONS[usize::from(self.lesson)].0,true,ink);
   self.draw_progress(scene,h-202,42,306,true,ink);
   fitted_label(scene,42,h-178,306,b"FIRST LESSON / 0 READ",true,ink);
   fitted_label(scene,42,h-154,306,b"NO APP OR FILE CHANGES",true,ink);
   return;
  }
  scene.text(42,h-250,b"RESET SESSION PROGRESS",ink);
  scene.text(42,h-231,LESSONS[usize::from(self.lesson)].0,ink);
  self.draw_progress(scene,h-212,42,306,false,ink);
  scene.text(42,h-190,b"FIRST LESSON / 0 READ",ink);
  scene.text(42,h-168,b"NO APP OR FILE CHANGES",ink);
 }
 #[cfg(not(feature="slint-about"))]
 fn draw_progress(self,scene:&mut super::SceneRow<'_>,y:i32,x:i32,width:i32,large:bool,ink:u32){
  let mut status=[0;13];let mut len=0;
  for (value,suffix) in [(u64::from(self.lesson)+1,b"/".as_slice()),(LESSONS.len() as u64,b" "),(u64::from(self.read.count_ones()),b" READ")]{
   let (number,n)=super::desktop_capacity::decimal(value);
   status[len..len+n].copy_from_slice(&number[..n]);len+=n;
   status[len..len+suffix.len()].copy_from_slice(suffix);len+=suffix.len();
  }
  super::dock_quick::fitted_label(scene,x,y,width,&status[..len],large,ink);
 }

 #[cfg(not(feature="slint-about"))]
 pub(super) fn read_label(self,lesson:u8)->&'static [u8]{
  if self.read&(1<<lesson)!=0{b"READ"}else{b"NEW"}
 }
 #[cfg(not(feature="slint-about"))]
 fn draw_index(self,scene:&mut super::SceneRow<'_>,h:i32,ink:u32,index:u8){
  let mut status=[0;14];let (n,len)=super::desktop_capacity::decimal(u64::from(self.read.count_ones()));
  status[..5].copy_from_slice(&[b'1'+index.min(2),b'/',b'3',b' ',b' ']);
  status[5..5+len].copy_from_slice(&n[..len]);status[5+len..10+len].copy_from_slice(b" READ");
  scene.text(42,h-60,&status[..10+len],ink);
 }
 pub(super) fn enabled(self,action:Action)->bool{
  match action{
   Action::Previous=>self.lesson>0,
   Action::Next=>usize::from(self.lesson)+1<LESSONS.len(),
   Action::SkipUnread=>self.read!=ALL,
   Action::Reset=>self.lesson!=0||self.read!=0||self.expanded,
   #[cfg(not(feature="slint-about"))] Action::ConfirmReset=>self.lesson!=0||self.read!=0||self.expanded,
   #[cfg(not(feature="slint-about"))] Action::UndoReset=>self.reset_undo.is_some(),
   _=>true,
  }
 }
 pub(super) fn apply(&mut self,action:Action){
  if !self.enabled(action){return}
  #[cfg(not(feature="slint-about"))] let before=self.snapshot();
  match action{
   Action::Previous=>self.lesson-=1,
   Action::Next=>self.lesson+=1,
   Action::Read=>self.read^=1<<self.lesson,
   Action::SkipUnread=>{
    for delta in 1..=LESSONS.len(){
     let slot=(usize::from(self.lesson)+delta)%LESSONS.len();
     if self.read&(1<<slot)==0{self.lesson=slot as u8;break;}
    }
   },
   #[cfg(feature="slint-about")] Action::Reset=>*self=Self::new(),
   #[cfg(not(feature="slint-about"))] Action::Reset|Action::ConfirmReset=>{
    *self=Self::new();self.reset_undo=Some(before);return;
   },
   #[cfg(not(feature="slint-about"))] Action::UndoReset=>{
    if let Some((lesson,read,expanded))=self.reset_undo.take(){self.lesson=lesson;self.read=read;self.expanded=expanded;}
    return;
   },
   Action::Expand=>self.expanded=!self.expanded,
   #[cfg(not(feature="slint-about"))] Action::Lesson(slot) if usize::from(slot)<LESSONS.len()=>self.lesson=slot,
   _=>{},
  }
  #[cfg(not(feature="slint-about"))] if self.snapshot()!=before{self.reset_undo=None;}
 }
 fn draw(self,scene:&mut super::SceneRow<'_>,h:i32,ink:u32,_large:bool){
  let (title,short,detail)=LESSONS[usize::from(self.lesson)];
  let explanation:&[u8]=if self.expanded{detail}else if self.read==ALL{b"TOUR COMPLETE"}else if self.read&(1<<self.lesson)!=0{b"LESSON MARKED READ"}else{b"LESSON NOT YET READ"};
  #[cfg(not(feature="slint-about"))]
  if _large{
   // Use the available 69 rows above the existing action grid.
   for (offset,label) in [(261,title),(237,short),(214,explanation)]{
    super::dock_quick::fitted_label(scene,42,h-offset,306,label,true,ink);
   }
   self.draw_progress(scene,h-64,32,154,true,ink);
   return;
  }
  #[cfg(feature="slint-about")] let count=self.read.count_ones() as u8;
  #[cfg(feature="slint-about")]
  let status=[b'0'+self.lesson+1,b'/',b'0'+LESSONS.len() as u8,b' ',b' ',b'0'+count,b' ',b'R',b'E',b'A',b'D'];
  scene.text(42,h-250,title,ink);
  scene.text(42,h-231,short,ink);
  scene.text(42,h-212,explanation,ink);
  #[cfg(feature="slint-about")]
  scene.text(42,h-64,&status,ink);
  #[cfg(not(feature="slint-about"))]
  {
   self.draw_progress(scene,h-64,32,162,false,ink);
  }
 }
}
#[cfg(test)]
mod course_tests{
 use super::*;
 #[test]fn tour_position_review_and_reset_are_independent(){
  let mut c=Course::new();assert!(!c.enabled(Action::Previous));
  c.apply(Action::Read);c.apply(Action::SkipUnread);assert_eq!(c.lesson(),1);
  c.apply(Action::Expand);c.apply(Action::Previous);assert!(c.expanded);
  assert_eq!(c.read,1);c.apply(Action::Read);assert_eq!(c.read,0);
  for _ in 0..LESSONS.len(){c.apply(Action::Next);}
  assert_eq!(usize::from(c.lesson())+1,LESSONS.len());assert!(!c.enabled(Action::Next));
  c.apply(Action::Reset);assert_eq!((c.lesson,c.read,c.expanded),(0,0,false));
 }
 #[test]fn every_tour_lesson_can_be_marked_read_and_found_again(){
  let mut c=Course::new();
  assert!(LESSONS.len()<=core::mem::size_of::<ReadMask>()*8);
  for (title,short,detail) in LESSONS{
   for label in [title,short,detail]{assert!(label.len()*12<=312);}
  }
  for i in 0..LESSONS.len(){
   assert_eq!(usize::from(c.lesson()),i);
   c.apply(Action::Read);
   if i+1<LESSONS.len(){c.apply(Action::SkipUnread);}
  }
  assert_eq!(c.read,ALL);
  assert!(!c.enabled(Action::SkipUnread));
  c.apply(Action::Read);
  assert!(c.enabled(Action::SkipUnread));
  c.apply(Action::Previous);
  c.apply(Action::SkipUnread);
  assert_eq!(usize::from(c.lesson())+1,LESSONS.len());
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn tour_reset_confirmation_undo_and_new_progress_are_atomic(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=super::tests::manager();m.frame.width=w;m.frame.height=h;
   m.frame.windows[1].x=290;m.frame.windows[1].y=170;
   m.open_settings();m.settings=Some(SettingsPage::Guide(Page::Course));
   m.help_course.apply(Action::Read);m.help_course.apply(Action::Next);
   m.help_course.apply(Action::Read);m.help_course.apply(Action::Lesson(9));m.help_course.apply(Action::Expand);
   let before=m.help_course.snapshot();let windows=m.frame.windows;
   m.activate_launcher_choice(7);
   assert!(m.settings==Some(SettingsPage::Guide(Page::CourseReset)));assert_eq!(m.help_course.snapshot(),before);
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Guide(Page::CourseReset)));assert_eq!(m.help_course.snapshot(),before);
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.help_course.snapshot(),before);assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));
   m.activate_launcher_choice(7);
   m.control(b"K\t").unwrap();m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.help_course.snapshot(),(0,0,false));assert!(m.help_course.enabled(Action::UndoReset));
   assert!(matches!(m.launcher_choices()[7].1,Help(Action::UndoReset)));
   m.activate_launcher_choice(7);assert_eq!(m.help_course.snapshot(),before);
   assert!(!m.help_course.enabled(Action::UndoReset));
   assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);assert!(m.session.is_none());
   m.activate_launcher_choice(7);m.activate_launcher_choice(1);
   assert!(m.help_course.enabled(Action::UndoReset));
   m.help_course.apply(Action::Previous); // disabled, no new progress
   assert!(m.help_course.enabled(Action::UndoReset));
   m.help_course.apply(Action::Read); // deliberate new progress expires old reset
   assert!(!m.help_course.enabled(Action::UndoReset));assert_eq!(m.help_course.read,1);
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn lesson_index_navigation_preserves_read_marks_and_never_dispatches_demos(){
  let mut m=super::tests::manager();
  m.frame.front=2;
  m.open_settings();
  m.settings=Some(SettingsPage::Guide(Page::Course));
  m.help_course.apply(Action::Read);
  m.help_course.apply(Action::Next);
  m.help_course.apply(Action::Expand);
  let before=m.frame.windows;
  m.activate_launcher_choice(INDEX_OPEN_SLOT);
  assert!(m.settings==Some(SettingsPage::Guide(Page::CourseIndex(0))));
  assert_eq!(m.launcher_focus,Some(1));
  for _ in 0..4{m.control(b"K\t").unwrap();}
  assert_eq!(m.launcher_focus,Some(5));
  m.control(b"K\n").unwrap();
  assert!(m.settings==Some(SettingsPage::Guide(Page::CourseIndex(1))));
  assert_eq!(m.launcher_focus,Some(0));
  m.activate_launcher_choice(7); // Back, not a lesson.
  assert_eq!(m.help_course.lesson(),1);
  assert!(m.help_course.expanded);
  assert_eq!(m.help_course.read,1);
  assert_eq!(m.launcher_focus,Some(INDEX_OPEN_SLOT));
  m.control(b"K\n").unwrap();
  m.activate_launcher_choice(5);
  m.activate_launcher_choice(2); // Direct Notes lesson; no launch.
  assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));
  assert_eq!(m.help_course.lesson(),7);
  assert_eq!(m.help_course.read,1);
  assert!(m.help_course.expanded);
  assert_eq!(m.launcher_focus,Some(INDEX_OPEN_SLOT));
  assert_eq!(m.frame.windows,before);
  assert_eq!(m.front(),2);
  assert!(!m.open_notes);
  assert!(m.session.is_none());
  m.control(b"K\n").unwrap(); // Index resumes on the current lesson.
  assert!(m.settings==Some(SettingsPage::Guide(Page::CourseIndex(1))));
  assert_eq!(m.launcher_focus,Some(2));
  m.control(b"K\t").unwrap();
  m.control(b"K\n").unwrap(); // Select power lesson, do not arm anything.
  assert_eq!(m.help_course.lesson(),8);
  assert!(m.session.is_none());
  assert_eq!(m.help_course.read_label(0),b"READ");
  assert_eq!(m.help_course.read_label(8),b"NEW");
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn index_rows_share_exact_titles_and_reserve_read_status_geometry(){
  let pages=[&INDEX_FIRST[..],&INDEX_SECOND[..],&INDEX_THIRD[..]];
  let mut seen=0;
  for entries in pages{
   for &((x,top,w,h),action,label,_) in entries{
    assert!(x>=32&&x+w<=348&&top<=250&&top-h>=42);
    if let Help(Action::Lesson(slot))=action{
     assert_eq!(label,LESSONS[slot as usize].0);
     assert_eq!(x,32);
     assert_eq!(w,316);
     assert_eq!(h,28);
     assert!(label.len()*12<=252);
     assert_eq!(seen&(1<<slot),0);
     seen|=1<<slot;
    }else{assert!(label.len()*12<=(w-20) as usize);}
   }
   for (i,&((ax,ay,aw,ah),_,_,_)) in entries.iter().enumerate(){
    for &((bx,by,bw,bh),_,_,_) in &entries[i+1..]{
     assert!(ax+aw<=bx||bx+bw<=ax||ay-ah>=by||by-bh>=ay);
    }
   }
  }
  assert_eq!(seen,ALL);
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn lesson_index_renders_complete_titles_and_distinct_read_states(){
  use super::super::{font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h,masks,contrast) in [(640,480,[0xff0000,0xff00,0xff],false),
                                  (1280,800,[0xff,0xff00,0xff0000],true)]{
   let mut m=super::tests::manager();
   m.frame.width=w;m.frame.height=h;
   m.frame.windows[1].x=290;m.frame.windows[1].y=170;
   m.frame.pointer_x=w-30;m.frame.pointer_y=h/2;
   m.open_settings();
   m.access=if contrast{HIGH_CONTRAST|STRONG_FOCUS}else{0};
   let color=|r:u32,g:u32,b:u32|(masks[0]/255)*r|(masks[1]/255)*g|(masks[2]/255)*b;
   let ink=if contrast{color(255,255,255)}else{color(38,53,80)};
   m.help_course.apply(Action::Read);
   for (second,entries) in [(0,&INDEX_FIRST[..]),(1,&INDEX_SECOND[..]),(2,&INDEX_THIRD[..])]{
    m.settings=Some(SettingsPage::Guide(Page::CourseIndex(second)));
    m.launcher_focus=Some(0);
    for &((_,top,_,_),action,label,_) in entries{
     let Help(Action::Lesson(slot))=action else{continue};
     for y in 0..14{
      let mut pixels=vec![0;usize::from(w)];
      m.render_row(h-top as u16+5+y as u16,&mut pixels,masks,|_,_,_|Some(())).unwrap();
      for (x,width,text) in [(42,252,label),(300,48,m.help_course.read_label(slot))]{
       for i in 0..width{
        let col=i/12;let bit=i%12;
        let expected=col<text.len()&&bit<10&&font::glyph(text[col])[y/2]&(1<<(4-bit/2))!=0;
        assert_eq!(pixels[x+i]==ink,expected,"{w} page {second} slot {slot} row {y} pixel {}",x+i);
       }
      }
     }
    }
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn thirteen_lesson_progress_fits_both_viewports_and_adjacent_index(){
  use super::super::{font,HIGH_CONTRAST};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=super::tests::manager();m.frame.width=w;m.frame.height=h;
   m.frame.windows[1].x=290;m.frame.windows[1].y=170;
   m.frame.pointer_x=w-30;m.frame.pointer_y=h/2;
   m.open_settings();m.settings=Some(SettingsPage::Guide(Page::Course));
   for _ in 0..LESSONS.len(){m.help_course.apply(Action::Read);m.help_course.apply(Action::Next);}
   assert_eq!(m.help_course.read,ALL);assert_eq!(m.help_course.lesson(),12);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (page,x,offset,label,span) in [(Page::Course,32,64,b"13/13 13 READ".as_slice(),162),(Page::CourseIndex(1),42,60,b"2/3  13 READ",144),(Page::CourseIndex(2),42,60,b"3/3  13 READ",144)]{
     m.settings=Some(SettingsPage::Guide(page));
     for dy in 0..14{
      let mut row=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{
       let ch=dx/12;let bit=dx%12;
       let expected=ch<label.len()&&bit<10&&font::glyph(label[ch])[dy/2]&(1<<(4-bit/2))!=0;
       assert_eq!(row[x+dx]==ink,expected);
      }
     }
    }
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn new_tour_demos_reuse_safe_routes_and_never_submit_power_or_notes(){
  for lesson in 6..13{
   let mut m=super::tests::manager();
   m.frame.front=2;
   m.open_settings();
   m.settings=Some(SettingsPage::Guide(Page::Course));
   for _ in 0..lesson{m.help_course.apply(Action::Next);}
   let windows=m.frame.windows;
   let before=m.front();
   m.activate_launcher_choice(5);
   match lesson{
    6=>{assert_eq!(m.front(),1);assert!(!m.frame.launcher);},
    7=>{assert!(m.app_search.is_some());assert!(!m.open_notes);assert_eq!(m.front(),before);},
    8=>{assert_eq!(m.session,Some(super::super::SessionPage::Guide));assert_eq!(m.session.unwrap().selected_power(),None);assert_eq!(m.front(),before);},
    9=>{
     assert!(m.settings==Some(SettingsPage::Utilities));assert_eq!(m.front(),before);
     assert!(m.utility_origin==Some(super::super::UtilityOrigin::Tour));
     m.activate_launcher_choice(0);assert!(m.settings==Some(SettingsPage::Calculator));
     m.control(b"U9").unwrap();m.activate_launcher_choice(19);
     assert!(m.settings==Some(SettingsPage::Utilities));assert_eq!(m.launcher_focus,Some(0));
     m.activate_launcher_choice(3);
     assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));assert_eq!(m.launcher_focus,Some(5));
     assert!(m.utility_origin.is_none());
    },
    10=>{
     assert!(m.status_tray.is_open());assert_eq!(m.front(),before);
     m.status_action(super::super::StatusAction::Close);
     assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));assert_eq!(m.launcher_focus,Some(5));
     m.activate_launcher_choice(INDEX_OPEN_SLOT);
     assert!(m.settings==Some(SettingsPage::Guide(Page::CourseIndex(2))));
     assert_eq!(m.launcher_focus,Some(0));
     m.activate_launcher_choice(0);assert_eq!(m.help_course.lesson(),10);
    },
    11=>{
     assert!(m.organizer.page==Some(super::super::OrganizerPage::Home));assert_eq!(m.front(),before);
     m.activate_launcher_choice(11);assert!(m.organizer.page==Some(super::super::OrganizerPage::PairFit));
     m.activate_launcher_choice(0);
     assert!(m.organizer.placement_preview.is_some());assert_eq!(m.frame.windows,windows);
     m.activate_launcher_choice(4);assert!(m.organizer.placement_preview.is_none());
     m.activate_launcher_choice(7);
     assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));assert_eq!(m.launcher_focus,Some(5));
     m.activate_launcher_choice(INDEX_OPEN_SLOT);
     assert!(m.settings==Some(SettingsPage::Guide(Page::CourseIndex(2))));assert_eq!(m.launcher_focus,Some(1));
     m.activate_launcher_choice(1);assert_eq!(m.help_course.lesson(),11);
    },
    12=>{
     assert_eq!(m.organizer.page,Some(super::super::OrganizerPage::Visibility));
     assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),before);
     m.activate_launcher_choice(5); // Direct practice return to same lesson.
     assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));
     assert_eq!(m.launcher_focus,Some(5));
     m.activate_launcher_choice(INDEX_OPEN_SLOT);
     assert!(m.settings==Some(SettingsPage::Guide(Page::CourseIndex(2))));
     assert_eq!(m.launcher_focus,Some(2));m.activate_launcher_choice(2);
    },
    _=>unreachable!(),
   }
   assert_eq!(m.frame.windows,windows);
   assert!(!m.open_notes);
   assert_eq!(m.help_course.lesson(),lesson);
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn launcher_practice_return_is_explicit_and_never_launches_an_app(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=super::tests::manager();m.frame.width=w;m.frame.height=h;m.frame.windows[1].x=290;m.frame.windows[1].y=170;
   m.open_settings();m.settings=Some(SettingsPage::Guide(Page::Course));
   m.help_course.apply(Action::Expand);let before=m.help_course.snapshot();let windows=m.frame.windows;
   m.activate_launcher_choice(5);assert!(m.tour_apps_return);assert_eq!(m.launcher_mode(),1);
   assert!(matches!(m.launcher_choices()[5].1,Help(Action::AppsTourBack)));
   // Keyboard cycles to the dedicated safe exit without opening anything.
   m.control(b"K\x10").unwrap();assert_eq!(m.launcher_focus,Some(5));
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));
   assert_eq!(m.launcher_focus,Some(5));assert_eq!(m.help_course.snapshot(),before);assert_eq!(m.frame.windows,windows);
   m.activate_launcher_choice(5);
   for down in [1,0]{let x=80u16;let y=h-200;m.control(&[b'M',x as u8,(x>>8)as u8,y as u8,(y>>8)as u8,down]).unwrap();}
   assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));assert_eq!(m.help_course.snapshot(),before);
   m.activate_launcher_choice(5);m.control(b"Ka").unwrap();assert!(!m.tour_apps_return);
   m.control(b"Ka").unwrap();assert_eq!(m.launcher_choices().len(),5);
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn guided_appearance_return_keeps_explicit_theme_and_never_marks_tour_read(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=super::tests::manager();m.frame.width=w;m.frame.height=h;m.frame.windows[1].x=290;m.frame.windows[1].y=170;
   m.open_settings();m.settings=Some(SettingsPage::Guide(Page::Course));
   m.help_course.apply(Action::Lesson(3));m.help_course.apply(Action::Expand);
   let before=m.help_course.snapshot();let windows=m.frame.windows;let theme=m.theme;
   m.activate_launcher_choice(5);assert!(m.tour_appearance_return);assert!(m.appearance_entry_theme==Some(theme));
   m.activate_launcher_choice(8);assert!(m.theme==super::super::CrystalDark);
   m.activate_launcher_choice(9);assert!(m.studio.is_some());
   // Discard the private Studio preview, not the explicitly selected theme.
   m.close_studio();assert!(m.tour_appearance_return);m.activate_launcher_choice(0);
   assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));assert_eq!(m.launcher_focus,Some(5));
   assert_eq!(m.help_course.snapshot(),before);assert_eq!(m.frame.windows,windows);assert!(m.theme==super::super::CrystalDark);
   m.activate_launcher_choice(5);m.control(b"Ka").unwrap();assert!(!m.tour_appearance_return);
   m.control(b"Ka").unwrap();
   let index=m.launcher_choices().iter().position(|entry|matches!(entry.1,LauncherAction::Appearance)).unwrap();
   m.activate_launcher_choice(index);assert!(m.appearance_entry_theme.is_some());m.activate_launcher_choice(0);assert!(m.settings.is_none());
  }
 }
 #[cfg(not(feature="slint-about"))]
 #[test]fn guided_settings_return_preserves_progress_and_enlarged_lesson_content(){
  use super::super::{font,HIGH_CONTRAST,STRONG_FOCUS,desktop_accessibility_extra as aids};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=super::tests::manager();m.frame.width=w;m.frame.height=h;
   m.frame.windows[1].x=290;m.frame.windows[1].y=170;
   m.frame.pointer_x=w-30;m.frame.pointer_y=h/2;
   m.open_settings();m.settings=Some(SettingsPage::Guide(Page::Course));
   m.help_course.apply(Action::Read);m.help_course.apply(Action::Expand);
   m.access_tools.apply(aids::LARGE_LABELS,&mut m.launcher_focus);
   // Every full title, explanation and progress field remains visible with
   // both live palettes; derive the expected pixels independently.
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
    m.access=access;
    for (slot,&(title,short,detail)) in LESSONS.iter().enumerate(){
     m.help_course.apply(Action::Lesson(slot as u8));
     let progress=format!("{}/13 1 READ",slot+1);
     for (off,label,span,x) in [(261,title,306,42),(237,short,306,42),(214,detail,306,42),(64,progress.as_bytes(),154,32)]{
      let scale=if label.len()*18<=span{3}else{2};
      let pitch=if label.len()*scale*6<=span{scale*6}else{scale*5+1};
      assert!((label.len()-1)*pitch+5*scale<=span);
      for dy in 0..21{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..span{
        let(col,bit)=(dx/pitch,dx%pitch);
        let lit=col<label.len()&&bit<scale*5&&font::glyph(label[col])[dy/3]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[x+dx]==ink,lit,"{w} {access} lesson {slot} line {off} {dx},{dy}");
       }
      }
     }
    }
   }
   let click=|m:&mut super::super::Manager,x:u16,y:u16|{for down in [1,0]{m.control(&[b'M',x as u8,(x>>8)as u8,y as u8,(y>>8)as u8,down]).unwrap();}};
   // Display demo uses the real screen-check child and its original Back.
   m.help_course.apply(Action::Lesson(4));let before=m.help_course.snapshot();let windows=m.frame.windows;
   click(&mut m,270,h-115);assert!(m.settings==Some(SettingsPage::Display));
   m.activate_launcher_choice(super::super::screen_check::DISPLAY_ENTRY_INDEX);assert!(matches!(m.settings,Some(SettingsPage::ScreenCheck(_))));
   click(&mut m,65,h-86);assert!(m.settings==Some(SettingsPage::Display));
   click(&mut m,82,h-88);assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));
   assert_eq!(m.launcher_focus,Some(5));assert_eq!(m.help_course.snapshot(),before);assert_eq!(m.frame.windows,windows);
   // Access demo permits an explicit change, then returns to the very same lesson.
   m.help_course.apply(Action::Lesson(5));let before=m.help_course.snapshot();
   m.launcher_focus=Some(5);m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Accessibility));
   click(&mut m,100,h-160);assert_eq!(m.access&HIGH_CONTRAST,0);
   m.launcher_focus=Some(5);m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));assert_eq!(m.help_course.snapshot(),before);
   assert_eq!(m.launcher_focus,Some(5));assert!(m.tour_settings_return.is_none());
   // Closing abandons the return route, not session progress. Normal
   // Settings Back retains its normal destination after reopening.
   m.activate_launcher_choice(5);assert!(m.tour_settings_return.is_some());m.control(b"Ka").unwrap();
   assert!(m.tour_settings_return.is_none());m.open_settings();m.settings=Some(SettingsPage::Accessibility);
   m.activate_launcher_choice(5);assert!(m.settings==Some(SettingsPage::Home));assert_eq!(m.help_course.snapshot(),before);
  }
 }

 #[cfg(not(feature="slint-about"))]
 #[test]fn tour_power_practice_can_only_return_to_its_lesson_not_power_menu(){
  use super::super::{SessionPage,session_panel::Topic,HIGH_CONTRAST,font,desktop_accessibility_extra::LARGE_LABELS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=super::tests::manager();m.frame.width=w;m.frame.height=h;m.frame.windows[1].x=290;m.frame.windows[1].y=170;m.frame.pointer_x=w-30;m.frame.pointer_y=h/2;
   let click=|m:&mut super::super::Manager,x:u16,y:u16|{for down in[1,0]{m.control(&[b'M',x as u8,(x>>8)as u8,y as u8,(y>>8)as u8,down]).unwrap();}};
   m.open_settings();m.settings=Some(SettingsPage::Guide(Page::Course));m.help_course.apply(Action::Lesson(8));
   m.help_course.apply(Action::Read);m.help_course.apply(Action::Expand);
   let before=m.help_course.snapshot();let windows=m.frame.windows;let front=m.front();
   for large in [false,true]{
    if large{m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);}
    m.launcher_focus=Some(5);m.control(b"K\n").unwrap();
    assert!(m.tour_session_return);assert_eq!(m.session,Some(SessionPage::Guide));
    let [a,b]=(w-30).to_le_bytes();let [c,d]=(h/2).to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    for access in [0,HIGH_CONTRAST]{
     m.access=access;
     let ink=if access==0{0x263550}else{0xffffff};
     let x=42usize;let top=usize::from(h)-230+if large{4}else{9};let scale=if large{3}else{2};
     let text=b"BACK TO TOUR";let pitch=6*scale;
     for dy in 0..7*scale{
      let mut row=vec![0;w as usize];m.render_row((top+dy)as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..text.len()*pitch{
       let i=dx/pitch;let local=dx%pitch;
       let lit=local<5*scale&&font::glyph(text[i])[dy/scale]&(1<<(4-local/scale))!=0;
       assert_eq!(row[x+dx]==ink,lit,"{w} {large} {access} {dx},{dy}");
      }
     }
    }
    click(&mut m,180,h-80);assert_eq!(m.session,Some(SessionPage::Topic(Topic::Input)));
    for key in [b'y',b'p']{m.control(&[b'V',key]).unwrap();}
    assert_eq!(m.session,Some(SessionPage::Topic(Topic::Input)));
    m.control(&[b'V',8]).unwrap();assert_eq!(m.session,Some(SessionPage::Guide));
    if large{m.control(&[b'V',8]).unwrap();}else{click(&mut m,100,h-215);}
    assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));assert!(m.session.is_none());
    assert!(!m.tour_session_return);assert_eq!(m.launcher_focus,Some(5));
    assert_eq!(m.help_course.snapshot(),before);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);
   }
   m.activate_launcher_choice(5);m.control(b"Ka").unwrap();assert!(!m.tour_session_return);
   m.open_session();m.activate_launcher_choice(4);m.activate_launcher_choice(0);
   assert_eq!(m.session,Some(SessionPage::Menu));
  }
 }

 #[cfg(not(feature="slint-about"))]
 #[test]fn tour_search_practice_has_an_explicit_outer_return_without_launching(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=super::tests::manager();m.frame.width=w;m.frame.height=h;
   m.frame.windows[1].x=290;m.frame.windows[1].y=170;
   m.frame.pointer_x=w-30;m.frame.pointer_y=h/2;
   let click=|m:&mut super::super::Manager,x:u16,y:u16|{for down in [1,0]{m.control(&[b'M',x as u8,(x>>8)as u8,y as u8,(y>>8)as u8,down]).unwrap();}};
   m.open_settings();m.settings=Some(SettingsPage::Guide(Page::Course));
   m.help_course.apply(Action::Read);m.help_course.apply(Action::Expand);
   for lesson in [1,2,7]{
    m.help_course.apply(Action::Lesson(lesson));let before=m.help_course.snapshot();let windows=m.frame.windows;let front=m.front();let recent=m.recent_commands;
    m.launcher_focus=Some(5);m.control(b"K\n").unwrap();assert!(m.tour_search_return);
    assert!(m.app_search.is_some());assert!(m.settings.is_none());
    if lesson==2{
     assert!(m.command_palette().is_some());
     for &letter in b"help"{m.control(&[b'Q',letter]).unwrap();}
     click(&mut m,285,h-57);click(&mut m,100,h-208);
     assert!(m.command_preview().is_some());assert_eq!(m.recent_commands,recent);
     click(&mut m,100,h-80);assert!(m.command_palette().is_some());
     click(&mut m,100,h-273);assert!(m.command_palette().is_none());
     assert!(m.tour_search_return);assert!(m.app_search.is_some());
    }else{
     for &letter in b"notes"{m.control(&[b'Q',letter]).unwrap();}
     assert!(!m.open_notes);
     if lesson==1{
      use super::super::{font,HIGH_CONTRAST,desktop_accessibility_extra::LARGE_LABELS};
      let [x1,x2]=(w-30).to_le_bytes();let [y1,y2]=(h/2).to_le_bytes();
      m.control(&[b'M',x1,x2,y1,y2,0]).unwrap();
      for (large,off,scale,vertical) in [(false,205,2,2),(true,209,2,3)]{
       if large{m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);}
       for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
        m.access=access;
        for dy in 0..7*vertical{
         let mut row=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
         for dx in 0..scale*6*4{
          let (i,bit)=(dx/(scale*6),dx%(scale*6));
          let lit=bit<scale*5&&font::glyph(b"TOUR"[i])[dy/vertical]&(1<<(4-bit/scale))!=0;
          assert_eq!(row[42+dx]==ink,lit,"{w} {large} {access} {dx},{dy}");
         }
        }
       }
      }
      m.access=0;m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);
     }
    }
    // Either the ordinary Back pointer region or keyboard focus returns.
    if lesson==7{
     m.launcher_focus=Some(0);m.control(b"K\n").unwrap();
    }else{click(&mut m,100,h-200);}
    assert!(m.settings==Some(SettingsPage::Guide(Page::Course)));assert_eq!(m.launcher_focus,Some(5));
    assert!(!m.tour_search_return);assert!(m.app_search.is_none());assert_eq!(m.help_course.snapshot(),before);
    assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);assert!(!m.open_notes);assert_eq!(m.recent_commands,recent);
   }
   // Dismissal removes the temporary return route; normal Apps Search
   // subsequently navigates back to Apps rather than the Tour.
   m.help_course.apply(Action::Lesson(1));m.activate_launcher_choice(5);assert!(m.tour_search_return);
   m.control(b"Ka").unwrap();assert!(!m.tour_search_return);
   m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();click(&mut m,100,h-200);
   assert!(m.app_search.is_none());assert!(m.settings.is_none());assert!(m.frame.launcher);
  }
 }

}
