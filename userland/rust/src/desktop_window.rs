//! Window policy owned by the isolated ring-3 compositor, never by an app.
#[path="../../../rust/kernel_core/src/gui_protocol.rs"]
mod wire;
use wire::{DesktopFrame,WindowFrame};

const TITLE_ACTION_RIGHT: i32 = 30;
const TITLE_ACTION_TOP: i32 = 8;
const TITLE_ACTION_SIZE: i32 = 18;
const TERMINAL_TILE_RIGHT: i32 = 54;
const TILE_MIN_WIDTH: u16 = 720;
const TILE_GAP: u16 = 12;

fn title_action(window:WindowFrame,right:i32)->(i32,i32){
 (i32::from(window.x)+i32::from(window.width)-right,i32::from(window.y)+TITLE_ACTION_TOP)
}

fn title_action_hit(window:WindowFrame,right:i32,x:u16,y:u16)->bool{
 let (left,top)=title_action(window,right);
 (left..left+TITLE_ACTION_SIZE).contains(&i32::from(x))&&
 (top..top+TITLE_ACTION_SIZE).contains(&i32::from(y))
}

fn tile_action_right(slot:usize)->i32{
 if slot==0{TITLE_ACTION_RIGHT}else{TERMINAL_TILE_RIGHT}
}

fn tile_layout(frame:&DesktopFrame)->Option<[WindowFrame;2]>{
 if frame.width<TILE_MIN_WIDTH{return None;}
 let [files,terminal]=frame.windows;
 // The broker pins each app's client extents. Tiling only repositions
 // existing windows; changing size would invalidate their live surfaces.
 let group=files.width.checked_add(terminal.width)?.checked_add(TILE_GAP)?;
 let left=frame.width.checked_sub(group)?/2;
 let y=48+TILE_GAP;
 if files.height.max(terminal.height)>frame.height.checked_sub(y+42)?{return None;}
 Some([
  WindowFrame{x:left,y,minimized:false,..files},
  WindowFrame{x:left+files.width+TILE_GAP,y,minimized:false,..terminal},
 ])
}

#[derive(Clone,Copy)]
struct LayoutSnapshot{
 windows:[WindowFrame;2],
 front:u8,
}

const DOCK_TOP: i32 = 34;
const DOCK_HEIGHT: i32 = 25;
const DOCK_LAUNCHER: (i32, i32) = (20, 90);
const DOCK_APPS: [(i32, i32, &[u8]); 2] = [(120, 122, b"1 FILES"), (252, 150, b"2 TERMINAL")];

// Launcher bounds are shared by the pointer hit map and renderer.
type LauncherRect = (i32, i32, i32, i32);
const LAUNCHER_PANEL: LauncherRect = (20, 225, 340, 183);
const APPEARANCE_PANEL: LauncherRect = (20, 299, 340, 257);
const SEARCH_PANEL: LauncherRect = (20, 262, 340, 220);
const SEARCH_ENTRY: LauncherRect = (226, 214, 122, 27);
const SETTINGS_ENTRY: LauncherRect = (181, 214, 41, 27);
const SETTINGS_DOCK: LauncherRect = (412, DOCK_TOP, 110, DOCK_HEIGHT);
const SETTINGS_PANEL: LauncherRect = (20, 299, 340, 257);
const ORGANIZER_DOCK: LauncherRect = (582, DOCK_TOP, 50, DOCK_HEIGHT);
const ORGANIZER_PANEL: LauncherRect = (20, 316, 604, 274);

#[derive(Clone,Copy,PartialEq,Eq, Debug)]
enum OrganizerPage { Home, Placement, Memory }
#[derive(Clone,Copy)]
enum Organize { Target(usize), Page(OrganizerPage), Place(u16,u16), Cascade, Swap,
 Reveal, Save, Apply, Forget, Undo, Redo, Close, Return }
type Positions = [(u16,u16);2];

/// Organizer history covers positions only; app focus, visibility and extents
/// stay owned by the existing desktop protocol and are never replayed.
#[derive(Clone,Default)]
struct WindowOrganizer {
 page: Option<OrganizerPage>,
 target: usize,
 from_settings: bool,
 observed: Option<Positions>,
 undo: Option<Positions>,
 redo: Option<Positions>,
 saved: Option<Positions>,
 message: &'static [u8],
}

