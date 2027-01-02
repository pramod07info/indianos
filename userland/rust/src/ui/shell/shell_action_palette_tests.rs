use super::*;
const ROUTE_COUNT:usize=if cfg!(feature="slint-about"){8}else{32};
fn manager()->Manager{
 let mut bytes=[0u8;64];
 bytes[..4].copy_from_slice(b"IWM1");
 bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
 bytes[8..10].copy_from_slice(&800u16.to_le_bytes());
 bytes[10..12].copy_from_slice(&600u16.to_le_bytes());
 bytes[12]=1;
 for (at,x,y) in [(16,45u16,75u16),(32,360,260)]{
  for (i,v) in [(0,x),(2,y),(4,320),(6,240)]{bytes[at+i..at+i+2].copy_from_slice(&v.to_le_bytes());}
  bytes[at+8]=1;
 }
 bytes[48..50].copy_from_slice(&400u16.to_le_bytes());
 bytes[50..52].copy_from_slice(&300u16.to_le_bytes());
 Manager::new(&bytes).unwrap()
}
fn type_bytes(m:&mut Manager,q:&[u8]){
 for &b in q{m.control(&[b'Q',b]).unwrap();}
}
fn click(m:&mut Manager,x:u16,y:u16){
 for buttons in [1,0]{
  m.control(&[b'M',x as u8,(x>>8) as u8,y as u8,(y>>8) as u8,buttons]).unwrap();
 }
}
fn app_search(m:&mut Manager){
 m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
}

#[test]
fn palette_ranks_exact_titles_and_combined_keywords_and_bounds_pages(){
 let mut p=ActionPalette::new();
 assert_eq!(p.count(),ROUTE_COUNT);
 assert_eq!(p.item(0).unwrap().target,CommandTarget::Files);
 assert!(p.item(4).is_none());
 assert_eq!(&p.page_status(),if cfg!(feature="slint-about"){b"8 RESULTS  1/2 "}else{b"32 RESULTS 1/8 "});
 assert!(!p.move_page(false));
 assert!(p.move_page(true));
 assert_eq!(&p.page_status(),if cfg!(feature="slint-about"){b"8 RESULTS  2/2 "}else{b"32 RESULTS 2/8 "});
 assert_eq!(p.item(0).unwrap().target,CommandTarget::Accessibility);
 #[cfg(not(feature="slint-about"))]
 {
  assert!(p.move_page(true));
  assert_eq!(&p.page_status(),b"32 RESULTS 3/8 ");
  assert_eq!(p.item(0).unwrap().target,CommandTarget::Organizer);
  assert_eq!(p.item(3).unwrap().target,CommandTarget::ScreenCheck);
  assert!(p.move_page(true));
  assert_eq!(&p.page_status(),b"32 RESULTS 4/8 ");
  assert_eq!(p.item(0).unwrap().target,CommandTarget::LayoutReview);
  assert_eq!(p.item(1).unwrap().target,CommandTarget::Checkpoint);
  assert_eq!(p.item(2).unwrap().target,CommandTarget::ThemeStudio);
  assert_eq!(p.item(3).unwrap().target,CommandTarget::ThemeRecipes);
  assert!(p.move_page(true));
  assert_eq!(&p.page_status(),b"32 RESULTS 5/8 ");
  assert_eq!(p.item(0).unwrap().target,CommandTarget::DesktopTour);
  assert_eq!(p.item(3).unwrap().target,CommandTarget::WindowOverlap);
  assert!(p.move_page(true));
  assert_eq!(&p.page_status(),b"32 RESULTS 6/8 ");
  assert_eq!(p.item(0).unwrap().target,CommandTarget::Notes);
  assert_eq!(p.item(1).unwrap().target,CommandTarget::Calculator);
  assert_eq!(p.item(2).unwrap().target,CommandTarget::Converter);
  assert_eq!(p.item(3).unwrap().target,CommandTarget::Capacity);
  assert!(p.move_page(true));assert_eq!(&p.page_status(),b"32 RESULTS 7/8 ");
  assert_eq!(p.item(0).unwrap().target,CommandTarget::DockQuick);
  assert_eq!(p.item(1).unwrap().target,CommandTarget::DockPins);assert_eq!(p.item(2).unwrap().target,CommandTarget::HindiLabels);assert_eq!(p.item(3).unwrap().target,CommandTarget::SessionChanges);
  assert!(p.move_page(true));assert_eq!(&p.page_status(),b"32 RESULTS 8/8 ");
  assert_eq!(p.item(0).unwrap().target,CommandTarget::FocusLayout);assert_eq!(p.item(1).unwrap().target,CommandTarget::DecimalMode);assert_eq!(p.item(2).unwrap().target,CommandTarget::WindowVisibility);assert_eq!(p.item(3).unwrap().target,CommandTarget::UnitConversions);
 }
 assert!(!p.move_page(true));
 for &b in b"view contrast"{p.key(b);}
 assert_eq!(&p.page_status(),b"1 RESULTS  1/1 ");
 assert_eq!(p.single().unwrap().target,CommandTarget::Accessibility);
 p.key(0);
 for &b in b"open term"{p.key(b);}
 assert_eq!(p.single().unwrap().target,CommandTarget::Terminal);
 for _ in 0..32{p.key(b'x');}
 assert_eq!(p.query().len(),16);
 assert_eq!(p.count(),0);
 assert_eq!(&p.page_status(),b"0 RESULTS  0/0 ");
 p.key(8);
 #[cfg(not(feature="slint-about"))] {assert_eq!(p.query().len(),16);assert!(!p.rejected());p.key(8);}
 assert_eq!(p.query().len(),15);
}

#[test]
fn command_palette_preserves_app_query_on_back_and_safe_clear(){
 let mut m=manager();
 app_search(&mut m);
 type_bytes(&mut m,b"fi");
 click(&mut m,260,360); // Command entry in the app search title.
 assert_eq!(m.command_palette().unwrap().count(),ROUTE_COUNT);
 type_bytes(&mut m,b"9");
 assert_eq!(m.command_palette().unwrap().count(),0);
 click(&mut m,230,327); // Clear command filter, not the saved app query.
 assert_eq!(m.command_palette().unwrap().count(),ROUTE_COUNT);
 click(&mut m,100,327); // Back to app search.
 assert!(m.command_palette().is_none());
 assert_eq!(m.app_search.as_ref().unwrap().query(),b"FI");
 m.control(b"K\n").unwrap();
 assert_eq!(m.launcher_mode(),0);
 assert_eq!(m.front(),1);
}

#[test]
fn typed_mode_unique_keyboard_action_and_disabled_choices_do_not_activate_an_app(){
 let mut m=manager();
 app_search(&mut m);
 type_bytes(&mut m,b"commands");
 m.control(b"K\n").unwrap();
 assert_eq!(m.command_palette().unwrap().count(),ROUTE_COUNT);
 m.control(b"K\n").unwrap(); // Ambiguous, no selection.
 assert_eq!(m.front(),1);
 assert_eq!(m.launcher_mode(),2);
 click(&mut m,298,520); // Next page.
 assert_eq!(m.command_palette().unwrap().item(0).unwrap().target,CommandTarget::Accessibility);
 #[cfg(not(feature="slint-about"))]
 {
  type_bytes(&mut m,b"layout");assert_eq!(m.command_palette().unwrap().count(),2);
  for _ in 0..6{m.control(&[b'Q',8]).unwrap();}
 }
 type_bytes(&mut m,b"display layout");
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::Display);
 m.control(b"K\n").unwrap();
 assert_eq!(m.launcher_mode(),4);
 assert_eq!(m.front(),1);
 assert!(m.settings==Some(SettingsPage::Display));
}

#[test]
fn command_click_uses_existing_terminal_restore_and_loss_forgets_modal_input(){
 let mut m=manager();
 m.control(b"K2").unwrap();m.control(b"Km").unwrap(); // Minimize Terminal.
 app_search(&mut m);
 click(&mut m,260,360);
 type_bytes(&mut m,b"console");
 click(&mut m,100,390);
 assert_eq!(m.front(),2);
 assert_eq!(m.launcher_mode(),0);
 assert_eq!(m.wire()[40],1);
 app_search(&mut m);
 type_bytes(&mut m,b"commands");
 m.control(b"K\n").unwrap();
 type_bytes(&mut m,b"layout");
 m.control(&[b'Q',0]).unwrap();
 assert_eq!(m.launcher_mode(),2);
 assert!(m.command_palette().is_none());
 assert!(m.app_search.as_ref().unwrap().query().is_empty());
 assert_eq!(m.front(),2);
}

#[test]
fn about_search_alias_opens_the_native_panel_without_changing_active_app() {
 let mut m=manager();
 m.control(b"K2").unwrap();
 app_search(&mut m);
 click(&mut m,260,360);
 type_bytes(&mut m,b"system info");
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::About);
 m.control(b"K\n").unwrap();
 assert!(m.command_palette().is_none());
 assert!(m.settings==Some(SettingsPage::About));
 assert_eq!(m.front(),2);
}


