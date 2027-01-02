//! Window policy owned by the isolated ring-3 compositor, never by an app.
#[path="../../../../../rust/kernel_core/src/gui_protocol.rs"]
mod wire;
#[path="../shared/desktop_launch.rs"]
mod desktop_launch;
use wire::{DesktopFrame,WindowFrame};
#[cfg(not(feature="slint-about"))]
#[path="desktop_focus_layout.rs"]
mod focus_layout;
#[cfg(not(feature="slint-about"))]
#[path="desktop_visibility_history.rs"]
mod visibility_history;
#[path="desktop_status_tray.rs"]
mod desktop_status_tray;
use self::desktop_status_tray::{Tray as StatusTray,Snapshot as StatusSnapshot,Action as StatusAction};
#[path="desktop_window_switcher.rs"]
mod window_switcher;
// The optional Slint About pilot shares this source but has a fixed 128-page
// image-and-stack admission budget. Keep the new decorative layer native-only.
#[cfg(not(feature="slint-about"))]
#[path="desktop_icons.rs"]
mod desktop_icons;
#[cfg(not(feature="slint-about"))]
use self::desktop_icons::{self as icons,Icon};
use self::window_switcher::{Decision as SwitchDecision, Switcher};


const TITLE_ACTION_RIGHT: i32 = 30;
const TITLE_ACTION_TOP: i32 = 8;
const TITLE_ACTION_SIZE: i32 = 18;
const TERMINAL_TILE_RIGHT: i32 = 54;
#[cfg(not(feature="slint-about"))]
const FILES_MINIMIZE_RIGHT: i32 = 54;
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

#[path="desktop_dock_quick.rs"]
mod dock_quick;
const DOCK_MORE: LauncherRect = (528, DOCK_TOP, 50, DOCK_HEIGHT);
const DOCK_TOP: i32 = 34;
const DOCK_HEIGHT: i32 = 25;
const DOCK_LAUNCHER: (i32, i32) = (20, 90);
const DOCK_APPS: [(i32, i32, &[u8]); 2] = [(120, 122, b"1 FILES"), (252, 150, b"2 TERMINAL")];

// Launcher bounds are shared by the pointer hit map and renderer.
type LauncherRect = (i32, i32, i32, i32);
const LAUNCHER_PANEL: LauncherRect = (20, 225, 340, 183);
const APPEARANCE_PANEL: LauncherRect = (20, 299, 340, 257);
const SEARCH_PANEL: LauncherRect = (20, 262, 340, 220);
const COMMAND_PANEL: LauncherRect = (20, 334, 340, 292);
const COMMAND_REFINE_PANEL: LauncherRect = (20, 434, 340, 100);
const COMMAND_CHOICE_RECT:ChoiceRect=(226,252,122,27);
const COMMAND_ENTRY: LauncherRect = expand_choice_rect(COMMAND_CHOICE_RECT);
#[path="shell_action_index.rs"]
mod shell_action_index;
use self::shell_action_index::{Command as IndexedCommand,Palette as ActionPalette,Target as CommandTarget,Refine as CommandRefine};
const SEARCH_ENTRY: LauncherRect = (226, 214, 122, 27);
const SETTINGS_ENTRY: LauncherRect = (181, 214, 41, 27);
const SETTINGS_DOCK: LauncherRect = (412, DOCK_TOP, 110, DOCK_HEIGHT);
const SETTINGS_PANEL: LauncherRect = (20, 299, 340, 257);
const ORGANIZER_DOCK: LauncherRect = (582, DOCK_TOP, 50, DOCK_HEIGHT);
const ORGANIZER_PANEL: LauncherRect = (20, 316, 604, 274);
const SESSION_ENTRY: LauncherRect = (32, 69, if cfg!(feature="slint-about"){316}else{226}, 24);
const SESSION_PANEL: LauncherRect = (20, 310, 340, 268);
#[path="desktop_session_panel.rs"]
mod session_panel;
use self::session_panel::{Action as SessionAction,Page as SessionPage};

#[derive(Clone,Copy,PartialEq,Eq, Debug)]
enum OrganizerPage { Home, Placement, Memory,
 #[cfg(not(feature="slint-about"))]
 Review,
 #[cfg(not(feature="slint-about"))]
 SavedMap,
 #[cfg(not(feature="slint-about"))]
 PlacementPreview,
 #[cfg(not(feature="slint-about"))]
 PlacementMap,
 #[cfg(not(feature="slint-about"))]
 PairFit,
 #[cfg(not(feature="slint-about"))]
 PairMap,
 #[cfg(not(feature="slint-about"))]
 FocusMode,
 #[cfg(not(feature="slint-about"))]
 Visibility,
 #[cfg(not(feature="slint-about"))]
 DragSettings,
 Precision, Alignment }
#[derive(Clone,Copy)]
enum Organize { Target(usize), Page(OrganizerPage), Place(u16,u16), Cascade, Swap,
 Reveal, Save, Apply, Forget, Undo, Redo, Close, Return,
 #[cfg(not(feature="slint-about"))]
 UndoSavedEdit,
 #[cfg(not(feature="slint-about"))]
 RedoSavedEdit,
 #[cfg(not(feature="slint-about"))]
 ApplyWindow(usize),
 #[cfg(not(feature="slint-about"))]
 PreviewPick(u16,u16),
 #[cfg(not(feature="slint-about"))]
 PreviewPair(bool),
 #[cfg(not(feature="slint-about"))]
 PreviewSwap,
 #[cfg(not(feature="slint-about"))]
 PreviewCascade,
 #[cfg(not(feature="slint-about"))]
 PreviewApply,
 #[cfg(not(feature="slint-about"))]
 MapFree,
 #[cfg(not(feature="slint-about"))]
 PreviewFocus(usize),
 #[cfg(not(feature="slint-about"))]
 ApplyFocus,
 #[cfg(not(feature="slint-about"))]
 RestoreFocus,
 #[cfg(not(feature="slint-about"))]
 ForgetFocus,
 Nudge(i16,i16), Step(u16), Align(u8), Center(bool),
 #[cfg(not(feature="slint-about"))] SnapAxis(bool),
 #[cfg(not(feature="slint-about"))] ToggleDragSnap,
 #[cfg(not(feature="slint-about"))] CycleDragStrength,
 #[cfg(not(feature="slint-about"))] CycleDragScope,
 #[cfg(not(feature="slint-about"))] SetVisibility(usize,bool),
 #[cfg(not(feature="slint-about"))] VisibilityReplay(bool),
 #[cfg(not(feature="slint-about"))] ToggleDragLock(usize),
 #[cfg(not(feature="slint-about"))] CycleDragAxis,
 #[cfg(not(feature="slint-about"))] ResetDrag,
}
type Positions = [(u16,u16);2];
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy)]
enum PlacementIntent { Single(u16,u16), Pair(bool), Swap, Cascade }
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy)]
struct PlacementPreview {
 preset:PlacementIntent,
 target:usize,
 windows:[WindowFrame;2],
 extent:(u16,u16),
 stale:bool,
}

