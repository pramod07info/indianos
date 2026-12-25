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

#[cfg(not(feature="slint-about"))]
#[test]
fn saved_layout_review_is_read_only_and_back_restores_memory_focus(){
 let mut m=Manager::new(&fixture(640,480).wire()).unwrap();
 let baseline=positions(&m);
 click(&mut m,602,455);click(&mut m,445,262); // Memory
 click(&mut m,70,300); // Review empty
 assert_eq!(m.organizer.page,Some(OrganizerPage::Review));
 assert_eq!(m.organizer.review_status(&m.frame,false),b"NO SAVED POSITIONS");
 assert!(!m.organizer.enabled(Organize::Apply,&m.frame,false));
 click(&mut m,255,300); // Disabled Apply
 assert_eq!(positions(&m),baseline);
 click(&mut m,70,300); // Back
 assert_eq!(m.organizer.page,Some(OrganizerPage::Memory));
 assert_eq!(m.launcher_focus,Some(6));
 click(&mut m,70,225); // Save current
 click(&mut m,445,262); // Home
 click(&mut m,70,262); // Swap
 let swapped=positions(&m);
 assert_ne!(swapped,baseline);
 click(&mut m,445,262);click(&mut m,70,300);
 assert_eq!(m.organizer.review_status(&m.frame,false),b"POSITIONS DIFFER");
 assert_eq!(positions(&m),swapped);
 assert_eq!(m.organizer.saved,Some(baseline));
 assert_eq!(m.front(),1);
 click(&mut m,70,300); // Cancel review, no change.
 assert_eq!(m.launcher_focus,Some(6));
 assert_eq!(positions(&m),swapped);
 m.control(b"K\n").unwrap(); // keyboard reopens review
 assert_eq!(m.organizer.page,Some(OrganizerPage::Review));
 click(&mut m,255,300); // Explicit apply
 assert_eq!(positions(&m),baseline);
 assert_eq!(m.organizer.review_status(&m.frame,false),b"ALREADY MATCHED");
 assert_eq!(m.organizer.undo,Some(swapped));
 click(&mut m,70,300);click(&mut m,70,262); // Undo
 assert_eq!(positions(&m),swapped);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn review_projection_matches_apply_clamps_and_tiling_disables_apply(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let saved=[(900,0),(999,999)];
 m.organizer.saved=Some(saved);
 let projected=WindowOrganizer::projected_positions(&m.frame,saved);
 assert_eq!(projected,[(500,48),(460,316)]);
 assert_eq!(m.organizer.review_status(&m.frame,false),b"APPLY CLAMPS TO WORK AREA");
 let original=positions(&m);
 click(&mut m,602,575);click(&mut m,445,383);click(&mut m,70,420);
 assert_eq!(positions(&m),original);
 click(&mut m,255,420);
 assert_eq!(positions(&m),projected);
 assert_eq!(m.organizer.saved,Some(saved));
 assert_eq!(m.front(),1);
 m.control(b"Ka").unwrap();m.toggle_tile_layout();
 assert!(m.floating.is_some());
 let tiled=positions(&m);
 click(&mut m,602,575);click(&mut m,445,383);click(&mut m,70,420);
 assert_eq!(m.organizer.review_status(&m.frame,true),b"RESTORE FLOATING TO APPLY");
 click(&mut m,255,420);assert_eq!(positions(&m),tiled);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn review_columns_render_at_compact_and_wide_sizes_in_both_contrasts(){
 use super::{SceneRow,HIGH_CONTRAST};
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  m.organizer.saved=Some([(14,48),(999,999)]);
  m.open_organizer(false);
  m.organizer.page=Some(OrganizerPage::Review);
  let projected=WindowOrganizer::projected_positions(&m.frame,m.organizer.saved.unwrap());
  let (proj,n)=super::resolution_label(projected[1].0,projected[1].1);
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for (x,top,label) in [
    (36,i32::from(height)-298,b"LAYOUT REVIEW".as_slice()),
    (174,i32::from(height)-246,b"45 X 75"),
    (323,i32::from(height)-246,b"14 X 48"),
    (472,i32::from(height)-246,b"14 X 48"),
    (472,i32::from(height)-223,&proj[..n]),
    (42,i32::from(height)-104,b"APPLY CLAMPS TO WORK AREA"),
    (42,i32::from(height)-77,b"APPLY FILES"),
    (234,i32::from(height)-77,b"APPLY TERMINAL"),
   ]{
    for y in top..top+14{
     let mut actual=vec![0;usize::from(width)];
     m.render_row(y as u16,&mut actual,[0x00ff0000,0x0000ff00,0x000000ff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];
     SceneRow{y,pixels:&mut expected}.text(x,top,label,ink);
     let start=x as usize;let end=start+label.len()*12;
     assert!(actual[start..end].iter().zip(expected[start..end].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),
      "review glyphs differ at width {width} y {y} x {x}");
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn undo_reference_recovers_first_save_overwrite_and_forget_without_moving_windows(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let baseline=positions(&m);
 click(&mut m,602,575);click(&mut m,445,383); // Memory
 assert!(!m.organizer.enabled(Organize::UndoSavedEdit,&m.frame,false));
 click(&mut m,60,345); // Save
 assert_eq!(m.organizer.saved,Some(baseline));
 click(&mut m,255,420); // Undo first save
 assert_eq!(m.organizer.saved,None);
 assert!(!m.organizer.enabled(Organize::UndoSavedEdit,&m.frame,false));
 click(&mut m,60,345);click(&mut m,445,383); // Save and Back
 click(&mut m,55,383); // Swap
 let swapped=positions(&m);
 assert_ne!(swapped,baseline);
 click(&mut m,445,383); // Memory
 click(&mut m,60,345); // Overwrite reference
 click(&mut m,60,345); // Identical save must retain prior reference
 assert_eq!(m.organizer.saved,Some(swapped));
 let history=(m.organizer.undo,m.organizer.redo);
 click(&mut m,255,420); // Undo overwrite
 assert_eq!(m.organizer.saved,Some(baseline));
 assert_eq!(positions(&m),swapped);
 assert_eq!((m.organizer.undo,m.organizer.redo),history);
 click(&mut m,445,345); // Forget
 assert_eq!(m.organizer.saved,None);
 click(&mut m,602,575); // Close
 click(&mut m,602,575);click(&mut m,445,383);
 m.control(&[b'K',0x10]).unwrap(); // Reverse focus wraps to Undo Reference.
 assert_eq!(m.launcher_focus,Some(7));
 m.control(b"K\n").unwrap();
 assert_eq!(m.organizer.saved,Some(baseline));
 assert_eq!(positions(&m),swapped);
 assert!(!m.organizer.enabled(Organize::UndoSavedEdit,&m.frame,false));
 click(&mut m,55,383); // Independent Undo Move
 assert_eq!(positions(&m),baseline);
 assert_eq!(m.front(),1);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn reference_recovery_while_tiled_never_moves_or_applies_the_reference(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let baseline=positions(&m);
 m.organizer.edit_saved(Some(baseline));m.organizer.edit_saved(None);
 m.toggle_tile_layout();
 let tiled=positions(&m);
 assert!(m.floating.is_some());
 click(&mut m,602,575);click(&mut m,445,383);
 assert!(m.organizer.enabled(Organize::UndoSavedEdit,&m.frame,true));
 click(&mut m,255,420);
 assert_eq!(m.organizer.saved,Some(baseline));
 assert_eq!(positions(&m),tiled);
 assert!(!m.organizer.enabled(Organize::Apply,&m.frame,true));
}

#[cfg(not(feature="slint-about"))]
#[test]
fn selective_layout_application_changes_only_chosen_origin_and_is_undoable(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let baseline=positions(&m);
  let saved=[(0,48),(100,90)];
  m.organizer.edit_saved(Some(saved));
  m.minimize_terminal();
  click(&mut m,602,height-25);click(&mut m,445,height-217);click(&mut m,70,height-180);
  assert_eq!(m.organizer.page,Some(OrganizerPage::Review));
  click(&mut m,70,height-70); // Apply Files
  assert_eq!(positions(&m),[saved[0],baseline[1]]);
  assert!(!m.organizer.enabled(Organize::ApplyWindow(0),&m.frame,false));
  assert!(m.organizer.enabled(Organize::ApplyWindow(1),&m.frame,false));
  assert!(state(&m).windows[1].minimized);
  assert_eq!(m.front(),1);
  assert_eq!(m.organizer.saved,Some(saved));
  click(&mut m,255,height-70); // Apply Terminal, without restoring it.
  assert_eq!(positions(&m),saved);
  assert!(state(&m).windows[1].minimized);
  assert!(!m.organizer.enabled(Organize::ApplyWindow(1),&m.frame,false));
  click(&mut m,70,height-180);click(&mut m,70,height-217); // Back, Undo Move
  assert_eq!(positions(&m),[saved[0],baseline[1]]);
  click(&mut m,255,height-217); // Redo
  assert_eq!(positions(&m),saved);
  assert_eq!(m.organizer.saved,Some(saved));
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn selective_layout_apply_disables_empty_tiled_matching_and_clamps_only_selected(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let baseline=positions(&m);
 click(&mut m,602,575);click(&mut m,445,383);click(&mut m,70,420);
 assert!(!m.organizer.enabled(Organize::ApplyWindow(0),&m.frame,false));
 click(&mut m,70,530);assert_eq!(positions(&m),baseline);
 m.organizer.edit_saved(Some([(999,999),(999,999)]));
 assert!(!m.organizer.enabled(Organize::ApplyWindow(0),&m.frame,true));
 assert!(!m.organizer.enabled(Organize::ApplyWindow(1),&m.frame,true));
 click(&mut m,70,530);
 assert_eq!(positions(&m),[(500,344),baseline[1]]);
 assert_eq!(m.organizer.saved,Some([(999,999),(999,999)]));
 assert!(!m.organizer.enabled(Organize::ApplyWindow(0),&m.frame,false));
}