#[cfg(not(feature="slint-about"))]
#[test]
fn indexed_native_tools_open_without_mutating_windows_or_focus(){
 for (query,target) in [(b"arrange".as_slice(),CommandTarget::Organizer),
                         (b"status tray",CommandTarget::Status),
                         (b"desktop fit",CommandTarget::WindowGuide),
                         (b"tones sample",CommandTarget::ScreenCheck)]{
  let mut m=manager();
  m.control(b"K2").unwrap();
  let before=m.frame.windows;
  let access=m.access;
  app_search(&mut m);
  click(&mut m,260,360);
  type_bytes(&mut m,query);
  assert_eq!(m.command_palette().unwrap().single().unwrap().target,target);
  m.control(b"K\n").unwrap();
  assert!(m.command_palette().is_none());
  assert_eq!(m.launcher_mode(),4);
  assert_eq!(m.front(),2);
  assert_eq!(m.frame.windows,before);
  assert_eq!(m.access,access);
  match target{
   CommandTarget::Organizer=>assert!(m.organizer.page==Some(OrganizerPage::Home)),
   CommandTarget::Status=>assert!(m.status_tray.is_open()),
   CommandTarget::WindowGuide=>assert!(m.settings==Some(SettingsPage::LayoutGuide)),
   CommandTarget::ScreenCheck=>assert!(m.settings==Some(SettingsPage::ScreenCheck(screen_check::Pattern::Tones))),
   _=>unreachable!(),
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn reference_shortcuts_open_existing_read_only_pages_and_preserve_reference_state(){
 let mut m=manager();
 let before=m.frame.windows;
 app_search(&mut m);click(&mut m,260,360);
 type_bytes(&mut m,b"saved positions");
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::LayoutReview);
 m.control(b"K\n").unwrap();
 assert_eq!(m.organizer.page,Some(OrganizerPage::Review));
 assert!(!m.organizer.enabled(Organize::Apply,&m.frame,false));
 assert_eq!(m.frame.windows,before);
 click(&mut m,70,420); // Review back lands in Memory.
 assert_eq!(m.organizer.page,Some(OrganizerPage::Memory));
 m.control(b"Ka").unwrap();
 app_search(&mut m);click(&mut m,260,360);
 type_bytes(&mut m,b"checkpoint");
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::Checkpoint);
 m.control(b"K\n").unwrap();
 assert!(m.status_tray.is_open());
 assert_eq!(m.frame.windows,before);
 assert_eq!(m.front(),1);
 m.status_tray.advance(false);
 assert!(m.status_tray.focused()==Some(StatusAction::Back));
 m.status_tray.advance(false);
 assert!(m.status_tray.focused()==Some(StatusAction::CaptureCheckpoint));
}

#[cfg(not(feature="slint-about"))]
#[test]
fn parked_palette_preserves_page_query_and_rules_without_running_action(){
 let mut m=manager();
 let initial=m.frame.windows;
 app_search(&mut m);type_bytes(&mut m,b"fi");
 click(&mut m,260,360);
 click(&mut m,90,177); // Scope Apps.
 click(&mut m,90,177); // Scope Views.
 click(&mut m,250,520); // Next page.
 let page=m.command_palette().unwrap().page_status();
 click(&mut m,90,327); // Park palette.
 assert!(m.command_palette().is_none());
 assert_eq!(m.app_search.as_ref().unwrap().query(),b"FI");
 assert_eq!(m.app_search.as_ref().unwrap().visible_apps(),[true,false,false]);
 click(&mut m,230,400); // Clear ordinary app query.
 type_bytes(&mut m,b"term");
 click(&mut m,260,360); // Resume.
 let p=m.command_palette().unwrap();
 assert_eq!(p.page_status(),page);
 assert_eq!(p.label(CommandRefine::Scope),b"SCOPE VIEWS");
 type_bytes(&mut m,b"help");
 click(&mut m,90,327);
 assert_eq!(m.app_search.as_ref().unwrap().query(),b"TERM");
 assert_eq!(m.app_search.as_ref().unwrap().visible_apps(),[false,true,false]);
 click(&mut m,260,360);
 assert_eq!(m.command_palette().unwrap().query(),b"HELP");
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::Shortcuts);
 assert_eq!(m.frame.windows,initial);
 assert_eq!(m.front(),1);
 m.control(&[b'Q',0]).unwrap(); // Recovery drops parked and active input.
 assert!(m.command_palette().is_none());
 click(&mut m,260,360);
 assert_eq!(m.command_palette().unwrap().query(),b"");
 assert_eq!(m.command_palette().unwrap().count(),ROUTE_COUNT);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn rule_recovery_control_is_pointer_and_keyboard_accessible_and_keeps_query(){
 let mut m=manager();
 app_search(&mut m);click(&mut m,260,360);
 type_bytes(&mut m,b"help");
 click(&mut m,250,197); // Toggle aliases.
 assert_eq!(m.command_palette().unwrap().count(),0);
 click(&mut m,250,257); // Undo filter.
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::Shortcuts);
 assert_eq!(m.command_palette().unwrap().query(),b"HELP");
 // Focus remains on the same enabled button; Enter redoes the rule only.
 m.control(b"K\n").unwrap();
 assert_eq!(m.command_palette().unwrap().count(),0);
 assert_eq!(m.launcher_mode(),2);
 assert_eq!(m.front(),1);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn recovery_and_resume_labels_fit_both_viewports_and_contrasts(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());
  wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());
  wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,height-240);
  type_bytes(&mut m,b"help");
  click(&mut m,250,height-403);
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for (undo,label) in [(true,b"UNDO FILTER".as_slice()),(false,b"REDO FILTER")]{
    let top=i32::from(height)-351;let x=205;
    for y in top..top+14{
     let mut actual=vec![0;usize::from(width)];
     m.render_row(y as u16,&mut actual,[0x00ff0000,0x0000ff00,0x000000ff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];
     SceneRow{y,pixels:&mut expected}.text(x,top,label,ink);
     let end=x as usize+label.len()*12;
     assert!(actual[x as usize..end].iter().zip(expected[x as usize..end].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),
       "filter recovery glyphs differ at {width} {height} row {y} undo {undo}");
    }
    click(&mut m,250,height-343);
    let x=width-30;
    m.control(&[b'M',x as u8,(x>>8) as u8,100,0,0]).unwrap();
   }
  }
  click(&mut m,90,height-273);
  let pointer_x=width-30;
  m.control(&[b'M',pointer_x as u8,(pointer_x>>8) as u8,100,0,0]).unwrap();
  assert!(m.app_search.as_ref().unwrap().commands_parked);
  let x=235;let top=i32::from(height)-245;let ink=0xffffff;
  for y in top..top+14{
   let mut actual=vec![0;usize::from(width)];
   m.render_row(y as u16,&mut actual,[0x00ff0000,0x0000ff00,0x000000ff],|_,_,_|Some(())).unwrap();
   let mut expected=vec![0;usize::from(width)];
   SceneRow{y,pixels:&mut expected}.text(x,top,b"RESUME",ink);
   assert!(actual[x as usize..x as usize+72].iter().zip(expected[x as usize..x as usize+72].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn new_native_command_routes_do_not_apply_settings_or_open_app_content(){
 for (query,target) in [
  (b"style workshop".as_slice(),CommandTarget::ThemeStudio),
  (b"recipe shelf",CommandTarget::ThemeRecipes),
  (b"walkthrough",CommandTarget::DesktopTour),
  (b"advanced aids",CommandTarget::AccessTools),
  (b"grid spotlight",CommandTarget::DisplayTools),
  (b"live map",CommandTarget::WindowOverlap),
  (b"work area usage",CommandTarget::WindowOverlap),
  (b"free area",CommandTarget::WindowOverlap),
 ]{
  for by_pointer in [false,true]{
   let mut m=manager();
   m.control(b"K2").unwrap();
   let windows=m.frame.windows;
   let theme=m.theme;let style=m.style;let access=m.access;
   let masks=m.access_tools.checkpoint_masks();let lesson=m.help_course.lesson();
   app_search(&mut m);click(&mut m,260,360);type_bytes(&mut m,query);
   assert_eq!(m.command_palette().unwrap().single().unwrap().target,target);
   if by_pointer{click(&mut m,100,390);}else{m.control(b"K\n").unwrap();}
   assert!(m.command_palette().is_none());
   assert_eq!(m.front(),2);assert_eq!(m.frame.windows,windows);
   assert!(m.theme==theme&&m.style==style&&m.access==access);
   assert_eq!(m.access_tools.checkpoint_masks(),masks);
   assert_eq!(m.help_course.lesson(),lesson);assert!(!m.open_notes);
   match target{
    CommandTarget::ThemeStudio=>assert_eq!(m.studio.unwrap().page,super::appearance_studio::Page::Compare),
    CommandTarget::ThemeRecipes=>{
     let s=m.studio.unwrap();
     assert_eq!(s.page,super::appearance_studio::Page::Recipes);
     assert!(!s.enabled(StudioAction::ApplyRecipe));
     assert!(!s.enabled(StudioAction::UndoRecipes));
    },
    CommandTarget::DesktopTour=>assert!(m.settings==Some(SettingsPage::Guide(help::Page::Course))),
    CommandTarget::AccessTools=>assert!(m.access_tools.tools_page()),
    CommandTarget::DisplayTools=>assert!(m.settings==Some(SettingsPage::DisplayTools(display_tools::Page::Home))),
    CommandTarget::WindowOverlap=>assert!(m.settings==Some(SettingsPage::DisplayTools(display_tools::Page::Overlap))),
    _=>unreachable!(),
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn recipe_shortcut_preserves_existing_shelf_and_recovery_until_explicit_action(){
 let mut m=manager();
 let initial=m.theme;let applied=m.style;
 // Seed a genuine session shelf through the existing studio operation.
 let mut studio=Studio::new(m.theme,m.style);
 studio.action(StudioAction::Recipes,&mut m.theme,&mut m.style);
 studio.action(StudioAction::CaptureApplied,&mut m.theme,&mut m.style);
 m.recipe_shelf=studio.saved_shelf();
 app_search(&mut m);click(&mut m,260,360);type_bytes(&mut m,b"recipe shelf");
 m.control(b"K\n").unwrap();
 let s=m.studio.unwrap();assert!(s.enabled(StudioAction::PreviewRecipe));
 assert!(s.enabled(StudioAction::ApplyRecipe));assert!(s.enabled(StudioAction::UndoRecipes));
 assert!(m.theme==initial&&m.style==applied);
 m.control(b"Ka").unwrap();assert!(m.studio.is_none());
 app_search(&mut m);click(&mut m,260,360);type_bytes(&mut m,b"recipe shelf");
 m.control(b"K\n").unwrap();
 assert!(m.studio.unwrap().enabled(StudioAction::UndoRecipes));
 assert!(m.studio.unwrap().enabled(StudioAction::ApplyRecipe));
 assert!(m.theme==initial&&m.style==applied);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn new_route_labels_and_twenty_six_result_status_fit_compact_and_wide_desktop(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());
  wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());
  wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,height-240);
  for _ in 0..3{click(&mut m,250,height-80);}
  let pages:[(u8,&[&[u8]]);4]=[
   (4,&[b"REVIEW SAVED",b"CHECKPOINT",b"THEME STUDIO",b"THEME RECIPES"]),
   (5,&[b"DESKTOP TOUR",b"ACCESS TOOLS",b"DISPLAY TOOLS",b"WINDOW OVERLAP"]),
   (6,&[b"OPEN NOTES",b"CALCULATOR",b"CONVERTER",b"DATA SIZE"]),
   (7,&[b"DOCK QUICK",b"DOCK PINS"]),
  ];
  for (page,labels) in pages{
   assert_eq!(m.command_palette().unwrap().page_status()[11],b'0'+page);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (slot,label) in labels.iter().enumerate(){
     assert_eq!(m.command_palette().unwrap().item(slot).unwrap().label,*label);
     let x=42;let top=i32::from(height)-217+32*slot as i32;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(width)];
      m.render_row(y as u16,&mut actual,[0x00ff0000,0x0000ff00,0x000000ff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];
      SceneRow{y,pixels:&mut expected}.text(x,top,label,ink);
      let end=x as usize+label.len()*12;
      assert!(actual[x as usize..end].iter().zip(expected[x as usize..end].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),
       "route {page}/{slot} at {width}x{height}, row {y}, access {access}");
     }
    }
   }
   if page<7{click(&mut m,250,height-80);}else{assert_eq!(m.command_palette().unwrap().item(1).unwrap().target,CommandTarget::DockPins);}
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn review_mode_pointer_cancel_preserves_page_query_and_window_state(){
 let mut m=manager();
 m.control(b"K2").unwrap();
 let windows=m.frame.windows;let theme=m.theme;let style=m.style;let access=m.access;
 app_search(&mut m);click(&mut m,260,360);
 for _ in 0..4{click(&mut m,250,520);}
 let page=m.command_palette().unwrap().page_status();
 click(&mut m,285,543); // Review toggle in result footer.
 assert!(m.command_palette().unwrap().review_mode());
 click(&mut m,100,390);
 assert_eq!(m.command_preview().unwrap().target,CommandTarget::DesktopTour);
 assert_eq!(m.front(),2);assert_eq!(m.frame.windows,windows);
 assert!(m.theme==theme&&m.style==style&&m.access==access);
 assert!(m.settings.is_none());assert!(!m.open_notes);
 m.control(b"K\n").unwrap(); // Unfocused Enter must not launch preview.
 assert_eq!(m.command_preview().unwrap().target,CommandTarget::DesktopTour);
 type_bytes(&mut m,b"ignored"); // Query locked while preview is visible.
 assert!(m.command_palette().unwrap().query().is_empty());
 click(&mut m,100,520); // Back from preview, not back to App Search.
 assert!(m.command_preview().is_none());
 assert_eq!(m.command_palette().unwrap().page_status(),page);
 click(&mut m,285,543); // Restore direct mode.
 assert!(!m.command_palette().unwrap().review_mode());
 click(&mut m,100,390);
 assert!(m.settings==Some(SettingsPage::Guide(help::Page::Course)));
 assert_eq!(m.frame.windows,windows);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn keyboard_review_explicit_open_and_input_loss_never_replay(){
 let mut m=manager();
 m.control(b"K2").unwrap();m.control(b"Km").unwrap();
 let windows=m.frame.windows;
 app_search(&mut m);type_bytes(&mut m,b"commands");m.control(b"K\n").unwrap();
 m.control(&[b'K',0x10]).unwrap(); // Last enabled choice: Review toggle.
 m.control(b"K\n").unwrap();
 assert!(m.command_palette().unwrap().review_mode());
 type_bytes(&mut m,b"console");m.control(b"K\n").unwrap();
 assert_eq!(m.command_preview().unwrap().target,CommandTarget::Terminal);
 assert_eq!(m.frame.windows,windows);
 m.control(b"K\n").unwrap();assert_eq!(m.frame.windows,windows);
 m.control(&[b'Q',0]).unwrap(); // Authenticated input-loss reset.
 assert!(m.command_preview().is_none());assert!(m.command_palette().is_none());
 m.control(b"K\n").unwrap();assert_eq!(m.frame.windows,windows);
 type_bytes(&mut m,b"commands");m.control(b"K\n").unwrap();
 m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
 type_bytes(&mut m,b"console");m.control(b"K\n").unwrap();
 m.control(&[b'K',0x10]).unwrap(); // Explicit Open App, separate Enter.
 m.control(b"K\n").unwrap();
 assert_eq!(m.launcher_mode(),0);assert_eq!(m.front(),2);
 assert!(!m.frame.windows[1].minimized);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn review_layout_renders_clean_labels_in_both_sizes_and_high_contrast(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());
  wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());
  wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,height-240);
  click(&mut m,285,height-57);type_bytes(&mut m,b"console");
  m.control(b"K\n").unwrap();
  assert!(m.command_preview().is_some());
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for (x,offset,label) in [
    (42,249,b"OPEN TERMINAL".as_slice()),(42,218,b"FOCUSES EXISTING APP"),
    (42,190,b"KEYWORDS"),(164,190,b"ALIAS MATCH"),(42,171,b"CONSOLE SHELL COMMAND"),
    (42,152,b"LINE"),(42,124,b"NO ACTION TAKEN"),(205,87,b"OPEN APP"),
   ]{
    let top=i32::from(height)-offset;
    for y in top..top+14{
     let mut actual=vec![0;usize::from(width)];
     m.render_row(y as u16,&mut actual,[0x00ff0000,0x0000ff00,0x000000ff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];
     SceneRow{y,pixels:&mut expected}.text(x,top,label,ink);
     let end=x as usize+label.len()*12;
     assert!(actual[x as usize..end].iter().zip(expected[x as usize..end].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),
      "review label {:?} at {width}x{height}, row {y}, access {access}",label);
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn recent_commands_are_distinct_bounded_and_only_record_confirmed_routes(){
 let mut m=manager();
 for query in [b"open files".as_slice(),b"console",b"help",b"resolution",b"live map"]{
  app_search(&mut m);click(&mut m,260,360);type_bytes(&mut m,query);
  m.control(b"K\n").unwrap();
  if m.launcher_mode()!=0{m.control(b"Ka").unwrap();}
 }
 assert_eq!(m.recent_commands.map(|c|c.unwrap().target),[CommandTarget::WindowOverlap,CommandTarget::Display,CommandTarget::Shortcuts,CommandTarget::Terminal]);
 app_search(&mut m);click(&mut m,260,360);type_bytes(&mut m,b"help");
 let before=m.command_palette().unwrap().page_status();
 click(&mut m,190,520);
 assert!(m.recent_open());let saved=m.recent_commands;
 m.control(b"K\n").unwrap();assert!(m.command_preview().is_none());
 click(&mut m,100,428); // Display, second recent item.
 assert_eq!(m.command_preview().unwrap().target,CommandTarget::Display);
 m.control(b"K\n").unwrap();assert_eq!(m.recent_commands,saved);
 click(&mut m,100,520);assert!(m.recent_open());assert!(m.command_preview().is_none());
 assert_eq!(m.recent_commands,saved);
 click(&mut m,100,520); // Back to the original query, not reset.
 assert!(!m.recent_open());assert_eq!(m.command_palette().unwrap().query(),b"HELP");
 assert_eq!(m.command_palette().unwrap().page_status(),before);
 click(&mut m,190,520);
 click(&mut m,100,428);click(&mut m,260,520); // Explicit Open, using existing route.
 assert!(m.settings==Some(SettingsPage::Display));
 assert_eq!(m.recent_commands.map(|c|c.unwrap().target),[CommandTarget::Display,CommandTarget::WindowOverlap,CommandTarget::Shortcuts,CommandTarget::Terminal]);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn recent_clear_is_explicit_and_input_loss_cancels_preview(){
 let mut m=manager();
 app_search(&mut m);click(&mut m,260,360);type_bytes(&mut m,b"console");m.control(b"K\n").unwrap();
 let prior=m.recent_commands;assert!(prior[0].is_some());
 app_search(&mut m);click(&mut m,260,360);click(&mut m,190,520);
 click(&mut m,260,520);assert!(m.recent_clear());
 m.control(b"K\n").unwrap();assert_eq!(m.recent_commands,prior);
 click(&mut m,100,520);assert!(!m.recent_clear());assert_eq!(m.recent_commands,prior);
 click(&mut m,100,390);assert!(m.command_preview().is_some());
 m.control(&[b'Q',0]).unwrap();assert!(m.command_preview().is_none());assert!(!m.recent_open());
 m.control(b"K\n").unwrap();assert_eq!(m.recent_commands,prior);
 m.control(b"Ka").unwrap();app_search(&mut m);click(&mut m,260,360);
 click(&mut m,190,520);click(&mut m,260,520);click(&mut m,260,520);
 assert_eq!(m.recent_commands,[None;4]);assert!(m.recent_open());assert!(!m.recent_clear());
 m.control(b"Ka").unwrap();app_search(&mut m);click(&mut m,260,360);click(&mut m,190,520);
 assert_eq!(m.recent_commands,[None;4]);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn recent_page_labels_at_compact_and_wide_viewports_with_contrast(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"resolution");m.control(b"K\n").unwrap();
  m.control(b"Ka").unwrap();app_search(&mut m);click(&mut m,260,height-240);click(&mut m,190,height-80);
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for (x,offset,label) in [(42,249,b"CHOOSE TO REVIEW".as_slice()),(42,217,b"DISPLAY WINDOWS"),(42,62,b"SESSION ONLY")]{
    let top=i32::from(height)-offset;
    for y in top..top+14{
     let mut actual=vec![0;usize::from(width)];
     m.render_row(y as u16,&mut actual,[0x00ff0000,0x0000ff00,0x000000ff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x,top,label,ink);
     let end=x as usize+label.len()*12;
     assert!(actual[x as usize..end].iter().zip(expected[x as usize..end].iter()).all(|(&a,&e)|(a==ink)==(e==ink)), "recent label at {width}x{height} {offset} {y} {access}");
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_notes_palette_route_reuses_sequence_bound_launcher_without_replay(){
 let mut m=manager();m.control(b"K2").unwrap();m.control(b"Km").unwrap();
 let before=m.frame.windows;
 app_search(&mut m);click(&mut m,260,360);type_bytes(&mut m,b"journal");
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::Notes);
 assert_eq!(m.acknowledgement_mode(),2);assert_eq!(m.frame.windows,before);
 m.control(b"K\n").unwrap();
 assert_eq!(m.acknowledgement_mode(),desktop_launch::OPEN_NOTES);
 assert_eq!(m.front(),2);assert!(!m.frame.windows[1].minimized);
 assert_eq!(m.recent_commands[0].unwrap().target,CommandTarget::Notes);
 let fresh=Manager::new(&m.wire()).unwrap();
 assert_eq!(fresh.acknowledgement_mode(),0);
 m.control(b"K2").unwrap(); // A later valid desktop control cannot replay the route.
 assert_eq!(m.acknowledgement_mode(),0);
}
#[cfg(not(feature="slint-about"))]
#[test]
fn notes_review_cancel_input_loss_and_recent_confirmation_preserve_existing_route_gate(){
 let mut m=manager();let before=m.frame.windows;
 app_search(&mut m);click(&mut m,260,360);click(&mut m,285,543);type_bytes(&mut m,b"notes");
 m.control(b"K\n").unwrap();
 assert_eq!(m.command_preview().unwrap().target,CommandTarget::Notes);
 assert_eq!(m.frame.windows,before);assert_eq!(m.front(),1);
 m.control(b"K\n").unwrap();assert_eq!(m.acknowledgement_mode(),2);
 click(&mut m,100,520);assert!(m.command_preview().is_none());
 assert!(m.recent_commands.iter().all(Option::is_none));
 m.control(b"K\n").unwrap();m.control(&[b'Q',0]).unwrap();
 assert!(m.command_preview().is_none());assert_eq!(m.frame.windows,before);
 click(&mut m,260,360);type_bytes(&mut m,b"notes");
 // Direct pointer activation in existing Search mode.
 m.control(&[b'M',100,0,134,1,1]).unwrap(); // (100,390), result row
 assert_eq!(m.acknowledgement_mode(),desktop_launch::OPEN_NOTES);
 m.control(&[b'M',100,0,134,1,0]).unwrap();assert_eq!(m.acknowledgement_mode(),0);
 m.control(b"K1").unwrap();
 app_search(&mut m);click(&mut m,260,360);click(&mut m,190,520);
 assert_eq!(m.recent_commands[0].unwrap().target,CommandTarget::Notes);
 click(&mut m,100,390);assert_eq!(m.command_preview().unwrap().target,CommandTarget::Notes);
 m.control(b"K\n").unwrap();assert_eq!(m.acknowledgement_mode(),2);assert_eq!(m.front(),1);
 m.control(&[b'M',4,1,8,2,1]).unwrap(); // (260,520), explicit Open App
 assert_eq!(m.front(),2);assert_eq!(m.acknowledgement_mode(),desktop_launch::OPEN_NOTES);
 m.control(&[b'M',4,1,8,2,0]).unwrap();
 assert_eq!(m.acknowledgement_mode(),0);assert_eq!(m.launcher_mode(),0);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn session_changes_index_only_opens_existing_read_only_status_view(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"K2").unwrap();m.control(b"K1").unwrap();
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"activity events");
  let command=m.command_palette().unwrap().single().unwrap();assert_eq!(command.target,CommandTarget::SessionChanges);
  assert_eq!(command.effect(),b"OPENS VIEW ONLY");assert_eq!(command.category,b"VIEW");
  click(&mut m,285,height-57);m.control(b"K\n").unwrap();assert_eq!(m.command_preview().unwrap().target,CommandTarget::SessionChanges);
  assert!(!m.status_tray.is_open());m.control(b"K\n").unwrap();assert!(!m.status_tray.is_open());
  click(&mut m,100,height-80);assert!(m.command_preview().is_none());assert!(!m.status_tray.is_open());
  click(&mut m,100,height-210);m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
  assert!(m.status_tray.is_open());assert_eq!(m.recent_commands[0].unwrap().target,CommandTarget::SessionChanges);
  let left=usize::from(width)-434+16;
  for (y,label) in [(73u16,b"SESSION CHANGES".as_slice()),(110,b"1 FOCUS FILES"),(133,b"2 FOCUS TERMINAL")]{
   for line in y..y+14{
    let mut pixels=vec![0;usize::from(width)];m.render_row(line,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    let mut expected=vec![0;usize::from(width)];SceneRow{y:line as i32,pixels:&mut expected}.text(left as i32,y as i32,label,0x263550);
    let end=left+300;assert!(pixels[left..end].iter().zip(&expected[left..end]).all(|(&a,&b)|(a==0x263550)==(b==0x263550)));
   }
  }
  m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
  assert!(m.status_tray.focused()==Some(StatusAction::Open(desktop_status_tray::Page::SessionChanges)));
  assert_eq!(m.front(),1);assert_eq!(m.frame.windows,windows);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn hindi_label_index_uses_existing_view_review_without_changing_session_preference(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"devanagari");
  let command=m.command_palette().unwrap().single().unwrap();assert_eq!(command.target,CommandTarget::HindiLabels);
  assert_eq!(command.effect(),b"OPENS VIEW ONLY");assert_eq!(command.category,b"VIEW");
  click(&mut m,285,height-57);m.control(b"K\n").unwrap();
  assert_eq!(m.command_preview().unwrap().target,CommandTarget::HindiLabels);
  assert!(m.settings.is_none());assert!(!m.hindi_label_preview);assert_eq!(m.frame.windows,windows);
  m.control(b"K\n").unwrap();assert!(m.settings.is_none());assert!(!m.hindi_label_preview);
  click(&mut m,100,height-80);assert!(m.command_preview().is_none());assert_eq!(m.command_palette().unwrap().query(),b"DEVANAGARI");
  assert!(m.recent_commands.iter().all(Option::is_none));click(&mut m,100,height-210);m.control(&[b'K',0x10]).unwrap();
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::CommandReviewOpen));
  m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Guide(help::Page::HindiPilot)));
  assert!(!m.hindi_label_preview);assert_eq!(m.recent_commands[0].unwrap().target,CommandTarget::HindiLabels);
  assert_eq!(m.front(),1);assert_eq!(m.frame.windows,windows);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn capacity_index_preview_cancel_and_explicit_review_open_share_existing_view(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"capacity");
  let command=m.command_palette().unwrap().single().unwrap();assert_eq!(command.target,CommandTarget::Capacity);
  assert_eq!(command.effect(),b"BYTE CONVERSION ONLY");assert_eq!(command.category,b"VIEW");
  click(&mut m,285,height-57);m.control(b"K\n").unwrap();
  assert_eq!(m.command_preview().unwrap().target,CommandTarget::Capacity);
  assert!(m.settings.is_none());assert_eq!(m.front(),1);assert_eq!(m.frame.windows,windows);
  m.control(b"K\n").unwrap();assert!(m.settings.is_none());assert_eq!(m.acknowledgement_mode(),2);
  click(&mut m,100,height-80);assert!(m.command_preview().is_none());assert_eq!(m.command_palette().unwrap().query(),b"CAPACITY");
  assert!(m.recent_commands.iter().all(Option::is_none));
  click(&mut m,100,height-210);m.control(&[b'K',0x10]).unwrap();
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::CommandReviewOpen));
  m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Capacity));
  assert_eq!(m.acknowledgement_mode(),desktop_launch::UTILITY_INPUT);
  assert_eq!(m.front(),1);assert_eq!(m.frame.windows,windows);
  assert_eq!(m.recent_commands[0].unwrap().target,CommandTarget::Capacity);
  m.control(b"U9").unwrap();assert_ne!(m.capacity,desktop_capacity::Capacity::new());
  click(&mut m,310,height-62);assert!(m.settings==Some(SettingsPage::Home));
  assert_eq!(m.capacity,desktop_capacity::Capacity::new());
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn notes_command_review_wrap_is_not_the_apps_tools_focus_order(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());
  wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());
  wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,height-240);
  click(&mut m,285,height-57);type_bytes(&mut m,b"journal");
  m.control(b"K\n").unwrap();
  click(&mut m,100,height-80);assert!(m.command_preview().is_none());
  click(&mut m,100,height-210);assert_eq!(m.command_preview().unwrap().target,CommandTarget::Notes);
  assert_eq!(m.launcher_focus,None);
  m.control(&[b'K',0x10]).unwrap(); // one Up wraps to Open App
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::CommandReviewOpen));
  for (x,expected) in [(203,true),(40,false)]{
   let mut top=std::vec![0u32;usize::from(width)];let mut band=top.clone();
   m.render_row(height-92,&mut top,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   m.render_row(height-89,&mut band,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   assert_eq!(top[x]==0xf79f3c&&band[x]==0x10131c,expected);
  }
  m.control(b"K\n").unwrap();
  assert_eq!(m.acknowledgement_mode(),desktop_launch::OPEN_NOTES);assert_eq!(m.front(),2);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn notes_review_effect_and_busy_editor_hint_fit_compact_and_wide(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());
  wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());
  wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,height-240);
  click(&mut m,285,height-57);type_bytes(&mut m,b"journal");
  m.control(b"K\n").unwrap();
  assert!(m.command_preview().is_some());
  let px=width-30;
  m.control(&[b'M',px as u8,(px>>8) as u8,100,0,0]).unwrap();
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for (offset,label,count) in [
    (249,b"OPEN NOTES".as_slice(),300usize),(218,b"OPENS NOTES IF IDLE",300),
    (190,b"KEYWORDS",120),(171,b"TEXT EDITOR JOURNAL",300),
    (152,b"BUSY EDITOR KEPT",300),(124,b"NO ACTION TAKEN",300),
   ]{
    let top=i32::from(height)-offset;let x=42usize;
    for y in top..top+14{
     let mut actual=vec![0;usize::from(width)];
     m.render_row(y as u16,&mut actual,[0x00ff0000,0x0000ff00,0x000000ff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];
     SceneRow{y,pixels:&mut expected}.text(x as i32,top,label,ink);
     assert!(actual[x..x+count].iter().zip(expected[x..x+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),
      "Notes review label {:?} at {width}x{height}, row {y}, access {access}",label);
    }
   }
  }
  assert_eq!(m.acknowledgement_mode(),2);assert_eq!(m.front(),1);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn zero_result_recovery_is_visible_and_applies_only_by_explicit_keyboard_or_pointer(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   let mut wire=manager().wire();
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
   wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();m.access=access;
   app_search(&mut m);click(&mut m,260,height-240);
   click(&mut m,90,height-423);click(&mut m,90,height-423); // Views only.
   click(&mut m,90,height-403);click(&mut m,250,height-403); // A-Z, aliases off.
   type_bytes(&mut m,b"help");
   let px=width-30;m.control(&[b'M',px as u8,(px>>8) as u8,100,0,0]).unwrap();
   let before=m.frame.windows;
   for (offset,label,count) in [(193,b"RECOVER 01 RESULTS".as_slice(),300usize),
                                (174,b"ENABLE ALIASES",300),(140,b"RELAX FILTER",216)]{
    let top=i32::from(height)-offset;let x=42usize;
    for y in top..top+14{
     let mut actual=vec![0;usize::from(width)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x as i32,top,label,ink);
     assert!(actual[x..x+count].iter().zip(expected[x..x+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),
      "search recovery label {label:?} at {width}x{height}, row {y}, access {access}");
    }
   }
   // No selected result or recovery action, so Enter is inert.
   m.control(b"K\n").unwrap();assert_eq!(m.command_palette().unwrap().count(),0);
   if width==640{
    for _ in 0..m.launcher_choices().len(){
     m.control(b"K\t").unwrap();
     if m.launcher_focus.is_some_and(|slot|matches!(m.launcher_choices()[slot].1,LauncherAction::CommandRefine(CommandRefine::Relax))){break;}
    }
    assert!(m.launcher_focus.is_some_and(|slot|matches!(m.launcher_choices()[slot].1,LauncherAction::CommandRefine(CommandRefine::Relax))));
    m.control(b"K\n").unwrap();
   }else{click(&mut m,100,height-133);}
   let p=m.command_palette().unwrap();
   assert_eq!(p.single().unwrap().target,CommandTarget::Shortcuts);
   assert_eq!(p.query(),b"HELP");assert_eq!(p.label(CommandRefine::Sort),b"ORDER A TO Z");
   assert_eq!(p.label(CommandRefine::Scope),b"SCOPE VIEWS");assert!(p.relaxation().is_none());
   assert_eq!(m.launcher_mode(),2);assert_eq!(m.frame.windows,before);assert_eq!(m.front(),1);
   click(&mut m,250,height-343);assert_eq!(m.command_palette().unwrap().count(),0);
   assert!(m.command_palette().unwrap().relaxation().is_some());
   type_bytes(&mut m,b"x");assert!(m.command_palette().unwrap().relaxation().is_none());
   click(&mut m,100,height-133); // Empty area cannot launch a stale suggestion.
   assert_eq!(m.launcher_mode(),2);assert_eq!(m.front(),1);
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn app_alias_search_renders_exact_counts_and_uses_existing_physical_routes(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   let mut wire=manager().wire();
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
   wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();m.access=access;app_search(&mut m);
   let px=width-30;m.control(&[b'M',px as u8,(px>>8) as u8,100,0,0]).unwrap();
   let text=|m:&Manager,x:usize,offset:u16,label:&[u8],count:usize|{
    let top=i32::from(height-offset);
    for y in top..top+14{
     let mut actual=vec![0;usize::from(width)];
     m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x as i32,top,label,ink);
     assert!(actual[x..x+count].iter().zip(expected[x..x+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),
       "App Search label {label:?} at {width}x{height}, row {y}, access {access}");
    }
   };
   text(&m,260,168,b"3 APPS",72);
   type_bytes(&mut m,b"open");text(&m,260,168,b"3 APPS",72);m.control(b"K
").unwrap();
   assert_eq!(m.launcher_mode(),2);assert_eq!(m.front(),1);
   click(&mut m,255,height-202);type_bytes(&mut m,b"q");
   text(&m,260,168,b"0 APPS",72);assert!(m.app_search.as_ref().unwrap().offer_view_search());
   click(&mut m,255,height-202);type_bytes(&mut m,b"9");
   text(&m,260,168,b"0 APPS",72);text(&m,42,109,b"TRY BROWSE OR JOURNAL",300);
   click(&mut m,255,height-202);type_bytes(&mut m,b"console");
   text(&m,260,168,b"1 APP",72);
   text(&m,42,132,b"TERMINAL",192);
   text(&m,42,95,b"",192);
   click(&mut m,100,height-90); // Old, now blank Terminal row is inert.
   assert_eq!(m.launcher_mode(),2);assert_eq!(m.front(),1);
   m.control(b"K
").unwrap();assert_eq!(m.front(),2);assert_eq!(m.launcher_mode(),0);
   m.control(b"K1").unwrap();app_search(&mut m);type_bytes(&mut m,b"journal");
   text(&m,260,168,b"1 APP",72);assert_eq!(m.acknowledgement_mode(),2);
   text(&m,42,132,b"NOTES",192);
   text(&m,42,65,b"ENTER OPEN RESULT",300);
   click(&mut m,100,height-60); // Former unfiltered Notes slot cannot launch.
   assert_eq!(m.acknowledgement_mode(),2);
   m.control(b"K
").unwrap();assert_eq!(m.acknowledgement_mode(),desktop_launch::OPEN_NOTES);
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_query_overflow_blocks_actual_keyboard_and_pointer_routes_at_both_sizes(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  for large in [false,true]{
   let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
   wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
    let mut m=Manager::new(&wire).unwrap();m.access=access;
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}app_search(&mut m);
    let [x1,x2]=(width-30).to_le_bytes();let cursor=[b'M',x1,x2,100,0,0];m.control(&cursor).unwrap();let baseline=m.frame.windows;
    let check=|m:&Manager,offset:u16,label:&[u8]|{
     let scale=if large&&label.len()*18<=306{3}else{2};let pitch=if label.len()*6*scale<=306{scale*6}else{scale*5+1};
     for dy in 0..if large{21}else{14}{
      let mut pixels=vec![0;usize::from(width)];m.render_row(height-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..306{let i=dx/pitch;let bit=dx%pitch;let lit=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
       assert_eq!(pixels[42+dx]==ink,lit,"{label:?} {width}x{height} {dx} {dy}");
      }
     }
    };
    type_bytes(&mut m,b"journal         x");
    assert!(m.app_search.as_ref().unwrap().rejected);
    check(&m,132,b"QUERY TOO LONG");check(&m,109,b"BACKSPACE TO FIX");
    click(&mut m,100,height-120);m.control(b"K\n").unwrap();
    assert!(!m.open_notes);assert_eq!(m.acknowledgement_mode(),2);assert_eq!(m.frame.windows,baseline);
    m.control(b"Q\x08").unwrap();assert_eq!(m.app_search.as_ref().unwrap().app_count(),1);
    m.control(b"K\n").unwrap();assert_eq!(m.acknowledgement_mode(),desktop_launch::OPEN_NOTES);
    // An independent command query may be parked and resumed without clearing its rejected prefix.
    m=Manager::new(&wire).unwrap();m.access=access;
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}app_search(&mut m);m.open_command_palette(false);
    type_bytes(&mut m,b"visibility      x");m.control(&cursor).unwrap();
    assert!(m.command_palette().unwrap().rejected());
    check(&m,212,b"QUERY TOO LONG");check(&m,if large{189}else{193},b"BACKSPACE TO FIX");
    click(&mut m,100,height-205);m.control(b"K\n").unwrap();assert!(m.organizer.page.is_none());assert_eq!(m.frame.windows,baseline);
    m.activate_launcher_choice(0); // Command Back parks the rejected query.
    assert!(m.command_palette().is_none());m.open_command_palette(false);assert!(m.command_palette().unwrap().rejected());
    m.control(b"Q\x08").unwrap();assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::WindowVisibility);
    m.control(b"K\n").unwrap();assert_eq!(m.organizer.page,Some(OrganizerPage::Visibility));assert_eq!(m.frame.windows,baseline);
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn compact_app_result_geometry_is_shared_for_all_nonzero_match_masks(){
 for mask in 1u8..8{
  let mut m=manager();app_search(&mut m);
  let search=m.app_search.as_mut().unwrap();search.len=1;search.bytes[0]=b'X';search.app_mask=mask;
  let mut rank=0;
  for slot in 2..5{
   let (rect,action,_,_)=SEARCH_VIEW[slot];
   if mask&(1<<(slot-2))==0{assert!(!m.launcher_choice_visible(action));continue;}
   assert!(m.launcher_choice_visible(action));
   let actual=m.app_result_rect(rect,action);
   assert_eq!(actual,expand_choice_rect(SEARCH_VIEW[2+rank].0));
   rank+=1;
  }
  // Focused app identity remains stable, but a query edit invalidates the
  // previous focus rather than opening a different app at its new position.
  m.launcher_focus=Some(4);
  m.control(b"Qz").unwrap();assert_eq!(m.launcher_focus,None);
 }
 let mut m=manager();app_search(&mut m);type_bytes(&mut m,b"journal");
 let top=600-126;
 m.control(&[b'M',100,0,top as u8,(top>>8) as u8,1]).unwrap();
 assert_eq!(m.acknowledgement_mode(),desktop_launch::OPEN_NOTES);
 m.control(&[b'M',100,0,top as u8,(top>>8) as u8,1]).unwrap();
 assert_eq!(m.acknowledgement_mode(),0);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn apps_tools_catalog_returns_to_origin_without_replaying_or_dispatching_work(){
 let mut m=manager();
 m.control(b"K2").unwrap();
 let windows=m.frame.windows;
 let recent=m.recent_commands;
 m.control(b"Ka").unwrap();
 m.control(&[b'K',0x10]).unwrap();
 assert_eq!(m.launcher_mode(),1);assert_eq!(m.acknowledgement_mode(),1);
 m.control(b"K\n").unwrap();
 assert!(matches!(m.settings,Some(SettingsPage::Utilities)));
 assert_eq!(m.acknowledgement_mode(),4);
 m.control(b"K\n").unwrap(); // No selection means no action.
 assert!(matches!(m.settings,Some(SettingsPage::Utilities)));
 m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
 assert!(matches!(m.settings,Some(SettingsPage::Calculator)));
 click(&mut m,150,476);
 assert_ne!(m.calculator,desktop_calculator::Calculator::new());
 click(&mut m,310,538);
 assert!(matches!(m.settings,Some(SettingsPage::Utilities)));
 assert_eq!(m.launcher_focus,Some(0));
 assert_eq!(m.calculator,desktop_calculator::Calculator::new());
 m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
 assert!(matches!(m.settings,Some(SettingsPage::Converter)));
 click(&mut m,150,476);
 assert_ne!(m.converter,desktop_converter::Converter::new());
 click(&mut m,310,538);
 assert!(matches!(m.settings,Some(SettingsPage::Utilities)));
 assert_eq!(m.launcher_focus,Some(1));
 assert_eq!(m.converter,desktop_converter::Converter::new());
 m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
 assert!(matches!(m.settings,Some(SettingsPage::Capacity)));
 m.control(b"U7").unwrap();assert_ne!(m.capacity,desktop_capacity::Capacity::new());
 click(&mut m,310,538);assert!(matches!(m.settings,Some(SettingsPage::Utilities)));
 assert_eq!(m.launcher_focus,Some(2));assert_eq!(m.capacity,desktop_capacity::Capacity::new());
 m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
 assert_eq!(m.launcher_mode(),1);assert!(m.utility_origin.is_none());
 assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::UtilityHub));
 m.control(b"K\n").unwrap();
 assert!(matches!(m.settings,Some(SettingsPage::Utilities)));
 m.control(b"Ka").unwrap();assert!(m.utility_origin.is_none());
 assert_eq!(m.recent_commands,recent);
 assert_eq!(m.front(),2);assert!(m.frame.windows==windows);
 // Direct existing Command Palette entry still returns to Settings, not Apps Tools.
 app_search(&mut m);click(&mut m,260,360);type_bytes(&mut m,b"radix");
 m.control(b"K\n").unwrap();
 assert!(matches!(m.settings,Some(SettingsPage::Converter)));
 click(&mut m,310,538);
 assert!(matches!(m.settings,Some(SettingsPage::Home)));
 assert!(m.utility_origin.is_none());
}

#[cfg(not(feature="slint-about"))]
#[test]
fn converter_to_calculator_checks_actual_source_and_preserves_busy_draft(){
 use desktop_converter::Key as C;use desktop_calculator::Key as K;
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"Ka").unwrap();
  m.settings=Some(SettingsPage::Converter);m.converter=desktop_converter::Converter::seeded(42);
  m.converter.apply(C::RadixReview);m.calculator.apply(K::Digit(7));m.calculator.apply(K::physical(b'+').unwrap());
  let before=m.calculator;let source=m.converter;
  assert!(!m.launcher_choice_enabled(LauncherAction::Converter(C::ToCalculator)));
  click(&mut m,100,height-62);assert!(m.calculator==before);assert_eq!(m.converter,source);assert!(m.settings==Some(SettingsPage::Converter));
  let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
  for (value,label,busy) in [(42,b"CALCULATOR BUSY".as_slice(),true),(u32::MAX,b"VALUE TOO LARGE",false),(42,b"TRANSFER READY",false)]{
   m.converter=desktop_converter::Converter::seeded(value);m.converter.apply(C::RadixReview);
   if !busy{m.calculator.apply(K::Clear);}
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for y in height-91..height-77{
     let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];SceneRow{y:y as i32,pixels:&mut expected}.text(42,(height-91)as i32,label,ink);
     assert!(actual[42..342].iter().zip(&expected[42..342]).all(|(&a,&b)|(a==ink)==(b==ink)));
    }
   }
   if value>i32::MAX as u32{
    click(&mut m,100,height-62);assert!(m.settings==Some(SettingsPage::Converter));
   }
  }
  m.access=0;m.launcher_focus=Some(0);m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(1));
  m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Calculator));
  let mut target=desktop_calculator::Calculator::new();assert!(target.import_unsigned(42));assert_eq!(m.calculator,target);
  assert_eq!(m.frame.windows,windows);assert!(m.utility_from_history.is_none());
 }
}
#[cfg(not(feature="slint-about"))]
#[test]
fn converter_large_review_renders_full_values_and_uses_moved_controls(){
 use desktop_converter::{Key as C,Mode};
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Converter);
  m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
  let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
  for (mode,review,fields) in [
   (Mode::Decimal,C::RadixReview,[(138,230,b"4294967295".as_slice(),204),(138,174,b"37777777777",204),(138,118,b"1111111111111111",204)]),
   (Mode::Binary,C::BitReview,[(150,230,b"4294967295",192),(150,202,b"-1",192),(150,146,b"32",192)]),
   (Mode::Time,C::TimeReview,[(150,230,b"4294967295",192),(150,202,b"49710",192),(150,118,b"15",192)]),
  ]{
   m.converter=desktop_converter::Converter::seeded(u32::MAX);m.converter.apply(C::Mode(mode));m.converter.apply(review);
   let before=m.converter;
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,off,label,span) in fields.into_iter().chain([(42,94,b"VALUE TOO LARGE".as_slice(),300)]){
     for y in height-off..height-off+21{
      let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];dock_quick::fitted_label(&mut SceneRow{y:y as i32,pixels:&mut expected},x as i32,(height-off)as i32,span as i32,label,true,ink);
      assert!(actual[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{width} {label:?} row {y}");
     }
    }
   }
   click(&mut m,100,height-45);assert_eq!(m.converter,before);assert!(m.settings==Some(SettingsPage::Converter));
   click(&mut m,310,height-45);assert_eq!(m.converter.mode(),mode);assert_eq!(m.launcher_focus,Some(desktop_converter::REVIEW_ENTRY));
  }
  m.converter=desktop_converter::Converter::seeded(42);m.converter.apply(C::RadixReview);
  click(&mut m,100,height-45);assert!(m.settings==Some(SettingsPage::Calculator));assert_eq!(m.frame.windows,windows);
 }
}
#[cfg(not(feature="slint-about"))]
#[test]
fn tools_menu_and_descriptions_fit_both_sizes_contrast_and_large_labels(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  let check=|m:&Manager,x:i32,top:i32,label:&[u8],ink:u32,large:bool,lane:i32,masks:[u32;3]|{
   let h=if large{21}else{14};
   let end=x as usize+if large{lane as usize}else{label.len()*12};
   for y in top..top+h{
    let mut actual=vec![0;usize::from(width)];
    m.render_row(y as u16,&mut actual,masks,|_,_,_|Some(())).unwrap();
    let mut expected=vec![0;usize::from(width)];
    let mut row=SceneRow{y,pixels:&mut expected};
    if large{desktop_accessibility_extra::label(&mut row,x,top,lane,label,ink);}
    else{row.text(x,top,label,ink);}
    assert!(actual[x as usize..end].iter().zip(&expected[x as usize..end]).all(|(&a,&e)|(a==ink)==(e==ink)),
      "label {:?}, {width}x{height}, row {y}, masks {masks:?}, large {large}",label);
   }
  };
  let h=i32::from(height);
  for (access,ink_rgb,large) in [(0,0x263550,false),(HIGH_CONTRAST,0xffffff,false),(HIGH_CONTRAST,0xffffff,true)]{
   m.access=access;
   if large{m.access_tools.apply(148,&mut m.launcher_focus);}
   m.control(b"Ka").unwrap();
   m.control(&[b'M',10,0,100,0,0]).unwrap();
   for masks in [[0xff0000,0x00ff00,0x0000ff],[0x0000ff,0x00ff00,0xff0000]]{
    let ink=if masks[0]==0x0000ff&&access==0{0x503526}else{ink_rgb};
    check(&m,274,if large{h-68}else{h-64},b"TOOLS",ink,large,64,masks);
    check(&m,42,h-64,b"J SESSION CONTROLS",ink,false,216,masks);
   }
   click(&mut m,305,height-57);
   m.control(&[b'M',10,0,100,0,0]).unwrap();
   assert!(matches!(m.settings,Some(SettingsPage::Utilities)));
   for masks in [[0xff0000,0x00ff00,0x0000ff],[0x0000ff,0x00ff00,0xff0000]]{
    let ink=if masks[0]==0x0000ff&&access==0{0x503526}else{ink_rgb};
    for (x,top,text,big,lane) in [
     (36,h-281,b"DESKTOP TOOLS".as_slice(),false,156),
     (42,if large{h-265}else{h-251},b"LOCAL SESSION UTILITIES",large,306),
     (42,if large{h-239}else{h-234},b"BACK CLEARS EACH TOOL",large,306),
     (42,if large{h-213}else{h-209},b"CALCULATOR",large,296),
     (42,if large{h-188}else{h-187},b"MATH HISTORY MEMORY",large,306),
     (42,if large{h-163}else{h-159},b"CONVERTER",large,296),
     (42,if large{h-138}else{h-137},b"DEC HEX BIN SECONDS",large,306),
     (42,if large{h-113}else{h-109},b"DATA SIZE",large,296),
     (42,if large{h-90}else{h-87},b"BYTES KIB MIB GIB TIB",large,306),
     (42,if large{h-68}else{h-64},b"BACK",large,296),
    ]{check(&m,x,top,text,ink,big,lane,masks);}
   }
   click(&mut m,90,height-57);
   assert_eq!(m.launcher_mode(),1);
   m.control(b"Ka").unwrap();
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn query_caret_is_scoped_and_independent_when_switching_search_views(){
 let mut m=manager();let windows=m.frame.windows;
 app_search(&mut m);type_bytes(&mut m,b"brwse");
 assert_eq!(m.app_search.as_ref().unwrap().app_count(),0);
 click(&mut m,66,437); // Insert after BR in ordinary Search.
 assert_eq!(m.app_search.as_ref().unwrap().cursor,2);
 type_bytes(&mut m,b"o");
 let s=m.app_search.as_ref().unwrap();assert_eq!(s.query(),b"BROWSE");assert_eq!(s.cursor,3);assert!(s.shows(1));
 click(&mut m,260,360);type_bytes(&mut m,b"hlep");
 click(&mut m,66,357); // Dedicated command query, not an app result.
 assert_eq!(m.command_palette().unwrap().cursor(),2);
 m.control(&[b'Q',8]).unwrap();type_bytes(&mut m,b"]l");
 let p=m.command_palette().unwrap();assert_eq!(p.query(),b"HELP");assert_eq!(p.cursor(),3);
 assert_eq!(p.single().unwrap().target,CommandTarget::Shortcuts);
 click(&mut m,230,327);click(&mut m,90,257); // Clear and undo, including cursor.
 assert_eq!(m.command_palette().unwrap().query(),b"HELP");assert_eq!(m.command_palette().unwrap().cursor(),3);
 click(&mut m,100,327);
 let s=m.app_search.as_ref().unwrap();assert_eq!(s.query(),b"BROWSE");assert_eq!(s.cursor,3);
 type_bytes(&mut m,b"{}");assert_eq!(m.app_search.as_ref().unwrap().cursor,6);
 click(&mut m,260,360);assert_eq!(m.command_palette().unwrap().cursor(),3);
 assert_eq!(m.command_palette().unwrap().query(),b"HELP");
 // Preview owns its choice focus; newly admitted cursor keys are inert.
 click(&mut m,285,543);m.control(b"K\n").unwrap();
 assert!(m.command_preview().is_some());
 m.control(b"K\t").unwrap();let focus=m.launcher_focus;
 for key in [b'[',b']',b'{',b'}']{m.control(&[b'Q',key]).unwrap();}
 assert_eq!(m.launcher_focus,focus);assert_eq!(m.command_palette().unwrap().cursor(),3);
 assert_eq!(m.command_palette().unwrap().query(),b"HELP");
 assert_eq!(m.front(),1);assert!(m.frame.windows==windows);assert!(!m.open_notes);
 m.control(b"Q\0").unwrap();
 assert!(m.command_palette().is_none());assert_eq!(m.app_search.as_ref().unwrap().cursor,0);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn insertion_marker_is_exact_below_text_at_compact_and_wide_sizes(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut b=manager().wire();b[8..10].copy_from_slice(&width.to_le_bytes());b[10..12].copy_from_slice(&height.to_le_bytes());
  b[32..34].copy_from_slice(&290u16.to_le_bytes());b[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&b).unwrap();
  for (access,masks,ink) in [(0,[0xff0000,0xff00,0xff],0x263550),(HIGH_CONTRAST,[0xff,0xff00,0xff0000],0xffffff)]{
   m.access=access;app_search(&mut m);type_bytes(&mut m,b"brwse");
   click(&mut m,66,height-163);type_bytes(&mut m,b"o");
   m.control(&[b'M',10,0,100,0,0]).unwrap(); // Park cursor outside glyph/caret lane.
   let check=|m:&Manager,bottom:u16,position:usize|{
    let x=41+12*position;
    for y in height-bottom..height-bottom+3{
     let mut pixels=vec![0;usize::from(width)];m.render_row(y,&mut pixels,masks,|_,_,_|Some(())).unwrap();
     for px in 40..236{assert_eq!(pixels[px]==ink,(x..x+3).contains(&px),"caret {width}x{height} {px} {y}");}
    }
   };
   check(&m,152,3);
   type_bytes(&mut m,b"}");check(&m,152,6);
   click(&mut m,260,height-240);type_bytes(&mut m,b"help{{]]");
   m.control(&[b'M',10,0,100,0,0]).unwrap();check(&m,233,2);
   m.control(b"Ka").unwrap();
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_glyph_fast_path_matches_independent_clipping_and_spacing(){
 let text:Vec<u8>=(0..=255).collect();
 for width in [0,1,9,10,11,12,37,640,1280]{
  for x in [-435,-13,-9,-1,0,1,width as i32-11,width as i32-5,width as i32,width as i32+1]{
   for y in -1..15{
    for bytes in text.chunks(36).chain([text.as_slice(),b"WINDOWS 123 ABC".as_slice(),b"".as_slice()]){
     let mut expected:Vec<u32>=(0..width).map(|i|i as u32^0x123456).collect();
     let mut native=expected.clone();
     let color=0xfedcba;
     // Independent per-pixel baseline and original 36-character cap.
     if (0..14).contains(&y){
      for (index,ch) in bytes.iter().take(36).enumerate(){
       let bits=font::glyph(*ch)[y as usize/2];
       for bit in 0..5{
        if bits&(1<<(4-bit))!=0{
         for dx in 0..2{
          let at=x+index as i32*12+bit*2+dx;
          if (0..width as i32).contains(&at){expected[at as usize]=color;}
         }
        }
       }
      }
     }
     SceneRow{y,pixels:&mut native}.text(x,0,bytes,color);
     assert_eq!(native,expected,"text width {width} x {x} y {y}");
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_row_culling_preserves_exact_pixels_and_client_read_order(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  let check=|m:&Manager|{
   for masks in [[0xff0000,0xff00,0xff],[0xff,0xff00,0xff0000]]{
    let (mut old,mut new)=(vec![0u32;usize::from(width)],vec![0u32;usize::from(width)]);
    for y in 0..height{
     let (mut old_calls,mut new_calls)=(Vec::new(),Vec::new());
     let blend=|slot:usize,screen:(u16,u16),out:&mut[u32],calls:&mut Vec<(usize,(u16,u16),usize)>|{
      calls.push((slot,screen,out.len()));
      if let Some(span)=m.client_read_span(slot,screen,out.len() as u16,(320,240)){
       for i in 0..span.count{
        if (span.x+i+span.y)%3!=0{out[usize::from(span.destination+i)]=masks[slot%3];}
       }
      }
      Some(())
     };
     m.render_row_policy::<false>(y,&mut old,masks,|slot,screen,out|blend(slot,screen,out,&mut old_calls)).unwrap();
     m.render_row_policy::<true>(y,&mut new,masks,|slot,screen,out|blend(slot,screen,out,&mut new_calls)).unwrap();
     assert_eq!(old_calls,new_calls,"client order at {width}x{height} row {y}");
     assert_eq!(old,new,"row parity at {width}x{height} row {y}, masks {masks:?}");
    }
   }
  };
  for access in [0,HIGH_CONTRAST|STRONG_FOCUS|WIDE_POINTER]{
   m.access=access;
   check(&m); // Desktop; both windows and pointer still compose.
   app_search(&mut m);type_bytes(&mut m,b"brwse");check(&m);
   click(&mut m,260,height-240);type_bytes(&mut m,b"help");check(&m);
   click(&mut m,285,height-57);m.control(b"K\n").unwrap();check(&m);
   m.control(b"Ka").unwrap();
   click(&mut m,width-110,25);check(&m);
   m.control(b"Ka").unwrap();
   click(&mut m,550,height-25);check(&m);
   m.control(b"Ka").unwrap();
   m.control(b"WO").unwrap();check(&m);m.control(b"Wa").unwrap();
   click(&mut m,602,height-25);check(&m);m.control(b"Ka").unwrap();
   assert_eq!(m.launcher_mode(),0);
  }
  // Exercise the title and body paint boundaries with enhanced title
  // contrast, title weight, control edges, window outlines and path aids.
  m.access=0;
  for code in [147,165,166,167,168,169]{
   m.access_tools.apply(code,&mut m.launcher_focus);
  }
  m.display_tools.apply(display_tools::Action::Grid32);
  m.display_tools.apply(display_tools::Action::SpotlightOn);
  m.display_tools.apply(display_tools::Action::WorkAreaOn);
  check(&m);
  m.toggle_tile_layout();check(&m);m.restore_layout();
  m.minimize_terminal();check(&m);
  m.frame.windows[1].minimized=false;
  // Short test geometry deliberately puts the bottom shadow inside the
  // title band; culling must not reverse the existing paint precedence.
  m.frame.windows[0].height=20;check(&m);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn app_search_offers_existing_view_matches_without_launch_or_parked_query_loss(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();let original=m.frame.windows;
  app_search(&mut m);type_bytes(&mut m,b"math[");
  assert!(m.app_search.as_ref().unwrap().offer_view_search());
  m.control(b"K\n").unwrap(); // No focused button: neither launch nor transfer.
  assert!(m.command_palette().is_none());
  m.control(&[b'K',0x10]).unwrap(); // Backward wraps to the visible new choice.
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::SearchViews));
  m.control(b"K\n").unwrap();
  let p=m.command_palette().unwrap();
  assert_eq!(p.query(),b"MATH");assert_eq!(p.cursor(),3);assert!(p.review_mode());
  assert_eq!(p.single().unwrap().target,CommandTarget::Calculator);
  m.control(b"K\n").unwrap();
  assert_eq!(m.command_preview().unwrap().target,CommandTarget::Calculator);
  assert!(m.settings.is_none());assert_eq!(m.frame.windows,original);
  assert!(!m.open_notes);
  click(&mut m,100,height-80); // Cancel preview.
  click(&mut m,100,height-273); // Back to original app query, command parked.
  let s=m.app_search.as_ref().unwrap();
  assert_eq!(s.query(),b"MATH");assert_eq!(s.cursor,3);assert!(!s.offer_view_search());
  type_bytes(&mut m,b"}");m.control(b"Q\x08").unwrap();
  assert_eq!(m.app_search.as_ref().unwrap().query(),b"MAT");
  click(&mut m,260,height-240); // Resume must keep original command state.
  assert_eq!(m.command_palette().unwrap().query(),b"MATH");
  assert_eq!(m.command_palette().unwrap().cursor(),3);
  m.control(b"Ka").unwrap();
  app_search(&mut m);type_bytes(&mut m,b"byte");
  assert!(m.app_search.as_ref().unwrap().offer_view_search());
  click(&mut m,100,height-90);
  assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::Capacity);
  assert!(m.command_palette().unwrap().review_mode());
  assert!(m.settings.is_none());assert_eq!(m.frame.windows,original);
  m.control(b"Ka").unwrap();
  app_search(&mut m);type_bytes(&mut m,b"zzzz");
  assert!(!m.app_search.as_ref().unwrap().offer_view_search());
  click(&mut m,100,height-90);assert!(m.command_palette().is_none());
  m.control(b"Q\0").unwrap(); // Recovery clears ephemeral state.
  assert!(!m.app_search.as_ref().unwrap().offer_view_search());
  type_bytes(&mut m,b"browse"); assert!(!m.app_search.as_ref().unwrap().offer_view_search());
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn command_header_is_keyboard_accessible_and_keeps_both_search_sessions(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  for access in [0,HIGH_CONTRAST,STRONG_FOCUS,HIGH_CONTRAST|STRONG_FOCUS]{
   let mut m=Manager::new(&wire).unwrap();m.access=access;let windows=m.frame.windows;
   app_search(&mut m);type_bytes(&mut m,b"fi[");
   m.control(&[b'K',0x10]).unwrap(); // Last visible focus slot is Commands.
   let check_focus=|m:&Manager,label:&[u8]|{
    assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::SearchCommands));
    let mut row=vec![0u32;usize::from(width)];
    let top=height-252;
    for y in top..top+27{
     m.render_row(y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let bound=if access&STRONG_FOCUS!=0{5}else{3};
     if y<top+bound{assert_eq!(row[234],0xf79f3c);}
     else if y<top+bound+2{assert_eq!(row[234],0x10131c);}
     if (top+7..top+21).contains(&y){
      let mut expected=vec![0;usize::from(width)];
      SceneRow{y:i32::from(y),pixels:&mut expected}.text(235,i32::from(top+7),label,0xffffff);
      for x in 235..235+label.len()*12{assert_eq!(row[x]==0xffffff,expected[x]==0xffffff);}
     }
    }
   };
   check_focus(&m,b"COMMANDS");
   m.control(b"K\n").unwrap();assert!(m.command_palette().unwrap().query().is_empty());
   type_bytes(&mut m,b"help[");click(&mut m,90,height-423); // Scope app-only.
   let saved=m.command_palette().unwrap().page_status();
   click(&mut m,90,height-273);
   assert_eq!(m.app_search.as_ref().unwrap().query(),b"FI");
   assert_eq!(m.app_search.as_ref().unwrap().cursor,1);
   type_bytes(&mut m,b"}");
   m.control(&[b'K',0x10]).unwrap();check_focus(&m,b"RESUME");
   m.control(b"K\n").unwrap();
   let p=m.command_palette().unwrap();
   assert_eq!(p.query(),b"HELP");assert_eq!(p.cursor(),3);
   assert_eq!(p.page_status(),saved);
   assert_eq!(p.label(CommandRefine::Scope),b"SCOPE APPS");
   assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
   click(&mut m,90,height-273);assert_eq!(m.app_search.as_ref().unwrap().query(),b"FI");
   assert_eq!(m.app_search.as_ref().unwrap().cursor,2);
   click(&mut m,261,height-240);assert_eq!(m.command_palette().unwrap().query(),b"HELP");
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_dock_tools_and_pin_destinations_share_hub_without_client_mutation(){
 use dock_quick::{Action,Pin};
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();m.control(b"K2").unwrap();let windows=m.frame.windows;
  let panel=dock_quick::panel(width,height);
  let hit_rect=|m:&mut Manager,q:dock_quick::Rect|click(m,(q.x+q.w/2)as u16,(q.y+q.h/2)as u16);
  click(&mut m,550,height-24);
  hit_rect(&mut m,dock_quick::cell(panel,7)); // Apps fourth row.
  assert!(m.settings==Some(SettingsPage::Utilities));assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);
  m.control(b"Ka").unwrap();
  for (steps,pin,action,page) in [
   (6,Pin::Tools,Action::Tools,SettingsPage::Utilities),
   (7,Pin::Calculator,Action::Calculator,SettingsPage::Calculator),
   (8,Pin::Converter,Action::Converter,SettingsPage::Converter),
   (9,Pin::Capacity,Action::Capacity,SettingsPage::Capacity),
  ]{
   click(&mut m,550,height-24);hit_rect(&mut m,dock_quick::pin_entry(panel));
   hit_rect(&mut m,dock_quick::pin_cell(panel,2,false));
   for _ in 0..steps{hit_rect(&mut m,dock_quick::pin_cell(panel,1,true));}
   assert_eq!(m.dock_pins.draft(),pin);assert_eq!(m.dock_pins.values,[Pin::Files,Pin::Terminal]);
   assert!(m.settings.is_none());assert_eq!(m.frame.windows,windows);
   // Cancel first, then actually apply using keyboard.
   hit_rect(&mut m,dock_quick::pin_cell(panel,4,true));
   assert_eq!(m.dock_pins.values,[Pin::Files,Pin::Terminal]);
   hit_rect(&mut m,dock_quick::pin_cell(panel,2,false));
   for _ in 0..steps{hit_rect(&mut m,dock_quick::pin_cell(panel,1,true));}
   hit_rect(&mut m,dock_quick::pin_cell(panel,3,true));
   assert_eq!(m.dock_pins.values[0],pin);assert!(m.settings.is_none());
   hit_rect(&mut m,dock_quick::pin_cell(panel,6,false));
   assert_eq!(m.dock_pins.values[0],Pin::Files);
   hit_rect(&mut m,dock_quick::pin_cell(panel,8,false));assert_eq!(m.dock_pins.values[0],pin);
   // Only the committed destination is dispatched. No app ACK or movement.
   hit_rect(&mut m,dock_quick::pin_cell(panel,0,false));
   assert!(m.settings==Some(page));assert!(m.utility_origin==Some(UtilityOrigin::Apps));
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);assert!(!m.open_notes);
   assert_eq!(m.acknowledgement_mode(),if matches!(action,Action::Tools){4}else{desktop_launch::UTILITY_INPUT});
   if !matches!(action,Action::Tools){
    let back=m.launcher_choices().iter().position(|&(_,a,_,_)|matches!(a,LauncherAction::Settings(SettingsPage::Home))).unwrap();
    m.activate_launcher_choice(back);
    assert!(m.settings==Some(SettingsPage::Utilities));
   }
   m.control(b"Ka").unwrap();
   click(&mut m,550,height-24);hit_rect(&mut m,dock_quick::pin_entry(panel));
   hit_rect(&mut m,dock_quick::pin_cell(panel,4,false)); // Preview work preset.
   assert_eq!(m.dock_pins.proposed_pair(),Some([Pin::Files,Pin::Terminal]));
   let apply=m.dock_pins.rect(panel,1);hit_rect(&mut m,apply);
   assert_eq!(m.dock_pins.values,[Pin::Files,Pin::Terminal]);m.control(b"Ka").unwrap();
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn dock_routes_are_keyboard_accessible_without_changing_pins_or_client_focus(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());
  wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());
  wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  m.control(b"K2").unwrap();
  let windows=m.frame.windows;
  let pins=m.dock_pins.values;
  // Existing typed search suggests the wider command index; Enter never
  // launches an ambiguous Dock query or edits either committed slot.
  app_search(&mut m);type_bytes(&mut m,b"dock");
  assert!(m.app_search.as_ref().unwrap().view_match);
  m.control(b"K\n").unwrap();assert!(m.command_palette().is_none());
  m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
  assert_eq!(m.command_palette().unwrap().count(),2);
  m.control(b"K\n").unwrap();
  assert!(m.dock_quick.is_none());
  type_bytes(&mut m,b" pins");
  assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::DockPins);
  m.control(b"K\n").unwrap();assert_eq!(m.command_preview().unwrap().target,CommandTarget::DockPins);
  m.control(b"K\n").unwrap();assert!(!m.dock_pins.open);
  m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
  assert!(m.dock_pins.open);
  assert_eq!(m.dock_pins.values,pins);
  assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);
  // Back from Pins is the real Quick Actions header, not a second menu.
  for _ in 0..6{m.control(b"K\t").unwrap();}
  assert_eq!(m.dock_pins.focus,7);
  m.control(b"K\n").unwrap();
  assert!(!m.dock_pins.open);
  assert_eq!(m.dock_quick.unwrap().focus,dock_quick::PIN_ENTRY);
  m.control(b"Ka").unwrap();
  app_search(&mut m);type_bytes(&mut m,b"dock quick");m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
  assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::DockQuick);
  m.control(b"K\n").unwrap();assert_eq!(m.command_preview().unwrap().target,CommandTarget::DockQuick);
  m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
  assert!(m.dock_quick.is_some());assert!(!m.dock_pins.open);
  assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);
  assert_eq!(m.dock_pins.values,pins);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn recent_remove_confirm_restore_and_expire_never_reorder_queries_or_clients(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  for query in [b"open files".as_slice(),b"console",b"help",b"resolution"]{
   app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,query);m.control(b"K\n").unwrap();
   if m.launcher_mode()!=0{m.control(b"Ka").unwrap();}
  }
  let recent=m.recent_commands;let windows=m.frame.windows;let front=m.front();
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"help");let page=m.command_palette().unwrap().page_status();
  click(&mut m,190,height-80);click(&mut m,100,height-178);
  assert_eq!(m.command_preview(),recent[1]);
  click(&mut m,250,height-57);assert!(m.recent_remove());
  // Confirmation draws the exact selected identity and action, not a
  // generic destructive button. Check compact and wide in both themes.
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for (offset,label) in [(249,b"SHORTCUTS".as_slice()),(218,b"REMOVE THIS ROUTE ONLY"),(190,b"NO APP OR FILE CHANGES"),(124,b"NO ACTION TAKEN")]{
    let top=i32::from(height)-offset;
    for y in top..top+14{
     let mut actual=vec![0;usize::from(width)];
     m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(42,top,label,ink);
     assert!(actual[42..342].iter().zip(expected[42..342].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),"recent remove label {:?} row {}",label,y);
    }
   }
  }
  m.access=0;
  m.control(b"K\n").unwrap();assert_eq!(m.recent_commands,recent);assert!(m.recent_remove());
  click(&mut m,100,height-80);assert!(!m.recent_remove());assert_eq!(m.command_preview(),recent[1]);
  // Back, reopen the same review, then authenticate the removal by keyboard.
  click(&mut m,100,height-80);click(&mut m,100,height-178);
  m.control(b"K\t").unwrap();m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
  assert!(m.recent_remove());m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
  assert_eq!(m.recent_commands,[recent[0],recent[2],recent[3],None]);
  assert_eq!(m.recent_removal,Some((recent[1].unwrap(),1)));
  assert!(m.command_preview().is_none());assert!(m.recent_open());
  assert_eq!(m.command_palette().unwrap().query(),b"HELP");assert_eq!(m.command_palette().unwrap().page_status(),page);
  assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);assert!(!m.open_notes);
  m.control(&[b'K',0x10]).unwrap();
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::QueryOpen));
  m.control(&[b'K',0x10]).unwrap();
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::RecentRestore));
  m.control(b"K\n").unwrap();
  assert_eq!(m.recent_commands,recent);assert!(m.recent_removal.is_none());
  // A pending request is discarded on input loss, not converted to a removal.
  click(&mut m,100,height-178);click(&mut m,250,height-57);m.control(b"Q\0").unwrap();
  assert!(!m.recent_remove());assert_eq!(m.recent_commands,recent);
  m.control(b"Ka").unwrap();app_search(&mut m);click(&mut m,260,height-240);click(&mut m,190,height-80);
  // Remove the last item and ensure an unchanged first invocation preserves recovery.
  click(&mut m,100,height-113);click(&mut m,250,height-57);click(&mut m,260,height-80);
  assert_eq!(m.recent_commands,[recent[0],recent[1],recent[2],None]);
  m.remember_command(recent[0].unwrap());assert!(m.recent_removal.is_some());
  click(&mut m,250,height-57);assert_eq!(m.recent_commands,recent);
  click(&mut m,100,height-178);click(&mut m,250,height-57);click(&mut m,260,height-80);
  m.remember_command(recent[3].unwrap());assert!(m.recent_removal.is_none());
  let unchanged=m.recent_commands;click(&mut m,250,height-57);assert_eq!(m.recent_commands,unchanged);
  // A distinct clear remains permanent and expires a remove recovery point.
  click(&mut m,100,height-209);click(&mut m,250,height-57);click(&mut m,260,height-80);
  assert!(m.recent_removal.is_some());click(&mut m,260,height-80);click(&mut m,260,height-80);
  assert_eq!(m.recent_commands,[None;4]);assert!(m.recent_removal.is_none());
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn removed_recent_review_explains_exact_recovery_and_forgets_without_launching(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  for (at,value) in [(8,width),(10,height),(32,290),(34,170),(48,width-30),(50,100)]{
   wire[at..at+2].copy_from_slice(&value.to_le_bytes());
  }
  let mut m=Manager::new(&wire).unwrap();
  let mut p=ActionPalette::new();for &b in b"help"{p.key(b);}
  let route=p.single().unwrap();m.remember_command(route);
  let mut p=ActionPalette::new();for &b in b"calculator"{p.key(b);}
  let calculator=p.single().unwrap();m.remember_command(calculator);
  let windows=m.frame.windows;let front=m.front();
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"help");
  click(&mut m,190,height-80);click(&mut m,100,height-178);click(&mut m,250,height-57);click(&mut m,260,height-80);
  assert_eq!(m.recent_removal,Some((route,1)));
  let before=m.recent_commands;
  click(&mut m,100,height-56);assert!(m.recent_restore_review());
  m.control(b"K\n").unwrap();assert!(m.recent_restore_review());
  assert_eq!(m.recent_commands,before);
  for (status,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=status;
   for large in [false,true]{
    if m.access_tools.large_labels()!=large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (off,label) in [(249,route.label),(218,b"RESTORE TO SLOT 2"),(187,b"SESSION HISTORY ONLY"),(155,b"FORGET MAKES IT FINAL"),(124,b"NO APP WILL OPEN")]{
     let scale=if large&&label.len()*18<=306{3}else{2};
     let v=if large{3}else{2};
     for dy in 0..7*v{
      let mut pixels=vec![0;usize::from(width)];
      m.render_row(height-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..306{
       let(cell,bit)=(dx/(6*scale),dx%(6*scale));
       let on=cell<label.len()&&bit<scale*5&&font::glyph(label[cell])[dy/v]&(1<<(4-bit/scale))!=0;
       assert_eq!(pixels[42+dx]==ink,on,"recovery label {label:?} {width} {large} {dy} {dx}");
      }
     }
    }
   }
  }
  click(&mut m,100,height-80);assert!(!m.recent_restore_review());assert_eq!(m.recent_removal,Some((route,1)));
  click(&mut m,100,height-56);m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
  assert!(!m.recent_restore_review());assert_eq!(m.recent_removal,Some((route,1)));
  click(&mut m,100,height-56);click(&mut m,260,height-80);
  assert_eq!(m.recent_commands,[Some(calculator),Some(route),None,None]);assert!(m.recent_removal.is_none());
  click(&mut m,100,height-178);click(&mut m,250,height-57);click(&mut m,260,height-80);
  click(&mut m,100,height-56);click(&mut m,180,height-56); // explicit permanent forget
  assert!(m.recent_removal.is_none());assert_eq!(m.recent_commands,[Some(calculator),None,None,None]);
  assert!(!m.recent_restore_review());assert_eq!(m.command_palette().unwrap().query(),b"HELP");
  assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);assert!(!m.open_notes);
  // Last removed entry is still subject to permanent clear.
  click(&mut m,100,height-209);click(&mut m,250,height-57);click(&mut m,260,height-80);
  assert_eq!(m.recent_commands,[None;4]);assert!(m.recent_removal.is_some());
  click(&mut m,260,height-80);assert!(m.recent_clear());click(&mut m,260,height-80);
  assert!(m.recent_removal.is_none());assert_eq!(m.recent_commands,[None;4]);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn ordinary_app_search_clear_recovery_is_one_shot_and_keeps_cursor_and_parked_palette(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();app_search(&mut m);type_bytes(&mut m,b"journal");
  m.control(b"Q{").unwrap();m.control(b"Q]").unwrap();
  let before=m.app_search.as_ref().unwrap();
  assert_eq!(before.cursor,1);assert_eq!(before.visible_mask(),4);
  click(&mut m,250,height-202);
  let s=m.app_search.as_ref().unwrap();
  assert!(s.can_restore_query());assert_eq!(s.visible_mask(),7);
  assert!(s.query().is_empty());assert_eq!(s.cursor,0);
  assert_eq!(m.acknowledgement_mode(),2);
  let px=width-30;m.control(&[b'M',px as u8,(px>>8) as u8,100,0,0]).unwrap();
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   // Same native font and label geometry as the ordinary clear button.
   let top=i32::from(height)-214+9;
   for y in top..top+14{
    let mut actual=vec![0;usize::from(width)];
    m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    let mut expected=vec![0;usize::from(width)];
    SceneRow{y,pixels:&mut expected}.text(205,top,b"UNDO CLEAR",ink);
    assert!(actual[205..325].iter().zip(&expected[205..325]).all(|(&a,&e)|(a==ink)==(e==ink)),"{width}x{height} row {y}");
   }
  }
  m.access=0;
  // Keyboard reaches the same action and never opens the restored sole result.
  m.control(b"K\t").unwrap();m.control(b"K\t").unwrap();
  assert_eq!(m.launcher_focus,Some(1));m.control(b"K\n").unwrap();
  let s=m.app_search.as_ref().unwrap();
  assert_eq!(s.query(),b"JOURNAL");assert_eq!(s.cursor,1);assert_eq!(s.visible_mask(),4);
  assert!(!s.can_restore_query());assert_eq!(m.acknowledgement_mode(),2);
  // The parked command palette is independent of an ordinary app clear.
  m.open_command_palette(false);type_bytes(&mut m,b"help");click(&mut m,100,height-275);
  assert_eq!(m.app_search.as_ref().unwrap().query(),b"JOURNAL");
  click(&mut m,250,height-202);click(&mut m,250,height-202);
  assert_eq!(m.app_search.as_ref().unwrap().query(),b"JOURNAL");
  m.open_command_palette(false);assert_eq!(m.command_palette().unwrap().query(),b"HELP");
  click(&mut m,100,height-275);
  click(&mut m,250,height-202);type_bytes(&mut m,b"console");
  let s=m.app_search.as_ref().unwrap();assert!(!s.can_restore_query());assert_eq!(s.visible_mask(),2);
  click(&mut m,250,height-202);assert!(m.app_search.as_ref().unwrap().can_restore_query());
  click(&mut m,250,height-202);assert_eq!(m.app_search.as_ref().unwrap().query(),b"CONSOLE");
  click(&mut m,250,height-202);
  m.control(b"Q\0").unwrap();assert!(!m.app_search.as_ref().unwrap().can_restore_query());
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn dock_recent_commands_route_uses_same_list_and_explicit_preview_without_dispatch(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();m.control(b"K2").unwrap();
  let windows=m.frame.windows;let pins=m.dock_pins.values;
  let panel=dock_quick::panel(width,height);
  let recent_cell=dock_quick::cell(panel,8);
  let x=(recent_cell.x+recent_cell.w/2)as u16;let y=(recent_cell.y+recent_cell.h/2)as u16;
  click(&mut m,550,height-24);
  click(&mut m,x,y);assert!(m.recent_open());assert!(m.command_palette().is_some());
  assert_eq!(m.recent_commands,[None;4]);assert_eq!(m.launcher_focus,None);
  m.control(b"K\n").unwrap();assert!(m.recent_open());assert!(!m.open_notes);
  assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);
  // The Back action returns to the original command palette with no query.
  click(&mut m,100,height-80);assert!(!m.recent_open());assert_eq!(m.command_palette().unwrap().query(),b"");
  type_bytes(&mut m,b"calculator");m.control(b"K\n").unwrap();
  assert!(m.settings==Some(SettingsPage::Calculator));
  let history=m.recent_commands;assert_eq!(history[0].unwrap().target,CommandTarget::Calculator);
  m.control(b"Ka").unwrap();
  click(&mut m,550,height-24);
  for _ in 0..4{m.control(b"K\t").unwrap();}
  assert_eq!(m.dock_quick.unwrap().focus,8);
  m.control(b"K\n").unwrap();assert!(m.recent_open());assert_eq!(m.recent_commands,history);
  click(&mut m,100,height-208);assert_eq!(m.command_preview().unwrap().target,CommandTarget::Calculator);
  m.control(b"K\n").unwrap();assert!(m.command_preview().is_some());assert!(m.settings.is_none());
  click(&mut m,100,height-80);assert!(m.command_preview().is_none());assert_eq!(m.recent_commands,history);
  assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);assert_eq!(m.dock_pins.values,pins);
  m.control(b"Q\0").unwrap();assert!(!m.recent_open());assert!(m.command_preview().is_none());assert_eq!(m.recent_commands,history);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn dock_status_and_recent_pin_destinations_share_real_modal_state_and_recovery(){
 use dock_quick::Pin;
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();m.control(b"K2").unwrap();let windows=m.frame.windows;
  let panel=dock_quick::panel(width,height);
  let hit=|m:&mut Manager,r:dock_quick::Rect|click(m,(r.x+r.w/2)as u16,(r.y+r.h/2)as u16);
  let initial=m.dock_pins.values;let history=m.recent_commands;
  // Settings tab's fifth action opens the same live read-only tray.
  click(&mut m,550,height-24);hit(&mut m,dock_quick::cell(panel,3));
  hit(&mut m,dock_quick::cell(panel,8));
  assert!(m.status_tray.is_open());assert_eq!(m.front(),2);assert_eq!(m.frame.windows,windows);
  m.control(b"Ka").unwrap();assert!(!m.status_tray.is_open());
  for (steps,pin) in [(1,Pin::UnitConversions),(2,Pin::WindowVisibility),(3,Pin::DecimalMode),(4,Pin::FocusLayout),(5,Pin::Favorites),(6,Pin::Status),(7,Pin::Recent),(8,Pin::Capacity)]{
   click(&mut m,550,height-24);hit(&mut m,dock_quick::pin_entry(panel));
   hit(&mut m,dock_quick::pin_cell(panel,2,false));hit(&mut m,dock_quick::pin_cell(panel,2,true));
   for _ in 0..steps{hit(&mut m,dock_quick::pin_cell(panel,0,true));}
   assert_eq!(m.dock_pins.draft(),pin);
   assert_eq!(m.dock_pins.values,initial);assert!(!m.status_tray.is_open());assert!(!m.recent_open());assert!(!m.favorite_open());
   hit(&mut m,dock_quick::pin_cell(panel,4,true));assert_eq!(m.dock_pins.values,initial);
   hit(&mut m,dock_quick::pin_cell(panel,2,false));hit(&mut m,dock_quick::pin_cell(panel,2,true));
   for _ in 0..steps{hit(&mut m,dock_quick::pin_cell(panel,0,true));}
   hit(&mut m,dock_quick::pin_cell(panel,3,true));
   assert_eq!(m.dock_pins.values[0],pin);assert!(!m.status_tray.is_open());assert!(!m.recent_open());assert!(!m.favorite_open());
   hit(&mut m,dock_quick::pin_cell(panel,6,false));assert_eq!(m.dock_pins.values,initial);
   hit(&mut m,dock_quick::pin_cell(panel,8,false));assert_eq!(m.dock_pins.values[0],pin);
   hit(&mut m,dock_quick::pin_cell(panel,0,false));
   assert_eq!(m.status_tray.is_open(),pin==Pin::Status);assert_eq!(m.recent_open(),pin==Pin::Recent);assert_eq!(m.favorite_open(),pin==Pin::Favorites);assert_eq!(m.organizer.page==Some(OrganizerPage::FocusMode),pin==Pin::FocusLayout);
   assert_eq!(m.settings==Some(SettingsPage::DecimalCalculator),pin==Pin::DecimalMode);
   assert_eq!(m.settings==Some(SettingsPage::Capacity),pin==Pin::Capacity);
   assert_eq!(m.settings==Some(SettingsPage::DecimalHistory(desktop_decimal_calculator::HistoryPage::UnitMenu)),pin==Pin::UnitConversions);
   assert_eq!(m.organizer.page==Some(OrganizerPage::Visibility),pin==Pin::WindowVisibility);
   assert_eq!(m.recent_commands,history);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);
   assert!(!m.open_notes);
   // Pointer click at the existing dock Close tile dismisses either view.
   click(&mut m,60,height-24);
   assert!(!m.status_tray.is_open());assert!(!m.recent_open());assert!(!m.favorite_open());
   click(&mut m,550,height-24);hit(&mut m,dock_quick::pin_entry(panel));
   hit(&mut m,dock_quick::pin_cell(panel,4,false));assert_eq!(m.dock_pins.proposed_pair(),Some(initial));
   let apply=m.dock_pins.rect(panel,1);hit(&mut m,apply);assert_eq!(m.dock_pins.values,initial);
   m.control(b"Ka").unwrap();
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn favorite_order_moves_one_slot_without_opening_route_and_undoes_exact_order(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  for query in [b"help".as_slice(),b"resolution",b"live map"]{
   app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,query);
   click(&mut m,285,height-57);click(&mut m,100,height-208);
   click(&mut m,270,height-273);m.control(b"Ka").unwrap();
  }
  let before=m.favorite_commands;let recent=m.recent_commands;let geometry=m.frame.windows;
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"help");
  let query=m.command_palette().unwrap().page_status();
  click(&mut m,190,height-80);click(&mut m,270,height-273);click(&mut m,100,height-177);
  assert_eq!(m.command_preview().unwrap().target,CommandTarget::Display);
  click(&mut m,100,height-56);assert!(m.favorite_order());
  assert_eq!(m.favorite_position(),Some(1));assert_eq!(m.favorite_commands,before);
  let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for dy in 0..14{
    let y=height-225+dy;let mut actual=vec![0;width as usize];
    m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    let mut glyph=vec![0;width as usize];let mut reference=SceneRow{y:y as i32,pixels:&mut glyph};
    reference.text(42,i32::from(height)-225,b"POSITION",ink);
    reference.text(150,i32::from(height)-225,b"2/3",ink);
    assert!(actual[42..342].iter().zip(glyph[42..342].iter()).all(|(&a,&b)|(a==ink)==(b==ink)));
   }
  }
  m.access=0;click(&mut m,270,height-105);
  let mut moved=before;moved.swap(1,2);assert_eq!(m.favorite_commands,moved);
  assert_eq!(m.favorite_undo,Some(before));assert_eq!(m.favorite_position(),Some(2));
  click(&mut m,270,height-105);assert_eq!(m.favorite_commands,moved);assert_eq!(m.favorite_undo,Some(before));
  // Return to the same command, then the existing list and one-shot Undo.
  click(&mut m,100,height-73);assert!(!m.favorite_order());assert_eq!(m.command_preview().unwrap().target,CommandTarget::Display);
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::FavoriteOrder));
  click(&mut m,100,height-80);assert!(m.favorite_open());
  click(&mut m,270,height-56);assert_eq!(m.favorite_commands,before);assert!(m.favorite_undo.is_none());
  assert_eq!(m.recent_commands,recent);assert_eq!(m.frame.windows,geometry);assert_eq!(m.front(),1);
  assert_eq!(m.command_palette().unwrap().page_status(),query);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn favorite_order_local_undo_previews_rank_without_consuming_membership_recovery(){
 let mut m=manager();let h=600;
 for query in [b"help".as_slice(),b"resolution",b"live map"]{
  app_search(&mut m);click(&mut m,260,h-240);type_bytes(&mut m,query);
  click(&mut m,285,h-57);click(&mut m,100,h-208);
  click(&mut m,270,h-273);m.control(b"Ka").unwrap();
 }
 let before=m.favorite_commands;let membership_undo=m.favorite_undo;let recent=m.recent_commands;
 app_search(&mut m);click(&mut m,260,h-240);type_bytes(&mut m,b"help");
 click(&mut m,190,h-80);click(&mut m,270,h-273);click(&mut m,100,h-177);
 click(&mut m,100,h-56);assert!(m.favorite_order());assert!(m.favorite_order_undo().is_none());
 click(&mut m,270,h-73);assert_eq!(m.favorite_undo,membership_undo);assert_eq!(m.favorite_commands,before);
 click(&mut m,270,h-105);let moved=m.favorite_commands;
 assert_eq!(m.favorite_position(),Some(2));assert_eq!(m.favorite_order_undo(),Some(before));
 for _ in 0..4 {
  if m.launcher_focus.is_some_and(|i|matches!(m.launcher_choices()[i].1,LauncherAction::FavoriteOrderUndo)){break;}
  m.control(b"K\t").unwrap();
 }
 assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::FavoriteOrderUndo));
 assert_eq!(m.favorite_commands,moved);assert_eq!(m.favorite_undo,Some(before));
 m.control(&[b'M',24,3,100,0,0]).unwrap(); // x792, park away from glyphs
 for dy in 0..14{
  let y=h-225+dy;let mut rgb=vec![0;800];m.render_row(y,&mut rgb,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  let mut expect=vec![0;800];SceneRow{y:y as i32,pixels:&mut expect}.text(42,i32::from(h)-225,b"UNDO TO 2/3",0x263550);
  assert!(rgb[42..342].iter().zip(expect[42..342].iter()).all(|(&a,&b)|(a==0x263550)==(b==0x263550)));
 }
 m.control(b"K\n").unwrap();assert_eq!(m.favorite_commands,before);assert!(m.favorite_undo.is_none());
 assert_eq!(m.favorite_position(),Some(1));assert_eq!(m.recent_commands,recent);assert!(m.favorite_order());
 click(&mut m,270,h-73);assert_eq!(m.favorite_commands,before);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn favorite_order_enlarged_content_and_relocated_pointer_targets_fit_both_sizes(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  for query in [b"help".as_slice(),b"resolution",b"live map"]{
   app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,query);
   click(&mut m,285,height-57);click(&mut m,100,height-208);
   click(&mut m,270,height-273);m.control(b"Ka").unwrap();
  }
  let before=m.favorite_commands;
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"help");
  click(&mut m,190,height-80);click(&mut m,270,height-273);click(&mut m,100,height-177);
  click(&mut m,100,height-56);assert!(m.favorite_order());
  for code in [desktop_accessibility_extra::LARGE_LABELS,desktop_accessibility_extra::OUTLINE_FOCUS,desktop_accessibility_extra::COOL_ACCENT]{
   m.access_tools.apply(code,&mut m.launcher_focus);
  }
  let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
   m.access=access;
   let labels=[(249,before[1].unwrap().label),(225,b"POSITION 2/3".as_slice()),(202,b"ABOVE"),(179,before[0].unwrap().label),(156,b"BELOW"),(133,before[2].unwrap().label)];
   for (offset,label) in labels{
    let scale=if label.len()*18<=306{3}else{2};let pitch=scale*6;
    for dy in 0..21{
     let mut pixels=vec![0;usize::from(width)];
     m.render_row(height-offset+dy,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..306{
      let(cell,bit)=(dx/pitch,dx%pitch);
      let on=cell<label.len()&&bit<scale*5&&font::glyph(label[cell])[usize::from(dy)/3]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[42+dx]==ink,on,"{width} {access} {offset} {dy} {dx}");
     }
    }
   }
  }
  click(&mut m,270,height-85); // only enlarged row contains this lower-body point
  assert_eq!(m.favorite_position(),Some(2));
  click(&mut m,100,height-57);
  assert!(!m.favorite_order());assert_eq!(m.command_preview().unwrap(),before[1].unwrap());
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::FavoriteOrder));
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn favorites_keep_explicit_routes_separate_from_recent_and_preserve_search(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  for query in [b"help".as_slice(),b"resolution",b"live map",b"calculator",b"console"]{
   app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,query);
   click(&mut m,285,height-57);click(&mut m,100,height-208);
   assert!(m.command_preview().is_some());
   let recent=m.recent_commands;
   if query==b"help"{
    m.control(b"K\t").unwrap();m.control(b"K\t").unwrap();
    assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::FavoriteToggle));
    m.control(b"K\n").unwrap();
   }else{click(&mut m,270,height-273);} // Favorite, or disabled List Full.
   assert_eq!(m.recent_commands,recent);assert_eq!(m.front(),1);
   let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();
   m.control(&[b'M',a,b,c,d,0]).unwrap();
   let expected:&[u8]=if query==b"console"{b"LIST FULL"}else{b"UNFAVORITE"};
   for (access,ink) in [(0,0x263550),(super::HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for y in height-281..height-267{
     let mut actual=vec![0;width as usize];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let mut glyph=vec![0;width as usize];super::SceneRow{y:y as i32,pixels:&mut glyph}.text(205,(height-281)as i32,expected,ink);
     assert!(actual[205..325].iter().zip(glyph[205..325].iter()).all(|(&a,&b)|(a==ink)==(b==ink)));
    }
   }
   m.access=0;
   m.control(b"K\n").unwrap();assert!(m.command_preview().is_some());
   m.control(b"Ka").unwrap();
  }
  assert_eq!(m.favorite_commands.map(|c|c.unwrap().target),[CommandTarget::Shortcuts,CommandTarget::Display,CommandTarget::WindowOverlap,CommandTarget::Calculator]);
  assert_eq!(m.recent_commands,[None;4]);
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"help");
  let page=m.command_palette().unwrap().page_status();
  click(&mut m,190,height-80);click(&mut m,270,height-273);
  assert!(m.favorite_open());assert!(!m.recent_open());
  // Move the second favorite first, without opening it or touching Recent.
  click(&mut m,100,height-177);
  assert_eq!(m.command_preview().unwrap().target,CommandTarget::Display);
  click(&mut m,100,height-273);
  assert_eq!(m.favorite_commands[0].unwrap().target,CommandTarget::Display);
  assert_eq!(m.recent_commands,[None;4]);assert_eq!(m.front(),1);
  click(&mut m,100,height-80);
  click(&mut m,100,height-177);
  assert_eq!(m.command_preview().unwrap().target,CommandTarget::Shortcuts);
  click(&mut m,270,height-273); // Remove only this favorite.
  assert_eq!(m.favorite_commands[0].unwrap().target,CommandTarget::Display);
  assert!(m.favorite_commands[3].is_none());assert_eq!(m.recent_commands,[None;4]);
  click(&mut m,100,height-80);assert!(m.favorite_open());
  let removed=m.favorite_commands;let saved=m.favorite_undo.unwrap();
  assert_eq!(saved[1].unwrap().target,CommandTarget::Shortcuts);
  let geometry=m.frame.windows;
  // Restore the previous order once, without opening any route.
  for _ in 0..COMMAND_FAVORITE_VIEW.len(){if m.launcher_focus==Some(6){break;}m.control(b"K\t").unwrap();}
  assert_eq!(m.launcher_focus,Some(6));assert_eq!(m.favorite_commands,removed);
  m.control(b"K\n").unwrap();assert_eq!(m.favorite_commands,saved);assert!(m.favorite_undo.is_none());
  click(&mut m,270,height-56);assert_eq!(m.favorite_commands,saved); // consumed
  click(&mut m,270,height-273);assert!(m.favorite_clear());assert_eq!(m.favorite_commands,saved);
  m.control(b"K\n").unwrap();assert!(m.favorite_clear());assert_eq!(m.favorite_commands,saved);
  click(&mut m,100,height-80);assert!(!m.favorite_clear());assert_eq!(m.favorite_commands,saved);
  click(&mut m,270,height-273);click(&mut m,270,height-80);
  assert_eq!(m.favorite_commands,[None;4]);assert_eq!(m.favorite_undo,Some(saved));assert!(!m.favorite_clear());
  m.control(b"K\t").unwrap();m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(6));
  let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
  for (access,ink) in [(0,0x263550),(super::HIGH_CONTRAST,0xffffff)]{
   m.access=access;
   for y in height-249..height-235{
    let mut actual=vec![0;width as usize];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    let mut expected=vec![0;width as usize];super::SceneRow{y:y as i32,pixels:&mut expected}.text(42,(height-249)as i32,b"RESTORE PREVIOUS LIST",ink);
    assert!(actual[42..342].iter().zip(expected[42..342].iter()).all(|(&a,&b)|(a==ink)==(b==ink)));
   }
  }
  assert_eq!(m.favorite_commands,[None;4]);m.access=0;
  m.control(b"K\n").unwrap();assert_eq!(m.favorite_commands,saved);assert!(m.favorite_undo.is_none());
  assert_eq!(m.recent_commands,[None;4]);assert_eq!(m.frame.windows,geometry);
  // Reapply the earlier removal, leaving the pre-existing scenario intact.
  click(&mut m,100,height-177);click(&mut m,270,height-273);click(&mut m,100,height-80);
  assert_eq!(m.favorite_commands,removed);
  click(&mut m,100,height-80);assert!(m.recent_open());assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::FavoriteOpen));
  click(&mut m,100,height-80);assert_eq!(m.command_palette().unwrap().query(),b"HELP");
  assert_eq!(m.command_palette().unwrap().page_status(),page);
  click(&mut m,190,height-80);click(&mut m,270,height-273);click(&mut m,100,height-208);
  click(&mut m,270,height-80);assert!(m.settings==Some(SettingsPage::Display));
  assert_eq!(m.recent_commands[0].unwrap().target,CommandTarget::Display);
  assert_eq!(m.favorite_commands[0].unwrap().target,CommandTarget::Display);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn enlarged_review_cancel_keeps_search_input_and_dock_close_dismisses(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());
  wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());
  wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  let windows=m.frame.windows;let front=m.frame.front;
  m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"converter");
  click(&mut m,285,height-57);click(&mut m,100,height-208);
  assert_eq!(m.command_preview().unwrap().target,CommandTarget::Converter);
  click(&mut m,100,height-80);
  assert!(m.command_preview().is_none());
  assert_eq!(m.command_palette().unwrap().query(),b"CONVERTER");
  type_bytes(&mut m,b"a");
  assert_eq!(m.command_palette().unwrap().query(),b"CONVERTERA");
  assert!(m.frame.launcher);
  click(&mut m,65,height-25);
  assert!(!m.frame.launcher);assert!(m.settings.is_none());
  assert_eq!(m.frame.windows,windows);assert_eq!(m.frame.front,front);
  assert!(!m.open_notes);assert!(m.recent_commands.iter().all(Option::is_none));
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn review_keywords_fit_every_route_and_enlarged_recents_keep_review_inert(){
 let mut p=ActionPalette::new();
 loop{
  for slot in 0..4{
   let Some(command)=p.item(slot) else{continue;};
   let mut rest=command.aliases();
   for _ in 0..3{
    if rest.is_empty(){break;}
    let n=command_alias_line(rest);
    assert!(n>0&&n<=23);
    assert!(n==rest.len()||rest[n]==b' ', "{:?}",command);
    rest=&rest[n..];
    if rest.first()==Some(&b' '){rest=&rest[1..];}
   }
   assert!(rest.is_empty(),"{:?}",command);
  }
  if !p.move_page(true){break;}
 }
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"converter");
  click(&mut m,285,height-57);click(&mut m,100,height-208);
  let command=m.command_preview().unwrap();
  assert_eq!(command.target,CommandTarget::Converter);
  let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
  let normal=[(171,b"RADIX HEX BINARY BITS".as_slice()),(152,b"DURATION SECONDS OCTAL"),(133,b"BASES")];
  let large=[(249,b"CONVERTER".as_slice()),(225,b"OPENS VIEW ONLY"),(177,b"RADIX HEX BINARY BITS"),(154,b"DURATION SECONDS OCTAL"),(131,b"BASES")];
  for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
   m.access=access;
   for (enlarged,fields) in [(false,normal.as_slice()),(true,large.as_slice())]{
    if m.access_tools.large_labels()!=enlarged{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let reason=b"EXACT MATCH";
    let scale=if enlarged&&reason.len()*18<=184{3}else{2};
    let v=if enlarged{3}else{2};
    for dy in 0..7*v{
     let mut pixels=vec![0;usize::from(width)];
     m.render_row(height-if enlarged{201}else{190}+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..184{
      let(cell,bit)=(dx/(6*scale),dx%(6*scale));
      let on=cell<reason.len()&&bit<5*scale&&font::glyph(reason[cell])[dy/v]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[164+dx]==ink,on,"match reason {width} {access} {enlarged} {dy} {dx}");
     }
    }
    for &(off,label) in fields{
     let scale=if enlarged&&label.len()*18<=306{3}else{2};
     let pitch=scale*6;let vertical=if enlarged{3}else{2};
     for dy in 0..7*vertical{
      let mut pixels=vec![0;usize::from(width)];
      m.render_row(height-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..306{
       let(cell,bit)=(dx/pitch,dx%pitch);
       let on=cell<label.len()&&bit<scale*5&&font::glyph(label[cell])[dy/vertical]&(1<<(4-bit/scale))!=0;
       assert_eq!(pixels[42+dx]==ink,on,"{width} {access} {off} {dy} {dx}");
      }
     }
    }
   }
  }
  // Favorite and back never open the route or touch Recent.
  click(&mut m,270,height-273);assert_eq!(m.favorite_commands[0],Some(command));
  click(&mut m,100,height-80);assert!(m.command_preview().is_none());
  assert_eq!(m.command_palette().unwrap().query(),b"CONVERTER");
  assert!(m.access_tools.large_labels());
  m.control(&[b'M',a,b,c,d,0]).unwrap();
  for dy in 0..21{
   let mut pixels=vec![0;usize::from(width)];
   m.render_row(height-253+dy,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   for dx in 0..192{
    let(cell,bit)=(dx/18,dx%18);let label=b"CONVERTER";
    let on=cell<label.len()&&bit<15&&font::glyph(label[cell])[usize::from(dy)/3]&(1<<(4-bit/3))!=0;
    assert_eq!(pixels[42+dx]==0xffffff,on,"enlarged cancel query {width} {dy} {dx}");
   }
  }
  click(&mut m,190,height-80);click(&mut m,270,height-273);assert!(m.favorite_open());
  m.access=0;
  m.control(&[b'M',a,b,c,d,0]).unwrap();
  for dy in 0..21{
   let mut pixels=vec![0;usize::from(width)];
   m.render_row(height-219+dy,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   for dx in 0..236{
    let(cell,bit)=(dx/18,dx%18);
    let on=cell<command.label.len()&&bit<15&&font::glyph(command.label[cell])[usize::from(dy)/3]&(1<<(4-bit/3))!=0;
    assert_eq!(pixels[42+dx]==0x263550,on,"favorite {width} {dy} {dx}");
   }
  }
  click(&mut m,100,height-197);assert_eq!(m.command_preview(),Some(command)); // lower-body row hit
  assert_eq!(m.front(),1);assert_eq!(m.recent_commands,[None;4]);
  click(&mut m,100,height-80);assert!(m.favorite_open());assert_eq!(m.favorite_commands[0],Some(command));
  // Only the explicit Open View action records a recent entry. Reopen
  // its enlarged row and review it without executing or reordering.
  click(&mut m,100,height-208);click(&mut m,260,height-80);
  assert_eq!(m.recent_commands[0],Some(command));
  m.control(b"Ka").unwrap();app_search(&mut m);click(&mut m,260,height-240);
  click(&mut m,190,height-80);assert!(m.recent_open());
  m.control(&[b'M',a,b,c,d,0]).unwrap();
  for dy in 0..21{
   let mut pixels=vec![0;usize::from(width)];
   m.render_row(height-219+dy,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   for dx in 0..236{
    let(cell,bit)=(dx/18,dx%18);
    let on=cell<command.label.len()&&bit<15&&font::glyph(command.label[cell])[usize::from(dy)/3]&(1<<(4-bit/3))!=0;
    assert_eq!(pixels[42+dx]==0x263550,on,"recent {width} {dy} {dx}");
   }
  }
  click(&mut m,100,height-197);assert_eq!(m.command_preview(),Some(command));
  click(&mut m,100,height-80);assert!(m.recent_open());
  assert_eq!(m.recent_commands,[Some(command),None,None,None]);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn pin_review_connects_existing_command_and_pin_history_without_launching(){
 use super::dock_quick::{Pin,PinNav};
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;let pins=m.dock_pins.values;
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"capacity");
  click(&mut m,285,height-57);click(&mut m,100,height-208);
  let preview=m.command_preview().unwrap();assert_eq!(preview.target,CommandTarget::Capacity);
  click(&mut m,270,height-57);
  assert!(m.command_pin_review());assert_eq!(m.launcher_focus,Some(0));
  assert_eq!(m.dock_pins.values,pins);assert_eq!(m.acknowledgement_mode(),2);
  for c in [b'a',b'q',b'R',b'S',b'[',b'9']{m.control(&[b'Q',c]).unwrap();}
  assert_eq!(m.launcher_focus,Some(0));assert_eq!(m.command_preview(),Some(preview));
  m.control(b"K\n").unwrap();assert!(!m.command_pin_review());assert_eq!(m.dock_pins.values,pins);
  assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::CommandPinRoute));
  m.control(b"K\n").unwrap();assert!(m.command_pin_review());m.quarantine_pointer();
  assert!(!m.command_pin_review());assert_eq!(m.dock_pins.values,pins);
  let [a,b]=270u16.to_le_bytes();let [c,d]=(height-57).to_le_bytes();
  m.control(&[b'M',a,b,c,d,0]).unwrap(); // Re-arm after input loss.
  click(&mut m,270,height-57);m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
  assert_eq!(m.dock_pins.values,[Pin::Capacity,pins[1]]);
  assert!(!m.command_pin_review());assert_eq!(m.command_preview(),Some(preview));
  assert_eq!(m.command_palette().unwrap().query(),b"CAPACITY");
  assert!(m.settings.is_none());assert!(!m.open_notes);assert_eq!(m.front(),1);assert_eq!(m.frame.windows,windows);
  assert!(m.recent_commands.iter().all(Option::is_none));assert!(m.favorite_commands.iter().all(Option::is_none));
  click(&mut m,270,height-57);
  assert!(!m.launcher_choice_enabled(LauncherAction::CommandPinSlot(0)));
  click(&mut m,100,height-126); // Already-filled slot, inert.
  assert!(m.command_pin_review());assert_eq!(m.dock_pins.values,[Pin::Capacity,pins[1]]);
  click(&mut m,265,height-126); // Explicit right replacement, no route activation.
  assert_eq!(m.dock_pins.values,[Pin::Capacity,Pin::Capacity]);assert!(!m.command_pin_review());
  m.control(b"Ka").unwrap();m.dock_pins.show();
  assert!(matches!(m.dock_pins.activate(6),PinNav::Stay));assert_eq!(m.dock_pins.values,[Pin::Capacity,pins[1]]);
  m.dock_pins.activate(8);assert_eq!(m.dock_pins.values,[Pin::Capacity,Pin::Capacity]);
  assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  m.dock_pins.close();app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"journal");
  click(&mut m,285,height-57);click(&mut m,100,height-208);
  assert_eq!(m.command_preview().unwrap().target,CommandTarget::Notes);
  assert!(!m.launcher_choice_visible(LauncherAction::CommandPinRoute));
  click(&mut m,270,height-57);assert!(!m.command_pin_review());assert!(!m.open_notes);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn pin_review_current_slots_and_target_are_exact_normal_and_enlarged_pixels(){
 use super::{font,HIGH_CONTRAST,desktop_accessibility_extra::LARGE_LABELS};
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  m.dock_pins.assign_route(0,dock_quick::Pin::Help);
  m.dock_pins.assign_route(1,dock_quick::Pin::Search);
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"capacity");click(&mut m,285,height-57);
  click(&mut m,100,height-208);click(&mut m,270,height-57);
  let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
  for (large,vertical) in [(false,2),(true,3)]{
   if large{m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);}
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,span,label) in [(42,249,306,b"DATA SIZE".as_slice()),(42,216,145,b"LEFT NOW"),(205,216,145,b"RIGHT NOW"),
       (42,192,145,b"GUIDED HELP"),(205,192,145,b"APP SEARCH")]{
     let scale=if large&&label.len()*18<=span{3}else{2};let pitch=scale*6;
     for dy in 0..7*vertical{
      let mut row=vec![0;usize::from(width)];m.render_row(height-offset+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{let(i,bit)=(dx/pitch,dx%pitch);let on=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/vertical]&(1<<(4-bit/scale))!=0;
       assert_eq!(row[x+dx]==ink,on,"{width} {large} {access} {label:?} {dx},{dy}");}
     }
    }
   }
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn app_search_recovery_leaves_the_exact_title_and_distinct_pointer_rows(){
 for (w,h) in [(640u16,480u16),(1280,800)]{
  let mut m=manager();m.frame.width=w;m.frame.height=h;m.frame.windows[1].x=290;m.frame.windows[1].y=170;
  app_search(&mut m);type_bytes(&mut m,b"math");
  let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
  let title=b"APP SEARCH";
  for dy in 0..14{
   let mut pixels=vec![0;usize::from(w)];m.render_row(h-244+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   for dx in 0..168{
    let i=dx/12;let bit=dx%12;
    let lit=i<title.len()&&bit<10&&font::glyph(title[i])[dy/2]&(1<<(4-bit/2))!=0;
    assert_eq!(pixels[36+dx]==0x263550,lit,"title {w} {dx},{dy}");
   }
  }
  m.control(b"K\n").unwrap();assert_eq!(m.app_search.as_ref().unwrap().query(),b"MATH");
  assert!(m.command_palette().is_none());
  click(&mut m,150,h-202);assert_eq!(m.app_search.as_ref().unwrap().query(),b"MAT");
  click(&mut m,150,h-202);assert_eq!(m.app_search.as_ref().unwrap().query(),b"MATH");
  click(&mut m,75,h-202);assert!(m.app_search.is_none());
 }
}
#[test]
fn app_search_text_recovery_is_independent_of_clear_and_parked_command_query(){
 for (w,h) in [(640u16,480u16),(1280,800)]{
  let mut m=manager();m.frame.width=w;m.frame.height=h;m.frame.windows[1].x=290;m.frame.windows[1].y=170;app_search(&mut m);type_bytes(&mut m,b"brwse");
  let original=m.app_search.as_ref().unwrap().query().to_vec();
  m.app_search.as_mut().unwrap().cursor=2;type_bytes(&mut m,b"o");
  let search=m.app_search.as_ref().unwrap();assert_eq!(search.query(),b"BROWSE");assert_eq!(search.cursor,3);
  m.launcher_focus=Some(1);m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(7));m.control(b"K\n").unwrap();
  let search=m.app_search.as_ref().unwrap();assert_eq!(search.query(),original);assert_eq!(search.cursor,2);
  click(&mut m,150,h-202);
  let search=m.app_search.as_ref().unwrap();assert_eq!(search.query(),b"BROWSE");assert_eq!(search.cursor,3);
  click(&mut m,260,h-202);assert!(m.app_search.as_ref().unwrap().can_restore_query());
  click(&mut m,260,h-202);assert!(!m.app_search.as_ref().unwrap().can_recover_edit());
  assert_eq!(m.app_search.as_ref().unwrap().query(),b"BROWSE");
 }
}