impl WindowOrganizer {
 fn positions(frame:&DesktopFrame)->Positions{frame.windows.map(|w|(w.x,w.y))}
 fn synchronize(&mut self,frame:&DesktopFrame){
  let now=Self::positions(frame);
  if self.observed!=Some(now){
   self.undo=None;self.redo=None;self.observed=Some(now);
  }
 }
 fn apply_positions(frame:&mut DesktopFrame,positions:Positions){
  for (w,(x,y)) in frame.windows.iter_mut().zip(positions){
   w.x=x.min(frame.width-w.width);
   w.y=y.clamp(48,frame.height-42-w.height);
  }
 }
 fn replace(&mut self,frame:&mut DesktopFrame,positions:Positions){
  let before=Self::positions(frame);
  Self::apply_positions(frame,positions);
  let after=Self::positions(frame);
  if before!=after{
   self.undo=Some(before);self.redo=None;self.observed=Some(after);
   self.message=b"WINDOW POSITIONS UPDATED";
  }else{self.message=b"ALREADY IN POSITION";}
 }
 fn enabled(&self,op:Organize,frame:&DesktopFrame,tiled:bool)->bool{
  match op{
   Organize::Target(_)|Organize::Page(_)|Organize::Close=>true,
   Organize::Return=>self.from_settings||self.page!=Some(OrganizerPage::Home),
   Organize::Reveal=>!tiled&&frame.windows.iter().any(|w|w.minimized),
   Organize::Place(..)|Organize::Cascade|Organize::Swap|Organize::Save=>!tiled,
   Organize::Apply=>!tiled&&self.saved.is_some(),
   Organize::Forget=>self.saved.is_some(),
   Organize::Undo=>!tiled&&self.undo.is_some()&&self.observed==Some(Self::positions(frame)),
   Organize::Redo=>!tiled&&self.redo.is_some()&&self.observed==Some(Self::positions(frame)),
  }
 }
 fn act(&mut self,op:Organize,frame:&mut DesktopFrame){
  use self::Organize::*;
  self.synchronize(frame);
  let before=Self::positions(frame);
  match op{
   Target(slot)=>{self.target=slot;self.message=b"";},
   Place(horizontal,vertical)=>{
    let w=frame.windows[self.target];
    let x=((u32::from(frame.width-w.width)*u32::from(horizontal))/2) as u16;
    let y=48+((u32::from(frame.height-90-w.height)*u32::from(vertical))/2) as u16;
    let mut next=before;next[self.target]=(x,y);
    self.replace(frame,next);
   },
   Cascade=>{
    let x=(frame.width-frame.windows[0].width)/4;
    let y=48+(frame.height-90-frame.windows[0].height)/4;
    self.replace(frame,[(x,y),(x+32,y+32)]);
   },
   Swap=>self.replace(frame,[before[1],before[0]]),
   Reveal=>{for w in &mut frame.windows{w.minimized=false;}self.message=b"BOTH WINDOWS VISIBLE";},
   Save=>{self.saved=Some(before);self.message=b"POSITIONS SAVED FOR SESSION";},
   Apply=>{if let Some(saved)=self.saved{self.replace(frame,saved);}},
   Forget=>{self.saved=None;self.message=b"SAVED POSITIONS CLEARED";},
   Undo=>{if let Some(previous)=self.undo.take(){
    Self::apply_positions(frame,previous);self.redo=Some(before);
    self.observed=Some(Self::positions(frame));self.message=b"PREVIOUS POSITIONS RESTORED";
   }},
   Redo=>{if let Some(next)=self.redo.take(){
    Self::apply_positions(frame,next);self.undo=Some(before);
    self.observed=Some(Self::positions(frame));self.message=b"WINDOW POSITIONS REAPPLIED";
   }},
   Page(_)|Close|Return=>{},
  }
 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsPage { Home, Accessibility, Display, Shortcuts }
#[derive(Clone,Copy,PartialEq,Eq)]
enum ShellTheme{CrystalLight,CrystalDark,MinimalPearl,AuroraNature,PrismNight,WorkgridFocus}
use self::ShellTheme::{CrystalLight,CrystalDark,MinimalPearl,AuroraNature,PrismNight,WorkgridFocus};

type Rgb = (u32,u32,u32);
struct ShellPalette{
 top:Rgb,bottom:Rgb,shell:Rgb,dock:Rgb,title:Rgb,unfocused:Rgb,line:Rgb,
 shadow:Rgb,ink:Rgb,button:Rgb,highlight:Rgb,
}

impl ShellTheme{
 fn palette(self)->ShellPalette{
  match self{
   CrystalDark=>ShellPalette{
    top:(13,21,42),bottom:(27,38,68),shell:(20,30,52),dock:(28,39,66),title:(47,62,100),
    unfocused:(35,47,75),line:(88,111,151),shadow:(83,101,141),ink:(236,246,255),
    button:(57,80,153),highlight:(82,105,153),
   },
   CrystalLight=>ShellPalette{
    top:(219,231,252),bottom:(246,233,248),shell:(247,249,255),dock:(236,241,253),title:(215,224,255),
    unfocused:(232,237,248),line:(155,171,204),shadow:(176,186,218),ink:(38,53,80),
    button:(83,65,145),highlight:(255,255,255),
   },
   AuroraNature=>ShellPalette{
    top:(207,237,223),bottom:(249,228,188),shell:(237,252,243),dock:(226,245,233),title:(208,236,223),
    unfocused:(232,243,227),line:(102,150,132),shadow:(132,171,153),ink:(23,57,46),
    button:(36,102,80),highlight:(255,255,255),
   },
   PrismNight=>ShellPalette{
    top:(33,24,63),bottom:(60,30,110),shell:(30,24,48),dock:(39,30,61),title:(54,43,87),
    unfocused:(44,36,67),line:(113,95,159),shadow:(92,75,130),ink:(249,242,255),
    button:(102,65,157),highlight:(224,201,255),
   },
   WorkgridFocus=>ShellPalette{
    top:(38,49,54),bottom:(53,66,70),shell:(25,34,38),dock:(31,42,46),title:(46,62,68),
    unfocused:(38,49,54),line:(97,125,132),shadow:(75,99,107),ink:(242,249,248),
    button:(32,101,104),highlight:(175,239,225),
   },
   MinimalPearl=>ShellPalette{
    top:(244,240,230),bottom:(226,218,203),shell:(255,253,247),dock:(246,241,230),title:(238,229,210),
    unfocused:(245,239,225),line:(167,151,122),shadow:(199,183,150),ink:(61,49,32),
    button:(106,77,44),highlight:(255,255,255),
   },
  }
 }
}


#[derive(Clone,Copy)]
enum LauncherAction{Focus(u8),Appearance,Theme(ShellTheme),Back,Revert,Reset,SearchBack,SearchClear,Settings(SettingsPage),SettingsBack,SettingsClose,
 Setting(u8),ResetAccess,WindowLayout,CenterWindow,ShowTerminal,
 OpenOrganizer, OrganizerAction(Organize)}
use self::LauncherAction::{Focus,Appearance,Theme,Back,Revert,Reset,SearchBack,SearchClear};

type LauncherChoice = (LauncherRect, LauncherAction, &'static [u8], &'static [u8]);
use self::LauncherAction::{OpenOrganizer,OrganizerAction};
const ORGANIZER_HOME:[LauncherChoice;9]=[
 ((32,270,180,32),OrganizerAction(Organize::Target(0)),b"TARGET FILES",b"FILES SELECTED"),
 ((224,270,180,32),OrganizerAction(Organize::Target(1)),b"TARGET TERMINAL",b"TERM SELECTED"),
 ((416,270,196,32),OrganizerAction(Organize::Page(OrganizerPage::Placement)),b"PLACE WINDOW",b""),
 ((32,233,180,32),OrganizerAction(Organize::Swap),b"SWAP POSITIONS",b""),
 ((224,233,180,32),OrganizerAction(Organize::Cascade),b"CASCADE",b""),
 ((416,233,196,32),OrganizerAction(Organize::Page(OrganizerPage::Memory)),b"LAYOUT MEMORY",b""),
 ((32,196,180,32),OrganizerAction(Organize::Reveal),b"SHOW BOTH",b""),
 ((224,196,180,32),OrganizerAction(Organize::Close),b"CLOSE",b""),
 ((416,196,196,32),OrganizerAction(Organize::Return),b"BACK TO SETTINGS",b""),
];
const ORGANIZER_PLACE:[LauncherChoice;9]=[
 ((32,270,180,32),OrganizerAction(Organize::Place(0,0)),b"TOP LEFT",b""),
 ((224,270,180,32),OrganizerAction(Organize::Place(1,0)),b"TOP EDGE",b""),
 ((416,270,196,32),OrganizerAction(Organize::Place(2,0)),b"TOP RIGHT",b""),
 ((32,233,180,32),OrganizerAction(Organize::Place(0,1)),b"LEFT EDGE",b""),
 ((224,233,180,32),OrganizerAction(Organize::Return),b"BACK",b""),
 ((416,233,196,32),OrganizerAction(Organize::Place(2,1)),b"RIGHT EDGE",b""),
 ((32,196,180,32),OrganizerAction(Organize::Place(0,2)),b"BOTTOM LEFT",b""),
 ((224,196,180,32),OrganizerAction(Organize::Place(1,2)),b"BOTTOM EDGE",b""),
 ((416,196,196,32),OrganizerAction(Organize::Place(2,2)),b"BOTTOM RIGHT",b""),
];
const ORGANIZER_MEMORY:[LauncherChoice;6]=[
 ((32,270,180,32),OrganizerAction(Organize::Save),b"SAVE POSITIONS",b""),
 ((224,270,180,32),OrganizerAction(Organize::Apply),b"APPLY SAVED",b""),
 ((416,270,196,32),OrganizerAction(Organize::Forget),b"FORGET SAVED",b""),
 ((32,233,180,32),OrganizerAction(Organize::Undo),b"UNDO MOVE",b""),
 ((224,233,180,32),OrganizerAction(Organize::Redo),b"REDO MOVE",b""),
 ((416,233,196,32),OrganizerAction(Organize::Return),b"BACK",b""),
];
const APPS_VIEW: [LauncherChoice;3] = [
 ((32, 177, 316, 32), Focus(1), b"1  FILE MANAGER", b""),
 ((32, 141, 316, 32), Focus(2), b"2  TERMINAL", b""),
 ((32, 104, 316, 32), Appearance, b"APPEARANCE", b""),
];
const APPEARANCE_VIEW: [LauncherChoice;9] = [
 ((32, 251, 100, 32), Back, b"BACK", b""),
 ((140, 251, 100, 32), Revert, b"REVERT", b""),
 ((248, 251, 100, 32), Reset, b"DEFAULT", b""),
 // Keep all six options on one screen, including a 640x480 desktop.
 // The two compact labels leave room for the same swatches as every card.
 ((32, 214, 153, 32), Theme(PrismNight), b"PRISM", b"PRISM ON"),
 ((195, 214, 153, 32), Theme(WorkgridFocus), b"FOCUS", b"FOCUS ON"),
 ((32, 177, 316, 32), Theme(AuroraNature), b"AURORA NATURE", b"AURORA NATURE ON"),
 ((32, 141, 316, 32), Theme(MinimalPearl), b"MINIMAL PEARL", b"MINIMAL PEARL ON"),
 ((32, 104, 153, 32), Theme(CrystalLight), b"LIGHT", b"LIGHT ON"),
 ((195, 104, 153, 32), Theme(CrystalDark), b"DARK", b"DARK ON"),
];

use self::LauncherAction::{Settings,SettingsBack,SettingsClose,Setting,ResetAccess,WindowLayout,CenterWindow,ShowTerminal};
const WIDE_POINTER:u8=1;
const MONO_POINTER:u8=2;
const HIGH_CONTRAST:u8=4;
const STRONG_FOCUS:u8=8;
const FLAT_WALLPAPER:u8=16;
const SETTINGS_HOME: [LauncherChoice;6] = [
 ((32,251,316,32),Settings(SettingsPage::Accessibility),b"ACCESSIBILITY",b""),
 ((32,214,316,32),Settings(SettingsPage::Display),b"DISPLAY AND WINDOWS",b""),
 ((32,177,316,32),Settings(SettingsPage::Shortcuts),b"SHORTCUTS",b""),
 ((32,141,316,32),Appearance,b"APPEARANCE",b""),
 ((32,104,153,32),OpenOrganizer,b"ORGANIZE",b""),
 ((195,104,153,32),SettingsClose,b"CLOSE",b""),
];
const SETTINGS_ACCESS: [LauncherChoice;7] = [
 ((32,251,316,32),Setting(WIDE_POINTER),b"LARGE POINTER",b"LARGE POINTER ON"),
 ((32,214,316,32),Setting(MONO_POINTER),b"MONO POINTER",b"MONO POINTER ON"),
 ((32,177,316,32),Setting(HIGH_CONTRAST),b"HIGH CONTRAST",b"HIGH CONTRAST ON"),
 ((32,141,316,32),Setting(STRONG_FOCUS),b"STRONG FOCUS",b"STRONG FOCUS ON"),
 ((32,104,316,32),Setting(FLAT_WALLPAPER),b"FLAT WALLPAPER",b"FLAT WALLPAPER ON"),
 ((32,69,153,24),SettingsBack,b"BACK",b""),
 ((195,69,153,24),ResetAccess,b"RESET",b""),
];
const SETTINGS_DISPLAY: [LauncherChoice;4] = [
 ((32,214,316,32),WindowLayout,b"TILE WINDOWS",b"RESTORE WINDOW POSITIONS"),
 ((32,177,316,32),CenterWindow,b"CENTER ACTIVE WINDOW",b""),
 ((32,141,316,32),ShowTerminal,b"SHOW TERMINAL",b""),
 ((32,104,316,32),SettingsBack,b"BACK TO SETTINGS",b""),
];
const SETTINGS_BACK: [LauncherChoice;1] = [
 ((32,104,316,32),SettingsBack,b"BACK TO SETTINGS",b""),
];

const SEARCH_VIEW: [LauncherChoice;4] = [
 ((32, 214, 153, 32), SearchBack, b"BACK", b""),
 ((195, 214, 153, 32), SearchClear, b"CLEAR", b""),
 ((32, 141, 316, 32), Focus(1), b"FILE MANAGER", b""),
 ((32, 104, 316, 32), Focus(2), b"TERMINAL", b""),
];

const SEARCH_CAPACITY:usize=16;
#[derive(Clone, Default)]
struct AppSearch { bytes:[u8;SEARCH_CAPACITY], len:usize }
impl AppSearch{
 fn key(&mut self,key:u8){
  match key{
   0=>*self=Self::default(),
   8|127 if self.len>0=>{self.len-=1;self.bytes[self.len]=0;},
   k if self.len<SEARCH_CAPACITY && (k.is_ascii_alphanumeric()||k==b' ')=>{
    self.bytes[self.len]=k.to_ascii_uppercase();self.len+=1;
   },
   _=>{},
  }
 }
 fn query(&self)->&[u8]{&self.bytes[..self.len]}
 fn matches(&self,title:&[u8])->bool{
  self.len==0||title.windows(self.len).any(|part|part==self.query())
 }
 fn shows(&self,app:u8)->bool{
  match app{1=>self.matches(b"FILE MANAGER")||self.matches(b"FILES"),
            2=>self.matches(b"TERMINAL"), _=>false}
 }
}

fn launcher_hit(rect:LauncherRect,x:u16,y:u16,height:u16)->bool{
 let (left,bottom,width,rows)=rect;
 let top=i32::from(height)-bottom;
 (left..left+width).contains(&i32::from(x))&&(top..top+rows).contains(&i32::from(y))
}

// Bounded decimal output for the actual framebuffer dimensions, with no allocation.
fn bare_decimal(mut value:u16,out:&mut [u8])->usize{
 let mut reversed=[0u8;5];let mut n=0;
 loop{
  reversed[n]=b'0'+(value%10) as u8;n+=1;value/=10;
  if value==0{break;}
 }
 for i in 0..n{out[i]=reversed[n-i-1];}
 n
}

fn resolution_label(width:u16,height:u16)->([u8;13],usize){
 let mut label=[b' ';13];
 let mut n=bare_decimal(width,&mut label);
 label[n+1]=b'X';n+=3;
 n+=bare_decimal(height,&mut label[n..]);
 (label,n)
}

enum DockAction { Launcher, Focus(u8) }

fn dock_action(x: u16, y: u16, height: u16) -> Option<DockAction> {
 let top = i32::from(height) - DOCK_TOP;
 if !(top..top + DOCK_HEIGHT).contains(&i32::from(y)) { return None; }
 let x = i32::from(x);
 let (left, width) = DOCK_LAUNCHER;
 if (left..left + width).contains(&x) { return Some(DockAction::Launcher); }
 DOCK_APPS.iter().position(|&(left, width, _)| (left..left + width).contains(&x))
  .map(|slot| DockAction::Focus(slot as u8 + 1))
}
#[derive(Clone)]
pub struct Manager{frame:DesktopFrame,drag:Option<(usize,i32,i32)>,down:bool,recovery_release:bool,theme:ShellTheme,appearance_entry_theme:Option<ShellTheme>,launcher_focus:Option<usize>,floating:Option<LayoutSnapshot>,app_search:Option<AppSearch>,settings:Option<SettingsPage>,access:u8,organizer:WindowOrganizer}
impl Manager{
 pub fn new(bytes:&[u8;64])->Option<Self>{
  let frame=DesktopFrame::parse(bytes)?;
  // The committed frame survives PID4 replacement, but its floating history
  // does not. Recognize the canonical tile geometry and offer a safe inset
  // restore rather than serializing new metadata in reserved wire bytes.
  let floating=tile_layout(&frame)
   .filter(|tile|*tile==frame.windows)
   .map(|mut tile|{
    // Move inward without changing app-registered client extents.
    tile[0].x+=TILE_GAP/2;
    tile[1].x-=TILE_GAP/2;
    for w in &mut tile{w.y=(w.y+10).min(frame.height-42-w.height);}
    LayoutSnapshot{windows:tile,front:frame.front}
   });
  Some(Self{frame,drag:None,down:false,recovery_release:false,theme:CrystalLight,
   appearance_entry_theme:None,launcher_focus:None,floating,app_search:None,settings:None,access:0,organizer:WindowOrganizer::default()})
 }
 pub fn dimensions(&self)->(u16,u16){(self.frame.width,self.frame.height)}
 /// Replacement policy cannot inherit a drag or reinterpret a held button.
 pub fn quarantine_pointer(&mut self){self.drag=None;self.down=true;self.recovery_release=true;}
 pub fn wire(&self)->[u8;64]{self.frame.wire()}
 pub fn front(&self)->u8{self.frame.front}
 pub fn launcher_open(&self)->bool{self.frame.launcher}
 /// Authenticated PID1/PID4 ACK mode; the host DesktopFrame still uses a bool.
 pub fn launcher_mode(&self)->u8{
  if !self.frame.launcher{0}else if self.app_search.is_some(){2}
  else if self.settings.is_some()||self.organizer.page.is_some(){4}
  else if self.appearance_entry_theme.is_some(){3}else{1}
 }
 pub fn client_origin(&self, slot: usize) -> Option<(u16, u16)> {
  let window = self.frame.windows.get(slot)?;
  if window.minimized { return None; }
  Some((window.x.checked_add(wire::CLIENT_LEFT)?, window.y.checked_add(wire::CLIENT_TOP)?))
 }

 /// Translate one desktop strip into the covered portion of a live client row.
 /// Surface dimensions come from the generation-pinned snapshot.
 pub fn client_read_span(
  &self, slot: usize, screen: (u16, u16), count: u16, surface: (u16, u16),
 ) -> Option<RowRead> {
  let (window_x, window_y) = self.client_origin(slot)?;
  let (screen_x, screen_y) = screen;
  let y = screen_y.checked_sub(window_y)?;
  if y >= surface.1 || screen_y >= self.frame.height { return None; }
  let start = screen_x.max(window_x);
  let end = (u32::from(screen_x) + u32::from(count))
      .min(u32::from(window_x) + u32::from(surface.0))
      .min(u32::from(self.frame.width));
  if u32::from(start) >= end { return None; }
  Some(RowRead { x: start - window_x, y, count: (end - u32::from(start)) as u16,
                 destination: start - screen_x })
 }
 /// Stage a row in bounded chunks before exposing any of its pixels.
 pub fn compose_row<const Chunk: usize>(
  &self, screen: (u16, u16), row: &mut [u32], scratch: &mut [u32],
  mut compose: impl FnMut((u16, u16), &mut [u32]) -> Option<()>,
 ) -> Option<()> {
  let (x, y) = screen;
  if Chunk == 0 || row.is_empty() || row.len() != scratch.len() ||
     y >= self.frame.height || row.len() > usize::from(self.frame.width.checked_sub(x)?) {
   return None;
  }
  scratch.copy_from_slice(row);
  for (index, chunk) in scratch.chunks_mut(Chunk).enumerate() {
   compose((x + (index * Chunk) as u16, y), chunk)?;
  }
  row.copy_from_slice(scratch);
  Some(())
 }

 /// Composite client samples over an existing background/chrome strip.
 /// The front window body is opaque, including where its client has no pixel.
 pub fn compose_screen_strip<const N: usize>(
  &self, screen: (u16, u16), destinations: [i32; 2],
  layers: &mut [[Option<u32>; N]; 2], strip: &mut [u32],
 ) {
  let front = usize::from(self.frame.front - 1);
  let window = self.frame.windows[front];
  let (screen_x, screen_y) = (i32::from(screen.0), i32::from(screen.1));
  let left = i32::from(window.x);
  let top = i32::from(window.y);
  if !window.minimized && (top..top + i32::from(window.height)).contains(&screen_y) {
   let rear = 1 - front;
   let start = screen_x + destinations[rear];
   for (offset, pixel) in layers[rear].iter_mut().enumerate() {
    if (left..left + i32::from(window.width)).contains(&(start + offset as i32)) {
     *pixel = None;
    }
   }
  }
  compose_client_row(front == 1, [
   ClientSpan { x: destinations[0], pixels: &layers[0] },
   ClientSpan { x: destinations[1], pixels: &layers[1] },
  ], strip);
 }
 fn restore_layout(&mut self){
  if let Some(floating)=self.floating.take(){
   self.frame.windows=floating.windows;
   self.frame.front=floating.front;
   self.drag=None;
  }
 }
 fn toggle_tile_layout(&mut self){
  if self.floating.is_some(){self.restore_layout();return;}
  let Some(tile)=tile_layout(&self.frame)else{return;};
  self.floating=Some(LayoutSnapshot{windows:self.frame.windows,front:self.frame.front});
  self.frame.windows=tile;
  self.drag=None;
 }
 fn tile_action_available(&self, window:WindowFrame)->bool{
  window.width>=160&&(self.floating.is_some()||tile_layout(&self.frame).is_some())
 }
 fn minimize_terminal(&mut self) {
  self.restore_layout();
  self.frame.windows[1].minimized=true;
  self.frame.windows[0].minimized=false;
  self.frame.front=1;
  self.drag=None;
 }
 fn set_launcher(&mut self,open:bool){
  self.frame.launcher=open;
  self.appearance_entry_theme=None;
  self.launcher_focus=None;
  self.app_search=None;
  self.settings=None;
  self.organizer.page=None;
 }
 fn open_organizer(&mut self,from_settings:bool){
  self.set_launcher(true);
  self.organizer.synchronize(&self.frame);
  self.organizer.page=Some(OrganizerPage::Home);
  self.organizer.target=usize::from(self.frame.front-1);
  self.organizer.from_settings=from_settings;
  self.organizer.message=b"";
 }
 fn open_settings(&mut self){
  self.set_launcher(true);
  self.settings=Some(SettingsPage::Home);
 }
 fn start_app_search(&mut self){
  self.app_search=Some(AppSearch::default());
  self.launcher_focus=None;
 }
 fn launcher_panel(&self)->LauncherRect{
  if self.organizer.page.is_some(){ORGANIZER_PANEL}
  else if self.app_search.is_some(){SEARCH_PANEL}
  else if self.appearance_entry_theme.is_some(){APPEARANCE_PANEL}
  else if self.settings.is_some(){SETTINGS_PANEL}else{LAUNCHER_PANEL}
 }
 fn launcher_choices(&self)->&'static [LauncherChoice]{
  if let Some(page)=self.organizer.page{return match page{
   OrganizerPage::Home=>&ORGANIZER_HOME,
   OrganizerPage::Placement=>&ORGANIZER_PLACE,
   OrganizerPage::Memory=>&ORGANIZER_MEMORY,
  };}
  if self.app_search.is_some(){&SEARCH_VIEW}
  else if self.appearance_entry_theme.is_some(){&APPEARANCE_VIEW}
  else{match self.settings{
   Some(SettingsPage::Home)=>&SETTINGS_HOME,
   Some(SettingsPage::Accessibility)=>&SETTINGS_ACCESS,
   Some(SettingsPage::Display)=>&SETTINGS_DISPLAY,
   Some(SettingsPage::Shortcuts)=>&SETTINGS_BACK,
   None=>&APPS_VIEW,
  }}
 }
 fn launcher_choice_visible(&self,action:LauncherAction)->bool{
  if let (Some(search),Focus(app))=(&self.app_search,action){search.shows(app)}
  else if matches!(action,OrganizerAction(Organize::Return))&&self.organizer.page==Some(OrganizerPage::Home){
   self.organizer.from_settings
  }else{true}
 }
 fn launcher_choice_enabled(&self,action:LauncherAction)->bool{
  match action{
   WindowLayout=>self.floating.is_some()||tile_layout(&self.frame).is_some(),
   CenterWindow=>self.floating.is_none(),
   OrganizerAction(op)=>self.organizer.enabled(op,&self.frame,self.floating.is_some()),
   _=>true,
  }
 }
 fn advance_launcher_focus(&mut self,back:bool){
  let choices=self.launcher_choices();let count=choices.len();
  let mut next=match self.launcher_focus{
   None if back=>count-1,
   None=>0,
   Some(i) if back=>(i+count-1)%count,
   Some(i)=>(i+1)%count,
  };
  for _ in 0..count{
   if self.launcher_choice_visible(choices[next].1)&&self.launcher_choice_enabled(choices[next].1){self.launcher_focus=Some(next);return;}
   next=if back{(next+count-1)%count}else{(next+1)%count};
  }
  self.launcher_focus=None;
 }
 fn activate_only_search_match(&mut self){
  let Some(search)=&self.app_search else{return;};
  let (files,terminal)=(search.shows(1),search.shows(2));
  if files!=terminal{self.activate_launcher_choice(if files{2}else{3});}
 }
 fn activate_launcher_choice(&mut self,choice:usize){
  let Some(&(_,action,_,_))=self.launcher_choices().get(choice)else{return;};
  if !self.launcher_choice_visible(action)||!self.launcher_choice_enabled(action){return;}
  match action{
   Focus(front)=>{
    self.frame.windows[usize::from(front-1)].minimized=false;
    self.frame.front=front;
    self.set_launcher(false);
   },
   Appearance=>{self.appearance_entry_theme=Some(self.theme);self.launcher_focus=None;},
   Revert=>{if let Some(theme)=self.appearance_entry_theme{self.theme=theme;}},
   Theme(theme)=>self.theme=theme,
   Reset=>self.theme=CrystalLight,
   SearchBack=>{self.app_search=None;self.launcher_focus=None;},
   SearchClear=>{self.app_search=Some(AppSearch::default());self.launcher_focus=None;},
   Settings(page)=>{self.settings=Some(page);self.launcher_focus=None;},
   SettingsBack=>{
    self.launcher_focus=match self.settings{
     Some(SettingsPage::Accessibility)=>Some(0),Some(SettingsPage::Display)=>Some(1),
     Some(SettingsPage::Shortcuts)=>Some(2),_=>None,
    };
    self.settings=Some(SettingsPage::Home);
   },
   SettingsClose=>self.set_launcher(false),
   OpenOrganizer=>self.open_organizer(true),
   OrganizerAction(op)=>match op{
    Organize::Close=>self.set_launcher(false),
    Organize::Page(page)=>{
     self.organizer.page=Some(page);self.launcher_focus=None;self.organizer.message=b"";
    },
    Organize::Return=>{
     if self.organizer.page==Some(OrganizerPage::Home){
      self.open_settings();
      self.launcher_focus=SETTINGS_HOME.iter().position(|&(_,a,_,_)|matches!(a,OpenOrganizer));
     }else{
      let previous=self.organizer.page;
      self.organizer.page=Some(OrganizerPage::Home);self.organizer.message=b"";
      self.launcher_focus=ORGANIZER_HOME.iter().position(|&(_,a,_,_)|match a{
       OrganizerAction(Organize::Page(page))=>Some(page)==previous,_=>false,
      });
     }
    },
    _=>self.organizer.act(op,&mut self.frame),
   },
   Setting(flag)=>self.access^=flag,
   ResetAccess=>self.access=0,
   WindowLayout=>self.toggle_tile_layout(),
   CenterWindow=>{
    let slot=usize::from(self.frame.front-1);
    let w=&mut self.frame.windows[slot];
    w.x=(self.frame.width-w.width)/2;
    w.y=48+(self.frame.height-90-w.height)/2;
   },
   ShowTerminal=>{
    self.frame.windows[1].minimized=false;
    self.frame.front=2;
   },
   Back=>{
    self.appearance_entry_theme=None;
    let menu=if self.settings==Some(SettingsPage::Home){&SETTINGS_HOME[..]}else{&APPS_VIEW[..]};
    self.launcher_focus=menu.iter().position(|&(_,action,_,_)|matches!(action,Appearance));
   },
  }
 }
 pub fn control(&mut self,request:&[u8])->Option<u8>{
  let mut next=self.clone();
  match request{
   [b'P',front @ (1|2)]=>{next.frame.windows[*front as usize-1].minimized=false;next.frame.front=*front;},
   [b'Q',key]=>{
    if let Some(search)=&mut next.app_search{
     search.key(*key);
     next.launcher_focus=None;
    }
    // A replacement compositor intentionally drops the ephemeral search.
    // A replay of its last query is a harmless no-op, not an app key.
   },
   [b'K',key]=>match key{
    b'a'=>next.set_launcher(!next.frame.launcher),
    b's' if next.launcher_mode()==1=>next.start_app_search(),
    b'g' if next.launcher_mode()==1=>next.open_settings(),
    // Set-1 extended Down/Up arrive as the existing 0x0e/0x10 controls.
    b'\t'|0x0e|0x10 if next.frame.launcher=>next.advance_launcher_focus(*key==0x10),
    b'\n' if next.frame.launcher=>{
     if let Some(choice)=next.launcher_focus{next.activate_launcher_choice(choice);}
     else{next.activate_only_search_match();}
    },
    b't' if next.frame.launcher=>{
     next.theme=if next.theme==CrystalLight{CrystalDark}else{CrystalLight};
    },
    b'1'|b'2'=>{let front=key-b'0';next.frame.windows[front as usize-1].minimized=false;next.frame.front=front;},
    b'h'=>{if next.floating.is_none(){
     let w=&mut next.frame.windows[0];w.x=(w.x as u32+20).min((next.frame.width-w.width) as u32) as u16;
    }},
    b'm'=>next.minimize_terminal(),
    b'r'=>{next.frame.windows[1].minimized=false;next.frame.front=2;},
    _=>return None,
   },
   [b'M',xl,xh,yl,yh,buttons]=>{
    let x=u16::from_le_bytes([*xl,*xh]);let y=u16::from_le_bytes([*yl,*yh]);
    if x>=next.frame.width||y>=next.frame.height||buttons&!3!=0{return None;}
    let down=buttons&1!=0;next.frame.pointer_x=x;next.frame.pointer_y=y;
    if next.recovery_release{next.drag=None;if !down{next.recovery_release=false;}}
    if down&&!next.down&&!next.recovery_release{
     next.drag=None;
     if launcher_hit(ORGANIZER_DOCK,x,y,next.frame.height){
      if next.organizer.page.is_some(){next.set_launcher(false);}else{next.open_organizer(false);}
     }else if launcher_hit(SETTINGS_DOCK,x,y,next.frame.height){
      if next.settings.is_some(){next.set_launcher(false);}else{next.open_settings();}
     }else{
     match dock_action(x,y,next.frame.height){
      Some(DockAction::Launcher)=>next.set_launcher(!next.frame.launcher),
      Some(DockAction::Focus(front))=>{
       next.frame.windows[usize::from(front-1)].minimized=false;
       next.frame.front=front;
       if next.frame.launcher{next.set_launcher(false);}
      },
      None if next.launcher_mode()==1 && launcher_hit(SETTINGS_ENTRY,x,y,next.frame.height)=>next.open_settings(),
      None if next.launcher_mode()==1 && launcher_hit(SEARCH_ENTRY,x,y,next.frame.height)=>{
       next.start_app_search();
      },
      None if next.frame.launcher && launcher_hit(next.launcher_panel(),x,y,next.frame.height)=>{
       next.launcher_focus=None;
       if let Some(slot)=next.launcher_choices().iter()
         .position(|&(rect,action,_,_)|next.launcher_choice_visible(action)&&launcher_hit(rect,x,y,next.frame.height)){
        next.activate_launcher_choice(slot);
       }
       // Empty launcher space never passes a press to an underlying window.
      },
      // Dismiss on the backdrop without focusing or capturing a window.
      // The existing left-button latch consumes the hold until release.
      None if next.frame.launcher=>next.set_launcher(false),
      None=>{
       let front=next.frame.front as usize-1;
       for index in [front,1-front]{
        let w=next.frame.windows[index];
        if !w.minimized&&x>=w.x&&y>=w.y&&(x as u32)<w.x as u32+w.width as u32&&
           (y as u32)<w.y as u32+w.height as u32{
         if index==1 && title_action_hit(w,TITLE_ACTION_RIGHT,x,y){
          next.minimize_terminal();
         }else if next.tile_action_available(w)&&title_action_hit(w,tile_action_right(index),x,y){
          next.toggle_tile_layout();
         }else{
          next.frame.front=index as u8+1;
          if next.floating.is_none()&&y<w.y+35{
           next.drag=Some((index,x as i32-w.x as i32,y as i32-w.y as i32));
          }
         }
         break;
        }
       }
      }
     }
    }
    }
    if down{
     if let Some((index,dx,dy))=next.drag{
      let w=&mut next.frame.windows[index];
      w.x=(x as i32-dx).clamp(0,(next.frame.width-w.width) as i32) as u16;
      w.y=(y as i32-dy).clamp(48,(next.frame.height-42-w.height) as i32) as u16;
     }
    }else{next.drag=None;}
    next.down=down;
   },
   _=>return None,
  }
  // An explicit keyboard/presentation transition invalidates the old drag
  // anchor. Preserve the physical button latch: a held button cannot capture
  // another window until a release and a fresh press arrive.
  if request[0]!=b'M'{next.drag=None;}
  // Preserve a valid full state even when dimensions/flags evolve later.
  DesktopFrame::parse(&next.wire())?;
  let front=next.front();*self=next;Some(front)
 }
}

#[path="../../../rust/kernel_core/src/font5x7.rs"]
mod font;

/// One clipped scanline of the existing IndianOS desktop, assembled in ring3.
/// The callback blends a pinned client row immediately after that window's
/// opaque chrome, so a transparent foreground never reveals a rear window.
impl Manager{
 pub fn render_row(&self,y:u16,pixels:&mut[u32],masks:[u32;3],
   mut client:impl FnMut(usize,(u16,u16),&mut[u32])->Option<()>)->Option<()>{
  let (width,height)=self.dimensions();
  if width>1600||height>1600||y>=height||pixels.len()!=usize::from(width)||
     masks.iter().any(|m|*m==0||(*m>>m.trailing_zeros())!=255)||
     masks[0]&masks[1]!=0||masks[0]&masks[2]!=0||masks[1]&masks[2]!=0{return None;}
  let color=|r:u32,g:u32,b:u32|(masks[0]/255)*r|(masks[1]/255)*g|(masks[2]/255)*b;
  // Interpolate once per scanline, with no blur or framebuffer reads.
  let blend=|a:u32,b:u32|{
   let span=u32::from(height.saturating_sub(1).max(1));
   (a*(span-u32::from(y))+b*u32::from(y))/span
  };
  // Only shell chrome changes; existing app surfaces keep their contrast.
  let mut palette=self.theme.palette();
  if self.access&HIGH_CONTRAST!=0{
   palette.shell=(10,12,18);palette.dock=(18,22,29);
   palette.title=(22,28,36);palette.unfocused=(34,41,50);palette.ink=(255,255,255);
   palette.line=(180,195,218);palette.button=(26,50,96);palette.highlight=(246,223,85);
  }
  let ShellPalette{top,bottom,shell,dock,title,unfocused,line,shadow,ink,button,highlight}=palette;
  let rgb=|(r,g,b)|color(r,g,b);
  let [shell,dock,title,unfocused,line,shadow,ink,button,highlight]=
   [shell,dock,title,unfocused,line,shadow,ink,button,highlight].map(rgb);
  let bg=if self.access&FLAT_WALLPAPER!=0{rgb(top)}
  else{color(blend(top.0,bottom.0),blend(top.1,bottom.1),blend(top.2,bottom.2))};
  let light=color(247,250,255);let dark=color(31,50,73);let panel=color(228,236,251);
  let white=color(255,255,255);let accent=color(247,159,60);
  pixels.fill(bg);
  let h=i32::from(height);
  {
   let mut r=SceneRow{y:i32::from(y),pixels};
   r.fill(0,0,i32::from(width),48,shell);r.fill(0,47,i32::from(width),1,line);
   r.text(20,18,b"INDIANOS DESKTOP",ink);
   let (resolution,length)=resolution_label(width,height);
   r.text((i32::from(width)-12*length as i32)/2,18,&resolution[..length],ink);
   let status:&[u8]=if self.frame.front==1{b"FILES ACTIVE"}else{b"TERMINAL ACTIVE"};
   r.text(i32::from(width)-205,18,status,ink);
   r.fill(0,h-42,i32::from(width),42,dock);r.fill(0,h-42,i32::from(width),1,line);
   let (apps_x,apps_width)=DOCK_LAUNCHER;
   r.fill(apps_x,h-DOCK_TOP,apps_width,DOCK_HEIGHT,button);
   if self.frame.launcher{r.fill(apps_x,h-11,apps_width,2,highlight);}
   r.text(apps_x+10,h-29,if self.frame.launcher{b"CLOSE"}else{b"A APPS"},white);
   let (sx,sy,sw,sh)=SETTINGS_DOCK;
   r.fill(sx,h-sy,sw,sh,if self.settings.is_some(){button}else{shell});
   r.text(sx+7,h-29,b"SETTINGS",if self.settings.is_some(){white}else{ink});
   let (ox,oy,ow,oh)=ORGANIZER_DOCK;
   let organized=self.organizer.page.is_some();
   r.fill(ox,h-oy,ow,oh,if organized{button}else{shell});
   r.text(ox+2,h-29,b"WINS",if organized{white}else{ink});
   if organized{r.fill(ox,h-11,ow,2,highlight);}
   // Use the same app tile bounds for drawing and physical hit testing.
   for (slot,(x,w,label)) in DOCK_APPS.into_iter().enumerate(){
    let minimized=self.frame.windows[slot].minimized;
    let focused=!minimized&&usize::from(self.frame.front)==slot+1;
    r.fill(x,h-DOCK_TOP,w,DOCK_HEIGHT,if focused{button}else{shell});
    if focused{r.fill(x,h-11,w,2,highlight);}
    r.text(x+9,h-29,if minimized{b"2 RESTORE"}else{label},
           if focused{white}else{ink});
   }
  }
  let front=usize::from(self.frame.front-1);
  for slot in [1-front,front]{
   let w=self.frame.windows[slot];if w.minimized{continue;}
   let (x,wy,ww,wh)=(i32::from(w.x),i32::from(w.y),i32::from(w.width),i32::from(w.height));
   {
    let mut r=SceneRow{y:i32::from(y),pixels};
    r.fill(x,wy,ww,wh,light);
    r.fill(x,wy,ww,35,if slot==front{title}else{unfocused});
    r.fill(x,wy,ww,2,highlight);r.fill(x,wy+34,ww,1,line);
    // Keep depth cues inside the window bounds; client occlusion is unchanged.
    r.fill(x,wy+wh-2,ww,2,shadow);
    let action_fill=if slot==front{button}else{line};
    let action_ink=if slot==front{white}else{ink};
    if slot==1{
     let (left,top)=title_action(w,TITLE_ACTION_RIGHT);
     r.fill(left,top,TITLE_ACTION_SIZE,TITLE_ACTION_SIZE,action_fill);
     r.fill(left+5,top+8,8,2,action_ink);
    }
    if self.tile_action_available(w){
     let (left,top)=title_action(w,tile_action_right(slot));
     r.fill(left,top,TITLE_ACTION_SIZE,TITLE_ACTION_SIZE,action_fill);
     if self.floating.is_some(){
      // Overlapping window glyph restores the previous floating layout.
      r.fill(left+7,top+4,8,2,action_ink);
      r.fill(left+13,top+6,2,6,action_ink);
      r.fill(left+4,top+7,8,2,action_ink);
      r.fill(left+4,top+9,2,4,action_ink);
      r.fill(left+10,top+9,2,4,action_ink);
      r.fill(left+4,top+13,8,2,action_ink);
     }else{
      // The divided rectangle indicates a reversible side-by-side layout.
      r.fill(left+3,top+5,12,2,action_ink);
      r.fill(left+3,top+11,12,2,action_ink);
      for dx in [3,8,13]{r.fill(left+dx,top+7,2,4,action_ink);}
     }
    }
    r.text(x+18,wy+11,if slot==0{b"FILES"}else{b"TERMINAL"},ink);
    if slot==0{
     r.fill(x+10,wy+48,ww-20,32,panel);r.text(x+18,wy+57,b"HOME / FILES",dark);
     // PID2 supplies the real directory, note and lock state below the header.
     // Keep the canvas clear so placeholder labels cannot overlap its glyphs.
    }else{
     r.fill(x+9,wy+44,ww-18,wh-54,dark);
     for (dy,text,c) in [(64,b"INDIANOS TERMINAL".as_slice(),accent),(92,b"$ HELP",white),
       (120,b"READY FOR COMMANDS",white),(150,b"$ _",accent)]{r.text(x+25,wy+dy,text,c);}
    }
   }
   client(slot,(0,y),pixels)?;
  }
  let mut r=SceneRow{y:i32::from(y),pixels};
  if self.frame.launcher{
   let (left,bottom,width,rows)=self.launcher_panel();
   r.fill(left,h-bottom,width,rows,line);
   r.fill(left+1,h-bottom+1,width-2,rows-2,shell);
   r.fill(left+6,h-bottom+10,width-12,30,title);
   let mode=self.launcher_mode();
   let heading:&[u8]=match mode{
    2=>b"APP SEARCH",3=>b"APPEARANCE",
    4=>if let Some(page)=self.organizer.page{match page{
     OrganizerPage::Home=>b"WINDOW ORGANIZER",
     OrganizerPage::Placement=>b"PLACE WINDOW",
     OrganizerPage::Memory=>b"LAYOUT MEMORY",
    }}else if self.appearance_entry_theme.is_some(){b"APPEARANCE"}else{match self.settings{
     Some(SettingsPage::Accessibility)=>b"ACCESSIBILITY",Some(SettingsPage::Display)=>b"DISPLAY AND WINDOWS",
     Some(SettingsPage::Shortcuts)=>b"SHORTCUTS",_=>b"SETTINGS",
    }},
    _=>b"APPLICATIONS",
   };
   r.text(36,h-bottom+18,heading,ink);
   if let Some(page)=self.organizer.page{
    if page==OrganizerPage::Memory{r.text(442,h-bottom+18,b"SESSION ONLY",ink);}
    for (slot,x) in [(0,42),(1,312)]{
     let name:&[u8]=if slot==0{b"FILES"}else{b"TERMINAL"};
     let w=self.frame.windows[slot];
     let state:&[u8]=if w.minimized{b"MINIMIZED"}else if self.frame.front as usize==slot+1{b"ACTIVE"}else{b"VISIBLE"};
     r.text(x,h-149,name,ink);r.text(x+108,h-149,state,ink);
    }
    let target=b"TARGET FILES";let other=b"TARGET TERMINAL";
    r.text(42,h-127,if self.organizer.target==0{target.as_slice()}else{other.as_slice()},ink);
    let status=if self.floating.is_some(){b"RESTORE FLOATING TO MOVE".as_slice()}
     else if self.organizer.message.is_empty(){b"POSITIONS ONLY".as_slice()}else{self.organizer.message};
    r.text(270,h-127,status,ink);
    let saved:&[u8]=if self.organizer.saved.is_some(){b"SAVED POSITIONS AVAILABLE"}else{b"NO SAVED POSITIONS"};
    if page==OrganizerPage::Memory{r.text(42,h-104,saved,ink);}
   }else if self.appearance_entry_theme.is_some(){
    r.text(198,h-bottom+18,b"SESSION ONLY",ink);
   }else if mode==1{
    let (gx,gy,gw,gh)=SETTINGS_ENTRY;
    r.fill(gx,h-gy,gw,gh,button);
    r.text(gx+2,h-gy+7,b"SET",white);
    let (sx,offset,sw,sh)=SEARCH_ENTRY;
    r.fill(sx,h-offset,sw,sh,button);
    r.text(sx+9,h-offset+7,b"S SEARCH",white);
   }
   if let Some(search)=&self.app_search{
    r.fill(32,h-177,316,32,title);
    r.text(42,h-168,if search.len==0{b"TYPE TO FILTER"}else{search.query()},ink);
    if !search.shows(1)&&!search.shows(2){
     r.text(42,h-132,b"NO MATCH",ink);
    }
   }
   if self.appearance_entry_theme.is_none(){
    match self.settings{
     Some(SettingsPage::Display)=>{
      let (resolution,n)=resolution_label(self.frame.width,self.frame.height);
      r.text(42,h-242,&resolution[..n],ink);
      let theme:&[u8]=match self.theme{
       CrystalLight=>b"CRYSTAL LIGHT",CrystalDark=>b"CRYSTAL DARK",MinimalPearl=>b"MINIMAL PEARL",
       AuroraNature=>b"AURORA NATURE",PrismNight=>b"PRISM NIGHT",WorkgridFocus=>b"WORKGRID FOCUS",
      };
      r.text(42,h-225,theme,ink);
     },
     Some(SettingsPage::Shortcuts)=>{
      for (offset,label) in [(240,b"A  OPEN OR CLOSE APPS".as_slice()),(212,b"G  SETTINGS FROM APPS"),
       (184,b"S  SEARCH FROM APPS"),(156,b"1  FILES   2  TERMINAL"),(128,b"TAB ARROWS ENTER")]{
       r.text(42,h-offset,label,ink);
      }
     },
     _=>{},
    }
   }
   for (slot,&((left,bottom,width,rows),action,label,selected)) in self.launcher_choices().iter().enumerate(){
    if !self.launcher_choice_visible(action){continue;}
    let enabled=self.launcher_choice_enabled(action);
    let active=matches!(action,Theme(theme) if self.theme==theme)
        ||matches!(action,Setting(flag) if self.access&flag!=0)
        ||matches!(action,WindowLayout)&&self.floating.is_some()
        ||matches!(action,OrganizerAction(Organize::Target(slot)) if self.organizer.target==slot);
    let label:&[u8]=if active{selected}else if !enabled{
     match action{WindowLayout=>b"TILE UNAVAILABLE",CenterWindow=>b"RESTORE BEFORE CENTERING",_=>label}
    }else{label};
    r.fill(left,h-bottom,width,rows,if active{button}else if !enabled{shell}else{title});
    r.text(left+10,h-bottom+if rows>=30{9}else{5},label,if active{white}else{ink});
    if let Theme(theme)=action{
     let palette=theme.palette();
     for (index,sample) in [palette.top,palette.shell,palette.button].into_iter().enumerate(){
      let x=left+width-36+10*index as i32;
      r.fill(x,h-bottom+11,8,10,if active{white}else{ink});
      r.fill(x+1,h-bottom+12,6,8,rgb(sample));
     }
    }
    if self.launcher_focus==Some(slot){
     // Paired light and dark bands keep focus visible on both light and dark choices.
     let band=if self.access&STRONG_FOCUS!=0{5}else{3};
     r.fill(left,h-bottom,width,band,accent);
     r.fill(left,h-bottom+band,width,2,color(16,19,28));
    }
   }
   let hint:&[u8]=match mode{2=>b"TYPE TAB ENTER BACKSPACE",4=>b"TAB  ENTER  A TO CLOSE",_=>b"TAB ARROWS  ENTER SELECT"};
   let access_page=self.appearance_entry_theme.is_none()&&self.settings==Some(SettingsPage::Accessibility);
   if !access_page{r.text(42,h-65,hint,ink);}
  }
  let (px,py)=(i32::from(self.frame.pointer_x),i32::from(self.frame.pointer_y));
  // A light/dark outline remains readable on both app content and dark chrome.
  // Clipping belongs to the same scanline writer; the pointer hit point is unchanged.
  let outline=color(16,19,28);
  let pointer_extra=if self.access&WIDE_POINTER!=0{5}else{0};
  r.fill(px-3,py-10-pointer_extra,7,21+2*pointer_extra,outline);
  r.fill(px-10-pointer_extra,py-3,21+2*pointer_extra,7,outline);
  r.fill(px-2,py-9-pointer_extra,5,19+2*pointer_extra,white);
  r.fill(px-9-pointer_extra,py-2,19+2*pointer_extra,5,white);
  if self.access&MONO_POINTER==0{
   r.fill(px-1,py-8-pointer_extra,3,17+2*pointer_extra,button);
   r.fill(px-8-pointer_extra,py-1,17+2*pointer_extra,3,accent);
  }
  r.fill(px-1,py-1,3,3,white);
  Some(())
 }
}
struct SceneRow<'a>{y:i32,pixels:&'a mut[u32]}

