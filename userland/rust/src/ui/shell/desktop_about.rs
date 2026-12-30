//! Read-only Home Canvas identity and release scope, drawn by the existing shell.
use super::{resolution_label, LauncherAction::Settings, LauncherChoice, SceneRow, SettingsPage};

pub(super) const HOME_INDEX: usize = 5;
pub(super) const HOME_ENTRY: LauncherChoice =
    ((32, 68, 316, 24), Settings(SettingsPage::About), b"ABOUT INDIANOS", b"");
const SCOPE_ENTRY_INDEX: usize = 0;
const SUPPORT_ENTRY_INDEX: usize = 1;

pub(super) const OVERVIEW: &[LauncherChoice] = &[
    ((32, 141, 316, 32), Settings(SettingsPage::AboutScope), b"RELEASE SCOPE", b""),
    ((32, 105, 316, 32), Settings(SettingsPage::AboutSupport), b"DESKTOP HELP", b""),
    ((32, 68, 316, 24), Settings(SettingsPage::Home), b"BACK TO SETTINGS", b""),
];

pub(super) const SCOPE: &[LauncherChoice] = &[
    ((32, 68, 316, 24), Settings(SettingsPage::About), b"BACK TO ABOUT", b""),
];

pub(super) const SUPPORT: &[LauncherChoice] = &[
    ((32, 177, 316, 32), Settings(SettingsPage::Shortcuts), b"GUIDED HELP", b""),
    ((32, 141, 316, 32), Settings(SettingsPage::Accessibility), b"ACCESSIBILITY", b""),
    ((32, 105, 316, 32), Settings(SettingsPage::Display), b"DISPLAY SETTINGS", b""),
    ((32, 68, 316, 24), Settings(SettingsPage::About), b"BACK TO ABOUT", b""),
];

fn label(row: &mut SceneRow<'_>, x:i32, y:i32, width:i32, text:&[u8], ink:u32, large:bool) {
    #[cfg(not(feature="slint-about"))]
    if large { super::dock_quick::fitted_label(row,x,y,width,text,true,ink);return; }
    #[cfg(feature="slint-about")] let _=(width,large);
    row.text(x,y,text,ink);
}

pub(super) fn draw_support(row: &mut SceneRow<'_>, h: u16, ink: u32, large:bool) {
    let h = i32::from(h);
    label(row,42,h-247,304,b"FIND DESKTOP HELP",ink,large);
    label(row,42,h-224,304,b"CHOOSE A TOPIC BELOW",ink,large);
}

pub(super) fn return_focus(from: SettingsPage, to: SettingsPage) -> Option<usize> {
    match (from, to) {
        (SettingsPage::About, SettingsPage::Home) => Some(HOME_INDEX),
        (SettingsPage::AboutScope, SettingsPage::About) => Some(SCOPE_ENTRY_INDEX),
        (SettingsPage::AboutSupport, SettingsPage::About) => Some(SUPPORT_ENTRY_INDEX),
        _ => None,
    }
}

pub(super) fn draw_overview(row: &mut SceneRow<'_>, w: u16, h: u16, ink: u32, large:bool) {
    let (resolution, length) = resolution_label(w, h);
    let h = i32::from(h);
    for (offset, label) in [
        (249, &b"INDIANOS HOME CANVAS"[..]),
        (226, &b"NATIVE RUST DESKTOP"[..]),
        (203, &b"QEMU ALPHA SCOPE"[..]),
        (176, &b"DISPLAY"[..]),
    ] {
        self::label(row,42,h-offset,if offset==176{90}else{304},label,ink,large);
    }
    label(row,138,h-176,208,&resolution[..length],ink,large);
}

pub(super) fn draw_scope(row: &mut SceneRow<'_>, h: u16, ink: u32, large:bool) {
    let h = i32::from(h);
    for (offset, label) in [
        (249, &b"QEMU DESKTOP ALPHA"[..]),
        (226, &b"LAPTOPS NOT QUALIFIED"[..]),
        (203, &b"FILES IS READ ONLY"[..]),
        (180, &b"WORKSTATION AND SERVER"[..]),
        (157, &b"NOT IN THIS ALPHA"[..]),
    ] {
        self::label(row,42,h-offset,304,label,ink,large);
    }
}

#[cfg(all(test,not(feature="slint-about")))]
mod tests {
 use super::*;
 use super::super::{Manager,HIGH_CONTRAST,font,desktop_accessibility_extra::LARGE_LABELS};
 #[test]
 fn enlarged_about_scope_and_support_show_complete_live_text_in_both_palettes(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut raw=[0u8;64];raw[..4].copy_from_slice(b"IWM1");raw[4]=1;raw[12]=2;
   raw[8..10].copy_from_slice(&w.to_le_bytes());raw[10..12].copy_from_slice(&h.to_le_bytes());
   for (at,x,y) in [(16,45u16,75u16),(32,240,150)] {
    for (off,v) in [(0,x),(2,y),(4,320u16),(6,240u16)]{raw[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}
    raw[at+8]=1;
   }
   let mut m=Manager::new(&raw).unwrap();let original=m.frame.windows;
   m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);
   m.open_settings();m.activate_launcher_choice(HOME_INDEX);
   let (res,n)=resolution_label(w,h);
   for (page,expected) in [
    (SettingsPage::About,vec![(36,281,308,b"ABOUT INDIANOS".as_slice()),(42,249,304,b"INDIANOS HOME CANVAS"),(42,226,304,b"NATIVE RUST DESKTOP"),(42,203,304,b"QEMU ALPHA SCOPE"),(42,176,90,b"DISPLAY"),(138,176,208,&res[..n])]),
    (SettingsPage::AboutScope,vec![(36,281,308,b"RELEASE SCOPE".as_slice()),(42,249,304,b"QEMU DESKTOP ALPHA"),(42,226,304,b"LAPTOPS NOT QUALIFIED"),(42,203,304,b"FILES IS READ ONLY"),(42,180,304,b"WORKSTATION AND SERVER"),(42,157,304,b"NOT IN THIS ALPHA")]),
    (SettingsPage::AboutSupport,vec![(36,281,308,b"DESKTOP HELP".as_slice()),(42,247,304,b"FIND DESKTOP HELP"),(42,224,304,b"CHOOSE A TOPIC BELOW")]),
   ]{
    m.settings=Some(page);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for &(x,off,span,text) in &expected {
      let scale=if text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
      assert!((text.len()-1)*pitch+5*scale<=span);
      for dy in 0..21{
       let mut row=vec![0;w as usize];m.render_row(h-off+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..span{
        let i=dx/pitch;let local=dx%pitch;
        let lit=i<text.len()&&local<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-local/scale))!=0;
        assert_eq!(row[x+dx]==ink,lit,"{w} {text:?} {dx},{dy}");
       }
      }
     }
    }
   }
   m.activate_launcher_choice(3);assert!(m.settings==Some(SettingsPage::About));assert_eq!(m.launcher_focus,Some(SUPPORT_ENTRY_INDEX));
   m.activate_launcher_choice(2);assert!(m.settings==Some(SettingsPage::Home));assert_eq!(m.launcher_focus,Some(HOME_INDEX));
   assert_eq!(m.frame.windows,original);assert_eq!(m.front(),2);
  }
 }
}