#[cfg(not(feature="slint-about"))]
#[test]
fn native_menu_rounding_preserves_inner_and_high_contrast_pixels(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&width.to_le_bytes());
  wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());
  wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  wire[48..50].copy_from_slice(&(width-30).to_le_bytes());
  wire[50..52].copy_from_slice(&100u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  let (left,bottom,w,rows)=LAUNCHER_PANEL;let top=i32::from(height)-bottom;
  let render=|m:&Manager,y:i32|{
   let mut row=vec![0;width as usize];
   m.render_row(y as u16,&mut row,[0x00ff0000,0x0000ff00,0x000000ff],|_,_,_|Some(())).unwrap();
   row
  };
  let before=render(&m,top);
  m.control(b"Ka").unwrap();
  assert!(m.frame.launcher);
  let rounded=render(&m,top);
  let left=left as usize;let right=left+w as usize;
  assert_eq!(&rounded[left..left+4],&before[left..left+4]);
  assert_eq!(&rounded[right-4..right],&before[right-4..right]);
  assert_ne!(rounded[left+4],before[left+4]);
  assert_eq!(rounded[left+4],rounded[right-5]);
  let center=render(&m,top+rows/2);
  assert_ne!(center[left],center[left+1]);
  assert_eq!(center[left],center[right-1]);
  m.access=HIGH_CONTRAST;
  let square=render(&m,top);
  assert_eq!(square[left],square[left+4]);
  assert_eq!(square[right-1],square[left]);
  // The outer rectangle remains the original modal geometry. Clicking
  // its transparent looking corner must not dismiss/focus/drag anything.
  assert_eq!(m.launcher_panel(),LAUNCHER_PANEL);
  m.access=0;let prior=m.frame.windows;let front=m.frame.front;
  click(&mut m,left as u16,top as u16);
  assert!(m.frame.launcher);assert_eq!(m.frame.front,front);
  assert_eq!(m.frame.windows,prior);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn large_search_queries_use_full_glyphs_and_matching_pointer_caret_stops(){
 for (w,h) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&w.to_le_bytes());wire[10..12].copy_from_slice(&h.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  m.access=HIGH_CONTRAST;
  m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
  app_search(&mut m);
  for (command,query) in [(false,b"DOCUMENTS".as_slice()),(false,b"1234567890ABCDE"),(true,b"CONSOLE"),(true,b"1234567890ABCDEF")]{
   if command && m.command_palette().is_none(){click(&mut m,260,h-240);}
   if command{m.app_search.as_mut().unwrap().active_commands_mut().unwrap().key(0);}
   else{m.app_search.as_mut().unwrap().clear_query();}
   type_bytes(&mut m,query);
   let pitch=if query.len()<=10{18}else{12};
   let start=if command{h-253}else{h-173};
   let caret=if command{h-231}else{h-151};
   // Click the midpoint nearest to the third displayed insertion stop.
   click(&mut m,42+3*pitch as u16,start+9);
   let s=m.app_search.as_ref().unwrap();
   assert_eq!(if command{s.active_commands().unwrap().cursor()}else{s.cursor},3);
   let px=w-30;m.control(&[b'M',px as u8,(px>>8) as u8,100,0,0]).unwrap();
   for dy in 0..21u16{
    let mut row=vec![0;w as usize];
    m.render_row(start+dy,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    let scale=pitch/6;
    for (i,&ch) in query.iter().enumerate(){
     let bits=font::glyph(ch)[usize::from(dy/3)];
     for k in 0..pitch{
      let expected=k<scale*5&&(bits&(1<<(4-k/scale))!=0);
      assert_eq!(row[42+i*pitch+k]==0xffffff,expected,"query {query:?}, row {dy}, cell {i} at {w}x{h}");
     }
    }
   }
   let mut row=vec![0;w as usize];
   m.render_row(caret,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   let x=41+3*pitch;
   assert_eq!(&row[x..x+3],&[0xffffff;3]);
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn rounded_dock_preserves_hit_rectangles_and_readability_aid_square_edges(){
 for (w,h) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&w.to_le_bytes());wire[10..12].copy_from_slice(&h.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  let render=|m:&Manager,y:u16|{
   let mut row=vec![0;w as usize];m.render_row(y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();row
  };
  let row=render(&m,h-34);
  assert_eq!(&row[20..22],&[0xecf1fd;2]);assert_eq!(row[22],0x534191);
  // Even the visually rounded corner remains inside the existing tile.
  click(&mut m,252,h-34);assert_eq!(m.front(),2);
  click(&mut m,20,h-34);assert!(m.frame.launcher);
  let row=render(&m,h-10);
  assert_eq!(&row[20..22],&[0xecf1fd;2]);assert_eq!(row[22],0xffffff);
  click(&mut m,20,h-34);assert!(!m.frame.launcher);
  let x=w-30;m.control(&[b'M',x as u8,(x>>8) as u8,100,0,0]).unwrap();
  m.access=HIGH_CONTRAST;
  let square=render(&m,h-34);assert_eq!(square[20],square[22]);
  m.access=0;
  m.access_tools.apply(desktop_accessibility_extra::DOCK_FOCUS,&mut m.launcher_focus);
  let square=render(&m,h-34);assert_eq!(square[20],square[22]);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn command_focus_layout_alias_opens_only_the_existing_review_route(){
    let mut m=manager();let frame=DesktopFrame::parse(&m.wire()).unwrap();
    app_search(&mut m);click(&mut m,260,360);
    type_bytes(&mut m,b"solo");assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::FocusLayout);
    m.control(b"K\n").unwrap();
    assert_eq!(m.organizer.page,Some(OrganizerPage::FocusMode));
    assert_eq!(DesktopFrame::parse(&m.wire()).unwrap().windows,frame.windows);
    assert_eq!(m.front(),frame.front);
    assert!(!m.organizer.focus_layout.has_review());
}

#[cfg(not(feature="slint-about"))]
#[test]
fn command_focus_layout_pin_uses_same_modal_route_and_does_not_apply_focus(){
    use dock_quick::Pin;
    let mut m=manager();let before=m.frame.windows;
    assert_eq!(Pin::for_command(CommandTarget::FocusLayout),Some(Pin::FocusLayout));
    m.run_quick_action(Pin::FocusLayout.action().unwrap());
    assert_eq!(m.organizer.page,Some(OrganizerPage::FocusMode));
    assert!(!m.organizer.focus_layout.has_review());
    assert_eq!(m.frame.windows,before);assert_eq!(m.front(),1);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn confirmed_decimal_command_pin_opens_the_same_native_mode_without_launching_an_app(){
    use dock_quick::Pin;
    let mut m=manager();let before=m.frame.windows;let initial=m.dock_pins.values;
    app_search(&mut m);click(&mut m,260,360);let h=m.frame.height;click(&mut m,290,h-56);
    type_bytes(&mut m,b"temperature");
    m.control(b"K\n").unwrap();assert_eq!(m.command_preview().unwrap().target,CommandTarget::DecimalMode);
    assert_eq!(Pin::for_command(CommandTarget::DecimalMode),Some(Pin::DecimalMode));
    assert_eq!(m.dock_pins.values,initial);
    click(&mut m,250,h-56);assert!(m.command_pin_review());
    click(&mut m,100,h-80); // Cancel preview using the existing bottom review control.
    assert_eq!(m.dock_pins.values,initial);assert!(!m.command_pin_review());
    click(&mut m,250,h-56);assert!(m.command_pin_review());
    click(&mut m,100,h-127);assert_eq!(m.dock_pins.values[0],Pin::DecimalMode);
    assert!(m.settings.is_none());assert_eq!(m.frame.windows,before);
    m.run_quick_action(Pin::DecimalMode.action().unwrap());
    assert!(m.settings==Some(SettingsPage::DecimalCalculator));assert_eq!(m.frame.windows,before);
    assert!(!m.open_notes);assert_eq!(m.front(),1);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn percent_and_discount_search_open_only_existing_decimal_mode(){
 for q in [b"percent".as_slice(),b"discount",b"temperature"]{
  let mut m=manager();let baseline=m.frame.windows;
  app_search(&mut m);click(&mut m,260,360);let h=m.frame.height;
  click(&mut m,290,h-56);type_bytes(&mut m,q);
  assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::DecimalMode);
  m.control(b"K\n").unwrap();assert_eq!(m.command_preview().unwrap().target,CommandTarget::DecimalMode);
  assert!(m.settings.is_none());assert_eq!(m.frame.windows,baseline);
  click(&mut m,250,h-80);assert!(m.settings==Some(SettingsPage::DecimalCalculator));
  assert_eq!(m.frame.windows,baseline);assert!(!m.open_notes);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn command_visibility_search_opens_one_non_mutating_route(){
 let mut m=manager();let baseline=m.frame;
 app_search(&mut m);click(&mut m,260,360);
 type_bytes(&mut m,b"visibility");
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::WindowVisibility);
 m.control(b"K\n").unwrap();
 assert_eq!(m.organizer.page,Some(OrganizerPage::Visibility));
 assert_eq!(m.frame.windows,baseline.windows);assert_eq!(m.front(),baseline.front);
 assert!(!m.organizer.focus_layout.has_review());
}

#[cfg(not(feature="slint-about"))]
#[test]
fn command_visibility_pin_reuses_exact_existing_modal_route_without_mutating_windows(){
 use dock_quick::Pin;
 let mut m=manager();let before=m.frame;
 assert_eq!(Pin::for_command(CommandTarget::WindowVisibility),Some(Pin::WindowVisibility));
 m.run_quick_action(Pin::WindowVisibility.action().unwrap());
 assert_eq!(m.organizer.page,Some(OrganizerPage::Visibility));
 assert_eq!(m.frame.windows,before.windows);assert_eq!(m.front(),before.front);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn recent_query_view_records_only_explicit_route_choices_and_recalls_without_launch(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  let commands=|m:&mut Manager,q:&[u8]|{app_search(m);click(m,260,height-240);type_bytes(m,q);};
  let history=|m:&mut Manager|{click(m,190,height-80);assert!(m.recent_open());click(m,100,height-273);assert!(m.query_open());};
  for q in [b"help".as_slice(),b"console",b"live map"]{
   commands(&mut m,q);m.control(b"K\n").unwrap();if m.launcher_mode()!=0{m.control(b"Ka").unwrap();}
  }
  assert_eq!(m.query_history.item(0).unwrap().query(),b"LIVE MAP");
  assert_eq!(m.query_history.item(1).unwrap().query(),b"CONSOLE");
  assert_eq!(m.query_history.item(2).unwrap().query(),b"HELP");
  // Selecting a preview but canceling it does not record a query.
  commands(&mut m,b"resolution");click(&mut m,285,height-57);m.control(b"K\n").unwrap();
  assert!(m.command_preview().is_some());click(&mut m,100,height-80);m.control(b"Ka").unwrap();
  assert_eq!(m.query_history.item(0).unwrap().query(),b"LIVE MAP");
  commands(&mut m,b"open files");
  let prior=m.command_palette().unwrap().snapshot();let old_page=m.command_palette().unwrap().page_status();
  let geometry=m.frame.windows;let front=m.front();let recent=m.recent_commands;
  history(&mut m);
  // Unfocused Enter and direct typing are inert in the history modal.
  m.control(b"K\n").unwrap();m.control(b"Qx").unwrap();assert!(m.query_open());
  assert_eq!(m.command_palette().unwrap().snapshot(),prior);
  m.control(b"K\t").unwrap();assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::QuerySlot(0)));
  m.control(b"K\n").unwrap();
  assert!(!m.query_open());assert_eq!(m.command_palette().unwrap().query(),b"LIVE MAP");
  assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::WindowOverlap);
  assert!(m.settings.is_none());assert!(!m.open_notes);
  assert_eq!(m.frame.windows,geometry);assert_eq!(m.front(),front);assert_eq!(m.recent_commands,recent);
  history(&mut m);assert!(m.query_can_undo());click(&mut m,100,height-273);
  assert!(!m.query_open());assert_eq!(m.command_palette().unwrap().snapshot(),prior);assert_eq!(m.command_palette().unwrap().page_status(),old_page);
  history(&mut m);click(&mut m,100,height-177);assert_eq!(m.command_palette().unwrap().query(),b"CONSOLE");
  type_bytes(&mut m,b"x");history(&mut m);assert!(!m.query_can_undo());
  click(&mut m,270,height-273);assert!(m.query_clear());
  m.control(b"K\n").unwrap();assert!(m.query_clear());assert!(m.query_history.item(0).is_some());
  click(&mut m,100,height-80);assert!(m.query_open()&&!m.query_clear());
  click(&mut m,270,height-273);click(&mut m,270,height-80);
  assert!(m.query_open()&&!m.query_clear());assert!(m.query_history.item(0).is_none());
  assert_eq!(m.recent_commands,recent);assert_eq!(m.frame.windows,geometry);assert_eq!(m.front(),front);
  click(&mut m,100,height-80);assert!(m.recent_open());click(&mut m,100,height-80);
  assert_eq!(m.command_palette().unwrap().query(),b"CONSOLEX");
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn recent_query_review_glyphs_are_complete_at_both_sizes_and_contrast_modes(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,height-240);type_bytes(&mut m,b"work area usage");
  m.control(b"K\n").unwrap();m.control(b"Ka").unwrap();
  app_search(&mut m);click(&mut m,260,height-240);click(&mut m,190,height-80);click(&mut m,100,height-273);
  m.control(b"K\t").unwrap();
  pointer_for_query_test(&mut m,width-8,100);
  let verify=|m:&Manager,large:bool,ink:u32,label:&[u8]|{
   let scale=if large&&label.len()*18<=306{3}else{2};let pitch=if label.len()*scale*6<=306{scale*6}else{scale*5+1};
   for dy in 0..if large{21}else{14}{
    let y=height-249+dy as u16;let mut actual=vec![0;width as usize];
    m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    for dx in 0..306{
     let (i,bit)=(dx/pitch,dx%pitch);
     let lit=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
     assert_eq!(actual[42+dx]==ink,lit,"query summary {width} {label:?} {dx},{dy}");
    }
   }
  };
  for large in [false,true]{
   if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);m.launcher_focus=Some(0);}
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;verify(&m,large,ink,b"ALL SMART BEST ALIAS");
   }
  }
  assert_eq!(m.query_history.item(0).unwrap().query(),b"WORK AREA USAGE");
  assert!(m.query_open());assert!(m.command_preview().is_none());
 }
}
#[cfg(not(feature="slint-about"))]
fn pointer_for_query_test(m:&mut Manager,x:u16,y:u16){
 let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
}

#[cfg(not(feature="slint-about"))]
#[test]
fn query_clear_input_loss_preserves_history_but_replacement_compositor_never_inherits_it(){
 for (w,h) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&w.to_le_bytes());wire[10..12].copy_from_slice(&h.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,h-240);type_bytes(&mut m,b"console");m.control(b"K\n").unwrap();
  if m.launcher_mode()!=0{m.control(b"Ka").unwrap();}
  let saved=m.query_history.item(0).unwrap();let recent=m.recent_commands;
  let windows=m.frame.windows;
  app_search(&mut m);click(&mut m,260,h-240);type_bytes(&mut m,b"help");
  click(&mut m,190,h-80);click(&mut m,100,h-273);click(&mut m,270,h-273);
  assert!(m.query_clear());
  m.control(b"Q\0").unwrap();
  assert!(!m.query_clear()&&!m.query_open());assert_eq!(m.query_history.item(0),Some(saved));
  assert_eq!(m.recent_commands,recent);assert_eq!(m.frame.windows,windows);
  let replacement=Manager::new(&m.wire()).unwrap();
  assert!(replacement.query_history.item(0).is_none());assert!(!replacement.query_open());
  assert!(!replacement.query_can_undo());
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn query_history_keyboard_clear_has_distinct_cancel_and_commit_stops(){
 for (w,h) in [(640u16,480u16),(1280,800)]{
  let mut wire=manager().wire();
  wire[8..10].copy_from_slice(&w.to_le_bytes());wire[10..12].copy_from_slice(&h.to_le_bytes());
  wire[32..34].copy_from_slice(&290u16.to_le_bytes());wire[34..36].copy_from_slice(&170u16.to_le_bytes());
  let mut m=Manager::new(&wire).unwrap();
  app_search(&mut m);click(&mut m,260,h-240);type_bytes(&mut m,b"console");m.control(b"K\n").unwrap();
  if m.launcher_mode()!=0{m.control(b"Ka").unwrap();}
  let saved=m.query_history.item(0).unwrap();let recent=m.recent_commands;
  app_search(&mut m);click(&mut m,260,h-240);type_bytes(&mut m,b"help");
  let original=m.command_palette().unwrap().snapshot();
  click(&mut m,190,h-80);
  m.control(&[b'K',0x10]).unwrap();assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::QueryOpen));
  m.control(b"K\n").unwrap();assert!(m.query_open());
  m.control(&[b'K',0x10]).unwrap();assert!(matches!(m.launcher_choices()[m.launcher_focus.unwrap()].1,LauncherAction::QueryClear));
  m.control(b"K\n").unwrap();assert!(m.query_clear());
  m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
  assert!(m.query_open()&&!m.query_clear());assert_eq!(m.query_history.item(0),Some(saved));
  m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
  assert!(m.query_clear());
  m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
  assert!(m.query_open()&&!m.query_clear());assert!(m.query_history.item(0).is_none());
  assert_eq!(m.recent_commands,recent);assert_eq!(m.command_palette().unwrap().snapshot(),original);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn launcher_hover_is_visual_only_and_never_acquires_keyboard_or_pointer_authority(){
 for (w,h) in [(640u16,480u16),(1280,800)]{
  let mut m=manager();
  let mut frame=m.frame;frame.width=w;frame.height=h;
  for (i,window) in frame.windows.iter_mut().enumerate(){window.x=40+220*i as u16;window.y=75+100*i as u16;window.width=320;window.height=240;}
  frame.pointer_x=w-8;frame.pointer_y=100;
  m=Manager::new(&frame.wire()).unwrap();
  let motion=|m:&mut Manager,x:u16,y:u16,buttons:u8|{
   let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,buttons]).unwrap();
  };
  let color=|m:&Manager,y:u16,x:usize|{
   let mut row=vec![0;usize::from(w)];m.render_row(y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();row[x]
  };
  for large in [false,true]{
   if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);m.access_tools.apply(desktop_accessibility_extra::COOL_ACCENT,&mut m.launcher_focus);m.access=HIGH_CONTRAST;}
   m.control(b"Ka").unwrap();m.control(b"K\t").unwrap();
   let focus=m.launcher_focus;let windows=m.frame.windows;let front=m.front();assert_eq!(focus,Some(0));
   let y=h-130;let baseline=color(&m,y,34);
   motion(&mut m,100,y,0);
   assert_eq!(color(&m,y,34),if large{0x69d8ff}else{0xf79f3c});
   assert_eq!(m.launcher_focus,focus);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);
   m.quarantine_pointer();assert_eq!(color(&m,y,34),baseline);
   motion(&mut m,100,y,1);assert_eq!(color(&m,y,34),baseline);assert_eq!(m.launcher_focus,focus);
   motion(&mut m,100,y,0);assert_eq!(m.launcher_focus,focus);
   motion(&mut m,w-8,100,0);assert_eq!(color(&m,y,34),baseline);
   m.control(b"K\n").unwrap();assert_eq!(m.front(),1);assert!(!m.frame.launcher);
  }
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn pointer_cue_is_absent_on_disabled_recipe_and_confirmation_controls(){
 let mut m=manager();let (w,h)=m.dimensions();
 let point=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();};
 let pixel=|m:&Manager,x:usize,y:u16|{let mut r=vec![0;usize::from(w)];m.render_row(y,&mut r,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();r[x]};
 m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
 click(&mut m,245,h-102);click(&mut m,84,h-76);
 let selected=m.launcher_focus;
 assert!(m.studio.is_some_and(|s|!s.enabled(StudioAction::PreviewRecipe)));
 point(&mut m,w-8,100);let baseline=pixel(&m,34,h-130);
 point(&mut m,100,h-130);assert_eq!(pixel(&m,34,h-130),baseline);
 assert_eq!(m.launcher_focus,selected);assert!(m.theme==CrystalLight);
 m.control(b"Ka").unwrap();m.control(b"Ka").unwrap();m.control(b"Vj").unwrap();
 let choice=m.launcher_choices().iter().enumerate().find(|(slot,c)|m.launcher_focus!=Some(*slot)&&m.launcher_choice_enabled(c.1)).unwrap().1;
 let (x,b,wc,hc)=expand_choice_rect(choice.0);let y=i32::from(h)-b+hc/2;
 point(&mut m,w-8,100);let baseline=pixel(&m,(x+2)as usize,y as u16);
 point(&mut m,(x+wc/2)as u16,y as u16);assert_eq!(pixel(&m,(x+2)as usize,y as u16),baseline);
 assert!(m.session.is_some());
}

