use super::{initial,pointer,Manager};

fn hit(m:&mut Manager,x:u16,y:u16){
 m.control(&pointer(x,y,true)).unwrap();
 m.control(&pointer(x,y,false)).unwrap();
}
fn more(m:&mut Manager){hit(m,550,573);}
fn row(m:&mut Manager,i:u16){hit(m,505,420+27*i);}
fn windows(m:&Manager)->[(u16,u16,u16,u16);2]{
 let bytes=m.wire();
 [16,32].map(|at|{
  let get=|i:usize|u16::from_le_bytes([bytes[at+i],bytes[at+i+1]]);
  (get(0),get(2),get(4),get(6))
 })
}
#[test]
fn dock_quick_apps_and_settings_enter_their_real_modes(){
 let mut m=Manager::new(&initial()).unwrap();
 more(&mut m);assert_eq!(m.launcher_mode(),4);
 m.control(b"K\t").unwrap();
 m.control(b"K\n").unwrap();assert_eq!(m.launcher_mode(),2);
 more(&mut m);row(&mut m,2);assert_eq!(m.launcher_mode(),3);
 more(&mut m);hit(&mut m,720,392);row(&mut m,1);
 assert_eq!(m.launcher_mode(),4);
 let mut pixels=[0u32;800];
 m.render_row(321,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
 assert!(pixels[30..300].iter().any(|&p|p==0x243754||p==0x263550));
 m.control(b"Ka").unwrap();assert_eq!(m.launcher_mode(),0);
}
#[test]
fn dock_quick_window_actions_preserve_client_size_and_tiling_snapshot(){
 let mut m=Manager::new(&initial()).unwrap();
 let original=windows(&m);
 more(&mut m);hit(&mut m,565,393);row(&mut m,2);
 let placed=windows(&m);
 assert_eq!(placed[0],(0,48,original[0].2,original[0].3));
 assert_eq!(placed[1],original[1]);
 more(&mut m);hit(&mut m,565,393);row(&mut m,4);
 assert_ne!(windows(&m),placed);
 more(&mut m);hit(&mut m,565,393);row(&mut m,1); // Disabled while tiled.
 assert_eq!(m.launcher_mode(),4);
 row(&mut m,4);assert_eq!(windows(&m),placed);
}
#[test]
fn dock_quick_minimizes_and_restores_terminal_without_click_through(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"K2").unwrap();
 more(&mut m);hit(&mut m,640,393);row(&mut m,1);
 assert_eq!(m.front(),1);
 assert_eq!(m.wire()[40],2);
 more(&mut m);hit(&mut m,640,393);row(&mut m,0);
 assert_eq!(m.front(),2);
 assert_eq!(m.wire()[40],1);
 let before=windows(&m);
 more(&mut m);
 m.control(&pointer(75,90,true)).unwrap();
 m.control(&pointer(150,155,true)).unwrap();
 m.control(&pointer(150,155,false)).unwrap();
 assert_eq!((m.front(),m.launcher_mode(),windows(&m)),(2,0,before));
}
#[test]
fn dock_quick_does_not_reopen_a_held_click_after_replacement(){
 let mut m=Manager::new(&initial()).unwrap();
 more(&mut m);
 let bytes=m.wire();
 let mut replacement=Manager::new(&bytes).unwrap();
 assert_eq!(replacement.launcher_mode(),1); // Recover generic Apps, never a stale Quick action.
 replacement.quarantine_pointer();
 replacement.control(&pointer(550,573,true)).unwrap();
 assert_eq!(replacement.launcher_mode(),1);
 replacement.control(&pointer(550,573,false)).unwrap();
 more(&mut replacement);
 assert_eq!(replacement.launcher_mode(),4);
}

#[cfg(not(feature="slint-about"))]
#[test]
fn native_pin_preview_pointer_keyboard_and_recovery_do_not_launch_drafts(){
 let mut m=Manager::new(&initial()).unwrap();
 m.control(b"K2").unwrap();
 let pins=|m:&mut Manager|{more(m);hit(m,739,370);};
 pins(&mut m);
 hit(&mut m,539,448); // Edit Left
 hit(&mut m,574,447);hit(&mut m,574,447); // Preview Search.
 assert_eq!((m.front(),m.launcher_mode()),(2,4));
 // Pointer focus is Next; moving backward twice selects Cancel.
 m.control(&[b'K',0x10]).unwrap();m.control(&[b'K',0x10]).unwrap();
 m.control(b"K\n").unwrap();
 hit(&mut m,539,415); // Original Files pin remains live.
 assert_eq!((m.front(),m.launcher_mode()),(1,0));
 pins(&mut m);hit(&mut m,539,448);hit(&mut m,574,447);hit(&mut m,574,447);
 m.quarantine_pointer();m.control(&pointer(574,447,false)).unwrap();
 hit(&mut m,539,415);
 assert_eq!((m.front(),m.launcher_mode()),(1,0));
 pins(&mut m);hit(&mut m,539,448);hit(&mut m,574,447);hit(&mut m,574,447);
 hit(&mut m,574,500); // Apply whole draft.
 hit(&mut m,539,515); // Undo.
 hit(&mut m,734,367); // Redo header.
 assert_eq!((m.front(),m.launcher_mode()),(1,4));
 hit(&mut m,539,415);
 assert_eq!((m.front(),m.launcher_mode()),(1,2)); // Search now launches only when chosen.
}
