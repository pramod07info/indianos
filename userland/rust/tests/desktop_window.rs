#[path="../src/ui/shell/desktop_window.rs"]mod policy;
use policy::Manager;
fn initial()->[u8;64]{
 let mut b=[0u8;64];b[..4].copy_from_slice(b"IWM1");b[4..8].copy_from_slice(&1u32.to_le_bytes());
 b[8..10].copy_from_slice(&800u16.to_le_bytes());b[10..12].copy_from_slice(&600u16.to_le_bytes());b[12]=1;
 for (at,x,y) in [(16,45u16,75u16),(32,360,260)]{
  for (offset,value) in [(0,x),(2,y),(4,320),(6,240)]{b[at+offset..at+offset+2].copy_from_slice(&value.to_le_bytes());}
  b[at+8]=1;
 }
 b[48..50].copy_from_slice(&400u16.to_le_bytes());b[50..52].copy_from_slice(&300u16.to_le_bytes());b
}
fn pointer(x:u16,y:u16,left:bool)->[u8;6]{[b'M',x as u8,(x>>8) as u8,y as u8,(y>>8) as u8,2|left as u8]}
#[test]fn focus_minimize_restore_and_launcher_are_owned_policy(){
 let mut m=Manager::new(&initial()).unwrap();
 assert_eq!(m.control(b"K2"),Some(2));assert_eq!(m.control(b"Km"),Some(1));
 assert_eq!(m.wire()[40],2);assert_eq!(m.control(b"Kr"),Some(2));assert_eq!(m.wire()[40],1);
 assert_eq!(m.control(b"Ka"),Some(2));assert_eq!(m.wire()[13],1);
 assert_eq!(m.control(b"Ka"),Some(2));assert_eq!(m.wire()[13],0);
}
#[test]fn pointer_hit_test_and_title_drag_are_bounded(){
 let mut m=Manager::new(&initial()).unwrap();assert_eq!(m.control(&pointer(370,270,true)),Some(2));
 assert_eq!(m.control(&pointer(799,599,true)),Some(2));let b=m.wire();
 assert_eq!(u16::from_le_bytes([b[32],b[33]]),480);assert_eq!(u16::from_le_bytes([b[34],b[35]]),318);
 m.control(&pointer(799,599,false)).unwrap();let before=m.wire();
 m.control(&pointer(0,0,false)).unwrap();assert_eq!(&m.wire()[16..48],&before[16..48]);
}
#[test]fn malformed_and_foreign_controls_never_partially_change_state(){
 let mut m=Manager::new(&initial()).unwrap();let before=m.wire();
 for message in [&b"P0"[..],b"P3",b"Kq",b"EXIT",b"K",&pointer(800,0,true),&[b'M',0,0,0,0,4]]{
  assert_eq!(m.control(message),None);assert_eq!(m.wire(),before);
 }
 let mut bad=initial();bad[14]=1;assert!(Manager::new(&bad).is_none());
}
#[test]fn explicit_policy_transitions_cancel_drag_until_a_new_physical_press(){
 for control in [&[b'P',1][..],b"K1",b"K2",b"Km",b"Kr",b"Ka",b"Kh"]{
  let mut m=Manager::new(&initial()).unwrap();
  assert_eq!(m.control(&pointer(370,270,true)),Some(2));
  assert!(m.control(control).is_some());
  let policy=m.wire();
  assert!(m.control(&pointer(710,540,true)).is_some());
  assert_eq!(&m.wire()[16..48],&policy[16..48],"stale drag after {:?}",control);
  assert_eq!(m.front(),policy[12]);
 }
 let mut m=Manager::new(&initial()).unwrap();
 m.control(&pointer(370,270,true)).unwrap();m.control(&[b'P',1]).unwrap();
 m.control(&pointer(370,270,false)).unwrap();
 assert_eq!(m.control(&pointer(370,270,true)),Some(2));
 m.control(&pointer(400,300,true)).unwrap();
 let moved=m.wire();
 assert_eq!(u16::from_le_bytes([moved[32],moved[33]]),390);
 assert_eq!(u16::from_le_bytes([moved[34],moved[35]]),290);
}

#[test]
fn client_rows_clip_and_preserve_rear_pixels_through_transparency() {
    use policy::{compose_client_row, ClientSpan};
    let left = [Some(99), Some(1), Some(2), None];
    let right = [None, Some(0), Some(3), Some(99)];
    let spans = || [ClientSpan { x: -1, pixels: &left }, ClientSpan { x: 0, pixels: &right }];
    let mut row = [7; 3];
    compose_client_row(true, spans(), &mut row);
    assert_eq!(row, [1, 0, 3]);
    row.fill(7);
    compose_client_row(false, spans(), &mut row);
    assert_eq!(row, [1, 2, 3]);
}

#[test]
fn desktop_strip_translation_clips_and_ignores_minimized_client() {
    use policy::RowRead;
    let mut manager = Manager::new(&initial()).unwrap();
    assert_eq!(manager.client_origin(0), Some((54, 119)));
    assert_eq!(manager.client_read_span(0, (52, 119), 5, (302, 186)),
               Some(RowRead { x: 0, y: 0, count: 3, destination: 2 }));
    assert_eq!(manager.client_read_span(0, (354, 304), 7, (302, 186)),
               Some(RowRead { x: 300, y: 185, count: 2, destination: 0 }));
    assert_eq!(manager.client_read_span(0, (54, 305), 2, (302, 186)), None);
    assert_eq!(manager.control(b"Km"), Some(1));
    assert_eq!(manager.client_read_span(1, (369, 304), 3, (302, 186)), None);
}

#[test]
fn front_window_body_occludes_rear_client_under_transparent_pixels() {
    let mut frame = initial();
    // Shift Terminal into Files and make Terminal the front window.
    frame[12] = 2;
    frame[32..34].copy_from_slice(&100u16.to_le_bytes());
    frame[34..36].copy_from_slice(&100u16.to_le_bytes());
    let mut manager = Manager::new(&frame).unwrap();
    let pixels = [[Some(1); 4], [None, None, Some(2), None]];
    let mut strip = [7; 4];
    let mut overlapping = pixels;
    manager.compose_screen_strip((98, 160), [0, 0], &mut overlapping, &mut strip);
    assert_eq!(strip, [1, 1, 2, 7]);

    // Minimize Terminal. The rear client is visible across the same strip.
    assert_eq!(manager.control(b"Km"), Some(1));
    strip.fill(7);
    manager.compose_screen_strip((98, 160), [0, 0],
                                 &mut [pixels[0], [None; 4]], &mut strip);
    assert_eq!(strip, [1; 4]);
}

#[test]
fn wide_row_commits_only_after_all_chunks_succeed() {
    let manager = Manager::new(&initial()).unwrap();
    let mut row = [1; 5];
    let mut scratch = [0; 5];
    assert_eq!(manager.compose_row::<2>((795, 599), &mut row, &mut scratch, |(x, y), chunk| {
        assert_eq!(y, 599);
        chunk.fill(u32::from(x));
        (x != 799).then_some(())
    }), None);
    assert_eq!(row, [1; 5]);

    assert_eq!(manager.compose_row::<2>((795, 599), &mut row, &mut scratch, |(x, _), chunk| {
        chunk.fill(u32::from(x));
        Some(())
    }), Some(()));
    assert_eq!(row, [795, 795, 797, 797, 799]);
    assert_eq!(manager.compose_row::<2>((796, 599), &mut row, &mut scratch, |_, _| {
        panic!("off-screen row reached the compositor callback")
    }), None);
}

#[test]fn replacement_waits_for_physical_release_before_fresh_capture(){
 let mut m=Manager::new(&initial()).unwrap();m.quarantine_pointer();
 let before=m.wire();m.control(&pointer(60,85,true)).unwrap();
 m.control(&[b'P',1]).unwrap();m.control(&pointer(180,120,true)).unwrap();
 assert_eq!(&m.wire()[16..24],&before[16..24]);
 m.control(&pointer(60,85,false)).unwrap();m.control(&pointer(60,85,true)).unwrap();
 m.control(&pointer(180,120,true)).unwrap();assert_ne!(&m.wire()[16..24],&before[16..24]);
}
#[test]fn full_scene_opaque_front_and_minimize_restore_reveal_exact_rear_pixels(){
 let mut initial=initial();initial[32..34].copy_from_slice(&60u16.to_le_bytes());
 initial[34..36].copy_from_slice(&90u16.to_le_bytes());
 let mut m=Manager::new(&initial).unwrap();m.control(&[b'P',2]).unwrap();
 let mut row=[0u32;800];let masks=[0xff0000,0xff00,0xff];
 m.render_row(150,&mut row,masks,|slot,_,out|{if slot==0{out[80..100].fill(0x123456);}Some(())}).unwrap();
 assert_eq!(row[85],0x1f3249); // Transparent Terminal client retains its own dark body.
 m.control(b"Km").unwrap();
 m.render_row(150,&mut row,masks,|slot,_,out|{if slot==0{out[80..100].fill(0x123456);}Some(())}).unwrap();
 assert_eq!(row[85],0x123456);
 m.control(b"Kr").unwrap();
 m.render_row(150,&mut row,masks,|_,_,_|Some(())).unwrap();assert_eq!(row[85],0x1f3249);
}
#[test]fn full_scene_checks_geometry_native_format_and_clips_pointer(){
 let mut m=Manager::new(&initial()).unwrap();let mut row=[0u32;800];let masks=[0xff0000,0xff00,0xff];
 assert!(m.render_row(600,&mut row,masks,|_,_,_|Some(())).is_none());
 assert!(m.render_row(0,&mut row[..799],masks,|_,_,_|Some(())).is_none());
 for bad in [[0,0xff00,0xff],[0xff0000,0xff0000,0xff],[0xffff00,0xff00,0xff]]{
  assert!(m.render_row(0,&mut row,bad,|_,_,_|Some(())).is_none());
 }
 m.control(&pointer(0,0,false)).unwrap();
 m.render_row(0,&mut row,masks,|_,_,_|Some(())).unwrap();assert_eq!(row[0],0xffffff);
 assert_eq!(row[799],0xf7f9ff);
}
#[test]fn replayed_controls_do_not_advance_or_apply_before_frame_commit(){
 use policy::{FrameOrder,Delivery};
 let mut order=FrameOrder::new(8);
 assert_eq!(order.classify(8),Some(Delivery::Duplicate));
 for invalid in [0,7,10,u64::MAX]{assert_eq!(order.classify(invalid),None);}
 assert_eq!(order.classify(9),Some(Delivery::Next));
 // A failed frame leaves the same next control eligible, not committed.
 assert_eq!(order.classify(9),Some(Delivery::Next));assert!(!order.publish(8));
 assert!(order.publish(9));assert_eq!(order.classify(9),Some(Delivery::Duplicate));
 assert!(!order.publish(9));assert_eq!(order.classify(8),None);
 let full=FrameOrder::new(u64::MAX);assert_eq!(full.classify(1),None);
}