/// Duplicate control delivery after a compositor restart must not toggle or
/// move a window twice. Advance only after the complete frame publishes.
pub struct FrameOrder{committed:u64}
#[derive(Debug,PartialEq,Eq)]
pub enum Delivery{Duplicate,Next}
impl FrameOrder{
 pub fn new(committed:u64)->Self{Self{committed}}
 pub fn classify(&self,sequence:u64)->Option<Delivery>{
  if sequence==0{return None;}
  if sequence==self.committed{return Some(Delivery::Duplicate);}
  (self.committed.checked_add(1)==Some(sequence)).then_some(Delivery::Next)
 }
 pub fn publish(&mut self,sequence:u64)->bool{
  if self.classify(sequence)!=Some(Delivery::Next){return false;}
  self.committed=sequence;true
 }
}
impl SceneRow<'_>{
 fn fill(&mut self,x:i32,y:i32,width:i32,height:i32,color:u32){
  if width<=0||height<=0||self.y<y||i64::from(self.y)>=i64::from(y)+i64::from(height){return;}
  let left=i64::from(x).clamp(0,self.pixels.len() as i64) as usize;
  let right=(i64::from(x)+i64::from(width)).clamp(0,self.pixels.len() as i64) as usize;
  if left<right{self.pixels[left..right].fill(color);}
 }
 fn text(&mut self,x:i32,y:i32,bytes:&[u8],color:u32){
  let dy=self.y-y;if !(0..14).contains(&dy){return;}
  for (index,ch) in bytes.iter().take(36).enumerate(){
   let bits=font::glyph(*ch)[dy as usize/2];
   for bit in 0..5{if bits&(1<<(4-bit))!=0{self.fill(x+index as i32*12+bit*2,self.y,2,1,color);}}
  }
 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowRead {
    pub x: u16,
    pub y: u16,
    pub count: u16,
    pub destination: u16,
}

/// A visible span of a client surface in screen coordinates. Transparent
/// pixels preserve the destination, including pixels from a rear window.
pub struct ClientSpan<'a> {
    pub x: i32,
    pub pixels: &'a [Option<u32>],
}