#[cfg(not(feature="slint-about"))]
#[test]
fn title_control_hover_respects_topmost_window_and_never_changes_focus_until_click(){
 let mut m=manager();let mut frame=m.frame;frame.width=1280;frame.height=800;
 frame.windows[0]=WindowFrame{x:45,y:75,width:320,height:240,minimized:false};
 frame.windows[1]=WindowFrame{x:320,y:70,width:320,height:240,minimized:false};frame.front=2;
 frame.pointer_x=1272;frame.pointer_y=100;m=Manager::new(&frame.wire()).unwrap();
 let motion=|m:&mut Manager,x:u16,y:u16,buttons:u8|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,buttons]).unwrap();};
 let pixel=|m:&Manager,x:i32,y:i32|{let mut row=vec![0;1280];m.render_row(y as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();row[x as usize]};
 let (left,top)=title_action(frame.windows[0],FILES_MINIMIZE_RIGHT);
 let before=pixel(&m,left+2,top+14);let windows=m.frame.windows;
 motion(&mut m,(left+12)as u16,(top+5)as u16,0);
 assert_eq!(m.window_at((left+12)as u16,(top+5)as u16),Some(1));assert!(m.title_tooltip().is_none());
 assert_eq!(pixel(&m,left+2,top+14),before);
 motion(&mut m,(left+6)as u16,(top+5)as u16,0);
 assert_eq!(m.window_at((left+6)as u16,(top+5)as u16),Some(0));
 assert_eq!(pixel(&m,left+2,top+14),0xf79f3c);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);
 let (tip_x,tip_y,label)=m.title_tooltip().unwrap();assert_eq!(label,b"MINIMIZE FILES");
 assert_eq!(tip_y,110);
 for row in tip_y+6..tip_y+20{
  let mut actual=vec![0;1280];m.render_row(row as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  let mut expected=vec![0;1280];SceneRow{y:row,pixels:&mut expected}.text(tip_x+10,tip_y+6,label,0x263550);
  let x=(tip_x+10)as usize;assert!(actual[x..x+220].iter().zip(&expected[x..x+220]).all(|(&a,&b)|(a==0x263550)==(b==0x263550)));
 }
 m.control(b"Ka").unwrap();assert_eq!(pixel(&m,left+2,top+14),before);assert!(m.title_tooltip().is_none());
 m.control(b"Ka").unwrap();
 click(&mut m,(left+6)as u16,(top+5)as u16);
 assert!(m.frame.windows[0].minimized);assert_eq!(m.front(),2);
 m.control(b"K1").unwrap();
 let (left,top)=title_action(m.frame.windows[0],tile_action_right(0));
 let windows=m.frame.windows;motion(&mut m,(left+9)as u16,(top+9)as u16,0);
 assert_eq!(pixel(&m,left+2,top+14),0xf79f3c);assert_eq!(m.frame.windows,windows);
 assert_eq!(m.title_tooltip().unwrap().2,b"TILE WINDOWS");
 click(&mut m,(left+9)as u16,(top+9)as u16);
 assert!(m.floating.is_some());assert_ne!(m.frame.windows,windows);
 let (left,top)=title_action(m.frame.windows[0],tile_action_right(0));
 motion(&mut m,(left+9)as u16,(top+9)as u16,0);
 assert_eq!(m.title_tooltip().unwrap().2,b"RESTORE LAYOUT");
}