#[test]
fn crystal_light_distinguishes_focused_chrome_and_respects_channel_masks() {
 let mut manager=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let masks=[0xff0000,0xff00,0xff];
 manager.render_row(80,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[110],0xd7e0ff);
 assert_eq!(manager.control(b"K2"),Some(2));
 manager.render_row(80,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[110],0xe8edf8);
 manager.render_row(265,&mut row,[0xff,0xff00,0xff0000],|_,_,_|Some(())).unwrap();
 assert_eq!(row[435],0xffe0d7);
 manager.render_row(592,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[794],0xecf1fd);
}

#[test]
fn appearance_preview_is_launcher_only_reversible_and_not_in_the_wire_state() {
 let bytes=initial();let mut m=Manager::new(&bytes).unwrap();
 let mut row=[0;800];let masks=[0xff0000,0xff00,0xff];
 let header=|m:&Manager,row:&mut[u32]|{
  m.render_row(4,row,masks,|_,_,_|Some(())).unwrap();row[799]
 };
 assert_eq!(header(&m,&mut row),0xf7f9ff);
 assert_eq!(m.control(b"Kt"),None);
 m.control(b"Ka").unwrap();
 let launcher_wire=m.wire();
 m.control(b"Kt").unwrap();
 assert_eq!(m.wire(),launcher_wire);
 assert_eq!(header(&m,&mut row),0x141e34);
 m.control(b"Ka").unwrap();
 assert_eq!(header(&m,&mut row),0x141e34);
 let fallback=Manager::new(&m.wire()).unwrap();
 assert_eq!(header(&fallback,&mut row),0xf7f9ff);
 m.control(b"Ka").unwrap();
 m.control(b"Kt").unwrap();
 assert_eq!(header(&m,&mut row),0xf7f9ff);
}

#[test]
fn dock_tracks_keyboard_focus_minimize_and_restore_in_both_palettes() {
 let mut m=Manager::new(&initial()).unwrap();
 let masks=[0xff0000,0xff00,0xff];let mut row=[0;800];
 let dock=|m:&Manager,row:&mut[u32]|{
  m.render_row(568,row,masks,|_,_,_|Some(())).unwrap();
  [row[125],row[257],row[40]]
 };
 assert_eq!(dock(&m,&mut row),[0x534191,0xf7f9ff,0x534191]);
 m.control(b"K2").unwrap();
 assert_eq!(dock(&m,&mut row),[0xf7f9ff,0x534191,0x534191]);
 m.control(b"Km").unwrap();
 assert_eq!(dock(&m,&mut row),[0x534191,0xf7f9ff,0x534191]);
 // The last column of the first glyph row of R is blank; T fills it.
 m.render_row(571,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[293],0xf7f9ff);
 m.control(b"Kr").unwrap();
 m.render_row(571,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[293],0xffffff);
 assert_eq!(dock(&m,&mut row),[0xf7f9ff,0x534191,0x534191]);
 m.control(b"Ka").unwrap();m.control(b"Kt").unwrap();m.control(b"Ka").unwrap();
 assert_eq!(dock(&m,&mut row),[0x141e34,0x395099,0x395099]);
}

#[test]
fn dock_click_restores_terminal_and_requires_a_fresh_press_inside_a_tile() {
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"Km").unwrap();
 // Just outside Terminal, then move onto it without releasing.
 assert_eq!(m.control(&pointer(251,570,true)),Some(1));
 assert_eq!(m.control(&pointer(252,570,true)),Some(1));
 assert_eq!(m.control(&pointer(252,570,false)),Some(1));
 // A held button during restart is not a fresh click.
 m.quarantine_pointer();
 assert_eq!(m.control(&pointer(252,570,true)),Some(1));
 assert_eq!(m.control(&pointer(252,570,false)),Some(1));
 let before=m.wire();
 assert_eq!(m.control(&pointer(252,570,true)),Some(2));
 let after=m.wire();
 assert_eq!(&before[32..40],&after[32..40]);
 assert_ne!(before[40],after[40]);
 assert_eq!(m.control(&pointer(125,570,true)),Some(2));
 assert_eq!(m.control(&pointer(125,570,false)),Some(2));
 assert_eq!(m.control(&pointer(125,570,true)),Some(1));
}

#[test]
fn terminal_title_control_minimizes_without_drag_and_can_be_restored() {
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"K2").unwrap();
 let mut row=[0;800];
 m.render_row(276,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
 assert_eq!(row[655],0xffffff);
 assert_eq!(m.control(&pointer(655,276,true)),Some(1));
 assert_eq!(m.wire()[40],2);
 let bounds=m.wire()[32..40].to_vec();
 // Holding the control press into the dock does not restore or drag.
 assert_eq!(m.control(&pointer(280,575,true)),Some(1));
 assert_eq!(&m.wire()[32..40],bounds.as_slice());
 assert_eq!(m.control(&pointer(280,575,false)),Some(1));
 assert_eq!(m.control(&pointer(280,575,true)),Some(2));
 assert_eq!(m.wire()[40],1);
}

#[test]
fn apps_dock_click_toggles_once_without_switching_focus_or_starting_a_drag() {
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"K2").unwrap();
 let windows=m.wire();
 m.control(&pointer(110,570,true)).unwrap();
 m.control(&pointer(65,570,true)).unwrap();
 assert_eq!(m.wire()[13],0,"a held press entering the tile does not open Apps");
 m.control(&pointer(65,570,false)).unwrap();
 assert_eq!(m.control(&pointer(65,570,true)),Some(2));
 assert_eq!(m.wire()[13],1);
 m.control(&pointer(380,270,true)).unwrap();
 assert_eq!(m.wire()[13],1);
 assert_eq!(&m.wire()[16..48],&windows[16..48]);
 m.control(&pointer(65,570,false)).unwrap();
 assert_eq!(m.control(&pointer(65,570,true)),Some(2));
 assert_eq!(m.wire()[13],0);
 m.quarantine_pointer();
 m.control(&pointer(65,570,true)).unwrap();
 assert_eq!(m.wire()[13],0);
 m.control(&pointer(65,570,false)).unwrap();
 m.control(&pointer(65,570,true)).unwrap();
 assert_eq!(m.wire()[13],1);
 m.control(&pointer(65,570,false)).unwrap();
 m.control(b"Ka").unwrap();
 assert_eq!(m.wire()[13],0,"keyboard and mouse control the same launcher");
}

#[test]
fn appearance_choices_require_an_open_launcher_and_select_without_toggling() {
 let mut m=Manager::new(&initial()).unwrap();
 let masks=[0xff0000,0xff00,0xff];
 let mut row=[0u32;800];
 let shell=|m:&Manager,row:&mut[u32]|{
  m.render_row(4,row,masks,|_,_,_|Some(())).unwrap();
  row[790]
 };
 let light=shell(&m,&mut row);
 m.control(&pointer(250,510,true)).unwrap();
 m.control(&pointer(250,510,false)).unwrap();
 assert_eq!(shell(&m,&mut row),light);
 m.control(b"Ka").unwrap();
 m.control(&pointer(31,510,true)).unwrap();
 m.control(&pointer(250,510,true)).unwrap();
 assert_eq!(shell(&m,&mut row),light);
 m.control(&pointer(250,510,false)).unwrap();
 m.control(&pointer(105,510,true)).unwrap(); // Open Appearance, not a theme change.
 m.control(&pointer(105,510,false)).unwrap();
 assert_eq!(shell(&m,&mut row),light);
 assert_eq!(m.control(&pointer(250,510,true)),Some(1));
 let dark=shell(&m,&mut row);
 assert_ne!(dark,light);
 assert_eq!(m.wire()[13],1);
 m.control(&pointer(105,512,true)).unwrap();
 assert_eq!(shell(&m,&mut row),dark);
 m.control(&pointer(105,512,false)).unwrap();
 m.control(&pointer(250,510,true)).unwrap();
 assert_eq!(shell(&m,&mut row),dark,"reselecting Dark must not toggle");
 m.control(&pointer(250,510,false)).unwrap();
 m.control(&pointer(105,512,true)).unwrap();
 assert_eq!(shell(&m,&mut row),light);
}

