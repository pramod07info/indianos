//! Exercise native Window Organizer controls through the same wire as PID1.
use super::{DesktopFrame, Manager, Organize, OrganizerPage, WindowFrame, WindowOrganizer};

fn fixture(width:u16,height:u16)->DesktopFrame{
 DesktopFrame{width,height,front:1,launcher:false,pointer_x:400,pointer_y:200,windows:[
  WindowFrame{x:45,y:75,width:300,height:214,minimized:false},
  WindowFrame{x:240,y:145,width:340,height:242,minimized:false},
 ]}
}
fn pointer(m:&mut Manager,x:u16,y:u16,down:bool){
 let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();
 assert!(m.control(&[b'M',xl,xh,yl,yh,u8::from(down)]).is_some());
}
fn click(m:&mut Manager,x:u16,y:u16){pointer(m,x,y,true);pointer(m,x,y,false);}
fn state(m:&Manager)->DesktopFrame{DesktopFrame::parse(&m.wire()).unwrap()}
fn positions(m:&Manager)->[(u16,u16);2]{WindowOrganizer::positions(&state(m))}

#[test]
fn organizer_eight_positions_clamp_to_workspace_and_keep_client_extents(){
 let mut m=Manager::new(&fixture(640,480).wire()).unwrap();
 click(&mut m,602,455);assert_eq!(m.launcher_mode(),4);
 click(&mut m,260,225); // Target Terminal, without focusing it.
 assert_eq!(m.front(),1);
 click(&mut m,449,225);
 for ((x,y),(wx,wy)) in [
  ((55,225),(0,48)),((255,225),(150,48)),((445,225),(300,48)),
  ((55,262),(0,122)),((445,262),(300,122)),((55,299),(0,196)),
  ((255,299),(150,196)),((445,299),(300,196)),
 ]{
  click(&mut m,x,y);
  let after=state(&m);
  assert_eq!((after.windows[1].x,after.windows[1].y),(wx,wy));
  assert_eq!((after.windows[1].width,after.windows[1].height),(340,242));
  assert_eq!((after.windows[0].x,after.windows[0].y,after.front),(45,75,1));
 }
}

#[test]
fn organizer_history_save_apply_forget_and_external_move_invalidation(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let baseline=positions(&m);
 click(&mut m,602,575);
 click(&mut m,445,383); // Memory
 click(&mut m,60,345);  // Save
 assert_eq!(m.organizer.saved,Some(baseline));
 click(&mut m,445,383); // Back
 click(&mut m,55,383); // Swap
 let swapped=positions(&m);
 assert_eq!(swapped,[baseline[1],baseline[0]]);
 click(&mut m,445,383);
 click(&mut m,55,383); // Undo
 assert_eq!(positions(&m),baseline);
 click(&mut m,255,383); // Redo
 assert_eq!(positions(&m),swapped);
 click(&mut m,255,345); // Apply
 assert_eq!(positions(&m),baseline);
 click(&mut m,445,345); // Forget
 assert_eq!(m.organizer.saved,None);
 click(&mut m,255,345); // Disabled
 assert_eq!(positions(&m),baseline);
 click(&mut m,602,575); // Close
 m.control(b"Kh").unwrap();
 let external=positions(&m);
 click(&mut m,602,575);
 assert_eq!(m.organizer.undo,None);
 click(&mut m,445,383);click(&mut m,55,383);
 assert_eq!(positions(&m),external);
}

#[test]
fn organizer_settings_return_and_tiled_guard_preserve_live_layout(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 click(&mut m,460,575); // Settings
 click(&mut m,70,510); // Organizer
 assert!(m.organizer.from_settings);
 click(&mut m,445,420); // Back to Settings
 assert_eq!(m.organizer.page,None);
 assert_eq!(m.launcher_mode(),4);
 assert_eq!(m.launcher_focus,Some(4));
 m.control(b"Ka").unwrap();
 m.toggle_tile_layout();
 assert!(m.floating.is_some());
 let tiled=positions(&m);
 click(&mut m,602,575);
 click(&mut m,55,383); // Swap disabled during tiling.
 assert_eq!(positions(&m),tiled);
 assert!(!m.organizer.enabled(Organize::Place(0,0),&m.frame,true));
 m.control(b"Ka").unwrap();
 m.toggle_tile_layout();
 assert_eq!(positions(&m),[(45,75),(240,145)]);
 m.minimize_terminal();
 click(&mut m,602,575);
 click(&mut m,55,420); // Show Both
 assert!(!state(&m).windows[1].minimized);
 assert_eq!(m.front(),1);
}

#[test]
fn organizer_exposes_existing_keyboard_navigation_and_swallows_backdrop_press(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let baseline=positions(&m);
 click(&mut m,602,575);
 for _ in 0..3{m.control(b"K\t").unwrap();}
 m.control(b"K\n").unwrap();
 assert_eq!(m.organizer.page,Some(OrganizerPage::Placement));
 m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
 assert_eq!(positions(&m)[0],(0,48));
 pointer(&mut m,700,210,true);
 assert_eq!(m.launcher_mode(),0);
 pointer(&mut m,275,200,true);pointer(&mut m,275,200,false);
 assert_eq!(positions(&m)[1],baseline[1]);
 assert_eq!(m.front(),1);
}

#[test]
fn organizer_and_more_use_distinct_dock_targets_at_minimum_width(){
 let mut m=Manager::new(&fixture(640,480).wire()).unwrap();
 let baseline=positions(&m);
 click(&mut m,553,455);
 assert!(m.dock_quick.is_some());
 assert_eq!(m.organizer.page,None);
 click(&mut m,602,455);
 assert_eq!(m.organizer.page,Some(OrganizerPage::Home));
 assert!(m.dock_quick.is_none());
 click(&mut m,553,455);
 assert!(m.dock_quick.is_some());
 assert_eq!(m.organizer.page,None);
 m.control(b"Ka").unwrap();
 assert_eq!(m.launcher_mode(),0);
 assert_eq!(m.front(),1);
 assert_eq!(positions(&m),baseline);
}

#[test]
fn precision_and_peer_alignment_keep_target_geometry_and_existing_focus(){
 let mut m=Manager::new(&fixture(640,480).wire()).unwrap();
 click(&mut m,602,455);
 click(&mut m,260,225); // Target Terminal; Files remains active.
 click(&mut m,70,317); // Precision Move.
 assert_eq!(m.organizer.page,Some(OrganizerPage::Precision));
 assert_eq!(m.organizer.step(),8);
 click(&mut m,470,225); // 1px.
 click(&mut m,70,225); // Left.
 assert_eq!(positions(&m),[(45,75),(239,145)]);
 click(&mut m,470,296); // 24px.
 click(&mut m,260,263); // Down.
 assert_eq!(positions(&m)[1],(239,169));
 click(&mut m,70,296); // Center only X.
 assert_eq!(positions(&m)[1],(150,169));
 click(&mut m,70,317); // Back.
 click(&mut m,255,317); // Alignment.
 assert_eq!(m.organizer.page,Some(OrganizerPage::Alignment));
 click(&mut m,70,225); // Match left.
 assert_eq!(positions(&m)[1],(45,169));
 click(&mut m,470,225); // Match top.
 assert_eq!(positions(&m)[1],(45,75));
 click(&mut m,260,225); // Match right, respecting unequal width.
 assert_eq!(positions(&m)[1],(5,75));
 assert_eq!(state(&m).windows[1].width,340);
 assert_eq!(m.front(),1);
 assert!(!m.organizer.enabled(Organize::Nudge(1,0),&m.frame,true));
}