/// Draw client spans in desktop stacking order into a caller-owned row.
/// The caller provides any background or window chrome already in the row.
pub fn compose_client_row(terminal_front: bool, spans: [ClientSpan<'_>; 2], row: &mut [u32]) {
    let front = usize::from(terminal_front);
    for index in [1 - front, front] {
        let span = &spans[index];
        let left = i64::from(span.x);
        let start = left.max(0).min(row.len() as i64);
        let end = (left + span.pixels.len() as i64).min(row.len() as i64);
        if start >= end {
            continue;
        }
        let pixels = &span.pixels[(start - left) as usize..(end - left) as usize];
        for (out, pixel) in row[start as usize..end as usize].iter_mut().zip(pixels) {
            if let Some(color) = pixel {
                *out = *color;
            }
        }
    }
}


#[cfg(test)]
mod app_search_tests{
 use super::{AppSearch,SEARCH_CAPACITY};
 #[test]
 fn search_is_case_insensitive_partial_bounded_and_clearable(){
  let mut q=AppSearch::default();
  assert!(q.shows(1)&&q.shows(2));
  for key in b"fIlEs"{q.key(*key);}
  assert!(q.shows(1)&&!q.shows(2));
  q.key(b'X');
  assert!(!q.shows(1)&&!q.shows(2));
  q.key(8);assert!(q.shows(1));
  q.key(0);
  for _ in 0..SEARCH_CAPACITY+5{q.key(b'z');}
  assert_eq!(q.query(),&[b'Z';SEARCH_CAPACITY]);
  q.key(0x1b);assert_eq!(q.query().len(),SEARCH_CAPACITY);
  q.key(0);for key in b"miNa"{q.key(*key);}
  assert!(!q.shows(1)&&q.shows(2));
 }
}

#[cfg(test)]
#[path="desktop_window_organizer_tests.rs"]
mod organizer_tests;