/// Organizer history covers positions only; app focus, visibility and extents
/// stay owned by the existing desktop protocol and are never replayed.
#[derive(Clone,Default)]
struct WindowOrganizer {
 page: Option<OrganizerPage>,
 target: usize,
 from_settings: bool,
 #[cfg(not(feature="slint-about"))]
 diagnostic_origin: Option<SettingsPage>,
 observed: Option<Positions>,
 undo: Option<Positions>,
 redo: Option<Positions>,
 saved: Option<Positions>,
 #[cfg(not(feature="slint-about"))]
 saved_edit: Option<Option<Positions>>,
 #[cfg(not(feature="slint-about"))]
 saved_redo: Option<Option<Positions>>,
 #[cfg(not(feature="slint-about"))]
 placement_preview: Option<PlacementPreview>,
 #[cfg(not(feature="slint-about"))]
 map_free: bool,
 #[cfg(not(feature="slint-about"))]
 focus_layout:focus_layout::FocusLayout,
 #[cfg(not(feature="slint-about"))]
 visibility_history:visibility_history::History,
 #[cfg(not(feature="slint-about"))]
 drag_snap:bool,
 #[cfg(not(feature="slint-about"))]
 drag_strength:drag_snap::Strength,
 #[cfg(not(feature="slint-about"))]
 drag_scope:drag_snap::Scope,
 #[cfg(not(feature="slint-about"))]
 drag_lock:[bool;2],
 #[cfg(not(feature="slint-about"))]
 drag_axis:drag_snap::Axis,
 #[cfg(not(feature="slint-about"))]
 drag_reset:drag_snap::Reset,
 precision_step:u16,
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
 #[cfg(not(feature="slint-about"))]
 fn projected_positions(frame:&DesktopFrame,positions:Positions)->Positions{
  core::array::from_fn(|slot|{
   let w=frame.windows[slot];let (x,y)=positions[slot];
   (x.min(frame.width-w.width),y.clamp(48,frame.height-42-w.height))
  })
 }
 fn apply_positions(frame:&mut DesktopFrame,positions:Positions){
  #[cfg(not(feature="slint-about"))]
  {
   let projected=Self::projected_positions(frame,positions);
   for (w,(x,y)) in frame.windows.iter_mut().zip(projected){w.x=x;w.y=y;}
  }
  #[cfg(feature="slint-about")]
  for (w,(x,y)) in frame.windows.iter_mut().zip(positions){
   w.x=x.min(frame.width-w.width);
   w.y=y.clamp(48,frame.height-42-w.height);
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn review_status(&self,frame:&DesktopFrame,tiled:bool)->&'static [u8]{
  let Some(saved)=self.saved else{return b"NO SAVED POSITIONS";};
  if tiled{return b"RESTORE FLOATING TO APPLY";}
  let projected=Self::projected_positions(frame,saved);
  if projected!=saved{return b"APPLY CLAMPS TO WORK AREA";}
  if projected==Self::positions(frame){b"ALREADY MATCHED"}else{b"POSITIONS DIFFER"}
 }
 #[cfg(not(feature="slint-about"))]
 fn edit_saved(&mut self,next:Option<Positions>){
  if self.saved!=next{self.saved_edit=Some(self.saved);self.saved_redo=None;self.saved=next;}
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
 #[cfg(not(feature="slint-about"))]
 fn record_completed_drag(&mut self,frame:&DesktopFrame,target:usize,origin:(u16,u16)){
  let now=Self::positions(frame);
  let Some(_)=now.get(target)else{return;};
  let mut before=now;before[target]=origin;
  if before!=now{
   self.undo=Some(before);self.redo=None;self.observed=Some(now);
   self.message=b"WINDOW POSITIONS UPDATED";
  }
 }
 fn step(&self)->u16{if self.precision_step==0{8}else{self.precision_step}}
 #[cfg(not(feature="slint-about"))]
 fn snap_axis(value:i32,origin:i32,max:i32,step:i32)->i32{
  // All inputs are valid work-area coordinates; choose nearest legal grid
  // line, not an out-of-bounds clamp that would leave the grid. Ties choose
  // the lower coordinate, including the final partial interval.
  let lower=origin+((value-origin)/step)*step;
  let upper=lower+step;
  if upper<=max&&(value-lower)*2>step{upper}else{lower}
 }
 fn precision_position(&self,op:Organize,frame:&DesktopFrame)->Option<(u16,u16)>{
  let w=frame.windows[self.target];
  let other=frame.windows[1-self.target];
  let (x,y)=(i32::from(w.x),i32::from(w.y));
  let (ox,oy)=(i32::from(other.x),i32::from(other.y));
  let (dw,dh)=(i32::from(other.width)-i32::from(w.width),i32::from(other.height)-i32::from(w.height));
  let step=i32::from(self.step());
  let max_x=i32::from(frame.width-w.width);
  let max_y=i32::from(frame.height-42-w.height);
  let (new_x,new_y)=match op{
   Organize::Nudge(dx,dy)=>(x+i32::from(dx)*step,y+i32::from(dy)*step),
   Organize::Center(horizontal)=>if horizontal{(max_x/2,y)}else{(x,48+(max_y-48)/2)},
   #[cfg(not(feature="slint-about"))]
   Organize::SnapAxis(horizontal)=>if horizontal{(Self::snap_axis(x,0,max_x,step),y)}else{(x,Self::snap_axis(y,48,max_y,step))},
   Organize::Align(mode)=>match mode{
    0=>(ox,y),1=>(ox+dw,y),2=>(x,oy),3=>(x,oy+dh),
    4=>(ox+dw/2,y),5=>(x,oy+dh/2),_=>return None,
   },
   _=>return None,
  };
  Some((new_x.clamp(0,max_x) as u16,new_y.clamp(48,max_y) as u16))
 }
 #[cfg(not(feature="slint-about"))]
 fn placement_position(&self,frame:&DesktopFrame,horizontal:u16,vertical:u16)->Positions{
  let mut next=Self::positions(frame);
  let w=frame.windows[self.target];
  let x=((u32::from(frame.width-w.width)*u32::from(horizontal))/2) as u16;
  let y=48+((u32::from(frame.height-90-w.height)*u32::from(vertical))/2) as u16;
  next[self.target]=(x,y);
  Self::projected_positions(frame,next)
 }
 fn cascade_positions(frame:&DesktopFrame)->Positions{
  let x=(frame.width-frame.windows[0].width)/4;
  let y=48+(frame.height-90-frame.windows[0].height)/4;
  [(x,y),(x+32,y+32)]
 }
 #[cfg(not(feature="slint-about"))]
 fn pair_positions(frame:&DesktopFrame,horizontal:bool)->Option<Positions>{
  let [a,b]=frame.windows;
  if a.minimized||b.minimized{return None;}
  let usable=frame.height.checked_sub(90)?;
  // Preserve both existing sizes: distribute spare room into three gaps
  // on the chosen axis, center each client on the perpendicular axis.
  if horizontal{
   let gap=frame.width.checked_sub(a.width.checked_add(b.width)?)?/3;
   Some([(gap,48+usable.checked_sub(a.height)?/2),
         (gap*2+a.width,48+usable.checked_sub(b.height)?/2)])
  }else{
   let gap=usable.checked_sub(a.height.checked_add(b.height)?)?/3;
   Some([(frame.width.checked_sub(a.width)?/2,48+gap),
         (frame.width.checked_sub(b.width)?/2,48+2*gap+a.height)])
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn pair_status(&self,frame:&DesktopFrame,tiled:bool)->&'static [u8]{
  if tiled{return b"RESTORE FLOATING TO MOVE";}
  if frame.windows.iter().any(|w|w.minimized){return b"SHOW BOTH WINDOWS FIRST";}
  let Some(p)=self.placement_preview else{return if self.message.is_empty(){b"CHOOSE AN ARRANGEMENT"}else{self.message};};
  if p.stale||p.target!=self.target||p.windows!=frame.windows||p.extent!=(frame.width,frame.height){return b"LAYOUT CHANGED PICK AGAIN";}
  match self.proposed_placement(frame){
   None=>b"PAIR DOES NOT FIT",
   Some(next) if next==Self::positions(frame)=>b"ALREADY IN POSITION",
   Some(_)=>b"REVIEW BEFORE APPLY",
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn proposed_placement(&self,frame:&DesktopFrame)->Option<Positions>{
  let p=self.placement_preview?;
  if p.stale||p.target!=self.target||p.windows!=frame.windows||p.extent!=(frame.width,frame.height){return None;}
  match p.preset{
   PlacementIntent::Single(x,y)=>Some(self.placement_position(frame,x,y)),
   PlacementIntent::Pair(horizontal)=>Self::pair_positions(frame,horizontal),
   PlacementIntent::Cascade=>{
    if frame.windows.iter().any(|w|w.minimized){return None;}
    Some(Self::projected_positions(frame,Self::cascade_positions(frame)))
   },
   PlacementIntent::Swap=>{
    if frame.windows.iter().any(|w|w.minimized){return None;}
    let before=Self::positions(frame);let swapped=[before[1],before[0]];
    // Reuse the existing bounds policy, but require an exact exchange
    // rather than silently clipping either proposed position.
    (Self::projected_positions(frame,swapped)==swapped).then_some(swapped)
   },
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn invalidate_placement(&mut self,frame:&DesktopFrame){
  if let Some(p)=&mut self.placement_preview{
   p.stale|=p.target!=self.target||p.windows!=frame.windows||p.extent!=(frame.width,frame.height);
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn placement_status(&self,frame:&DesktopFrame,tiled:bool)->&'static [u8]{
  if tiled{return b"RESTORE FLOATING TO MOVE";}
  if self.placement_preview.is_none(){
   return if self.message.is_empty(){b"SELECT A PRESET"}else{self.message};
  }
  match self.proposed_placement(frame){
   None=>b"LAYOUT CHANGED PICK AGAIN",
   Some(next) if next==Self::positions(frame)=>b"ALREADY IN POSITION",
   Some(_)=>b"REVIEW BEFORE APPLY",
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn drag_preferences(&self)->drag_snap::Preferences{
  drag_snap::Preferences{enabled:self.drag_snap,strength:self.drag_strength,scope:self.drag_scope,axis:self.drag_axis,locked:self.drag_lock}
 }
 #[cfg(not(feature="slint-about"))]
 fn set_drag_preferences(&mut self,p:drag_snap::Preferences){
  self.drag_snap=p.enabled;self.drag_strength=p.strength;self.drag_scope=p.scope;self.drag_axis=p.axis;self.drag_lock=p.locked;
 }
 fn enabled(&self,op:Organize,frame:&DesktopFrame,tiled:bool)->bool{
  match op{
   Organize::Target(_)|Organize::Page(_)|Organize::Step(_)|Organize::Close=>true,
   Organize::Nudge(..)|Organize::Align(_)|Organize::Center(_)=>!tiled&&self.precision_position(op,frame).is_some_and(|p|p!=Self::positions(frame)[self.target]),
   #[cfg(not(feature="slint-about"))]
   Organize::SnapAxis(_)=>!tiled&&self.precision_position(op,frame).is_some_and(|p|p!=Self::positions(frame)[self.target]),
   #[cfg(not(feature="slint-about"))]
   Organize::ToggleDragSnap|Organize::CycleDragStrength|Organize::CycleDragScope|Organize::CycleDragAxis=>true,
   #[cfg(not(feature="slint-about"))]
   Organize::ToggleDragLock(slot)=>slot<2,
   #[cfg(not(feature="slint-about"))]
   Organize::ResetDrag=>self.drag_reset.enabled(self.drag_preferences()),
   #[cfg(not(feature="slint-about"))]
   Organize::SetVisibility(slot,show)=>frame.windows.get(slot).is_some_and(|w|if show{w.minimized||frame.front as usize!=slot+1}else{!w.minimized}),
   #[cfg(not(feature="slint-about"))]
   Organize::VisibilityReplay(redo)=>self.visibility_history.can_replay(redo,frame,tiled),
   Organize::Return=>self.from_settings||self.page!=Some(OrganizerPage::Home),
   Organize::Reveal=>!tiled&&frame.windows.iter().any(|w|w.minimized),
   Organize::Place(..)|Organize::Cascade|Organize::Swap|Organize::Save=>!tiled,
   Organize::Apply=>!tiled&&self.saved.is_some(),
   Organize::Forget=>self.saved.is_some(),
   #[cfg(not(feature="slint-about"))]
   Organize::UndoSavedEdit=>self.saved_edit.is_some(),
   #[cfg(not(feature="slint-about"))]
   Organize::RedoSavedEdit=>self.saved_redo.is_some(),
   #[cfg(not(feature="slint-about"))]
   Organize::ApplyWindow(slot)=>!tiled&&slot<2&&self.saved.is_some_and(|saved|Self::projected_positions(frame,saved)[slot]!=Self::positions(frame)[slot]),
   #[cfg(not(feature="slint-about"))]
   Organize::PreviewPick(x,y)=>x<=2&&y<=2,
   #[cfg(not(feature="slint-about"))]
   Organize::PreviewPair(_)|Organize::PreviewSwap|Organize::PreviewCascade=>!tiled,
   #[cfg(not(feature="slint-about"))]
   Organize::PreviewApply=>!tiled&&self.proposed_placement(frame).is_some_and(|p|p!=Self::positions(frame)),
   #[cfg(not(feature="slint-about"))]
   Organize::MapFree=>matches!(self.page,Some(OrganizerPage::PlacementMap|OrganizerPage::PairMap|OrganizerPage::SavedMap)),
   #[cfg(not(feature="slint-about"))]
   Organize::PreviewFocus(slot)=>self.focus_layout.can_preview(frame,slot,tiled),
   #[cfg(not(feature="slint-about"))]
   Organize::ApplyFocus=>self.focus_layout.proposed(frame,tiled).is_some(),
   #[cfg(not(feature="slint-about"))]
   Organize::RestoreFocus=>!self.focus_layout.has_review()&&self.focus_layout.can_restore(frame,tiled),
   #[cfg(not(feature="slint-about"))]
   Organize::ForgetFocus=>self.focus_layout.has_review()||self.focus_layout.has_reference(),
   Organize::Undo=>!tiled&&self.undo.is_some()&&self.observed==Some(Self::positions(frame)),
   Organize::Redo=>!tiled&&self.redo.is_some()&&self.observed==Some(Self::positions(frame)),
  }
 }
 fn act(&mut self,op:Organize,frame:&mut DesktopFrame){
  use self::Organize::*;
  self.synchronize(frame);
  #[cfg(not(feature="slint-about"))]
  self.invalidate_placement(frame);
  let before=Self::positions(frame);
  match op{
   Target(slot)=>{self.target=slot;self.message=b"";},
   Place(horizontal,vertical)=>{
    #[cfg(not(feature="slint-about"))]
    self.replace(frame,self.placement_position(frame,horizontal,vertical));
    #[cfg(feature="slint-about")]
    {
     let w=frame.windows[self.target];
     let x=((u32::from(frame.width-w.width)*u32::from(horizontal))/2) as u16;
     let y=48+((u32::from(frame.height-90-w.height)*u32::from(vertical))/2) as u16;
     let mut next=before;next[self.target]=(x,y);
     self.replace(frame,next);
    }
   },
   #[cfg(not(feature="slint-about"))]
   PreviewPick(x,y) if x<=2&&y<=2=>{
    self.placement_preview=Some(PlacementPreview{preset:PlacementIntent::Single(x,y),target:self.target,windows:frame.windows,extent:(frame.width,frame.height),stale:false});
    self.message=b"";
   },
   #[cfg(not(feature="slint-about"))]
   PreviewPick(..)=>{},
   #[cfg(not(feature="slint-about"))]
   PreviewPair(horizontal)=>{
    self.placement_preview=Some(PlacementPreview{preset:PlacementIntent::Pair(horizontal),target:self.target,windows:frame.windows,extent:(frame.width,frame.height),stale:false});
    self.message=b"";
   },
   #[cfg(not(feature="slint-about"))]
   PreviewCascade=>{
    self.placement_preview=Some(PlacementPreview{preset:PlacementIntent::Cascade,target:self.target,windows:frame.windows,extent:(frame.width,frame.height),stale:false});
    self.message=b"";
   },
   #[cfg(not(feature="slint-about"))]
   PreviewSwap=>{
    self.placement_preview=Some(PlacementPreview{preset:PlacementIntent::Swap,target:self.target,windows:frame.windows,extent:(frame.width,frame.height),stale:false});
    self.message=b"";
   },
   #[cfg(not(feature="slint-about"))]
   PreviewApply=>if let Some(next)=self.proposed_placement(frame){
    self.replace(frame,next);self.placement_preview=None;
   },
   Cascade=>self.replace(frame,Self::cascade_positions(frame)),
   Swap=>self.replace(frame,[before[1],before[0]]),
   Reveal=>{for w in &mut frame.windows{w.minimized=false;}self.message=b"BOTH WINDOWS VISIBLE";},
   Save=>{
    #[cfg(not(feature="slint-about"))]
    self.edit_saved(Some(before));
    #[cfg(feature="slint-about")]
    {self.saved=Some(before);}
    self.message=b"POSITIONS SAVED FOR SESSION";
   },
   Apply=>{if let Some(saved)=self.saved{self.replace(frame,saved);}},
   #[cfg(not(feature="slint-about"))]
   ApplyWindow(slot)=>{if let Some(saved)=self.saved.filter(|_|slot<2){
    let mut next=before;next[slot]=Self::projected_positions(frame,saved)[slot];
    self.replace(frame,next);
   }},
   Forget=>{
    #[cfg(not(feature="slint-about"))]
    self.edit_saved(None);
    #[cfg(feature="slint-about")]
    {self.saved=None;}
    self.message=b"SAVED POSITIONS CLEARED";
   },
   #[cfg(not(feature="slint-about"))]
   UndoSavedEdit=>{if let Some(previous)=self.saved_edit.take(){
    self.saved_redo=Some(self.saved);self.saved=previous;self.message=b"SAVED EDIT UNDONE";
   }},
   #[cfg(not(feature="slint-about"))]
   RedoSavedEdit=>{if let Some(next)=self.saved_redo.take(){
    self.saved_edit=Some(self.saved);self.saved=next;self.message=b"SAVED EDIT REDONE";
   }},
   Undo=>{if let Some(previous)=self.undo.take(){
    Self::apply_positions(frame,previous);self.redo=Some(before);
    self.observed=Some(Self::positions(frame));self.message=b"PREVIOUS POSITIONS RESTORED";
   }},
   Redo=>{if let Some(next)=self.redo.take(){
    Self::apply_positions(frame,next);self.undo=Some(before);
    self.observed=Some(Self::positions(frame));self.message=b"WINDOW POSITIONS REAPPLIED";
   }},
   Step(step)=>if matches!(step,1|8|24){self.precision_step=step;self.message=b"PRECISION STEP UPDATED";},
   #[cfg(not(feature="slint-about"))]
   ToggleDragSnap=>{self.drag_snap=!self.drag_snap;self.drag_reset.changed();self.message=if self.drag_snap{b"DRAG SNAP ENABLED"}else{b"DRAG SNAP DISABLED"};},
   #[cfg(not(feature="slint-about"))]
   CycleDragStrength=>{self.drag_strength=self.drag_strength.next();self.drag_reset.changed();self.message=b"DRAG RANGE UPDATED";},
   #[cfg(not(feature="slint-about"))]
   CycleDragScope=>{self.drag_scope=self.drag_scope.next();self.drag_reset.changed();self.message=b"DRAG TARGET UPDATED";},
   #[cfg(not(feature="slint-about"))]
   CycleDragAxis=>{self.drag_axis=self.drag_axis.next();self.drag_reset.changed();self.message=b"DRAG AXIS UPDATED";},
   #[cfg(not(feature="slint-about"))]
   ToggleDragLock(slot)=>if let Some(locked)=self.drag_lock.get_mut(slot){*locked=!*locked;self.drag_reset.changed();self.message=b"DRAG LOCK UPDATED";},
   #[cfg(not(feature="slint-about"))]
   ResetDrag=>if let Some((prefs,undo))=self.drag_reset.apply(self.drag_preferences()){
    self.set_drag_preferences(prefs);
    self.message=if undo{b"DRAG PREFS RESTORED"}else{b"DRAG PREFS RESET"};
   },
   Nudge(..)|Center(_)|Align(_)=>if let Some(position)=self.precision_position(op,frame){let mut next=before;next[self.target]=position;self.replace(frame,next);},
   #[cfg(not(feature="slint-about"))]
   SnapAxis(_)=>if let Some(position)=self.precision_position(op,frame){let mut next=before;next[self.target]=position;self.replace(frame,next);},
   #[cfg(not(feature="slint-about"))]
   PreviewFocus(_)|ApplyFocus|RestoreFocus|ForgetFocus|MapFree=>{}, // Manager owns focus-layout/tiled policy
   #[cfg(not(feature="slint-about"))]
   SetVisibility(..)|VisibilityReplay(_)=>{}, // Manager owns restore-layout and focus policy.
   Page(_)|Close|Return=>{},
  }
 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsPage { Home, Accessibility, Display, LayoutGuide, #[cfg(not(feature="slint-about"))] LayoutDetails, #[cfg(not(feature="slint-about"))] LayoutGaps, ScreenCheck(screen_check::Pattern), DisplayTools(display_tools::Page), Shortcuts, About, AboutScope, AboutSupport, Guide(help::Page),
 #[cfg(not(feature="slint-about"))] Calculator,
 #[cfg(not(feature="slint-about"))] DecimalCalculator,
 #[cfg(not(feature="slint-about"))] DecimalHistory(desktop_decimal_calculator::HistoryPage),
 #[cfg(not(feature="slint-about"))] CalculatorHistory(desktop_calculator::HistoryPage),
 #[cfg(not(feature="slint-about"))] Converter,
 #[cfg(not(feature="slint-about"))] Capacity,
 #[cfg(not(feature="slint-about"))] Utilities,
}
#[cfg(not(feature="slint-about"))]
#[path="desktop_calculator.rs"]
mod desktop_calculator;
#[cfg(not(feature="slint-about"))]
#[path="desktop_decimal_calculator.rs"]
mod desktop_decimal_calculator;
#[cfg(not(feature="slint-about"))]
#[path="desktop_converter.rs"]
mod desktop_converter;
#[cfg(not(feature="slint-about"))]
#[path="desktop_capacity.rs"]
mod desktop_capacity;
#[path="desktop_about.rs"]
mod about;
#[path="desktop_accessibility_extra.rs"]
mod desktop_accessibility_extra;
use self::desktop_accessibility_extra::{AccessTools,ENTER as ACCESS_TOOLS};

#[path="desktop_shortcuts_help.rs"]
mod help;
#[derive(Clone,Copy,PartialEq,Eq)]
enum ShellTheme{CrystalLight,CrystalDark,MinimalPearl,AuroraNature,PrismNight,WorkgridFocus}
use self::ShellTheme::{CrystalLight,CrystalDark,MinimalPearl,AuroraNature,PrismNight,WorkgridFocus};

type Rgb = (u32,u32,u32);
#[path="desktop_theme_tokens.rs"]
mod theme_tokens;
use self::theme_tokens::ShellPalette;

impl ShellTheme {
 fn palette(self) -> ShellPalette {
  match self {
   CrystalLight => theme_tokens::CRYSTAL_LIGHT,
   CrystalDark => theme_tokens::CRYSTAL_DARK,
   MinimalPearl => theme_tokens::MINIMAL_PEARL,
   AuroraNature => theme_tokens::AURORA_NATURE,
   PrismNight => theme_tokens::PRISM_NIGHT,
   WorkgridFocus => theme_tokens::WORKGRID_FOCUS,
  }
 }
}


#[derive(Clone,Copy)]
enum LauncherAction{Focus(u8),
 #[cfg(not(feature="slint-about"))]
 Notes,
 Appearance,Theme(ShellTheme),Back,Revert,Reset,SearchBack,SearchClear,
 #[cfg(not(feature="slint-about"))] SearchRecoverEdit,
 Settings(SettingsPage),DisplayTool(display_tools::Action),SettingsBack,SettingsClose,
 Setting(u8),ResetAccess,WindowLayout,CenterWindow,ShowTerminal,#[cfg(not(feature="slint-about"))] ShowFiles,Help(help::Action),
 CommandSlot(usize),CommandPage(bool), CommandRefine(CommandRefine),
 #[cfg(not(feature="slint-about"))] SearchCommands,
 #[cfg(not(feature="slint-about"))] SearchViews,
 #[cfg(not(feature="slint-about"))] CommandReviewToggle,
 #[cfg(not(feature="slint-about"))] CommandReviewBack,
 #[cfg(not(feature="slint-about"))] CommandReviewOpen,
 #[cfg(not(feature="slint-about"))] CommandPinRoute,
 #[cfg(not(feature="slint-about"))] CommandPinCancel,
 #[cfg(not(feature="slint-about"))] CommandPinSlot(usize),
 #[cfg(not(feature="slint-about"))] RecentOpen,
 #[cfg(not(feature="slint-about"))] RecentBack,
 #[cfg(not(feature="slint-about"))] RecentClear,
 #[cfg(not(feature="slint-about"))] RecentSlot(usize),
 #[cfg(not(feature="slint-about"))] RecentRemove,
 #[cfg(not(feature="slint-about"))] RecentRemoveCancel,
 #[cfg(not(feature="slint-about"))] RecentRestore,
 #[cfg(not(feature="slint-about"))] RecentRestoreReview,
 #[cfg(not(feature="slint-about"))] RecentRestoreCancel,
 #[cfg(not(feature="slint-about"))] RecentForget,
 #[cfg(not(feature="slint-about"))] QueryOpen,
 #[cfg(not(feature="slint-about"))] QueryBack,
 #[cfg(not(feature="slint-about"))] QuerySlot(usize),
 #[cfg(not(feature="slint-about"))] QueryClear,
 #[cfg(not(feature="slint-about"))] QueryUndo,
 #[cfg(not(feature="slint-about"))] FavoriteOpen,
 #[cfg(not(feature="slint-about"))] FavoriteBack,
 #[cfg(not(feature="slint-about"))] FavoriteSlot(usize),
 #[cfg(not(feature="slint-about"))] FavoriteToggle,
 #[cfg(not(feature="slint-about"))] FavoriteFirst,
 #[cfg(not(feature="slint-about"))] FavoriteOrder,
 #[cfg(not(feature="slint-about"))] FavoriteOrderBack,
 #[cfg(not(feature="slint-about"))] FavoriteOrderUndo,
 #[cfg(not(feature="slint-about"))] FavoriteShift(bool),
 #[cfg(not(feature="slint-about"))] FavoriteClear,
 #[cfg(not(feature="slint-about"))] FavoriteUndo,
 #[cfg(not(feature="slint-about"))] Calculator(desktop_calculator::Key),
 #[cfg(not(feature="slint-about"))] DecimalCalculator(desktop_decimal_calculator::DecimalKey),
 #[cfg(not(feature="slint-about"))] DecimalMode(bool),
 #[cfg(not(feature="slint-about"))] DecimalHistory(desktop_decimal_calculator::HistoryAction),
 #[cfg(not(feature="slint-about"))] CalculatorHistory(desktop_calculator::HistoryAction),
 #[cfg(not(feature="slint-about"))] Converter(desktop_converter::Key),
 #[cfg(not(feature="slint-about"))] Capacity(desktop_capacity::Key),
 #[cfg(not(feature="slint-about"))] UtilityHub,
 Studio(StudioAction),OpenOrganizer,OrganizerAction(Organize),Session(SessionAction)}
use self::LauncherAction::{Focus,Appearance,Theme,Back,Revert,Reset,SearchBack,SearchClear};

#[cfg(not(feature="slint-about"))]
#[path="desktop_drag_snap.rs"]
mod drag_snap;

#[path="desktop_appearance_studio.rs"]
mod appearance_studio;
use self::appearance_studio::{Action as StudioAction,Page as StudioPage,Studio,StyleSpec};

// Choice tables contain only bounded, compile-time panel coordinates. Keep
// them compact; expand before all dynamic hit-test and rendering arithmetic.
type ChoiceRect = (i16, i16, i16, i16);
const fn expand_choice_rect((x,bottom,w,h):ChoiceRect)->LauncherRect{
 (x as i32,bottom as i32,w as i32,h as i32)
}
type LauncherChoice = (ChoiceRect, LauncherAction, &'static [u8], &'static [u8]);
use self::LauncherAction::{OpenOrganizer,OrganizerAction};
const ORGANIZER_HOME:[LauncherChoice;if cfg!(feature="slint-about"){11}else{16}]=[
 ((32,270,180,32),OrganizerAction(Organize::Target(0)),b"TARGET FILES",b"FILES SELECTED"),
 ((224,270,180,32),OrganizerAction(Organize::Target(1)),b"TARGET TERMINAL",b"TERM SELECTED"),
 ((416,270,196,32),OrganizerAction(Organize::Page(OrganizerPage::Placement)),b"PLACE WINDOW",b""),
 ((32,233,180,32),OrganizerAction(Organize::Swap),b"SWAP POSITIONS",b""),
 ((224,233,180,32),OrganizerAction(Organize::Cascade),b"CASCADE",b""),
 ((416,233,196,32),OrganizerAction(Organize::Page(OrganizerPage::Memory)),b"LAYOUT MEMORY",b""),
 ((32,196,180,32),OrganizerAction(Organize::Reveal),b"SHOW BOTH",b""),
 ((224,196,180,32),OrganizerAction(Organize::Close),b"CLOSE",b""),
 ((416,196,196,32),OrganizerAction(Organize::Return),b"BACK TO SETTINGS",b""),
 ((32,172,180,22),OrganizerAction(Organize::Page(OrganizerPage::Precision)),b"PRECISION MOVE",b""),
 ((224,172,180,22),OrganizerAction(Organize::Page(OrganizerPage::Alignment)),b"PEER ALIGNMENT",b""),
 #[cfg(not(feature="slint-about"))]
 ((416,172,196,22),OrganizerAction(Organize::Page(OrganizerPage::PairFit)),b"PAIR FIT",b""),
 #[cfg(not(feature="slint-about"))]
 ((32,89,180,32),OrganizerAction(Organize::Page(OrganizerPage::FocusMode)),b"FOCUS LAYOUT",b""),
 #[cfg(not(feature="slint-about"))]
 ((224,89,180,32),OrganizerAction(Organize::ToggleDragSnap),b"DRAG SNAP OFF",b"DRAG SNAP ON"),
 #[cfg(not(feature="slint-about"))]
 ((416,89,196,32),OrganizerAction(Organize::CycleDragStrength),b"SNAP 8 PX",b""),
 #[cfg(not(feature="slint-about"))]
 ((416,308,196,26),OrganizerAction(Organize::Page(OrganizerPage::Visibility)),b"VISIBILITY",b""),
];
#[cfg(not(feature="slint-about"))]
const ORGANIZER_VISIBILITY:[LauncherChoice;8]=[
 ((32,270,180,32),OrganizerAction(Organize::SetVisibility(0,false)),b"HIDE FILES",b""),
 ((224,270,180,32),OrganizerAction(Organize::SetVisibility(0,true)),b"SHOW FILES",b""),
 ((32,233,180,32),OrganizerAction(Organize::SetVisibility(1,false)),b"HIDE TERM",b""),
 ((224,233,180,32),OrganizerAction(Organize::SetVisibility(1,true)),b"SHOW TERM",b""),
 ((416,233,196,32),OrganizerAction(Organize::Reveal),b"SHOW BOTH",b""),
 ((32,89,180,32),OrganizerAction(Organize::Return),b"BACK",b""),
 ((224,89,180,32),OrganizerAction(Organize::VisibilityReplay(false)),b"UNDO VIS",b""),
 ((416,89,196,32),OrganizerAction(Organize::VisibilityReplay(true)),b"REDO VIS",b""),
];
#[cfg(not(feature="slint-about"))]
const ORGANIZER_FOCUS:[LauncherChoice;6]=[
 ((32,270,180,32),OrganizerAction(Organize::PreviewFocus(0)),b"FOCUS FILES",b""),
 ((224,270,180,32),OrganizerAction(Organize::PreviewFocus(1)),b"FOCUS TERMINAL",b""),
 ((416,270,196,32),OrganizerAction(Organize::ForgetFocus),b"FORGET REF",b""),
 ((32,89,180,32),OrganizerAction(Organize::Return),b"BACK",b""),
 ((224,89,180,32),OrganizerAction(Organize::ApplyFocus),b"APPLY FOCUS",b""),
 ((416,89,196,32),OrganizerAction(Organize::RestoreFocus),b"RESTORE EXACT",b""),
];
#[cfg(not(feature="slint-about"))]
const ORGANIZER_PAIR_FIT:[LauncherChoice;7]=[
 ((32,270,180,32),OrganizerAction(Organize::PreviewPair(true)),b"SIDE BY SIDE",b"SIDE BY SIDE"),
 ((224,270,180,32),OrganizerAction(Organize::PreviewPair(false)),b"STACKED",b"STACKED"),
 ((416,270,196,32),OrganizerAction(Organize::PreviewSwap),b"SWAP PREVIEW",b"SWAP PREVIEW"),
 ((416,308,196,26),OrganizerAction(Organize::Page(OrganizerPage::PairMap)),b"COMPARE MAP",b""),
 ((32,89,180,32),OrganizerAction(Organize::Return),b"BACK",b""),
 // Keep the title band clear; Cascade is a preview action, not a header.
 ((224,89,180,32),OrganizerAction(Organize::PreviewCascade),b"CASCADE",b"CASCADE"),
 ((416,89,196,32),OrganizerAction(Organize::PreviewApply),b"APPLY PAIR",b""),
];
const fn precision_choice(x:i16,y:i16,op:Organize,label:&'static [u8],selected:&'static [u8])->LauncherChoice{
 ((x,y,180,32),OrganizerAction(op),label,selected)
}
const ORGANIZER_PRECISION:[LauncherChoice;if cfg!(feature="slint-about"){10}else{16}]=[
 precision_choice(32,270,Organize::Nudge(-1,0),b"MOVE LEFT",b""),
 precision_choice(224,270,Organize::Nudge(1,0),b"MOVE RIGHT",b""),
 precision_choice(416,270,Organize::Step(1),b"STEP 1 PX",b"STEP 1 PX ON"),
 precision_choice(32,233,Organize::Nudge(0,-1),b"MOVE UP",b""),
 precision_choice(224,233,Organize::Nudge(0,1),b"MOVE DOWN",b""),
 precision_choice(416,233,Organize::Step(8),b"STEP 8 PX",b"STEP 8 PX ON"),
 precision_choice(32,196,Organize::Center(true),b"CENTER X",b""),
 precision_choice(224,196,Organize::Center(false),b"CENTER Y",b""),
 precision_choice(416,196,Organize::Step(24),b"STEP 24 PX",b"STEP 24 PX ON"),
 #[cfg(not(feature="slint-about"))]
 ((224,172,180,22),OrganizerAction(Organize::SnapAxis(true)),b"SNAP X STEP",b""),
 #[cfg(not(feature="slint-about"))]
 ((416,172,196,22),OrganizerAction(Organize::SnapAxis(false)),b"SNAP Y STEP",b""),
 #[cfg(not(feature="slint-about"))]
 ((32,89,180,32),OrganizerAction(Organize::ToggleDragLock(0)),b"FILES DRAG ON",b"FILES LOCKED"),
 #[cfg(not(feature="slint-about"))]
 ((224,89,180,32),OrganizerAction(Organize::ToggleDragLock(1)),b"TERM DRAG ON",b"TERM LOCKED"),
 #[cfg(not(feature="slint-about"))]
 ((416,89,196,32),OrganizerAction(Organize::ResetDrag),b"RESET DRAG",b""),
 #[cfg(not(feature="slint-about"))]
 ((416,308,196,26),OrganizerAction(Organize::Page(OrganizerPage::DragSettings)),b"DRAG SETTINGS",b""),
 ((32,172,180,22),OrganizerAction(Organize::Return),b"BACK",b""),
];
#[cfg(not(feature="slint-about"))]
const ORGANIZER_DRAG_SETTINGS:[LauncherChoice;8]=[
 ((32,270,180,32),OrganizerAction(Organize::ToggleDragSnap),b"DRAG SNAP OFF",b"DRAG SNAP ON"),
 ((224,270,180,32),OrganizerAction(Organize::CycleDragStrength),b"SNAP 8 PX",b""),
 ((416,270,196,32),OrganizerAction(Organize::CycleDragScope),b"SNAP BOTH",b""),
 ((32,233,180,32),OrganizerAction(Organize::CycleDragAxis),b"AXIS FREE",b""),
 ((224,233,180,32),OrganizerAction(Organize::ToggleDragLock(0)),b"FILES DRAG ON",b"FILES LOCKED"),
 ((416,233,196,32),OrganizerAction(Organize::ToggleDragLock(1)),b"TERM DRAG ON",b"TERM LOCKED"),
 ((416,89,196,32),OrganizerAction(Organize::ResetDrag),b"RESET DRAG",b""),
 ((32,89,180,32),OrganizerAction(Organize::Return),b"BACK",b""),
];
const ORGANIZER_ALIGNMENT:[LauncherChoice;if cfg!(feature="slint-about"){7}else{9}]=[
 precision_choice(32,270,Organize::Align(0),b"ALIGN LEFT",b""),
 precision_choice(224,270,Organize::Align(1),b"ALIGN RIGHT",b""),
 precision_choice(416,270,Organize::Align(2),b"ALIGN TOP",b""),
 precision_choice(32,233,Organize::Align(3),b"ALIGN BOTTOM",b""),
 precision_choice(224,233,Organize::Align(4),b"MATCH CENTER X",b""),
 precision_choice(416,233,Organize::Align(5),b"MATCH CENTER Y",b""),
 precision_choice(32,196,Organize::Return,b"BACK",b""),
 #[cfg(not(feature="slint-about"))]
 precision_choice(224,196,Organize::CycleDragScope,b"SNAP BOTH",b""),
 #[cfg(not(feature="slint-about"))]
 precision_choice(416,196,Organize::CycleDragAxis,b"AXIS FREE",b""),
];
const ORGANIZER_PLACE:[LauncherChoice;if cfg!(feature="slint-about"){9}else{10}]=[
 ((32,270,180,32),OrganizerAction(Organize::Place(0,0)),b"TOP LEFT",b""),
 ((224,270,180,32),OrganizerAction(Organize::Place(1,0)),b"TOP EDGE",b""),
 ((416,270,196,32),OrganizerAction(Organize::Place(2,0)),b"TOP RIGHT",b""),
 ((32,233,180,32),OrganizerAction(Organize::Place(0,1)),b"LEFT EDGE",b""),
 ((224,233,180,32),OrganizerAction(Organize::Return),b"BACK",b""),
 ((416,233,196,32),OrganizerAction(Organize::Place(2,1)),b"RIGHT EDGE",b""),
 ((32,196,180,32),OrganizerAction(Organize::Place(0,2)),b"BOTTOM LEFT",b""),
 ((224,196,180,32),OrganizerAction(Organize::Place(1,2)),b"BOTTOM EDGE",b""),
 ((416,196,196,32),OrganizerAction(Organize::Place(2,2)),b"BOTTOM RIGHT",b""),
 #[cfg(not(feature="slint-about"))]
 ((416,89,196,32),OrganizerAction(Organize::Page(OrganizerPage::PlacementPreview)),b"PREVIEW PLACE",b""),
];
#[cfg(not(feature="slint-about"))]
const fn preview_pick(choice:LauncherChoice)->LauncherChoice{
 let (rect,action,label,_)=choice;
 match action{
  OrganizerAction(Organize::Place(x,y))=>(rect,OrganizerAction(Organize::PreviewPick(x,y)),label,label),
  _=>(rect,action,label,b""),
 }
}
#[cfg(not(feature="slint-about"))]
const ORGANIZER_PLACEMENT_PREVIEW:[LauncherChoice;12]=[
 preview_pick(ORGANIZER_PLACE[0]),preview_pick(ORGANIZER_PLACE[1]),preview_pick(ORGANIZER_PLACE[2]),
 preview_pick(ORGANIZER_PLACE[3]),preview_pick(ORGANIZER_PLACE[4]),preview_pick(ORGANIZER_PLACE[5]),
 preview_pick(ORGANIZER_PLACE[6]),preview_pick(ORGANIZER_PLACE[7]),preview_pick(ORGANIZER_PLACE[8]),
 ((416,89,196,32),OrganizerAction(Organize::PreviewApply),b"APPLY MOVE",b""),
 // Reserve the entire 252px heading oracle and keep both controls separate.
 ((296,308,142,26),OrganizerAction(Organize::PreviewPick(1,1)),b"CENTER",b"CENTER"),
 ((450,308,162,26),OrganizerAction(Organize::Page(OrganizerPage::PlacementMap)),b"COMPARE MAP",b""),
];
#[cfg(not(feature="slint-about"))]
const ORGANIZER_PLACEMENT_MAP:[LauncherChoice;2]=[
 ((416,89,196,32),OrganizerAction(Organize::Return),b"BACK PREVIEW",b""),
 ((416,308,196,26),OrganizerAction(Organize::MapFree),b"FREE SPACE",b""),
];
const ORGANIZER_MEMORY:&[LauncherChoice]=&[
 ((32,270,180,32),OrganizerAction(Organize::Save),b"SAVE POSITIONS",b""),
 ((224,270,180,32),OrganizerAction(Organize::Apply),b"APPLY SAVED",b""),
 ((416,270,196,32),OrganizerAction(Organize::Forget),b"FORGET SAVED",b""),
 ((32,233,180,32),OrganizerAction(Organize::Undo),b"UNDO MOVE",b""),
 ((224,233,180,32),OrganizerAction(Organize::Redo),b"REDO MOVE",b""),
 ((416,233,196,32),OrganizerAction(Organize::Return),b"BACK",b""),
 #[cfg(not(feature="slint-about"))]
 ((32,196,180,32),OrganizerAction(Organize::Page(OrganizerPage::Review)),b"REVIEW SAVED",b""),
 #[cfg(not(feature="slint-about"))]
 ((224,196,180,32),OrganizerAction(Organize::UndoSavedEdit),b"UNDO REFERENCE",b""),
 #[cfg(not(feature="slint-about"))]
 ((416,196,196,32),OrganizerAction(Organize::RedoSavedEdit),b"REDO REFERENCE",b""),
];
#[cfg(not(feature="slint-about"))]
const ORGANIZER_REVIEW:[LauncherChoice;6]=[
 ((32,196,180,32),OrganizerAction(Organize::Return),b"BACK",b""),
 ((224,196,180,32),OrganizerAction(Organize::Apply),b"APPLY SAVED",b""),
 ((416,196,196,32),OrganizerAction(Organize::Close),b"CLOSE",b""),
 ((32,86,180,32),OrganizerAction(Organize::ApplyWindow(0)),b"APPLY FILES",b""),
 ((224,86,180,32),OrganizerAction(Organize::ApplyWindow(1)),b"APPLY TERMINAL",b""),
 ((416,308,196,26),OrganizerAction(Organize::Page(OrganizerPage::SavedMap)),b"COMPARE MAP",b""),
];
#[cfg(not(feature="slint-about"))]
const ORGANIZER_SAVED_MAP:[LauncherChoice;2]=[
 ((416,89,196,32),OrganizerAction(Organize::Return),b"BACK REVIEW",b""),
 ((416,308,196,26),OrganizerAction(Organize::MapFree),b"FREE SPACE",b""),
];
const APPS_VIEW: &[LauncherChoice] = &[
 ((32, 177, 316, 32), Focus(1), b"1  FILE MANAGER", b""),
 ((32, 141, 316, 32), Focus(2), b"2  TERMINAL", b""),
 ((32, 104, if cfg!(feature="slint-about"){316}else{153}, 32), Appearance, b"APPEARANCE", b""),
 #[cfg(not(feature="slint-about"))]
 ((195, 104, 153, 32), LauncherAction::Notes, b"NOTES", b""),
 #[cfg(not(feature="slint-about"))]
 ((264, 69, 84, 24), LauncherAction::UtilityHub, b"TOOLS", b""),
];
#[cfg(not(feature="slint-about"))]
const APPS_TOUR_VIEW:[LauncherChoice;6]=[
 APPS_VIEW[0],APPS_VIEW[1],APPS_VIEW[2],APPS_VIEW[3],APPS_VIEW[4],
 ((32,214,108,27),LauncherAction::Help(help::Action::AppsTourBack),b"TOUR",b""),
];
const APPEARANCE_VIEW: [LauncherChoice;10] = [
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
 ((32, 69, 316, 25), LauncherAction::Studio(StudioAction::Open), b"THEME STUDIO", b""),
];

use self::LauncherAction::{Settings,SettingsBack,SettingsClose,Setting,ResetAccess,WindowLayout,CenterWindow,ShowTerminal};
const WIDE_POINTER:u8=1;
const MONO_POINTER:u8=2;
const HIGH_CONTRAST:u8=4;
const STRONG_FOCUS:u8=8;
const FLAT_WALLPAPER:u8=16;
const SETTINGS_HOME: [LauncherChoice;7] = [
 ((32,251,316,32),Settings(SettingsPage::Accessibility),b"ACCESSIBILITY",b""),
 ((32,214,316,32),Settings(SettingsPage::Display),b"DISPLAY AND WINDOWS",b""),
 ((32,177,316,32),Settings(SettingsPage::Shortcuts),b"SHORTCUTS",b""),
 ((32,141,316,32),Appearance,b"APPEARANCE",b""),
 ((32,104,153,32),OpenOrganizer,b"ORGANIZE",b""),
 about::HOME_ENTRY,
 ((195,104,153,32),SettingsClose,b"CLOSE",b""),
];
#[cfg(not(feature="slint-about"))]
const UTILITY_CHOICES:[LauncherChoice;4]=[
 // Full-width, equally sized tools in the same order as keyboard focus.
 ((32,214,316,24),Settings(SettingsPage::Calculator),b"CALCULATOR",b""),
 ((32,164,316,24),Settings(SettingsPage::Converter),b"CONVERTER",b""),
 ((32,114,316,24),Settings(SettingsPage::Capacity),b"DATA SIZE",b""),
 ((32,69,316,24),Settings(SettingsPage::Home),b"BACK",b""),
];
const SETTINGS_ACCESS: [LauncherChoice;8] = [
 ((32,251,316,32),Setting(WIDE_POINTER),b"LARGE POINTER",b"LARGE POINTER ON"),
 ((32,214,316,32),Setting(MONO_POINTER),b"MONO POINTER",b"MONO POINTER ON"),
 ((32,177,316,32),Setting(HIGH_CONTRAST),b"HIGH CONTRAST",b"HIGH CONTRAST ON"),
 ((32,141,316,32),Setting(STRONG_FOCUS),b"STRONG FOCUS",b"STRONG FOCUS ON"),
 ((32,104,316,32),Setting(FLAT_WALLPAPER),b"FLAT WALLPAPER",b"FLAT WALLPAPER ON"),
 ((32,69,153,24),SettingsBack,b"BACK",b""),
 ((195,69,153,24),ResetAccess,b"RESET",b""),
 ((224,285,124,22),Setting(ACCESS_TOOLS),b"ADVANCED",b""),
];
#[path="desktop_layout_guide.rs"]
mod layout_guide;
#[path="desktop_display_tools.rs"]
mod display_tools;
#[path="desktop_screen_check.rs"]
mod screen_check;
const SETTINGS_DISPLAY: [LauncherChoice;7] = [
 ((32,214,316,32),WindowLayout,b"TILE WINDOWS",b"RESTORE WINDOW POSITIONS"),
 ((32,177,316,32),CenterWindow,b"CENTER ACTIVE WINDOW",b""),
 ((32,141,153,32),ShowTerminal,b"SHOW TERMINAL",b""),
 screen_check::DISPLAY_ENTRY,
 layout_guide::DISPLAY_ENTRY,
 ((32,104,100,32),SettingsBack,b"BACK",b""),
 display_tools::DISPLAY_ENTRY,
];
const SEARCH_VIEW: &[LauncherChoice] = &[
 ((32, 214, 153, 32), SearchBack, b"BACK", b""),
 ((195, 214, 153, 32), SearchClear, b"CLEAR", b""),
 ((32, 141, 316, 32), Focus(1), b"FILE MANAGER", b""),
 ((32, 104, 316, 32), Focus(2), b"TERMINAL", b""),
 #[cfg(not(feature="slint-about"))]
 ((32, 69, 316, 24), LauncherAction::Notes, b"NOTES", b""),
 #[cfg(not(feature="slint-about"))]
 (COMMAND_CHOICE_RECT, LauncherAction::SearchCommands, b"COMMANDS", b""),
 #[cfg(not(feature="slint-about"))]
 ((32, 104, 316, 32), LauncherAction::SearchViews, b"FIND IN COMMANDS", b""),
 #[cfg(not(feature="slint-about"))]
 ((112,214,73,32),LauncherAction::SearchRecoverEdit,b"UNDO",b""),
];

const COMMAND_VIEW:&[LauncherChoice]=&[
 ((32,286,153,26),SearchBack,b"APP SEARCH",b""),
 ((195,286,153,26),SearchClear,b"CLEAR",b""),
 ((32,222,316,28),LauncherAction::CommandSlot(0),b"",b""),
 ((32,190,316,28),LauncherAction::CommandSlot(1),b"",b""),
 ((32,158,316,28),LauncherAction::CommandSlot(2),b"",b""),
 ((32,126,316,28),LauncherAction::CommandSlot(3),b"",b""),
 #[cfg(feature="slint-about")]
 ((32,92,153,24),LauncherAction::CommandPage(false),b"PREVIOUS",b""),
 #[cfg(feature="slint-about")]
 ((195,92,153,24),LauncherAction::CommandPage(true),b"NEXT",b""),
 #[cfg(not(feature="slint-about"))]
 ((32,92,100,24),LauncherAction::CommandPage(false),b"PREV",b""),
 #[cfg(not(feature="slint-about"))]
 ((248,92,100,24),LauncherAction::CommandPage(true),b"NEXT",b""),
 ((32,430,153,18),LauncherAction::CommandRefine(CommandRefine::Scope),b"",b""),
 ((195,430,153,18),LauncherAction::CommandRefine(CommandRefine::Match),b"",b""),
 ((32,410,153,18),LauncherAction::CommandRefine(CommandRefine::Sort),b"",b""),
 ((195,410,153,18),LauncherAction::CommandRefine(CommandRefine::Alias),b"",b""),
 ((32,390,153,18),LauncherAction::CommandRefine(CommandRefine::Word),b"",b""),
 ((195,390,153,18),LauncherAction::CommandRefine(CommandRefine::Reset),b"",b""),
 ((32,370,153,18),LauncherAction::CommandRefine(CommandRefine::First),b"",b""),
 ((195,370,153,18),LauncherAction::CommandRefine(CommandRefine::Last),b"",b""),
 #[cfg(feature="slint-about")]
 ((32,350,153,16),LauncherAction::CommandRefine(CommandRefine::UndoClear),b"",b""),
 #[cfg(not(feature="slint-about"))]
 ((32,352,153,18),LauncherAction::CommandRefine(CommandRefine::UndoClear),b"",b""),
 #[cfg(not(feature="slint-about"))]
 ((195,352,153,18),LauncherAction::CommandRefine(CommandRefine::RecoverRules),b"",b""),
 #[cfg(not(feature="slint-about"))]
 ((140,92,100,24),LauncherAction::RecentOpen,b"RECENT",b""),
 #[cfg(not(feature="slint-about"))]
 ((32,145,316,28),LauncherAction::CommandRefine(CommandRefine::Relax),b"",b""),
 #[cfg(not(feature="slint-about"))]
 ((232,68,116,24),LauncherAction::CommandReviewToggle,b"REVIEW",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_REVIEW_VIEW:&[LauncherChoice]=&[
 ((32,92,153,24),LauncherAction::CommandReviewBack,b"BACK",b""),
 ((32,286,153,26),LauncherAction::FavoriteFirst,b"MOVE FIRST",b""),
 ((195,286,153,26),LauncherAction::FavoriteToggle,b"FAVORITE",b""),
 ((195,68,153,24),LauncherAction::CommandPinRoute,b"PIN ROUTE",b""),
 ((195,92,153,24),LauncherAction::CommandReviewOpen,b"OPEN VIEW",b""),
 ((32,68,153,24),LauncherAction::FavoriteOrder,b"ORDER",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_PIN_VIEW:&[LauncherChoice]=&[
 ((32,92,316,24),LauncherAction::CommandPinCancel,b"CANCEL",b""),
 ((32,141,153,28),LauncherAction::CommandPinSlot(0),b"PIN LEFT",b""),
 ((195,141,153,28),LauncherAction::CommandPinSlot(1),b"PIN RIGHT",b""),
];

#[cfg(not(feature="slint-about"))]
const COMMAND_RECENT_REVIEW_VIEW:&[LauncherChoice]=&[
 ((32,92,153,24),LauncherAction::CommandReviewBack,b"BACK",b""),
 ((195,68,153,24),LauncherAction::RecentRemove,b"REMOVE",b""),
 ((32,286,153,26),LauncherAction::FavoriteFirst,b"MOVE FIRST",b""),
 ((195,286,153,26),LauncherAction::FavoriteToggle,b"FAVORITE",b""),
 ((195,92,153,24),LauncherAction::CommandReviewOpen,b"OPEN VIEW",b""),
 ((32,68,153,24),LauncherAction::FavoriteOrder,b"ORDER",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_FAVORITE_ORDER_VIEW:&[LauncherChoice]=&[
 ((32,119,153,28),LauncherAction::FavoriteShift(false),b"MOVE UP",b""),
 ((195,119,153,28),LauncherAction::FavoriteShift(true),b"MOVE DOWN",b""),
 ((32,85,153,24),LauncherAction::FavoriteOrderBack,b"BACK REVIEW",b""),
 ((195,85,153,24),LauncherAction::FavoriteOrderUndo,b"UNDO MOVE",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_FAVORITE_ORDER_LARGE_VIEW:&[LauncherChoice]=&[
 ((32,109,153,28),LauncherAction::FavoriteShift(false),b"MOVE UP",b""),
 ((195,109,153,28),LauncherAction::FavoriteShift(true),b"MOVE DOWN",b""),
 ((32,75,153,24),LauncherAction::FavoriteOrderBack,b"BACK REVIEW",b""),
 ((195,75,153,24),LauncherAction::FavoriteOrderUndo,b"UNDO MOVE",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_RECENT_REMOVE_VIEW:&[LauncherChoice]=&[
 ((32,92,153,24),LauncherAction::RecentRemoveCancel,b"CANCEL",b""),
 ((195,92,153,24),LauncherAction::RecentRemove,b"REMOVE",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_RECENT_VIEW:&[LauncherChoice]=&[
 ((32,222,316,28),LauncherAction::RecentSlot(0),b"",b""),
 ((32,190,316,28),LauncherAction::RecentSlot(1),b"",b""),
 ((32,158,316,28),LauncherAction::RecentSlot(2),b"",b""),
 ((32,126,316,28),LauncherAction::RecentSlot(3),b"",b""),
 ((32,92,153,24),LauncherAction::RecentBack,b"BACK",b""),
 ((195,92,153,24),LauncherAction::RecentClear,b"CLEAR LIST",b""),
 ((195,286,153,26),LauncherAction::FavoriteOpen,b"FAVORITES",b""),
 ((32,68,153,24),LauncherAction::RecentRestoreReview,b"REVIEW ITEM",b""),
 ((195,68,153,24),LauncherAction::RecentRestore,b"UNDO REMOVE",b""),
 ((32,286,153,26),LauncherAction::QueryOpen,b"QUERIES",b""),
];
#[cfg(not(feature="slint-about"))]
const QUERY_HISTORY_VIEW:&[LauncherChoice]=&[
 ((32,222,316,28),LauncherAction::QuerySlot(0),b"",b""),
 ((32,190,316,28),LauncherAction::QuerySlot(1),b"",b""),
 ((32,158,316,28),LauncherAction::QuerySlot(2),b"",b""),
 ((32,126,316,28),LauncherAction::QuerySlot(3),b"",b""),
 ((32,92,316,24),LauncherAction::QueryBack,b"BACK TO RECENT",b""),
 ((32,286,153,26),LauncherAction::QueryUndo,b"UNDO RECALL",b""),
 ((195,286,153,26),LauncherAction::QueryClear,b"CLEAR LIST",b""),
];
#[cfg(not(feature="slint-about"))]
const QUERY_CLEAR_VIEW:&[LauncherChoice]=&[
 ((32,92,153,24),LauncherAction::QueryBack,b"CANCEL",b""),
 ((195,92,153,24),LauncherAction::QueryClear,b"CLEAR",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_RECENT_RESTORE_VIEW:&[LauncherChoice]=&[
 ((32,92,153,24),LauncherAction::RecentRestoreCancel,b"CANCEL",b""),
 ((195,92,153,24),LauncherAction::RecentRestore,b"RESTORE",b""),
 ((32,68,316,24),LauncherAction::RecentForget,b"FORGET REMOVED",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_FAVORITE_VIEW:&[LauncherChoice]=&[
 ((32,222,316,28),LauncherAction::FavoriteSlot(0),b"",b""),
 ((32,190,316,28),LauncherAction::FavoriteSlot(1),b"",b""),
 ((32,158,316,28),LauncherAction::FavoriteSlot(2),b"",b""),
 ((32,126,316,28),LauncherAction::FavoriteSlot(3),b"",b""),
 ((32,92,316,24),LauncherAction::FavoriteBack,b"BACK TO RECENT",b""),
 ((195,286,153,26),LauncherAction::FavoriteClear,b"CLEAR LIST",b""),
 ((195,68,153,24),LauncherAction::FavoriteUndo,b"UNDO EDIT",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_FAVORITE_CLEAR_VIEW:&[LauncherChoice]=&[
 ((32,92,153,24),LauncherAction::FavoriteBack,b"CANCEL",b""),
 ((195,92,153,24),LauncherAction::FavoriteClear,b"CLEAR",b""),
];
#[cfg(not(feature="slint-about"))]
const COMMAND_RECENT_CLEAR_VIEW:&[LauncherChoice]=&[
 ((32,92,153,24),LauncherAction::RecentBack,b"CANCEL",b""),
 ((195,92,153,24),LauncherAction::RecentClear,b"CLEAR",b""),
];

// Keep each full word when it fits; an oversized token still advances.
#[cfg(not(feature="slint-about"))]
fn command_alias_line(bytes:&[u8])->usize{
 if bytes.len()<=23{return bytes.len();}
 bytes[..24].iter().rposition(|&b|b==b' ').filter(|&n|n>0).unwrap_or(23)
}

// One bounded editable lane: native large labels use 18px cells when
// the entire query fits, otherwise 12px cells with 21px-tall glyphs.
// The cursor and pointer mapping share the same horizontal pitch.
#[cfg(not(feature="slint-about"))]
fn search_query_pitch(len:usize,large:bool)->usize{
 if large&&len<=10{18}else{12}
}

const SEARCH_CAPACITY:usize=16;
#[derive(Clone, Default)]
struct AppSearch { bytes:[u8;SEARCH_CAPACITY], len:usize, commands:Option<ActionPalette>,
 #[cfg(not(feature="slint-about"))] cursor:usize,
 #[cfg(not(feature="slint-about"))] rejected:bool,
 #[cfg(not(feature="slint-about"))] cleared_query:Option<([u8;SEARCH_CAPACITY],usize,usize,bool)>,
 #[cfg(not(feature="slint-about"))] previous_edit:Option<([u8;SEARCH_CAPACITY],usize,usize,bool)>,
 #[cfg(not(feature="slint-about"))] edit_undone:bool,
 #[cfg(not(feature="slint-about"))] commands_parked:bool,
 #[cfg(not(feature="slint-about"))] recent_open:bool,
 #[cfg(not(feature="slint-about"))] query_open:bool,
 #[cfg(not(feature="slint-about"))] query_clear:bool,
 #[cfg(not(feature="slint-about"))] query_undo:Option<(ActionPalette,shell_action_index::QuerySnapshot)>,
 #[cfg(not(feature="slint-about"))] favorite_open:bool,
 #[cfg(not(feature="slint-about"))] favorite_clear:bool,
 #[cfg(not(feature="slint-about"))] favorite_order:bool,
 #[cfg(not(feature="slint-about"))] recent_clear:bool,
 #[cfg(not(feature="slint-about"))] recent_remove:bool,
 #[cfg(not(feature="slint-about"))] recent_restore_review:bool,
 #[cfg(not(feature="slint-about"))] pin_review:bool,
 #[cfg(not(feature="slint-about"))] app_mask:u8,
 #[cfg(not(feature="slint-about"))] view_match:bool,
}
impl AppSearch{
 fn active_commands(&self)->Option<&ActionPalette>{
  #[cfg(not(feature="slint-about"))]
  if self.commands_parked{return None;}
  self.commands.as_ref()
 }
 fn active_commands_mut(&mut self)->Option<&mut ActionPalette>{
  #[cfg(not(feature="slint-about"))]
  if self.commands_parked{return None;}
  self.commands.as_mut()
 }
 fn key(&mut self,key:u8){
  if key==0{*self=Self::default();return;}
  #[cfg(not(feature="slint-about"))]
  if self.recent_open||self.query_open||self.favorite_open||self.pin_review{return;}
  #[cfg(not(feature="slint-about"))] {self.query_undo=None;}
  if let Some(palette)=self.active_commands_mut(){palette.key(key);return;}
  #[cfg(feature="slint-about")]
  match key{
   8|127 if self.len>0=>{self.len-=1;self.bytes[self.len]=0;},
   k if self.len<SEARCH_CAPACITY && (k.is_ascii_alphanumeric()||k==b' ')=>{
    self.bytes[self.len]=k.to_ascii_uppercase();self.len+=1;
   },
   _=>{},
  }
  #[cfg(not(feature="slint-about"))] {
   let prior=(self.bytes,self.len,self.cursor,self.rejected);
   use shell_action_index::QueryChange;
   match shell_action_index::query_edit(&mut self.bytes,&mut self.len,&mut self.cursor,&mut self.rejected,key){
    QueryChange::Text=>{self.cleared_query=None;self.previous_edit=Some(prior);self.edit_undone=false;self.refresh_query_matches();},
    QueryChange::Rejected|QueryChange::Recovered=>self.refresh_query_matches(),
    _=>{},
   }
  }
 }
 fn clear_query(&mut self){
  self.bytes.fill(0);self.len=0;
  #[cfg(not(feature="slint-about"))] {self.cursor=0;self.rejected=false;self.app_mask=0;self.view_match=false;self.cleared_query=None;self.previous_edit=None;self.edit_undone=false;}
 }
 #[cfg(not(feature="slint-about"))]
 fn refresh_query_matches(&mut self){
  if self.rejected{self.app_mask=0;self.view_match=false;return;}
  self.app_mask=shell_action_index::app_search_mask(self.query());
  self.view_match=shell_action_index::has_view_match(self.query());
 }
 #[cfg(not(feature="slint-about"))]
 fn can_recover_edit(&self)->bool{self.active_commands().is_none()&&self.previous_edit.is_some()}
 #[cfg(not(feature="slint-about"))]
 fn recover_edit(&mut self){
  if !self.can_recover_edit(){return;}
  if let Some((bytes,len,cursor,rejected))=self.previous_edit{
   self.previous_edit=Some((self.bytes,self.len,self.cursor,self.rejected));
   self.bytes=bytes;self.len=len;self.cursor=cursor.min(len);self.rejected=rejected;self.edit_undone=!self.edit_undone;
   self.refresh_query_matches();
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn can_restore_query(&self)->bool{self.active_commands().is_none()&&self.len==0&&self.cleared_query.is_some()}
 #[cfg(not(feature="slint-about"))]
 fn clear_or_restore_query(&mut self){
  if self.len>0{
   let snapshot=(self.bytes,self.len,self.cursor,self.rejected);
   self.clear_query();
   self.cleared_query=Some(snapshot);
  }else if let Some((bytes,len,cursor,rejected))=self.cleared_query.take(){
   self.bytes=bytes;self.len=len;self.cursor=cursor;self.rejected=rejected;
   self.refresh_query_matches();
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn place_query_cursor(&mut self,x:u16,y:u16,h:u16,large:bool)->bool{
  if self.recent_open||self.query_open||self.favorite_open{return false;}
  let command=self.active_commands().is_some();
  if self.active_commands().is_some_and(|p|p.preview().is_some()){return false;}
  // The text lane deliberately excludes the count/limit labels and all
  // action rows. Clicks snap to the nearest displayed insertion stop.
  let rect=if command{(32,255,206,27)}else{(32,177,206,32)};
  if !launcher_hit(rect,x,y,h){return false;}
  let pitch=search_query_pitch(self.active_commands().map_or(self.len,|p|p.query().len()),large);
  let stop=usize::from(x.saturating_sub(42)).saturating_add(pitch/2)/pitch;
  if let Some(p)=self.active_commands_mut(){p.place_cursor(stop);}
  else{self.cursor=stop.min(self.len);}
  true
 }
 #[cfg(not(feature="slint-about"))]
 fn offer_view_search(&self)->bool{
  self.commands.is_none()&&self.len>0&&self.app_mask==0&&self.view_match
 }
 #[cfg(not(feature="slint-about"))]
 fn search_views(&mut self){
  if !self.offer_view_search(){return;}
  let mut palette=ActionPalette::new();
  for &key in self.query(){palette.key(key);}
  palette.place_cursor(self.cursor);
  palette.toggle_review();
  self.commands=Some(palette);
  self.commands_parked=false;
 }
 fn query(&self)->&[u8]{&self.bytes[..self.len]}
 #[cfg(not(feature="slint-about"))]
 fn visible_mask(&self)->u8{
  // The empty query always exposes all three native app entries. Nonempty
  // query masks are refreshed on input, not for every compositor scanline.
  if self.rejected{0}else if self.len==0{7}else{self.app_mask}
 }
 #[cfg(feature="slint-about")]
 fn matches(&self,title:&[u8])->bool{
  self.len==0||title.windows(self.len).any(|part|part==self.query())
 }
 fn shows_notes(&self)->bool{
  #[cfg(feature="slint-about")]
  {!cfg!(feature="slint-about")&&self.matches(b"NOTES")}
  #[cfg(not(feature="slint-about"))]
  {self.visible_mask()&4!=0}
 }
 fn shows(&self,app:u8)->bool{
  #[cfg(feature="slint-about")]
  {match app{1=>self.matches(b"FILE MANAGER")||self.matches(b"FILES"),
            2=>self.matches(b"TERMINAL"), _=>false}}
  #[cfg(not(feature="slint-about"))]
  {match app{1=>self.visible_mask()&1!=0,2=>self.visible_mask()&2!=0,_=>false}}
 }
 #[cfg(not(feature="slint-about"))]
 fn visible_apps(&self)->[bool;3]{[self.shows(1),self.shows(2),self.shows_notes()]}
 #[cfg(not(feature="slint-about"))]
 fn app_count(&self)->u8{self.visible_mask().count_ones() as u8}
 #[cfg(not(feature="slint-about"))]
 fn count_label(&self)->[u8;6]{
  let count=self.app_count();
  [b'0'+count,b' ',b'A',b'P',b'P',if count==1{b' '}else{b'S'}]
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
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,PartialEq,Eq)]
enum UtilityOrigin{Apps,Tour}
#[derive(Clone)]
pub struct Manager{
 #[cfg(not(feature="slint-about"))]
 recipe_shelf:appearance_studio::RecipeShelf,
 #[cfg(not(feature="slint-about"))]
 applied_history:appearance_studio::AppliedHistory,
 #[cfg(not(feature="slint-about"))]
 hindi_label_preview:bool,
 #[cfg(not(feature="slint-about"))]
 hindi_title_preview:bool,
 #[cfg(not(feature="slint-about"))]
 recent_commands:[Option<IndexedCommand>;4],
 #[cfg(not(feature="slint-about"))]
 query_history:shell_action_index::QueryHistory,
 #[cfg(not(feature="slint-about"))]
 favorite_commands:[Option<IndexedCommand>;4],
 #[cfg(not(feature="slint-about"))]
 favorite_undo:Option<[Option<IndexedCommand>;4]>,
 #[cfg(not(feature="slint-about"))]
 recent_removal:Option<(IndexedCommand,usize)>,
 #[cfg(not(feature="slint-about"))]
 open_notes:bool,
 #[cfg(not(feature="slint-about"))]
 client_action:Option<u8>,
 #[cfg(not(feature="slint-about"))]
 calculator:desktop_calculator::Calculator,
 #[cfg(not(feature="slint-about"))]
 decimal_calculator:desktop_decimal_calculator::DecimalCalculator,
 #[cfg(not(feature="slint-about"))]
 converter:desktop_converter::Converter,
 #[cfg(not(feature="slint-about"))]
 capacity:desktop_capacity::Capacity,
 #[cfg(not(feature="slint-about"))]
 utility_from_history:Option<u8>,
 #[cfg(not(feature="slint-about"))]
 utility_origin:Option<UtilityOrigin>, // Hub and its child tools share this navigation origin.
 #[cfg(not(feature="slint-about"))]
 tour_settings_return:Option<SettingsPage>, // only an explicitly entered Tour demo
 #[cfg(not(feature="slint-about"))]
 tour_search_return:bool, // discard only this practice search when returning to the lesson
 #[cfg(not(feature="slint-about"))] tour_appearance_return:bool,
 #[cfg(not(feature="slint-about"))] tour_apps_return:bool,
 #[cfg(not(feature="slint-about"))] tour_organizer_return:bool,
 #[cfg(not(feature="slint-about"))]
 tour_session_return:bool, // the Tour opens read-only power guidance, never the action menu
 #[cfg(not(feature="slint-about"))]
 status_from_help:Option<help::Page>,
 #[cfg(not(feature="slint-about"))]
 focus_from_status:Option<(Option<StatusSnapshot>,Option<help::Page>)>,
 #[cfg(not(feature="slint-about"))]
 drag_origin:Option<(usize,u16,u16)>,
 #[cfg(not(feature="slint-about"))]
 drag_snap_axes:u8,
 display_tools:display_tools::State,dock_quick:Option<dock_quick::Menu>,dock_pins:dock_quick::Pins,frame:DesktopFrame,drag:Option<(usize,i32,i32)>,down:bool,recovery_release:bool,theme:ShellTheme,appearance_entry_theme:Option<ShellTheme>,launcher_focus:Option<usize>,floating:Option<LayoutSnapshot>,app_search:Option<AppSearch>,settings:Option<SettingsPage>,help_course:help::Course,access:u8,studio:Option<Studio>,style:StyleSpec,access_tools:AccessTools,organizer:WindowOrganizer,status_tray:StatusTray,session:Option<SessionPage>,switcher:Option<Switcher>}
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
  Some(Self{
 #[cfg(not(feature="slint-about"))]
 recipe_shelf:appearance_studio::RecipeShelf::default(),
 #[cfg(not(feature="slint-about"))]
 applied_history:appearance_studio::AppliedHistory::default(),
 #[cfg(not(feature="slint-about"))]
 hindi_label_preview:false,
 #[cfg(not(feature="slint-about"))]
 hindi_title_preview:false,
   #[cfg(not(feature="slint-about"))]
   recent_commands:[None;4],
   #[cfg(not(feature="slint-about"))]
   query_history:shell_action_index::QueryHistory::default(),
   #[cfg(not(feature="slint-about"))]
   favorite_commands:[None;4],
   #[cfg(not(feature="slint-about"))]
   favorite_undo:None,
   #[cfg(not(feature="slint-about"))]
   recent_removal:None,
 #[cfg(not(feature="slint-about"))]
 open_notes:false,
 #[cfg(not(feature="slint-about"))]
 client_action:None,
 #[cfg(not(feature="slint-about"))]
 calculator:desktop_calculator::Calculator::new(),
 #[cfg(not(feature="slint-about"))]
 decimal_calculator:desktop_decimal_calculator::DecimalCalculator::new(),
 #[cfg(not(feature="slint-about"))]
 converter:desktop_converter::Converter::new(),
 #[cfg(not(feature="slint-about"))]
 capacity:desktop_capacity::Capacity::new(),
 #[cfg(not(feature="slint-about"))] utility_from_history:None,
 #[cfg(not(feature="slint-about"))] utility_origin:None,
 #[cfg(not(feature="slint-about"))] tour_settings_return:None,
 #[cfg(not(feature="slint-about"))] tour_search_return:false,
 #[cfg(not(feature="slint-about"))] tour_appearance_return:false,
 #[cfg(not(feature="slint-about"))] tour_apps_return:false,
 #[cfg(not(feature="slint-about"))] tour_organizer_return:false,
 #[cfg(not(feature="slint-about"))] tour_session_return:false,
 #[cfg(not(feature="slint-about"))] status_from_help:None,
 #[cfg(not(feature="slint-about"))] focus_from_status:None,
 #[cfg(not(feature="slint-about"))] drag_origin:None,
 #[cfg(not(feature="slint-about"))] drag_snap_axes:0,
 display_tools:display_tools::State::default(),dock_quick:None,dock_pins:dock_quick::Pins::new(),frame,drag:None,down:false,recovery_release:false,theme:CrystalLight,
   appearance_entry_theme:None,launcher_focus:None,floating,app_search:None,settings:None,help_course:help::Course::new(),access:0,studio:None,style:StyleSpec::default(),access_tools:AccessTools::new(),organizer:WindowOrganizer::default(),status_tray:StatusTray::default(),session:None,switcher:None})
 }
 pub fn dimensions(&self)->(u16,u16){(self.frame.width,self.frame.height)}
 /// Replacement policy cannot inherit a drag or reinterpret a held button.
 pub fn quarantine_pointer(&mut self){
  self.drag=None;self.down=true;self.recovery_release=true;
  #[cfg(not(feature="slint-about"))]
  {
   self.drag_origin=None;self.drag_snap_axes=0;
   self.organizer.focus_layout.cancel();
   self.dock_pins.cancel_draft();
   if self.command_pin_review(){self.close_command_pin_review();}
   self.reset_utility_input();
   if matches!(self.organizer.page,Some(OrganizerPage::PlacementPreview|OrganizerPage::PlacementMap|OrganizerPage::PairFit|OrganizerPage::PairMap)){
    self.organizer.placement_preview=None;self.organizer.message=b"";
   }
  }
 }

 #[cfg(not(feature="slint-about"))]
 fn reset_utility_input(&mut self){
  self.calculator=desktop_calculator::Calculator::new();self.decimal_calculator=desktop_decimal_calculator::DecimalCalculator::new();
  self.converter=desktop_converter::Converter::new();
  self.capacity=desktop_capacity::Capacity::new();
  if matches!(self.settings,Some(SettingsPage::CalculatorHistory(_)))||self.utility_from_history.take().is_some(){
   self.settings=Some(SettingsPage::Calculator);
  }
  if matches!(self.settings,Some(SettingsPage::DecimalHistory(_))){self.settings=Some(SettingsPage::DecimalCalculator);}
  self.utility_from_history=None;
  // Only clear focus if a utility actually owns the input.
  if matches!(self.settings,Some(SettingsPage::Calculator|SettingsPage::DecimalCalculator|SettingsPage::Converter|SettingsPage::Capacity)){self.launcher_focus=None;}
 }
 #[cfg(not(feature="slint-about"))]
 fn utility_active(&self)->bool{
  self.frame.launcher&&matches!(self.settings,Some(SettingsPage::Calculator|SettingsPage::DecimalCalculator|SettingsPage::DecimalHistory(_)|SettingsPage::CalculatorHistory(_)|SettingsPage::Converter|SettingsPage::Capacity))&&
   self.dock_quick.is_none()&&self.switcher.is_none()&&!self.status_tray.is_open()&&
   self.organizer.page.is_none()&&self.session.is_none()&&self.app_search.is_none()&&
   self.appearance_entry_theme.is_none()&&self.studio.is_none()
 }
 #[cfg(not(feature="slint-about"))]
 fn utility_key(&mut self,key:u8){
  if !self.utility_active(){return;}
  if key==0{self.reset_utility_input();return;}
  if !desktop_launch::utility_input(key){return;}
  // Reuse the visible keypad actions, including their enabled predicates
  // and focus behavior. A history review is never a typing target.
  let choices=self.launcher_choices();
  let shortcut=match (self.settings,key){
   (Some(SettingsPage::Calculator),b'd')=>Some(LauncherAction::DecimalMode(true)),
   (Some(SettingsPage::Calculator),b'h')=>Some(LauncherAction::CalculatorHistory(desktop_calculator::HistoryAction::Open)),
   (Some(SettingsPage::DecimalCalculator),b'h')=>Some(LauncherAction::DecimalHistory(desktop_decimal_calculator::HistoryAction::Open)),
   (Some(SettingsPage::DecimalCalculator),b'i')=>Some(LauncherAction::DecimalMode(false)),
   (Some(SettingsPage::DecimalHistory(desktop_decimal_calculator::HistoryPage::List)),b'm')=>
    Some(LauncherAction::DecimalHistory(desktop_decimal_calculator::HistoryAction::MemoryOpen)),
   _=>None,
  };
  if let Some(action)=shortcut{
   if let Some(slot)=choices.iter().position(|&(_,candidate,_,_)|match (candidate,action){
    (LauncherAction::DecimalMode(a),LauncherAction::DecimalMode(b))=>a==b,
    (LauncherAction::CalculatorHistory(a),LauncherAction::CalculatorHistory(b))=>a==b,
    (LauncherAction::DecimalHistory(a),LauncherAction::DecimalHistory(b))=>a==b,
    _=>false,
   }){self.activate_launcher_choice(slot);}
   return;
  }
  let choice=match self.settings{
   Some(SettingsPage::Calculator)=>desktop_calculator::Key::physical(key).and_then(|target|
    self.launcher_choices().iter().position(|&(_,action,_,_)|matches!(action,LauncherAction::Calculator(k) if k==target))),
   Some(SettingsPage::DecimalCalculator)=>desktop_decimal_calculator::DecimalKey::physical(key).and_then(|target|
    self.launcher_choices().iter().position(|&(_,action,_,_)|matches!(action,LauncherAction::DecimalCalculator(k) if k==target))),
   Some(SettingsPage::Converter)=>desktop_converter::Key::physical(key).and_then(|target|
    self.launcher_choices().iter().position(|&(_,action,_,_)|matches!(action,LauncherAction::Converter(k) if k==target))),
   Some(SettingsPage::Capacity)=>desktop_capacity::Key::physical(key).and_then(|target|
    self.launcher_choices().iter().position(|&(_,action,_,_)|matches!(action,LauncherAction::Capacity(k) if k==target))),
   _=>None,
  };
  if let Some(choice)=choice{self.activate_launcher_choice(choice);}
 }
 pub fn wire(&self)->[u8;64]{self.frame.wire()}
 pub fn front(&self)->u8{self.frame.front}
 pub fn launcher_open(&self)->bool{self.frame.launcher}
 #[cfg(feature="slint-about")]
 pub fn slint_settings_card(&self)->Option<crate::slint_about::Card>{
  use crate::slint_about::Card;
  if !(self.frame.launcher && self.dock_quick.is_none() && self.switcher.is_none()
    && !self.status_tray.is_open() && self.appearance_entry_theme.is_none()
    && self.theme==CrystalLight && self.access==0 && self.access_tools.count()==0
    && self.style==StyleSpec::default()){return None;}
  match self.settings{
   Some(SettingsPage::About)=>Some(Card::About),
   Some(SettingsPage::Shortcuts)=>Some(Card::Shortcuts),
   Some(SettingsPage::Display)=>Some(Card::Display),
   _=>None,
  }
 }
 /// Authenticated PID1/PID4 ACK mode; the host DesktopFrame still uses a bool.
 pub fn launcher_mode(&self)->u8{
  if !self.frame.launcher{0}else if self.app_search.is_some(){2}
  else if let Some(session)=self.session{session.mode()}
  else if self.settings.is_some()||self.dock_quick.is_some()||self.organizer.page.is_some()||self.status_tray.is_open()||self.switcher.is_some(){4}
  else if self.appearance_entry_theme.is_some(){3}else{1}
 }
 pub fn acknowledgement_mode(&self)->u8{
  #[cfg(not(feature="slint-about"))]
  if self.open_notes{return desktop_launch::OPEN_NOTES;}
  #[cfg(not(feature="slint-about"))]
  if let Some(action)=self.client_action{return action;}
  #[cfg(not(feature="slint-about"))]
  if self.utility_active(){return desktop_launch::UTILITY_INPUT;}
  self.launcher_mode()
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
 fn title_drag_allowed(&self,slot:usize)->bool{
  if self.floating.is_some(){return false;}
  #[cfg(not(feature="slint-about"))]
  {return !self.organizer.drag_lock[slot];}
  #[cfg(feature="slint-about")]
  {let _=slot;true}
 }
 #[cfg(not(feature="slint-about"))]
 fn tooltip_allowed(&self)->bool{
  self.frame.width>=256&&!self.down&&!self.recovery_release&&!self.frame.launcher&&self.switcher.is_none()
     &&self.dock_quick.is_none()&&!self.status_tray.is_open()
 }
 #[cfg(not(feature="slint-about"))]
 fn status_tooltip(&self)->Option<(i32,i32,&'static [u8])>{
  if self.tooltip_allowed()&&StatusTray::bar_hit(self.frame.width,self.frame.pointer_x,self.frame.pointer_y){
   Some((i32::from(self.frame.width)-248,49,b"DESKTOP STATUS"))
  }else{None}
 }
 #[cfg(not(feature="slint-about"))]
 fn dock_tooltip(&self)->Option<(i32,&'static [u8])>{
  if !self.tooltip_allowed(){return None;}
  let (x,y,h)=(self.frame.pointer_x,self.frame.pointer_y,self.frame.height);
  let bounds=|left,w|launcher_hit((left,DOCK_TOP,w,DOCK_HEIGHT),x,y,h);
  let (left,w,label):(i32,i32,&[u8])=if bounds(DOCK_LAUNCHER.0,DOCK_LAUNCHER.1){
   (DOCK_LAUNCHER.0,DOCK_LAUNCHER.1,b"OPEN APPS".as_slice())
  }else if let Some((slot,(left,w,_)))=DOCK_APPS.into_iter().enumerate().find(|(_,c)|bounds(c.0,c.1)){
   let app=self.frame.windows[slot];
   let label:&[u8]=match (slot,app.minimized,self.frame.front as usize==slot+1){
    (0,true,_)=>b"RESTORE FILES",(1,true,_)=>b"RESTORE TERMINAL",
    (0,false,true)=>b"FILES IS ACTIVE",(1,false,true)=>b"TERMINAL IS ACTIVE",
    (0,false,false)=>b"SWITCH TO FILES",_=>b"SWITCH TO TERMINAL",
   };
   (left,w,label)
  }else if bounds(SETTINGS_DOCK.0,SETTINGS_DOCK.2){(SETTINGS_DOCK.0,SETTINGS_DOCK.2,b"DESKTOP SETTINGS")}
  else if bounds(DOCK_MORE.0,DOCK_MORE.2){(DOCK_MORE.0,DOCK_MORE.2,b"MORE ACTIONS")}
  else if bounds(ORGANIZER_DOCK.0,ORGANIZER_DOCK.2){(ORGANIZER_DOCK.0,ORGANIZER_DOCK.2,b"WINDOW ORGANIZER")}
  else{return None;};
  Some(((left+w/2-120).clamp(8,i32::from(self.frame.width)-248),label))
 }
 #[cfg(not(feature="slint-about"))]
 fn title_tooltip(&self)->Option<(i32,i32,&'static [u8])>{
  if !self.tooltip_allowed(){return None;}
  let (x,y)=(self.frame.pointer_x,self.frame.pointer_y);
  let slot=self.window_at(x,y)?;
  let window=self.frame.windows[slot];
  let (right,label)=if let Some(right)=Self::minimize_action_right(slot,window).filter(|&r|title_action_hit(window,r,x,y)){
   (right,if slot==0{b"MINIMIZE FILES".as_slice()}else{b"MINIMIZE TERMINAL"})
  }else if self.tile_action_available(window)&&title_action_hit(window,tile_action_right(slot),x,y){
   (tile_action_right(slot),if self.floating.is_some(){b"RESTORE LAYOUT".as_slice()}else{b"TILE WINDOWS"})
  }else{return None;};
  let (control_left,_)=title_action(window,right);
  let top=i32::from(window.y)+35;
  if top+26>i32::from(self.frame.height)-42{return None;}
  Some(((control_left+9-120).clamp(8,i32::from(self.frame.width)-248),top,label))
 }
 fn window_at(&self,x:u16,y:u16)->Option<usize>{
  let front=usize::from(self.frame.front-1);
  [front,1-front].into_iter().find(|&index|{
   let w=self.frame.windows[index];
   !w.minimized&&x>=w.x&&y>=w.y&&u32::from(x)<u32::from(w.x)+u32::from(w.width)
      &&u32::from(y)<u32::from(w.y)+u32::from(w.height)
  })
 }
 fn tile_action_available(&self, window:WindowFrame)->bool{
  window.width>=160&&(self.floating.is_some()||tile_layout(&self.frame).is_some())
 }
 fn minimize_window(&mut self,slot:usize) {
  self.restore_layout();
  self.frame.windows[slot].minimized=true;
  self.frame.windows[1-slot].minimized=false;
  self.frame.front=(2-slot) as u8;
  self.drag=None;
 }
 fn minimize_terminal(&mut self){self.minimize_window(1);}
 fn minimize_action_right(slot:usize,window:WindowFrame)->Option<i32>{
  #[cfg(not(feature="slint-about"))]
  if slot==0{return (window.width>=160).then_some(FILES_MINIMIZE_RIGHT);}
  #[cfg(feature="slint-about")] let _=window;
  (slot==1).then_some(TITLE_ACTION_RIGHT)
 }
 fn close_studio(&mut self){
  #[cfg(not(feature="slint-about"))]
  if let Some(studio)=self.studio{self.recipe_shelf=studio.saved_shelf();self.applied_history=studio.saved_applied_history();}
  self.studio=None;
 }
 fn set_launcher(&mut self,open:bool){
  self.frame.launcher=open;
  self.appearance_entry_theme=None;
  self.close_studio();
  self.launcher_focus=None;
  self.app_search=None;
  self.settings=None;
  #[cfg(not(feature="slint-about"))]
  {self.calculator=desktop_calculator::Calculator::new();self.decimal_calculator=desktop_decimal_calculator::DecimalCalculator::new();self.converter=desktop_converter::Converter::new();self.capacity=desktop_capacity::Capacity::new();self.utility_from_history=None;self.utility_origin=None;self.tour_settings_return=None;self.tour_search_return=false;self.tour_session_return=false;self.tour_appearance_return=false;self.tour_apps_return=false;self.tour_organizer_return=false;}
  self.dock_quick=None;
  self.dock_pins.close();
  self.access_tools.close();
  self.organizer.page=None;
  #[cfg(not(feature="slint-about"))]
  {self.organizer.placement_preview=None;self.organizer.diagnostic_origin=None;self.organizer.focus_layout.cancel();}
  self.status_tray.close();
  #[cfg(not(feature="slint-about"))] {self.status_from_help=None;self.focus_from_status=None;}
  self.session=None;
  self.switcher=None;
 }
 fn open_organizer(&mut self,from_settings:bool){
  #[cfg(not(feature="slint-about"))]
  let diagnostic_origin=if from_settings{self.settings.filter(|p|matches!(p,
   SettingsPage::LayoutDetails|SettingsPage::LayoutGaps|SettingsPage::DisplayTools(display_tools::Page::OverlapDetails|display_tools::Page::WorkspaceUsage)))}else{None};
  self.set_launcher(true);
  #[cfg(not(feature="slint-about"))]
  {self.organizer.diagnostic_origin=diagnostic_origin;}
  self.organizer.synchronize(&self.frame);
  self.organizer.page=Some(OrganizerPage::Home);
  self.organizer.target=usize::from(self.frame.front-1);
  self.organizer.from_settings=from_settings;
  self.organizer.message=b"";
 }
 fn status_snapshot(&self)->StatusSnapshot{
  StatusSnapshot{
   width:self.frame.width,height:self.frame.height,front:self.frame.front,windows:self.frame.windows,
   tiled:self.floating.is_some(),pointer:(self.frame.pointer_x,self.frame.pointer_y),primary:self.down,
   large_pointer:self.access&WIDE_POINTER!=0||self.access_tools.extra_size()>0,mono_pointer:self.access&MONO_POINTER!=0,
   contrast:self.access&HIGH_CONTRAST!=0,
   aids:self.access_tools.count() as u16,large_labels:self.access_tools.large_labels(),
   focus_outline:self.access_tools.outline_focus(),cool_focus:self.access_tools.cool(),
   #[cfg(not(feature="slint-about"))] focus_reference:self.organizer.focus_layout.reference_state(&self.frame,self.floating.is_some()),
   #[cfg(not(feature="slint-about"))] access_flags:{let (a,b)=self.access_tools.checkpoint_masks();(self.access,a,b)},
   palette:match self.studio.map_or(self.theme,|s|s.shown_theme(self.theme)){
    CrystalLight=>b"CRYSTAL LIGHT",CrystalDark=>b"CRYSTAL DARK",MinimalPearl=>b"MINIMAL PEARL",
    AuroraNature=>b"AURORA NATURE",PrismNight=>b"PRISM NIGHT",WorkgridFocus=>b"WORKGRID FOCUS",
   },
  }
 }
 fn status_action(&mut self,action:StatusAction){
  #[cfg(not(feature="slint-about"))]
  if action==StatusAction::FocusLayout{
   let origin=(self.status_tray.held_for_focus_review(),self.status_from_help);
   self.open_organizer(false);self.organizer.page=Some(OrganizerPage::FocusMode);
   self.focus_from_status=Some(origin);return;
  }
  if action==StatusAction::Close{
   #[cfg(not(feature="slint-about"))]
   if let Some(origin)=self.status_from_help{
    self.set_launcher(true);
    self.settings=Some(SettingsPage::Guide(origin));
    self.launcher_focus=Some(if origin==help::Page::Course{5}else{help::STATUS_TRAY_SLOT});
    return;
   }
   self.set_launcher(false);
  }
  else{let snapshot=self.status_snapshot();self.status_tray.apply(action,snapshot);}
 }
 fn open_session(&mut self){
  self.set_launcher(true);
  self.session=Some(SessionPage::Menu);
 }
 #[cfg(not(feature="slint-about"))]
 fn return_from_tour_session_guide(&mut self)->bool{
  if !self.tour_session_return||self.session!=Some(SessionPage::Guide){return false;}
  self.tour_session_return=false;
  self.session=None;
  self.settings=Some(SettingsPage::Guide(help::Page::Course));
  self.launcher_focus=Some(5);
  true
 }
 fn open_settings(&mut self){
  self.set_launcher(true);
  self.settings=Some(SettingsPage::Home);
 }
 fn start_app_search(&mut self){
  self.app_search=Some(AppSearch::default());
  self.launcher_focus=None;
 }
 fn command_palette(&self)->Option<&ActionPalette>{
  self.app_search.as_ref().and_then(AppSearch::active_commands)
 }
 fn command_refinements_visible(&self)->bool{
  #[cfg(not(feature="slint-about"))]
  if self.command_preview().is_some()||self.recent_open()||self.query_open()||self.favorite_open(){return false;}
  self.command_palette().is_some()
 }
 #[cfg(not(feature="slint-about"))]
 fn command_preview(&self)->Option<IndexedCommand>{self.command_palette().and_then(ActionPalette::preview)}
 #[cfg(not(feature="slint-about"))]
 fn open_recent_commands(&mut self){
  if let Some(s)=&mut self.app_search{
   if s.active_commands().is_some(){s.recent_open=true;s.query_open=false;s.query_clear=false;s.favorite_open=false;s.favorite_clear=false;s.recent_clear=false;s.recent_remove=false;s.recent_restore_review=false;s.favorite_order=false;}
  }
  self.launcher_focus=None;
 }
 #[cfg(not(feature="slint-about"))]
 fn recent_open(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.recent_open)}
 #[cfg(not(feature="slint-about"))]
 fn query_open(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.query_open)}
 #[cfg(not(feature="slint-about"))]
 fn query_clear(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.query_clear)}
 #[cfg(not(feature="slint-about"))]
 fn query_can_undo(&self)->bool{
  let Some(s)=&self.app_search else{return false;};
  s.query_open&&!s.query_clear&&s.query_undo.as_ref().is_some_and(|(_,applied)|s.active_commands().is_some_and(|p|p.snapshot()==*applied))
 }

 #[cfg(not(feature="slint-about"))]
 fn favorite_open(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.favorite_open)}
 #[cfg(not(feature="slint-about"))]
 fn favorite_clear(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.favorite_clear)}
 #[cfg(not(feature="slint-about"))]
 fn favorite_order(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.favorite_order)}
 #[cfg(not(feature="slint-about"))]
 fn command_pin_review(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.pin_review)}
 #[cfg(not(feature="slint-about"))]
 fn command_pin_target(&self)->Option<dock_quick::Pin>{self.command_preview().and_then(|c|dock_quick::Pin::for_command(c.target))}
 #[cfg(not(feature="slint-about"))]
 fn close_command_pin_review(&mut self){
  if let Some(s)=&mut self.app_search{s.pin_review=false;}
  self.launcher_focus=self.launcher_choices().iter().position(|c|matches!(c.1,LauncherAction::CommandPinRoute));
 }
 #[cfg(not(feature="slint-about"))]
 fn favorite_position(&self)->Option<usize>{
  let command=self.command_preview()?;
  self.favorite_commands.iter().position(|c|*c==Some(command))
 }
 #[cfg(not(feature="slint-about"))]
 fn favorite_order_undo(&self)->Option<[Option<IndexedCommand>;4]>{
  if !self.favorite_order(){return None;}
  let previous=self.favorite_undo?;
  let current=self.favorite_commands;
  // Order undo never consumes membership recovery. That remains available
  // in the parent Favorites list, whose explicit Undo may restore removals.
  if previous==current||previous.iter().flatten().count()!=current.iter().flatten().count()
   ||!previous.iter().flatten().all(|c|current.contains(&Some(*c))){return None;}
  Some(previous)
 }
 #[cfg(not(feature="slint-about"))]
 fn favorite_shift_target(&self,down:bool)->Option<(usize,usize)>{
  if !self.favorite_order(){return None;}
  let slot=self.favorite_position()?;
  let dest=if down{slot.checked_add(1)?}else{slot.checked_sub(1)?};
  self.favorite_commands.get(dest)?.as_ref()?;
  Some((slot,dest))
 }
 #[cfg(not(feature="slint-about"))]
 fn recent_clear(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.recent_clear)}
 #[cfg(not(feature="slint-about"))]
 fn recent_remove(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.recent_remove)}
 #[cfg(not(feature="slint-about"))]
 fn recent_restore_review(&self)->bool{self.app_search.as_ref().is_some_and(|s|s.recent_restore_review)&&self.recent_removal.is_some()}
 #[cfg(not(feature="slint-about"))]
 fn remember_command(&mut self,command:IndexedCommand){
  // A real order/membership change supersedes the one-shot recovery;
  // reopening the current first entry is a no-op.
  if self.recent_commands[0]!=Some(command){self.recent_removal=None;if let Some(s)=&mut self.app_search{s.recent_restore_review=false;}}
  let last=self.recent_commands.iter().position(|p|*p==Some(command)).unwrap_or(3);
  self.recent_commands.copy_within(..last,1);
  self.recent_commands[0]=Some(command);
 }
 fn choose_indexed_command(&mut self,command:IndexedCommand){
  #[cfg(feature="slint-about")]
  self.launch_indexed_command(command);
  #[cfg(not(feature="slint-about"))]
  if let Some(palette)=self.app_search.as_mut().and_then(AppSearch::active_commands_mut){
   if let Some(target)=palette.select(command){self.launch_indexed_command(target);}
   else if palette.preview().is_some(){self.launcher_focus=None;}
  }
 }
 fn open_command_palette(&mut self,typed_shortcut:bool){
  if let Some(search)=&mut self.app_search{
   if typed_shortcut{search.clear_query();}
   #[cfg(feature="slint-about")]
   {search.commands=Some(ActionPalette::new());}
   #[cfg(not(feature="slint-about"))]
   {
    if search.commands.is_none(){search.commands=Some(ActionPalette::new());}
    search.commands_parked=false;
   }
   self.launcher_focus=None;
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn request_notes_launch(&mut self){
  // All three Apps/Search entry points use this one existing sequence-bound
  // ACK. PID1 still owns active-editor admission and never forwards the key.
  self.frame.windows[1].minimized=false;
  self.frame.front=2;
  self.set_launcher(false);
  self.open_notes=true;
 }
 fn launch_indexed_command(&mut self,command:IndexedCommand){
  #[cfg(not(feature="slint-about"))]
  {
   if !self.recent_open()&&!self.favorite_open()&&!self.query_open(){
    if let Some(query)=self.command_palette().and_then(|p|p.successful_query(command)){
     self.query_history.remember(query);
    }
   }
   self.remember_command(command);
  }
  match command.target{
   CommandTarget::Files|CommandTarget::Terminal=>{
    let app=if command.target==CommandTarget::Files{1}else{2};
    self.frame.windows[usize::from(app-1)].minimized=false;
    self.frame.front=app;
    self.set_launcher(false);
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::Notes=>self.request_notes_launch(),
   #[cfg(not(feature="slint-about"))]
   CommandTarget::Organizer=>self.open_organizer(false),
   #[cfg(not(feature="slint-about"))]
   CommandTarget::FocusLayout=>{
    self.open_organizer(false);self.organizer.page=Some(OrganizerPage::FocusMode);
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::WindowVisibility=>{
    self.open_organizer(false);self.organizer.page=Some(OrganizerPage::Visibility);
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::DockQuick|CommandTarget::DockPins=>{
    self.open_quick_dock();
    if command.target==CommandTarget::DockPins{self.quick_dock_cell(dock_quick::PIN_ENTRY);}
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::LayoutReview=>{
    self.open_organizer(false);
    self.organizer.page=Some(OrganizerPage::Review);
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::Checkpoint=>{
    self.set_launcher(true);
    self.status_tray.open();
    self.status_action(StatusAction::Open(desktop_status_tray::Page::Checkpoint));
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::Status=>{
    self.set_launcher(true);
    self.status_tray.open();
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::SessionChanges=>{
    self.set_launcher(true);
    self.status_tray.open();
    self.status_action(StatusAction::Open(desktop_status_tray::Page::SessionChanges));
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::ThemeStudio|CommandTarget::ThemeRecipes=>{
    self.set_launcher(true);
    self.appearance_entry_theme=Some(self.theme);
    let mut studio=Studio::new(self.theme,self.style);
    studio.restore_shelf(self.recipe_shelf);studio.restore_applied_history(self.applied_history);
    if command.target==CommandTarget::ThemeRecipes{
     studio.action(StudioAction::Recipes,&mut self.theme,&mut self.style);
    }
    self.studio=Some(studio);
   },
   #[cfg(not(feature="slint-about"))]
   CommandTarget::AccessTools=>{
    self.open_settings();
    self.settings=Some(SettingsPage::Accessibility);
    self.access_tools.apply(ACCESS_TOOLS,&mut self.launcher_focus);
   },
   target=>{
    self.open_settings();
    self.settings=Some(match target{
     CommandTarget::Accessibility=>SettingsPage::Accessibility,
     CommandTarget::Display=>SettingsPage::Display,
     // Keep the new entry connected to the native Guided Help topic hub.
     CommandTarget::Shortcuts=>SettingsPage::Shortcuts,
     CommandTarget::About=>SettingsPage::About,
     #[cfg(not(feature="slint-about"))]
     CommandTarget::WindowGuide=>SettingsPage::LayoutGuide,
     #[cfg(not(feature="slint-about"))]
     CommandTarget::ScreenCheck=>SettingsPage::ScreenCheck(screen_check::Pattern::Tones),
     #[cfg(not(feature="slint-about"))]
     CommandTarget::DesktopTour=>SettingsPage::Guide(help::Page::Course),
     #[cfg(not(feature="slint-about"))]
     CommandTarget::DisplayTools=>SettingsPage::DisplayTools(display_tools::Page::Home),
     #[cfg(not(feature="slint-about"))]
     CommandTarget::WindowOverlap=>SettingsPage::DisplayTools(display_tools::Page::Overlap),
     #[cfg(not(feature="slint-about"))]
     CommandTarget::Calculator=>SettingsPage::Calculator,
     #[cfg(not(feature="slint-about"))]
     CommandTarget::DecimalMode=>SettingsPage::DecimalCalculator,
     #[cfg(not(feature="slint-about"))]
     CommandTarget::UnitConversions=>SettingsPage::DecimalHistory(desktop_decimal_calculator::HistoryPage::UnitMenu),
     #[cfg(not(feature="slint-about"))]
     CommandTarget::Converter=>SettingsPage::Converter,
     #[cfg(not(feature="slint-about"))]
     CommandTarget::Capacity=>SettingsPage::Capacity,
     #[cfg(not(feature="slint-about"))]
     CommandTarget::HindiLabels=>SettingsPage::Guide(help::Page::HindiPilot),
     _=>SettingsPage::Home,
    });
    if target==CommandTarget::Appearance{self.appearance_entry_theme=Some(self.theme);}
   },
  }
 }
 fn settings_entry(&self)->LauncherRect{
  #[cfg(not(feature="slint-about"))]
  if self.hindi_label_preview{return (145,214,77,27);}
  SETTINGS_ENTRY
 }
 fn launcher_panel(&self)->LauncherRect{
  if self.session.is_some(){SESSION_PANEL}
  else if self.organizer.page.is_some(){ORGANIZER_PANEL}
  else if self.command_palette().is_some(){COMMAND_PANEL}
  else if self.app_search.is_some(){SEARCH_PANEL}
  else if self.appearance_entry_theme.is_some(){APPEARANCE_PANEL}
  else if self.settings.is_some(){SETTINGS_PANEL}else{LAUNCHER_PANEL}
 }
 fn launcher_choices(&self)->&'static [LauncherChoice]{
  if let Some(session)=self.session{return session.choices();}
  if let Some(page)=self.organizer.page{return match page{
   OrganizerPage::Home=>&ORGANIZER_HOME,
   OrganizerPage::Placement=>&ORGANIZER_PLACE,
   #[cfg(not(feature="slint-about"))]
   OrganizerPage::PlacementPreview=>&ORGANIZER_PLACEMENT_PREVIEW,
   #[cfg(not(feature="slint-about"))]
   OrganizerPage::PlacementMap|OrganizerPage::PairMap=>&ORGANIZER_PLACEMENT_MAP,
   #[cfg(not(feature="slint-about"))]
   OrganizerPage::PairFit=>&ORGANIZER_PAIR_FIT,
   #[cfg(not(feature="slint-about"))]
   OrganizerPage::FocusMode=>&ORGANIZER_FOCUS,
   #[cfg(not(feature="slint-about"))]
   OrganizerPage::Visibility=>&ORGANIZER_VISIBILITY,
   #[cfg(not(feature="slint-about"))]
   OrganizerPage::DragSettings=>&ORGANIZER_DRAG_SETTINGS,
   OrganizerPage::Memory=>ORGANIZER_MEMORY,
   #[cfg(not(feature="slint-about"))]
   OrganizerPage::Review=>&ORGANIZER_REVIEW,
   #[cfg(not(feature="slint-about"))]
   OrganizerPage::SavedMap=>&ORGANIZER_SAVED_MAP,
   OrganizerPage::Precision=>&ORGANIZER_PRECISION,
   OrganizerPage::Alignment=>&ORGANIZER_ALIGNMENT,
  };}
  #[cfg(not(feature="slint-about"))]
  if self.command_preview().is_some(){return if self.command_pin_review(){COMMAND_PIN_VIEW}else if self.favorite_order(){if self.access_tools.large_labels(){COMMAND_FAVORITE_ORDER_LARGE_VIEW}else{COMMAND_FAVORITE_ORDER_VIEW}}else if self.recent_remove(){COMMAND_RECENT_REMOVE_VIEW}else if self.recent_open(){COMMAND_RECENT_REVIEW_VIEW}else{COMMAND_REVIEW_VIEW};}
  #[cfg(not(feature="slint-about"))]
  if self.favorite_open(){return if self.favorite_clear(){COMMAND_FAVORITE_CLEAR_VIEW}else{COMMAND_FAVORITE_VIEW};}
  #[cfg(not(feature="slint-about"))]
  if self.query_open(){return if self.query_clear(){QUERY_CLEAR_VIEW}else{QUERY_HISTORY_VIEW};}
  #[cfg(not(feature="slint-about"))]
  if self.recent_open(){return if self.recent_clear(){COMMAND_RECENT_CLEAR_VIEW}else if self.recent_restore_review(){COMMAND_RECENT_RESTORE_VIEW}else{COMMAND_RECENT_VIEW};}
  if self.command_palette().is_some(){COMMAND_VIEW}
  else if self.app_search.is_some(){SEARCH_VIEW}
  else if let Some(studio)=self.studio{
   #[cfg(not(feature="slint-about"))] {studio.choices_for_access(self.access_tools.large_labels())}
   #[cfg(feature="slint-about")] {studio.choices()}
  }
  else if self.appearance_entry_theme.is_some(){&APPEARANCE_VIEW}
  else{match self.settings{
   Some(SettingsPage::Home)=>&SETTINGS_HOME,
   Some(SettingsPage::Accessibility)=>self.access_tools.choices().unwrap_or(&SETTINGS_ACCESS),
   Some(SettingsPage::Display)=>&SETTINGS_DISPLAY,
   Some(SettingsPage::LayoutGuide)=>layout_guide::ACTIONS,
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::LayoutDetails)=>layout_guide::DETAIL_ACTIONS,
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::LayoutGaps)=>layout_guide::GAP_ACTIONS,
   Some(SettingsPage::ScreenCheck(_))=>screen_check::ACTIONS,
   Some(SettingsPage::DisplayTools(page))=>page.choices(),
   Some(SettingsPage::Shortcuts)=>&help::TOPICS,
   Some(SettingsPage::About)=>about::OVERVIEW,
   Some(SettingsPage::AboutScope)=>about::SCOPE,
   Some(SettingsPage::AboutSupport)=>about::SUPPORT,
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::Guide(help::Page::Course))=>self.help_course.course_choices(),
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::Guide(help::Page::KeyGuide(apps)))=>help::key_guide_choices(apps,self.access_tools.large_labels()),
   Some(SettingsPage::Guide(page))=>help::choices(page),
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::Calculator)=>self.calculator.choices(),
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::DecimalCalculator)=>self.decimal_calculator.choices(),
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::DecimalHistory(page))=>desktop_decimal_calculator::history_choices(page),
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::CalculatorHistory(page))=>desktop_calculator::history_choices(page,self.calculator),
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::Converter)=>self.converter.choices(self.access_tools.large_labels()),
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::Capacity)=>self.capacity.choices(self.access_tools.large_labels()),
   #[cfg(not(feature="slint-about"))]
   Some(SettingsPage::Utilities)=>&UTILITY_CHOICES,
   #[cfg(not(feature="slint-about"))] None if self.tour_apps_return=>&APPS_TOUR_VIEW,
   None=>APPS_VIEW,
  }}
 }
 #[cfg(not(feature="slint-about"))]
 fn app_result_rect(&self,rect:ChoiceRect,action:LauncherAction)->LauncherRect{
  let Some(search)=self.app_search.as_ref().filter(|s|s.active_commands().is_none())else{return expand_choice_rect(rect);};
  // Keep the exact App Search title lane free. When recovery is visible,
  // split only the ordinary Back row; the Clear and Commands targets stay put.
  if matches!(action,SearchBack)&&rect==SEARCH_VIEW[0].0&&search.can_recover_edit(){return (32,214,76,32);}
  let bit=match action{Focus(1)=>1,Focus(2)=>2,LauncherAction::Notes=>4,_=>return expand_choice_rect(rect)};
  // Keep app identity/focus slots stable, but draw and hit-test visible
  // results consecutively. No second index or mutable geometry cache.
  let rank=(search.visible_mask()&(bit-1)).count_ones() as usize;
  expand_choice_rect(SEARCH_VIEW[2+rank].0)
 }
 fn launcher_choice_visible(&self,action:LauncherAction)->bool{
  match (&self.app_search,action){
   (Some(search),Focus(app))=>search.shows(app),
   #[cfg(not(feature="slint-about"))]
   (Some(search),LauncherAction::Notes)=>search.shows_notes(),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::QuerySlot(slot))=>self.query_history.item(slot).is_some(),
   #[cfg(not(feature="slint-about"))]
   (Some(search),LauncherAction::SearchViews)=>search.offer_view_search(),
   #[cfg(not(feature="slint-about"))]
   (Some(search),LauncherAction::SearchRecoverEdit)=>search.can_recover_edit(),
   (_,LauncherAction::CommandSlot(slot))=>self.command_palette().and_then(|p|p.item(slot)).is_some(),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::CommandRefine(CommandRefine::Relax))=>self.command_palette().is_some_and(|p|p.relaxation().is_some()),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::RecentSlot(slot))=>self.recent_commands.get(slot).is_some_and(Option::is_some),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::FavoriteSlot(slot))=>self.favorite_commands.get(slot).is_some_and(Option::is_some),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::FavoriteFirst)=>self.command_preview().is_some_and(|c|self.favorite_commands[1..].contains(&Some(c))),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::FavoriteOrder)=>self.favorite_position().is_some(),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::CommandPinRoute)=>self.command_pin_target().is_some(),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::CalculatorHistory(desktop_calculator::HistoryAction::Select(slot)))=>self.calculator.has_record(slot),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::DecimalHistory(desktop_decimal_calculator::HistoryAction::Select(slot)))=>self.decimal_calculator.has_record(slot),
   #[cfg(not(feature="slint-about"))]
   (_,LauncherAction::CalculatorHistory(desktop_calculator::HistoryAction::UndoRemove))=>self.calculator.can_undo_remove(),
   (_,OrganizerAction(Organize::Return)) if self.organizer.page==Some(OrganizerPage::Home)=>self.organizer.from_settings,
   _=>true,
  }
 }
 fn launcher_choice_enabled(&self,action:LauncherAction)->bool{
  match action{
   WindowLayout=>self.floating.is_some()||tile_layout(&self.frame).is_some(),
   CenterWindow=>self.floating.is_none(),
   LauncherAction::Help(action)=>self.help_course.enabled(action),
   Setting(code) if code>=ACCESS_TOOLS=>self.access_tools.enabled(code),
   LauncherAction::CommandPage(forward)=>self.command_palette().is_some_and(|p|p.can_page(forward)),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::DisplayTool(a)=>self.display_tools.enabled(a),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Settings(SettingsPage::DisplayTools(display_tools::Page::RedoReview))=>self.display_tools.enabled(display_tools::Action::RedoReset),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Settings(SettingsPage::DisplayTools(display_tools::Page::UndoReview))=>self.display_tools.enabled(display_tools::Action::UndoReset),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentClear=>self.recent_commands[0].is_some()||self.recent_removal.is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::QuerySlot(slot)=>self.query_open()&&!self.query_clear()&&self.query_history.item(slot).is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::QueryClear=>self.query_open()&&self.query_history.item(0).is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::QueryUndo=>self.query_can_undo(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteFirst=>self.command_preview().is_some_and(|c|self.favorite_commands[1..].contains(&Some(c))),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteOrder=>self.favorite_position().is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteShift(down)=>self.favorite_shift_target(down).is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteOrderBack=>self.favorite_order(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CommandPinSlot(slot)=>self.command_pin_review()&&self.command_pin_target().is_some_and(|pin|self.dock_pins.values.get(slot).is_some_and(|&v|v!=pin)),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteOrderUndo=>self.favorite_order_undo().is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteToggle=>self.command_preview().is_some_and(|c|self.favorite_commands.contains(&Some(c))||self.favorite_commands[3].is_none()),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteClear=>self.favorite_open()&&self.favorite_commands[0].is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteUndo=>self.favorite_open()&&!self.favorite_clear()&&self.favorite_undo.is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentRestore|LauncherAction::RecentRestoreReview=>self.recent_open()&&self.recent_removal.is_some(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentRestoreCancel|LauncherAction::RecentForget=>self.recent_restore_review(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentRemove=>self.recent_open()&&self.command_preview().is_some_and(|c|self.recent_commands.contains(&Some(c))),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Converter(desktop_converter::Key::ToCalculator)=>
    self.converter.transfer_value().is_some_and(|v|self.calculator.can_import_unsigned(u64::from(v))),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Converter(key)=>self.converter.enabled(key),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Capacity(desktop_capacity::Key::CalculatorLoad)=>
    self.capacity.transfer_value().is_some_and(|v|self.calculator.can_import_unsigned(v)),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Capacity(key)=>self.capacity.enabled(key),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::DecimalHistory(a)=>match self.settings{
    Some(SettingsPage::DecimalCalculator)=>matches!(a,desktop_decimal_calculator::HistoryAction::Open|desktop_decimal_calculator::HistoryAction::UnitOpen),
    Some(SettingsPage::DecimalHistory(page))=>self.decimal_calculator.history_enabled(page,a),
    _=>false,
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CalculatorHistory(a)=>match self.settings{
    Some(SettingsPage::Calculator)=>matches!(a,desktop_calculator::HistoryAction::Open),
    Some(SettingsPage::CalculatorHistory(page))=>self.calculator.history_enabled(page,a),
    _=>false,
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::SearchRecoverEdit=>self.app_search.as_ref().is_some_and(AppSearch::can_recover_edit),
   LauncherAction::CommandRefine(a)=>self.command_palette().is_some_and(|p|p.enabled(a)),
   OrganizerAction(op)=>self.organizer.enabled(op,&self.frame,self.floating.is_some()),
   LauncherAction::Studio(a)=>self.studio.map_or(true,|s|s.enabled(a)),
   _=>true,
  }
 }
 fn advance_launcher_focus(&mut self,back:bool){
  let choices=self.launcher_choices();let count=choices.len();
  // Keep the legacy reverse path from no focus through Commands/Views.
  // The new header recovery belongs next to query Clear in keyboard order,
  // without changing the existing application identity/geometry indices.
  #[cfg(not(feature="slint-about"))]
  let order:Option<&[usize]>=if choices.len()==8&&matches!(choices[7].1,LauncherAction::SearchRecoverEdit){Some(&[0,1,7,2,3,4,5,6])}else{None};
  #[cfg(feature="slint-about")]
  let order:Option<&[usize]>=None;
  let at=|slot:usize|order.map_or(slot,|order|order[slot]);
  let focus=self.launcher_focus.map(|slot|order.and_then(|order|order.iter().position(|&i|i==slot)).unwrap_or(slot));
  let mut next=match focus{
   None if back&&self.settings==Some(SettingsPage::Display)=>count-2,
   None if back=>count-1,
   None=>0,
   Some(i) if back=>(i+count-1)%count,
   Some(i)=>(i+1)%count,
  };
  for _ in 0..count{
   let actual=at(next);
   if self.launcher_choice_visible(choices[actual].1)&&self.launcher_choice_enabled(choices[actual].1){self.launcher_focus=Some(actual);return;}
   next=if back{(next+count-1)%count}else{(next+1)%count};
  }
  self.launcher_focus=None;
 }
 fn activate_only_search_match(&mut self){
  let Some(search)=&self.app_search else{return;};
  #[cfg(not(feature="slint-about"))]
  if search.recent_open||search.query_open||search.favorite_open{return;}
  if let Some(palette)=search.active_commands(){
   if let Some(command)=palette.single(){self.choose_indexed_command(command);}
   return;
  }
  #[cfg(not(feature="slint-about"))]
  if search.rejected{return;}
  if search.query()==b"COMMANDS"{self.open_command_palette(true);return;}
  #[cfg(feature="slint-about")]
  let results=[search.shows(1),search.shows(2),search.shows_notes()];
  #[cfg(not(feature="slint-about"))]
  let results=search.visible_apps();
  if results.iter().filter(|&&matches|matches).count()==1{
   if let Some(index)=results.iter().position(|&matches|matches){self.activate_launcher_choice(index+2);}
  }
 }
 fn apply_direct_theme(&mut self,theme:ShellTheme){
  #[cfg(not(feature="slint-about"))]
  if let Some(studio)=&mut self.studio{
   studio.record_direct_theme(self.theme,self.style,theme);
  }else{
   self.applied_history.change(self.theme,self.style,theme,self.style);
  }
  self.theme=theme;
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
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Notes=>self.request_notes_launch(),
   Appearance=>{self.appearance_entry_theme=Some(self.theme);self.launcher_focus=None;},
   LauncherAction::Studio(StudioAction::Open)=>{
    let studio=Studio::new(self.theme,self.style);
    #[cfg(not(feature="slint-about"))]
    let studio={let mut studio=studio;studio.restore_shelf(self.recipe_shelf);studio.restore_applied_history(self.applied_history);studio};
    self.studio=Some(studio);self.launcher_focus=None;
   },
   LauncherAction::Studio(StudioAction::Back)=>{
    self.close_studio();self.launcher_focus=Some(APPEARANCE_VIEW.len()-1);
   },
   LauncherAction::Studio(action)=>{
    if let Some(studio)=&mut self.studio{
     let previous=studio.page;
     studio.action(action,&mut self.theme,&mut self.style);
     if previous!=studio.page{self.launcher_focus=None;
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::ContrastSummaryBack{self.launcher_focus=Some(6);}
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::ContrastDeltaBack{self.launcher_focus=Some(5);}
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::ContrastBack{self.launcher_focus=Some(appearance_studio::CONTRAST_INDEX);}
      #[cfg(not(feature="slint-about"))]
      if matches!(action,StudioAction::AccentUse|StudioAction::AccentCancel){self.launcher_focus=Some(appearance_studio::ACCENT_GALLERY_INDEX);}
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::AccentInfoBack{self.launcher_focus=Some(appearance_studio::ACCENT_INFO_INDEX);}
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::StyleHistoryBack{self.launcher_focus=Some(appearance_studio::STYLE_HISTORY_INDEX);}
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::StyleCompareBack{self.launcher_focus=Some(appearance_studio::STYLE_COMPARE_INDEX);}
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::AppliedHistoryBack{self.launcher_focus=Some(appearance_studio::APPLIED_HISTORY_INDEX);}
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::CompareRecipesBack{self.launcher_focus=Some(appearance_studio::RECIPE_COMPARE_INDEX);}
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::RecipeTokensBack{self.launcher_focus=Some(appearance_studio::RECIPE_TOKENS_INDEX);}
      #[cfg(not(feature="slint-about"))]
      if let StudioAction::ContrastStep(back)=action{
       // Keep the stepping control selected while it remains enabled.
       self.launcher_focus=Some(if studio.enabled(action){if back{1}else{2}}else{0});
      }
      #[cfg(not(feature="slint-about"))]
      if action==StudioAction::ContrastDetailBack{match previous{
       StudioPage::ContrastDetail(role)=>self.launcher_focus=Some(usize::from(role)),
       StudioPage::ContrastSummaryDetail(_,next)=>self.launcher_focus=Some(if next{2}else{1}),
       _=>{},
      }}
     }
    }
   },
   Revert=>{if let Some(theme)=self.appearance_entry_theme{self.apply_direct_theme(theme);}},
   Theme(theme)=>self.apply_direct_theme(theme),
   Reset=>self.apply_direct_theme(CrystalLight),
   SearchBack=>{
    #[cfg(not(feature="slint-about"))]
    if self.tour_search_return&&self.app_search.is_some()&&self.command_palette().is_none(){
     // Only the outer practice search returns. The normal command/review
     // Back paths still preserve parked queries until this explicit exit.
     self.tour_search_return=false;self.app_search=None;
     self.settings=Some(SettingsPage::Guide(help::Page::Course));
     self.launcher_focus=Some(5);return;
    }
    if let Some(search)=&mut self.app_search{
     #[cfg(feature="slint-about")]
     if search.commands.take().is_none(){self.app_search=None;}
     #[cfg(not(feature="slint-about"))]
     if search.active_commands().is_some(){search.commands_parked=true;}
     else{self.app_search=None;}
    }
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::SearchRecoverEdit=>{if let Some(search)=&mut self.app_search{search.recover_edit();}},
   SearchClear=>{
    if let Some(search)=&mut self.app_search{
     #[cfg(not(feature="slint-about"))] {search.query_undo=None;}
     if let Some(palette)=search.active_commands_mut(){palette.key(0);}
     else{
      #[cfg(feature="slint-about")]
      {*search=AppSearch::default();}
      #[cfg(not(feature="slint-about"))]
      {search.clear_or_restore_query();}
     }
    }
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::SearchCommands=>self.open_command_palette(false),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::SearchViews=>{
    if let Some(search)=&mut self.app_search{search.search_views();self.launcher_focus=None;}
   },
   LauncherAction::CommandSlot(slot)=>{
    if let Some(command)=self.command_palette().and_then(|p|p.item(slot)){
     self.choose_indexed_command(command);
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CommandReviewToggle=>{
    if let Some(p)=self.app_search.as_mut().and_then(AppSearch::active_commands_mut){
     p.toggle_review();self.launcher_focus=None;
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CommandReviewBack=>{
    if let Some(p)=self.app_search.as_mut().and_then(AppSearch::active_commands_mut){
     p.cancel_preview();self.launcher_focus=None;
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CommandReviewOpen=>{
    if let Some(command)=self.command_preview(){self.launch_indexed_command(command);}
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CommandPinRoute=>{
    if self.command_pin_target().is_some(){
     if let Some(s)=&mut self.app_search{s.pin_review=true;self.launcher_focus=Some(0);}
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CommandPinCancel=>self.close_command_pin_review(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CommandPinSlot(slot)=>{
    if let Some(pin)=self.command_pin_target().filter(|_|self.command_pin_review()){
     self.dock_pins.assign_route(slot,pin);self.close_command_pin_review();
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentOpen=>self.open_recent_commands(),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::QueryOpen=>{
    if let Some(s)=&mut self.app_search{
     if s.recent_open&&!s.recent_clear{s.recent_open=false;s.query_open=true;s.query_clear=false;self.launcher_focus=None;}
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::QueryBack=>{
    if let Some(s)=&mut self.app_search{
     if s.query_clear{s.query_clear=false;self.launcher_focus=None;}
     else if s.query_open{s.query_open=false;s.recent_open=true;self.launcher_focus=COMMAND_RECENT_VIEW.iter().position(|c|matches!(c.1,LauncherAction::QueryOpen));}
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::QuerySlot(slot)=>{
    if let Some(saved)=self.query_history.item(slot){
     if let Some(s)=&mut self.app_search{
      if s.query_open&&!s.query_clear{
       if let Some(p)=s.active_commands_mut(){
        let prior=p.clone();p.recall_query(saved);
        s.query_undo=Some((prior,saved));s.query_open=false;self.launcher_focus=None;
       }
      }
     }
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::QueryUndo=>{
    if self.query_can_undo(){
     if let Some(s)=&mut self.app_search{
      if let Some((prior,_))=s.query_undo.take(){s.commands=Some(prior);s.query_open=false;self.launcher_focus=None;}
     }
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::QueryClear=>{
    if let Some(s)=&mut self.app_search{
     if s.query_open{
      if s.query_clear{self.query_history.clear();s.query_undo=None;s.query_clear=false;}else{s.query_clear=true;}
     }
    }
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteOpen=>{
    if let Some(s)=&mut self.app_search{
     if s.recent_open&&!s.recent_clear{s.recent_open=false;s.favorite_open=true;s.favorite_clear=false;self.launcher_focus=None;}
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteBack=>{
    if let Some(s)=&mut self.app_search{
     if s.favorite_clear{
      s.favorite_clear=false;self.launcher_focus=None;
     }else if s.favorite_open{s.favorite_open=false;s.recent_open=true;
      self.launcher_focus=COMMAND_RECENT_VIEW.iter().position(|&(_,a,_,_)|matches!(a,LauncherAction::FavoriteOpen));}
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteSlot(slot)=>{
    if let Some(command)=self.favorite_commands.get(slot).copied().flatten(){
     if let Some(p)=self.app_search.as_mut().and_then(AppSearch::active_commands_mut){p.preview_recent(command);self.launcher_focus=None;}
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteFirst=>{
    if let Some(command)=self.command_preview(){
     if let Some(slot)=self.favorite_commands.iter().position(|c|*c==Some(command)).filter(|&i|i!=0){
      self.favorite_undo=Some(self.favorite_commands);
      self.favorite_commands.copy_within(..slot,1);self.favorite_commands[0]=Some(command);
     }
     self.launcher_focus=None;
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteOrder=>{
    if self.favorite_position().is_some(){
     if let Some(s)=&mut self.app_search{s.favorite_order=true;self.launcher_focus=None;}
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteOrderBack=>{
    if let Some(s)=&mut self.app_search{s.favorite_order=false;}
    self.launcher_focus=self.launcher_choices().iter().position(|c|matches!(c.1,LauncherAction::FavoriteOrder));
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteOrderUndo=>{
    if let Some(previous)=self.favorite_order_undo(){
     self.favorite_commands=previous;self.favorite_undo=None;self.launcher_focus=None;
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteShift(down)=>{
    if let Some((slot,dest))=self.favorite_shift_target(down){
     self.favorite_undo=Some(self.favorite_commands);
     self.favorite_commands.swap(slot,dest);
     self.launcher_focus=None;
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteToggle=>{
    if let Some(command)=self.command_preview(){
     let before=self.favorite_commands;
     if let Some(slot)=self.favorite_commands.iter().position(|c|*c==Some(command)){
      self.favorite_commands.copy_within(slot+1..,slot);self.favorite_commands[3]=None;
     }else if let Some(empty)=self.favorite_commands.iter_mut().find(|c|c.is_none()){*empty=Some(command);}
     if before!=self.favorite_commands{self.favorite_undo=Some(before);}
     self.launcher_focus=None; // Neither repeated Enter nor this edit opens a route.
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteClear=>{
    if let Some(s)=&mut self.app_search{
     if s.favorite_open&&self.favorite_commands[0].is_some(){
      if s.favorite_clear{self.favorite_undo=Some(self.favorite_commands);self.favorite_commands=[None;4];s.favorite_clear=false;}
      else{s.favorite_clear=true;}
     }
    }
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::FavoriteUndo=>{
    if self.favorite_open()&&!self.favorite_clear(){
     if let Some(previous)=self.favorite_undo.take(){self.favorite_commands=previous;}
    }
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentBack=>{
    if let Some(s)=&mut self.app_search{
     if s.recent_clear{s.recent_clear=false;}else{s.recent_open=false;}
    }
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentClear=>{
    if let Some(s)=&mut self.app_search{
     if s.recent_clear{self.recent_commands=[None;4];self.recent_removal=None;s.recent_clear=false;}
     else{s.recent_clear=true;}
    }
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentRemove=>{
    if let Some(command)=self.command_preview(){
     if let Some(s)=&mut self.app_search{
      if s.recent_remove{
       if let Some(slot)=self.recent_commands.iter().position(|c|*c==Some(command)){
        self.recent_commands.copy_within(slot+1..,slot);self.recent_commands[3]=None;
        self.recent_removal=Some((command,slot));
       }
       s.recent_remove=false;
       if let Some(p)=s.active_commands_mut(){p.cancel_preview();}
      }else{s.recent_remove=true;}
     }
     self.launcher_focus=None; // A second unfocused Enter cannot confirm.
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentRemoveCancel=>{
    if let Some(s)=&mut self.app_search{s.recent_remove=false;}
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentRestoreReview=>{
    if self.recent_open()&&self.recent_removal.is_some(){
     if let Some(s)=&mut self.app_search{s.recent_restore_review=true;}
     self.launcher_focus=None;
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentRestoreCancel=>{
    if let Some(s)=&mut self.app_search{s.recent_restore_review=false;}
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentForget=>{
    if self.recent_restore_review(){self.recent_removal=None;}
    if let Some(s)=&mut self.app_search{s.recent_restore_review=false;}
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentRestore=>{
    if let Some(s)=&mut self.app_search{s.recent_restore_review=false;}
    if let Some((command,slot))=self.recent_removal.take(){
     self.recent_commands.copy_within(slot..3,slot+1);self.recent_commands[slot]=Some(command);
    }
    self.launcher_focus=None;
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::RecentSlot(slot)=>{
    if let Some(command)=self.recent_commands.get(slot).copied().flatten(){
     if let Some(p)=self.app_search.as_mut().and_then(AppSearch::active_commands_mut){
      p.preview_recent(command);self.launcher_focus=None;
     }
    }
   },
   LauncherAction::CommandPage(forward)=>{
    if let Some(palette)=self.app_search.as_mut().and_then(AppSearch::active_commands_mut){
     if palette.move_page(forward){self.launcher_focus=None;}
    }
   },
   LauncherAction::CommandRefine(a)=>{
    #[cfg(not(feature="slint-about"))] if let Some(s)=&mut self.app_search{s.query_undo=None;}
    if let Some(p)=self.app_search.as_mut().and_then(AppSearch::active_commands_mut){
     p.refine(a);
     self.launcher_focus=if p.enabled(a){Some(choice)}else{None};
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::UtilityHub=>{
    // Open the existing native utility hub. No app ACK or focus change.
    self.utility_origin=Some(UtilityOrigin::Apps);
    self.settings=Some(SettingsPage::Utilities);self.launcher_focus=None;
   },
   Settings(page)=>{
    #[cfg(not(feature="slint-about"))]
    if page==SettingsPage::Home{
     if matches!(self.settings,Some(SettingsPage::Converter|SettingsPage::Capacity)){
      if let Some(slot)=self.utility_from_history.take(){
       let focus=if self.settings==Some(SettingsPage::Capacity){desktop_calculator::CAPACITY_ENTRY}else{desktop_calculator::CONVERT_ENTRY};
       self.converter=desktop_converter::Converter::new();self.capacity=desktop_capacity::Capacity::new();
       if self.calculator.has_record(slot){
        self.settings=Some(SettingsPage::CalculatorHistory(desktop_calculator::HistoryPage::Detail(slot)));
        self.launcher_focus=Some(focus);
       }else{self.settings=Some(SettingsPage::Calculator);self.launcher_focus=None;}
       return;
      }
     }
     if let Some(origin)=self.utility_origin{
      match self.settings{
       Some(SettingsPage::Calculator|SettingsPage::DecimalCalculator|SettingsPage::DecimalHistory(_)|SettingsPage::CalculatorHistory(_)|SettingsPage::Converter|SettingsPage::Capacity)=>{
        let slot=match self.settings{Some(SettingsPage::Converter)=>1,Some(SettingsPage::Capacity)=>2,_=>0};
        self.calculator=desktop_calculator::Calculator::new();self.decimal_calculator=desktop_decimal_calculator::DecimalCalculator::new();
        self.converter=desktop_converter::Converter::new();self.capacity=desktop_capacity::Capacity::new();
        self.settings=Some(SettingsPage::Utilities);self.launcher_focus=Some(slot);return;
       },
       Some(SettingsPage::Utilities)=>{
        self.utility_origin=None;
        match origin{
         UtilityOrigin::Apps=>{self.settings=None;self.launcher_focus=APPS_VIEW.iter().position(|&(_,action,_,_)|matches!(action,LauncherAction::UtilityHub));},
         UtilityOrigin::Tour=>{self.settings=Some(SettingsPage::Guide(help::Page::Course));self.launcher_focus=Some(5);},
        }
        return;
       },_=>{},
      }
     }
    }
    #[cfg(not(feature="slint-about"))]
    if matches!(self.settings,Some(SettingsPage::Calculator|SettingsPage::DecimalCalculator|SettingsPage::DecimalHistory(_)|SettingsPage::CalculatorHistory(_))){self.calculator=desktop_calculator::Calculator::new();self.decimal_calculator=desktop_decimal_calculator::DecimalCalculator::new();}
    #[cfg(not(feature="slint-about"))]
    if self.settings==Some(SettingsPage::Converter){self.converter=desktop_converter::Converter::new();}
    #[cfg(not(feature="slint-about"))]
    if self.settings==Some(SettingsPage::Capacity){self.capacity=desktop_capacity::Capacity::new();}
    #[cfg(not(feature="slint-about"))]
    if let Some(focus)=display_tools::preset_focus(self.settings,page){
     self.settings=Some(page);self.launcher_focus=Some(focus);return;
    }
    self.launcher_focus=if matches!(self.settings,Some(SettingsPage::DisplayTools(_)))&&page==SettingsPage::Display{
     Some(display_tools::DISPLAY_INDEX)
    }else if self.settings==Some(SettingsPage::LayoutGuide)&&page==SettingsPage::Display{
     Some(layout_guide::DISPLAY_ENTRY_INDEX)
    }else if cfg!(not(feature="slint-about")) && layout_guide::returning_from_details(self.settings,page){
     Some(layout_guide::DETAIL_ENTRY_INDEX)
    }else if display_tools::returning_from_overlap_details(self.settings,page){
     Some(1)
    }else if layout_guide::returning_from_gaps(self.settings,page){
     Some(layout_guide::GAP_ENTRY_INDEX)
    }else if matches!(self.settings,Some(SettingsPage::ScreenCheck(_)))&&page==SettingsPage::Display{
     Some(screen_check::DISPLAY_ENTRY_INDEX)
    }else if let SettingsPage::ScreenCheck(pattern)=page{
     Some(pattern.index())
    }else{self.settings.and_then(|from|about::return_focus(from,page))};
    self.settings=Some(page);
   },
   LauncherAction::DisplayTool(a)=>{
    self.display_tools.apply(a);
    #[cfg(not(feature="slint-about"))]
    if matches!(a,display_tools::Action::UndoReset)&&self.settings==Some(SettingsPage::DisplayTools(display_tools::Page::UndoReview)){
     self.settings=Some(SettingsPage::DisplayTools(display_tools::Page::Presets));self.launcher_focus=Some(4);return;
    }
    #[cfg(not(feature="slint-about"))]
    if matches!(a,display_tools::Action::RedoReset){
     self.settings=Some(SettingsPage::DisplayTools(display_tools::Page::Presets));self.launcher_focus=Some(3);return;
    }
    #[cfg(not(feature="slint-about"))]
    if let display_tools::Action::ApplyPreset(preset)=a{
     let (page,focus)=display_tools::applied_focus(preset);
     self.settings=Some(page);self.launcher_focus=Some(focus);return;
    }
    #[cfg(not(feature="slint-about"))]
    if matches!(a,display_tools::Action::ResetAll|display_tools::Action::UndoReset){
     self.launcher_focus=Some(choice);
     if !self.display_tools.enabled(a){
      if matches!(a,display_tools::Action::UndoReset){self.launcher_focus=Some(0);}
      else{self.advance_launcher_focus(false);}
     }
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Calculator(key)=>{
    self.calculator.apply(key);
    self.launcher_focus=Some(choice);
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::DecimalMode(enter)=>{
    if enter&&self.settings==Some(SettingsPage::Calculator){
     self.settings=Some(SettingsPage::DecimalCalculator);self.launcher_focus=None;
    }else if !enter&&self.settings==Some(SettingsPage::DecimalCalculator){
     self.settings=Some(SettingsPage::Calculator);self.launcher_focus=Some(desktop_calculator::DECIMAL_ENTRY);
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::DecimalCalculator(key)=>{
    if self.settings==Some(SettingsPage::DecimalCalculator){self.decimal_calculator.apply(key);self.launcher_focus=Some(choice);}
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::DecimalHistory(action)=>{
    use desktop_decimal_calculator::{HistoryPage as P,HistoryAction as A,HISTORY_ENTRY};
    let page=match self.settings{Some(SettingsPage::DecimalHistory(p))=>Some(p),_=>None};
    match (page,action){
     (None,A::Open) if self.settings==Some(SettingsPage::DecimalCalculator)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(if self.decimal_calculator.has_history(){0}else{4});
     },
     (Some(P::List),A::SummaryOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Summary));self.launcher_focus=Some(0);
     },
     (Some(P::Summary),A::StatsOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Stats));self.launcher_focus=Some(0);
     },
     (Some(P::Stats),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Summary));self.launcher_focus=Some(1);
     },
     (Some(P::Summary),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(10);
     },
     (Some(P::List),A::TransformOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Transform));self.launcher_focus=Some(0);
     },
     (Some(P::Transform),A::TransformApply) if self.decimal_calculator.recover_transform()=>{
      self.launcher_focus=Some(0);
     },
     (Some(P::Transform),A::RemovedOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Removed));self.launcher_focus=Some(0);
     },
     (Some(P::Removed),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Transform));self.launcher_focus=Some(2);
     },
     (Some(P::Removed),A::RestoreRemoved)=>{
      if let Some(slot)=self.decimal_calculator.restore_removed(){
       self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(usize::from(slot));
      }
     },
     (Some(P::Detail(slot)),A::RatioOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Ratio(slot)));self.launcher_focus=Some(0);
     },
     (Some(P::Ratio(slot)),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Detail(slot)));self.launcher_focus=Some(5);
     },
     (Some(P::Detail(slot)),A::RecordMemoryOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::RecordMemory(slot)));self.launcher_focus=Some(0);
     },
     (Some(P::RecordMemory(slot)),A::Memory(action))=>{
      if matches!(action,desktop_decimal_calculator::MemoryAction::Undo|desktop_decimal_calculator::MemoryAction::Redo){
       if self.decimal_calculator.memory_action(action){self.launcher_focus=Some(0);}
      }else{self.decimal_calculator.update_record_memory(slot,action);self.launcher_focus=Some(choice);}
     },
     (Some(P::RecordMemory(slot)),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Detail(slot)));self.launcher_focus=Some(4);
     },
     (Some(P::Detail(slot)),A::Remove)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::ConfirmRemove(slot)));self.launcher_focus=Some(0);
     },
     (Some(P::ConfirmRemove(slot)),A::CancelRemove)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Detail(slot)));self.launcher_focus=Some(3);
     },
     (Some(P::ConfirmRemove(slot)),A::ConfirmRemove) if self.decimal_calculator.remove_record(slot)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(9);
     },
     (Some(P::Transform),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(9);
     },
     (Some(P::List),A::PercentOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::PercentMenu));self.launcher_focus=Some(0);
     },
     (Some(P::PercentMenu),A::PercentSummary)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::PercentSummary));self.launcher_focus=Some(0);
     },
     (Some(P::PercentSummary),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::PercentMenu));self.launcher_focus=Some(6);
     },
     (Some(P::PercentMenu),A::PercentSelect(mode))=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::PercentReview(mode)));self.launcher_focus=Some(0);
     },
     (Some(P::PercentReview(mode)),A::PercentUse) if self.decimal_calculator.use_percent(mode)=>{
      self.settings=Some(SettingsPage::DecimalCalculator);self.launcher_focus=Some(HISTORY_ENTRY);
     },
     (Some(P::PercentReview(mode)),A::Back)=>{
      let slot=desktop_decimal_calculator::PercentMode::ALL.iter().position(|&m|m==mode).unwrap_or(0);
      self.settings=Some(SettingsPage::DecimalHistory(P::PercentMenu));self.launcher_focus=Some(slot);
     },
     (Some(P::PercentMenu),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(8);
     },
     (None,A::UnitOpen) if self.settings==Some(SettingsPage::DecimalCalculator)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitMenu));self.launcher_focus=Some(0);
     },
     (Some(P::UnitMenu|P::UnitMore|P::UnitExtra),A::UnitEdit)=>{
      self.settings=Some(SettingsPage::DecimalCalculator);self.launcher_focus=Some(desktop_decimal_calculator::UNITS_ENTRY);
     },
     (Some(P::List),A::UnitOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitMenu));self.launcher_focus=Some(0);
     },
     (Some(P::UnitMenu),A::UnitNext)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitMore));self.launcher_focus=Some(0);
     },
     (Some(P::UnitMore),A::UnitPrevious)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitMenu));self.launcher_focus=Some(5);
     },
     (Some(P::UnitMore),A::UnitNext)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitExtra));self.launcher_focus=Some(0);
     },
     (Some(P::UnitExtra),A::UnitPrevious)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitMore));self.launcher_focus=Some(5);
     },
     (Some(P::UnitMenu|P::UnitMore|P::UnitExtra),A::UnitSelect(pair))=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitDetail(pair,false)));self.launcher_focus=Some(0);
     },
     (Some(P::UnitDetail(pair,reverse)),A::UnitFormula)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitFormula(pair,reverse)));self.launcher_focus=Some(0);
     },
     (Some(P::UnitFormula(pair,reverse)),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitDetail(pair,reverse)));self.launcher_focus=Some(3);
     },
     (Some(P::UnitDetail(pair,reverse)),A::UnitUse) if self.decimal_calculator.use_conversion(pair,reverse)=>{
      self.settings=Some(SettingsPage::DecimalCalculator);self.launcher_focus=Some(HISTORY_ENTRY);
     },
     (Some(P::UnitDetail(pair,reverse)),A::UnitSwitch)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::UnitDetail(pair,!reverse)));self.launcher_focus=Some(choice);
     },
     (Some(P::UnitDetail(pair,_)),A::Back)=>{
      let slot=desktop_decimal_calculator::UnitPair::ALL.iter().position(|&p|p==pair).unwrap_or(0);
      self.settings=Some(SettingsPage::DecimalHistory(if slot<4{P::UnitMenu}else if slot<8{P::UnitMore}else{P::UnitExtra}));
      self.launcher_focus=Some(slot%4);
     },
     (Some(P::UnitMenu),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(7);
     },
     (Some(P::List),A::MemoryOpen)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Memory));self.launcher_focus=Some(0);
     },
     (Some(P::Memory),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(6);
     },
     (Some(P::Memory),A::Memory(action))=>{
      if self.decimal_calculator.memory_action(action)&&action==desktop_decimal_calculator::MemoryAction::Recall{
       self.settings=Some(SettingsPage::DecimalCalculator);self.launcher_focus=Some(HISTORY_ENTRY);
      }else{self.launcher_focus=Some(choice);}
     },
     (Some(P::List),A::Select(slot)) if self.decimal_calculator.has_record(slot)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Detail(slot)));self.launcher_focus=Some(0);
     },
     (Some(P::List),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalCalculator);self.launcher_focus=Some(HISTORY_ENTRY);
     },
     (Some(P::Detail(slot)),A::Back)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(usize::from(slot));
     },
     (Some(P::Detail(slot)),A::Use) if self.decimal_calculator.use_result(slot)=>{
      self.settings=Some(SettingsPage::DecimalCalculator);self.launcher_focus=Some(HISTORY_ENTRY);
     },
     (Some(P::Detail(slot)),A::Replay) if self.decimal_calculator.replay(slot)=>{
      self.settings=Some(SettingsPage::DecimalCalculator);self.launcher_focus=Some(desktop_calculator::EQUAL_ENTRY);
     },
     (Some(P::List),A::Clear)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::Clear));self.launcher_focus=Some(0);
     },
     (Some(P::Clear),A::CancelClear)=>{
      self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(5);
     },
     (Some(P::Clear),A::ConfirmClear)=>{
      self.decimal_calculator.clear_history();self.settings=Some(SettingsPage::DecimalHistory(P::List));self.launcher_focus=Some(4);
     },
     _=>{},
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Converter(desktop_converter::Key::ToCalculator)=>{
    if let Some(value)=self.converter.transfer_value(){
     if self.calculator.import_unsigned(u64::from(value)){
      self.converter=desktop_converter::Converter::new();self.utility_from_history=None;
      self.settings=Some(SettingsPage::Calculator);self.launcher_focus=None;
     }
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Converter(desktop_converter::Key::BackReview)
    if self.utility_from_history.is_some_and(|slot|self.calculator.negative_bits(slot).is_some())=>{
    // Signed history is a read-only bit inspection, not an editable
    // unsigned conversion. Back returns directly to that exact record.
    if let Some(slot)=self.utility_from_history.take(){
     self.converter=desktop_converter::Converter::new();
     self.settings=Some(SettingsPage::CalculatorHistory(desktop_calculator::HistoryPage::Detail(slot)));
     self.launcher_focus=Some(desktop_calculator::CONVERT_ENTRY);
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Converter(key)=>{
    self.converter.apply(key);self.launcher_focus=Some(match key{
     desktop_converter::Key::BitReview|desktop_converter::Key::TimeReview|desktop_converter::Key::RadixReview|desktop_converter::Key::ByteReview|desktop_converter::Key::BitInspect=>0,
     desktop_converter::Key::BitBack=>1,
     desktop_converter::Key::WordReview=>0,
     desktop_converter::Key::WordBack=>2,
     desktop_converter::Key::SwapReview=>0,
     desktop_converter::Key::SwapBack=>3,
     desktop_converter::Key::BitOps=>0,
     desktop_converter::Key::BitOpsBack=>5,
     desktop_converter::Key::BitEditBack=>1,
     desktop_converter::Key::BitRange=>0,
     desktop_converter::Key::RangeBack=>self.converter.range_entry(),
     desktop_converter::Key::RangeExtract|desktop_converter::Key::RangeApply=>0,
     desktop_converter::Key::RangeCancel=>7,
     desktop_converter::Key::BitEdit|desktop_converter::Key::BitChoose(_)|desktop_converter::Key::BitRecover|desktop_converter::Key::BitApply|desktop_converter::Key::BitCancel=>0,
     desktop_converter::Key::BackBytes=>2,
     desktop_converter::Key::BackReview=>self.converter.review_entry(),
     desktop_converter::Key::ComposeDuration|desktop_converter::Key::MathChoose(_)=>3,
     desktop_converter::Key::MathOpen|desktop_converter::Key::MathReview=>0,
     desktop_converter::Key::MathClose|desktop_converter::Key::MathEditCancel=>2,
     desktop_converter::Key::MathBack=>17,
     desktop_converter::Key::MathApply=>desktop_converter::DURATION_UNDO_ENTRY,
     desktop_converter::Key::DurationApply|desktop_converter::Key::DurationCancel|desktop_converter::Key::DurationUndo|desktop_converter::Key::DurationRedo=>desktop_converter::DURATION_ENTRY,
     _=>choice,
    });
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Capacity(desktop_capacity::Key::CalculatorLoad)=>{
    if let Some(value)=self.capacity.transfer_value(){
     if self.calculator.import_unsigned(value){
      self.capacity=desktop_capacity::Capacity::new();self.utility_from_history=None;
      self.settings=Some(SettingsPage::Calculator);self.launcher_focus=None;
     }
    }
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::Capacity(key)=>{
    self.capacity.apply(key);
    self.launcher_focus=Some(match key{
     desktop_capacity::Key::Overview|desktop_capacity::Key::CalculatorReview=>0,
     desktop_capacity::Key::CalculatorCancel=>2,
     desktop_capacity::Key::PlanOpen=>3,
     desktop_capacity::Key::BlockOpen|desktop_capacity::Key::BlockCompare|desktop_capacity::Key::BlockFit|desktop_capacity::Key::BlockLimitOpen|desktop_capacity::Key::BlockGapOpen|desktop_capacity::Key::BlockCustomOpen=>0,
     desktop_capacity::Key::BlockClose|desktop_capacity::Key::BlockCompareBack=>5,
     desktop_capacity::Key::BlockFitBack=>6,
     desktop_capacity::Key::BlockLimitBack|desktop_capacity::Key::BlockGapBack=>1,
     desktop_capacity::Key::BlockCustomApply|desktop_capacity::Key::BlockCustomCancel=>7,
     desktop_capacity::Key::FitReview|desktop_capacity::Key::CompareUnits=>0,
     desktop_capacity::Key::CompareBack=>1,
     desktop_capacity::Key::FitUsage=>0,
     desktop_capacity::Key::UsageBack=>2,
     desktop_capacity::Key::FitLimitUnits=>0,
     desktop_capacity::Key::LimitBack=>3,
     desktop_capacity::Key::PaddedFit=>0,
     desktop_capacity::Key::PaddedBack=>1,
     desktop_capacity::Key::FitBack=>4,
     desktop_capacity::Key::PlanClose=>if self.access_tools.large_labels(){5}else{3},
     desktop_capacity::Key::BackOverview|desktop_capacity::Key::UseBytes=>desktop_capacity::OVERVIEW_ENTRY,
     _=>choice,
    });
   },
   #[cfg(not(feature="slint-about"))]
   LauncherAction::CalculatorHistory(action)=>{
    use desktop_calculator::{HistoryAction as A,HistoryPage as P,HISTORY_ENTRY,MEMORY_ENTRY,REMOVE_ENTRY};
    let page=match self.settings{
     Some(SettingsPage::CalculatorHistory(page))=>Some(page),_=>None,
    };
    match (page,action){
     (None,A::Open)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::List));
      self.launcher_focus=Some(if self.calculator.has_history(){0}else{4});
     },
     (Some(P::List),A::Summary)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Summary));self.launcher_focus=Some(0);
     },
     (Some(P::Summary),A::Stats)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Stats));self.launcher_focus=Some(0);
     },
     (Some(P::Stats),A::StatsBack)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Summary));self.launcher_focus=Some(1);
     },
     (Some(P::Summary),A::SummaryBack)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::List));self.launcher_focus=Some(8);
     },
     (Some(P::List),A::Select(slot)) if self.calculator.has_record(slot)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Detail(slot)));
      self.launcher_focus=Some(0); // Back, never an implicit restore.
     },
     (Some(P::List),A::Back)=>{
      self.settings=Some(SettingsPage::Calculator);self.launcher_focus=Some(HISTORY_ENTRY);
     },
     (Some(P::Detail(slot)),A::Division)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(if self.calculator.review_remainder(slot){P::Remainder(slot)}else{P::Division(slot)}));self.launcher_focus=Some(0);
     },
     (Some(P::Division(slot)|P::Remainder(slot)),A::DivisionBack)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Detail(slot)));self.launcher_focus=Some(desktop_calculator::DIVISION_ENTRY);
     },
     (Some(P::Detail(slot)),A::Back)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::List));self.launcher_focus=Some(usize::from(slot));
     },
     (Some(P::Detail(slot)),A::Use) if self.calculator.use_record(slot)=>{
      self.settings=Some(SettingsPage::Calculator);self.launcher_focus=Some(HISTORY_ENTRY);
     },
     (Some(P::Detail(slot)),A::Replay) if self.calculator.replay_record(slot)=>{
      self.settings=Some(SettingsPage::Calculator);
      self.launcher_focus=Some(desktop_calculator::EQUAL_ENTRY);
     },
     (Some(P::Detail(slot)),A::Convert|A::ToCapacity)=>{
      if let Some(value)=self.calculator.converted_value(slot){
       // Copy only this completed unsigned-compatible record. Calculator
       // draft, operands and list stay untouched while the converter is open.
       if action==A::Convert{
        self.converter=desktop_converter::Converter::seeded(value);self.settings=Some(SettingsPage::Converter);
       }else{
        self.capacity=desktop_capacity::Capacity::seeded(u64::from(value));self.settings=Some(SettingsPage::Capacity);
       }
       self.utility_from_history=Some(slot);self.launcher_focus=None;
      }
     },
     (Some(P::Detail(slot)),A::ViewBits)=>{
      if let Some(bits)=self.calculator.negative_bits(slot){
       self.converter=desktop_converter::Converter::seeded_bit_review(bits);
       self.settings=Some(SettingsPage::Converter);
       self.utility_from_history=Some(slot);self.launcher_focus=Some(0);
      }
     },
     (Some(P::List),A::MemoryOpen)=>{
      self.calculator.memory_open();self.settings=Some(SettingsPage::CalculatorHistory(P::Memory));
      self.launcher_focus=Some(4); // Back is initially focused; no implicit store/recall.
     },
     (Some(P::Memory),A::MemoryHistory)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::MemoryHistory));self.launcher_focus=Some(0);
     },
     (Some(P::MemoryHistory),A::MemoryHistoryBack)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Memory));self.launcher_focus=Some(7);
     },
     (Some(P::MemoryHistory),A::Select(slot)) if self.calculator.has_record(slot)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::MemoryConfirm(slot)));self.launcher_focus=Some(0);
     },
     (Some(P::MemoryConfirm(slot)),A::MemoryCancel)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::MemoryHistory));self.launcher_focus=Some(usize::from(slot));
     },
     (Some(P::MemoryConfirm(slot)),action @ (A::MemoryHistoryAdd|A::MemoryHistorySub)) if self.calculator.memory_update_record(slot,action)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Memory));self.launcher_focus=Some(7);
     },
     (Some(P::MemoryConfirm(slot)),A::MemoryConfirm) if self.calculator.memory_store_record(slot)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Memory));self.launcher_focus=Some(7);
     },
     (Some(P::Memory),A::Back)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::List));self.launcher_focus=Some(MEMORY_ENTRY);
     },
     (Some(P::Memory),A::MemoryRecall)=>{
      if self.calculator.memory_action(action){
       self.settings=Some(SettingsPage::Calculator);self.launcher_focus=Some(HISTORY_ENTRY);
      }
     },
     (Some(P::Memory),A::MemoryStore|A::MemoryAdd|A::MemorySub|A::MemoryClear|A::MemoryUndo|A::MemoryRedo)=>{
      self.calculator.memory_action(action);
      self.launcher_focus=Some(if self.calculator.history_enabled(P::Memory,action){choice}else{4});
     },
     (Some(P::Detail(slot)),A::Remove) if self.calculator.has_record(slot)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::ConfirmRemove(slot)));self.launcher_focus=Some(0);
     },
     (Some(P::ConfirmRemove(slot)),A::CancelRemove)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::Detail(slot)));self.launcher_focus=Some(REMOVE_ENTRY);
     },
     (Some(P::ConfirmRemove(slot)),A::ConfirmRemove) if self.calculator.remove_record(slot)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::List));self.launcher_focus=Some(7);
     },
     (Some(P::List),A::UndoRemove)=>{
      if let Some(slot)=self.calculator.undo_remove(){self.launcher_focus=Some(usize::from(slot));}
     },
     (Some(P::List),A::Clear) if self.calculator.has_history()=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::ConfirmClear));self.launcher_focus=Some(0);
     },
     (Some(P::ConfirmClear),A::CancelClear)=>{
      self.settings=Some(SettingsPage::CalculatorHistory(P::List));self.launcher_focus=Some(5);
     },
     (Some(P::ConfirmClear),A::ConfirmClear)=>{
      self.calculator.clear_history();self.settings=Some(SettingsPage::CalculatorHistory(P::List));self.launcher_focus=Some(4);
     },
     _=>{},
    }
   },
   LauncherAction::Help(action)=>match action{
    help::Action::Open(page)=>{
     self.settings=Some(SettingsPage::Guide(page));
     self.launcher_focus=None;
    },
    help::Action::Home=>{
     self.launcher_focus=self.settings.and_then(|state|match state{
      SettingsPage::Guide(page)=>Some(help::topic_index(page)),_=>None,
     });
     self.settings=Some(SettingsPage::Shortcuts);
    },
    help::Action::Apps=>self.set_launcher(true),
    help::Action::Search=>{self.set_launcher(true);self.start_app_search();},
    help::Action::Target=>{},
    help::Action::Course=>{
     self.settings=Some(SettingsPage::Guide(help::Page::Course));
     self.launcher_focus=Some(1).filter(|_|self.help_course.enabled(help::Action::Next));
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::AppsTourBack=>{
     if self.tour_apps_return&&self.launcher_mode()==1{self.tour_apps_return=false;self.settings=Some(SettingsPage::Guide(help::Page::Course));self.launcher_focus=Some(5);}
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::IndexOpen=>{
     let (second,slot)=help::index_slot(self.help_course.lesson());
     self.settings=Some(SettingsPage::Guide(help::Page::CourseIndex(second)));
     self.launcher_focus=Some(slot);
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::IndexPage(second,_)=>{
     self.settings=Some(SettingsPage::Guide(help::Page::CourseIndex(second.min(2))));
     self.launcher_focus=Some(0);
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::Lesson(slot)=>{
     self.help_course.apply(help::Action::Lesson(slot));
     self.settings=Some(SettingsPage::Guide(help::Page::Course));
     self.launcher_focus=Some(help::INDEX_OPEN_SLOT);
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::IndexBack=>{
     self.settings=Some(SettingsPage::Guide(help::Page::Course));
     self.launcher_focus=Some(help::INDEX_OPEN_SLOT);
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::HindiAppsToggle=>{
     if self.settings==Some(SettingsPage::Guide(help::Page::HindiPilot)){self.hindi_label_preview=!self.hindi_label_preview;}
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::HindiTitlesToggle=>{
     if self.settings==Some(SettingsPage::Guide(help::Page::HindiPilot)){self.hindi_title_preview=!self.hindi_title_preview;}
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::HindiPilotBack=>{
     if self.settings==Some(SettingsPage::Guide(help::Page::HindiPilot)){
      self.settings=Some(SettingsPage::Guide(help::Page::Start));self.launcher_focus=Some(help::HINDI_PILOT_SLOT);
     }
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::KeyGuideBack=>{
     self.settings=Some(SettingsPage::Guide(help::Page::Start));
     self.launcher_focus=Some(help::KEY_GUIDE_SLOT);
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::InspectStatus=>{
     if self.settings==Some(SettingsPage::Guide(help::Page::Status)){
      self.set_launcher(true);self.status_tray.open();self.status_from_help=Some(help::Page::Status);
     }
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::AccessDetailBack=>{
     if self.settings==Some(SettingsPage::Guide(help::Page::AccessDetail)){
      self.settings=Some(SettingsPage::Guide(help::Page::Access));
      self.launcher_focus=Some(help::ACCESS_DETAIL_SLOT);
     }
    },
    help::Action::CourseBack=>{
     self.settings=Some(SettingsPage::Guide(help::Page::Start));
     self.launcher_focus=Some(5);
    },
    help::Action::Demo=>match self.help_course.lesson(){
     0=>{self.set_launcher(true);#[cfg(not(feature="slint-about"))] {self.tour_apps_return=true;}},
     1=>{
      self.set_launcher(true);self.start_app_search();
      #[cfg(not(feature="slint-about"))] {self.tour_search_return=true;}
     },
     2=>{
      self.set_launcher(true);self.start_app_search();self.open_command_palette(false);
      #[cfg(not(feature="slint-about"))] {self.tour_search_return=true;}
     },
     3=>{self.set_launcher(true);self.appearance_entry_theme=Some(self.theme);
      #[cfg(not(feature="slint-about"))] {self.tour_appearance_return=true;}
     },
     4=>{
      self.settings=Some(SettingsPage::Display);self.launcher_focus=None;
      #[cfg(not(feature="slint-about"))] {self.tour_settings_return=self.settings;}
     },
     #[cfg(not(feature="slint-about"))]
     5=>{self.settings=Some(SettingsPage::Accessibility);self.launcher_focus=None;self.tour_settings_return=self.settings;},
     #[cfg(not(feature="slint-about"))]
     6=>{self.frame.windows[0].minimized=false;self.frame.front=1;self.set_launcher(false);},
     #[cfg(not(feature="slint-about"))]
     7=>{self.set_launcher(true);self.start_app_search();self.tour_search_return=true;},
     #[cfg(not(feature="slint-about"))]
     8=>{self.open_session();self.session=Some(SessionPage::Guide);self.tour_session_return=true;},
     #[cfg(not(feature="slint-about"))]
     9=>{self.utility_origin=Some(UtilityOrigin::Tour);self.settings=Some(SettingsPage::Utilities);self.launcher_focus=None;},
     #[cfg(not(feature="slint-about"))]
     10=>{self.set_launcher(true);self.status_tray.open();self.status_from_help=Some(help::Page::Course);},
     #[cfg(not(feature="slint-about"))]
     11=>{self.open_organizer(false);self.tour_organizer_return=true;},
     #[cfg(not(feature="slint-about"))]
     12=>{self.open_organizer(false);self.organizer.page=Some(OrganizerPage::Visibility);self.tour_organizer_return=true;},
     _=>{self.settings=Some(SettingsPage::Accessibility);self.launcher_focus=None;},
    },
    #[cfg(feature="slint-about")]
    help::Action::Reset=>self.help_course.apply(help::Action::Reset),
    #[cfg(not(feature="slint-about"))]
    help::Action::Reset=>{
     self.settings=Some(SettingsPage::Guide(help::Page::CourseReset));self.launcher_focus=None;
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::ConfirmReset=>{
     if self.settings==Some(SettingsPage::Guide(help::Page::CourseReset)){
      self.help_course.apply(help::Action::ConfirmReset);
      self.settings=Some(SettingsPage::Guide(help::Page::Course));self.launcher_focus=None;
     }
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::CancelReset=>{
     self.settings=Some(SettingsPage::Guide(help::Page::Course));self.launcher_focus=Some(7);
    },
    #[cfg(not(feature="slint-about"))]
    help::Action::UndoReset=>{self.help_course.apply(help::Action::UndoReset);self.launcher_focus=None;},
    action @ (help::Action::Previous|help::Action::Next|help::Action::Read|
      help::Action::SkipUnread|help::Action::Expand)=>self.help_course.apply(action),
    help::Action::Restart=>{
     self.settings=Some(SettingsPage::Guide(help::Page::Practice(0)));
     self.launcher_focus=Some(0);
    },
   },
   SettingsBack=>{
    #[cfg(not(feature="slint-about"))]
    if self.settings.is_some()&&self.settings==self.tour_settings_return&&self.access_tools.choices().is_none(){
     self.tour_settings_return=None;
     self.settings=Some(SettingsPage::Guide(help::Page::Course));
     self.launcher_focus=Some(5);
     return;
    }
    self.launcher_focus=match self.settings{
     Some(SettingsPage::Accessibility)=>Some(0),Some(SettingsPage::Display)=>Some(1),
     Some(SettingsPage::Shortcuts)=>Some(2),_=>None,
    };
    self.settings=Some(SettingsPage::Home);
   },
   SettingsClose=>self.set_launcher(false),
   Setting(flag) if flag>=ACCESS_TOOLS=>self.access_tools.apply(flag,&mut self.launcher_focus),
   OpenOrganizer=>self.open_organizer(true),
   OrganizerAction(op)=>match op{
    Organize::Close=>{
     #[cfg(not(feature="slint-about"))]
     if self.tour_organizer_return{
      self.set_launcher(true);self.settings=Some(SettingsPage::Guide(help::Page::Course));self.launcher_focus=Some(5);return;
     }
     self.set_launcher(false);
    },
    #[cfg(not(feature="slint-about"))]
    Organize::Page(OrganizerPage::PlacementMap)=>{
     if self.organizer.page==Some(OrganizerPage::PlacementPreview){
      self.organizer.page=Some(OrganizerPage::PlacementMap);self.organizer.map_free=false;self.launcher_focus=Some(0);
     }
    },
    #[cfg(not(feature="slint-about"))]
    Organize::Page(OrganizerPage::PairMap)=>{
     if self.organizer.page==Some(OrganizerPage::PairFit){
      self.organizer.page=Some(OrganizerPage::PairMap);self.organizer.map_free=false;self.launcher_focus=Some(0);
     }
    },
    #[cfg(not(feature="slint-about"))]
    Organize::Page(OrganizerPage::SavedMap)=>{
     if self.organizer.page==Some(OrganizerPage::Review){
      self.organizer.page=Some(OrganizerPage::SavedMap);self.organizer.map_free=false;self.launcher_focus=Some(0);
     }
    },
    Organize::Page(page)=>{
     self.organizer.page=Some(page);self.launcher_focus=None;self.organizer.message=b"";
     #[cfg(not(feature="slint-about"))]
     {self.organizer.placement_preview=None;}
    },
    Organize::Return=>{
     #[cfg(not(feature="slint-about"))]
     if self.organizer.page==Some(OrganizerPage::DragSettings){
      self.organizer.page=Some(OrganizerPage::Precision);self.organizer.message=b"";
      self.launcher_focus=self.launcher_choices().iter().position(|&(_,a,_,_)|matches!(a,OrganizerAction(Organize::Page(OrganizerPage::DragSettings))));
      return;
     }
     #[cfg(not(feature="slint-about"))]
     if self.organizer.page==Some(OrganizerPage::Visibility)&&self.tour_organizer_return&&self.help_course.lesson()==12{
      self.set_launcher(true);self.settings=Some(SettingsPage::Guide(help::Page::Course));self.launcher_focus=Some(5);return;
     }
     if self.organizer.page==Some(OrganizerPage::Home){
      #[cfg(not(feature="slint-about"))]
      if let Some(origin)=self.organizer.diagnostic_origin{
       self.open_settings();self.settings=Some(origin);
       self.launcher_focus=Some(match origin{
        SettingsPage::LayoutDetails=>layout_guide::ARRANGE_ENTRY_INDEX,
        _=>1,
       });return;
      }
      self.open_settings();
      self.launcher_focus=SETTINGS_HOME.iter().position(|&(_,a,_,_)|matches!(a,OpenOrganizer));
     }else{
      #[cfg(not(feature="slint-about"))]
      if self.organizer.page==Some(OrganizerPage::PlacementMap){
       self.organizer.page=Some(OrganizerPage::PlacementPreview);
       self.launcher_focus=Some(10);return;
      }
      #[cfg(not(feature="slint-about"))]
      if self.organizer.page==Some(OrganizerPage::PairMap){
       self.organizer.page=Some(OrganizerPage::PairFit);self.launcher_focus=Some(3);return;
      }
      #[cfg(not(feature="slint-about"))]
      if self.organizer.page==Some(OrganizerPage::PlacementPreview){
       self.organizer.page=Some(OrganizerPage::Placement);self.organizer.message=b"";
       self.organizer.placement_preview=None;
       self.launcher_focus=Some(9);
       return;
      }
      #[cfg(not(feature="slint-about"))]
      if self.organizer.page==Some(OrganizerPage::SavedMap){
       self.organizer.page=Some(OrganizerPage::Review);self.launcher_focus=Some(5);return;
      }
      #[cfg(not(feature="slint-about"))]
      if self.organizer.page==Some(OrganizerPage::Review){
       self.organizer.page=Some(OrganizerPage::Memory);self.organizer.message=b"";
       self.launcher_focus=ORGANIZER_MEMORY.iter().position(|&(_,a,_,_)|matches!(a,OrganizerAction(Organize::Page(OrganizerPage::Review))));
       return;
      }
      let previous=self.organizer.page;
      #[cfg(not(feature="slint-about"))]
      if previous==Some(OrganizerPage::FocusMode){
       if let Some((held,help))=self.focus_from_status.take(){
        self.set_launcher(true);self.status_tray.return_from_focus_review(held);
        self.status_from_help=help;return;
       }
      }
      #[cfg(not(feature="slint-about"))]
      {if previous==Some(OrganizerPage::PairFit){self.organizer.placement_preview=None;}
       if previous==Some(OrganizerPage::FocusMode){self.organizer.focus_layout.cancel();}}
      self.organizer.page=Some(OrganizerPage::Home);self.organizer.message=b"";
      self.launcher_focus=ORGANIZER_HOME.iter().position(|&(_,a,_,_)|match a{
       OrganizerAction(Organize::Page(page))=>Some(page)==previous,_=>false,
      });
     }
    },
    #[cfg(not(feature="slint-about"))]
    Organize::PreviewPick(..)|Organize::PreviewPair(_)|Organize::PreviewSwap|Organize::PreviewCascade=>{
     self.organizer.act(op,&mut self.frame);
     self.launcher_focus=Some(choice);
    },
    #[cfg(not(feature="slint-about"))]
    Organize::MapFree=>{
     if self.organizer.enabled(op,&self.frame,self.floating.is_some()){
      self.organizer.map_free=!self.organizer.map_free;self.launcher_focus=Some(choice);
     }
    },
    #[cfg(not(feature="slint-about"))]
    Organize::PreviewApply=>{
     let preset=self.organizer.placement_preview.map(|p|p.preset);
     self.organizer.act(op,&mut self.frame);
     self.launcher_focus=self.launcher_choices().iter().position(|&(_,a,_,_)|match (a,preset){
      (OrganizerAction(Organize::PreviewPick(x,y)),Some(PlacementIntent::Single(px,py)))=>x==px&&y==py,
      (OrganizerAction(Organize::PreviewPair(h)),Some(PlacementIntent::Pair(ph)))=>h==ph,
      (OrganizerAction(Organize::PreviewSwap),Some(PlacementIntent::Swap))=>true,
      (OrganizerAction(Organize::PreviewCascade),Some(PlacementIntent::Cascade))=>true,
      _=>false,
     });
    },
    #[cfg(not(feature="slint-about"))]
    Organize::PreviewFocus(slot)=>{
     self.organizer.focus_layout.preview(&self.frame,slot,self.floating.is_some());
     self.launcher_focus=Some(choice);
    },
    #[cfg(not(feature="slint-about"))]
    Organize::ApplyFocus=>{
     if self.organizer.focus_layout.apply(&mut self.frame,self.floating.is_some()){
      self.organizer.synchronize(&self.frame);self.drag=None;self.launcher_focus=Some(5);
     }
    },
    #[cfg(not(feature="slint-about"))]
    Organize::RestoreFocus=>{
     if self.organizer.focus_layout.restore(&mut self.frame,self.floating.is_some()){
      self.organizer.synchronize(&self.frame);self.drag=None;self.launcher_focus=Some(0);
     }
    },
    #[cfg(not(feature="slint-about"))]
    Organize::ForgetFocus=>{
     if self.organizer.focus_layout.has_review(){self.organizer.focus_layout.cancel();}
     else{self.organizer.focus_layout.forget();}
     self.launcher_focus=Some(if self.organizer.focus_layout.can_restore(&self.frame,self.floating.is_some()){5}else if self.organizer.focus_layout.has_reference(){2}else{0});
    },
    #[cfg(not(feature="slint-about"))]
    Organize::SetVisibility(slot,show)=>{
     let before=self.frame;let tiled_before=self.floating.is_some();
     if show{self.show_layout_window(slot);}else{self.minimize_window(slot);}
     self.organizer.visibility_history.record(&before,tiled_before,&self.frame,self.floating.is_some());
     // After the action, focus its now-enabled counterpart. A repeated
     // Enter may explicitly restore/hide again, never pass into an app.
     self.launcher_focus=self.launcher_choices().iter().position(|&(_,a,_,_)|matches!(a,OrganizerAction(Organize::SetVisibility(i,next)) if i==slot&&next!=show));
     self.organizer.message=if tiled_before&&!self.floating.is_some(){b"FLOATING RESTORED"}else{b"CLIENTS RETAINED"};
    },
    #[cfg(not(feature="slint-about"))]
    Organize::Reveal if self.organizer.page==Some(OrganizerPage::Visibility)=>{
     let before=self.frame;let tiled=self.floating.is_some();
     self.organizer.act(op,&mut self.frame);
     self.organizer.visibility_history.record(&before,tiled,&self.frame,tiled);
     self.organizer.message=b"BOTH CLIENTS VISIBLE";
     self.launcher_focus=Some(6);
    },
    #[cfg(not(feature="slint-about"))]
    Organize::VisibilityReplay(redo)=>{
     if self.organizer.visibility_history.replay(redo,&mut self.frame,self.floating.is_some()){
      self.organizer.message=if redo{b"VISIBILITY REDONE"}else{b"VISIBILITY UNDONE"};
      self.launcher_focus=Some(if redo{6}else{7});self.drag=None;
     }
    },
    #[cfg(not(feature="slint-about"))]
    Organize::ToggleDragSnap|Organize::CycleDragStrength|Organize::CycleDragScope|Organize::CycleDragAxis|Organize::ToggleDragLock(_)|Organize::ResetDrag=>{
     self.organizer.act(op,&mut self.frame);self.launcher_focus=Some(choice);
    },
    _=>self.organizer.act(op,&mut self.frame),
   },
   LauncherAction::Session(SessionAction::Back)=>{
    self.session=None;self.launcher_focus=None;
   },
   LauncherAction::Session(action)=>{
    #[cfg(not(feature="slint-about"))]
    if matches!(action,SessionAction::Return)&&self.return_from_tour_session_guide(){return;}
    if let Some(before)=self.session{
     let after=before.select(action);
     self.session=Some(after);
     if after!=before{self.launcher_focus=Some(0);}
    }
   },
   Setting(flag)=>self.access^=flag,
   ResetAccess=>{self.access=0;self.access_tools=AccessTools::new();},
   WindowLayout=>self.toggle_tile_layout(),
   CenterWindow=>{
    let slot=usize::from(self.frame.front-1);
    let w=&mut self.frame.windows[slot];
    w.x=(self.frame.width-w.width)/2;
    w.y=48+(self.frame.height-90-w.height)/2;
   },
   ShowTerminal=>self.show_layout_window(1),
   #[cfg(not(feature="slint-about"))]
   LauncherAction::ShowFiles=>self.show_layout_window(0),
   Back=>{
    #[cfg(not(feature="slint-about"))]
    if self.tour_appearance_return&&self.appearance_entry_theme.is_some()&&self.studio.is_none(){
     self.tour_appearance_return=false;self.appearance_entry_theme=None;
     self.settings=Some(SettingsPage::Guide(help::Page::Course));self.launcher_focus=Some(5);return;
    }
    self.appearance_entry_theme=None;
    let menu=if self.settings==Some(SettingsPage::Home){&SETTINGS_HOME[..]}else{&APPS_VIEW[..]};
    self.launcher_focus=menu.iter().position(|&(_,action,_,_)|matches!(action,Appearance));
   },
  }
 }
 fn show_layout_window(&mut self,slot:usize){
  self.frame.windows[slot].minimized=false;
  self.frame.front=slot as u8+1;
 }
 fn note_help_input(&mut self,flags:u8){
  if let Some(SettingsPage::Guide(help::Page::Practice(current)))=self.settings{
   self.settings=Some(SettingsPage::Guide(help::Page::Practice(current|flags)));
  }
 }
 fn help_activation_target(&self,slot:usize)->bool{
  matches!(self.launcher_choices().get(slot),
           Some((_,LauncherAction::Help(help::Action::Target),_,_)))
 }
 fn open_quick_dock(&mut self){
  if self.dock_quick.is_some(){self.set_launcher(false);return;}
  self.set_launcher(true);
  self.dock_quick=Some(dock_quick::Menu::new(dock_quick::Category::Apps));
 }
 fn quick_enabled(&self,action:dock_quick::Action)->bool{
  use dock_quick::Action;
  match action{
   Action::Place(..)=>self.floating.is_none(),
   Action::Tile=>self.floating.is_some()||tile_layout(&self.frame).is_some(),
   Action::Minimize=>!self.frame.windows[1].minimized,
   _=>true,
  }
 }
 fn quick_dock_cell(&mut self,index:usize){
  use dock_quick::{Menu,TABS};
  let Some(menu)=self.dock_quick else{return;};
  if self.dock_pins.open{
   match self.dock_pins.activate(index){
    dock_quick::PinNav::Stay=>{},
    dock_quick::PinNav::Back=>{
     self.dock_pins.close();
     if let Some(menu)=&mut self.dock_quick{menu.focus=dock_quick::PIN_ENTRY;}
    },
    dock_quick::PinNav::Launch(a)=>self.run_quick_action(a),
   }
   return;
  }
  if index==dock_quick::PIN_ENTRY{self.dock_pins.show();return;}
  if let Some(&(_,tab))=TABS.get(index){self.dock_quick=Some(Menu::new(tab));return;}
  let Some(&(_,action))=menu.category.items().get(index-TABS.len()) else{return;};
  self.run_quick_action(action);
 }
 fn run_quick_action(&mut self,action:dock_quick::Action){
  use dock_quick::{Action,Position};
  if !self.quick_enabled(action){return;}
  self.set_launcher(false);
  match action{
   Action::Apps=>self.set_launcher(true),
   Action::Search=>{self.set_launcher(true);self.start_app_search();},
   #[cfg(not(feature="slint-about"))]
   Action::Recent=>{
    self.set_launcher(true);self.start_app_search();self.open_command_palette(false);
    self.open_recent_commands();
   },
   #[cfg(not(feature="slint-about"))]
   Action::Favorites=>{
    self.set_launcher(true);self.start_app_search();self.open_command_palette(false);
    if let Some(s)=&mut self.app_search{s.favorite_open=true;}
   },
   #[cfg(not(feature="slint-about"))]
   Action::Status=>{self.set_launcher(true);self.status_tray.open();},
   #[cfg(not(feature="slint-about"))]
   Action::FocusLayout=>{self.open_organizer(false);self.organizer.page=Some(OrganizerPage::FocusMode);},
   #[cfg(not(feature="slint-about"))]
   Action::WindowVisibility=>{self.open_organizer(false);self.organizer.page=Some(OrganizerPage::Visibility);},
   #[cfg(not(feature="slint-about"))]
   Action::UnitConversions=>{self.open_settings();self.settings=Some(SettingsPage::DecimalHistory(desktop_decimal_calculator::HistoryPage::UnitMenu));},
   Action::Appearance=>{self.set_launcher(true);self.appearance_entry_theme=Some(self.theme);},
   Action::Focus(front)=>{
    self.frame.windows[usize::from(front-1)].minimized=false;
    self.frame.front=front;
   },
   Action::Place(front,position)=>{
    let w=&mut self.frame.windows[usize::from(front-1)];
    let right=self.frame.width-w.width;
    let bottom=self.frame.height-42-w.height;
    w.x=match position{Position::Center=>right/2,_ if front==1=>0,_=>right};
    w.y=match position{Position::Center=>48+(bottom-48)/2,Position::Top=>48,Position::Bottom=>bottom};
    w.minimized=false;
    self.frame.front=front;
   },
   Action::Tile=>self.toggle_tile_layout(),
   Action::Minimize=>self.minimize_terminal(),
   #[cfg(not(feature="slint-about"))]
   Action::Tools|Action::Calculator|Action::Converter|Action::Capacity|Action::DecimalMode=>{
    // The existing native utility hub owns navigation and temporary state.
    // A shortcut opens a clean utility, never dispatches an app action.
    self.set_launcher(true);
    self.utility_origin=Some(UtilityOrigin::Apps);
    self.settings=Some(match action{
     Action::Calculator=>SettingsPage::Calculator,
     Action::DecimalMode=>SettingsPage::DecimalCalculator,
     Action::Converter=>SettingsPage::Converter,
     Action::Capacity=>SettingsPage::Capacity,
     _=>SettingsPage::Utilities,
    });
   },
   Action::Settings|Action::Access|Action::Display|Action::Help=>{
    self.open_settings();
    self.settings=Some(match action{
     Action::Access=>SettingsPage::Accessibility,Action::Display=>SettingsPage::Display,
     // The Shortcuts page owns the Guided Help topic hub.
     Action::Help=>SettingsPage::Shortcuts,_=>SettingsPage::Home,
    });
   }
  }
 }
 fn quick_dock_press(&mut self,x:u16,y:u16){
  let Some(menu)=self.dock_quick else{return;};
  let p=dock_quick::panel(self.frame.width,self.frame.height);
  if !p.hit(x,y){self.set_launcher(false);return;}
  if self.dock_pins.open{
   for i in 0..self.dock_pins.count(){
    if self.dock_pins.rect(p,i).hit(x,y){
     if self.dock_pins.enabled(i){self.dock_pins.focus=i;}
     self.quick_dock_cell(i);return;
    }
   }
   return;
  }
  if dock_quick::pin_entry(p).hit(x,y){self.quick_dock_cell(dock_quick::PIN_ENTRY);return;}
  for i in 0..dock_quick::TABS.len()+menu.category.items().len(){
   if dock_quick::cell(p,i).hit(x,y){self.quick_dock_cell(i);break;}
  }
 }
 fn switch_decision(&mut self, decision:SwitchDecision){
  match decision{
   SwitchDecision::Stay=>{},
   SwitchDecision::Cancel=>self.set_launcher(false),
   SwitchDecision::Activate(app)=>{
    self.frame.windows[usize::from(app-1)].minimized=false;
    self.frame.front=app;
    self.set_launcher(false);
   },
  }
 }
 #[cfg(not(feature="slint-about"))]
 fn observe_accepted_geometry(&mut self){
  self.organizer.invalidate_placement(&self.frame);
  self.organizer.focus_layout.observe(&self.frame,self.floating.is_some());
  self.organizer.visibility_history.observe(&self.frame,self.floating.is_some());
 }
 pub fn control(&mut self,request:&[u8])->Option<u8>{
  // Unpressed motion changes only the small validated frame and
  // the existing guided-help movement flag. Button edges, drag,
  // quarantine and the hover-aware Switcher keep the full transaction.
  #[cfg(not(feature="slint-about"))]
  if let [b'M',xl,xh,yl,yh,0]=request{
   if !self.down&&!self.recovery_release&&self.drag.is_none()&&self.drag_origin.is_none()
      &&self.switcher.is_none(){
    let x=u16::from_le_bytes([*xl,*xh]);let y=u16::from_le_bytes([*yl,*yh]);
    let mut proposed=self.frame;proposed.pointer_x=x;proposed.pointer_y=y;
    DesktopFrame::parse(&proposed.wire())?;
    if (x,y)!=(self.frame.pointer_x,self.frame.pointer_y)&&launcher_hit(SETTINGS_PANEL,x,y,self.frame.height){
     self.note_help_input(help::MOVE);
    }
    self.frame=proposed;self.open_notes=false;self.client_action=None;
    self.drag_snap_axes=0;self.observe_accepted_geometry();
    return Some(self.front());
   }
  }
  self.control_transaction(request)
 }
 fn control_transaction(&mut self,request:&[u8])->Option<u8>{
  let mut next=self.clone();
  #[cfg(not(feature="slint-about"))]
  {next.open_notes=false;next.client_action=None;}
  match request{
   [b'P',front @ (1|2)]=>{
    if next.switcher.is_some(){next.set_launcher(false);}
    next.frame.windows[*front as usize-1].minimized=false;next.frame.front=*front;
   },
   [b'W',key] if matches!(key,b'O'|b'\t'|0x0e|0x10|b'1'|b'2'|b'\n'|b'a'|0)=>{
    if *key==b'O'&&!next.frame.launcher{
     next.set_launcher(true);
     let switcher=Switcher::new(next.frame.front);
     #[cfg(not(feature="slint-about"))]
     let switcher=switcher.with_access(next.access_tools.large_labels(),next.access_tools.outline_focus(),next.access&STRONG_FOCUS!=0).with_hindi_titles(next.hindi_title_preview);
     next.switcher=Some(switcher);
    }else if let Some(switcher)=next.switcher.as_mut(){
     let decision=switcher.key(*key);
     next.switch_decision(decision);
    }
    // Recovery replays or input for a closed chooser are no-ops.
   },
   [b'Q',key]=>{
    let caret_key=matches!(key,b'['|b']'|b'{'|b'}');
    // Newly admitted caret keys must not even disturb the focus of a
    // Review/Recent modal or the original append-only Slint pilot.
    #[cfg(not(feature="slint-about"))]
    let allowed=(!next.query_open()||*key==0)&&(!next.command_pin_review()||*key==0)&&(!caret_key||(!next.recent_open()&&!next.favorite_open()&&next.command_preview().is_none()));
    #[cfg(feature="slint-about")]
    let allowed=!caret_key;
    if allowed {
     if let Some(search)=&mut next.app_search{
      search.key(*key);
      next.launcher_focus=None;
     }
    }
    // A replacement compositor intentionally drops the ephemeral search.
    // A replay of its last query is a harmless no-op, not an app key.
   },
   [b'U',key]=>{
    // Replayed input after compositor replacement is inert outside a utility.
    #[cfg(not(feature="slint-about"))]
    next.utility_key(*key);
    #[cfg(feature="slint-about")]
    let _=key;
   },
   [b'V',key]=>{
    // Replay of Session input into a replacement compositor is a harmless no-op.
    if *key==b'j'&&next.launcher_mode()==1{next.open_session();}
    else if matches!((next.session,*key),(Some(SessionPage::Menu),8|127)){
     next.session=None;next.launcher_focus=None;
    }else if let Some(before)=next.session{
     #[cfg(not(feature="slint-about"))]
     let returned=matches!(*key,8|127)&&next.return_from_tour_session_guide();
     #[cfg(feature="slint-about")] let returned=false;
     if !returned {
      let after=before.advance(*key);
      next.session=Some(after);
      if after!=before{next.launcher_focus=Some(0);}
     }
    }
   },
   [b'K',key]=>match key{
    b'a'=>next.set_launcher(!next.frame.launcher),
    b's' if next.launcher_mode()==1=>next.start_app_search(),
    b'g' if next.launcher_mode()==1=>next.open_settings(),
    // Status uses the existing authenticated modal keys, not a new protocol.
    b'\t'|0x0e|0x10 if next.status_tray.is_open()=>next.status_tray.advance(*key==0x10),
    b'\n' if next.status_tray.is_open()=>{
     if let Some(action)=next.status_tray.focused(){next.status_action(action);}
    },
    // Set-1 extended Down/Up arrive as the existing 0x0e/0x10 controls.
    b'\t'|0x0e|0x10 if next.dock_quick.is_some()=>{
     let back=*key==0x10;
     if next.dock_pins.open{next.dock_pins.focus=next.dock_pins.next(back);}
     else{
      let mut menu=next.dock_quick?;
      if menu.focus==dock_quick::PIN_ENTRY{
       menu.focus=0;
       if back{menu.focus=menu.next(true,|a|next.quick_enabled(a));}
      }else{
       let following=menu.next(back,|a|next.quick_enabled(a));
       menu.focus=if (back&&following>menu.focus)||(!back&&following<menu.focus){dock_quick::PIN_ENTRY}else{following};
      }
      next.dock_quick=Some(menu);
     }
    },
    b'\n' if next.dock_quick.is_some()=>{
     let choice=if next.dock_pins.open{next.dock_pins.focus}else{next.dock_quick?.focus};
     next.quick_dock_cell(choice);
    },
    b'\t'|0x0e|0x10 if next.frame.launcher=>{
     next.note_help_input(help::keyboard_bit(*key));
     next.advance_launcher_focus(*key==0x10);
    },
    b'\n' if next.frame.launcher=>{
     if let Some(choice)=next.launcher_focus{
      if next.help_activation_target(choice){next.note_help_input(help::ENTER);}
      next.activate_launcher_choice(choice);
     }else{next.activate_only_search_match();}
    },
    b't' if next.frame.launcher=>{
     let theme=if next.theme==CrystalLight{CrystalDark}else{CrystalLight};
     next.apply_direct_theme(theme);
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
    if (x,y)!=(next.frame.pointer_x,next.frame.pointer_y)&&
       launcher_hit(SETTINGS_PANEL,x,y,next.frame.height){
     next.note_help_input(help::MOVE);
    }
    let down=buttons&1!=0;next.frame.pointer_x=x;next.frame.pointer_y=y;
    if next.recovery_release{next.drag=None;if !down{next.recovery_release=false;}}
    if let Some(switcher)=next.switcher.as_mut(){
     next.drag=None;
     let decision=switcher.pointer((next.frame.width,next.frame.height),(x,y),
                                  next.down,down,next.recovery_release);
     next.switch_decision(decision);
    }else if down&&!next.down&&!next.recovery_release{
     next.drag=None;
     if StatusTray::bar_hit(next.frame.width,x,y)&&(!next.frame.launcher||next.status_tray.is_open()){
      let open=!next.status_tray.is_open();
      next.set_launcher(open);
      if open{next.status_tray.open();}
     }else if launcher_hit(DOCK_MORE,x,y,next.frame.height){
      next.open_quick_dock();
     }else if launcher_hit(ORGANIZER_DOCK,x,y,next.frame.height){
      if next.organizer.page.is_some(){next.set_launcher(false);}else{next.open_organizer(false);}
     }else if next.dock_quick.is_some(){
      next.quick_dock_press(x,y);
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
      None if next.status_tray.is_open()=>{
       if StatusTray::panel_hit(next.frame.width,x,y){
        if let Some(action)=next.status_tray.click(next.frame.width,x,y){next.status_action(action);}
       }else{next.set_launcher(false);}
      },
      None if next.launcher_mode()==1 && launcher_hit(SESSION_ENTRY,x,y,next.frame.height)=>next.open_session(),
      None if next.launcher_mode()==1 && launcher_hit(next.settings_entry(),x,y,next.frame.height)=>next.open_settings(),
      #[cfg(feature="slint-about")]
      None if next.launcher_mode()==2 && next.command_palette().is_none() &&
           launcher_hit(COMMAND_ENTRY,x,y,next.frame.height)=>next.open_command_palette(false),
      None if next.launcher_mode()==1 && launcher_hit(SEARCH_ENTRY,x,y,next.frame.height)=>{
       next.start_app_search();
      },
      None if next.frame.launcher && (launcher_hit(next.launcher_panel(),x,y,next.frame.height)||
          (next.command_refinements_visible()&&launcher_hit(COMMAND_REFINE_PANEL,x,y,next.frame.height)))=>{
       next.launcher_focus=None;
       #[cfg(not(feature="slint-about"))]
       let query_hit=next.app_search.as_mut().is_some_and(|s|s.place_query_cursor(x,y,next.frame.height,next.access_tools.large_labels()));
       #[cfg(feature="slint-about")]
       let query_hit=false;
       if !query_hit {
       if let Some(slot)=next.launcher_choices().iter()
         .position(|&(rect,action,_,_)|{
          #[cfg(not(feature="slint-about"))]
          let rect=next.app_result_rect(rect,action);
          #[cfg(feature="slint-about")]
          let rect=expand_choice_rect(rect);
          next.launcher_choice_visible(action)&&launcher_hit(rect,x,y,next.frame.height)
         }){
        if next.help_activation_target(slot){next.note_help_input(help::CLICK);}
        next.activate_launcher_choice(slot);
       }
       }
       // Empty launcher space never passes a press to an underlying window.
      },
      // Dismiss on the backdrop without focusing or capturing a window.
      // The existing left-button latch consumes the hold until release.
      None if next.frame.launcher=>next.set_launcher(false),
      None=>{
       let front=next.frame.front as usize-1;
       if let Some(index)=next.window_at(x,y){
        let w=next.frame.windows[index];
         if Self::minimize_action_right(index,w).is_some_and(|right|title_action_hit(w,right,x,y)){
          next.minimize_window(index);
         }else if next.tile_action_available(w)&&title_action_hit(w,tile_action_right(index),x,y){
          next.toggle_tile_layout();
         }else{
          #[cfg(not(feature="slint-about"))]
          if index==front{
           if let Some(origin)=next.client_origin(index){
            next.client_action=if index==0{desktop_launch::files_pointer_result(origin,(x,y))}
             else{desktop_launch::notes_menu_pointer_result(origin,(x,y))};
           }
          }
          next.frame.front=index as u8+1;
          if next.title_drag_allowed(index)&&y<w.y+35{
           next.drag=Some((index,x as i32-w.x as i32,y as i32-w.y as i32));
          }
         }
       }
      }
     }
    }
    }
    if down{
     if let Some((index,dx,dy))=next.drag{
      let w=next.frame.windows[index];
      let raw=(x as i32-dx,y as i32-dy);
      let position=(raw.0.clamp(0,(next.frame.width-w.width) as i32) as u16,
                    raw.1.clamp(48,(next.frame.height-42-w.height) as i32) as u16);
      // Constrain the disallowed axis to the actual capture origin.
      // It remains fixed even when the allowed axis attracts to an edge.
      #[cfg(not(feature="slint-about"))]
      let origin=self.drag_origin.filter(|(slot,_,_)|*slot==index).map_or((w.x,w.y),|(_,ox,oy)|(ox,oy));
      #[cfg(not(feature="slint-about"))]
      let position=next.organizer.drag_axis.restrict(position,origin);
      // Only actual movement on an allowed axis after capture attracts
      // an edge; neither a stationary press nor perpendicular movement
      // can move a window merely because it is close to a snap edge.
      #[cfg(not(feature="slint-about"))]
      let position=if next.organizer.drag_snap&&self.drag.is_some(){
       if !next.organizer.drag_axis.moved((self.frame.pointer_x,self.frame.pointer_y),(x,y)){(w.x,w.y)}
       else{
        let snapped=drag_snap::position(raw,(next.frame.width,next.frame.height),w,next.frame.windows[1-index],next.organizer.drag_strength,next.organizer.drag_scope);
        let snapped=next.organizer.drag_axis.restrict(snapped,origin);
        next.drag_snap_axes=u8::from(snapped.0!=position.0)|(u8::from(snapped.1!=position.1)<<1);
        snapped
       }
      }else{next.drag_snap_axes=0;position};
      let w=&mut next.frame.windows[index];(w.x,w.y)=position;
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
  // A launcher route may not create a persistent mode or survive another control.
  #[cfg(not(feature="slint-about"))]
  if next.open_notes&&!desktop_launch::notes_activation(self.launcher_mode(),request){return None;}
  #[cfg(not(feature="slint-about"))]
  next.observe_accepted_geometry();
  #[cfg(not(feature="slint-about"))]
  {
   // Compare only successfully accepted states. Pointer movement, focus
   // inspection, previews, query text and no-op controls create no entry.
   if next.frame.front!=self.frame.front{
    next.status_tray.record_transition(b"FOCUS",if self.frame.front==1{b"FILES"}else{b"TERMINAL"},if next.frame.front==1{b"FILES"}else{b"TERMINAL"});
   }
   for (i,name) in [b"FILES".as_slice(),b"TERMINAL"].into_iter().enumerate(){
    if self.frame.windows[i].minimized!=next.frame.windows[i].minimized{
     next.status_tray.record_transition(name,if self.frame.windows[i].minimized{b"HIDDEN"}else{b"VISIBLE"},if next.frame.windows[i].minimized{b"HIDDEN"}else{b"VISIBLE"});
    }
   }
   // Retain one placement event per completed drag, not one per raw
   // pointer packet. A return to the original position is a no-op.
   // Explicit non-drag placement/undo uses the same accepted geometry.
   if next.drag.is_some()&&self.drag.is_none(){
    if let Some((index,_,_))=next.drag{
     let w=self.frame.windows[index];next.drag_origin=Some((index,w.x,w.y));
    }
   }
   // Admit one organizer undo only for a completed physical title drag.
   // A no-op return, quarantine or interrupted keyboard transition must not
   // replace the latest confirmed placement history.
   if matches!(request,[b'M',_,_,_,_,buttons] if buttons&1==0)&&self.drag.is_some()
      &&next.drag.is_none()&&next.floating.is_none()&&!self.recovery_release{
    if let Some((index,x,y))=self.drag_origin{
     next.organizer.record_completed_drag(&next.frame,index,(x,y));
    }
   }
   if self.floating.is_some()!=next.floating.is_some(){
    next.status_tray.record_transition(b"LAYOUT",if self.floating.is_some(){b"TILED"}else{b"FLOATING"},if next.floating.is_some(){b"TILED"}else{b"FLOATING"});
   }else if next.drag.is_none(){
    for (index,name) in [b"FILES".as_slice(),b"TERMINAL"].into_iter().enumerate(){
     let previous=self.frame.windows[index];let current=next.frame.windows[index];
     let origin=match next.drag_origin{
      Some((i,x,y)) if i==index=>(x,y),_=>(previous.x,previous.y),
     };
     if origin!=(current.x,current.y){next.status_tray.record_move(name,origin,(current.x,current.y));}
    }
   }
   if next.drag.is_none(){next.drag_origin=None;next.drag_snap_axes=0;}
   if self.theme!=next.theme{next.status_tray.record_transition(b"THEME",appearance_studio::theme_name(self.theme),appearance_studio::theme_name(next.theme));}
   if self.style!=next.style{next.status_tray.record_style(self.style,next.style);}
   if self.access!=next.access||self.access_tools.checkpoint_masks()!=next.access_tools.checkpoint_masks(){
    let before=self.access_tools.checkpoint_masks();let after=next.access_tools.checkpoint_masks();
    next.status_tray.record_aids((self.access,before.0,before.1),(next.access,after.0,after.1));
   }
   if self.hindi_label_preview!=next.hindi_label_preview{
    next.status_tray.record_transition(b"HINDI LABELS",if self.hindi_label_preview{b"ON"}else{b"OFF"},if next.hindi_label_preview{b"ON"}else{b"OFF"});
   }
   if self.hindi_title_preview!=next.hindi_title_preview{
    next.status_tray.record_transition(b"HINDI TITLES",if self.hindi_title_preview{b"ON"}else{b"OFF"},if next.hindi_title_preview{b"ON"}else{b"OFF"});
   }
  }
  let front=next.front();*self=next;Some(front)
 }
}

#[path="../../../../../rust/kernel_core/src/font5x7.rs"]
mod font;

/// One clipped scanline of the existing IndianOS desktop, assembled in ring3.
/// The callback blends a pinned client row immediately after that window's
/// opaque chrome, so a transparent foreground never reveals a rear window.
impl Manager{
 pub fn render_row(&self,y:u16,pixels:&mut[u32],masks:[u32;3],
   client:impl FnMut(usize,(u16,u16),&mut[u32])->Option<()>)->Option<()>{
  self.render_row_policy::<true>(y,pixels,masks,client)
 }
 // Both the old unculled policy (host reference) and the optimized native
 // renderer share every paint command. No cache, pixel rewrite or separate
 // layout path is introduced. The opt-in Slint pilot keeps its old path.
 fn render_row_policy<const CULL:bool>(&self,y:u16,pixels:&mut[u32],masks:[u32;3],
   mut client:impl FnMut(usize,(u16,u16),&mut[u32])->Option<()>)->Option<()>{
  let cull=CULL&&!cfg!(feature="slint-about");
  let (width,height)=self.dimensions();
  if width>1600||height>1600||y>=height||pixels.len()!=usize::from(width)||
     masks.iter().any(|m|*m==0||(*m>>m.trailing_zeros())!=255)||
     masks[0]&masks[1]!=0||masks[0]&masks[2]!=0||masks[1]&masks[2]!=0{return None;}
  let color=|r:u32,g:u32,b:u32|(masks[0]/255)*r|(masks[1]/255)*g|(masks[2]/255)*b;
  // Interpolate once per scanline, with no blur or framebuffer reads.
  // Only shell chrome changes; existing app surfaces keep their contrast.
  let shown_theme=self.studio.map_or(self.theme,|studio|studio.shown_theme(self.theme));
  let style=self.studio.map_or(self.style,|studio|studio.shown_style(self.style));
  let span=u32::from(height.saturating_sub(1).max(1));
  let weight=style.wallpaper_position(u32::from(y),span);
  let blend=|a:u32,b:u32|(a*(span-weight)+b*weight)/span;
  let mut palette=shown_theme.palette();
  style.palette(&mut palette);
  if self.access&HIGH_CONTRAST!=0{
   palette.shell=(10,12,18);palette.dock=(18,22,29);
   palette.title=(22,28,36);palette.unfocused=(34,41,50);palette.ink=(255,255,255);
   palette.line=(180,195,218);palette.button=(26,50,96);palette.action_ink=(255,255,255);palette.highlight=(246,223,85);
  }
  let ShellPalette{top,bottom,shell,dock,title,unfocused,line,shadow,ink,button,action_ink,highlight}=palette;
  let rgb=|(r,g,b)|color(r,g,b);
  let [shell,dock,title,unfocused,line,shadow,ink,button,highlight]=
   [shell,dock,title,unfocused,line,shadow,ink,button,highlight].map(rgb);
  use self::desktop_accessibility_extra as aids;
  let aid=|flag|self.access_tools.reading_on(flag);
  let reduce=|value|if aid(aids::BACKDROP){value*2/3}else{value};
  let (red,green,blue)=if self.access&FLAT_WALLPAPER!=0{top}
   else{(blend(top.0,bottom.0),blend(top.1,bottom.1),blend(top.2,bottom.2))};
  let bg=color(reduce(red),reduce(green),reduce(blue));
  let light=color(247,250,255);let dark=color(31,50,73);let panel=color(228,236,251);
  let action_ink=rgb(action_ink);
  let white=color(255,255,255);let accent=if self.access&HIGH_CONTRAST!=0{color(247,159,60)}else{rgb(style.accent())};
  pixels.fill(bg);
  self.display_tools.grid(pixels,y,height,line,masks);
  self.display_tools.work_area(pixels,y,height,ink,masks,self.access&HIGH_CONTRAST!=0);
  let h=i32::from(height);
  // Status snapshot construction and readout formatting are needed only
  // in the top bar or visible status panel, not every framebuffer row.
  let current_status=(!cull||y<48||(self.status_tray.is_open()&&StatusTray::row_visible(y))).then(||self.status_snapshot());
  {
   let mut r=SceneRow{y:i32::from(y),pixels};
   if !cull||y<48{
   let top_fill=if aid(aids::TOP_BAR){color(10,12,18)}else{shell};
   let top_ink=if aid(aids::TOP_BAR){white}else{ink};
   r.fill(0,0,i32::from(width),48,top_fill);r.fill(0,47,i32::from(width),1,line);
   r.text(20,18,b"INDIANOS DESKTOP",top_ink);
   let (resolution,length)=resolution_label(width,height);
   r.text((i32::from(width)-12*length as i32)/2,18,&resolution[..length],top_ink);
   let status=self.status_tray.readout(current_status.unwrap());
   let bar_x=i32::from(width)-desktop_status_tray::BAR_READOUT_WIDTH;
   if self.status_tray.is_open(){r.fill(bar_x-4,9,199,32,if aid(aids::TOP_BAR){color(25,36,50)}else{title});}
   r.text(bar_x,18,status.bytes(),top_ink);
   // Keep the new cue inside the status side of the centered resolution label.
   #[cfg(not(feature="slint-about"))]
   if bar_x-16 >= (i32::from(width)+12*length as i32)/2+4{
    icons::draw(&mut r,bar_x-16,19,Icon::Status,top_ink);
   }
   }
   if !cull||i32::from(y)>=h-42{
   r.fill(0,h-42,i32::from(width),42,dock);r.fill(0,h-42,i32::from(width),1,line);
   if aid(aids::DOCK_DIVIDER){
    r.fill(0,h-42,i32::from(width),2,color(16,19,28));
    r.fill(0,h-40,i32::from(width),2,white);
   }
   #[cfg(not(feature="slint-about"))]
   let soft_dock=self.access&HIGH_CONTRAST==0&&!aid(aids::DOCK_KEYS)&&!self.access_tools.dock_focus();
   #[cfg(feature="slint-about")]
   let soft_dock=false;
   let (apps_x,apps_width)=DOCK_LAUNCHER;
   r.dock_tile(apps_x,h-DOCK_TOP,apps_width,DOCK_HEIGHT,button,soft_dock);
   if self.frame.launcher{r.dock_indicator(apps_x,h-11,apps_width,highlight,soft_dock);}
   r.text(apps_x+10,h-29,if self.frame.launcher{b"CLOSE"}else{b"A APPS"},action_ink);
   let (sx,sy,sw,sh)=SETTINGS_DOCK;
   r.dock_tile(sx,h-sy,sw,sh,if self.settings.is_some(){button}else{shell},soft_dock);
   r.text(sx+7,h-29,b"SETTINGS",if self.settings.is_some(){action_ink}else{ink});
   let (ox,oy,ow,oh)=ORGANIZER_DOCK;
   let organized=self.organizer.page.is_some();
   r.dock_tile(ox,h-oy,ow,oh,if organized{button}else{shell},soft_dock);
   r.text(ox+2,h-29,b"WINS",if organized{action_ink}else{ink});
   if organized{r.dock_indicator(ox,h-11,ow,highlight,soft_dock);}
   // Use the same app tile bounds for drawing and physical hit testing.
   let (more_x,more_y,more_w,more_h)=DOCK_MORE;
   r.dock_tile(more_x,h-more_y,more_w,more_h,if self.dock_quick.is_some(){button}else{shell},soft_dock);
   r.text(more_x+1,h-29,b"MORE",if self.dock_quick.is_some(){action_ink}else{ink});
   for (slot,(x,w,label)) in DOCK_APPS.into_iter().enumerate(){
    let minimized=self.frame.windows[slot].minimized;
    let focused=!minimized&&usize::from(self.frame.front)==slot+1;
    r.dock_tile(x,h-DOCK_TOP,w,DOCK_HEIGHT,if focused{button}else{shell},soft_dock);
    if focused{r.dock_indicator(x,h-11,w,highlight,soft_dock);}
    if focused&&self.access_tools.dock_focus(){
     r.fill(x,h-DOCK_TOP,5,DOCK_HEIGHT,color(16,19,28));
     r.fill(x+1,h-DOCK_TOP,2,DOCK_HEIGHT,color(105,216,255));
    }
    let label=if minimized{b"2 RESTORE"}else{label};
    let cue_ink=if focused{white}else{ink};
    r.text(x+9,h-29,label,cue_ink);
    #[cfg(not(feature="slint-about"))]
    if let Some(ix)=icons::trailing(x+9,label.len(),x+w-6){
     icons::draw(&mut r,ix,h-28,if minimized{Icon::Restore}else{icons::app(slot)},cue_ink);
    }
   }
   for (x,w) in [(apps_x,apps_width),(sx,sw),(ox,ow),(more_x,more_w), (DOCK_APPS[0].0,DOCK_APPS[0].1),(DOCK_APPS[1].0,DOCK_APPS[1].1)]{
    if aid(aids::DOCK_KEYS){
     r.fill(x,h-DOCK_TOP,w,1,white);r.fill(x,h-DOCK_TOP+DOCK_HEIGHT-1,w,1,color(16,19,28));
    }
    #[cfg(not(feature="slint-about"))]
    if !self.down&&!self.recovery_release&&self.switcher.is_none()&&self.dock_quick.is_none()
        &&launcher_hit((x,DOCK_TOP,w,DOCK_HEIGHT),self.frame.pointer_x,self.frame.pointer_y,height){
     // Keep hover in the spare interior gutter, separate from active
     // underline, icon, focus and accessible outline.
     let cue=if self.access_tools.cool(){color(105,216,255)}else{accent};
     r.fill(x+8,h-14,w-16,2,cue);
    }
   }
   }
  }
  let front=usize::from(self.frame.front-1);
  #[cfg(not(feature="slint-about"))]
  let hover_window=if self.frame.launcher||self.down||self.recovery_release||self.switcher.is_some()
     ||self.dock_quick.is_some()||self.status_tray.is_open(){None}
    else{self.window_at(self.frame.pointer_x,self.frame.pointer_y)};
  for slot in [1-front,front]{
   let w=self.frame.windows[slot];if w.minimized{continue;}
   let (x,wy,ww,wh)=(i32::from(w.x),i32::from(w.y),i32::from(w.width),i32::from(w.height));
   // Even if a short experimental window exists, its last fallback
   // Terminal glyph can extend to row 163. Keep that complete envelope.
   // The client callback below remains unconditional for every visible
   // window and scanline, preserving the existing stacking/read contract.
   if !cull||(wy..wy+wh.max(164)).contains(&i32::from(y)){
    let mut r=SceneRow{y:i32::from(y),pixels};
    r.fill(x,wy,ww,wh,light);
    // All title fills, focus bars, action hit glyphs and labels are
    // confined to the first 35 scanlines. Avoid layout calculation and
    // title glyph dispatch on body rows; preserve exact paint order even
    // for a short window whose bottom shadow intersects its title.
    if !cull||(wy..wy+35).contains(&i32::from(y)){
    let top_fill=if aid(aids::TITLE_CONTRAST){
     if slot==front{color(21,37,62)}else{color(52,53,58)}
    }else if slot==front{title}else{unfocused};
    let window_ink=if aid(aids::TITLE_CONTRAST){white}else{ink};
    r.fill(x,wy,ww,35,top_fill);
    r.fill(x,wy,ww,2,highlight);r.fill(x,wy+34,ww,1,line);
    // Keep depth cues inside the window bounds; client occlusion is unchanged.
    r.fill(x,wy+wh-2,ww,2,shadow);
    if slot==front&&self.access_tools.window_focus(){
     r.fill(x,wy,ww,4,color(16,19,28));
     r.fill(x+2,wy+1,ww-4,2,color(105,216,255));
     r.fill(x,wy+5,4,30,color(16,19,28));
     r.fill(x+1,wy+6,2,27,color(105,216,255));
    }
    #[cfg(not(feature="slint-about"))]
    if self.drag.is_some_and(|(index,_,_)|index==slot)&&self.drag_snap_axes!=0{
     // A temporary two-tone title-frame cue tracks only axes actually
     // attracted to a legal edge. It neither paints client content nor
     // creates another input target, and disappears with the drag.
     // Keep the temporary cue distinguishable when the permanent
     // accessibility window-focus outline already uses cyan.
     let cue=if self.access_tools.window_focus(){color(255,207,102)}else{color(105,216,255)};
     let edge=color(16,19,28);
     if self.drag_snap_axes&1!=0{r.fill(x,wy+5,4,27,edge);r.fill(x+1,wy+6,2,25,cue);}
     if self.drag_snap_axes&2!=0{r.fill(x+5,wy,ww-10,4,edge);r.fill(x+6,wy+1,ww-12,2,cue);}
    }
    let control_edge=aid(aids::CONTROL_BORDERS);
    let action_fill=if control_edge{color(12,16,22)}else if slot==front{button}else{line};
    let action_ink=if control_edge||slot==front{white}else{ink};
    if let Some(right)=Self::minimize_action_right(slot,w){
     let (left,top)=title_action(w,right);
     r.fill(left,top,TITLE_ACTION_SIZE,TITLE_ACTION_SIZE,action_fill);
     if control_edge{
      r.fill(left,top,TITLE_ACTION_SIZE,1,white);
      r.fill(left,top+TITLE_ACTION_SIZE-1,TITLE_ACTION_SIZE,1,white);
      r.fill(left,top,1,TITLE_ACTION_SIZE,white);
      r.fill(left+TITLE_ACTION_SIZE-1,top,1,TITLE_ACTION_SIZE,white);
     }
     #[cfg(not(feature="slint-about"))]
     if hover_window==Some(slot)&&title_action_hit(w,right,self.frame.pointer_x,self.frame.pointer_y){
      let cue=if self.access_tools.cool(){color(105,216,255)}else{accent};
      r.fill(left+2,top+2,2,TITLE_ACTION_SIZE-4,cue);
     }
     r.fill(left+5,top+8,8,2,action_ink);
    }
    if self.tile_action_available(w){
     let (left,top)=title_action(w,tile_action_right(slot));
     r.fill(left,top,TITLE_ACTION_SIZE,TITLE_ACTION_SIZE,action_fill);
     if control_edge{
      r.fill(left,top,TITLE_ACTION_SIZE,1,white);
      r.fill(left,top+TITLE_ACTION_SIZE-1,TITLE_ACTION_SIZE,1,white);
      r.fill(left,top,1,TITLE_ACTION_SIZE,white);
      r.fill(left+TITLE_ACTION_SIZE-1,top,1,TITLE_ACTION_SIZE,white);
     }
     #[cfg(not(feature="slint-about"))]
     if hover_window==Some(slot)&&title_action_hit(w,tile_action_right(slot),self.frame.pointer_x,self.frame.pointer_y){
      let cue=if self.access_tools.cool(){color(105,216,255)}else{accent};
      r.fill(left+2,top+2,2,TITLE_ACTION_SIZE-4,cue);
     }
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
    let window_title:&[u8]=if slot==0{b"FILES"}else{b"TERMINAL"};
    // Left gutter; the window title and client surface keep their original origin.
    #[cfg(not(feature="slint-about"))]
    if !(slot==front&&self.access_tools.window_focus()){
     icons::draw(&mut r,x+5,wy+12,icons::app(slot),window_ink);
    }
    r.text(x+18,wy+11,window_title,window_ink);
    if aid(aids::TITLE_WEIGHT){r.text(x+19,wy+11,window_title,window_ink);}
    #[cfg(not(feature="slint-about"))]
    let show_drag_pin=self.organizer.drag_lock[slot]&&w.width>=200;
    #[cfg(not(feature="slint-about"))]
    if show_drag_pin{
     // Decorative pin, not another hitbox or security boundary. Reserve
     // a separate lane before the existing minimize/tile controls.
     icons::draw(&mut r,x+ww-76,wy+12,Icon::Pin,window_ink);
    }
    #[cfg(not(feature="slint-about"))]
    if self.hindi_title_preview{
     let large=self.access_tools.large_labels();
     let label=if slot==0{help::HindiLabel::Files}else{help::HindiLabel::Terminal};
     let start=x+18+12*window_title.len() as i32+12;
     // Reserve the existing tile/minimize action lane even when that
     // action is unavailable. Narrow frames retain their English title.
     let controls=tile_action_right(slot).max(Self::minimize_action_right(slot,w).unwrap_or(0)).max(if show_drag_pin{80}else{0});
     let end=x+ww-controls-6;
     if start+help::hindi_width(label,large)<=end{
      help::draw_hindi_label(&mut r,start,wy+2,32,label,large,window_ink);
     }
    }
    }else{
     r.fill(x,wy+wh-2,ww,2,shadow);
    }
    if aid(aids::FRAME_DIVIDER){
     r.fill(x,wy+35,2,wh-35,color(16,19,28));
     r.fill(x+ww-2,wy+35,2,wh-35,color(16,19,28));
     r.fill(x,wy+wh-2,ww,2,color(16,19,28));
    }
    if slot==0{
     r.fill(x+10,wy+48,ww-20,32,if aid(aids::FILES_PATH){color(12,22,35)}else{panel});
     r.text(x+18,wy+57,b"HOME / FILES",if aid(aids::FILES_PATH){white}else{dark});
     // PID2 supplies the real directory, note and lock state below the header.
     // Keep the canvas clear so placeholder labels cannot overlap its glyphs.
    }else{
     r.fill(x+9,wy+44,ww-18,wh-54,dark);
     for (dy,text,c) in [(64,b"INDIANOS TERMINAL".as_slice(),accent),(92,b"$ HELP",white),
       (120,b"READY FOR COMMANDS",white),(150,b"$ _",accent)]{r.text(x+25,wy+dy,text,c);}
    }
   }
   client(slot,(0,y),pixels)?;
   if slot!=front&&self.access&HIGH_CONTRAST==0{self.display_tools.dim(pixels,y,w.x,w.y,w.width,w.height,masks);}
  }
  let mut r=SceneRow{y:i32::from(y),pixels};
  #[cfg(not(feature="slint-about"))]
  {
   let py=i32::from(self.frame.pointer_y);
   let tip=if (h-73..h-47).contains(&r.y){self.dock_tooltip().map(|(x,label)|(x,h-73,label))}
    else{None}.or_else(||if (49..75).contains(&r.y){self.status_tooltip()}else{None})
    .or_else(||if (py+8..py+60).contains(&r.y){self.title_tooltip()}else{None});
   if let Some((left,top,label))=tip{
    if (top..top+26).contains(&r.y){
     r.fill(left,top,240,26,line);r.fill(left+1,top+1,238,24,shell);
     if self.access_tools.large_labels(){dock_quick::fitted_label(&mut r,left+10,top+3,220,label,true,ink);}
     else{r.text(left+10,top+6,label,ink);}
    }
   }
  }
  if let Some(switcher)=self.switcher{
   if !cull||switcher.row_visible(width,height,y){
    #[cfg(not(feature="slint-about"))]
    let accent=if self.access_tools.cool(){color(105,216,255)}else{accent};
    switcher.render(&mut r,width,height,self.frame.front,self.frame.windows,
                    [shell,title,line,dock,ink,button,white,accent,color(16,19,28)]);
   }
  }else if self.status_tray.is_open(){
   if let Some(status)=current_status{
    self.status_tray.render::<CULL>(&mut r,status,[shell,line,title,ink,button,white,accent,color(16,19,28)],
     #[cfg(not(feature="slint-about"))] color(105,216,255));
   }
  }else if self.frame.launcher&&self.dock_quick.is_none(){
   let (left,bottom,width,rows)=self.launcher_panel();
   // Full panel, including the command refinement extension. Preserve
   // a 32-pixel margin above the visible panel for all native labels and
   // focus treatments; conservatively leave all rows below its top.
   let cover=if self.command_refinements_visible(){bottom.max(COMMAND_REFINE_PANEL.1)}else{bottom};
   if !cull||i32::from(y)>=h-cover-32{
   #[cfg(not(feature="slint-about"))]
   let softened=self.access&HIGH_CONTRAST==0&&!self.command_refinements_visible();
   #[cfg(feature="slint-about")]
   let softened=false;
   if softened{
    // Only the non-interactive panel outline changes; the modal keeps its
    // original rectangular hit/occlusion fence (no corner click-through).
    #[cfg(not(feature="slint-about"))] {
     r.rounded(left,h-bottom,width,rows,&[4,2,1,1,0,0],line);
     r.rounded(left+1,h-bottom+1,width-2,rows-2,&[3,1,1,0,0],shell);
     r.rounded(left+6,h-bottom+10,width-12,30,&[2,1,0,0],title);
    }
   }else{
    r.fill(left,h-bottom,width,rows,line);
    r.fill(left+1,h-bottom+1,width-2,rows-2,shell);
    r.fill(left+6,h-bottom+10,width-12,30,title);
   }
   if self.command_refinements_visible(){
    let (x,y,w,rows)=COMMAND_REFINE_PANEL;
    r.fill(x,h-y,w,rows,line);
    r.fill(x+1,h-y+1,w-2,rows-1,shell);
   }
   let mode=self.launcher_mode();
   let heading:&[u8]=match mode{
    #[cfg(not(feature="slint-about"))]
    1 if self.tour_apps_return=>b"",
    #[cfg(not(feature="slint-about"))]
    1 if self.hindi_label_preview=>b"APPS",
    #[cfg(not(feature="slint-about"))]
    2 if self.favorite_order()=>b"FAVORITE ORDER",
    #[cfg(not(feature="slint-about"))]
    2 if self.command_pin_review()=>b"PIN ROUTE?",
    #[cfg(not(feature="slint-about"))]
    2 if self.recent_remove()=>b"REMOVE RECENT?",
    #[cfg(not(feature="slint-about"))]
    2 if self.command_preview().is_some()=>b"COMMAND REVIEW",
    #[cfg(not(feature="slint-about"))]
    2 if self.query_clear()=>b"CLEAR QUERIES?",
    #[cfg(not(feature="slint-about"))]
    2 if self.query_open()=>b"RECENT QUERIES",
    #[cfg(not(feature="slint-about"))]
    2 if self.recent_clear()=>b"CLEAR RECENT?",
    #[cfg(not(feature="slint-about"))]
    2 if self.recent_restore_review()=>b"REMOVED ROUTE",
    #[cfg(not(feature="slint-about"))]
    2 if self.recent_open()=>b"RECENT COMMANDS",
    #[cfg(not(feature="slint-about"))]
    2 if self.favorite_clear()=>b"CLEAR FAVORITES?",
    #[cfg(not(feature="slint-about"))]
    2 if self.favorite_open()=>b"FAVORITE COMMANDS",
    #[cfg(not(feature="slint-about"))]
    2 if self.command_palette().is_some_and(ActionPalette::review_mode)=>b"REVIEW RESULTS",
    2 if self.command_palette().is_some()=>b"COMMAND PALETTE",
    2=>b"APP SEARCH",3=>b"APPEARANCE",
    4=>if let Some(page)=self.organizer.page{match page{
     OrganizerPage::Home=>b"WINDOW ORGANIZER",
     OrganizerPage::Placement=>b"PLACE WINDOW",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::PlacementPreview=>b"PLACEMENT PREVIEW",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::PlacementMap=>b"PLACEMENT MAP",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::PairFit=>b"PAIR FIT",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::FocusMode=>b"FOCUS LAYOUT",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::Visibility=>b"WINDOW VISIBILITY",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::DragSettings=>b"DRAG SETTINGS",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::PairMap=>b"PAIR MAP",
     OrganizerPage::Memory=>b"LAYOUT MEMORY",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::Review=>b"LAYOUT REVIEW",
     #[cfg(not(feature="slint-about"))]
     OrganizerPage::SavedMap=>b"SAVED LAYOUT MAP",
     OrganizerPage::Precision=>b"PRECISION MOVE",
     OrganizerPage::Alignment=>b"PEER ALIGNMENT",
    }}else if self.appearance_entry_theme.is_some(){b"APPEARANCE"}else{match self.settings{
     Some(SettingsPage::Accessibility)=>self.access_tools.title(),Some(SettingsPage::Display)=>b"DISPLAY AND WINDOWS",
     Some(SettingsPage::Shortcuts)=>b"SHORTCUTS",
     Some(SettingsPage::LayoutGuide)=>b"DESKTOP LAYOUT GUIDE",
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::LayoutDetails)=>b"WINDOW DETAILS",
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::LayoutGaps)=>b"WINDOW EDGE GAPS",
     Some(SettingsPage::ScreenCheck(_))=>b"SCREEN CHECK",
     Some(SettingsPage::DisplayTools(page))=>page.title(),
     Some(SettingsPage::About)=>b"ABOUT INDIANOS",
     Some(SettingsPage::AboutScope)=>b"RELEASE SCOPE",
     Some(SettingsPage::AboutSupport)=>b"DESKTOP HELP",
     Some(SettingsPage::Guide(page))=>help::heading(page),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Calculator)=>b"CALCULATOR",
     #[cfg(not(feature="slint-about"))] Some(SettingsPage::DecimalCalculator)=>b"DECIMAL CALC",
     #[cfg(not(feature="slint-about"))] Some(SettingsPage::DecimalHistory(page))=>desktop_decimal_calculator::history_heading(page),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::CalculatorHistory(page))=>desktop_calculator::history_heading(page),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Converter)=>b"CONVERTER",
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Capacity)=>b"DATA SIZE",
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Utilities)=>b"DESKTOP TOOLS",_=>b"SETTINGS",
    }},
    _=>b"APPLICATIONS",
   };
   let heading:&[u8]=match self.studio.map(|s|s.page){
    Some(StudioPage::Compare)=>b"THEME STUDIO",Some(StudioPage::Style)=>b"STYLE STUDIO",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::AccentGallery)=>b"ACCENT COLORS",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::AccentDetail)=>b"ACCENT DETAIL",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::StyleHistory)=>b"STYLE HISTORY",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::StyleCompare)=>b"STYLE COMPARE",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::AppliedHistory)=>if self.studio.is_some_and(|s|s.applied_preview_active()){b"LIVE PREVIEW"}else{b"APPLIED UNDO"},
    Some(StudioPage::Recipes)=>b"THEME RECIPES",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::Contrast)=>b"CONTRAST",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::ContrastDetail(_)|StudioPage::ContrastSummaryDetail(_,_))=>b"ROLE DETAIL",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::ContrastSummary)=>b"RATIO SUMMARY",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::ContrastDelta)=>b"RATIO CHANGES",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::RecipeRecovery)=>b"RECIPE UNDO",
    #[cfg(not(feature="slint-about"))] Some(StudioPage::RecipeCompare)=>b"SLOT COMPARE",#[cfg(not(feature="slint-about"))] Some(StudioPage::RecipeTokens)=>b"RECIPE TOKENS",Some(StudioPage::Gallery)=>b"THEME GALLERY",None=>heading,
   };
   let heading:&[u8]=match self.session{
    Some(SessionPage::Guide)=>b"SESSION POWER GUIDE",
    Some(SessionPage::Topic(topic))=>topic.heading(),
    Some(_)=>b"SESSION CONTROLS",None=>heading,
   };
   #[cfg(not(feature="slint-about"))]
   let large_session=self.session.is_some()&&self.access_tools.large_labels();
   #[cfg(not(feature="slint-about"))]
   let large_focus=matches!(self.organizer.page,Some(OrganizerPage::FocusMode|OrganizerPage::Visibility|OrganizerPage::DragSettings))&&self.access_tools.large_labels();
   #[cfg(feature="slint-about")]
   let large_focus=false;
   #[cfg(feature="slint-about")]
   let large_session=false;
   #[cfg(not(feature="slint-about"))]
   let large_accent=self.access_tools.large_labels()&&self.studio.is_some_and(|s|matches!(s.page,StudioPage::Compare|StudioPage::Style|StudioPage::Gallery|StudioPage::Recipes|StudioPage::RecipeRecovery|StudioPage::RecipeCompare|StudioPage::RecipeTokens|StudioPage::AccentGallery|StudioPage::AccentDetail|StudioPage::StyleHistory|StudioPage::StyleCompare|StudioPage::AppliedHistory|StudioPage::Contrast|StudioPage::ContrastDetail(_)|StudioPage::ContrastSummaryDetail(_,_)|StudioPage::ContrastSummary|StudioPage::ContrastDelta));
   #[cfg(feature="slint-about")] let large_accent=false;
   #[cfg(not(feature="slint-about"))]
   let large_about=self.access_tools.large_labels()&&matches!(self.settings,Some(SettingsPage::About|SettingsPage::AboutScope|SettingsPage::AboutSupport));
   #[cfg(feature="slint-about")] let large_about=false;
   #[cfg(not(feature="slint-about"))]
   if large_session||large_accent||large_about||large_focus{dock_quick::fitted_label(&mut r,36,h-bottom+18,if large_accent{156}else if large_focus{252}else{width-32},heading,true,ink);}
   if !large_session&&!large_accent&&!large_about&&!large_focus{r.text(36,h-bottom+18,heading,ink);}
   // Appearance reserves this band's trailing space for the session-only badge.
   #[cfg(not(feature="slint-about"))]
   if let Some(ix)=(self.appearance_entry_theme.is_none()&&!large_session&&!large_about)
     .then(||icons::trailing(36,heading.len(),left+width-14)).flatten(){
    let icon=if self.session.is_some(){Icon::Power}
     else if let Some(studio)=self.studio{
      if studio.page==StudioPage::Gallery{Icon::Gallery}else{Icon::Palette}
     }else if let Some(page)=self.organizer.page{icons::organizer(page)}
     else if let Some(page)=self.settings{icons::settings(page)}
     else{match mode{2 if self.command_palette().is_some()=>Icon::Filter,
      2=>Icon::Search,3=>Icon::Appearance,_=>Icon::Apps}};
    icons::draw(&mut r,ix,h-bottom+19,icon,ink);
   }
   if let Some(page)=self.session{
    #[cfg(not(feature="slint-about"))]
    if large_session{
     // Consent text must grow with its controls. Reserve clear 23px
     // lanes above Cancel and 26px lanes above Back to Guide. The input
     // state machine and every existing hit rectangle remain unchanged.
     let mut show=|offset,text:&[u8]|dock_quick::fitted_label(&mut r,42,h-offset,308,text,true,ink);
     if let Some(action)=page.selected_power(){
      show(260,action.label());
      show(237,b"DISK SYNC REQUIRED");
      show(214,match page{
       SessionPage::Confirm(_)=>b"Y OR ARM ACTION",
       SessionPage::Armed(_)=>b"P TO CONFIRM",
       SessionPage::Approved(_)=>b"APPROVAL SENT",
       _=>b"",
      });
      show(191,if action==session_panel::Power::End{b"APPS WILL CLOSE"}else{b"FIRMWARE MUST BE READY"});
     }else if let SessionPage::Topic(topic)=page{
      for (i,note) in topic.notes().iter().enumerate(){show(252-i as i32*26,note);}
     }else if page==SessionPage::Guide{
      show(257,b"GUIDE ONLY  NO ACTION");
     }else{
      show(252,if self.front()==1{b"FILES ACTIVE"}else{b"TERMINAL ACTIVE"});
      show(228,b"CHOOSE A SESSION ACTION");
     }
    }
    if !large_session{
    if let Some(action)=page.selected_power(){
     r.text(42,h-260,action.label(),ink);
     r.text(42,h-240,b"DISK SYNC REQUIRED",ink);
     let message:&[u8]=match page{
      SessionPage::Confirm(_)=>b"Y OR ARM ACTION",
      SessionPage::Armed(_)=>b"P TO CONFIRM",
      SessionPage::Approved(_)=>b"APPROVAL SENT",
      SessionPage::Menu|SessionPage::Guide|SessionPage::Topic(_)=>b"",
     };
     r.text(42,h-214,message,ink);
     let effect:&[u8]=if action==session_panel::Power::End{b"APPS WILL CLOSE"}
      else{b"FIRMWARE MUST BE READY"};
     r.text(42,h-194,effect,ink);
    }else if let SessionPage::Topic(topic)=page{
     for (i,note) in topic.notes().iter().enumerate(){r.text(42,h-252+i as i32*20,note,ink);}
    }else if page==SessionPage::Guide{
     r.text(42,h-252,b"GUIDE ONLY  NO ACTION",ink);
    }else{
     let app:&[u8]=if self.front()==1{b"FILES ACTIVE"}else{b"TERMINAL ACTIVE"};
     r.text(42,h-252,app,ink);
     r.text(42,h-232,b"CHOOSE A SESSION ACTION",ink);
    }
    }
   }else if let Some(page)=self.organizer.page{
    if page==OrganizerPage::Memory{r.text(442,h-bottom+18,b"SESSION ONLY",ink);}
    #[cfg(not(feature="slint-about"))]
    if page==OrganizerPage::Review{r.text(254,h-bottom+18,b"SESSION ONLY",ink);}
    for (slot,x) in [(0,42),(1,312)]{
     let name:&[u8]=if slot==0{b"FILES"}else{b"TERMINAL"};
     let w=self.frame.windows[slot];
     let state:&[u8]=if w.minimized{b"MINIMIZED"}else if self.frame.front as usize==slot+1{b"ACTIVE"}else{b"VISIBLE"};
     #[cfg(not(feature="slint-about"))]
     if large_focus{
      dock_quick::fitted_label(&mut r,x,h-154,106,name,true,ink);
      dock_quick::fitted_label(&mut r,x+108,h-154,150,state,true,ink);
     }else{r.text(x,h-149,name,ink);r.text(x+108,h-149,state,ink);}
     #[cfg(feature="slint-about")]
     {r.text(x,h-149,name,ink);r.text(x+108,h-149,state,ink);}
    }
    let target=b"TARGET FILES";let other=b"TARGET TERMINAL";
    let target_label=if self.organizer.target==0{target.as_slice()}else{other.as_slice()};
    #[cfg(not(feature="slint-about"))]
    let target_label=if page==OrganizerPage::PairFit{b"BOTH WINDOWS".as_slice()}else if page==OrganizerPage::FocusMode{b"FIXED CLIENT SIZE"}else{target_label};
    #[cfg(not(feature="slint-about"))]
    if large_focus{dock_quick::fitted_label(&mut r,42,h-131,220,target_label,true,ink);}
    else{r.text(42,h-127,target_label,ink);}
    #[cfg(feature="slint-about")]
    r.text(42,h-127,target_label,ink);
    let status=if self.floating.is_some(){b"RESTORE FLOATING TO MOVE".as_slice()}
     else if self.organizer.message.is_empty(){b"POSITIONS ONLY".as_slice()}else{self.organizer.message};
    #[cfg(not(feature="slint-about"))]
    let status=if matches!(page,OrganizerPage::PlacementPreview|OrganizerPage::PlacementMap|OrganizerPage::SavedMap|OrganizerPage::PairFit|OrganizerPage::PairMap){b"POSITIONS ONLY".as_slice()}else{status};
    #[cfg(not(feature="slint-about"))]
    let status:&[u8]=if page==OrganizerPage::FocusMode{
     let mode=&self.organizer.focus_layout;let tiled=self.floating.is_some();
     if tiled{b"RESTORE FLOATING".as_slice()}
     else if mode.proposed(&self.frame,tiled).is_some(){
      if mode.has_reference(){b"REVIEW SWITCH"}else{b"REVIEW BEFORE APPLY"}
     }
     else if mode.has_review(){b"LAYOUT CHANGED"}
     else if mode.can_restore(&self.frame,tiled){b"SWITCH OR RESTORE"}
     else if mode.has_reference(){b"STALE RESTORE REF"}
     else{b"CHOOSE FOCUS APP"}
    }else if page==OrganizerPage::Visibility{if !self.organizer.message.is_empty(){self.organizer.message}else if self.floating.is_some(){b"HIDE RESTORES FLOATING"}else{b"CLIENTS RETAINED"}}else if page==OrganizerPage::DragSettings{if self.organizer.message.is_empty(){b"NO POSITION CHANGES"}else{self.organizer.message}}else{status};
    #[cfg(not(feature="slint-about"))]
    if large_focus{dock_quick::fitted_label(&mut r,270,h-131,336,status,true,ink);}
    else{r.text(270,h-127,status,ink);}
    #[cfg(feature="slint-about")]
    r.text(270,h-127,status,ink);
    #[cfg(not(feature="slint-about"))]
    if page==OrganizerPage::DragSettings{
     let large=self.access_tools.large_labels();
     dock_quick::fitted_label(&mut r,42,h-198,564,b"TITLE DRAG PREFERENCES",large,ink);
     dock_quick::fitted_label(&mut r,42,h-175,564,b"EXPLICIT PLACEMENT STILL WORKS",large,ink);
    }
    #[cfg(not(feature="slint-about"))]
    if page==OrganizerPage::Visibility{
     let large=self.access_tools.large_labels();
     for (row,redo) in [(0,false),(1,true)]{
      let y=h-198+row*23;
      let states=self.organizer.visibility_history.preview(redo,&self.frame,self.floating.is_some()).unwrap_or([b"NONE",b"NONE"]);
      for (x,width,label) in [(42,132,if redo{b"REDO FILES".as_slice()}else{b"UNDO FILES".as_slice()}),(180,130,states[0]),(312,106,b"TERM"),(420,150,states[1])]{
       dock_quick::fitted_label(&mut r,x,y,width,label,large,ink);
      }
     }
    }
    #[cfg(not(feature="slint-about"))]
    if page==OrganizerPage::FocusMode{
     let mode=&self.organizer.focus_layout;let tiled=self.floating.is_some();
     let candidate=mode.proposed(&self.frame,tiled).or_else(||mode.original(&self.frame,tiled));
     let large=self.access_tools.large_labels();
     for (x,w,label) in [(42,126,b"WINDOW".as_slice()),(174,170,b"LIVE X Y"),(350,140,b"NEXT X Y"),(496,120,b"NEXT STATE")]{
      dock_quick::fitted_label(&mut r,x,h-222,w,label,large,ink);
     }
     for (slot,name) in [(0,b"FILES".as_slice()),(1,b"TERMINAL".as_slice())]{
      let y=h-200+slot as i32*23;
      dock_quick::fitted_label(&mut r,42,y,126,name,large,ink);
      let before=self.frame.windows[slot];let (label,n)=resolution_label(before.x,before.y);
      dock_quick::fitted_label(&mut r,174,y,170,&label[..n],large,ink);
      if let Some(next)=candidate{
       let after=next.windows[slot];let (label,n)=resolution_label(after.x,after.y);
       dock_quick::fitted_label(&mut r,350,y,140,&label[..n],large,ink);
       let state:&[u8]=if after.minimized{b"HIDDEN"}else if next.front==slot as u8+1{b"ACTIVE"}else{b"VISIBLE"};
       dock_quick::fitted_label(&mut r,496,y,120,state,large,ink);
      }else{
       dock_quick::fitted_label(&mut r,350,y,140,b"NONE",large,ink);
       dock_quick::fitted_label(&mut r,496,y,120,b"NONE",large,ink);
      }
     }
    }
    #[cfg(not(feature="slint-about"))]
    if page==OrganizerPage::PairFit{
     let large=self.access_tools.large_labels();
     for (x,w,label) in [(42,126,b"WINDOW".as_slice()),(174,186,b"LIVE X Y"),(368,230,b"PROPOSED X Y")]{
      dock_quick::fitted_label(&mut r,x,h-222,w,label,large,ink);
     }
     let live=WindowOrganizer::positions(&self.frame);
     let projected=self.organizer.proposed_placement(&self.frame).filter(|_|self.floating.is_none());
     for (slot,name) in [(0,b"FILES".as_slice()),(1,b"TERMINAL".as_slice())]{
      let y=h-201+slot as i32*23;
      dock_quick::fitted_label(&mut r,42,y,126,name,large,ink);
      for (x,w,positions) in [(174,186,Some(live)),(368,230,projected)]{
       if let Some(p)=positions{let (label,n)=resolution_label(p[slot].0,p[slot].1);dock_quick::fitted_label(&mut r,x,y,w,&label[..n],large,ink);}
       else{dock_quick::fitted_label(&mut r,x,y,w,b"NONE",large,ink);}
      }
     }
     dock_quick::fitted_label(&mut r,42,h-if large{111}else{104},370,self.organizer.pair_status(&self.frame,self.floating.is_some()),large,ink);
    }
    #[cfg(not(feature="slint-about"))]
    if page==OrganizerPage::PlacementPreview{
     // Render the exact proposal in the same coordinate format as Layout Review.
     // No change is displayed as applied, and stale geometry suppresses the candidate.
     let live=WindowOrganizer::positions(&self.frame)[self.organizer.target];
     let (pos,n)=resolution_label(live.0,live.1);
     let proposal=self.organizer.proposed_placement(&self.frame).map(|p|p[self.organizer.target]);
     r.text(42,h-104,b"LIVE",ink);r.text(102,h-104,&pos[..n],ink);
     r.text(282,h-104,b"NEXT",ink);
     if let Some((x,y))=proposal{let (label,n)=resolution_label(x,y);r.text(342,h-104,&label[..n],ink);}
     else{r.text(342,h-104,b"NONE",ink);}
     r.text(42,h-82,self.organizer.placement_status(&self.frame,self.floating.is_some()),ink);
    }
    #[cfg(not(feature="slint-about"))]
    if matches!(page,OrganizerPage::PlacementMap|OrganizerPage::SavedMap|OrganizerPage::PairMap){
     let saved_map=page==OrganizerPage::SavedMap;
     r.text(42,h-269,b"LIVE WINDOWS",ink);
     r.text(338,h-269,if saved_map{b"SAVED PROJECTION".as_slice()}else{b"PROPOSED WINDOWS"},ink);
     let extent=(self.frame.width,self.frame.height);
     let free=|r:&mut SceneRow<'_>,left:i32,windows:Option<[WindowFrame;2]>|{
      let large=self.access_tools.large_labels();
      let (label,n)=display_tools::free_caption(extent.0,extent.1,windows);
      dock_quick::fitted_label(r,left+4,h-171,276,&label[..n],large,ink);
     };
     let map=|r:&mut SceneRow<'_>,left:i32,windows:[WindowFrame;2]|{
      display_tools::draw_window_map_at(r,left,h-244,284,ink,self.frame.front,windows,extent.0,extent.1);
      if self.organizer.map_free{free(r,left,Some(windows));}
      else if let Some((_,_,percent))=display_tools::overlap(self.frame.front,windows){
       let mut label=*b"REAR COVERED        ";
       let n=13+bare_decimal(percent as u16,&mut label[13..]);
       label[n..n+4].copy_from_slice(b" PCT");r.text(left+4,h-171,&label[..n+4],ink);
      }else{r.text(left+4,h-171,b"NEEDS TWO VISIBLE",ink);}
     };
     map(&mut r,32,self.frame.windows);
     let candidate=if saved_map{self.organizer.saved}else{self.organizer.proposed_placement(&self.frame)};
     if let Some(positions)=candidate.filter(|_|self.floating.is_none()){
      let mut projected=self.frame;
      WindowOrganizer::apply_positions(&mut projected,positions);
      map(&mut r,328,projected.windows);
     }else{
      let missing:&[u8]=if !saved_map{b"NO VALID PROPOSAL".as_slice()}
       else if self.organizer.saved.is_none(){b"NO SAVED POSITIONS"}else{b"RESTORE FLOATING"};
      r.text(338,h-218,missing,ink);
      if self.organizer.map_free{free(&mut r,328,None);}
     }
     let status=if saved_map{self.organizer.review_status(&self.frame,self.floating.is_some())}
      else if page==OrganizerPage::PairMap{self.organizer.pair_status(&self.frame,self.floating.is_some())}
      else{self.organizer.placement_status(&self.frame,self.floating.is_some())};
     r.text(42,h-104,status,ink);
     r.text(42,h-82,b"FRONT SOLID REAR DASH",ink);
    }
    let saved:&[u8]=if self.organizer.saved.is_some(){b"SAVED POSITIONS AVAILABLE"}else{b"NO SAVED POSITIONS"};
    if page==OrganizerPage::Memory{r.text(42,h-104,saved,ink);}
    #[cfg(not(feature="slint-about"))]
    if page==OrganizerPage::Review{
     for (x,label) in [(42,b"WINDOW".as_slice()),(174,b"LIVE X Y"),(323,b"SAVED X Y"),(472,b"APPLY X Y")]{
      r.text(x,h-269,label,ink);
     }
     let live=WindowOrganizer::positions(&self.frame);
     let saved=self.organizer.saved;
     let projected=saved.map(|p|WindowOrganizer::projected_positions(&self.frame,p));
     for (slot,name) in [(0,b"FILES".as_slice()),(1,b"TERMINAL".as_slice())]{
      let y=h-246+slot as i32*23;
      r.text(42,y,name,ink);
      for (x,positions) in [(174,Some(live)),(323,saved),(472,projected)]{
       if let Some(p)=positions{let (label,n)=resolution_label(p[slot].0,p[slot].1);r.text(x,y,&label[..n],ink);}
       else{r.text(x,y,b"NONE",ink);}
      }
     }
     r.text(42,h-104,self.organizer.review_status(&self.frame,self.floating.is_some()),ink);
    }
    if matches!(page,OrganizerPage::Precision|OrganizerPage::Alignment){
     let w=self.frame.windows[self.organizer.target];
     let (pos,n)=resolution_label(w.x,w.y);
     let (limits,m)=resolution_label(self.frame.width-w.width,self.frame.height-42-w.height);
     r.text(42,h-103,b"POSITION",ink);r.text(152,h-103,&pos[..n],ink);
     r.text(312,h-103,b"MAX X Y",ink);r.text(430,h-103,&limits[..m],ink);
    }
   }else if self.appearance_entry_theme.is_some(){
    r.text(198,h-bottom+18,b"SESSION ONLY",ink);
   }else if mode==1{
    let (gx,gy,gw,gh)=self.settings_entry();
    r.fill(gx,h-gy,gw,gh,button);
    #[cfg(not(feature="slint-about"))]
    if self.hindi_label_preview{
     r.text(gx+5,h-gy+7,b"G",white);
     help::draw_hindi_label(&mut r,gx+24,h-gy,gh,help::HindiLabel::Settings,self.access_tools.large_labels(),white);
    }else{r.text(gx+2,h-gy+7,b"SET",white);}
    #[cfg(feature="slint-about")]
    r.text(gx+2,h-gy+7,b"SET",white);
    let (sx,offset,sw,sh)=SEARCH_ENTRY;
    r.fill(sx,h-offset,sw,sh,button);
    r.text(sx+9,h-offset+7,b"S SEARCH",white);
   }
   if let Some(search)=&self.app_search{
    if let Some(palette)=search.active_commands(){
     #[cfg(not(feature="slint-about"))]
     if let Some(command)=palette.preview(){
      if self.command_pin_review(){
       let large=self.access_tools.large_labels();
       if let Some(target)=self.command_pin_target(){
        dock_quick::fitted_label(&mut r,42,h-249,306,target.label(),large,ink);
        dock_quick::fitted_label(&mut r,42,h-216,145,b"LEFT NOW",large,ink);
        dock_quick::fitted_label(&mut r,205,h-216,145,b"RIGHT NOW",large,ink);
        dock_quick::fitted_label(&mut r,42,h-192,145,self.dock_pins.values[0].label(),large,ink);
        dock_quick::fitted_label(&mut r,205,h-192,145,self.dock_pins.values[1].label(),large,ink);
        r.text(42,h-167,b"CHOOSE SLOT TO REPLACE",ink);
        r.text(42,h-108,b"NO APP WILL OPEN",ink);
       }
      }else if self.favorite_order(){
       let large=self.access_tools.large_labels();
       dock_quick::fitted_label(&mut r,42,h-249,306,command.label,large,ink);
       if let Some(slot)=self.favorite_position(){
        let undo_focused=self.launcher_focus.and_then(|i|self.launcher_choices().get(i))
         .is_some_and(|c|matches!(c.1,LauncherAction::FavoriteOrderUndo));
        let preview=self.favorite_order_undo().filter(|_|undo_focused);
        let order=preview.unwrap_or(self.favorite_commands);
        let slot=order.iter().position(|c|*c==Some(command)).unwrap_or(slot);
        let total=order.iter().flatten().count();
        let mut position=[0u8;12];
        let label=if preview.is_some(){b"UNDO TO".as_slice()}else{b"POSITION".as_slice()};
        position[..label.len()].copy_from_slice(label);position[label.len()]=b' ';
        position[label.len()+1]=b'1'+slot as u8;position[label.len()+2]=b'/';position[label.len()+3]=b'0'+total as u8;
        dock_quick::fitted_label(&mut r,42,h-225,306,&position[..label.len()+4],large,ink);
        let above=slot.checked_sub(1).and_then(|i|order[i]);
        let below=order.get(slot+1).copied().flatten();
        for (offset,text) in [
          (202,b"ABOVE".as_slice()),(if large{179}else{184},above.map_or(b"NONE".as_slice(),|c|c.label)),
          (if large{156}else{164},b"BELOW"),(if large{133}else{146},below.map_or(b"NONE".as_slice(),|c|c.label)),
        ]{dock_quick::fitted_label(&mut r,42,h-offset,306,text,large,ink);}
       }
      }else if self.recent_remove(){
       let large=self.access_tools.large_labels();
       for (offset,label) in [(249,command.label),(218,b"REMOVE THIS ROUTE ONLY"),(190,b"NO APP OR FILE CHANGES"),(124,b"NO ACTION TAKEN")]{
        dock_quick::fitted_label(&mut r,42,h-offset,306,label,large,ink);
       }
      }else{
       let large=self.access_tools.large_labels();
       let localized=if self.hindi_label_preview{help::hindi_app_label(command.target)}else{None};
       dock_quick::fitted_label(&mut r,42,h-249,if localized.is_some(){232}else{306},command.label,large,ink);
       if let Some(label)=localized{help::draw_hindi_label(&mut r,280,h-249,24,label,false,ink);}
       dock_quick::fitted_label(&mut r,42,h-if large{225}else{218},306,command.effect(),large,ink);
       let match_reason=if self.favorite_open(){b"FAVORITE ROUTE".as_slice()}
        else if self.recent_open(){b"RECENT ROUTE".as_slice()}
        else{palette.preview_match_reason().unwrap_or(b"INDEXED ROUTE")};
       let reason_top=h-if large{201}else{190};
       r.text(42,reason_top,b"KEYWORDS",ink);
       // Both labels use disjoint lanes, even at the minimum viewport.
       dock_quick::fitted_label(&mut r,164,reason_top,184,match_reason,large,ink);
       let mut aliases=command.aliases();
       let mut lines=0;
       // Wrap on word boundaries without dropping any indexed keyword.
       for row in 0..3{
        if aliases.is_empty(){break;}
        let n=command_alias_line(aliases);
        let offset=if large{177-row*23}else{171-row*19};
        dock_quick::fitted_label(&mut r,42,h-offset,306,&aliases[..n],large,ink);
        aliases=&aliases[n..];
        if aliases.first()==Some(&b' '){aliases=&aliases[1..];}
        lines+=1;
       }
       if command.target==CommandTarget::Notes{dock_quick::fitted_label(&mut r,42,h-if large{154}else{152},306,b"BUSY EDITOR KEPT",large,ink);}
       // Keep the notice clear of all three lines and confirmation buttons.
       r.text(42,h-if large{108}else if lines==3{110}else{124},b"NO ACTION TAKEN",ink);
      }
     }else if self.favorite_open(){
      let undo_focused=self.launcher_focus.and_then(|i|self.launcher_choices().get(i)).is_some_and(|c|matches!(c.1,LauncherAction::FavoriteUndo));
      if self.favorite_clear(){
       dock_quick::fitted_label(&mut r,42,h-249,306,b"FORGET FAVORITE LIST",self.access_tools.large_labels(),ink);dock_quick::fitted_label(&mut r,42,h-218,306,b"NO APP OR FILE CHANGES",self.access_tools.large_labels(),ink);
      }else if undo_focused&&self.favorite_undo.is_some(){
       dock_quick::fitted_label(&mut r,42,h-249,306,b"RESTORE PREVIOUS LIST",self.access_tools.large_labels(),ink);
      }else{
       dock_quick::fitted_label(&mut r,42,h-249,306,if self.favorite_commands[0].is_none(){b"NO FAVORITE COMMANDS".as_slice()}else{b"CHOOSE TO REVIEW"},self.access_tools.large_labels(),ink);
      }
     }else if self.recent_restore_review(){
      if let Some((command,slot))=self.recent_removal{
       let large=self.access_tools.large_labels();
       let mut location=*b"RESTORE TO SLOT 1";
       location[16]=b'1'+slot as u8;
       for (offset,label) in [(249,command.label),(218,&location),(187,b"SESSION HISTORY ONLY"),(155,b"FORGET MAKES IT FINAL"),(124,b"NO APP WILL OPEN")]{
        dock_quick::fitted_label(&mut r,42,h-offset,306,label,large,ink);
       }
      }
     }else if self.query_open(){
      let large=self.access_tools.large_labels();
      if self.query_clear(){
       dock_quick::fitted_label(&mut r,42,h-249,306,b"FORGET QUERY LIST",large,ink);
       dock_quick::fitted_label(&mut r,42,h-218,306,b"NO APP OR FILE CHANGES",large,ink);
      }else if let Some(saved)=self.launcher_focus.and_then(|i|self.launcher_choices().get(i)).and_then(|c|if let LauncherAction::QuerySlot(slot)=c.1{self.query_history.item(slot)}else{None}){
       let (label,n)=saved.summary();dock_quick::fitted_label(&mut r,42,h-249,306,&label[..n],large,ink);
      }else{dock_quick::fitted_label(&mut r,42,h-249,306,if self.query_history.item(0).is_some(){b"RECALL SEARCH ONLY"}else{b"NO RECENT QUERIES"},large,ink);}
     }else if self.recent_open(){
      dock_quick::fitted_label(&mut r,42,h-249,306,if self.recent_clear(){b"FORGET SESSION LIST".as_slice()}else if self.recent_commands[0].is_none(){b"NO RECENT COMMANDS"}else{b"CHOOSE TO REVIEW"},self.access_tools.large_labels(),ink);
      if self.recent_clear(){dock_quick::fitted_label(&mut r,42,h-218,306,b"NO APP OR FILE CHANGES",self.access_tools.large_labels(),ink);}
     }else{
      r.fill(32,h-255,316,27,title);
      let query=palette.query();
      let large=self.access_tools.large_labels();
      if large{
       dock_quick::fitted_label(&mut r,42,h-253,if query.is_empty(){306}else{192},if query.is_empty(){b"TYPE COMMAND OR KEYWORD"}else{query},true,ink);
      }else{r.text(42,h-249,if query.is_empty(){b"TYPE COMMAND OR KEYWORD"}else{query},ink);}
      if palette.rejected(){
       dock_quick::fitted_label(&mut r,42,h-212,306,b"QUERY TOO LONG",large,ink);
       dock_quick::fitted_label(&mut r,42,h-if large{189}else{193},306,b"BACKSPACE TO FIX",large,ink);
      }else if palette.count()==0{
       r.text(42,h-212,b"NO COMMAND MATCH",ink);
       if let Some(plan)=palette.relaxation(){
        r.text(42,h-193,&plan.count_label(),ink);
        r.text(42,h-174,plan.label(),ink);
       }else if palette.refined(){r.text(42,h-193,b"EDIT QUERY OR FILTERS",ink);}
      }
      if palette.rejected(){r.text(240,h-249,b"BS FIX",ink);}
      else if palette.full(){r.text(240,h-249,b"MAX 16",ink);}
      else if !query.is_empty(){r.text(248,h-249,b"[] MOVE",ink);}
      if !query.is_empty(){
       r.fill(41+(search_query_pitch(query.len(),large)*palette.cursor()) as i32,h-if large{231}else{233},3,3,ink);
      }
     }
     #[cfg(feature="slint-about")]
     {
     r.fill(32,h-255,316,27,title);
     let query=palette.query();
     r.text(42,h-249,if query.is_empty(){b"TYPE COMMAND OR KEYWORD"}else{query},ink);
     if palette.count()==0{
      r.text(42,h-212,b"NO COMMAND MATCH",ink);
      if palette.refined(){r.text(42,h-193,b"CHECK QUERY OR FILTERS",ink);}
     }
     if palette.full(){r.text(240,h-249,b"MAX 16",ink);}
     }
    }else{
     #[cfg(feature="slint-about")]
     {
      let (cx,offset,cw,ch)=COMMAND_ENTRY;
      r.fill(cx,h-offset,cw,ch,button);
      r.text(cx+9,h-offset+7,b"COMMANDS",white);
     }
     r.fill(32,h-177,316,32,title);
     #[cfg(feature="slint-about")]
     r.text(42,h-168,if search.len==0{b"TYPE TO FILTER"}else{search.query()},ink);
     #[cfg(not(feature="slint-about"))]
     {
      let large=self.access_tools.large_labels();
      if large{
       dock_quick::fitted_label(&mut r,42,h-173,192,if search.len==0{b"TYPE TO FILTER"}else{search.query()},true,ink);
      }else{r.text(42,h-168,if search.len==0{b"TYPE TO FILTER"}else{search.query()},ink);}
      if !search.query().is_empty(){
       r.text(236,h-168,b"[]",ink);
       r.fill(41+(search_query_pitch(search.len,large)*search.cursor) as i32,h-if large{151}else{152},3,3,ink);
      }
      if search.query()!=b"COMMANDS"{r.text(260,h-168,&search.count_label(),ink);}
     }
     #[cfg(not(feature="slint-about"))]
     let rejected=search.rejected;
     #[cfg(feature="slint-about")]
     let rejected=false;
     if rejected{
      #[cfg(not(feature="slint-about"))] {
       let large=self.access_tools.large_labels();
       dock_quick::fitted_label(&mut r,42,h-132,306,b"QUERY TOO LONG",large,ink);
       dock_quick::fitted_label(&mut r,42,h-109,306,b"BACKSPACE TO FIX",large,ink);
      }
     }else if search.query()==b"COMMANDS"{r.text(42,h-132,b"ENTER TO OPEN",ink);}
     else if !search.shows(1)&&!search.shows(2)&&!search.shows_notes(){
      r.text(42,h-132,b"NO MATCH",ink);
      #[cfg(not(feature="slint-about"))]
      if !search.offer_view_search(){r.text(42,h-109,b"TRY BROWSE OR JOURNAL",ink);}
     }
    }
   }
   if self.appearance_entry_theme.is_none(){
    match self.settings{
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Accessibility) if self.access_tools.reviewing_preset()=>{
      self.access_tools.draw_preset_review(&mut r,h,ink);
     },
     Some(SettingsPage::Accessibility) if self.access_tools.reading_home()=>{
      let count=self.access_tools.reading_count();
      let caption=[b'O',b'N',b' ',b'0'+count/10,b'0'+count%10];
      r.text(214,h-63,&caption,ink);
     },
     Some(SettingsPage::Accessibility) if self.access_tools.tools_page()=>{
      let count=self.access_tools.count() as u8;
      let caption=[b'A',b'I',b'D',b'S',b' ',b'O',b'N',b' ',b'0'+count/10,b'0'+count%10];
      r.text(42,h-65,&caption,ink);
     },
     Some(SettingsPage::Accessibility) if self.access_tools.pointer_page()=>{
      self.access_tools.preview(&mut r,321,h-bottom+25,color(16,19,28),white,accent);
     },
     Some(SettingsPage::Display)=>{
      #[cfg(feature="slint-about")]
      {
       use crate::slint_about::{self,Card};
       let offset=r.y-(h-254);
       if (0..slint_about::DISPLAY_HEIGHT as i32).contains(&offset) &&
          self.slint_settings_card()==Some(Card::Display){
        if let Some(target)=r.pixels.get_mut(33..33+slint_about::WIDTH){
         slint_about::draw_row(Card::Display,offset as usize,target,color);
        }
       }
      }
      let (resolution,n)=resolution_label(self.frame.width,self.frame.height);
      r.text(42,h-245,&resolution[..n],ink);
      let theme:&[u8]=match self.theme{
       CrystalLight=>b"CRYSTAL LIGHT",CrystalDark=>b"CRYSTAL DARK",MinimalPearl=>b"MINIMAL PEARL",
       AuroraNature=>b"AURORA NATURE",PrismNight=>b"PRISM NIGHT",WorkgridFocus=>b"WORKGRID FOCUS",
      };
      r.text(42,h-229,theme,ink);
     },
     Some(SettingsPage::LayoutGuide)=>layout_guide::draw(&mut r,h,self,ink),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::LayoutDetails)=>layout_guide::draw_details(&mut r,h,self,ink),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::LayoutGaps)=>layout_guide::draw_gaps(&mut r,h,self,ink),
     Some(SettingsPage::DisplayTools(page))=>{
      #[cfg(not(feature="slint-about"))] let large=self.access_tools.large_labels();
      #[cfg(feature="slint-about")] let large=false;
      self.display_tools.draw(&mut r,h,page,ink,self.access&HIGH_CONTRAST!=0,self.frame.front,self.frame.windows,self.frame.width,large);
     },
     Some(SettingsPage::ScreenCheck(pattern))=>{
      // Enlarged endpoint captions start two rows above the original
      // band, leaving all fixed sample positions unchanged.
      #[cfg(not(feature="slint-about"))]
      let start=if self.access_tools.large_labels(){254}else{252};
      #[cfg(feature="slint-about")] let start=252;
      #[cfg(not(feature="slint-about"))]
      let end=if pattern==screen_check::Pattern::Focus{138}else{144};
      #[cfg(feature="slint-about")] let end=144;
      if (h-start..h-end).contains(&r.y){
       screen_check::draw(&mut r,h,pattern,self,[ink,title,button,white],color);
      }
     },
     Some(SettingsPage::Shortcuts)=>{
      #[cfg(feature="slint-about")]
      let has_card={
       use crate::slint_about::{self,Card};
       let offset=r.y-(h-254);
       self.slint_settings_card()==Some(Card::Shortcuts) &&
        (0..slint_about::SHORTCUTS_HEIGHT as i32).contains(&offset) &&
        r.pixels.get_mut(33..33+slint_about::WIDTH)
         .is_some_and(|target|slint_about::draw_row(Card::Shortcuts,offset as usize,target,color))
      };
      #[cfg(not(feature="slint-about"))]
      let has_card=false;
      if has_card{
       r.text(38,h-249,b"TAB NEXT",ink);
       r.text(143,h-249,b"ENTER GO",ink);
       r.text(247,h-249,b"A CLOSE",ink);
      }else{
       r.text(42,h-249,b"A CLOSES THIS PANEL",ink);
      }
     },
     Some(SettingsPage::About)=>{
      #[cfg(feature="slint-about")]
      if self.slint_settings_card()==Some(crate::slint_about::Card::About) {
       const LEFT:usize=33;
       let offset=r.y-(h-254);
       if offset>=0 {
        if let Some(target)=r.pixels.get_mut(LEFT..LEFT+crate::slint_about::WIDTH){
         crate::slint_about::draw_row(crate::slint_about::Card::About,offset as usize,target,color);
        }
       }
      }
      about::draw_overview(&mut r,self.frame.width,self.frame.height,ink,large_about);
     },
     Some(SettingsPage::AboutScope)=>about::draw_scope(&mut r,self.frame.height,ink,large_about),
     Some(SettingsPage::AboutSupport)=>about::draw_support(&mut r,self.frame.height,ink,large_about),
     Some(SettingsPage::Guide(page))=>help::draw(&mut r,h,self,page,ink),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Calculator)=>self.calculator.draw(&mut r,h,ink,self.access_tools.large_labels()),
     #[cfg(not(feature="slint-about"))] Some(SettingsPage::DecimalCalculator)=>self.decimal_calculator.draw(&mut r,h,ink,self.access_tools.large_labels()),
     #[cfg(not(feature="slint-about"))] Some(SettingsPage::DecimalHistory(page))=>self.decimal_calculator.draw_history(&mut r,h,ink,page,
      self.launcher_focus.and_then(|slot|self.launcher_choices().get(slot)).and_then(|&(_,action,_,_)|
       if let LauncherAction::DecimalHistory(action)=action{Some(action)}else{None}),self.access_tools.large_labels()),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::CalculatorHistory(page))=>self.calculator.draw_history(&mut r,h,ink,page,
      self.launcher_focus.and_then(|slot|self.launcher_choices().get(slot)).and_then(|&(_,action,_,_)|
       if let LauncherAction::CalculatorHistory(action)=action{Some(action)}else{None}),self.access_tools.large_labels()),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Converter)=>self.converter.draw(&mut r,h,ink,self.utility_from_history.is_some(),self.access_tools.large_labels(),self.calculator.import_available()),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Capacity)=>self.capacity.draw(&mut r,h,ink,self.utility_from_history.is_some(),self.calculator.import_available(),self.access_tools.large_labels()),
     #[cfg(not(feature="slint-about"))]
     Some(SettingsPage::Utilities)=>{
      // The large-label catalog needs space for every descriptor,
      // not just its clickable tool names. Fit five separate reading
      // lanes between the unchanged title and hit rectangles.
      let large=self.access_tools.large_labels();
      for (normal,enlarged,text) in [(251,265,b"LOCAL SESSION UTILITIES".as_slice()),
        (234,239,b"BACK CLEARS EACH TOOL"),(187,188,b"MATH HISTORY MEMORY"),
        (137,138,b"DEC HEX BIN SECONDS"),(87,90,b"BYTES KIB MIB GIB TIB")]{
       if large{dock_quick::fitted_label(&mut r,42,h-enlarged,306,text,true,ink);}
       else{r.text(42,h-normal,text,ink);}
      }
     },
     _=>{},
    }
   }
   if let Some(studio)=self.studio{
    #[cfg(not(feature="slint-about"))]
    if matches!(studio.page,StudioPage::Contrast|StudioPage::ContrastDetail(_)|StudioPage::ContrastSummaryDetail(_,_)|StudioPage::ContrastSummary|StudioPage::ContrastDelta){studio.render_contrast(&mut r,h,ink,self.style,rgb,large_accent);}
    else if studio.page==StudioPage::StyleHistory{
     let focused=self.launcher_focus.and_then(|index|self.launcher_choices().get(index))
      .and_then(|c|if let LauncherAction::Studio(a)=c.1{Some(a)}else{None});
     studio.render_style_history(&mut r,h,ink,rgb,focused,large_accent);
    }
    else if studio.page==StudioPage::StyleCompare{studio.render_style_compare(&mut r,h,ink,rgb,self.style,large_accent);}
    else if studio.page==StudioPage::AppliedHistory{
     let focused=self.launcher_focus.and_then(|index|self.launcher_choices().get(index))
      .and_then(|c|if let LauncherAction::Studio(a)=c.1{Some(a)}else{None});
     studio.render_applied_history(&mut r,h,ink,rgb,self.theme,self.style,focused,large_accent);
    }
    else if studio.page==StudioPage::Compare&&large_accent{studio.render_large_compare(&mut r,h,ink,rgb);}
    else if studio.page==StudioPage::Style&&large_accent{studio.render_large_style(&mut r,h,ink,rgb);}
    else if studio.page==StudioPage::Gallery&&large_accent{studio.render_large_gallery(&mut r,h,ink,rgb);}
    else if studio.page==StudioPage::Recipes&&large_accent{studio.render_large_recipes(&mut r,h,ink,rgb);}
    else if studio.page==StudioPage::AccentGallery{studio.render_accent_gallery(&mut r,h,ink,rgb,large_accent);}
    else if studio.page==StudioPage::AccentDetail{studio.render_accent_detail(&mut r,h,ink,rgb,self.access&HIGH_CONTRAST!=0,self.access_tools.cool(),large_accent);}
    else if studio.page==StudioPage::RecipeRecovery&&large_accent{studio.render_large_recipe_recovery(&mut r,h,ink);}
    else if studio.page==StudioPage::RecipeCompare&&large_accent{studio.render_large_recipe_compare(&mut r,h,ink,self.theme,self.style,rgb);}
    else if studio.page==StudioPage::RecipeTokens&&large_accent{studio.render_large_recipe_tokens(&mut r,h,ink);}
    else if studio.page==StudioPage::RecipeCompare{studio.render_recipe_compare(&mut r,h,ink,self.theme,self.style,rgb);}
    else if studio.page==StudioPage::RecipeTokens{studio.render_recipe_tokens(&mut r,h,ink);}
    else{studio.render(&mut r,h,ink,rgb);}
    #[cfg(feature="slint-about")]
    studio.render(&mut r,h,ink,rgb);
   }
   for (slot,&((left,bottom,width,rows),action,label,selected)) in self.launcher_choices().iter().enumerate(){
    #[cfg(not(feature="slint-about"))]
    if matches!(action,LauncherAction::RecentRestoreReview)&&self.recent_removal.is_none(){continue;}
    if !self.launcher_choice_visible(action){continue;}
    #[cfg(not(feature="slint-about"))]
    let (left,bottom,width,rows)=self.app_result_rect((left,bottom,width,rows),action);
    #[cfg(feature="slint-about")]
    let (left,bottom,width,rows)=expand_choice_rect((left,bottom,width,rows));
    // Preserve a conservative margin for enlarged labels, all focus
    // outlines and the dedicated sample/icon cells. No other row can
    // receive a pixel from this choice, and hit testing is unchanged.
    if cull&&!(h-bottom-8..h-bottom+rows+8).contains(&r.y){continue;}
    #[cfg(not(feature="slint-about"))]
    if matches!(action,LauncherAction::SearchCommands){
     // The header button is an ordinary focus slot, but retains its
     // original compact white label and button geometry.
     let top=h-bottom;
     r.fill(left,top,width,rows,button);
     let parked=self.app_search.as_ref().is_some_and(|s|s.commands_parked);
     r.text(left+9,top+7,if parked{b"RESUME"}else{b"COMMANDS"},white);
     if self.launcher_focus==Some(slot){
      let cue=if self.access_tools.cool(){color(105,216,255)}else{accent};
      if self.access_tools.outline_focus(){
       r.fill(left,top,width,1,cue);r.fill(left,top+rows-2,width,2,cue);
       r.fill(left,top+1,1,rows-3,cue);r.fill(left+width-1,top+1,1,rows-3,cue);
      }else{
       let band=if self.access&STRONG_FOCUS!=0{5}else{3};
       r.fill(left,top,width,band,cue);r.fill(left,top+band,width,2,color(16,19,28));
      }
     }
     continue;
    }
    let enabled=self.launcher_choice_enabled(action);
    let active=matches!(action,Theme(theme) if self.theme==theme)
        ||matches!(action,Setting(flag) if flag<ACCESS_TOOLS&&self.access&flag!=0)
        ||matches!(action,Setting(flag) if flag>=ACCESS_TOOLS&&self.access_tools.active(flag))
        ||matches!(action,Settings(SettingsPage::ScreenCheck(pattern)) if self.settings==Some(SettingsPage::ScreenCheck(pattern)))
        ||matches!(action,WindowLayout)&&self.floating.is_some()
        ||matches!(action,LauncherAction::Studio(a) if self.studio.is_some_and(|studio|studio.selected(a)))
        ||matches!(action,OrganizerAction(Organize::Target(slot)) if self.organizer.target==slot)
        ||matches!(action,OrganizerAction(Organize::Step(n)) if self.organizer.step()==n);
    #[cfg(not(feature="slint-about"))]
    let active=active||matches!(action,OrganizerAction(Organize::ToggleDragSnap) if self.organizer.drag_snap)
     ||matches!(action,OrganizerAction(Organize::ToggleDragLock(slot)) if self.organizer.drag_lock.get(slot)==Some(&true))
     ||matches!(action,OrganizerAction(Organize::PreviewPick(x,y))
     if self.organizer.placement_preview.is_some_and(|p|matches!(p.preset,PlacementIntent::Single(px,py) if x==px&&y==py))&&self.organizer.proposed_placement(&self.frame).is_some())
     ||matches!(action,OrganizerAction(Organize::PreviewPair(h))
     if self.organizer.placement_preview.is_some_and(|p|matches!(p.preset,PlacementIntent::Pair(ph) if h==ph))&&self.organizer.proposed_placement(&self.frame).is_some())
     ||matches!(action,OrganizerAction(Organize::PreviewSwap)
     if self.organizer.placement_preview.is_some_and(|p|matches!(p.preset,PlacementIntent::Swap))&&self.organizer.proposed_placement(&self.frame).is_some())
     ||matches!(action,OrganizerAction(Organize::PreviewCascade)
     if self.organizer.placement_preview.is_some_and(|p|matches!(p.preset,PlacementIntent::Cascade))&&self.organizer.proposed_placement(&self.frame).is_some())
     ||matches!(action,LauncherAction::Converter(desktop_converter::Key::Mode(mode)) if self.converter.mode()==mode)
     ||matches!(action,LauncherAction::Converter(desktop_converter::Key::RangeEndpoint(high)) if self.converter.range_high()==Some(high))
     ||matches!(action,LauncherAction::Converter(desktop_converter::Key::DurationPart(field)) if self.converter.duration_field()==Some(field))
     ||matches!(action,LauncherAction::Capacity(desktop_capacity::Key::Unit(unit)) if self.capacity.unit()==unit)
     ||matches!(action,LauncherAction::Capacity(desktop_capacity::Key::BlockPick(size)) if self.capacity.block_size()==Some(size))
     ||matches!(action,LauncherAction::Capacity(desktop_capacity::Key::BlockMetric(metric)) if self.capacity.block_metric()==Some(metric))
     ||matches!(action,LauncherAction::Capacity(desktop_capacity::Key::BlockCustomOpen) if matches!(self.capacity.block_size(),Some(desktop_capacity::BlockSize::Custom(_))));
    let indexed=match action{
     LauncherAction::CommandSlot(i)=>self.command_palette().and_then(|p|p.item(i)),
     #[cfg(not(feature="slint-about"))]
     LauncherAction::RecentSlot(i)=>self.recent_commands.get(i).copied().flatten(),
     #[cfg(not(feature="slint-about"))]
     LauncherAction::FavoriteSlot(i)=>self.favorite_commands.get(i).copied().flatten(),
     _=>None,
    };
    #[cfg(not(feature="slint-about"))]
    let hindi_search=mode==2&&self.hindi_label_preview&&self.command_palette().is_none();
    #[cfg(not(feature="slint-about"))]
    let hindi_command=if self.hindi_label_preview{
     indexed.and_then(|command|help::hindi_app_label(command.target))
    }else{None};
    #[cfg(not(feature="slint-about"))]
    let label=match action{
     Focus(1) if mode==1&&self.hindi_label_preview=>b"1 FILES".as_slice(),
     Focus(1) if hindi_search=>b"FILES".as_slice(),
     LauncherAction::Help(help::Action::HindiAppsToggle) if self.hindi_label_preview=>b"APPS: ON".as_slice(),
     LauncherAction::Help(help::Action::HindiTitlesToggle) if self.hindi_title_preview=>b"WINDOW TITLES: ON".as_slice(),
     SearchBack if self.tour_search_return&&self.command_palette().is_none()=>if self.app_search.as_ref().is_some_and(AppSearch::can_recover_edit){b"TOUR".as_slice()}else{b"TO TOUR".as_slice()},
     Back if self.tour_appearance_return&&self.appearance_entry_theme.is_some()=>b"TOUR".as_slice(),
     LauncherAction::Session(SessionAction::Return) if self.tour_session_return&&self.session==Some(SessionPage::Guide)=>b"BACK TO TOUR".as_slice(),
     SettingsBack if self.settings.is_some()&&self.settings==self.tour_settings_return=>if self.settings==Some(SettingsPage::Display){b"TOUR".as_slice()}else{b"TO TOUR"},
     LauncherAction::SearchRecoverEdit if self.app_search.as_ref().is_some_and(|s|s.edit_undone)=>b"REDO".as_slice(),
     SearchClear if self.app_search.as_ref().is_some_and(AppSearch::can_restore_query)=>b"UNDO CLEAR".as_slice(),
     OrganizerAction(Organize::MapFree) if self.organizer.map_free=>b"REAR COVER".as_slice(),
     OrganizerAction(Organize::CycleDragStrength)=>self.organizer.drag_strength.label(),
     OrganizerAction(Organize::CycleDragScope)=>self.organizer.drag_scope.label(),
     OrganizerAction(Organize::CycleDragAxis)=>self.organizer.drag_axis.label(),
     OrganizerAction(Organize::ResetDrag) if self.organizer.drag_reset.can_undo(self.organizer.drag_preferences())=>b"UNDO RESET".as_slice(),
     OrganizerAction(Organize::Close) if self.tour_organizer_return=>b"TO TOUR".as_slice(),
     OrganizerAction(Organize::Return) if self.organizer.page==Some(OrganizerPage::Visibility)&&self.tour_organizer_return&&self.help_course.lesson()==12=>b"TO TOUR".as_slice(),
     OrganizerAction(Organize::Return) if self.organizer.page==Some(OrganizerPage::FocusMode)&&self.focus_from_status.is_some()=>b"TO STATUS".as_slice(),
     OrganizerAction(Organize::ForgetFocus) if self.organizer.focus_layout.has_review()=>b"CANCEL REVIEW".as_slice(),
     OrganizerAction(Organize::Return) if self.organizer.page==Some(OrganizerPage::Home)&&self.organizer.diagnostic_origin.is_some()=>match self.organizer.diagnostic_origin{
      Some(SettingsPage::LayoutGaps)=>b"BACK GAPS".as_slice(),
      Some(SettingsPage::DisplayTools(display_tools::Page::OverlapDetails))=>b"BACK OVERLAP".as_slice(),
      Some(SettingsPage::DisplayTools(display_tools::Page::WorkspaceUsage))=>b"BACK USAGE".as_slice(),
      _=>b"BACK DETAILS".as_slice(),
     },
     LauncherAction::FavoriteToggle if self.command_preview().is_some_and(|c|self.favorite_commands.contains(&Some(c)))=>b"UNFAVORITE".as_slice(),
     LauncherAction::FavoriteToggle if self.favorite_commands[3].is_some()=>b"LIST FULL".as_slice(),
     LauncherAction::FavoriteUndo if self.favorite_undo.is_none()=>b"NO UNDO".as_slice(),
     LauncherAction::CalculatorHistory(desktop_calculator::HistoryAction::Division) if matches!(self.settings,Some(SettingsPage::CalculatorHistory(desktop_calculator::HistoryPage::Detail(slot))) if self.calculator.review_remainder(slot))=>b"EXACT REM".as_slice(),
     LauncherAction::CommandReviewToggle if self.command_palette().is_some_and(ActionPalette::review_mode)=>b"DIRECT".as_slice(),
     LauncherAction::CommandReviewOpen if self.command_preview().is_some_and(|p|p.category==b"APP")=>b"OPEN APP".as_slice(),
     _=>label,
    };
    #[cfg(not(feature="slint-about"))]
    let query_label=if let LauncherAction::QuerySlot(slot)=action{self.query_history.item(slot)}else{None};
    let label:&[u8]=if let Some(command)=indexed{command.label}
    else if let LauncherAction::CommandRefine(a)=action{self.command_palette().map_or(label,|p|p.label(a))}
    else if active{selected}else if !enabled{
     match action{WindowLayout=>b"TILE UNAVAILABLE",CenterWindow=>b"RESTORE BEFORE CENTERING",
      Setting(aids::UNDO_READING)=>b"NO UNDO",
      Setting(code) if code>=ACCESS_TOOLS=>b"NO PRESET TO UNDO",_=>label}
    }else{label};
    #[cfg(not(feature="slint-about"))]
    let label=query_label.as_ref().map_or(label,|entry|entry.query());
    #[cfg(not(feature="slint-about"))]
    let history_label=match action{
     LauncherAction::CalculatorHistory(desktop_calculator::HistoryAction::Select(slot))=>self.calculator.history_label(slot),
     LauncherAction::DecimalHistory(desktop_decimal_calculator::HistoryAction::Select(slot))=>self.decimal_calculator.history_label(slot),
     _=>None,
    };
    #[cfg(not(feature="slint-about"))]
    let label=history_label.as_ref().map_or(label,|(bytes,n)|&bytes[..*n]);
    let foreground_button=active||matches!(action,Setting(ACCESS_TOOLS));
    r.fill(left,h-bottom,width,rows,if foreground_button{button}else if !enabled{shell}else if aid(aids::SEPARATE_ROWS)&&slot%2==1{unfocused}else{title});
    #[cfg(not(feature="slint-about"))]
    if matches!(action,LauncherAction::Studio(StudioAction::Contrast|StudioAction::AppliedHistory)|OrganizerAction(Organize::Page(OrganizerPage::PlacementMap|OrganizerPage::SavedMap|OrganizerPage::PairMap))|LauncherAction::UtilityHub|LauncherAction::Capacity(desktop_capacity::Key::CalculatorReview|desktop_capacity::Key::BlockOpen|desktop_capacity::Key::BlockFit)|LauncherAction::CalculatorHistory(desktop_calculator::HistoryAction::Open|desktop_calculator::HistoryAction::MemoryUndo|desktop_calculator::HistoryAction::MemoryRedo|desktop_calculator::HistoryAction::MemoryHistory|desktop_calculator::HistoryAction::Replay)|LauncherAction::Converter(desktop_converter::Key::Delete|desktop_converter::Key::Clear|desktop_converter::Key::BitOps)|LauncherAction::Calculator(desktop_calculator::Key::ClearEntry|desktop_calculator::Key::CancelOp)|LauncherAction::DecimalMode(true)|LauncherAction::DecimalHistory(desktop_decimal_calculator::HistoryAction::TransformOpen|desktop_decimal_calculator::HistoryAction::Remove)){
     // The compact title-band history action is a visible button, not a label.
     r.fill(left,h-bottom,width,1,line);
     r.fill(left,h-bottom+rows-1,width,1,line);
     r.fill(left,h-bottom+1,1,rows-2,line);
     r.fill(left+width-1,h-bottom+1,1,rows-2,line);
    }
    let label_ink=if foreground_button{white}else{ink};
    // Dedicated swatches, Studio samples, and command categories reserve their own glyph areas.
    let large=self.access_tools.large_labels()&&(self.studio.is_none()||large_accent)&&indexed.is_none()&&!matches!(action,Theme(_)|LauncherAction::CommandRefine(_));
    #[cfg(not(feature="slint-about"))]
    let lesson=if let LauncherAction::Help(help::Action::Lesson(slot))=action{Some(slot)}else{None};
    let normal_top=h-bottom+if rows>=30{9}else{if rows<=18{1}else if rows==22{4}else{5}};
    #[cfg(not(feature="slint-about"))]
    let utility_control=matches!(self.settings,Some(SettingsPage::Calculator|SettingsPage::DecimalCalculator|SettingsPage::DecimalHistory(_)|SettingsPage::CalculatorHistory(_)|SettingsPage::Converter|SettingsPage::Capacity));
    #[cfg(not(feature="slint-about"))]
    if self.access_tools.large_labels()&&matches!(action,LauncherAction::RecentSlot(_)|LauncherAction::FavoriteSlot(_)){
     // Reserve the existing APP/VIEW category column and row hit areas.
     dock_quick::fitted_label(&mut r,left+10,h-bottom+(rows-21)/2,width-if hindi_command.is_some(){142}else{80},label,true,label_ink);
    }else if (matches!(action,SettingsBack)&&self.settings.is_some()&&self.settings==self.tour_settings_return)
     ||(matches!(action,SearchBack)&&self.tour_search_return&&self.command_palette().is_none()){
     dock_quick::fitted_label(&mut r,left+10,if large{h-bottom+(rows-21)/2}else{normal_top},width-20,label,large,label_ink);
    }else if large_accent||utility_control||large_session||large_about||large_focus||matches!(action,LauncherAction::FavoriteOrder|LauncherAction::FavoriteOrderBack|LauncherAction::FavoriteOrderUndo|LauncherAction::FavoriteShift(_))||(large&&matches!(self.settings,Some(SettingsPage::DisplayTools(_)|SettingsPage::Guide(help::Page::Start|help::Page::KeyGuide(_)|help::Page::Status|help::Page::Access|help::Page::AccessDetail|help::Page::HindiPilot|help::Page::Course|help::Page::CourseReset|help::Page::CourseIndex(_))))){
     // A 22-row button cannot fit 21px text plus both focus edges.
     // Keep the complete normal-height label there. On taller controls
     // retain enlarged height and use the dock's shared condensed spacing
     // when the full label would otherwise be clipped inside the inset.
     let tall=large&&rows>=24;
     let usable=if matches!(action,LauncherAction::Studio(StudioAction::AccentPick(_))){width-32}else{if lesson.is_some(){252}else{width-20}};
     dock_quick::fitted_label(&mut r,left+10,if tall{h-bottom+(rows-21)/2}else{normal_top},usable,label,tall,label_ink);
    }else if large{
     desktop_accessibility_extra::label(&mut r,left+10,h-bottom+(rows-21)/2,if lesson.is_some(){252}else{width-20},label,label_ink);
    }else{r.text(left+10,normal_top,label,label_ink);}
    #[cfg(feature="slint-about")]
    if large{desktop_accessibility_extra::label(&mut r,left+10,h-bottom+(rows-21)/2,width-20,label,label_ink);}
    else{r.text(left+10,normal_top,label,label_ink);}
    #[cfg(not(feature="slint-about"))]
    if let Some(slot)=lesson{
     r.text(300,h-bottom+5,self.help_course.read_label(slot),label_ink);
    }
    // About footers and the refine grid already reserve their label bands.
    #[cfg(not(feature="slint-about"))]
    let reserved=(matches!(action,Settings(SettingsPage::Home|SettingsPage::About))&&matches!(self.settings,Some(SettingsPage::About|SettingsPage::AboutScope|SettingsPage::AboutSupport)))
        ||matches!(action,LauncherAction::CommandRefine(_))
        ||mode==1&&self.hindi_label_preview&&matches!(action,LauncherAction::Notes)
        ||hindi_command.is_some();
    #[cfg(not(feature="slint-about"))]
    if enabled&&!large&&!reserved&&lesson.is_none()&&rows>=22&&!(self.access_tools.large_labels()&&matches!(action,LauncherAction::RecentSlot(_)|LauncherAction::FavoriteSlot(_))){
     let right=left+width-if indexed.is_some(){68}else{8};
     if let (Some(ix),Some(icon))=(icons::trailing(left+10,label.len(),right),
          icons::choice(action,indexed.map(|command|command.target))){
      icons::draw(&mut r,ix,h-bottom+(rows-12)/2,icon,label_ink);
     }
    }
    #[cfg(not(feature="slint-about"))]
    if self.settings==Some(SettingsPage::Guide(help::Page::HindiPilot))&&matches!(action,Focus(1)|Settings(SettingsPage::Home)){
     let settings=matches!(action,Settings(SettingsPage::Home));let large=self.access_tools.large_labels();
     help::draw_hindi_label(&mut r,if settings{205}else{160},h-bottom,rows,if settings{help::HindiLabel::Settings}else{help::HindiLabel::Files},large,label_ink);
    }
    #[cfg(not(feature="slint-about"))]
    if (mode==1&&self.hindi_label_preview)||hindi_search{
     let sample=match action{
      Focus(1)=>Some((210,help::HindiLabel::Files)),
      Focus(2)=>Some((240,help::HindiLabel::Terminal)),
      LauncherAction::Notes=>Some((302,help::HindiLabel::Notes)),
      _=>None,
     };
     if let Some((x,label))=sample{
      // Packed Search rows keep the same English identity and hitbox.
      // Use the established short Hindi raster on a 24px result row;
      // reserve a distinct lane before the existing trailing icon.
      help::draw_hindi_label(&mut r,if hindi_search{left+width-90}else{x},h-bottom,rows,label,
          self.access_tools.large_labels()&&(!hindi_search||rows>=27),label_ink);
     }
    }
    #[cfg(not(feature="slint-about"))]
    if let Some(label)=hindi_command{
     // Command rows retain their full English OPEN label and APP category.
     // The shaped sample owns the separate middle lane, never a hit target.
     help::draw_hindi_label(&mut r,left+width-132,h-bottom,rows,label,self.access_tools.large_labels()&&rows>=27,label_ink);
    }
    if let Some(command)=indexed{
     r.text(left+width-62,h-bottom+5,command.category,ink);
    }
    #[cfg(not(feature="slint-about"))]
    if let LauncherAction::Studio(StudioAction::AccentPick(index))=action{
     if let Some(sample)=appearance_studio::accent_color(index){
      r.fill(left+width-18,h-bottom+6,12,12,label_ink);
      r.fill(left+width-17,h-bottom+7,10,10,rgb(sample));
     }
    }
    if let Theme(theme)=action{
     let palette=theme.palette();
     for (index,sample) in [palette.top,palette.shell,palette.button].into_iter().enumerate(){
      let x=left+width-36+10*index as i32;
      r.fill(x,h-bottom+11,8,10,if active{white}else{ink});
      r.fill(x+1,h-bottom+12,6,8,rgb(sample));
     }
    }
    #[cfg(not(feature="slint-about"))]
    if enabled&&self.launcher_focus!=Some(slot)&&!self.down&&!self.recovery_release
       &&self.session.is_none()&&launcher_hit((left,bottom,width,rows),self.frame.pointer_x,self.frame.pointer_y,height){
     // Released pointer location is only a visual cue in the unused
     // left gutter. It never changes focus, selection, or action authority.
     let cue=if self.access_tools.cool(){color(105,216,255)}else{accent};
     r.fill(left+2,h-bottom+2,3,rows-4,cue);
    }
    if self.launcher_focus==Some(slot){
     // Paired light and dark bands keep focus visible on both light and dark choices.
     let cue=if self.access_tools.cool(){color(105,216,255)}else{accent};
     #[cfg(not(feature="slint-about"))]
     let lesson_row=lesson.is_some()||matches!(action,LauncherAction::RecentSlot(_)|LauncherAction::FavoriteSlot(_))&&self.access_tools.large_labels()||matches!(action,LauncherAction::FavoriteOrder|LauncherAction::FavoriteOrderBack|LauncherAction::FavoriteOrderUndo|LauncherAction::FavoriteShift(_))||matches!(self.settings,Some(SettingsPage::Guide(help::Page::KeyGuide(_)|help::Page::Status|help::Page::Access|help::Page::AccessDetail)))||matches!(action,LauncherAction::Studio(_))&&large_accent||matches!(action,LauncherAction::Studio(StudioAction::Contrast|StudioAction::ContrastRole(_)|StudioAction::ContrastSummary|StudioAction::ContrastSummaryBack|StudioAction::ContrastDelta|StudioAction::ContrastDeltaBack|StudioAction::ContrastLowest(_)|StudioAction::ContrastBack|StudioAction::ContrastDetailBack|StudioAction::ContrastStep(_)|StudioAction::AccentGallery|StudioAction::AccentPick(_)|StudioAction::AccentUse|StudioAction::AccentCancel|StudioAction::AccentInfo|StudioAction::AccentInfoBack|StudioAction::StyleHistory|StudioAction::StyleHistoryBack|StudioAction::StyleUndo|StudioAction::StyleRedo|StudioAction::StyleCompare|StudioAction::StyleCompareBack|StudioAction::AppliedHistory|StudioAction::AppliedHistoryBack|StudioAction::AppliedUndo|StudioAction::AppliedRedo|StudioAction::AppliedPreview))||matches!(action,LauncherAction::Help(help::Action::IndexOpen|help::Action::IndexPage(..)|help::Action::IndexBack))||matches!(self.settings,Some(SettingsPage::Calculator|SettingsPage::DecimalCalculator|SettingsPage::DecimalHistory(_)|SettingsPage::CalculatorHistory(_)|SettingsPage::Converter|SettingsPage::Capacity|SettingsPage::DisplayTools(_)));
     #[cfg(feature="slint-about")]
     let lesson_row=false;
     if matches!(action,LauncherAction::CommandRefine(_))||lesson_row&&!self.access_tools.outline_focus(){
      r.fill(left,h-bottom+rows-2,width,2,cue);
     }else if self.access_tools.outline_focus(){
      let top=h-bottom;
      r.fill(left,top,width,1,cue);
      r.fill(left,top+rows-2,width,2,cue);
      r.fill(left,top+1,2,rows-3,color(16,19,28));
      r.fill(left+1,top+1,1,rows-3,cue);
      r.fill(left+width-2,top+1,2,rows-3,color(16,19,28));
      r.fill(left+width-1,top+1,1,rows-3,cue);
     }else if self.access_tools.large_labels()&&self.studio.is_none()&&indexed.is_none()&&!matches!(action,Theme(_)|LauncherAction::CommandRefine(_)){
      r.fill(left,h-bottom+rows-2,width,2,cue);
     }else{
      let band=if self.access&STRONG_FOCUS!=0{5}else{3};
      r.fill(left,h-bottom,width,band,cue);
      r.fill(left,h-bottom+band,width,2,color(16,19,28));
     }
    }
   }
   let hint:&[u8]=match mode{1=>b"J SESSION  TAB  ENTER",2=>b"TYPE TAB ENTER BACKSPACE",4=>b"TAB  ENTER  A TO CLOSE",_=>b"TAB ARROWS  ENTER SELECT"};
   #[cfg(not(feature="slint-about"))]
   let help_owns_footer=matches!(self.settings,Some(SettingsPage::Guide(help::Page::Status|help::Page::Access|help::Page::AccessDetail|help::Page::Start|help::Page::HindiPilot)))||(matches!(self.settings,Some(SettingsPage::Guide(help::Page::KeyGuide(_)|help::Page::Course|help::Page::CourseReset)))&&self.access_tools.large_labels());
   #[cfg(feature="slint-about")]
   let help_owns_footer=false;
   let access_page=self.appearance_entry_theme.is_none()&&self.settings==Some(SettingsPage::Accessibility);
   #[cfg(not(feature="slint-about"))]
   let tour_index=matches!(self.settings,Some(SettingsPage::Guide(help::Page::CourseIndex(_))|SettingsPage::Calculator|SettingsPage::DecimalCalculator|SettingsPage::DecimalHistory(_)|SettingsPage::CalculatorHistory(_)|SettingsPage::Converter|SettingsPage::Capacity|SettingsPage::Utilities));
   #[cfg(feature="slint-about")]
   let tour_index=false;
   if self.session.is_some(){
    #[cfg(not(feature="slint-about"))]
    if large_session{dock_quick::fitted_label(&mut r,42,h-65,308,b"A CLOSE  BS BACK",true,ink);}
    if !large_session{r.text(42,h-65,b"A CLOSE  BS BACK",ink);}
   }
   else if mode==1{
    let (x,y,w,rows)=SESSION_ENTRY;
    r.fill(x,h-y,w,rows,title);
    r.text(x+10,h-y+5,b"J SESSION CONTROLS",ink);
   }else if let Some(palette)=self.command_palette(){
    #[cfg(not(feature="slint-about"))]
    if palette.preview().is_some(){r.text(42,h-62,b"TAB ENTER",ink);}
    else if self.recent_restore_review(){/* The review body explains session-only recovery. */}
    else if self.recent_open()&&self.recent_removal.is_some()&&!self.recent_clear(){r.text(42,h-281,b"SESSION ONLY",ink);}
    else if self.recent_open()||self.query_open()||self.favorite_open(){r.text(42,h-62,b"SESSION ONLY",ink);}
    else if (h-62..h-48).contains(&r.y){
     let rule=self.launcher_focus.and_then(|i|self.launcher_choices().get(i)).and_then(|choice|
      if let LauncherAction::CommandRefine(action)=choice.1{Some(action)}else{None});
     if let Some(preview)=rule.and_then(|rule|palette.next_rule_preview(rule)){
      r.text(42,h-62,&preview,ink);
     }else{r.text(42,h-62,&palette.page_status(),ink);}
    }
    #[cfg(feature="slint-about")]
    r.text(42,h-62,&palette.page_status(),ink);
   }else if !access_page&&!tour_index&&self.appearance_entry_theme.is_none()
      &&!help_owns_footer
      &&!self.app_search.as_ref().is_some_and(|s|{
       #[cfg(not(feature="slint-about"))]
       {s.shows_notes()&&s.app_count()==3}
       #[cfg(feature="slint-about")]
       {s.shows_notes()}
      })
      &&!matches!(self.settings,Some(SettingsPage::Guide(help::Page::Course)
         |SettingsPage::About|SettingsPage::AboutScope|SettingsPage::AboutSupport)){
    // About pages use this band for their keyboard-focusable Back row.
    #[cfg(not(feature="slint-about"))]
    if self.settings==Some(SettingsPage::DisplayTools(display_tools::Page::Home)){
     // Display Presets occupies the former footer row. Keep the navigation
     // hint in the unused 18px band between live status and the first tool.
     r.text(42,h-213,b"TAB ENTER  A CLOSE",ink);
    }else if matches!(self.organizer.page,Some(OrganizerPage::PlacementPreview|OrganizerPage::PlacementMap|OrganizerPage::SavedMap|OrganizerPage::PairFit|OrganizerPage::PairMap)){
     r.text(42,h-62,b"TAB ENTER  A CLOSE",ink);
    }else if matches!(self.organizer.page,Some(OrganizerPage::Home|OrganizerPage::Visibility|OrganizerPage::Precision|OrganizerPage::DragSettings)){
     // Home has three bottom-row controls. Keep the footer between
     // live status and that row; enlarged 21px labels must not share it.
     r.text(42,h-108,hint,ink);
    }else if self.organizer.page==Some(OrganizerPage::Review){
     // Two selective Apply controls occupy the former footer band.
     r.text(426,h-77,b"TAB ENTER",ink);
     r.text(426,h-62,b"A CLOSE",ink);
    }else if let Some(search)=&self.app_search{
     let hint=match search.app_count(){0 if search.offer_view_search()=>b"TAB ENTER FIND VIEWS".as_slice(),0=>b"EDIT OR CLEAR QUERY".as_slice(),1=>b"ENTER OPEN RESULT",_=>b"TAB SELECT  ENTER OPEN"};
     r.text(42,h-65,hint,ink);
    }else{r.text(42,h-65,hint,ink);}
    #[cfg(feature="slint-about")]
    r.text(42,h-65,hint,ink);
   }
   }
  }
  if let Some(menu)=self.dock_quick{
   let p=dock_quick::panel(width,height);
   if !cull||(p.y..p.y+p.h).contains(&i32::from(y)){
   #[cfg(not(feature="slint-about"))]
   let quick_large=self.access_tools.large_labels();
   #[cfg(not(feature="slint-about"))]
   let quick_focus=|row:&mut SceneRow<'_>,q:dock_quick::Rect,large:bool,lower:bool|{
    dock_quick::focus_cue(row,q,self.access_tools.outline_focus(),self.access&STRONG_FOCUS!=0,large,lower,
     if self.access_tools.cool(){color(105,216,255)}else{accent},color(16,19,28));
   };
   r.fill(p.x,p.y,p.w,p.h,line);
   r.fill(p.x+1,p.y+1,p.w-2,p.h-2,shell);
   if self.dock_pins.open{
    let pins=self.dock_pins;
    let heading:&[u8]=match pins.editor{Some(0)=>b"EDIT LEFT PIN",Some(_)=>b"EDIT RIGHT PIN",None=>b"DOCK PINS"};
    #[cfg(not(feature="slint-about"))]
    let heading:&[u8]=pins.pair_heading().unwrap_or(heading);
    r.text(p.x+9,p.y+6,heading,ink);
    #[cfg(not(feature="slint-about"))]
    if pins.editor.is_some(){
     if let Some(ix)=icons::trailing(p.x+9,heading.len(),p.x+p.w-8){
      icons::draw(&mut r,ix,p.y+7,Icon::Pin,ink);
     }
    }
    #[cfg(not(feature="slint-about"))]
    if let Some(next)=pins.proposed_pair(){
     // Read-only current/projected shortcut slots, using the existing
     // label renderer and the same two committed values as Apply.
     for (x,side,current,candidate) in [
      (p.x+9,b"LEFT NOW".as_slice(),pins.values[0],next[0]),
      (p.x+154,b"RIGHT NOW".as_slice(),pins.values[1],next[1]),
     ]{
      r.text(x,p.y+28,side,ink);
      dock_quick::fitted_label(&mut r,x,p.y+46,139,current.label(),quick_large,ink);
      r.text(x,p.y+76,b"NEXT",ink);
      dock_quick::fitted_label(&mut r,x,p.y+96,139,candidate.label(),quick_large,ink);
     }
     dock_quick::fitted_label(&mut r,p.x+9,p.y+174,p.w-18,b"NO APP OPENED",quick_large,ink);
    }else if let Some(_i)=pins.editor{
     r.text(p.x+9,p.y+32,b"PREVIEW",ink);
     r.text(p.x+105,p.y+32,pins.draft().label(),ink);
    }else{r.text(p.x+9,p.y+28,b"SESSION ONLY",ink);}
    #[cfg(feature="slint-about")]
    if let Some(slot)=pins.editor{
     r.text(p.x+9,p.y+32,pins.values[slot].label(),ink);
    }else{
     r.text(p.x+9,p.y+28,b"SESSION ONLY",ink);
    }
    for i in 0..pins.count(){
     let q=pins.rect(p,i);
     let enabled=pins.enabled(i);
     let hovered=q.hit(self.frame.pointer_x,self.frame.pointer_y);
     r.fill(q.x,q.y,q.w,q.h,if !enabled{shell}else if hovered{button}else{title});
     #[cfg(feature="slint-about")]
     r.text(q.x+4,q.y+5,pins.label(i),if enabled&&hovered{white}else{ink});
     #[cfg(not(feature="slint-about"))]
     {
      // Header Redo and Swap remain compact in their 23px slots.
      dock_quick::row_label(&mut r,q,4,pins.label(i),quick_large&&!(i==8||i==9),if enabled&&hovered{white}else{ink});
     }
     if i==pins.focus&&enabled{
      #[cfg(feature="slint-about")]
      r.fill(q.x,q.y+q.h-2,q.w,2,accent);
      #[cfg(not(feature="slint-about"))]
      quick_focus(&mut r,q,quick_large&&!(i==8||i==9),true);
     }
    }
   }else{
   r.text(p.x+9,p.y+6,b"DOCK QUICK ACTIONS",ink);
   let entry=dock_quick::pin_entry(p);
   r.fill(entry.x,entry.y,entry.w,entry.h,button);
   r.text(entry.x+5,entry.y+4,b"PINS",white);
   if menu.focus==dock_quick::PIN_ENTRY{
    #[cfg(feature="slint-about")]
    r.fill(entry.x,entry.y+entry.h-2,entry.w,2,accent);
    #[cfg(not(feature="slint-about"))]
    quick_focus(&mut r,entry,false,true);
   }
   for (i,&(label,tab)) in dock_quick::TABS.iter().enumerate(){
    let q=dock_quick::cell(p,i);let active=tab==menu.category;
    r.fill(q.x,q.y,q.w,q.h,if active{button}else{title});
    r.text(q.x+3,q.y+5,label,if active{white}else{ink});
    if i==menu.focus{
     #[cfg(feature="slint-about")]
     r.fill(q.x,q.y,q.w,3,accent);
     #[cfg(not(feature="slint-about"))]
     quick_focus(&mut r,q,false,false);
    }
   }
   for (slot,&(label,action)) in menu.category.items().iter().enumerate(){
    let i=slot+dock_quick::TABS.len();
    let q=dock_quick::cell(p,i);
    let enabled=self.quick_enabled(action);
    let hover=q.hit(self.frame.pointer_x,self.frame.pointer_y);
    let label:&[u8]=match action{
     dock_quick::Action::Tile if self.floating.is_some()=>b"RESTORE POSITIONS",
     dock_quick::Action::Tile if !enabled=>b"TILING UNAVAILABLE",
     dock_quick::Action::Place(..) if !enabled=>b"RESTORE BEFORE MOVING",
     dock_quick::Action::Minimize if !enabled=>b"TERMINAL IS MINIMIZED",
     dock_quick::Action::Focus(2) if self.frame.windows[1].minimized=>b"RESTORE TERMINAL",
     _=>label,
    };
    r.fill(q.x,q.y,q.w,q.h,if !enabled{shell}else if hover{button}else{title});
    let cue_ink=if hover&&enabled{white}else{ink};
    #[cfg(feature="slint-about")]
    r.text(q.x+6,q.y+5,label,cue_ink);
    #[cfg(not(feature="slint-about"))]
    dock_quick::row_label(&mut r,q,6,label,quick_large,cue_ink);
    #[cfg(not(feature="slint-about"))]
    if enabled&&!quick_large{
     if let Some(ix)=icons::trailing(q.x+6,label.len(),q.x+q.w-6){
      icons::draw(&mut r,ix,q.y+6,icons::quick(action,self.frame.windows[1].minimized,self.floating.is_some()),cue_ink);
     }
    }
    if i==menu.focus&&enabled{
     #[cfg(feature="slint-about")]
     r.fill(q.x,q.y,q.w,3,accent);
     #[cfg(not(feature="slint-about"))]
     quick_focus(&mut r,q,quick_large,false);
    }
   }
   }
   }
  }
  let (px,py)=(i32::from(self.frame.pointer_x),i32::from(self.frame.pointer_y));
  // A light/dark outline remains readable on both app content and dark chrome.
  // Clipping belongs to the same scanline writer; the pointer hit point is unchanged.
  let outline=color(16,19,28);
  let mono=self.access&MONO_POINTER!=0;
  let large=self.access&WIDE_POINTER!=0;
  let cue=if self.access_tools.cool(){color(105,216,255)}else{accent};
  self.access_tools.pointer_aids(&mut r,px,py,h,outline,if mono{white}else{cue});
  if !self.access_tools.pointer_shape(&mut r,px,py,outline,white,cue,large,mono){
   let extra=self.access_tools.extra_size().max(if large{5}else{0});
   r.fill(px-3,py-10-extra,7,21+2*extra,outline);
   r.fill(px-10-extra,py-3,21+2*extra,7,outline);
   r.fill(px-2,py-9-extra,5,19+2*extra,white);
   r.fill(px-9-extra,py-2,19+2*extra,5,white);
   if !mono{
    r.fill(px-1,py-8-extra,3,17+2*extra,button);
    r.fill(px-8-extra,py-1,17+2*extra,3,cue);
   }
   r.fill(px-1,py-1,3,3,white);
  }
  self.access_tools.pinpoint(&mut r,px,py,white,outline);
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
 #[cfg(not(feature="slint-about"))]
 fn rounded(&mut self,x:i32,y:i32,width:i32,height:i32,insets:&[i32],color:u32){
  let offset=self.y-y;
  if offset<0||offset>=height||width<=0{return;}
  let edge=offset.min(height-1-offset) as usize;
  let inset=insets.get(edge).copied().unwrap_or(0).min(width/2);
  self.fill(x+inset,self.y,width-2*inset,1,color);
 }
 // The normal native dock keeps its original full hit rectangles.
 // High Contrast and the explicit focus/box aids retain square tiles.
 fn dock_tile(&mut self,x:i32,y:i32,width:i32,height:i32,color:u32,soft:bool){
  #[cfg(not(feature="slint-about"))] if soft{
   self.rounded(x,y,width,height,&[2,1,0,0],color);return;
  }
  let _=soft;self.fill(x,y,width,height,color);
 }
 fn dock_indicator(&mut self,x:i32,top:i32,width:i32,color:u32,soft:bool){
  if soft{
   self.fill(x+1,top,width-2,1,color);
   self.fill(x+2,top+1,width-4,1,color);
  }else{self.fill(x,top,width,2,color);}
 }
 fn text(&mut self,x:i32,y:i32,bytes:&[u8],color:u32){
  let dy=self.y-y;if !(0..14).contains(&dy){return;}
  #[cfg(not(feature="slint-about"))]
  {
   // Clip once for the common entirely visible label; each cell is
   // exactly 12 pixels, with the last two left untouched as spacing.
   let len=bytes.len().min(36);
   if x>=0&&i64::from(x)+(len as i64)*12<=self.pixels.len() as i64{
    let start=x as usize;
    for (&ch,cell) in bytes[..len].iter().zip(self.pixels[start..start+len*12].chunks_exact_mut(12)){
     let bits=font::glyph(ch)[dy as usize/2];
     if bits&16!=0{cell[0..2].fill(color);}
     if bits&8!=0{cell[2..4].fill(color);}
     if bits&4!=0{cell[4..6].fill(color);}
     if bits&2!=0{cell[6..8].fill(color);}
     if bits&1!=0{cell[8..10].fill(color);}
    }
    return;
   }
  }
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
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn native_apps_search_uses_shared_app_aliases_and_exact_visible_count(){
  let mut q=AppSearch::default();
  assert_eq!(q.count_label(),*b"3 APPS");
  for (query,want) in [(b"browse".as_slice(),[true,false,false]),(b"console",[false,true,false]),
                       (b"journal",[false,false,true]),(b"note editor",[false,false,true]),
                       (b"file folder",[true,false,false]),(b"open",[true,true,true]),
                       (b"view contrast",[false,false,false]),(b"journal xyz",[false,false,false])]{
   q.key(0);for &key in query{q.key(key);}
   assert_eq!(q.visible_apps(),want,"query {:?}",query);
   assert_eq!(q.app_count(),want.iter().filter(|&&value|value).count() as u8);
  }
  q.key(0);for &key in b"journal"{q.key(key);}
  assert_eq!(q.count_label(),*b"1 APP ");
  q.key(b'x');assert_eq!(q.count_label(),*b"0 APPS");
  q.key(8);assert_eq!(q.count_label(),*b"1 APP ");
 }
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn rejected_native_app_query_never_exposes_truncated_results_even_after_clear_recovery(){
  let mut q=AppSearch::default();for &key in b"journal         "{q.key(key);}
  assert_eq!(q.visible_apps(),[false,false,true]);q.key(b'x');assert!(q.rejected);assert_eq!(q.count_label(),*b"0 APPS");
  assert!(!q.offer_view_search());q.cursor=3;q.key(b'y');assert_eq!(q.cursor,3);assert_eq!(q.query(),b"JOURNAL         ");
  q.clear_or_restore_query();assert!(!q.rejected);assert_eq!(q.count_label(),*b"3 APPS");
  q.clear_or_restore_query();assert!(q.rejected);assert_eq!(q.count_label(),*b"0 APPS");assert_eq!(q.cursor,3);
  q.key(8);assert!(!q.rejected);assert_eq!(q.query(),b"JOURNAL         ");assert_eq!(q.visible_apps(),[false,false,true]);
  q.key(0);for &key in b"journal         x"{q.key(key);}q.recover_edit();assert!(!q.rejected);assert_eq!(q.query().len(),15);
  q.recover_edit();assert!(q.rejected);assert_eq!(q.count_label(),*b"0 APPS");q.key(0);assert_eq!(q.count_label(),*b"3 APPS");
 }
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
#[path="shell_action_palette_tests.rs"]
mod shell_action_palette_tests;

#[cfg(test)]
#[path="desktop_window_organizer_tests.rs"]
mod organizer_tests;

#[cfg(test)]
#[path="desktop_theme_token_tests.rs"]
mod desktop_theme_token_tests;

#[cfg(test)]
mod compact_choice_geometry_tests{
 use super::*;
 #[test]
 fn packed_static_rectangles_preserve_signed_expansion_and_exact_hit_edges(){
  assert_eq!(core::mem::size_of::<ChoiceRect>(),8);
  assert!(core::mem::size_of::<LauncherChoice>()<core::mem::size_of::<(LauncherRect,LauncherAction,&[u8],&[u8])>());
  assert_eq!(expand_choice_rect((i16::MIN,i16::MAX,0,1)),(-32768,32767,0,1));
  // Independent half-open edge oracle on real tables, including compact
  // header rows and the full-width organizer panel.
  for height in [480u16,800]{
   for choices in [SEARCH_VIEW,COMMAND_VIEW,APPS_VIEW,&ORGANIZER_HOME[..],&SETTINGS_HOME[..],&APPEARANCE_VIEW[..]]{
    for &(packed,_,_,_) in choices{
     let (left,bottom,width,rows)=packed;
     assert!(left>=0&&bottom>0&&width>0&&rows>0);
     let rect=expand_choice_rect(packed);
     let (x,y)=(i32::from(left),i32::from(height)-i32::from(bottom));
     let (w,h)=(i32::from(width),i32::from(rows));
     for px in [x-1,x,x+w-1,x+w]{for py in [y-1,y,y+h-1,y+h]{
      if let (Ok(px),Ok(py))=(u16::try_from(px),u16::try_from(py)){
       let inside=i32::from(px)>=x&&i32::from(px)<x+w&&i32::from(py)>=y&&i32::from(py)<y+h;
       assert_eq!(launcher_hit(rect,px,py,height),inside);
      }
     }}
    }
   }
  }
 }
}
