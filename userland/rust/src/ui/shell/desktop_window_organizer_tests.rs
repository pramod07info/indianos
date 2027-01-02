//! Exercise native Window Organizer controls through the same wire as PID1.
use super::{DesktopFrame, Manager, Organize, OrganizerPage, WindowFrame, WindowOrganizer};
#[cfg(not(feature="slint-about"))]
use super::drag_snap;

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
fn reference_redo_changes_only_saved_pair_and_new_actual_edit_supersedes(){
 for (w,h) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(w,h).wire()).unwrap();
  let live=positions(&m);
  let saved=[(0,48),(100,90)];
  m.organizer.edit_saved(Some(saved));m.organizer.edit_saved(None);
  m.organizer.page=Some(OrganizerPage::Memory);
  m.activate_launcher_choice(7);assert_eq!(m.organizer.saved,Some(saved));
  m.organizer.edit_saved(Some(saved));assert!(m.organizer.saved_redo.is_some());
  m.activate_launcher_choice(8);assert_eq!(m.organizer.saved,None);
  assert_eq!(positions(&m),live);assert!(m.organizer.undo.is_none());assert!(m.organizer.redo.is_none());
  m.activate_launcher_choice(7);assert_eq!(m.organizer.saved,Some(saved));
  m.organizer.edit_saved(Some(live));assert!(m.organizer.saved_redo.is_none());
  m.activate_launcher_choice(8);assert_eq!(m.organizer.saved,Some(live));assert_eq!(positions(&m),live);
 }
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

