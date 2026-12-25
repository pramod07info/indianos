//! Optional native desktop status tray; only compositor-owned facts enter it.
use super::{SceneRow, WindowFrame};

#[derive(Clone,Copy)]
pub(super) struct Snapshot {
 pub width:u16,pub height:u16,pub front:u8,pub windows:[WindowFrame;2],
 pub tiled:bool,pub pointer:(u16,u16),pub primary:bool,
 pub large_pointer:bool,pub mono_pointer:bool,pub contrast:bool,pub palette:&'static [u8],
 pub aids:u16,pub large_labels:bool,pub focus_outline:bool,pub cool_focus:bool,
}
#[derive(Clone,Copy,PartialEq,Eq,Default)]
pub(super) enum Pin{#[default] Active,Layout,Pointer,WorkArea,Visible,Palette,Resolution}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Page{Overview,Windows,Display,Input,Pins,Diagnostics,Geometry,Visual,Bounds,Checkpoint,CompareWindows,CompareDisplay,CompareVisual}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Action{Open(Page),Back,Freeze,Resume,SetPin(Pin),ResetPin,CaptureCheckpoint,ClearCheckpoint,Close}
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
const DETAIL:[Button;3]=[
 Button{label:b"BACK",action:Action::Back},
 Button{label:b"HOLD SNAPSHOT",action:Action::Freeze},
 Button{label:b"CLOSE",action:Action::Close},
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
const CHECKPOINT:[Button;6]=[
 Button{label:b"BACK",action:Action::Back},
 Button{label:b"SET CHECKPOINT",action:Action::CaptureCheckpoint},
 Button{label:b"COMPARE WINDOWS",action:Action::Open(Page::CompareWindows)},
 Button{label:b"COMPARE DISPLAY",action:Action::Open(Page::CompareDisplay)},
 Button{label:b"COMPARE VISUAL",action:Action::Open(Page::CompareVisual)},
 Button{label:b"CLEAR CHECKPT",action:Action::ClearCheckpoint},
];
const COMPARE:[Button;2]=[
 Button{label:b"BACK",action:Action::Back},
 Button{label:b"CLOSE",action:Action::Close},
];

#[derive(Clone,Default)]
pub(super) struct Tray {
 page:Option<Page>,
 focus:Option<usize>,
 frozen:Option<Snapshot>,
 checkpoint:Option<Snapshot>,
 pin:Pin,
}
const WIDTH:i32=420;
const HEIGHT:i32=322;
const TOP:i32=55;
pub(super) const BAR_READOUT_WIDTH:i32=205;

impl Tray{
 pub fn is_open(&self)->bool{self.page.is_some()}
 pub fn open(&mut self){self.page=Some(Page::Overview);self.focus=None;self.frozen=None;}
 pub fn close(&mut self){self.page=None;self.focus=None;self.frozen=None;}
 fn left(width:u16)->i32{i32::from(width)-WIDTH-14}
 pub fn bar_hit(width:u16,x:u16,y:u16)->bool{
  i32::from(x)>=i32::from(width)-BAR_READOUT_WIDTH&&y<47
 }
 pub fn panel_hit(width:u16,x:u16,y:u16)->bool{
  let left=Self::left(width);
  (left..left+WIDTH).contains(&i32::from(x))&&(TOP..TOP+HEIGHT).contains(&i32::from(y))
 }
 fn controls(&self)->&'static [Button]{
  match self.page{Some(Page::Overview)=>&HOME,Some(Page::Pins)=>&PINS,Some(Page::Diagnostics)=>&DIAGNOSTICS,Some(Page::Checkpoint)=>&CHECKPOINT,Some(Page::CompareWindows|Page::CompareDisplay|Page::CompareVisual)=>&COMPARE,Some(_)=>&DETAIL,None=>&[]}
 }
 fn button_action(&self,button:Button)->Action{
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
   Action::Open(page)=>{self.page=Some(page);self.focus=None;},
   Action::Back=>{
    let prior=self.page;
    self.page=Some(match prior{
     Some(Page::Geometry|Page::Visual|Page::Bounds|Page::Checkpoint)=>Page::Diagnostics,
     Some(Page::CompareWindows|Page::CompareDisplay|Page::CompareVisual)=>Page::Checkpoint,
     _=>Page::Overview,
    });
    self.focus=self.controls().iter().position(|b|match b.action{Action::Open(page)=>prior==Some(page),_=>false});
   },
   Action::Freeze=>{self.frozen=Some(live);},
   Action::Resume=>{self.frozen=None;},
   Action::SetPin(pin)=>self.pin=pin,
   Action::ResetPin=>self.pin=Pin::Active,
   Action::CaptureCheckpoint=>self.checkpoint=Some(live),
   Action::ClearCheckpoint=>self.checkpoint=None,
   Action::Close=>self.close(),
  }
 }
 pub fn readout(&self,live:Snapshot)->Line{
  let mut line=Line::new();
  match self.pin{
   Pin::Active=>line.push(if live.front==1{b"FILES ACTIVE"}else{b"TERMINAL ACTIVE"}),
   Pin::Layout=>line.push(if live.tiled{b"TILED LAYOUT"}else{b"FLOATING LAYOUT"}),
   Pin::Pointer=>{line.push(b"XY ");line.pair(live.pointer,b" ");},
   Pin::WorkArea=>{line.push(b"AREA ");line.pair((live.width,live.height.saturating_sub(90)),b" X ");},
   Pin::Visible=>{line.number(live.visible());line.push(b" VISIBLE");},
   Pin::Palette=>line.push(live.palette),
   Pin::Resolution=>line.pair((live.width,live.height),b" X "),
  }
  line
 }
 pub fn render(&self,row:&mut SceneRow<'_>,live:Snapshot,colors:[u32;8]){
  let Some(page)=self.page else{return;};
  let [shell,line,title,ink,button,white,accent,outline]=colors;
  let shown=self.frozen.unwrap_or(live);
  let left=Self::left(live.width);
  row.fill(left,TOP,WIDTH,HEIGHT,line);
  row.fill(left+1,TOP+1,WIDTH-2,HEIGHT-2,shell);
  row.fill(left+9,TOP+10,WIDTH-18,31,title);
  let title:&[u8]=match page{
   Page::Overview=>b"DESKTOP STATUS",Page::Windows=>b"WINDOW DETAILS",
   Page::Display=>b"DISPLAY STATUS",Page::Input=>b"INPUT STATUS",Page::Pins=>b"PIN A READOUT",
   Page::Diagnostics=>b"STATUS DIAGNOSTICS",Page::Geometry=>b"DISPLAY EDGES",
   Page::Visual=>b"VISUAL AIDS",Page::Bounds=>b"WINDOW EDGES",
   Page::Checkpoint=>b"DESKTOP CHECKPOINT",Page::CompareWindows=>b"COMPARE WINDOWS",
   Page::CompareDisplay=>b"COMPARE DISPLAY",Page::CompareVisual=>b"COMPARE VISUAL",
  };
  row.text(left+16,TOP+18,title,ink);
  let comparison=matches!(page,Page::Checkpoint|Page::CompareWindows|Page::CompareDisplay|Page::CompareVisual);
  row.text(left+326,TOP+18,if !comparison&&self.frozen.is_some(){b"HELD"}else{b"LIVE"},ink);
  let lines=if comparison{checkpoint_details(page,self.checkpoint,live)}else{details(page,shown,self.pin)};
  for (i,l) in lines.iter().enumerate(){
   row.text(left+16,TOP+55+i as i32*23,l.bytes(),ink);
  }
  for (i,b) in self.controls().iter().copied().enumerate(){
   let (bx,by)=Self::button_origin(i);
   let active=matches!(b.action,Action::SetPin(pin) if pin==self.pin);
   row.fill(left+bx,by,194,30,if active{button}else{line});
   let label:&[u8]=match self.button_action(b){
    Action::Resume=>b"RESUME LIVE",
    Action::CaptureCheckpoint if self.checkpoint.is_some()=>b"REPLACE CHECKPT",
    _=>b.label,
   };
   row.text(left+bx+8,by+8,label,if active{white}else{ink});
   if self.focus==Some(i){
    row.fill(left+bx,by,194,3,accent);row.fill(left+bx,by+3,194,2,outline);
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
   rows[3].push(b"TAB OR ARROWS  ENTER SELECT");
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
  Page::Pins=>{
   rows[0].push(b"TOP BAR SHOWS LIVE DATA");
   rows[1].push(b"CURRENT PIN  ");rows[1].push(match pin{
    Pin::Active=>b"ACTIVE APP",Pin::Layout=>b"LAYOUT",Pin::Pointer=>b"POINTER",
    Pin::WorkArea=>b"WORK AREA",Pin::Visible=>b"WINDOW COUNT",
    Pin::Palette=>b"PALETTE",Pin::Resolution=>b"RESOLUTION",
   });
   rows[2].push(b"PINS LAST FOR THIS SESSION");
  },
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

// A checkpoint is an explicit session reference, independent of the transient Hold
// view. Pointer motion/button state is deliberately excluded from comparisons.
fn window_geometry_equal(a:WindowFrame,b:WindowFrame)->bool{
 a.x==b.x&&a.y==b.y&&a.width==b.width&&a.height==b.height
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
   aids:0,large_labels:false,focus_outline:false,cool_focus:false,windows:[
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
 #[test]fn hit_navigation_wrap_and_return_restore_the_correct_entry(){
  let mut t=Tray::default();let s=snapshot();
  assert!(Tray::bar_hit(640,450,18));
  assert!(!Tray::bar_hit(640,450,48));assert!(!Tray::bar_hit(640,300,18));
  t.open();t.advance(true);assert!(t.focused()==Some(Action::Open(Page::Diagnostics)));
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

}