#[cfg(not(feature="slint-about"))]
#[test]
fn dock_hover_keeps_active_marker_and_minimized_window_unchanged_until_click(){
 let mut m=manager();let (w,h)=m.dimensions();
 let motion=|m:&mut Manager,x:u16,y:u16,buttons:u8|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,buttons]).unwrap();};
 let pixel=|m:&Manager,x:usize,y:u16|{let mut row=vec![0;usize::from(w)];m.render_row(y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();row[x]};
 m.control(b"K2").unwrap();m.control(b"Km").unwrap();assert!(m.frame.windows[1].minimized);
 motion(&mut m,w-8,100,0);
 let before=pixel(&m,270,h-14);let active=pixel(&m,140,h-11);let windows=m.frame.windows;
 for (x,width) in [(20,90),(120,122),(252,150),(412,110),(528,50),(582,50)]{
  motion(&mut m,(x+width/2)as u16,h-25,0);
  assert_eq!(pixel(&m,(x+10)as usize,h-14),0xf79f3c);
  assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);assert_eq!(pixel(&m,140,h-11),active);
 }
 motion(&mut m,w-8,100,0);assert_eq!(pixel(&m,270,h-14),before);
 motion(&mut m,300,h-25,0);assert_eq!(pixel(&m,270,h-14),0xf79f3c);
 m.quarantine_pointer();assert_eq!(pixel(&m,270,h-14),before);motion(&mut m,300,h-25,0);
 assert!(m.frame.windows[1].minimized);click(&mut m,300,h-25);
 assert_eq!(m.front(),2);assert!(!m.frame.windows[1].minimized);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn dock_tooltips_are_stable_exact_action_descriptions_with_no_new_input_authority(){
 for (w,h) in [(640u16,480u16),(1280,800)]{
  let mut m=manager();let mut frame=m.frame;frame.width=w;frame.height=h;
  for (i,window) in frame.windows.iter_mut().enumerate(){window.x=40+220*i as u16;window.y=75+100*i as u16;window.width=320;window.height=240;}
  frame.pointer_x=w-8;frame.pointer_y=100;
  m=Manager::new(&frame.wire()).unwrap();
  let motion=|m:&mut Manager,x:u16,y:u16,buttons:u8|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,buttons]).unwrap();};
  let windows=m.frame.windows;
  for (x,wc,label) in [(20,90,b"OPEN APPS".as_slice()),(120,122,b"FILES IS ACTIVE"),(252,150,b"SWITCH TO TERMINAL"),
     (412,110,b"DESKTOP SETTINGS"),(528,50,b"MORE ACTIONS"),(582,50,b"WINDOW ORGANIZER")]{
   motion(&mut m,(x+wc/2)as u16,h-25,0);
   let (left,shown)=m.dock_tooltip().unwrap();assert_eq!(shown,label);
   assert!(left>=8&&left+240<=i32::from(w)-8);
   motion(&mut m,(x+1)as u16,h-25,0);assert_eq!(m.dock_tooltip(),Some((left,label)));
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  }
  m.control(b"K2").unwrap();m.control(b"Km").unwrap();motion(&mut m,320,h-25,0);
  let (left,label)=m.dock_tooltip().unwrap();assert_eq!(label,b"RESTORE TERMINAL");
  for large in [false,true]{
   if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);m.access=HIGH_CONTRAST;}
   let ink=if large{0xffffff}else{0x263550};let off=if large{70}else{67};
   for dy in 0..if large{21}else{14}{
    let y=h-off+dy;let mut actual=vec![0;usize::from(w)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    let mut expected=vec![0;usize::from(w)];
    super::dock_quick::fitted_label(&mut SceneRow{y:y as i32,pixels:&mut expected},left+10,(h-off)as i32,220,label,large,ink);
    let start=(left+10)as usize;assert!(actual[start..start+220].iter().zip(&expected[start..start+220]).all(|(&a,&b)|(a==ink)==(b==ink)));
   }
  }
  m.control(b"Ka").unwrap();assert!(m.dock_tooltip().is_none());m.control(b"Ka").unwrap();
  m.quarantine_pointer();assert!(m.dock_tooltip().is_none());motion(&mut m,320,h-25,0);assert!(m.dock_tooltip().is_some());
  click(&mut m,320,h-25);assert_eq!(m.front(),2);assert!(!m.frame.windows[1].minimized);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn status_tooltip_uses_existing_bar_hit_and_never_opens_tray_until_pressed(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut m=manager();let mut raw=m.frame;
  raw.width=width;raw.height=height;
  for (i,window) in raw.windows.iter_mut().enumerate(){window.x=40+220*i as u16;window.y=75+100*i as u16;window.width=320;window.height=240;}
  raw.pointer_x=width/2;raw.pointer_y=height/2;m=Manager::new(&raw.wire()).unwrap();
  let motion=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();};
  let wins=m.frame.windows;
  motion(&mut m,width-90,47);assert!(m.status_tooltip().is_none());
  motion(&mut m,width-90,22);
  assert_eq!(m.status_tooltip(),Some((i32::from(width)-248,49,b"DESKTOP STATUS".as_slice())));
  assert!(!m.status_tray.is_open());assert_eq!(m.frame.windows,wins);
  click(&mut m,width-90,22);assert!(m.status_tray.is_open());assert!(m.status_tooltip().is_none());assert_eq!(m.frame.windows,wins);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn unit_conversion_command_reuses_existing_session_reset_and_preserves_value_within_edit_route(){
 use desktop_decimal_calculator::HistoryPage as H;
 let mut m=manager();let h=m.frame.height;let windows=m.frame.windows;
 m.open_settings();m.settings=Some(SettingsPage::DecimalCalculator);
 for k in b"100"{m.control(&[b'U',*k]).unwrap();}
 let old=m.decimal_calculator;
 m.control(b"Ka").unwrap();
 let original=m.decimal_calculator;assert_ne!(old,original);
 app_search(&mut m);click(&mut m,260,h-240);click(&mut m,290,h-56);
 type_bytes(&mut m,b"unit conversions");
 assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::UnitConversions);
 m.control(b"K\n").unwrap();assert_eq!(m.command_preview().unwrap().target,CommandTarget::UnitConversions);
 assert!(m.settings.is_none());assert_eq!(m.decimal_calculator,original);
 click(&mut m,100,h-80);assert!(m.command_preview().is_none());assert_eq!(m.decimal_calculator,original);
 m.control(b"K\n").unwrap();click(&mut m,250,h-80);
 assert!(m.settings==Some(SettingsPage::DecimalHistory(H::UnitMenu)));assert_eq!(m.decimal_calculator,original);
 click(&mut m,100,h-58);assert!(m.settings==Some(SettingsPage::DecimalCalculator));
 for k in b"100"{m.control(&[b'U',*k]).unwrap();}
 let entered=m.decimal_calculator;click(&mut m,230,h-278);assert!(m.settings==Some(SettingsPage::DecimalHistory(H::UnitMenu)));
 click(&mut m,100,h-236);assert!(matches!(m.settings,Some(SettingsPage::DecimalHistory(H::UnitDetail(..)))));
 click(&mut m,100,h-90);click(&mut m,100,h-58);
 assert!(m.settings==Some(SettingsPage::DecimalCalculator));assert_eq!(m.decimal_calculator,entered);
 assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
}