#[test]
fn launcher_rows_focus_restore_and_dismiss_without_clicking_through() {
 let mut frame=initial();
 frame[18..20].copy_from_slice(&300u16.to_le_bytes());
 let mut m=Manager::new(&frame).unwrap();
 m.control(b"K2").unwrap();
 m.control(b"Ka").unwrap();
 let geometry=m.wire();
 // The Applications header covers the back Files window here.
 m.control(&pointer(100,395,true)).unwrap();
 assert_eq!(m.front(),2);
 assert_eq!(m.wire()[13],1);
 m.control(&pointer(105,433,true)).unwrap();
 assert_eq!(&m.wire()[16..48],&geometry[16..48]);
 assert_eq!(m.front(),2);
 m.control(&pointer(105,433,false)).unwrap();
 assert_eq!(m.control(&pointer(105,433,true)),Some(1));
 assert_eq!(m.wire()[13],0);
 m.control(&pointer(105,433,false)).unwrap();
 m.control(b"Km").unwrap();
 m.control(b"Ka").unwrap();
 assert_eq!(m.control(&pointer(105,470,true)),Some(2));
 assert_eq!(m.wire()[40],1);
 assert_eq!(m.wire()[13],0);
}

#[test]
fn launcher_keyboard_focus_wraps_and_uses_the_existing_actions(){
 let mut m=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let has_focus=|m:&Manager,row:&mut[u32],x:usize,y:u16|{
  m.render_row(y,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  let bright=row[x]==0xf79f3c;
  m.render_row(y+3,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  bright && row[x]==0x10131c
 };
 assert_eq!(m.control(b"K\t"),None);
 assert_eq!(m.control(b"K\n"),None);
 m.control(b"K2").unwrap();
 m.control(b"Km").unwrap();
 m.control(b"Ka").unwrap();
 assert_eq!(m.control(b"K\n"),Some(1));
 for (x,y) in [(40,423),(40,459),(40,496),(203,496),(272,531),(40,423)]{
  assert_eq!(m.control(b"K\t"),Some(1));
  assert!(has_focus(&m,&mut row,x,y));
 }
 m.control(b"K\t").unwrap();
 assert_eq!(m.control(b"K\n"),Some(2));
 assert!(!m.launcher_open());
 assert_eq!(m.wire()[40],1);
 m.control(b"Ka").unwrap();
 assert!(!has_focus(&m,&mut row,40,423));
 for _ in 0..3{m.control(b"K\t").unwrap();}
 m.control(b"K\n").unwrap(); // Appearance
 for _ in 0..9{m.control(b"K\t").unwrap();}
 m.control(b"K\n").unwrap(); // Dark
 assert!(m.launcher_open());
 assert!(has_focus(&m,&mut row,203,496));
 m.control(&pointer(90,505,true)).unwrap();
 assert!(!has_focus(&m,&mut row,203,496));
 m.control(&pointer(90,505,false)).unwrap();
 m.control(&pointer(90,362,true)).unwrap(); // Back
 assert!(has_focus(&m,&mut row,40,496));
 assert!(m.launcher_open());
}

#[test]
fn launcher_backdrop_dismisses_without_focus_or_drag(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"K2").unwrap();
 m.control(b"Ka").unwrap();
 m.control(b"K\t").unwrap();
 let windows=m.wire();
 assert_eq!(m.control(&pointer(100,90,true)),Some(2));
 assert!(!m.launcher_open());
 assert_eq!(m.control(&pointer(140,110,true)),Some(2));
 assert_eq!(m.control(&pointer(140,110,false)),Some(2));
 assert_eq!(&m.wire()[16..48],&windows[16..48]);
 m.control(b"Ka").unwrap();
 assert_eq!(m.control(b"K\n"),Some(2),"dismissal clears old keyboard focus");
 assert!(m.launcher_open());
 m.control(b"Ka").unwrap();
 assert_eq!(m.control(&pointer(140,110,true)),Some(1),"a new press can focus Files");
}

#[test]
fn launcher_arrows_move_in_both_directions_and_wrap(){
 let mut m=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let focused=|m:&Manager,row:&mut[u32],x:usize,y:u16|{
  m.render_row(y,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  let bright=row[x]==0xf79f3c;
  m.render_row(y+3,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  bright && row[x]==0x10131c
 };
 assert_eq!(m.control(&[b'K',0x10]),None);
 m.control(b"Ka").unwrap();
 m.control(&[b'K',0x10]).unwrap();
 assert!(focused(&m,&mut row,272,531)); // Tools, last Apps row
 m.control(&[b'K',0x10]).unwrap();
 assert!(focused(&m,&mut row,203,496)); // Notes
 m.control(&[b'K',0x10]).unwrap();
 assert!(focused(&m,&mut row,40,496));
 m.control(b"K\n").unwrap(); // Appearance
 for (key,x,y) in [(0x10,40,531),(0x10,203,496),(0x0e,40,531),(0x0e,40,349),(0x10,40,531),(0x10,203,496),(0x10,40,496)]{
  assert_eq!(m.control(&[b'K',key]),Some(1));
  assert!(focused(&m,&mut row,x,y));
 }
}

#[test]
fn minimal_pearl_is_selectable_until_restart(){
 let mut m=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let header=|m:&Manager,row:&mut[u32]|{
  m.render_row(4,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  row[794]
 };
 assert_eq!(header(&m,&mut row),0xf7f9ff);
 m.control(b"Ka").unwrap();
 m.control(&pointer(100,510,true)).unwrap();
 m.control(&pointer(100,510,false)).unwrap();
 m.control(&pointer(100,470,true)).unwrap();
 assert_eq!(header(&m,&mut row),0xfffdf7);
 m.control(b"Ka").unwrap();
 assert_eq!(header(&m,&mut row),0xfffdf7);
 let restarted=Manager::new(&m.wire()).unwrap();
 assert_eq!(header(&restarted,&mut row),0xf7f9ff);
 m.control(b"Ka").unwrap();
 m.control(b"Kt").unwrap();
 assert_eq!(header(&m,&mut row),0xf7f9ff);
}

#[test]
fn appearance_revert_restores_entry_theme_without_closing_the_view(){
 let mut m=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let header=|m:&Manager,row:&mut[u32]|{
  m.render_row(4,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  row[794]
 };
 let click=|m:&mut Manager,x,y|{
  m.control(&pointer(x,y,true)).unwrap();
  m.control(&pointer(x,y,false)).unwrap();
 };
 m.control(b"Ka").unwrap();
 m.control(b"Kt").unwrap(); // Start with a non-default entry theme.
 let dark=header(&m,&mut row);
 assert_ne!(dark,0xf7f9ff);
 click(&mut m,100,510); // Enter Appearance.
 click(&mut m,280,361); // Default, regardless of the entry palette.
 assert_eq!(header(&m,&mut row),0xf7f9ff);
 click(&mut m,180,361); // Revert still restores the original Dark.
 assert_eq!(header(&m,&mut row),dark);
 click(&mut m,100,510); // Light.
 assert_eq!(header(&m,&mut row),0xf7f9ff);
 click(&mut m,100,470); // Pearl.
 assert_eq!(header(&m,&mut row),0xfffdf7);
 click(&mut m,180,361); // Revert.
 assert_eq!(header(&m,&mut row),dark);
 assert!(m.launcher_open());
 click(&mut m,100,470); // Another preview in the same visit.
 m.control(b"K\t").unwrap(); // Back.
 m.control(b"K\t").unwrap(); // Revert.
 m.control(b"K\n").unwrap();
 assert_eq!(header(&m,&mut row),dark);
 click(&mut m,100,470);
 click(&mut m,100,361); // Back keeps the preview for this session.
 click(&mut m,100,510); // Reentry captures Pearl, not the old Dark snapshot.
 click(&mut m,100,510); // Light.
 click(&mut m,180,361);
 assert_eq!(header(&m,&mut row),0xfffdf7);
}

#[test]
fn aurora_preview_supports_the_extended_appearance_panel(){
 let mut m=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let header=|m:&Manager,row:&mut[u32]|{
  m.render_row(4,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  row[794]
 };
 m.control(b"Ka").unwrap();
 m.control(&pointer(100,510,true)).unwrap();
 m.control(&pointer(100,510,false)).unwrap();
 for _ in 0..6{m.control(b"K\t").unwrap();} // Back, Revert, Default, Prism, Focus, Aurora.
 m.control(b"K\n").unwrap();
 assert_eq!(header(&m,&mut row),0xedfcf3);
 m.control(&pointer(180,361,true)).unwrap(); // Revert in the extended hit map.
 m.control(&pointer(180,361,false)).unwrap();
 assert_eq!(header(&m,&mut row),0xf7f9ff);
 m.control(&pointer(100,438,true)).unwrap(); // Aurora by mouse.
 m.control(&pointer(100,438,false)).unwrap();
 assert!(m.launcher_open());
 assert_eq!(header(&m,&mut row),0xedfcf3);
 m.control(b"Ka").unwrap();
 assert_eq!(header(&m,&mut row),0xedfcf3);
 assert_eq!(header(&Manager::new(&m.wire()).unwrap(),&mut row),0xf7f9ff);
 m.control(b"Ka").unwrap();
 m.control(b"Kt").unwrap();
 assert_eq!(header(&m,&mut row),0xf7f9ff);
}

#[test]
fn apps_dock_marker_tracks_actual_launcher_state(){
 let mut m=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let marker=|m:&Manager,row:&mut[u32]|{
  m.render_row(589,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  row[25]
 };
 assert_eq!(marker(&m,&mut row),0x534191);
 m.control(b"Ka").unwrap();
 assert_eq!(marker(&m,&mut row),0xffffff);
 m.control(&pointer(65,570,true)).unwrap();
 m.control(&pointer(65,570,false)).unwrap();
 assert_eq!(marker(&m,&mut row),0x534191);
 m.control(&pointer(65,570,true)).unwrap();
 m.control(&pointer(65,570,false)).unwrap();
 assert_eq!(marker(&m,&mut row),0xffffff);
 m.control(b"Ka").unwrap();
 assert_eq!(marker(&m,&mut row),0x534191);
}

#[test]
fn dock_app_selection_dismisses_apps_and_appearance(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"Ka").unwrap();
 assert_eq!(m.control(&pointer(145,575,true)),Some(1)); // Same app still dismisses.
 assert!(!m.launcher_open());
 m.control(&pointer(145,575,false)).unwrap();
 m.control(b"Ka").unwrap();
 m.control(&pointer(100,510,true)).unwrap(); // Appearance.
 m.control(&pointer(100,510,false)).unwrap();
 assert_eq!(m.control(&pointer(280,575,true)),Some(2));
 assert!(!m.launcher_open());
 assert_eq!(m.wire()[40],1);
 m.control(&pointer(65,575,true)).unwrap(); // Held selection cannot reopen Apps.
 assert!(!m.launcher_open());
 m.control(&pointer(65,575,false)).unwrap();
 m.control(b"Ka").unwrap();
 let before=m.wire();
 m.control(&pointer(280,575,true)).unwrap();
 assert!(!m.launcher_open());
 assert_eq!(&m.wire()[16..48],&before[16..48]);
}

#[test]
fn appearance_cards_show_candidate_palette_even_when_another_is_active(){
 let mut m=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let samples=|m:&Manager,row:&mut[u32],y|{
  m.render_row(y,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
  [row[314],row[324],row[334]]
 };
 m.control(b"Ka").unwrap();
 m.control(&pointer(100,510,true)).unwrap();
 m.control(&pointer(100,510,false)).unwrap();
 assert_eq!(samples(&m,&mut row,437),[0xcfeddf,0xedfcf3,0x246650]);
 assert_eq!(samples(&m,&mut row,510),[0x0d152a,0x141e34,0x395099]);
 m.control(&pointer(250,510,true)).unwrap(); // Select Dark.
 m.control(&pointer(250,510,false)).unwrap();
 assert_eq!(samples(&m,&mut row,437),[0xcfeddf,0xedfcf3,0x246650]);
 assert_eq!(samples(&m,&mut row,510),[0x0d152a,0x141e34,0x395099]);
}

#[test]
fn six_palettes_fit_the_minimum_desktop_and_new_choices_keep_existing_controls(){
 let mut b=initial();
 b[8..10].copy_from_slice(&640u16.to_le_bytes());
 b[10..12].copy_from_slice(&480u16.to_le_bytes());
 b[32..34].copy_from_slice(&310u16.to_le_bytes());
 b[34..36].copy_from_slice(&180u16.to_le_bytes());
 let mut m=Manager::new(&b).unwrap();
 let mut row=[0u32;640];
 let masks=[0xff0000,0xff00,0xff];
 assert_eq!(m.dimensions(),(640,480));
 m.control(b"Ka").unwrap();
 m.control(&pointer(100,389,true)).unwrap(); // Enter Appearance via the Apps row.
 m.control(&pointer(100,389,false)).unwrap();
 m.render_row(280,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!([row[151],row[161],row[171]],[0x21183f,0x1e1830,0x66419d]);
 assert_eq!([row[314],row[324],row[334]],[0x263136,0x192226,0x206568]);
 m.control(&pointer(100,282,true)).unwrap(); // Prism.
 m.control(&pointer(100,282,false)).unwrap();
 m.render_row(4,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[634],0x1e1830);
 // Both left/right swatches still show the candidate tokens when Prism is active.
 m.render_row(280,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!([row[151],row[161],row[171]],[0x21183f,0x1e1830,0x66419d]);
 assert_eq!([row[314],row[324],row[334]],[0x263136,0x192226,0x206568]);
 for _ in 0..5{m.control(b"K\t").unwrap();}
 m.control(b"K\n").unwrap(); // Workgrid Focus by keyboard.
 m.render_row(4,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[634],0x192226);
 m.control(&pointer(280,240,true)).unwrap(); // Default.
 m.control(&pointer(280,240,false)).unwrap();
 m.render_row(4,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[634],0xf7f9ff);
 assert!(m.launcher_open());
 // Every card, not just the new row, remains reachable without paging.
 for (x,y,header) in [
  (100,318,0xedfcf3),(100,354,0xfffdf7),
  (100,391,0xf7f9ff),(250,391,0x141e34),
  (100,282,0x1e1830),(250,282,0x192226),
 ]{
  m.control(&pointer(x,y,true)).unwrap();
  m.control(&pointer(x,y,false)).unwrap();
  m.render_row(4,&mut row,masks,|_,_,_|Some(())).unwrap();
  assert_eq!(row[634],header,"wrong palette at minimum viewport hit {x},{y}");
  assert!(m.launcher_open());
 }
}

#[test]
fn outlined_pointer_preserves_center_and_clips_safely_at_the_edge(){
 let mut m=Manager::new(&initial()).unwrap();
 let mut row=[0u32;800];
 let masks=[0xff0000,0xff00,0xff];
 m.control(&pointer(560,100,false)).unwrap();
 m.render_row(100,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!([row[560],row[568]],[0xffffff,0xf79f3c]);
 m.render_row(103,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[568],0x10131c);
 m.control(&pointer(0,0,false)).unwrap();
 m.render_row(0,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!([row[0],row[8]],[0xffffff,0xf79f3c]);
}

fn window_geometry(bytes:&[u8;64],index:usize)->[u16;4]{
 let at=16+16*index;
 [0,2,4,6].map(|offset|u16::from_le_bytes([bytes[at+offset],bytes[at+offset+1]]))
}

#[test]
fn either_title_control_tiles_both_apps_and_restores_exact_geometry(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"Kh").unwrap(); // Exact restore must recover a non-default position.
 m.control(b"K2").unwrap();
 let before=m.wire();
 assert_eq!(m.control(&pointer(363,91,true)),Some(2)); // Files tile control.
 assert_eq!(window_geometry(&m.wire(),0),[74,60,320,240]);
 assert_eq!(window_geometry(&m.wire(),1),[406,60,320,240]);
 let tiled=m.wire();
 assert!(m.control(&pointer(700,300,true)).is_some()); // Held press cannot drag.
 assert_eq!(&m.wire()[16..48],&tiled[16..48]);
 m.control(&pointer(700,300,false)).unwrap();
 m.control(&pointer(100,76,true)).unwrap(); // Even a fresh title press cannot drag.
 m.control(&pointer(150,96,true)).unwrap();
 m.control(&pointer(150,96,false)).unwrap();
 assert_eq!(&m.wire()[16..48],&tiled[16..48]);
 assert_eq!(m.front(),1);
 m.control(b"Kh").unwrap(); // Preserve non-overlap under the existing move shortcut.
 assert_eq!(&m.wire()[16..48],&tiled[16..48]);
 assert_eq!(m.control(&pointer(681,76,true)),Some(2)); // Terminal restores.
 assert_eq!(&m.wire()[12..48],&before[12..48]);
}

#[test]
fn tiling_reveals_both_windows_and_restore_recovers_minimized_state(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"Km").unwrap();
 let before=m.wire();
 assert_eq!(before[40],2);
 m.control(&pointer(344,91,true)).unwrap();
 assert_eq!(m.wire()[40],1);
 m.control(&pointer(344,91,false)).unwrap();
 m.control(&pointer(373,76,true)).unwrap();
 assert_eq!(&m.wire()[12..48],&before[12..48]);
 m.control(&pointer(373,76,false)).unwrap();
 m.control(&pointer(344,91,true)).unwrap();
 m.control(b"Km").unwrap();
 assert_eq!(&m.wire()[12..48],&before[12..48]);
}

#[test]
fn replacement_keeps_tiled_frames_and_can_restore_safe_floating_bounds(){
 let mut first=Manager::new(&initial()).unwrap();
 first.control(&pointer(344,91,true)).unwrap();
 let tiled=first.wire();
 let mut recovered=Manager::new(&tiled).unwrap();
 assert_eq!(recovered.wire(),tiled);
 recovered.control(&pointer(373,76,true)).unwrap();
 assert_eq!(window_geometry(&recovered.wire(),0),[80,70,320,240]);
 assert_eq!(window_geometry(&recovered.wire(),1),[400,70,320,240]);
 assert!(Manager::new(&recovered.wire()).is_some());
}

#[test]
fn tile_control_is_not_drawn_at_a_viewport_too_narrow_for_both_clients(){
 let mut bytes=initial();
 bytes[8..10].copy_from_slice(&680u16.to_le_bytes());
 let mut m=Manager::new(&bytes).unwrap();
 let mut row=[0u32;680];
 m.render_row(87,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
 assert_eq!(row[342],0xd7e0ff);
 m.control(&pointer(344,91,true)).unwrap();
 m.control(&pointer(344,91,false)).unwrap();
 assert_eq!(&m.wire()[16..48],&bytes[16..48]);
}

#[test]
fn terminal_title_control_tiles_and_files_title_control_restores(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"K2").unwrap();
 let before=m.wire();
 m.control(&pointer(635,276,true)).unwrap();
 assert_eq!(window_geometry(&m.wire(),0),[74,60,320,240]);
 assert_eq!(window_geometry(&m.wire(),1),[406,60,320,240]);
 m.control(&pointer(635,276,false)).unwrap();
 m.control(&pointer(373,76,true)).unwrap();
 assert_eq!(&m.wire()[12..48],&before[12..48]);
}

#[test]
fn tile_keeps_both_immutable_client_extents_and_rejects_overlap(){
 let mut bytes=initial();
 bytes[36..38].copy_from_slice(&360u16.to_le_bytes());
 bytes[38..40].copy_from_slice(&288u16.to_le_bytes());
 let mut m=Manager::new(&bytes).unwrap();
 m.control(&pointer(344,91,true)).unwrap();
 assert_eq!(window_geometry(&m.wire(),0),[54,60,320,240]);
 assert_eq!(window_geometry(&m.wire(),1),[386,60,360,288]);

 bytes[36..38].copy_from_slice(&428u16.to_le_bytes());
 bytes[20..22].copy_from_slice(&380u16.to_le_bytes());
 let mut m=Manager::new(&bytes).unwrap();
 m.control(&pointer(404,91,true)).unwrap();
 assert_eq!(&m.wire()[16..48],&bytes[16..48]);
}

#[test]
fn search_typing_never_toggles_apps_and_enter_opens_unique_result(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
 assert_eq!(m.launcher_mode(),2);
 m.control(b"Qa").unwrap();m.control(b"Qs").unwrap();m.control(b"Qq").unwrap();
 m.control(b"K\n").unwrap(); // No matching application.
 assert_eq!((m.front(),m.launcher_mode()),(1,2));
 m.control(&[b'Q',0]).unwrap();
 m.control(b"Qe").unwrap();m.control(b"Qr").unwrap();
 m.control(b"K\n").unwrap(); // Both FILE MANAGER and TERMINAL contain ER.
 assert_eq!((m.front(),m.launcher_mode()),(1,2));
 m.control(&[b'Q',0]).unwrap();
 m.control(b"Qm").unwrap();m.control(b"Qi").unwrap();
 assert_eq!(m.control(b"K\n"),Some(2)); // MI uniquely matches TERMINAL.
 assert_eq!(m.launcher_mode(),0);
}

#[test]
fn search_mouse_and_keyboard_respect_filtered_rows_and_clear(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"K2").unwrap();m.control(b"Ka").unwrap();
 let click=|m:&mut Manager,x,y|{
  m.control(&pointer(x,y,true)).unwrap();
  m.control(&pointer(x,y,false)).unwrap();
 };
 click(&mut m,280,400); // Header shortcut and mouse route.
 assert_eq!(m.launcher_mode(),2);
 m.control(b"Qf").unwrap();m.control(b"Qi").unwrap();
 click(&mut m,100,510); // Hidden Terminal result does not close or switch.
 assert_eq!((m.front(),m.launcher_mode()),(2,2));
 m.control(&[b'K',0x10]).unwrap(); // Native wraps to Commands; next Up skips hidden Terminal and Notes.
 #[cfg(not(feature="slint-about"))]
 m.control(&[b'K',0x10]).unwrap();
 assert_eq!(m.control(b"K\n"),Some(1));
 assert_eq!(m.launcher_mode(),0);
 m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
 m.control(b"Qz").unwrap();
 click(&mut m,250,398); // Clear restores both choices.
 click(&mut m,100,510);
 assert_eq!((m.front(),m.launcher_mode()),(2,0));
 m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
 click(&mut m,100,398); // Back restores the ordinary launcher.
 assert_eq!(m.launcher_mode(),1);
 m.control(b"Ka").unwrap();
 assert_eq!(m.launcher_mode(),0);
}

#[test]
fn settings_routes_from_apps_to_appearance_and_restores_category_focus(){
 let mut manager=Manager::new(&initial()).unwrap();
 manager.control(b"K2").unwrap();
 manager.control(b"Ka").unwrap();
 manager.control(b"Kg").unwrap();
 assert_eq!((manager.front(),manager.launcher_mode()),(2,4));
 for _ in 0..4{manager.control(b"K\t").unwrap();}
 manager.control(b"K\n").unwrap(); // Appearance.
 manager.control(b"K\t").unwrap();
 manager.control(b"K\n").unwrap(); // Back to highlighted Appearance on Settings home.
 manager.control(b"K\n").unwrap(); // The same action is immediately available.
 let mut row=[0u32;800];
 manager.render_row(308,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
 assert_eq!(row[25],0xf7f9ff);
 manager.control(b"Ka").unwrap();
 assert_eq!((manager.front(),manager.launcher_mode()),(2,0));
}

#[test]
fn pointer_accessibility_toggles_change_pixels_and_reset_without_moving_origin(){
 let mut manager=Manager::new(&initial()).unwrap();
 let press=|m:&mut Manager,x,y|{
  m.control(&pointer(x,y,true)).unwrap();
  m.control(&pointer(x,y,false)).unwrap();
 };
 press(&mut manager,440,575); // Settings dock.
 press(&mut manager,80,360);  // Accessibility.
 press(&mut manager,80,360);  // Large pointer.
 press(&mut manager,80,398);  // Mono pointer.
 manager.control(b"Ka").unwrap();
 manager.control(&pointer(560,100,false)).unwrap();
 let mut row=[0u32;800];
 let masks=[0xff0000,0xff00,0xff];
 manager.render_row(100,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!([row[560],row[573]],[0xffffff,0xffffff]);
 press(&mut manager,440,575);
 press(&mut manager,80,360);
 press(&mut manager,240,542);
 manager.control(b"Ka").unwrap();
 manager.control(&pointer(560,100,false)).unwrap();
 manager.render_row(100,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!([row[560],row[568]],[0xffffff,0xf79f3c]);
}

#[path = "desktop_dock_quick_cases.rs"] mod dock_quick_cases;

#[path = "../src/ui/terminal/terminal_fs.rs"] mod terminal_fs;
#[path = "../src/ui/files/files_browser.rs"] mod files_browser;
#[path = "files_browser_test_cases.rs"] mod files_browser_test_cases;

#[test]
fn advanced_accessibility_pointer_is_painted_and_does_not_move_click_geometry(){
 let mut m=Manager::new(&initial()).unwrap();
 let click=|m:&mut Manager,x,y|{
  m.control(&pointer(x,y,true)).unwrap();
  m.control(&pointer(x,y,false)).unwrap();
 };
 let masks=[0xff0000,0xff00,0xff];
 click(&mut m,440,575); // Settings.
 click(&mut m,100,360); // Accessibility.
 click(&mut m,275,326); // Advanced, same modal.
 assert_eq!(m.launcher_mode(),4);
 click(&mut m,100,360); // Pointer aids.
 click(&mut m,100,359); // Locator.
 m.control(b"Ka").unwrap();
 let mut row=[0;800];
 m.control(&pointer(560,120,false)).unwrap();
 m.render_row(98,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[539],0xf79f3c);
 m.render_row(120,&mut row,masks,|_,_,_|Some(())).unwrap();
 assert_eq!(row[560],0xffffff);
 // Nothing about the larger overlay changes the current app hit target.
 click(&mut m,410,300);
 assert_eq!(m.front(),2);
}

#[test]
fn advanced_accessibility_arrow_clips_at_the_minimum_desktop_edge(){
 let mut frame=initial();
 frame[8..10].copy_from_slice(&640u16.to_le_bytes());
 frame[10..12].copy_from_slice(&480u16.to_le_bytes());
 frame[32..34].copy_from_slice(&300u16.to_le_bytes());
 frame[34..36].copy_from_slice(&160u16.to_le_bytes());
 let mut m=Manager::new(&frame).unwrap();
 let click=|m:&mut Manager,x,y|{
  m.control(&pointer(x,y,true)).unwrap();
  m.control(&pointer(x,y,false)).unwrap();
 };
 click(&mut m,440,455);
 click(&mut m,110,243);
 click(&mut m,275,206);
 click(&mut m,110,243);
 click(&mut m,110,302);
 m.control(b"Ka").unwrap();
 m.control(&pointer(639,479,false)).unwrap();
 let mut row=[0;640];
 m.render_row(479,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
 assert_eq!(row[639],0xffffff);
}

#[test]
fn session_panel_requires_distinct_confirmation_and_drops_replayed_input(){
 let mut m=Manager::new(&initial()).unwrap();
 let before=m.wire();
 m.control(b"Ka").unwrap();
 m.control(b"Vj").unwrap();
 assert_eq!(m.launcher_mode(),5);
 m.control(b"K\t").unwrap();
 m.control(b"K\t").unwrap();
 m.control(b"K\n").unwrap();
 assert_eq!(m.launcher_mode(),6);
 m.control(b"Vp").unwrap();
 assert_eq!(m.launcher_mode(),6);
 m.control(b"Vy").unwrap();
 assert_eq!(m.launcher_mode(),9);
 m.control(b"K\n").unwrap();
 assert_eq!(m.launcher_mode(),5);
 m.control(b"Ka").unwrap();
 assert_eq!(m.launcher_mode(),0);
 m.control(b"Vp").unwrap();
 assert_eq!(m.launcher_mode(),0);
 assert_eq!(&m.wire()[16..48],&before[16..48]);
}

#[test]
fn session_mouse_choice_and_arm_require_separate_p_and_cancel_on_dismiss(){
 let mut m=Manager::new(&initial()).unwrap();
 let click=|m:&mut Manager,x,y|{
  m.control(&pointer(x,y,true)).unwrap();m.control(&pointer(x,y,false)).unwrap();
 };
 m.control(b"Ka").unwrap();
 click(&mut m,100,542); // Session button in Apps.
 click(&mut m,80,480);  // Restart.
 assert_eq!(m.launcher_mode(),7);
 click(&mut m,80,480);  // Arm on the new page, never approve via click.
 assert_eq!(m.launcher_mode(),10);
 click(&mut m,80,480);  // Held/repeated pointer click does not submit.
 assert_eq!(m.launcher_mode(),10);
 click(&mut m,500,150); // Backdrop.
 assert_eq!(m.launcher_mode(),0);
 m.control(b"Vp").unwrap();
 assert_eq!(m.launcher_mode(),0);
}

#[test]
fn switcher_navigation_is_not_focus_until_confirm_and_cancel_preserves_positions(){
 let mut m=Manager::new(&initial()).unwrap();
 let before=m.wire();
 assert_eq!(m.control(b"WO"),Some(1));
 assert_eq!(m.launcher_mode(),4);
 assert_eq!(m.control(b"W\t"),Some(1));
 assert_eq!(m.control(b"W2"),Some(1));
 assert_eq!(&m.wire()[16..48],&before[16..48]);
 assert_eq!(m.control(b"Wa"),Some(1));
 assert_eq!(m.wire(),before);
 assert_eq!(m.control(b"WO"),Some(1));
 assert_eq!(m.control(b"W\n"),Some(2)); // other window is the initial selection
 assert_eq!(m.launcher_mode(),0);
}

#[test]
fn native_switcher_shows_live_card_bounds_and_exact_selected_activation_effect(){
 for (width,height) in [(640u16,480u16),(1280,800)] {
  for contrast in [false,true] {
   let mut frame=initial();
   for (at,value) in [(8,width),(10,height),(32,290),(34,170),(48,width-30),(50,100)] {
    frame[at..at+2].copy_from_slice(&value.to_le_bytes());
   }
   let mut m=Manager::new(&frame).unwrap();
   if contrast {
    for key in [b"Ka".as_slice(),b"Kg",b"K\t",b"K\n",b"K\t",b"K\t",b"K\t",b"K\n",b"Ka"] {
     m.control(key).unwrap();
    }
   }
   let left=usize::from((width-432)/2);
   let top=(height-176)/2;
   let ink=if contrast{0xffffff}else{0x263550};
   let verify=|m:&Manager,x:usize,y:u16,text:&[u8],fg:u32,count:usize| {
    let mut row=vec![0;usize::from(width)];
    for dy in 0..14u16 {
     m.render_row(y+dy,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..count {
      let ch=dx/12;let inside=dx%12;
      let on=ch<text.len()&&inside<10&&about_font::glyph(text[ch])[usize::from(dy/2)]&(1<<(4-inside/2))!=0;
      assert_eq!(row[x+dx]==fg,on,"wrong switcher pixels: {width}x{height}, {text:?}, {dx}/{dy}");
     }
    }
   };
   // Reuse the normal position change before opening; details must report the new live frame.
   m.control(b"Kh").unwrap();
   let before=m.wire();
   m.control(b"WO").unwrap();
   verify(&m,left+23,top+66,b"X 65 Y 75 W 320 H 240",ink,372);
   verify(&m,left+23,top+108,b"X 290 Y 170 W 320 H 240",0xffffff,372);
   verify(&m,left+18,top+144,b"TAB MOVE  ENTER SWITCH  A CANCEL",ink,396);
   m.control(b"W1").unwrap();
   verify(&m,left+23,top+66,b"X 65 Y 75 W 320 H 240",0xffffff,372);
   verify(&m,left+18,top+144,b"TAB MOVE  ENTER RETURN  A CANCEL",ink,396);
   assert_eq!(&m.wire()[16..48],&before[16..48]);
   assert_eq!(m.front(),1);
   m.control(b"Wa").unwrap();
   assert_eq!(m.wire(),before);
   m.control(b"Km").unwrap();
   m.control(b"WO").unwrap();
   verify(&m,left+280,top+92,b"MINIMIZED",0xffffff,108);
   verify(&m,left+23,top+108,b"X 290 Y 170 W 320 H 240",0xffffff,372);
   verify(&m,left+18,top+144,b"TAB MOVE  ENTER RESTORE  A CANCEL",ink,396);
   assert_eq!(m.front(),1);
   assert_eq!(m.wire()[40],2);
   m.control(b"W\n").unwrap();
   assert_eq!(m.front(),2);
   assert_eq!(m.wire()[40],1);
  }
 }
}

#[test]
fn switcher_confirm_restores_existing_minimized_terminal_and_has_no_stale_replay(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"K2").unwrap();
 m.control(b"Km").unwrap();
 assert_eq!(m.wire()[40],2);
 m.control(b"WO").unwrap();
 assert_eq!(m.control(b"W\n"),Some(2));
 assert_eq!(m.wire()[40],1);
 let restored=m.wire();
 assert_eq!(m.control(b"W\n"),Some(2));
 assert_eq!(m.wire(),restored);
}

#[test]
fn switcher_modal_mouse_dismissal_and_drag_out_never_click_through(){
 let mut m=Manager::new(&initial()).unwrap();
 let before=m.wire();
 m.control(b"WO").unwrap();
 // Terminal window at this outside point would normally receive focus.
 m.control(&pointer(605,452,true)).unwrap();
 assert_eq!(m.launcher_mode(),0);
 assert_eq!(m.front(),1);
 m.control(&pointer(605,452,false)).unwrap();
 assert_eq!(&m.wire()[16..48],&before[16..48]);
 m.control(b"WO").unwrap();
 m.control(&pointer(245,315,true)).unwrap(); // Terminal card
 m.control(&pointer(245,338,true)).unwrap(); // gap after the card
 m.control(&pointer(245,315,true)).unwrap();
 m.control(&pointer(245,315,false)).unwrap();
 assert_eq!(m.front(),1);
 assert_eq!(m.launcher_mode(),4);
 m.control(&pointer(245,315,true)).unwrap();
 m.control(&pointer(245,315,false)).unwrap();
 assert_eq!(m.front(),2);
 assert_eq!(m.launcher_mode(),0);
}

#[test]
fn native_switcher_explicit_pointer_cancel_preserves_both_windows_and_focus(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut frame=initial();
  for (at,value) in [(8,width),(10,height),(32,290),(34,170),(48,width-30),(50,100)]{
   frame[at..at+2].copy_from_slice(&value.to_le_bytes());
  }
  let mut m=Manager::new(&frame).unwrap();
  m.control(b"Km").unwrap();
  let before=m.wire();
  let target=((width-432)/2+370,(height-176)/2+20);
  m.control(b"WO").unwrap();
  m.control(&pointer(target.0,target.1,true)).unwrap();
  assert_eq!(m.launcher_mode(),4);
  m.control(&pointer(target.0,target.1,false)).unwrap();
  assert_eq!(m.launcher_mode(),0);
  assert_eq!(m.front(),1);
  assert_eq!(&m.wire()[16..48],&before[16..48]);
  assert_eq!(m.wire()[40],before[40]);
 }
}

#[test]
fn switcher_invalid_messages_are_atomic_and_input_loss_closes_only_this_modal(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"Ka").unwrap();
 assert_eq!(m.launcher_mode(),1);
 m.control(b"WO").unwrap();
 m.control(b"W\0").unwrap();
 assert_eq!(m.launcher_mode(),1);
 m.control(b"Ka").unwrap();
 m.control(b"WO").unwrap();
 let frame=m.wire();
 for malformed in [b"W".as_slice(),b"Wq",b"W3",b"W\n!"]{
  assert_eq!(m.control(malformed),None);
  assert_eq!(m.wire(),frame);
 }
 m.control(b"W\0").unwrap();
 assert_eq!(m.launcher_mode(),0);
 assert_eq!(m.front(),1);
}

#[path="../../../rust/kernel_core/src/font5x7.rs"]
mod about_font;

fn about_text(manager: &Manager, height: u16, offset: u16, left: usize, text: &[u8]) {
    const INK: u32 = 0x263550;
    let mut row = vec![0; usize::from(manager.dimensions().0)];
    for dy in 0..14u16 {
        manager.render_row(height - offset + dy, &mut row, [0xff0000, 0xff00, 0xff],
                           |_, _, _| Some(())).unwrap();
        for (column, glyph) in text.iter().enumerate() {
            let bits = about_font::glyph(*glyph)[usize::from(dy / 2)];
            for dx in 0..12 {
                let ink = dx < 10 && bits & (1 << (4 - dx / 2)) != 0;
                assert_eq!(row[left + column * 12 + dx] == INK, ink,
                           "wrong pixel for {:?} at {column}:{dx},{dy}", text);
            }
        }
    }
}

#[test]
fn about_keyboard_journey_restores_the_parent_choice_and_active_app() {
    let mut m = Manager::new(&initial()).unwrap();
    for control in [b"K2", b"Ka", b"Kg"] { m.control(control).unwrap(); }
    for _ in 0..6 { m.control(b"K\t").unwrap(); }
    m.control(b"K\n").unwrap();
    about_text(&m, 600, 281, 36, b"ABOUT INDIANOS");
    about_text(&m, 600, 176, 138, b"800 X 600");
    let before = m.wire();
    assert_eq!(m.control(b"Kq"), None);
    assert_eq!(m.wire(), before);
    m.control(b"K\t").unwrap();
    m.control(b"K\n").unwrap();
    about_text(&m, 600, 281, 36, b"RELEASE SCOPE");
    about_text(&m, 600, 226, 42, b"LAPTOPS NOT QUALIFIED");
    m.control(b"K\t").unwrap();
    m.control(b"K\n").unwrap();
    about_text(&m, 600, 281, 36, b"ABOUT INDIANOS");
    m.control(b"K\n").unwrap(); // Focus has returned to Release Scope.
    about_text(&m, 600, 281, 36, b"RELEASE SCOPE");
    for control in [b"K\t", b"K\n", b"K\t", b"K\t", b"K\n"] { m.control(control).unwrap(); }
    about_text(&m, 600, 281, 36, b"SETTINGS");
    m.control(b"K\n").unwrap(); // Focus has returned to About.
    about_text(&m, 600, 281, 36, b"ABOUT INDIANOS");
    m.control(b"Ka").unwrap();
    assert_eq!((m.front(), m.launcher_mode()), (2, 0));
}

#[test]
fn about_pointer_route_reports_live_compact_dimensions_and_read_only_scope() {
    let mut frame = initial();
    frame[8..10].copy_from_slice(&640u16.to_le_bytes());
    frame[10..12].copy_from_slice(&480u16.to_le_bytes());
    frame[32..34].copy_from_slice(&300u16.to_le_bytes());
    frame[34..36].copy_from_slice(&160u16.to_le_bytes());
    let mut m = Manager::new(&frame).unwrap();
    let click = |m: &mut Manager, x, y| {
        m.control(&pointer(x, y, true)).unwrap();
        m.control(&pointer(x, y, false)).unwrap();
    };
    click(&mut m, 440, 455);
    click(&mut m, 80, 422);
    about_text(&m, 480, 249, 42, b"INDIANOS HOME CANVAS");
    about_text(&m, 480, 176, 138, b"640 X 480");
    click(&mut m, 80, 350);
    about_text(&m, 480, 203, 42, b"FILES IS READ ONLY");
    about_text(&m, 480, 157, 42, b"NOT IN THIS ALPHA");
    click(&mut m, 80, 422);
    about_text(&m, 480, 281, 36, b"ABOUT INDIANOS");
    click(&mut m, 80, 422);
    about_text(&m, 480, 281, 36, b"SETTINGS");
}

#[test]
fn about_help_links_use_existing_settings_and_restore_the_help_button() {
    for (click_y, dest) in [(433, &b"SHORTCUTS"[..]),
                            (469, &b"ACCESSIBILITY"[..]),
                            (505, &b"DISPLAY AND WINDOWS"[..])] {
        let mut m = Manager::new(&initial()).unwrap();
        m.control(b"K2").unwrap();
        let click = |m: &mut Manager, x, y| {
            m.control(&pointer(x, y, true)).unwrap();
            m.control(&pointer(x, y, false)).unwrap();
        };
        click(&mut m, 440, 575);
        click(&mut m, 90, 542);
        click(&mut m, 90, 505);
        about_text(&m, 600, 281, 36, b"DESKTOP HELP");
        click(&mut m, 90, 542);
        about_text(&m, 600, 281, 36, b"ABOUT INDIANOS");
        m.control(b"K\n").unwrap();
        about_text(&m, 600, 281, 36, b"DESKTOP HELP");
        click(&mut m, 90, click_y);
        about_text(&m, 600, 281, 36, dest);
        assert_eq!((m.front(), m.launcher_mode()), (2, 4));
    }
}

#[test]
fn about_footers_draw_clean_back_labels_at_both_alpha_viewports() {
    for (width, height) in [(640u16, 480u16), (1280, 800)] {
        let mut frame = initial();
        frame[8..10].copy_from_slice(&width.to_le_bytes());
        frame[10..12].copy_from_slice(&height.to_le_bytes());
        frame[32..34].copy_from_slice(&300u16.to_le_bytes());
        frame[34..36].copy_from_slice(&160u16.to_le_bytes());
        let mut m = Manager::new(&frame).unwrap();
        for control in [b"Ka", b"Kg"] { m.control(control).unwrap(); }
        for _ in 0..6 { m.control(b"K\t").unwrap(); }
        m.control(b"K\n").unwrap();
        about_text(&m, height, 63, 42, b"BACK TO SETTINGS        ");
        m.control(b"K\t").unwrap(); // Release Scope.
        m.control(b"K\n").unwrap();
        about_text(&m, height, 63, 42, b"BACK TO ABOUT           ");
        m.control(b"K\t").unwrap(); // Return to About.
        m.control(b"K\n").unwrap();
        m.control(b"K\t").unwrap(); // Desktop Help.
        m.control(b"K\n").unwrap();
        about_text(&m, height, 63, 42, b"BACK TO ABOUT           ");
    }
}

#[test]
fn notes_launch_is_a_one_control_intent_from_apps_or_search() {
    let mut m=Manager::new(&initial()).unwrap();
    m.control(b"Ka").unwrap();
    assert_eq!(m.acknowledgement_mode(), 1);
    m.control(&[b'K',0x10]).unwrap(); // Tools
    m.control(&[b'K',0x10]).unwrap(); // Notes
    assert_eq!(m.acknowledgement_mode(), 1, "focus alone cannot launch Notes");
    assert_eq!(m.control(b"K\n"), Some(2));
    assert_eq!(m.launcher_mode(), 0);
    assert_eq!(m.acknowledgement_mode(), 15);
    let replacement=Manager::new(&m.wire()).unwrap();
    assert_eq!(replacement.acknowledgement_mode(), 0, "startup cannot replay the launch");
    m.control(b"P\x02").unwrap();
    assert_eq!(m.acknowledgement_mode(), 0);

    m.control(b"Ka").unwrap();
    m.control(b"Ks").unwrap();
    for &letter in b"not" {
        m.control(&[b'Q',letter]).unwrap();
        assert_eq!(m.acknowledgement_mode(), 2, "search typing does not open Notes");
    }
    assert_eq!(m.control(b"K\n"), Some(2));
    assert_eq!(m.acknowledgement_mode(), 15);
}

#[test]
fn notes_click_restores_terminal_once_even_when_the_button_is_held() {
    let mut m=Manager::new(&initial()).unwrap();
    m.control(b"K2").unwrap();
    m.control(b"Km").unwrap();
    m.control(b"Ka").unwrap();
    m.control(&pointer(235,510,false)).unwrap();
    assert_eq!(m.acknowledgement_mode(),1);
    m.control(&pointer(235,510,true)).unwrap();
    assert_eq!(m.acknowledgement_mode(),15);
    assert_eq!(m.wire()[40],1, "Terminal is no longer minimized");
    m.control(&pointer(235,510,true)).unwrap();
    assert_eq!(m.acknowledgement_mode(),0, "holding the button does not relaunch");
    m.control(&pointer(235,510,false)).unwrap();
    assert_eq!(m.acknowledgement_mode(),0);
}

#[test]
fn files_notes_pointer_intent_is_bound_to_a_fresh_foreground_press() {
    let mut manager = Manager::new(&initial()).unwrap();
    let (x, y) = manager.client_origin(0).unwrap();
    let point = (x + 120, y + 100);
    let pressed = pointer(point.0, point.1, true);
    let released = pointer(point.0, point.1, false);
    assert_eq!(manager.control(&pressed), Some(1));
    assert_eq!(manager.acknowledgement_mode(), 16);
    assert_eq!(manager.launcher_mode(), 0);
    manager.control(&pressed).unwrap();
    assert_eq!(manager.acknowledgement_mode(), 0);
    manager.control(&released).unwrap();
    manager.control(b"K2").unwrap();
    manager.control(&pressed).unwrap();
    assert_eq!(manager.acknowledgement_mode(), 0); // This press only focuses Files.
    manager.control(&released).unwrap();
    manager.quarantine_pointer();
    manager.control(&pressed).unwrap();
    assert_eq!(manager.acknowledgement_mode(), 0);
    manager.control(&released).unwrap();
    manager.control(&pressed).unwrap();
    assert_eq!(manager.acknowledgement_mode(), 16);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn files_browse_badge_is_a_fresh_foreground_press_and_never_a_notes_open(){
    let mut m=Manager::new(&initial()).unwrap();
    let (x,y)=m.client_origin(0).unwrap();
    let press=pointer(x+24,y+115,true);
    let release=pointer(x+24,y+115,false);
    assert_eq!(m.control(&press),Some(1));
    assert_eq!(m.acknowledgement_mode(),18);
    m.control(&press).unwrap();assert_eq!(m.acknowledgement_mode(),0);
    m.control(&release).unwrap();
    m.control(b"K2").unwrap();
    m.control(&press).unwrap();assert_eq!(m.front(),1);assert_eq!(m.acknowledgement_mode(),0);
    m.control(&release).unwrap();
    m.quarantine_pointer();m.control(&press).unwrap();assert_eq!(m.acknowledgement_mode(),0);
    m.control(&release).unwrap();m.control(&press).unwrap();assert_eq!(m.acknowledgement_mode(),18);
    m.control(&release).unwrap();m.control(b"Ka").unwrap();
    m.control(&press).unwrap();assert_ne!(m.acknowledgement_mode(),18);
}
#[cfg(not(feature="slint-about"))]
#[test]
fn appearance_recipe_shelf_reentry_recovery_and_previews_through_pointer(){
 for (width,height) in [(640u16,480u16),(1280,800)]{
  let mut b=initial();b[8..10].copy_from_slice(&width.to_le_bytes());b[10..12].copy_from_slice(&height.to_le_bytes());
  // Fit the existing clients to the smallest frame.
  b[32..34].copy_from_slice(&280u16.to_le_bytes());b[34..36].copy_from_slice(&160u16.to_le_bytes());
  let mut m=Manager::new(&b).unwrap();let mut row=vec![0u32;width as usize];
  let header=|m:&Manager,row:&mut[u32]|{
   m.render_row(4,row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();row[width as usize-6]
  };
  let click=|m:&mut Manager,x,bottom|{let y=height-bottom;m.control(&pointer(x,y,true)).unwrap();m.control(&pointer(x,y,false)).unwrap();};
  let open=|m:&mut Manager|{m.control(b"Ka").unwrap();click(m,100,89);click(m,86,57);click(m,245,102);click(m,86,76);};
  open(&mut m);
  click(&mut m,245,184);click(&mut m,245,157); // Save B Dark draft.
  click(&mut m,86,130);
  assert_eq!(header(&m,&mut row),0x141e34);
  click(&mut m,86,76); // Clear B while previewing.
  assert_eq!(header(&m,&mut row),0xf7f9ff);
  click(&mut m,245,210); // Recovery.
  click(&mut m,86,157); // Undo clear.
  assert_eq!(header(&m,&mut row),0xf7f9ff);
  click(&mut m,86,130); // Back.
  click(&mut m,86,130); // Preview B.
  assert_eq!(header(&m,&mut row),0x141e34);
  m.control(b"Ka").unwrap();assert_eq!(header(&m,&mut row),0xf7f9ff);
  open(&mut m);click(&mut m,245,184);click(&mut m,86,130);
  assert_eq!(header(&m,&mut row),0x141e34);
  click(&mut m,245,210);click(&mut m,245,157); // Redo clear.
  click(&mut m,86,130);click(&mut m,86,130);
  assert_eq!(header(&m,&mut row),0xf7f9ff);
 }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn files_pointer_rows_emit_exact_one_shot_selection_without_opening_or_typing(){
    let mut m=Manager::new(&initial()).unwrap();
    let (x,y)=m.client_origin(0).unwrap();
    for (row,offset) in [32u16,48,64].into_iter().enumerate(){
        let pressed=pointer(x+24,y+offset,true);
        let released=pointer(x+24,y+offset,false);
        assert_eq!(m.control(&pressed),Some(1));
        assert_eq!(m.acknowledgement_mode(),19+row as u8);
        assert_eq!(m.launcher_mode(),0);
        m.control(&pressed).unwrap();assert_eq!(m.acknowledgement_mode(),0);
        m.control(&released).unwrap();assert_eq!(m.acknowledgement_mode(),0);
    }
    m.control(b"K2").unwrap();
    let p=pointer(x+24,y+48,true);
    m.control(&p).unwrap();assert_eq!(m.front(),1);assert_eq!(m.acknowledgement_mode(),0);
    m.control(&pointer(x+24,y+48,false)).unwrap();
    m.quarantine_pointer();m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),0);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn files_reader_pointer_action_is_distinct_from_notes_and_fresh_only(){
    let mut m=Manager::new(&initial()).unwrap();
    let (x,y)=m.client_origin(0).unwrap();
    let read=pointer(x+240,y+100,true);
    let release=pointer(x+240,y+100,false);
    m.control(&read).unwrap();assert_eq!(m.acknowledgement_mode(),22);
    m.control(&read).unwrap();assert_eq!(m.acknowledgement_mode(),0);
    m.control(&release).unwrap();
    m.control(&pointer(x+120,y+100,true)).unwrap();assert_eq!(m.acknowledgement_mode(),16);
    m.control(&pointer(x+120,y+100,false)).unwrap();
    m.control(b"K2").unwrap();
    m.control(&read).unwrap();assert_eq!(m.acknowledgement_mode(),0);assert_eq!(m.front(),1);
    m.control(&release).unwrap();m.quarantine_pointer();
    m.control(&read).unwrap();assert_eq!(m.acknowledgement_mode(),0);
}


#[cfg(not(feature="slint-about"))]
#[test]
fn reader_left_controls_have_distinct_pointer_intents_without_opening_notes_in_policy(){
    let mut m=Manager::new(&initial()).unwrap();
    let (x,y)=m.client_origin(0).unwrap();
    for (dx,code) in [(24,23),(120,16),(240,22)]{
        let p=pointer(x+dx,y+100,true);
        m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),code);
        m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),0);
        m.control(&pointer(x+dx,y+100,false)).unwrap();
        assert_eq!(m.launcher_mode(),0);assert_eq!(m.front(),1);
    }
}

#[cfg(not(feature="slint-about"))]
#[test]
fn files_find_header_pointer_intent_is_disjoint_and_never_opens_content(){
    let mut m=Manager::new(&initial()).unwrap();let (x,y)=m.client_origin(0).unwrap();
    let p=pointer(x+240,y+7,true);
    m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),24);
    m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),0);
    m.control(&pointer(x+240,y+7,false)).unwrap();
    m.control(&pointer(x+24,y+7,true)).unwrap();
    assert_eq!(m.acknowledgement_mode(),0);assert_eq!(m.front(),1);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn notes_menu_pointer_candidates_are_fresh_foreground_terminal_only(){
    let mut m=Manager::new(&initial()).unwrap();let (x,y)=m.client_origin(1).unwrap();
    let p=pointer(x+24+10,y+181+7,true);
    m.control(&p).unwrap();assert_eq!(m.front(),2);assert_eq!(m.acknowledgement_mode(),0);
    m.control(&pointer(x+34,y+188,false)).unwrap();
    m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),108); // first footer cell: New
    m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),0);
    m.control(&pointer(x+34,y+188,false)).unwrap();
    m.quarantine_pointer();m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),0);
    m.control(&pointer(x+34,y+188,false)).unwrap();
    m.control(&p).unwrap();assert_eq!(m.acknowledgement_mode(),108);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn notes_precise_cell_pointer_is_one_shot_and_foreground_only(){
    let mut m=Manager::new(&initial()).unwrap();
    let (x,y)=m.client_origin(1).unwrap();
    let p=(x+24+12*6+5,y+143+7);
    m.control(&pointer(p.0,p.1,true)).unwrap();
    assert_eq!(m.front(),2);assert_eq!(m.acknowledgement_mode(),0);
    m.control(&pointer(p.0,p.1,false)).unwrap();
    m.control(&pointer(p.0,p.1,true)).unwrap();
    assert_eq!(m.acknowledgement_mode(),70);
    m.control(&pointer(p.0,p.1,true)).unwrap();
    assert_eq!(m.acknowledgement_mode(),0);
    m.control(&pointer(p.0,p.1,false)).unwrap();
    m.quarantine_pointer();m.control(&pointer(p.0,p.1,true)).unwrap();
    assert_eq!(m.acknowledgement_mode(),0);
    m.control(&pointer(p.0,p.1,false)).unwrap();
    let row2=(x+24+12*20+5,y+162+7);
    m.control(&pointer(row2.0,row2.1,true)).unwrap();
    assert_eq!(m.acknowledgement_mode(),106);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_files_title_minimize_preserves_both_clients_and_restores_via_dock_or_keyboard(){
 let mut m=Manager::new(&initial()).unwrap();
 let before=m.wire();
 let mut row=[0u32;800];
 m.render_row(91,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
 assert_eq!(row[316],0xffffff);
 assert_eq!(m.control(&pointer(319,91,true)),Some(2));
 assert_eq!(m.wire()[24],2);assert_eq!(m.wire()[40],1);
 assert_eq!(&m.wire()[16..24],&before[16..24]);
 assert_eq!(&m.wire()[32..40],&before[32..40]);
 // Held title-control press cannot drag the visible peer or click its dock.
 assert_eq!(m.control(&pointer(145,575,true)),Some(2));
 assert_eq!(m.control(&pointer(145,575,false)),Some(2));
 assert_eq!(m.wire()[24],2);
 assert_eq!(m.control(&pointer(145,575,true)),Some(1));
 assert_eq!(m.wire()[24],1);
 m.control(&pointer(145,575,false)).unwrap();
 m.control(&pointer(319,91,true)).unwrap();m.control(&pointer(319,91,false)).unwrap();
 assert_eq!(m.control(b"K1"),Some(1));
 assert_eq!(&m.wire()[16..48],&before[16..48]);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_files_minimize_in_tiled_layout_restores_floating_geometry_and_keeps_terminal_visible(){
 let mut m=Manager::new(&initial()).unwrap();
 let before=m.wire();
 // Existing Files tile action at the unchanged rightmost hit cell.
 m.control(&pointer(344,91,true)).unwrap();m.control(&pointer(344,91,false)).unwrap();
 assert_eq!(window_geometry(&m.wire(),0),[74,60,320,240]);
 let tiled=window_geometry(&m.wire(),0);
 let press=(tiled[0]+tiled[2]-45,tiled[1]+16);
 assert_eq!(m.control(&pointer(press.0,press.1,true)),Some(2));
 m.control(&pointer(press.0,press.1,false)).unwrap();
 assert_eq!(m.wire()[24],2);assert_eq!(m.wire()[40],1);
 assert_eq!(window_geometry(&m.wire(),0),window_geometry(&before,0));
 assert_eq!(window_geometry(&m.wire(),1),window_geometry(&before,1));
 m.control(b"K1").unwrap();assert_eq!(&m.wire()[16..48],&before[16..48]);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn tiny_experimental_files_frame_reserves_its_title_and_has_no_hidden_minimize_hit(){
 let mut wire=initial();
 wire[20..22].copy_from_slice(&140u16.to_le_bytes());
 let mut m=Manager::new(&wire).unwrap();
 let before=m.wire();
 // A 140px frame cannot fit both title text and the separate reserved
 // minimize lane. The invisible control must not intercept title input.
 let x=45+140-45;
 assert_eq!(m.control(&pointer(x,91,true)),Some(1));
 assert_eq!(m.control(&pointer(x,91,false)),Some(1));
 assert_eq!(m.wire()[24],1);
 assert_eq!(&m.wire()[16..48],&before[16..48]);
}