#[cfg(not(feature="slint-about"))]
#[test]
fn placement_preview_cancel_and_explicit_apply_preserve_focus_other_window_and_history(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let initial=state(&m);
  click(&mut m,602,height-25);
  click(&mut m,260,height-255); // Target rear Terminal.
  click(&mut m,470,height-255);
  click(&mut m,470,height-72);
  assert_eq!(m.organizer.page,Some(OrganizerPage::PlacementPreview));
  assert!(!m.organizer.enabled(Organize::PreviewApply,&m.frame,false));
  click(&mut m,470,height-72); // Empty Apply is inert.
  click(&mut m,470,height-181); // Select bottom right, not apply.
  let projected=m.organizer.proposed_placement(&m.frame).unwrap();
  assert_eq!(projected[0],(45,75));
  assert_eq!(projected[1],(width-340,height-42-242));
  assert_eq!(state(&m).windows,initial.windows);
  assert_eq!(m.organizer.undo,None);
  assert_eq!(m.front(),1);
  m.control(b"K\n").unwrap(); // Re-select focused preset, never apply.
  assert_eq!(state(&m).windows,initial.windows);
  click(&mut m,260,height-218); // Back cancels without changing anything.
  assert_eq!(m.organizer.page,Some(OrganizerPage::Placement));
  assert_eq!(m.launcher_focus,Some(9));
  assert!(m.organizer.placement_preview.is_none());
  assert_eq!(state(&m).windows,initial.windows);
  m.control(b"K\n").unwrap(); // Reopen via restored focus.
  assert_eq!(m.organizer.page,Some(OrganizerPage::PlacementPreview));
  assert!(!m.organizer.enabled(Organize::PreviewApply,&m.frame,false));
  click(&mut m,470,height-181); // Preview again.
  m.control(b"K\t").unwrap(); // Apply goes after the last preset.
  m.control(b"K\n").unwrap();
  assert_eq!(positions(&m),projected);
  assert_eq!(state(&m).windows[0],initial.windows[0]);
  assert_eq!(m.front(),1);
  assert_eq!(m.organizer.undo,Some(WindowOrganizer::positions(&initial)));
  assert!(m.organizer.placement_preview.is_none());
  assert_eq!(m.launcher_focus,Some(8)); // Return to the chosen preset, not disabled Apply.
  click(&mut m,260,height-218);click(&mut m,260,height-218); // Back twice
  click(&mut m,470,height-218);click(&mut m,60,height-218); // Memory, Undo
  assert_eq!(state(&m).windows,initial.windows);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn placement_preview_reuses_all_direct_targets_and_rejects_stale_or_tiled_apply(){
 for (width,height) in [(640,480),(1280,800)]{
  for target in 0..2 {
   for (x,y) in [(0,0),(1,0),(2,0),(0,1),(1,1),(2,1),(0,2),(1,2),(2,2)]{
    let mut frame=fixture(width,height);
    frame.windows[1].minimized=target==1;
    let original=frame;
    let mut organizer=WindowOrganizer{target,..WindowOrganizer::default()};
    organizer.act(Organize::PreviewPick(x,y),&mut frame);
    let proposal=organizer.proposed_placement(&frame).unwrap();
    assert_eq!(frame,original);
    assert_eq!(organizer.undo,None);
    assert!(!organizer.enabled(Organize::PreviewApply,&frame,true));
    let mut direct=frame;
    let mut direct_organizer=WindowOrganizer{target,..WindowOrganizer::default()};
    direct_organizer.act(Organize::Place(x,y),&mut direct);
    assert_eq!(proposal,WindowOrganizer::positions(&direct));
    // A real external position or visibility change invalidates the old proposal.
    frame.windows[1-target].x+=1;
    assert!(organizer.proposed_placement(&frame).is_none());
    assert!(!organizer.enabled(Organize::PreviewApply,&frame,false));
    assert_eq!(organizer.placement_status(&frame,false),b"LAYOUT CHANGED PICK AGAIN");
    let changed=frame;
    organizer.act(Organize::PreviewApply,&mut frame);
    assert_eq!(frame,changed);
    organizer.act(Organize::PreviewPick(x,y),&mut frame);
    let refreshed=organizer.proposed_placement(&frame).unwrap();
    if organizer.enabled(Organize::PreviewApply,&frame,false){organizer.act(Organize::PreviewApply,&mut frame);}
    assert_eq!(WindowOrganizer::positions(&frame),refreshed);
    for slot in 0..2{
     assert_eq!((frame.windows[slot].width,frame.windows[slot].height,frame.windows[slot].minimized),(original.windows[slot].width,original.windows[slot].height,original.windows[slot].minimized));
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn placement_preview_discarded_on_modal_close_and_no_op_does_not_replace_undo(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let baseline=state(&m);
 click(&mut m,602,575);click(&mut m,470,345);click(&mut m,470,528);
 click(&mut m,470,419);
 assert!(m.organizer.placement_preview.is_some());
 m.control(b"Km").unwrap(); // External minimize invalidates the preview.
 m.control(b"Kr").unwrap(); // Restore does not revive stale consent.
 assert_eq!(state(&m).windows,baseline.windows);
 assert!(m.organizer.proposed_placement(&m.frame).is_none());
 assert_eq!(m.organizer.placement_status(&m.frame,false),b"LAYOUT CHANGED PICK AGAIN");
 assert!(!m.organizer.enabled(Organize::PreviewApply,&m.frame,false));
 click(&mut m,470,419); // Explicitly choose again.
 assert!(m.organizer.proposed_placement(&m.frame).is_some());
 m.quarantine_pointer();
 assert!(m.organizer.placement_preview.is_none());
 m.control(b"Ka").unwrap();
 assert!(m.organizer.placement_preview.is_none());
 assert_eq!(state(&m).windows,baseline.windows);
 let mut frame=baseline;
 let mut o=WindowOrganizer::default();
 o.act(Organize::Place(2,2),&mut frame);
 let undo=o.undo;
 o.act(Organize::PreviewPick(2,2),&mut frame);
 assert!(!o.enabled(Organize::PreviewApply,&frame,false));
 assert_eq!(o.placement_status(&frame,false),b"ALREADY IN POSITION");
 assert_eq!(o.undo,undo);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn placement_preview_readouts_render_exactly_with_both_pixel_masks(){
 use super::{font,resolution_label,HIGH_CONTRAST,STRONG_FOCUS};
 for (width,height,masks,contrast) in [(640,480,[0xff0000,0xff00,0xff],false),
                                       (1280,800,[0xff,0xff00,0xff0000],true)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  m.access=if contrast{HIGH_CONTRAST|STRONG_FOCUS}else{0};
  click(&mut m,602,height-25);click(&mut m,470,height-255);
  click(&mut m,470,height-72);
  click(&mut m,470,height-181);
  pointer(&mut m,width-8,height/2,false);
  let (text,n)=resolution_label(width-300,height-42-214);
  let fields:[(usize,u16,usize,&[u8]);3]=[
   (102,height-104,168,b"45 X 75"),(342,height-104,156,&text[..n]),
   (42,height-82,360,b"REVIEW BEFORE APPLY")];
  let ink=if contrast{0xffffff}else{(masks[0]/255)*38|(masks[1]/255)*53|(masks[2]/255)*80};
  for (x,y,count,label) in fields{
   for dy in 0..14{
    let mut pixels=vec![0;usize::from(width)];
    m.render_row(y+dy as u16,&mut pixels,masks,|_,_,_|Some(())).unwrap();
    for col in 0..count{
     let index=col/12;let bit=col%12;
     let expected=index<label.len()&&bit<10&&font::glyph(label[index])[dy/2]&(1<<(4-bit/2))!=0;
     assert_eq!(pixels[x+col]==ink,expected,"{width} {x} {dy} {col}");
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn placement_map_is_read_only_and_returns_to_exact_candidate_even_if_stale(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let original=state(&m);
  click(&mut m,602,height-25);
  click(&mut m,470,height-255);
  click(&mut m,470,height-72);
  click(&mut m,470,height-295); // Map with no candidate.
  assert_eq!(m.organizer.page,Some(OrganizerPage::PlacementMap));
  assert_eq!(m.organizer.proposed_placement(&m.frame),None);
  click(&mut m,470,height-72);
  assert_eq!(m.organizer.page,Some(OrganizerPage::PlacementPreview));
  click(&mut m,470,height-181);
  let expected=m.organizer.proposed_placement(&m.frame).unwrap();
  click(&mut m,470,height-295);
  assert_eq!(m.organizer.page,Some(OrganizerPage::PlacementMap));
  assert_eq!(m.launcher_focus,Some(0));
  assert_eq!(m.organizer.proposed_placement(&m.frame),Some(expected));
  assert_eq!(state(&m).windows,original.windows);
  assert_eq!(m.organizer.undo,None);assert_eq!(m.front(),original.front);
  click(&mut m,340,height-210); // Diagram not a drag or Apply target.
  assert_eq!(state(&m).windows,original.windows);
  click(&mut m,470,height-72);
  assert_eq!(m.launcher_focus,Some(10));
  assert_eq!(m.organizer.proposed_placement(&m.frame),Some(expected));
  m.control(b"K\n").unwrap(); // Focused Compare Map, not Apply.
  m.control(b"Km").unwrap();m.control(b"Kr").unwrap();
  assert_eq!(state(&m).windows,original.windows);
  assert_eq!(m.organizer.proposed_placement(&m.frame),None);
  click(&mut m,470,height-72);
  assert!(!m.organizer.enabled(Organize::PreviewApply,&m.frame,false));
  click(&mut m,470,height-72);assert_eq!(positions(&m),WindowOrganizer::positions(&original));
  click(&mut m,470,height-181);click(&mut m,470,height-295);
  m.quarantine_pointer();assert_eq!(m.organizer.proposed_placement(&m.frame),None);
  m.control(b"K\n").unwrap();
  // A release cannot replay a preview or move; explicitly select anew.
  pointer(&mut m,470,height-72,false);
  assert_eq!(positions(&m),WindowOrganizer::positions(&original));
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn placement_map_renders_actual_projected_geometry_and_hides_invalid_proposal(){
 use super::{SceneRow,HIGH_CONTRAST};
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  click(&mut m,602,height-25);click(&mut m,470,height-255);click(&mut m,470,height-72);
  click(&mut m,470,height-181);click(&mut m,470,height-295);
  pointer(&mut m,width-8,100,false);
  let target=m.organizer.target;
  let original=m.frame.windows[target];
  let projected=m.organizer.proposed_placement(&m.frame).unwrap()[target];
  let top=i32::from(height)-244;
  for (contrast,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=contrast;
   let mut row=vec![0;usize::from(width)];
   for (left,x,y) in [(32,original.x,original.y),(328,projected.0,projected.1)]{
    let map_x=left+2+(u32::from(x)*280/u32::from(width))as i32;
    let map_y=top+2+(u32::from(y)*62/u32::from(height))as i32;
    let map_right=left+2+((u32::from(x+original.width)*280+u32::from(width)-1)/u32::from(width))as i32;
    m.render_row(top as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert_eq!(&row[left as usize..(left+284)as usize],&vec![ink;284]);
    m.render_row(map_y as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert!(row[map_x as usize..map_right as usize].iter().all(|&p|p==ink));
   }
   // Independent fixture math: live 105*144 covered over 340*242,
   // compact projected 240*163 over 340*242, wide projection disjoint.
   let predicted:&[u8]=if width==640{b"REAR COVERED 47 PCT"}else{b"REAR COVERED 0 PCT"};
   for (x,y,label) in [(42,i32::from(height)-269,b"LIVE WINDOWS".as_slice()),(338,i32::from(height)-269,b"PROPOSED WINDOWS"),(36,i32::from(height)-171,b"REAR COVERED 18 PCT"),(332,i32::from(height)-171,predicted),(42,i32::from(height)-82,b"FRONT SOLID REAR DASH")]{
    for py in y..y+14{
     let mut expected=vec![0;usize::from(width)];SceneRow{y:py,pixels:&mut expected}.text(x,y,label,ink);
     m.render_row(py as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let end=x as usize+label.len()*12;
     assert!(row[x as usize..end].iter().zip(&expected[x as usize..end]).all(|(&a,&b)|(a==ink)==(b==ink)));
    }
   }
  }
  m.control(b"Km").unwrap();m.control(b"Kr").unwrap();
  let mut row=vec![0;usize::from(width)];
  m.render_row(top as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  assert!(row[32..316].iter().all(|&p|p==0xffffff));
  assert!(row[328..612].iter().all(|&p|p!=0xffffff)); // Stale candidate has no map.
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn placement_map_free_area_is_exact_read_only_with_large_and_contrast_labels(){
 use super::{HIGH_CONTRAST,font};
 fn free(frame:DesktopFrame)->u32{
  let mut n=0;
  for y in 48..frame.height-42{for x in 0..frame.width{
   if !frame.windows.iter().any(|w|!w.minimized&&x>=w.x&&y>=w.y&&u32::from(x)<u32::from(w.x)+u32::from(w.width)&&u32::from(y)<u32::from(w.y)+u32::from(w.height)){n+=1;}
  }}
  n
 }
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  click(&mut m,602,height-25);click(&mut m,470,height-255);click(&mut m,470,height-72);
  click(&mut m,470,height-181);click(&mut m,470,height-295);
  let live=state(&m);let mut next=live;
  WindowOrganizer::apply_positions(&mut next,m.organizer.proposed_placement(&m.frame).unwrap());
  let verify=|m:&Manager,large:bool,ink:u32,right:&str|{
   let left=format!("FREE PX {}",free(live));
   for (x,label) in [(36usize,left.as_str()),(332,right)]{
    let off=171;let scale=if large&&label.len()*18<=276{3}else{2};let pitch=if label.len()*scale*6<=276{scale*6}else{scale*5+1};
    for dy in 0..if large{21}else{14}{
     let mut actual=vec![0;width as usize];m.render_row(height-off+dy as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..276{
      let (i,bit)=(dx/pitch,dx%pitch);
      let lit=i<label.len()&&bit<5*scale&&font::glyph(label.as_bytes()[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(actual[x+dx]==ink,lit,"map {width} {label} {dx},{dy}");
     }
    }
   }
  };
  assert!(!m.organizer.map_free);m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(1));m.control(b"K\n").unwrap();
  assert!(m.organizer.map_free);
  pointer(&mut m,width-8,100,false);
  let expected=format!("FREE PX {}",free(next));
  for large in [false,true]{
   if large{m.access_tools.apply(super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{m.access=access;verify(&m,large,ink,&expected);}
  }
  assert_eq!(m.frame.windows,live.windows);assert_eq!(m.organizer.undo,None);
  click(&mut m,480,height-295);assert!(!m.organizer.map_free);
  click(&mut m,480,height-295);assert!(m.organizer.map_free);pointer(&mut m,width-8,100,false);
  m.quarantine_pointer();assert!(m.organizer.proposed_placement(&m.frame).is_none());verify(&m,true,0xffffff,"FREE PX NONE");
  assert_eq!(m.frame.windows,live.windows);assert_eq!(m.organizer.undo,None);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn precision_snap_uses_nearest_legal_step_with_workspace_origin_and_ties(){
 for step in [1,8,24] {
  for (origin,max) in [(0,300),(48,196),(48,200),(0,940)] {
   for v in origin..=max{
    let snapped=WindowOrganizer::snap_axis(v,origin,max,step);
    assert!((origin..=max).contains(&snapped));assert_eq!((snapped-origin)%step,0);
    assert_eq!(snapped,(origin..=max).step_by(step as usize).min_by_key(|&g|((v-g).abs(),g)).unwrap());
   }
  }
 }
}
#[cfg(not(feature="slint-about"))]
#[test]
fn precision_snap_is_explicit_undoable_and_does_not_move_peer_or_change_focus(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();let baseline=positions(&m);
  let orig=m.frame.windows;let front=m.front();
  click(&mut m,602,height-25);click(&mut m,70,height-161);
  assert_eq!(m.organizer.page,Some(OrganizerPage::Precision));
  assert_eq!(m.organizer.step(),8);
  assert!(m.organizer.enabled(Organize::SnapAxis(true),&m.frame,false));
  click(&mut m,260,height-161);
  assert_eq!(positions(&m)[0],(48,75));assert!(!m.organizer.enabled(Organize::SnapAxis(true),&m.frame,false));
  assert!(m.organizer.enabled(Organize::SnapAxis(false),&m.frame,false));
  click(&mut m,470,height-161);
  assert_eq!(positions(&m)[0],(48,72));
  assert_eq!(positions(&m)[1],baseline[1]);assert_eq!(m.frame.windows[1],orig[1]);
  assert_eq!(m.front(),front);assert_eq!(m.frame.windows[0].width,orig[0].width);assert_eq!(m.frame.windows[0].height,orig[0].height);
  assert!(!m.organizer.enabled(Organize::SnapAxis(false),&m.frame,true));
  assert!(!m.organizer.enabled(Organize::SnapAxis(false),&m.frame,false));
  let after=positions(&m);
  click(&mut m,70,height-161);click(&mut m,475,height-218);click(&mut m,70,height-218);
  assert_eq!(positions(&m)[0],(48,75));
  click(&mut m,275,height-218);assert_eq!(positions(&m),after);assert_eq!(m.front(),front);
  assert_eq!(m.organizer.saved,None);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn saved_layout_map_reuses_projection_and_returns_to_review_without_moving(){
 use super::HIGH_CONTRAST;
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let saved=positions(&m);
  click(&mut m,602,height-25);click(&mut m,470,height-218); // Memory.
  click(&mut m,85,height-181); // Review with no saved reference.
  click(&mut m,470,height-295);
  assert_eq!(m.organizer.page,Some(OrganizerPage::SavedMap));
  pointer(&mut m,width-8,100,false);
  let top=height-244;let mut row=vec![0;usize::from(width)];
  m.render_row(top,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  assert!(row[32..316].iter().all(|&p|p==0x263550));
  assert!(row[328..612].iter().all(|&p|p!=0x263550));
  click(&mut m,470,height-72);
  assert_eq!(m.launcher_focus,Some(5));
  assert_eq!(m.organizer.page,Some(OrganizerPage::Review));
  click(&mut m,85,height-181);click(&mut m,85,height-255); // Save in Memory.
  assert_eq!(m.organizer.saved,Some(saved));
  // Move only Files via the same position history used by ordinary placement.
  let mut different=saved;different[0]=(width-m.frame.windows[0].width, height-42-m.frame.windows[0].height);
  m.organizer.replace(&mut m.frame,different);
  let before=m.frame.windows;let undo=m.organizer.undo;let redo=m.organizer.redo;
  click(&mut m,85,height-181);m.launcher_focus=Some(5);m.control(b"K\n").unwrap();
  assert_eq!(m.organizer.page,Some(OrganizerPage::SavedMap));
  pointer(&mut m,width-8,100,false);
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for (left,(x,y)) in [(32,different[0]),(328,saved[0])]{
    let map_x=left+2+(u32::from(x)*280/u32::from(width))as usize;
    let map_y=top+2+(u32::from(y)*62/u32::from(height))as u16;
    let map_right=left+2+((u32::from(x+before[0].width)*280+u32::from(width)-1)/u32::from(width))as usize;
    m.render_row(map_y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert!(row[map_x..map_right].iter().all(|&p|p==ink));
   }
  }
  click(&mut m,342,height-220); // Inert map.
  assert_eq!(m.frame.windows,before);assert_eq!(m.organizer.undo,undo);assert_eq!(m.organizer.redo,redo);
  click(&mut m,470,height-72);assert_eq!(m.launcher_focus,Some(5));
  assert_eq!(m.organizer.saved,Some(saved));
  // Back to review and an explicit Apply uses the identical projection.
  click(&mut m,275,height-181);
  assert_eq!(positions(&m),saved);
  assert_eq!(m.frame.windows[1],before[1]);assert_eq!(m.front(),1);
  // Saved coordinates outside the current work area use exactly the
  // ordinary Apply projection; a tiled arrangement suppresses the map.
  m.organizer.saved=Some([(u16::MAX,u16::MAX),saved[1]]);
  click(&mut m,470,height-295);
  pointer(&mut m,width-8,100,false);
  let projection=WindowOrganizer::projected_positions(&m.frame,m.organizer.saved.unwrap());
  assert_eq!(projection[0],different[0]);
  let map_x=330+(u32::from(projection[0].0)*280/u32::from(width))as usize;
  let map_y=top+2+(u32::from(projection[0].1)*62/u32::from(height))as u16;
  m.render_row(map_y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  assert_eq!(row[map_x],0xffffff);
  if width==1280{
   m.toggle_tile_layout();assert!(m.floating.is_some());
   m.render_row(top,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   assert!(row[32..316].iter().all(|&p|p==0xffffff));
   assert!(row[328..612].iter().all(|&p|p!=0xffffff));
   assert!(!m.organizer.enabled(Organize::Apply,&m.frame,true));
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn pair_fit_preserves_extents_and_nonoverlap_with_exact_undo_redo(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let original=state(&m);let original_pos=positions(&m);
  click(&mut m,602,height-25);click(&mut m,470,height-160);
  assert_eq!(m.organizer.page,Some(OrganizerPage::PairFit));
  assert!(!m.organizer.enabled(Organize::PreviewApply,&m.frame,false));
  m.control(b"K\n").unwrap();assert_eq!(positions(&m),original_pos);
  click(&mut m,94,height-255); // Side by side, not Apply.
  let gap=(width-640)/3;
  let expected=[(gap,48+(height-90-214)/2),(gap*2+300,48+(height-90-242)/2)];
  assert_eq!(m.organizer.proposed_placement(&m.frame),Some(expected));
  assert_eq!(state(&m).windows,original.windows);
  assert_eq!(m.organizer.undo,None);
  click(&mut m,92,height-72); // Back cancels.
  assert_eq!(m.organizer.page,Some(OrganizerPage::Home));
  assert_eq!(m.launcher_focus,Some(11));
  assert!(m.organizer.placement_preview.is_none());assert_eq!(positions(&m),original_pos);
  m.control(b"K\n").unwrap(); // Reopen with restored focus.
  click(&mut m,375,height-255); // Stacked may not fit.
  if height-90<214+242{
   assert_eq!(m.organizer.pair_status(&m.frame,false),b"PAIR DOES NOT FIT");
   click(&mut m,470,height-72);assert_eq!(positions(&m),original_pos);
  }else{
   let gap=(height-90-214-242)/3;
   assert_eq!(m.organizer.proposed_placement(&m.frame),Some([((width-300)/2,48+gap),((width-340)/2,48+gap*2+214)]));
   assert_eq!(positions(&m),original_pos);
  }
  click(&mut m,94,height-255);
  m.control(b"K\x10").unwrap(); // Apply is previous from first choice.
  assert_eq!(m.launcher_focus,Some(6));
  m.control(b"K\n").unwrap();
  assert_eq!(positions(&m),expected);
  assert_eq!(m.organizer.undo,Some(original_pos));assert_eq!(m.front(),original.front);
  for i in 0..2{assert_eq!((m.frame.windows[i].width,m.frame.windows[i].height,m.frame.windows[i].minimized),
    (original.windows[i].width,original.windows[i].height,original.windows[i].minimized));}
  assert!(m.frame.windows[0].x+m.frame.windows[0].width<=m.frame.windows[1].x);
  assert!(m.organizer.placement_preview.is_none());
  click(&mut m,92,height-72);click(&mut m,470,height-218);
  click(&mut m,60,height-218);assert_eq!(positions(&m),original_pos);
  click(&mut m,260,height-218);assert_eq!(positions(&m),expected);
  click(&mut m,60,height-218);assert_eq!(state(&m).windows,original.windows);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn pair_map_reuses_projected_geometry_and_return_never_applies(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let before=positions(&m);let geometry=m.frame.windows;
  click(&mut m,602,height-25);click(&mut m,470,height-160);
  click(&mut m,94,height-255);
  let proposed=m.organizer.proposed_placement(&m.frame).unwrap();
  click(&mut m,470,height-295);
  assert_eq!(m.organizer.page,Some(OrganizerPage::PairMap));
  assert_eq!(m.organizer.proposed_placement(&m.frame),Some(proposed));
  assert_eq!(m.frame.windows,geometry);assert_eq!(m.organizer.undo,None);
  // For the candidate, use the identical renderer and exact projected bounds.
  let mut projected=m.frame;
  WindowOrganizer::apply_positions(&mut projected,proposed);
  for row_y in height-244..height-174{
   let mut actual=vec![0;usize::from(width)];
   m.render_row(row_y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   let mut expected=vec![0;usize::from(width)];
   super::display_tools::draw_window_map_at(&mut super::SceneRow{y:i32::from(row_y),pixels:&mut expected},328,
    i32::from(height)-244,284,0x263550,m.front(),projected.windows,width,height);
   assert!(actual[328..612].iter().zip(&expected[328..612]).all(|(&a,&e)|(a==0x263550)==(e==0x263550)));
  }
  click(&mut m,470,height-72);
  assert_eq!(m.organizer.page,Some(OrganizerPage::PairFit));
  assert_eq!(m.launcher_focus,Some(3));assert_eq!(m.organizer.proposed_placement(&m.frame),Some(proposed));
  assert_eq!(positions(&m),before);
  click(&mut m,470,height-295);
  m.quarantine_pointer();assert!(m.organizer.proposed_placement(&m.frame).is_none());
  m.control(b"K\n").unwrap();assert_eq!(positions(&m),before);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn pair_swap_preview_rejects_clipping_and_undo_restores_exact_original(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut frame=fixture(width,height);
  // Both unequal windows can fit at these locations exactly.
  frame.windows[0].x=10;frame.windows[0].y=70;
  frame.windows[1].x=30;frame.windows[1].y=85;
  let mut m=Manager::new(&frame.wire()).unwrap();
  let original=state(&m);let before=positions(&m);
  click(&mut m,602,height-25);click(&mut m,470,height-160);
  click(&mut m,470,height-255);
  assert_eq!(positions(&m),before);
  assert_eq!(m.organizer.proposed_placement(&m.frame),Some([before[1],before[0]]));
  assert_eq!(m.organizer.undo,None);
  click(&mut m,92,height-72);assert_eq!(positions(&m),before);
  m.control(b"K\n").unwrap();
  click(&mut m,470,height-255);click(&mut m,470,height-72);
  assert_eq!(positions(&m),[before[1],before[0]]);
  assert_eq!(m.organizer.undo,Some(before));assert_eq!(m.front(),original.front);
  assert_eq!(m.launcher_focus,Some(2));
  click(&mut m,92,height-72);click(&mut m,470,height-218);click(&mut m,60,height-218);
  assert_eq!(state(&m).windows,original.windows);
  // A wider Terminal may not fit at the narrower Files right edge.
  frame.windows[0].x=width-frame.windows[0].width;
  let mut o=WindowOrganizer::default();let old=WindowOrganizer::positions(&frame);
  o.act(Organize::PreviewSwap,&mut frame);
  assert_eq!(o.pair_status(&frame,false),b"PAIR DOES NOT FIT");
  assert!(!o.enabled(Organize::PreviewApply,&frame,false));
  o.act(Organize::PreviewApply,&mut frame);assert_eq!(WindowOrganizer::positions(&frame),old);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn pair_fit_rejects_stale_hidden_tiled_and_oversized_arrangements(){
 let mut f=fixture(640,480);let mut o=WindowOrganizer::default();
 o.act(Organize::PreviewPair(true),&mut f);
 let initial=WindowOrganizer::positions(&f);
 assert!(o.enabled(Organize::PreviewApply,&f,false));
 assert!(!o.enabled(Organize::PreviewApply,&f,true));
 f.windows[0].x+=1;o.invalidate_placement(&f);f.windows[0].x-=1;
 assert_eq!(o.pair_status(&f,false),b"LAYOUT CHANGED PICK AGAIN");
 assert!(!o.enabled(Organize::PreviewApply,&f,false));
 o.act(Organize::PreviewApply,&mut f);assert_eq!(WindowOrganizer::positions(&f),initial);
 f.windows[1].minimized=true;o.act(Organize::PreviewPair(true),&mut f);
 assert_eq!(o.pair_status(&f,false),b"SHOW BOTH WINDOWS FIRST");
 assert!(o.proposed_placement(&f).is_none());
 f.windows[1].minimized=false;f.windows[0].width=301;
 o.act(Organize::PreviewPair(true),&mut f);assert_eq!(o.pair_status(&f,false),b"PAIR DOES NOT FIT");
 assert!(o.proposed_placement(&f).is_none());
 let mut m=Manager::new(&fixture(640,480).wire()).unwrap();
 click(&mut m,602,455);click(&mut m,470,320);click(&mut m,94,225);
 assert!(m.organizer.proposed_placement(&m.frame).is_some());
 m.quarantine_pointer();assert!(m.organizer.placement_preview.is_none());
 click(&mut m,470,408);assert_eq!(positions(&m),initial);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn pair_fit_readouts_use_exact_coordinate_and_status_pixels(){
 use super::{font,resolution_label,HIGH_CONTRAST,STRONG_FOCUS};
 for (width,height) in [(640,480),(1280,800)]{
  for (access,masks) in [(0,[0xff0000,0xff00,0xff]),(HIGH_CONTRAST|STRONG_FOCUS,[0xff,0xff00,0xff0000])]{
   let mut m=Manager::new(&fixture(width,height).wire()).unwrap();m.access=access;
   click(&mut m,602,height-25);click(&mut m,470,height-160);click(&mut m,94,height-255);
   pointer(&mut m,width-8,height/2,false);
   let projected=m.organizer.proposed_placement(&m.frame).unwrap();
   let (a,n)=resolution_label(projected[0].0,projected[0].1);
   let (b,k)=resolution_label(projected[1].0,projected[1].1);
   let ink=if access!=0{0xffffff}else{(masks[0]/255)*38|(masks[1]/255)*53|(masks[2]/255)*80};
   for large in [false,true]{
    if large{m.access_tools.apply(super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let fields:[(usize,u16,usize,&[u8]);6]=[(42,height-178,126,b"TERMINAL"),(174,height-201,186,b"45 X 75"),(174,height-178,186,b"240 X 145"),
     (368,height-201,230,&a[..n]),(368,height-178,230,&b[..k]),(42,height-if large{111}else{104},370,b"REVIEW BEFORE APPLY")];
    let vertical=if large{3}else{2};
    for (x,y,count,label) in fields{
     let scale=if large&&label.len()*18<=count{3}else{2};let pitch=scale*6;
     for dy in 0..7*vertical{
      let mut pixels=vec![0;usize::from(width)];
      m.render_row(y+dy as u16,&mut pixels,masks,|_,_,_|Some(())).unwrap();
      for col in 0..count{
       let index=col/pitch;let bit=col%pitch;
       let expected=index<label.len()&&bit<5*scale&&font::glyph(label[index])[dy/vertical]&(1<<(4-bit/scale))!=0;
       assert_eq!(pixels[x+col]==ink,expected,"{width} {large} {x} {dy} {col}");
      }
     }
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn cascade_preview_uses_same_exact_bounds_as_direct_cascade_and_is_atomic(){
 for (w,h) in [(640,480),(1280,800)]{
  let mut frame=fixture(w,h);
  let before=WindowOrganizer::positions(&frame);
  let mut o=WindowOrganizer::default();
  o.act(Organize::PreviewCascade,&mut frame);
  let proposal=o.proposed_placement(&frame).unwrap();assert_eq!(WindowOrganizer::positions(&frame),before);
  let mut direct=frame;let mut other=WindowOrganizer::default();other.act(Organize::Cascade,&mut direct);
  assert_eq!(proposal,WindowOrganizer::positions(&direct));
  o.act(Organize::PreviewApply,&mut frame);assert_eq!(WindowOrganizer::positions(&frame),proposal);
  o.act(Organize::Undo,&mut frame);assert_eq!(WindowOrganizer::positions(&frame),before);
  o.act(Organize::PreviewCascade,&mut frame);frame.windows[1].minimized=true;
  assert!(o.proposed_placement(&frame).is_none());
  o.act(Organize::PreviewApply,&mut frame);assert_eq!(WindowOrganizer::positions(&frame),before);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn center_preview_applies_both_axes_only_for_selected_window(){
 for (w,h) in [(640,480),(1280,800)] {
  let mut m=Manager::new(&fixture(w,h).wire()).unwrap();
  let original=m.frame;
  m.organizer.page=Some(OrganizerPage::PlacementPreview);m.organizer.target=1;
  m.activate_launcher_choice(10);
  let win=original.windows[1];
  let want=((w-win.width)/2,48+(h-90-win.height)/2);
  assert_eq!(m.organizer.proposed_placement(&m.frame),Some([WindowOrganizer::positions(&original)[0],want]));
  assert_eq!(m.frame,original);
  m.activate_launcher_choice(9);
  assert_eq!(WindowOrganizer::positions(&m.frame)[1],want);
  assert_eq!(m.frame.windows[0],original.windows[0]);
  assert_eq!(m.frame.front,original.front);
  m.organizer.act(Organize::Undo,&mut m.frame);assert_eq!(m.frame,original);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_focus_layout_review_apply_and_exact_restore_through_visible_controls(){
    for (w,h) in [(640,480),(1280,800)]{
        let mut m=Manager::new(&fixture(w,h).wire()).unwrap();
        let original=state(&m);
        click(&mut m,602,h-24);click(&mut m,94,h-72);
        assert_eq!(m.organizer.page,Some(OrganizerPage::FocusMode));
        assert!(!m.organizer.enabled(Organize::ApplyFocus,&m.frame,false));
        click(&mut m,278,h-255); // Review Terminal only, no action yet.
        assert_eq!(state(&m).windows,original.windows);assert_eq!(m.front(),original.front);
        assert_eq!(m.organizer.focus_layout.proposed(&m.frame,false).unwrap().front,2);
        click(&mut m,94,h-72); // Back cancels.
        assert!(!m.organizer.focus_layout.has_review());assert_eq!(state(&m).windows,original.windows);
        assert_eq!(m.launcher_focus,Some(12));
        m.control(b"K\n").unwrap(); // Reopen via keyboard at retained focus.
        click(&mut m,278,h-255);
        click(&mut m,278,h-72); // Apply explicitly.
        let focused=state(&m);
        assert_eq!(focused.front,2);assert!(focused.windows[0].minimized);assert!(!focused.windows[1].minimized);
        assert_eq!((focused.windows[1].x,focused.windows[1].y),((w-340)/2,48+(h-90-242)/2));
        assert_eq!((focused.windows[1].width,focused.windows[1].height),(340,242));
        assert_eq!(m.launcher_focus,Some(5));
        m.control(b"K\n").unwrap(); // Exact Restore with keyboard.
        assert_eq!(state(&m).windows,original.windows);assert_eq!(m.front(),original.front);
        assert!(!m.organizer.focus_layout.has_reference());
        click(&mut m,94,h-255); // Files-only focus also supported.
        click(&mut m,278,h-72);
        assert!(state(&m).windows[1].minimized);assert_eq!(m.front(),1);
        click(&mut m,470,h-72);assert_eq!(state(&m).windows,original.windows);
    }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn focus_layout_never_restores_over_later_accepted_focus_or_geometry(){
    let (w,h)=(640,480);
    let mut m=Manager::new(&fixture(w,h).wire()).unwrap();
    click(&mut m,602,h-24);click(&mut m,94,h-72);click(&mut m,278,h-255);click(&mut m,278,h-72);
    let focused=state(&m);assert_eq!(focused.front,2);
    // Close modal; direct app focus restores Files, making reference stale.
    m.control(b"Ka").unwrap();m.control(b"K1").unwrap();
    let changed=state(&m);
    click(&mut m,602,h-24);click(&mut m,94,h-72);
    assert!(m.organizer.focus_layout.has_reference());assert!(!m.organizer.focus_layout.can_restore(&m.frame,false));
    click(&mut m,470,h-72);assert_eq!(state(&m).windows,changed.windows);assert_eq!(m.front(),changed.front);
    click(&mut m,470,h-255);assert!(!m.organizer.focus_layout.has_reference());
    assert_eq!(state(&m).windows,changed.windows);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn focus_layout_full_large_labels_remain_readable_with_high_contrast(){
    use super::{font,HIGH_CONTRAST,STRONG_FOCUS};
    for (width,height) in [(640,480),(1280,800)]{
        for access in [0,HIGH_CONTRAST|STRONG_FOCUS]{
            let mut m=Manager::new(&fixture(width,height).wire()).unwrap();m.access=access;
            m.access_tools.apply(super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
            click(&mut m,602,height-25);click(&mut m,94,height-72);click(&mut m,278,height-255);
            pointer(&mut m,width-8,height/2,false);
            let ink=if access==0{0x263550}else{0xffffff};
            let fields:[(usize,u16,usize,&[u8]);6]=[
                (36,height-298,252,b"FOCUS LAYOUT"),(42,height-265,160,b"FOCUS FILES"),
                (496,height-200,120,b"HIDDEN"),(496,height-177,120,b"ACTIVE"),
                (42,height-131,220,b"FIXED CLIENT SIZE"),(270,height-131,336,b"REVIEW BEFORE APPLY"),
            ];
            for (x,y,count,label) in fields{
                let scale=if label.len()*18<=count{3}else{2};
                let pitch=if label.len()*scale*6<=count{scale*6}else{scale*5+1};
                for dy in 0..21{
                    let mut pixels=vec![0;usize::from(width)];
                    m.render_row(y+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                    for col in 0..count{
                        let index=col/pitch;let local=col%pitch;
                        let expected=index<label.len()&&local<5*scale&&font::glyph(label[index])[dy/3]&(1<<(4-local/scale))!=0;
                        assert_eq!(pixels[x+col]==ink,expected,"{width} {access} {x} {dy} {col}");
                    }
                }
            }
        }
    }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn focus_layout_existing_native_controls_switch_peer_and_preserve_exact_original_restore(){
    for (w,h) in [(640,480),(1280,800)]{
        let mut m=Manager::new(&fixture(w,h).wire()).unwrap();
        let baseline=state(&m);
        click(&mut m,602,h-24);click(&mut m,94,h-72);
        click(&mut m,278,h-255);click(&mut m,278,h-72);
        let terminal=state(&m);
        assert_eq!(terminal.front,2);
        assert!(m.organizer.enabled(Organize::PreviewFocus(0),&m.frame,false));
        assert!(!m.organizer.enabled(Organize::PreviewFocus(1),&m.frame,false));
        click(&mut m,94,h-255);
        assert_eq!(state(&m).windows,terminal.windows);
        assert_eq!(m.organizer.focus_layout.proposed(&m.frame,false).unwrap().front,1);
        click(&mut m,94,h-72); // Back only cancels the proposal.
        assert_eq!(state(&m).windows,terminal.windows);
        assert!(m.organizer.focus_layout.has_reference());
        m.control(b"K\n").unwrap();click(&mut m,94,h-255);click(&mut m,278,h-72);
        let files=state(&m);assert_eq!(files.front,1);
        assert!(files.windows[1].minimized);
        assert_eq!((files.windows[1].x,files.windows[1].y),(baseline.windows[1].x,baseline.windows[1].y));
        assert!(m.organizer.focus_layout.can_restore(&m.frame,false));
        click(&mut m,278,h-255);click(&mut m,278,h-72);
        assert_eq!(state(&m).windows,terminal.windows);assert_eq!(m.front(),2);
        m.control(b"K\n").unwrap();
        assert_eq!(state(&m).windows,baseline.windows);assert_eq!(m.front(),baseline.front);
        assert!(!m.organizer.focus_layout.has_reference());
    }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn focus_review_cancel_keeps_the_original_reference_and_restore_requires_the_baseline_table(){
    for (w,h) in [(640,480),(1280,800)]{
        let mut m=Manager::new(&fixture(w,h).wire()).unwrap();
        let baseline=state(&m);
        click(&mut m,602,h-24);click(&mut m,94,h-72);click(&mut m,278,h-255);
        assert!(m.organizer.enabled(Organize::ForgetFocus,&m.frame,false));
        click(&mut m,470,h-255);assert_eq!(m.organizer.page,Some(OrganizerPage::FocusMode));
        assert!(!m.organizer.focus_layout.has_review());assert_eq!(state(&m).windows,baseline.windows);
        click(&mut m,278,h-255);click(&mut m,278,h-72);
        let focus=state(&m);
        click(&mut m,94,h-255);
        assert!(!m.organizer.enabled(Organize::RestoreFocus,&m.frame,false));
        click(&mut m,470,h-72);assert_eq!(state(&m).windows,focus.windows);
        assert!(m.organizer.focus_layout.has_review());
        click(&mut m,470,h-255);
        assert_eq!(state(&m).windows,focus.windows);
        assert!(!m.organizer.focus_layout.has_review());assert!(m.organizer.focus_layout.can_restore(&m.frame,false));
        assert!(m.organizer.enabled(Organize::RestoreFocus,&m.frame,false));
        click(&mut m,470,h-72);assert_eq!(state(&m).windows,baseline.windows);
    }
}

#[test]
fn native_completed_drag_records_one_exact_undo_and_redo_without_focus_replay(){
 for (w,h) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(w,h).wire()).unwrap();
  let base=positions(&m);
  pointer(&mut m,60,85,true);
  pointer(&mut m,80,95,true);
  assert_eq!(m.organizer.undo,None);
  pointer(&mut m,140,130,true);
  pointer(&mut m,140,130,false);
  let moved=positions(&m);assert_ne!(base,moved);
  assert_eq!(m.organizer.undo,Some(base));
  assert_eq!(m.organizer.observed,Some(moved));
  click(&mut m,602,h-25);
  click(&mut m,445,h-217);
  click(&mut m,55,h-217);
  assert_eq!(positions(&m),base);
  click(&mut m,255,h-217);
  assert_eq!(positions(&m),moved);
  assert_eq!(m.front(),1);
 }
}

#[test]
fn native_drag_return_and_interruption_do_not_create_fake_placement_undo(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let base=positions(&m);
 pointer(&mut m,60,85,true);pointer(&mut m,100,125,true);
 pointer(&mut m,60,85,true);pointer(&mut m,60,85,false);
 assert_eq!(positions(&m),base);
 assert_eq!(m.organizer.undo,None);
 pointer(&mut m,60,85,true);pointer(&mut m,100,125,true);
 m.control(b"Ka").unwrap();pointer(&mut m,100,125,false);
 assert_eq!(m.organizer.undo,None);
}

#[test]
fn native_drag_snap_opt_in_only_moves_on_real_held_motion_and_is_undoable(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 let baseline=positions(&m);
 // Unsnapped drag continues to use the exact raw position.
 pointer(&mut m,60,85,true);pointer(&mut m,17,74,true);pointer(&mut m,17,74,false);
 assert_eq!(positions(&m)[0],(2,64));
 click(&mut m,602,575);click(&mut m,445,383);click(&mut m,55,383);click(&mut m,602,575);
 assert_eq!(positions(&m),baseline);
 // Enable without changing any geometry.
 click(&mut m,602,575);click(&mut m,275,528);
 assert!(m.organizer.drag_snap);assert_eq!(positions(&m),baseline);
 click(&mut m,602,575);
 pointer(&mut m,60,85,true);assert_eq!(positions(&m),baseline);
 pointer(&mut m,17,74,true);assert_eq!(positions(&m)[0].0,0);
 let snapped=positions(&m);
 pointer(&mut m,17,74,true);assert_eq!(positions(&m),snapped);
 pointer(&mut m,17,74,false);
 assert_eq!(m.organizer.undo,Some(baseline));
 assert_eq!(positions(&m)[1],baseline[1]);
 click(&mut m,602,575);click(&mut m,445,383);click(&mut m,55,383);click(&mut m,602,575);
 assert_eq!(positions(&m),baseline);
 // A stationary title press near an eligible edge can't snap on its own.
 pointer(&mut m,60,85,true);pointer(&mut m,17,74,true);pointer(&mut m,17,74,false);
 click(&mut m,602,575);click(&mut m,275,528);click(&mut m,602,575);
 assert!(!m.organizer.drag_snap);
}

#[test]
fn magnetic_snap_cue_is_transient_axis_specific_and_never_paints_client_content(){
 let mut m=Manager::new(&fixture(800,600).wire()).unwrap();
 m.organizer.drag_snap=true;
 pointer(&mut m,60,85,true);pointer(&mut m,17,74,true);
 assert_eq!(m.drag_snap_axes,1);
 assert_eq!(positions(&m)[0],(0,64));
 let mut row=[0u32;800];
 assert!(m.render_row(74,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).is_some());
 assert_eq!(row[1],0x69d8ff);
 pointer(&mut m,17,74,false);
 assert_eq!(m.drag_snap_axes,0);
 assert!(m.render_row(74,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).is_some());
 assert_ne!(row[1],0x69d8ff);
 pointer(&mut m,17,74,true);pointer(&mut m,19,74,true);
 m.quarantine_pointer();
 assert_eq!(m.drag_snap_axes,0);
}

#[test]
#[cfg(not(feature="slint-about"))]
fn native_drag_strength_control_is_session_only_and_independent_of_snap_enable_and_precision(){
 for (w,h) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(w,h).wire()).unwrap();
  let base=positions(&m);
  click(&mut m,602,h-24);
  assert_eq!(m.organizer.drag_strength,drag_snap::Strength::Standard);
  assert!(!m.organizer.drag_snap);
  click(&mut m,470,h-72);
  assert_eq!(m.organizer.drag_strength,drag_snap::Strength::Wide);
  assert!(!m.organizer.drag_snap);
  assert_eq!(positions(&m),base);assert_eq!(m.organizer.undo,None);
  // Activate the same focus using keyboard.
  m.control(b"K\n").unwrap();
  assert_eq!(m.organizer.drag_strength,drag_snap::Strength::Fine);
  assert_eq!(m.organizer.step(),8);
  click(&mut m,275,h-72);click(&mut m,602,h-24);
  // 6px lies outside Fine but inside Standard.
  pointer(&mut m,60,85,true);pointer(&mut m,21,85,true);pointer(&mut m,21,85,false);
  assert_eq!(positions(&m)[0].0,6);
  click(&mut m,602,h-24);click(&mut m,467,h-218);click(&mut m,85,h-218);
  click(&mut m,470,h-218);click(&mut m,470,h-72);
  assert_eq!(m.organizer.drag_strength,drag_snap::Strength::Standard);
  click(&mut m,602,h-24);
  pointer(&mut m,60,85,true);pointer(&mut m,21,85,true);pointer(&mut m,21,85,false);
  assert_eq!(positions(&m)[0].0,0);
  let fresh=Manager::new(&fixture(w,h).wire()).unwrap();
  assert!(!fresh.organizer.drag_snap);assert_eq!(fresh.organizer.drag_strength,drag_snap::Strength::Standard);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn snap_guide_is_distinct_from_persistent_accessible_window_focus_at_both_viewports(){
 use super::{HIGH_CONTRAST,STRONG_FOCUS};
 for (width,height) in [(640,480),(1280,800)]{
  for access in [0,HIGH_CONTRAST|STRONG_FOCUS]{
   let mut m=Manager::new(&fixture(width,height).wire()).unwrap();m.access=access;
   // Existing accessibility window-focus control enables persistent cues.
   m.access_tools.apply(super::desktop_accessibility_extra::WINDOW_FOCUS,&mut m.launcher_focus);
   assert!(m.access_tools.window_focus());
   m.organizer.drag_snap=true;
   pointer(&mut m,60,85,true);pointer(&mut m,17,74,true);
   let y=m.frame.windows[0].y+10;
   let mut row=vec![0u32;width as usize];
   m.render_row(y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   assert_eq!(row[1],0xffcf66);assert_eq!(row[0],0x10131c);
   pointer(&mut m,17,74,false);
   m.render_row(y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   assert_eq!(row[1],0x69d8ff); // Persistent focus remains; snap cue is gone.
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn magnetic_controls_fit_all_enlarged_glyphs_in_crystal_light_and_high_contrast(){
 use super::{font,HIGH_CONTRAST,STRONG_FOCUS};
 for (width,height) in [(640,480),(1280,800)]{
  for access in [0,HIGH_CONTRAST|STRONG_FOCUS]{
   let mut m=Manager::new(&fixture(width,height).wire()).unwrap();m.access=access;
   m.access_tools.apply(super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,602,height-24);
   for (step,strength) in [b"SNAP 8 PX".as_slice(),b"SNAP 16 PX",b"SNAP 4 PX"].iter().enumerate(){
    pointer(&mut m,width-8,100,false);
    for (x,span,text,foreground) in [
     (234usize,160usize,b"DRAG SNAP OFF".as_slice(),if access==0{0x263550}else{0xffffff}),
     (426,176,*strength,if access==0{0x263550}else{0xffffff}),
    ]{
     let scale=if text.len()*18<=span{3}else{2};
     for dy in 0..21{
      let mut row=vec![0u32;width as usize];
      m.render_row(height-84+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for col in 0..span{
       let i=col/(6*scale);let bit=col%(6*scale);
       let expected=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-bit/scale))!=0;
       assert_eq!(row[x+col]==foreground,expected,"{width} {access} {step} {dy} {col}");
      }
     }
    }
    click(&mut m,470,height-72);
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn magnetic_scope_switches_target_edges_without_changing_window_geometry_or_enabled_state(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let base=positions(&m);
  click(&mut m,602,height-24);click(&mut m,275,height-161);
  assert_eq!(m.organizer.drag_scope,drag_snap::Scope::Both);
  click(&mut m,275,height-179);
  assert_eq!(m.organizer.drag_scope,drag_snap::Scope::WorkArea);
  assert_eq!(positions(&m),base);assert!(!m.organizer.drag_snap);
  click(&mut m,94,height-179);click(&mut m,275,height-72);click(&mut m,602,height-24);
  pointer(&mut m,60,85,true);pointer(&mut m,252,85,true);pointer(&mut m,252,85,false);
  assert_eq!(positions(&m)[0].0,237); // No peer attraction.
  click(&mut m,602,height-24);click(&mut m,467,height-218);click(&mut m,85,height-218);
  click(&mut m,470,height-218);click(&mut m,275,height-161);
  click(&mut m,275,height-179);
  assert_eq!(m.organizer.drag_scope,drag_snap::Scope::Peer);assert!(m.organizer.drag_snap);
  for expected in [drag_snap::Scope::Both,drag_snap::Scope::WorkArea,drag_snap::Scope::Peer]{
   m.control(b"K\n").unwrap();assert_eq!(m.organizer.drag_scope,expected);
  }
  assert_eq!(positions(&m),base);
  click(&mut m,94,height-179);click(&mut m,602,height-24);
  pointer(&mut m,60,85,true);pointer(&mut m,252,85,true);pointer(&mut m,252,85,false);
  assert_eq!(positions(&m)[0].0,240); // Peer left edge.
  click(&mut m,602,height-24);click(&mut m,467,height-218);click(&mut m,85,height-218);
  click(&mut m,470,height-218);click(&mut m,275,height-161);click(&mut m,275,height-179);
  assert_eq!(m.organizer.drag_scope,drag_snap::Scope::Both);
  assert_eq!(positions(&m),base);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn visibility_page_hides_and_restores_either_retained_client_without_click_through(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let base=state(&m);
  click(&mut m,602,height-24);click(&mut m,500,height-296);
  assert_eq!(m.organizer.page,Some(OrganizerPage::Visibility));
  assert_eq!(state(&m).windows,base.windows);
  // Already-active Show Files is disabled. Tab wraps to valid Hide Files.
  assert!(!m.organizer.enabled(Organize::SetVisibility(0,true),&m.frame,false));
  click(&mut m,275,height-254);assert_eq!(state(&m).windows,base.windows);
  click(&mut m,94,height-254);
  assert!(m.frame.windows[0].minimized);assert_eq!(m.front(),2);
  assert!(!m.frame.windows[1].minimized);
  assert_eq!(m.launcher_focus,Some(1)); // Show Files
  assert!(!m.organizer.enabled(Organize::SetVisibility(0,false),&m.frame,false));
  m.control(b"K\n").unwrap();
  assert_eq!(state(&m).windows,base.windows);assert_eq!(m.front(),1);
  click(&mut m,94,height-217);assert!(m.frame.windows[1].minimized);assert_eq!(m.front(),1);
  assert_eq!(m.launcher_focus,Some(3));
  // Reveal both leaves currently active Files focused.
  click(&mut m,495,height-217);assert_eq!(state(&m).windows,base.windows);assert_eq!(m.front(),1);
  click(&mut m,94,height-254);
  click(&mut m,94,height-217); // Hiding only visible Terminal reveals Files.
  assert_eq!(m.front(),1);assert!(m.frame.windows[1].minimized);assert!(!m.frame.windows[0].minimized);
  m.control(b"K\n").unwrap();assert_eq!(m.front(),2);assert_eq!(state(&m).windows,base.windows);
  click(&mut m,94,height-72);
  assert_eq!(m.organizer.page,Some(OrganizerPage::Home));
  assert_eq!(m.launcher_focus,m.launcher_choices().iter().position(|&(_,a,_,_)|matches!(a,super::LauncherAction::OrganizerAction(Organize::Page(OrganizerPage::Visibility)))));
  assert_eq!(positions(&m),WindowOrganizer::positions(&base));
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn visibility_page_hiding_a_tiled_window_restores_floating_geometry_before_minimize(){
 let mut m=Manager::new(&fixture(1280,800).wire()).unwrap();
 let before=state(&m);
 m.toggle_tile_layout();assert!(m.floating.is_some());
 click(&mut m,602,776);click(&mut m,500,504);
 assert_eq!(m.organizer.page,Some(OrganizerPage::Visibility));
 click(&mut m,94,546);
 assert!(m.floating.is_none());assert!(m.frame.windows[0].minimized);assert_eq!(m.front(),2);
 assert_eq!(positions(&m),WindowOrganizer::positions(&before));
 m.control(b"K\n").unwrap();assert_eq!(m.frame.windows,before.windows);
 assert_eq!(m.front(),1);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn visibility_undo_redo_routes_restore_exact_flags_and_focus_and_keep_placement_history_separate(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let base=state(&m);
  // Establish independent position history first.
  pointer(&mut m,60,85,true);pointer(&mut m,90,100,true);pointer(&mut m,90,100,false);
  let moved=positions(&m);let placement_undo=m.organizer.undo;
  assert_eq!(placement_undo,Some(WindowOrganizer::positions(&base)));
  click(&mut m,602,height-24);click(&mut m,500,height-296);
  assert!(!m.organizer.enabled(Organize::VisibilityReplay(false),&m.frame,false));
  click(&mut m,94,height-254);let hidden=state(&m);
  assert!(hidden.windows[0].minimized);assert_eq!(hidden.front,2);
  click(&mut m,275,height-72);let restored=state(&m);
  assert_eq!(restored.front,1);assert!(!restored.windows[0].minimized);
  assert_eq!(positions(&m),moved);assert_eq!(m.organizer.undo,placement_undo);
  assert_eq!(m.launcher_focus,Some(7));
  m.control(b"K\n").unwrap();assert_eq!(state(&m).windows,hidden.windows);assert_eq!(m.front(),2);
  assert_eq!(m.launcher_focus,Some(6));
  // Show both creates its own undo, preserving active Terminal.
  click(&mut m,495,height-217);
  assert_eq!(m.front(),2);assert!(!m.frame.windows[0].minimized);
  m.control(b"K\n").unwrap();assert_eq!(m.frame.windows,hidden.windows);
  assert_eq!(positions(&m),moved);
  // No pointer or launcher-only changes invalidate the exact reference.
  click(&mut m,94,height-72);click(&mut m,602,height-24);
  click(&mut m,602,height-24);click(&mut m,500,height-296);
  assert!(m.organizer.enabled(Organize::VisibilityReplay(true),&m.frame,false));
  click(&mut m,495,height-72);assert!(!m.frame.windows[0].minimized);assert_eq!(m.front(),2);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn visibility_history_is_invalidated_after_external_focus_or_geometry_and_tiled_hide_has_no_false_undo(){
 let mut m=Manager::new(&fixture(1280,800).wire()).unwrap();
 click(&mut m,602,776);click(&mut m,500,504);click(&mut m,94,546);
 assert!(m.organizer.enabled(Organize::VisibilityReplay(false),&m.frame,false));
 click(&mut m,602,776);m.control(b"K1").unwrap(); // External Files restore.
 click(&mut m,602,776);click(&mut m,500,504);
 assert!(!m.organizer.enabled(Organize::VisibilityReplay(false),&m.frame,false));
 let current=state(&m);click(&mut m,275,728);assert_eq!(state(&m).windows,current.windows);assert_eq!(m.front(),current.front);
 click(&mut m,94,583); // hide Terminal, record reference.
 assert!(m.organizer.enabled(Organize::VisibilityReplay(false),&m.frame,false));
 click(&mut m,602,776);m.control(b"Kh").unwrap(); // External Files movement.
 click(&mut m,602,776);click(&mut m,500,504);
 assert!(!m.organizer.enabled(Organize::VisibilityReplay(false),&m.frame,false));
 click(&mut m,602,776);m.toggle_tile_layout();assert!(m.floating.is_some());
 click(&mut m,602,776);click(&mut m,500,504);click(&mut m,94,546);
 assert!(m.floating.is_none());assert!(m.frame.windows[0].minimized);
 assert!(!m.organizer.enabled(Organize::VisibilityReplay(false),&m.frame,false));
 assert_eq!(m.organizer.message,b"FLOATING RESTORED");
}

#[cfg(not(feature="slint-about"))]
#[test]
fn enlarged_visibility_history_labels_and_states_fit_both_palettes_and_viewports(){
 use super::{font,HIGH_CONTRAST,STRONG_FOCUS};
 for (width,height) in [(640,480),(1280,800)]{
  for access in [0,HIGH_CONTRAST|STRONG_FOCUS]{
   let mut m=Manager::new(&fixture(width,height).wire()).unwrap();m.access=access;
   m.access_tools.apply(super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,602,height-24);click(&mut m,500,height-296);click(&mut m,94,height-254);
   pointer(&mut m,width-8,100,false);
   let ink=if access==0{0x263550}else{0xffffff};
   let fields:[(usize,u16,usize,&[u8]);6]=[
    (36,height-298,252,b"WINDOW VISIBILITY"),
    (150,height-154,150,b"MINIMIZED"),
    (420,height-154,150,b"ACTIVE"),
    (234,height-84,160,b"UNDO VIS"),
    (426,height-84,176,b"REDO VIS"),
    (270,height-131,336,b"CLIENTS RETAINED"),
   ];
   for (x,y,span,label) in fields{
    let scale=if label.len()*18<=span{3}else{2};
    let pitch=if label.len()*6*scale<=span{6*scale}else{5*scale+1};
    for dy in 0..21{
     let mut row=vec![0u32;width as usize];
     m.render_row(y+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for col in 0..span{
      let i=col/pitch;let bit=col%pitch;
      let expected=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/3]&(1<<(4-bit/scale))!=0;
      assert_eq!(row[x+col]==ink,expected,"{width} {access} {x} {dy} {col}");
     }
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn visibility_history_preview_fields_are_exact_for_available_and_missing_targets(){
 use super::{font,HIGH_CONTRAST,STRONG_FOCUS};
 for (width,height) in [(640,480),(1280,800)]{
  for (large,access) in [(false,0),(true,0),(true,HIGH_CONTRAST|STRONG_FOCUS)]{
   let mut m=Manager::new(&fixture(width,height).wire()).unwrap();m.access=access;
   if large{m.access_tools.apply(super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
   click(&mut m,602,height-24);click(&mut m,500,height-296);
   let verify=|m:&mut Manager,expected:[[&[u8];2];2]|{
    pointer(m,width-8,100,false);
    let ink=if access==0{0x263550}else{0xffffff};
    for line in 0..2{
     let y=height-198+line as u16*23;
     for (x,span,label) in [(42usize,132usize,if line==0{b"UNDO FILES".as_slice()}else{b"REDO FILES".as_slice()}),(180,130,expected[line][0]),(312,106,b"TERM"),(420,150,expected[line][1])]{
      let scale=if large&&label.len()*18<=span{3}else{2};let vertical=if large{3}else{2};
      let pitch=if label.len()*6*scale<=span{6*scale}else{5*scale+1};
      for dy in 0..7*vertical{
       let mut pixels=vec![0u32;width as usize];
       m.render_row(y+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for col in 0..span{
        let i=col/pitch;let bit=col%pitch;
        let lit=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/vertical]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[x+col]==ink,lit,"{width} {access} line {line} x {x} dy {dy} col {col}");
       }
      }
     }
    }
   };
   verify(&mut m,[[b"NONE",b"NONE"],[b"NONE",b"NONE"]]);
   click(&mut m,94,height-254);
   verify(&mut m,[[b"ACTIVE",b"VISIBLE"],[b"NONE",b"NONE"]]);
   click(&mut m,275,height-72);
   verify(&mut m,[[b"NONE",b"NONE"],[b"MINIMIZED",b"ACTIVE"]]);
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_per_window_drag_lock_blocks_only_title_motion_and_preserves_explicit_controls(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let baseline=positions(&m);
  click(&mut m,602,height-24);click(&mut m,94,height-161);
  assert_eq!(m.organizer.page,Some(OrganizerPage::Precision));
  click(&mut m,94,height-72);assert_eq!(m.organizer.drag_lock,[true,false]);
  assert_eq!(positions(&m),baseline);
  click(&mut m,602,height-24);
  pointer(&mut m,60,85,true);pointer(&mut m,120,105,true);pointer(&mut m,120,105,false);
  assert_eq!(positions(&m),baseline);assert!(m.drag.is_none());assert!(m.organizer.undo.is_none());
  // The peer remains freely movable; the locked Files client can focus.
  pointer(&mut m,400,160,true);pointer(&mut m,420,175,true);pointer(&mut m,420,175,false);
  assert_eq!(m.front(),2);assert_ne!(positions(&m)[1],baseline[1]);assert_eq!(positions(&m)[0],baseline[0]);
  click(&mut m,60,85);assert_eq!(m.front(),1);
  // Explicit keyboard/Organizer positioning is allowed despite drag lock.
  click(&mut m,602,height-24);click(&mut m,94,height-161);
  click(&mut m,278,height-254);
  assert_eq!(positions(&m)[0].0,baseline[0].0+8);
  click(&mut m,275,height-72);assert_eq!(m.organizer.drag_lock,[true,true]);
  m.control(b"K\n").unwrap();assert_eq!(m.organizer.drag_lock,[true,false]);
  click(&mut m,94,height-72);assert_eq!(m.organizer.drag_lock,[false,false]);
  click(&mut m,602,height-24);
  let before=positions(&m);let w=m.frame.windows[0];
  pointer(&mut m,w.x+15,w.y+10,true);pointer(&mut m,w.x+35,w.y+20,true);pointer(&mut m,w.x+35,w.y+20,false);
  assert_eq!(positions(&m)[0],(before[0].0+20,before[0].1+10));
  assert_eq!(Manager::new(&fixture(width,height).wire()).unwrap().organizer.drag_lock,[false,false]);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn drag_lock_pin_cue_uses_only_reserved_title_pixels_and_clears_on_unlock(){
 use super::HIGH_CONTRAST;
 const PIN:[u16;12]=[0x000,0x1f8,0x088,0x090,0x090,0x090,0x108,0x3fc,0x020,0x020,0x020,0x000];
 for (width,height) in [(640,480),(1280,800)]{
  for access in [0,HIGH_CONTRAST]{
   let mut m=Manager::new(&fixture(width,height).wire()).unwrap();m.access=access;
   let w=m.frame.windows[0];let x=usize::from(w.x+w.width-76);let top=w.y+12;
   let mut before=Vec::new();
   for dy in 0..12{let mut pixels=vec![0;usize::from(width)];m.render_row(top+dy,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();before.push(pixels);}
   m.organizer.drag_lock[0]=true;
   let ink=if access==0{0x263550}else{0xffffff};
   for dy in 0..12{let mut pixels=vec![0;usize::from(width)];m.render_row(top+dy,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    for col in 0..usize::from(width){
     let lit=(x..x+12).contains(&col)&&PIN[usize::from(dy)]&(1<<(col-x))!=0;
     assert_eq!(pixels[col],if lit{ink}else{before[usize::from(dy)][col]});
    }
   }
   m.organizer.drag_lock[0]=false;
   for dy in 0..12{let mut pixels=vec![0;usize::from(width)];m.render_row(top+dy,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();assert_eq!(pixels,before[usize::from(dy)]);}
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_drag_axis_controls_use_capture_origin_and_never_snap_disallowed_motion(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let base=positions(&m);
  click(&mut m,602,height-24);click(&mut m,275,height-161);
  click(&mut m,475,height-179);assert_eq!(m.organizer.drag_axis,drag_snap::Axis::Horizontal);
  assert_eq!(positions(&m),base);
  click(&mut m,94,height-179);click(&mut m,275,height-72);click(&mut m,602,height-24);
  assert!(m.organizer.drag_snap);
  // Diagonal motion may attract X near the legal left edge, but Y stays
  // at the actual capture origin even across subsequent packets.
  pointer(&mut m,60,85,true);pointer(&mut m,17,59,true);
  assert_eq!(positions(&m)[0],(0,75));assert_eq!(m.drag_snap_axes,1);
  pointer(&mut m,17,100,true);assert_eq!(positions(&m)[0],(0,75));
  pointer(&mut m,17,100,false);assert_eq!(positions(&m)[0],(0,75));
  assert_eq!(m.organizer.undo,Some(base));
  click(&mut m,602,height-24);click(&mut m,467,height-218);click(&mut m,85,height-218);
  click(&mut m,470,height-218);click(&mut m,275,height-161);
  click(&mut m,475,height-179);assert_eq!(m.organizer.drag_axis,drag_snap::Axis::Vertical);
  click(&mut m,94,height-179);click(&mut m,602,height-24);
  pointer(&mut m,60,85,true);pointer(&mut m,17,59,true);
  assert_eq!(positions(&m)[0],(45,48));assert_eq!(m.drag_snap_axes,2);
  pointer(&mut m,100,59,true);assert_eq!(positions(&m)[0],(45,48));
  pointer(&mut m,100,59,false);
  click(&mut m,602,height-24);click(&mut m,467,height-218);click(&mut m,85,height-218);
  click(&mut m,470,height-218);click(&mut m,275,height-161);
  click(&mut m,475,height-179);assert_eq!(m.organizer.drag_axis,drag_snap::Axis::Free);
  assert_eq!(positions(&m),base);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn reset_drag_preferences_is_reversible_and_independent_of_placement_history_and_step(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let baseline=positions(&m);
  click(&mut m,602,height-24);click(&mut m,275,height-72);click(&mut m,475,height-72);
  click(&mut m,275,height-161);click(&mut m,275,height-179);click(&mut m,475,height-179);
  click(&mut m,94,height-179);click(&mut m,94,height-161);
  click(&mut m,475,height-254); // precision step 1
  click(&mut m,94,height-72);
  let before=m.organizer.drag_preferences();assert!(before.enabled);assert_eq!(before.locked,[true,false]);
  assert_eq!(m.organizer.step(),1);assert_eq!(positions(&m),baseline);
  click(&mut m,475,height-72);assert_eq!(m.organizer.drag_preferences(),drag_snap::Preferences::default());
  assert_eq!(m.organizer.step(),1);assert_eq!(positions(&m),baseline);
  assert!(m.organizer.drag_reset.can_undo(m.organizer.drag_preferences()));
  m.control(b"K\n").unwrap();assert_eq!(m.organizer.drag_preferences(),before);
  assert_eq!(m.organizer.step(),1);assert_eq!(positions(&m),baseline);
  click(&mut m,475,height-72);assert_eq!(m.organizer.drag_preferences(),drag_snap::Preferences::default());
  click(&mut m,275,height-72);assert!(!m.organizer.drag_reset.can_undo(m.organizer.drag_preferences()));
  click(&mut m,475,height-72);m.control(b"K\n").unwrap();
  assert_eq!(m.organizer.drag_preferences().locked,[false,true]);
  assert!(!m.organizer.drag_preferences().enabled);assert_eq!(positions(&m),baseline);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn consolidated_drag_controls_share_real_preferences_and_return_to_precision_anchor(){
 for (width,height) in [(640,480),(1280,800)]{
  let mut m=Manager::new(&fixture(width,height).wire()).unwrap();
  let before=positions(&m);
  click(&mut m,602,height-24);click(&mut m,94,height-161);click(&mut m,500,height-296);
  assert_eq!(m.organizer.page,Some(OrganizerPage::DragSettings));
  assert_eq!(m.organizer.drag_preferences(),drag_snap::Preferences::default());
  for (x,y) in [(94,height-254),(275,height-254),(475,height-254),(94,height-217),(275,height-217),(475,height-217)]{
   click(&mut m,x,y);
  }
  let expected=drag_snap::Preferences{enabled:true,strength:drag_snap::Strength::Wide,scope:drag_snap::Scope::WorkArea,axis:drag_snap::Axis::Horizontal,locked:[true,true]};
  assert_eq!(m.organizer.drag_preferences(),expected);assert_eq!(positions(&m),before);
  click(&mut m,475,height-72);assert_eq!(m.organizer.drag_preferences(),drag_snap::Preferences::default());
  m.control(b"K\n").unwrap();assert_eq!(m.organizer.drag_preferences(),expected);
  click(&mut m,94,height-72);
  assert_eq!(m.organizer.page,Some(OrganizerPage::Precision));
  assert_eq!(m.launcher_focus,m.launcher_choices().iter().position(|&(_,a,_,_)|matches!(a,super::LauncherAction::OrganizerAction(Organize::Page(OrganizerPage::DragSettings)))));
  m.control(b"K\n").unwrap();assert_eq!(m.organizer.page,Some(OrganizerPage::DragSettings));
  assert_eq!(m.organizer.drag_preferences(),expected);assert_eq!(positions(&m),before);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn consolidated_drag_page_enlarged_labels_are_complete_and_disjoint_at_both_sizes(){
 use super::{font,HIGH_CONTRAST,STRONG_FOCUS};
 for (width,height) in [(640,480),(1280,800)]{
  for access in [0,HIGH_CONTRAST|STRONG_FOCUS]{
   let mut m=Manager::new(&fixture(width,height).wire()).unwrap();m.access=access;
   m.access_tools.apply(super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,602,height-24);click(&mut m,94,height-161);click(&mut m,500,height-296);
   // Read every enlarged control, status and explanation on the actual
   // render path rather than estimating widths from label length.
   pointer(&mut m,width-8,100,false);
   let ink=if access==0{0x263550}else{0xffffff};
   let fields:[(usize,u16,usize,&[u8]);10]=[
    (36,height-298,252,b"DRAG SETTINGS"),
    (42,height-265,160,b"DRAG SNAP OFF"),(234,height-265,160,b"SNAP 8 PX"),(426,height-265,176,b"SNAP BOTH"),
    (42,height-228,160,b"AXIS FREE"),(234,height-228,160,b"FILES DRAG ON"),(426,height-228,176,b"TERM DRAG ON"),
    (42,height-198,564,b"TITLE DRAG PREFERENCES"),
    (42,height-175,564,b"EXPLICIT PLACEMENT STILL WORKS"),
    (426,height-84,176,b"RESET DRAG"),
   ];
   for (x,y,span,label) in fields{
    let scale=if label.len()*18<=span{3}else{2};
    let pitch=if label.len()*6*scale<=span{6*scale}else{5*scale+1};
    for dy in 0..21{
     let mut row=vec![0u32;width as usize];m.render_row(y+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for col in 0..span{
      let i=col/pitch;let bit=col%pitch;
      let lit=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/3]&(1<<(4-bit/scale))!=0;
      assert_eq!(row[x+col]==ink,lit,"{width} {access} {x} {dy} {col}");
     }
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_released_hover_matches_full_transaction_for_edges_tiling_minimize_and_focus(){
 for (w,h) in [(640,480),(1280,800)]{
  let mut a=Manager::new(&fixture(w,h).wire()).unwrap();let mut b=a.clone();
  let requests:[&[u8];8]=[b"K2",b"Km",b"Kr",b"K1",b"Ka",b"Kg",b"Ka",b"K2"];
  for preceding in requests{
   assert_eq!(a.control(preceding),b.control_transaction(preceding));
   for (x,y,mask) in [(0,0,0),(w-1,h-1,0),(45,75,0),(45,75,0),(w,h-1,0),(w-1,h,0),(w/2,h/2,4),(w/2,h/2,2)]{
    let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();let packet=[b'M',xl,xh,yl,yh,mask];
    assert_eq!(a.control(&packet),b.control_transaction(&packet));
    assert_eq!(a.wire(),b.wire());assert_eq!(a.acknowledgement_mode(),b.acknowledgement_mode());
    assert_eq!(a.drag,b.drag);assert_eq!(a.down,b.down);assert_eq!(a.recovery_release,b.recovery_release);
    assert_eq!(a.client_action,b.client_action);assert_eq!(a.open_notes,b.open_notes);
    for row in [0,48,75,y.min(h-1),h-34,h-1]{
     let mut actual=vec![0;w as usize];let mut reference=actual.clone();
     a.render_row(row,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     b.render_row(row,&mut reference,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     assert_eq!(actual,reference,"{w}x{h} row {row}: {packet:?}");
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn hover_optimization_never_reinterprets_held_drag_or_quarantine_release(){
 let mut a=Manager::new(&fixture(1280,800).wire()).unwrap();let mut b=a.clone();
 let mut step=|a:&mut Manager,b:&mut Manager,x:u16,y:u16,mask:u8|{
  let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();let packet=[b'M',xl,xh,yl,yh,mask];
  assert_eq!(a.control(&packet),b.control_transaction(&packet));
  assert_eq!(a.wire(),b.wire());assert_eq!(a.drag,b.drag);assert_eq!(a.drag_origin,b.drag_origin);
  assert_eq!(a.down,b.down);assert_eq!(a.recovery_release,b.recovery_release);
  assert_eq!(a.drag_snap_axes,b.drag_snap_axes);
 };
 // Explicit tile button and release, then free hover across the tile.
 step(&mut a,&mut b,320,90,1);step(&mut a,&mut b,320,90,0);
 assert!(a.floating.is_some());assert!(b.floating.is_some());
 step(&mut a,&mut b,700,150,0);step(&mut a,&mut b,100,50,0);
 // Restore using the same current tile button, then drag an actual title.
 let win=a.frame.windows[0];let x=win.x+win.width-20;let y=win.y+15;
 step(&mut a,&mut b,x,y,1);step(&mut a,&mut b,x,y,0);
 assert!(a.floating.is_none());let win=a.frame.windows[0];
 step(&mut a,&mut b,win.x+20,win.y+10,1);
 assert!(a.drag.is_some());
 step(&mut a,&mut b,win.x+50,win.y+30,1);
 a.quarantine_pointer();b.quarantine_pointer();
 let before=a.frame.windows;
 step(&mut a,&mut b,800,400,1);assert_eq!(a.frame.windows,before);
 step(&mut a,&mut b,900,500,0);assert_eq!(a.frame.windows,before);
 step(&mut a,&mut b,950,550,0);assert_eq!(a.frame.windows,before);
 assert!(!a.recovery_release&&!a.down);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn released_modal_motion_preserves_guided_move_evidence_and_switcher_hover(){
 use super::{SettingsPage,help};
 for (w,h) in [(640,480),(1280,800)]{
  let mut a=Manager::new(&fixture(w,h).wire()).unwrap();
  a.set_launcher(true);a.settings=Some(SettingsPage::Guide(help::Page::Practice(0)));
  let mut b=a.clone();
  for (x,y) in [(w-1,0),(100,h-160),(100,h-160),(w/2,h/2)]{
   let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();let req=[b'M',xl,xh,yl,yh,0];
   assert_eq!(a.control(&req),b.control_transaction(&req));assert_eq!(a.wire(),b.wire());
   assert!(a.settings==b.settings);
  }
  assert!(matches!(a.settings,Some(SettingsPage::Guide(help::Page::Practice(bits))) if bits&help::MOVE!=0));
  a.set_launcher(false);b.set_launcher(false);
  assert_eq!(a.control(b"WO"),b.control_transaction(b"WO"));
  for (x,y) in [(w/2-85,h/2),(w/2+85,h/2),(2,2)]{
   let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();let req=[b'M',xl,xh,yl,yh,0];
   assert_eq!(a.control(&req),b.control_transaction(&req));
   for row in [h/2-70,h/2,h/2+70]{
    let mut left=vec![0;w as usize];let mut right=left.clone();
    a.render_row(row,&mut left,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    b.render_row(row,&mut right,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert_eq!(left,right);
   }
  }
 }
}
