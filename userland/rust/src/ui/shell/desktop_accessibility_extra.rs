//! Session-only accessibility aids for the native desktop compositor.
//!
//! The module only decorates scanlines within the existing framebuffer and
//! owns the Access Tools subpages. It does not inject input or move its hotspot.
use super::{font, LauncherChoice, SceneRow};
use super::LauncherAction::Setting;

pub(super) const ENTER: u8 = 128;
const POINTER: u8 = 129;
const FOCUS: u8 = 130;
const PROFILES: u8 = 131;
const BACK: u8 = 132;
const RESET_POINTER: u8 = 133;
const RESET_FOCUS: u8 = 134;
const UNDO: u8 = 135;
const LOCATE_PROFILE: u8 = 136;
const KEYBOARD_PROFILE: u8 = 137;
const READING_PROFILE: u8 = 138;
const LOCATOR: u8 = 139;
const GUIDES: u8 = 140;
const ARROW: u8 = 141;
const TARGET: u8 = 142;
pub(super) const XL: u8 = 143;
const HOTSPOT: u8 = 144;
pub(super) const OUTLINE_FOCUS: u8 = 145;
pub(super) const DOCK_FOCUS: u8 = 146;
pub(super) const WINDOW_FOCUS: u8 = 147;
pub(super) const LARGE_LABELS: u8 = 148;
pub(super) const COOL_ACCENT: u8 = 149;
const AUTO_FOCUS: u8 = 150;
const READING_TOOLS:u8=151;
const READING_DESKTOP:u8=152;
const READING_WINDOWS:u8=153;
const RESET_READING:u8=154;
pub(super) const UNDO_READING:u8=155;
const PRESET_CHROME:u8=156;
const PRESET_WINDOWS:u8=157;
const PRESET_CALM:u8=158;
pub(super) const READING_FLAGS:u8=160;
pub(super) const BACKDROP:u16=1<<0;
pub(super) const TOP_BAR:u16=1<<1;
pub(super) const DOCK_DIVIDER:u16=1<<2;
pub(super) const DOCK_KEYS:u16=1<<3;
pub(super) const SEPARATE_ROWS:u16=1<<4;
pub(super) const TITLE_CONTRAST:u16=1<<5;
pub(super) const TITLE_WEIGHT:u16=1<<6;
pub(super) const CONTROL_BORDERS:u16=1<<7;
pub(super) const FRAME_DIVIDER:u16=1<<8;
pub(super) const FILES_PATH:u16=1<<9;
const CHROME:u16=TOP_BAR|DOCK_DIVIDER|DOCK_KEYS|SEPARATE_ROWS;
const WINDOWS:u16=TITLE_CONTRAST|TITLE_WEIGHT|CONTROL_BORDERS|FRAME_DIVIDER|FILES_PATH;
const CALM:u16=BACKDROP|TITLE_CONTRAST|SEPARATE_ROWS;

const POINTER_MASK: u16 = 0b00_0000_0011_1111;
const FOCUS_MASK: u16 = 0b111111000000;
const fn flag(code: u8) -> u16 { 1u16 << (code - LOCATOR) }
const LOCATE: u16 = flag(LOCATOR) | flag(ARROW) | flag(XL) | flag(HOTSPOT);
const KEYBOARD: u16 = flag(OUTLINE_FOCUS) | flag(DOCK_FOCUS) | flag(WINDOW_FOCUS) | flag(AUTO_FOCUS);
const READING: u16 = flag(LARGE_LABELS) | flag(COOL_ACCENT) | flag(OUTLINE_FOCUS);

// Keep diagnostics tied to the same bit definitions used by the actual controls.
#[cfg(not(feature="slint-about"))]
pub(super) fn checkpoint_group(group:u8)->(&'static [u8],&'static [(&'static [u8],bool,u16)]){
 const GROUPS:[(&[u8],&[(&[u8],bool,u16)]);6]=[
  (b"POINTER MARKS",&[(b"LOCATOR",false,flag(LOCATOR)),(b"AXIS GUIDES",false,flag(GUIDES)),(b"ARROW",false,flag(ARROW)),(b"TARGET",false,flag(TARGET))]),
  (b"POINTER AND FOCUS",&[(b"EXTRA LARGE",false,flag(XL)),(b"HOTSPOT",false,flag(HOTSPOT)),(b"OUTLINE",false,flag(OUTLINE_FOCUS)),(b"DOCK MARKER",false,flag(DOCK_FOCUS))]),
  (b"FOCUS AND LABELS",&[(b"WINDOW MARKER",false,flag(WINDOW_FOCUS)),(b"LARGE LABELS",false,flag(LARGE_LABELS)),(b"COOL ACCENT",false,flag(COOL_ACCENT)),(b"AUTO FOCUS",false,flag(AUTO_FOCUS))]),
  (b"DESKTOP AIDS",&[(b"DIM WALLPAPER",true,BACKDROP),(b"TOP BAR CONTRAST",true,TOP_BAR),(b"DOCK DIVIDER",true,DOCK_DIVIDER),(b"OUTLINE DOCK KEYS",true,DOCK_KEYS)]),
  (b"MENU AND TITLE AIDS",&[(b"ALTERNATE MENU ROWS",true,SEPARATE_ROWS),(b"TITLE CONTRAST",true,TITLE_CONTRAST),(b"BOLD TITLES",true,TITLE_WEIGHT),(b"TITLE BUTTON EDGE",true,CONTROL_BORDERS)]),
  (b"WINDOW AIDS",&[(b"WINDOW EDGE",true,FRAME_DIVIDER),(b"FILES PATH CONTRAST",true,FILES_PATH)]),
 ];
 GROUPS.get(usize::from(group)).copied().unwrap_or((b"AID VALUES",&[]))
}

const GROUPS: [LauncherChoice; 5] = [
    ((32, 251, 316, 32), Setting(POINTER), b"POINTER AIDS", b""),
    ((32, 214, 316, 32), Setting(FOCUS), b"FOCUS AND LABELS", b""),
    ((32, 177, 316, 32), Setting(PROFILES), b"SESSION PRESETS", b""),
    ((32, 140, 316, 32), Setting(READING_TOOLS), b"READING AIDS", b""),
    ((32, 104, 316, 32), Setting(BACK), b"BACK TO ACCESSIBILITY", b""),
];

const POINTERS: [LauncherChoice; 8] = [
    ((32,253,316,24),Setting(LOCATOR),b"LOCATOR OFF",b"LOCATOR ON"),
    ((32,222,316,24),Setting(GUIDES),b"AXIS GUIDES OFF",b"AXIS GUIDES ON"),
    ((32,191,316,24),Setting(ARROW),b"ARROW OFF",b"ARROW ON"),
    ((32,160,316,24),Setting(TARGET),b"TARGET OFF",b"TARGET ON"),
    ((32,129,316,24),Setting(XL),b"EXTRA LARGE OFF",b"EXTRA LARGE ON"),
    ((32,98,316,24),Setting(HOTSPOT),b"HOTSPOT OFF",b"HOTSPOT ON"),
    ((32,67,100,24),Setting(BACK),b"BACK",b""),
    ((140,67,208,24),Setting(RESET_POINTER),b"RESET POINTER",b""),
];

const FOCUSES: [LauncherChoice; 8] = [
    ((32,253,316,24),Setting(OUTLINE_FOCUS),b"OUTLINE OFF",b"OUTLINE ON"),
    ((32,222,316,24),Setting(DOCK_FOCUS),b"DOCK MARKER OFF",b"DOCK MARKER ON"),
    ((32,191,316,24),Setting(WINDOW_FOCUS),b"WINDOW MARKER OFF",b"WINDOW MARKER ON"),
    ((32,160,316,24),Setting(LARGE_LABELS),b"LARGE LABELS OFF",b"LARGE LABELS ON"),
    ((32,129,316,24),Setting(COOL_ACCENT),b"COOL ACCENT OFF",b"COOL ACCENT ON"),
    ((32,98,316,24),Setting(AUTO_FOCUS),b"AUTO FOCUS OFF",b"AUTO FOCUS ON"),
    ((32,67,100,24),Setting(BACK),b"BACK",b""),
    ((140,67,208,24),Setting(RESET_FOCUS),b"RESET FOCUS",b""),
];

#[cfg(not(feature="slint-about"))]
const REDO_PROFILE:u8=173;
#[cfg(not(feature="slint-about"))]
const REDO_READING:u8=174;
const PRESETS: [LauncherChoice; 5] = [
    ((32,251,316,32),Setting(LOCATE_PROFILE),b"POINTER VISIBILITY",b"POINTER VISIBLE ON"),
    ((32,214,316,32),Setting(KEYBOARD_PROFILE),b"KEYBOARD FOCUS",b"KEYBOARD FOCUS ON"),
    ((32,177,316,32),Setting(READING_PROFILE),b"READING LABELS",b"READING LABELS ON"),
    ((32,141,316,32),Setting(UNDO),b"UNDO LAST PRESET",b""),
    ((32,104,316,32),Setting(BACK),b"BACK",b""),
];

#[cfg(not(feature="slint-about"))]
const PRESETS_REDO:[LauncherChoice;5]=[
 PRESETS[0],PRESETS[1],PRESETS[2],
 ((32,141,316,32),Setting(REDO_PROFILE),b"REDO LAST PRESET",b""),
 PRESETS[4],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page { Base, Tools, Pointer, Focus, Presets, Reading, ReadingDesktop, ReadingWindows, #[cfg(not(feature="slint-about"))] PresetReview(u8,u8) }

#[derive(Clone, Copy, Debug)]
pub(super) struct AccessTools { page: Page, flags: u16, undo: Option<u16>, reading:u16, reading_undo:Option<u16>, #[cfg(not(feature="slint-about"))] redo:Option<u16>, #[cfg(not(feature="slint-about"))] reading_redo:Option<u16> }

impl AccessTools {
    pub(super) const fn new() -> Self { Self { page: Page::Base, flags: 0, undo: None, reading:0, reading_undo:None, #[cfg(not(feature="slint-about"))] redo:None, #[cfg(not(feature="slint-about"))] reading_redo:None } }
    pub(super) fn close(&mut self) { self.page = Page::Base; }
    pub(super) fn choices(self) -> Option<&'static [LauncherChoice]> {
        Some(match self.page {
            Page::Base => return None,
            Page::Tools => &GROUPS[..],
            Page::Pointer => &POINTERS[..],
            Page::Focus => &FOCUSES[..],
            #[cfg(not(feature="slint-about"))]
            Page::Presets if self.undo.is_none()&&self.redo.is_some()=>&PRESETS_REDO[..],
            Page::Presets => &PRESETS[..],
            #[cfg(not(feature="slint-about"))]
            Page::PresetReview(..)=>&PRESET_REVIEW,
            #[cfg(not(feature="slint-about"))] Page::Reading if self.reading_undo.is_none()&&self.reading_redo.is_some()=>&READING_HOME_REDO[..],
            Page::Reading=>&READING_HOME[..],Page::ReadingDesktop=>&READING_DESKTOP_ROWS[..],
            Page::ReadingWindows=>&READING_WINDOW_ROWS[..],
        })
    }
    pub(super) const fn title(self) -> &'static [u8] {
        match self.page {
            Page::Base => b"ACCESSIBILITY",
            Page::Tools => b"ACCESS TOOLS",
            Page::Pointer => b"POINTER AIDS",
            Page::Focus => b"FOCUS AND LABELS",
            Page::Presets => b"SESSION PRESETS",
            #[cfg(not(feature="slint-about"))]
            Page::PresetReview(code,_)=>if code==REDO_PROFILE{b"PRESET REDO"}else if code==REDO_READING{b"READING REDO"}else if code>=PRESET_CHROME{b"READING REVIEW"}else{b"PRESET REVIEW"},
            Page::Reading=>b"READING AIDS",Page::ReadingDesktop=>b"DESKTOP READABILITY",
            Page::ReadingWindows=>b"WINDOW READABILITY",
        }
    }
    pub(super) fn pointer_page(self) -> bool { self.page == Page::Pointer }
    pub(super) fn tools_page(self) -> bool { self.page == Page::Tools }
    pub(super) fn count(self) -> u32 { self.flags.count_ones() }
    #[cfg(not(feature="slint-about"))]
    pub(super) fn checkpoint_masks(self)->(u16,u16){(self.flags,self.reading)}
    pub(super) fn cool(self) -> bool { self.active(COOL_ACCENT) }
    pub(super) fn dock_focus(self) -> bool { self.active(DOCK_FOCUS) }
    pub(super) fn window_focus(self) -> bool { self.active(WINDOW_FOCUS) }
    pub(super) fn large_labels(self) -> bool { self.active(LARGE_LABELS) }
    pub(super) fn outline_focus(self) -> bool { self.active(OUTLINE_FOCUS) }
    pub(super) fn enabled(self, code: u8) -> bool {
        match code { UNDO=>self.undo.is_some(),#[cfg(not(feature="slint-about"))] REDO_PROFILE=>self.redo.is_some(),#[cfg(not(feature="slint-about"))] REDO_READING=>self.reading_redo.is_some(),UNDO_READING=>self.reading_undo.is_some(),_=>true }
    }
    pub(super) fn reading_home(self)->bool{self.page==Page::Reading}
    pub(super) fn reading_count(self)->u8{self.reading.count_ones() as u8}
    pub(super) fn reading_on(self,flag:u16)->bool{self.reading&flag!=0}
    fn apply_reading(&mut self,next:u16){
        if next!=self.reading{self.reading_undo=Some(self.reading);#[cfg(not(feature="slint-about"))]{self.reading_redo=None;}self.reading=next;}
    }
    pub(super) fn active(self, code: u8) -> bool {
        match code {
            LOCATOR..=AUTO_FOCUS => self.flags & flag(code) != 0,
            LOCATE_PROFILE => self.flags == LOCATE,
            KEYBOARD_PROFILE => self.flags == KEYBOARD,
            READING_PROFILE => self.flags == READING,
            160..=169=>self.reading_on(1<<(code-READING_FLAGS)),
            PRESET_CHROME=>self.reading==CHROME,PRESET_WINDOWS=>self.reading==WINDOWS,PRESET_CALM=>self.reading==CALM,
            _ => false,
        }
    }
    fn first(self) -> Option<usize> { self.active(AUTO_FOCUS).then_some(0) }
    pub(super) fn apply(&mut self, code: u8, focus: &mut Option<usize>) {
        #[cfg(not(feature="slint-about"))]
        if self.apply_review_control(code,focus){return;}
        match code {
            ENTER | POINTER | FOCUS | PROFILES => {
                self.page = match code {
                    ENTER => Page::Tools, POINTER => Page::Pointer,
                    FOCUS => Page::Focus, _ => Page::Presets,
                };
                *focus = self.first();
            }
            BACK => {
                let (page, cursor) = match self.page {
                    Page::Pointer => (Page::Tools, Some(0)),
                    Page::Focus => (Page::Tools, Some(1)),
                    Page::Presets => (Page::Tools, Some(2)),
                    #[cfg(not(feature="slint-about"))]
                    Page::PresetReview(profile,_) => Self::review_return(profile),
                    Page::Tools => (Page::Base, Some(7)),
                    Page::Base => (Page::Base, None),
                    Page::Reading => (Page::Tools, Some(3)),
                    Page::ReadingDesktop => (Page::Reading, Some(0)),
                    Page::ReadingWindows => (Page::Reading, Some(1)),
                };
                self.page = page;
                *focus = cursor;
            }
            READING_TOOLS|READING_DESKTOP|READING_WINDOWS=>{
                self.page=match code{READING_TOOLS=>Page::Reading,READING_DESKTOP=>Page::ReadingDesktop,_=>Page::ReadingWindows};
                *focus=self.first();
            }
            RESET_READING=>self.apply_reading(0),
            UNDO_READING=>{if let Some(prior)=self.reading_undo.take(){
                #[cfg(not(feature="slint-about"))] {self.reading_redo=Some(self.reading);}
                self.reading=prior;
            }}
            #[cfg(not(feature="slint-about"))]
            REDO_READING if self.page==Page::Reading&&self.reading_redo.is_some()=>{
                self.page=Page::PresetReview(REDO_READING,0);*focus=Some(0);
            }
            PRESET_CHROME|PRESET_WINDOWS|PRESET_CALM=>{
                #[cfg(feature="slint-about")]
                self.apply_reading(reading_preset_mask(code));
                #[cfg(not(feature="slint-about"))]
                if self.page==Page::Reading {
                    self.page=Page::PresetReview(code,0);
                    *focus=Some(0); // Cancel, never apply merely by entering review.
                }
            },
            160..=169=>self.apply_reading(self.reading^(1<<(code-READING_FLAGS))),
            RESET_POINTER | RESET_FOCUS => {
                #[cfg(not(feature="slint-about"))]
                let prior=self.flags;
                self.flags &= !if code == RESET_POINTER { POINTER_MASK } else { FOCUS_MASK };
                #[cfg(feature="slint-about")]
                { self.undo = None; }
                #[cfg(not(feature="slint-about"))]
                if prior!=self.flags{self.undo=None;self.redo=None;}
            }
            LOCATE_PROFILE | KEYBOARD_PROFILE | READING_PROFILE => {
                #[cfg(feature="slint-about")]
                {
                    let next = match code {
                        LOCATE_PROFILE => LOCATE, KEYBOARD_PROFILE => KEYBOARD, _ => READING,
                    };
                    if self.flags != next { self.undo = Some(self.flags); self.flags = next; }
                }
                #[cfg(not(feature="slint-about"))]
                if self.page==Page::Presets {
                    self.page=Page::PresetReview(code,0);
                    *focus=Some(0); // Cancel, never Apply on a repeated Enter.
                }
            }
            UNDO => { if let Some(previous) = self.undo.take() {
                #[cfg(not(feature="slint-about"))] {self.redo=Some(self.flags);}
                self.flags = previous;
            } }
            #[cfg(not(feature="slint-about"))]
            REDO_PROFILE if self.page==Page::Presets&&self.redo.is_some()=>{
                self.page=Page::PresetReview(REDO_PROFILE,0);*focus=Some(0);
            }
            LOCATOR..=AUTO_FOCUS => {
                self.flags ^= flag(code);
                if self.active(ARROW) && self.active(TARGET) {
                    self.flags &= !flag(if code == ARROW { TARGET } else { ARROW });
                }
                #[cfg(not(feature="slint-about"))]
                { self.undo=None;self.redo=None; } // A real manual edit must not be silently erased by Undo Preset.
            }
            _ => {}
        }
    }

    /// Actual shape shares the same click hotspot and clipping as the prior pointer.
    /// Returns false when the normal compositor crosshair should be painted instead.
    pub(super) fn pointer_shape(self, row: &mut SceneRow<'_>, x: i32, y: i32,
        outline: u32, white: u32, accent: u32, large: bool, mono: bool) -> bool {
        let size = if self.active(XL) { 3 } else if large { 2 } else { 1 };
        let ink = if mono { white } else { accent };
        if self.active(ARROW) {
            for n in 0..12 {
                let wide = if n < 8 { n + 2 } else { 4 };
                row.fill(x, y + n * size, wide * size, size, outline);
                if wide > 2 { row.fill(x + size, y + n * size, (wide - 2) * size, size, ink); }
            }
            row.fill(x, y, size, size, white);
            true
        } else if self.active(TARGET) {
            halo(row, x, y, 6 * size + 3, 4 + size, outline, ink);
            row.fill(x, y, 1, 1, white);
            true
        } else { false }
    }

    pub(super) fn pointer_aids(self, row: &mut SceneRow<'_>, x: i32, y: i32,
        screen_h: i32, outline: u32, ink: u32) {
        if self.active(GUIDES) {
            // Keep HUD controls readable. Guides use a short dash pattern and
            // leave the hotspot and local cursor artwork untouched.
            if row.y >= 48 && row.y < screen_h - 42 {
                if (row.y - y).abs() > 24 && row.y % 8 < 4 {
                    row.fill(x - 1, row.y, 3, 1, outline);
                    row.fill(x, row.y, 1, 1, ink);
                }
                if (row.y - y).abs() <= 1 {
                    for at in (0..row.pixels.len() as i32).step_by(12) {
                        if (at - x).abs() > 36 {
                            row.fill(at, row.y, 7, 1, if row.y == y { ink } else { outline });
                        }
                    }
                }
            }
        }
        if self.active(LOCATOR) {
            halo(row, x, y, if self.active(XL) { 28 } else { 22 }, 8, outline, ink);
        }
    }

    pub(super) fn preview(self, row: &mut SceneRow<'_>, x: i32, y: i32,
        outline: u32, white: u32, accent: u32) {
        row.fill(x-15,y-12,31,25,outline);
        row.fill(x-14,y-11,29,23,white);
        if self.active(LOCATOR) { halo(row,x,y,10,5,outline,accent); }
        if self.active(GUIDES) {
            row.fill(x-13,y,6,1,outline);row.fill(x+7,y,6,1,outline);
            row.fill(x,y-10,1,5,outline);row.fill(x,y+6,1,5,outline);
        }
        if self.active(ARROW) {
            for i in 0..8 { row.fill(x-3,y-4+i,if i<5{i+1}else{2},1,outline); }
        }else if self.active(TARGET) {
            halo(row,x,y,6,3,outline,accent);
        }else{
            let span=if self.active(XL){8}else{4};
            row.fill(x-span,y,2*span+1,1,outline);
            row.fill(x,y-span,1,2*span+1,outline);
        }
        if self.active(HOTSPOT) { row.fill(x,y,2,2,accent); }
    }
    pub(super) fn extra_size(self) -> i32 { if self.active(XL) { 10 } else { 0 } }
    pub(super) fn pinpoint(self, row: &mut SceneRow<'_>, x: i32, y: i32, ink: u32, outline: u32) {
        if self.active(HOTSPOT) {
            row.fill(x-1,y-1,3,3,outline);
            row.fill(x,y,1,1,ink);
        }
    }
}

fn halo(row: &mut SceneRow<'_>, x: i32, y: i32, radius: i32, arm: i32, outline: u32, ink: u32) {
    for (left, top) in [(x-radius,y-radius),(x+radius-arm,y-radius),(x-radius,y+radius-arm),(x+radius-arm,y+radius-arm)] {
        let edge_x = if left < x { left } else { left+arm-2 };
        let edge_y = if top < y { top } else { top+arm-2 };
        row.fill(left,edge_y,arm,2,outline);
        row.fill(edge_x,top,2,arm,outline);
        row.fill(left+1,edge_y,arm-2,1,ink);
        row.fill(edge_x,top+1,1,arm-2,ink);
    }
}

pub(super) fn label(row: &mut SceneRow<'_>, x: i32, top: i32, width: i32, text: &[u8], ink: u32) {
    let dy = row.y - top;
    if !(0..21).contains(&dy) { return; }
    let scale = if text.len() as i32 * 18 <= width { 3 } else { 2 };
    for (index,ch) in text.iter().take((width/(6*scale)) as usize).enumerate() {
        let bits = font::glyph(*ch)[(dy/3) as usize];
        for pixel in 0..5 {
            if bits & (1 << (4-pixel)) != 0 {
                row.fill(x+index as i32*6*scale+pixel*scale,row.y,scale,1,ink);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_subgroups_preserve_independent_aids() {
        let mut model=AccessTools::new();
        let mut focus=None;
        for key in [LOCATOR,XL,WINDOW_FOCUS,LARGE_LABELS,RESET_POINTER] { model.apply(key,&mut focus); }
        assert!(!model.active(LOCATOR) && !model.active(XL));
        assert!(model.window_focus() && model.large_labels());
        model.apply(LOCATOR,&mut focus);
        model.apply(RESET_FOCUS,&mut focus);
        assert!(model.active(LOCATOR) && !model.window_focus());
    }
    #[test]
    fn profiles_undo_to_exact_previous_flags_only_once() {
        let mut model=AccessTools::new();
        let mut focus=None;
        model.apply(GUIDES,&mut focus);
        model.apply(PROFILES,&mut focus);
        for _ in 0..2 {
            model.apply(READING_PROFILE,&mut focus);
            #[cfg(not(feature="slint-about"))]
            model.apply(REVIEW_APPLY,&mut focus);
        }
        assert!(model.large_labels() && model.enabled(UNDO));
        model.apply(UNDO,&mut focus);
        assert_eq!(model.flags,flag(GUIDES));
        assert!(!model.enabled(UNDO));
    }
    #[test]
    fn mutually_exclusive_geometry_and_keyboard_return_stay_local() {
        let mut model=AccessTools::new();
        let mut focus=None;
        for key in [AUTO_FOCUS,ENTER,POINTER,ARROW,TARGET] { model.apply(key,&mut focus); }
        assert!(!model.active(ARROW) && model.active(TARGET));
        assert_eq!(focus,Some(0));
        model.apply(BACK,&mut focus);
        assert_eq!(model.page,Page::Tools);
        assert_eq!(focus,Some(0));
        model.apply(BACK,&mut focus);
        assert_eq!(model.page,Page::Base);
        assert_eq!(focus,Some(7));
    }
}

const fn aid(y:i16,code:u8,off:&'static [u8],on:&'static [u8])->LauncherChoice{
 ((32,y,316,24),Setting(code),off,on)
}
fn reading_preset_mask(code:u8)->u16{
    match code{PRESET_CHROME=>CHROME,PRESET_WINDOWS=>WINDOWS,PRESET_CALM=>CALM,_=>0}
}
const READING_HOME:[LauncherChoice;8]=[
 aid(253,READING_DESKTOP,b"DESKTOP ELEMENTS",b""),
 aid(222,READING_WINDOWS,b"WINDOW ELEMENTS",b""),
 aid(191,PRESET_CHROME,b"SHELL CLARITY",b"SHELL CLARITY ON"),
 aid(160,PRESET_WINDOWS,b"WINDOW CLARITY",b"WINDOW CLARITY ON"),
 aid(129,PRESET_CALM,b"CALM SURROUND",b"CALM SURROUND ON"),
 ((32,98,154,24),Setting(BACK),b"BACK",b""),
 ((194,98,154,24),Setting(UNDO_READING),b"UNDO AIDS",b""),
 ((32,67,154,24),Setting(RESET_READING),b"RESET AIDS",b""),
];
#[cfg(not(feature="slint-about"))]
const READING_HOME_REDO:[LauncherChoice;8]=[
 READING_HOME[0],READING_HOME[1],READING_HOME[2],READING_HOME[3],READING_HOME[4],READING_HOME[5],
 ((194,98,154,24),Setting(REDO_READING),b"REDO AIDS",b""),READING_HOME[7],
];
const READING_DESKTOP_ROWS:[LauncherChoice;6]=[
 aid(253,160,b"DIM WALLPAPER OFF",b"DIM WALLPAPER ON"),
 aid(222,161,b"TOP BAR CONTRAST OFF",b"TOP BAR CONTRAST ON"),
 aid(191,162,b"DOCK DIVIDER OFF",b"DOCK DIVIDER ON"),
 aid(160,163,b"OUTLINE DOCK KEYS OFF",b"OUTLINE DOCK KEYS ON"),
 aid(129,164,b"ALTERNATE MENU ROWS OFF",b"ALTERNATE MENU ROWS ON"),
 aid(67,BACK,b"BACK",b""),
];
const READING_WINDOW_ROWS:[LauncherChoice;6]=[
 aid(253,165,b"TITLE CONTRAST OFF",b"TITLE CONTRAST ON"),
 aid(222,166,b"BOLD TITLES OFF",b"BOLD TITLES ON"),
 aid(191,167,b"TITLE BUTTON EDGE OFF",b"TITLE BUTTON EDGE ON"),
 aid(160,168,b"WINDOW EDGE OFF",b"WINDOW EDGE ON"),
 aid(129,169,b"FILES PATH CONTRAST OFF",b"FILES PATH CONTRAST ON"),
 aid(67,BACK,b"BACK",b""),
];
#[cfg(test)]
mod reading_aid_tests{
 use super::*;
 #[test]fn presets_manual_reset_and_undo_do_not_reset_pointer_aids(){
  let mut model=AccessTools::new();let mut focus=None;
  model.apply(LOCATOR,&mut focus);
  model.apply(READING_TOOLS,&mut focus);
  model.apply(READING_DESKTOP,&mut focus);
  model.apply(161,&mut focus);
  assert_eq!(model.reading_count(),1);assert!(model.reading_on(TOP_BAR));
  model.apply(BACK,&mut focus);assert_eq!(focus,Some(0));
  model.apply(PRESET_WINDOWS,&mut focus);
  #[cfg(not(feature="slint-about"))]
  model.apply(REVIEW_APPLY,&mut focus);
  assert_eq!(model.reading_count(),5);
  assert!(model.reading_on(TITLE_WEIGHT)&&!model.reading_on(TOP_BAR));
  model.apply(UNDO_READING,&mut focus);assert!(model.reading_on(TOP_BAR)&&model.active(LOCATOR));
  assert!(!model.enabled(UNDO_READING));
  model.apply(RESET_READING,&mut focus);assert_eq!(model.reading_count(),0);
  assert!(model.active(LOCATOR));
  model.apply(BACK,&mut focus);assert_eq!(focus,Some(3));
  for rows in [&READING_HOME[..],&READING_DESKTOP_ROWS[..],&READING_WINDOW_ROWS[..]] {
   for &((x,bottom,width,height),_,off,on) in rows{
    assert!(x>=20&&x+width<=360&&bottom<=255&&bottom-height>=42);
    assert!((off.len().max(on.len())*12) as i32<=i32::from(width)-20);
   }
  }
 }
}

// Native-only review of the exact advanced preset replacement. Reuse the
// same masks and named diagnostic groups, never a separate preference store.
#[cfg(not(feature="slint-about"))]
const REVIEW_PREV:u8=170;
#[cfg(not(feature="slint-about"))]
const REVIEW_NEXT:u8=171;
#[cfg(not(feature="slint-about"))]
const REVIEW_APPLY:u8=172;
#[cfg(not(feature="slint-about"))]
const PRESET_REVIEW:[LauncherChoice;4]=[
    ((32,80,154,24),Setting(BACK),b"CANCEL",b""),
    ((32,119,154,24),Setting(REVIEW_PREV),b"PREVIOUS",b""),
    ((194,119,154,24),Setting(REVIEW_NEXT),b"NEXT",b""),
    ((194,80,154,24),Setting(REVIEW_APPLY),b"APPLY",b""),
];

#[cfg(not(feature="slint-about"))]
fn preset_mask(code:u8)->u16{
    match code {LOCATE_PROFILE=>LOCATE,KEYBOARD_PROFILE=>KEYBOARD,READING_PROFILE=>READING,_=>0}
}

#[cfg(not(feature="slint-about"))]
impl AccessTools {
    fn review_return(profile:u8)->(Page,Option<usize>){
        if profile==REDO_PROFILE{(Page::Presets,Some(3))}
        else if profile==REDO_READING{(Page::Reading,Some(6))}
        else if profile>=PRESET_CHROME{(Page::Reading,Some(2+usize::from(profile-PRESET_CHROME)))}
        else{(Page::Presets,Some(usize::from(profile-LOCATE_PROFILE)))}
    }
    fn apply_review_control(&mut self, control:u8, focus:&mut Option<usize>)->bool{
        let Page::PresetReview(profile,group)=self.page else{return false;};
        match control{
            REVIEW_PREV=>self.page=Page::PresetReview(profile,(group+2)%3),
            REVIEW_NEXT=>self.page=Page::PresetReview(profile,(group+1)%3),
            BACK|REVIEW_APPLY=>{
                if control==REVIEW_APPLY {
                    if profile==REDO_PROFILE {
                        if let Some(next)=self.redo.take(){self.undo=Some(self.flags);self.flags=next;}
                    }else if profile==REDO_READING{
                        if let Some(next)=self.reading_redo.take(){self.reading_undo=Some(self.reading);self.reading=next;}
                    }else if profile>=PRESET_CHROME{self.apply_reading(reading_preset_mask(profile));}
                    else{
                        let next=preset_mask(profile);
                        if self.flags!=next{self.undo=Some(self.flags);self.redo=None;self.flags=next;}
                    }
                }
                (self.page,*focus)=Self::review_return(profile);
            },
            _=>{}, // No edit, reset, or other action is valid while reviewing.
        }
        true
    }
    pub(super) fn reviewing_preset(self)->bool{matches!(self.page,Page::PresetReview(..))}
    pub(super) fn draw_preset_review(self,row:&mut SceneRow<'_>,h:i32,ink:u32){
        let Page::PresetReview(profile,group)=self.page else{return;};
        let reading_review=profile>=PRESET_CHROME&&profile!=REDO_PROFILE;
        let (current,next,group_index,preset_label)=if profile==REDO_PROFILE{
            (self.flags,self.redo.unwrap_or(self.flags),group,b"REDO PRESET".as_slice())
        }else if profile==REDO_READING{
            (self.reading,self.reading_redo.unwrap_or(self.reading),group+3,b"REDO AIDS".as_slice())
        }else if reading_review{
            (self.reading,reading_preset_mask(profile),group+3,READING_HOME[2+usize::from(profile-PRESET_CHROME)].2)
        }else{(self.flags,preset_mask(profile),group,PRESETS[usize::from(profile-LOCATE_PROFILE)].2)};
        let (name,items)=checkpoint_group(group_index);
        let large=self.large_labels();
        let mut field=|x,off,width,text:&[u8]|{
            if large { super::dock_quick::fitted_label(row,x,h-off,width,text,true,ink); }
            else { row.text(x,h-off,text,ink); }
        };
        field(42,if large{256}else{249},304,preset_label);
        field(42,if large{233}else{229},236,name);
        field(286,if large{233}else{229},60,&[b'1'+group,b'/',b'3']);
        for (i,&(label,reading,mask)) in items.iter().enumerate(){
            if reading!=reading_review{continue;}
            let off=if large{210-i as i32*23}else{205-i as i32*20};
            let label=if reading{compact_reading_name(mask)}else{label};
            field(42,off,176,label);
            let status:&[u8]=match (current&mask!=0,next&mask!=0){
                (false,false)=>b"OFF > OFF",(false,true)=>b"OFF > ON",
                (true,false)=>b"ON > OFF",(true,true)=>b"ON > ON",
            };
            field(224,off,120,status);
        }
    }
}

// Full reading labels live in the shared diagnostic groups. These short
// forms leave an independent, exact 108-pixel state lane at both sizes.
#[cfg(not(feature="slint-about"))]
fn compact_reading_name(mask:u16)->&'static [u8]{
    match mask{
        BACKDROP=>b"DIM WALLPAPER",TOP_BAR=>b"TOP BAR CONTR",DOCK_DIVIDER=>b"DOCK DIVIDER",
        DOCK_KEYS=>b"DOCK KEY EDGE",SEPARATE_ROWS=>b"ALT MENU ROWS",TITLE_CONTRAST=>b"TITLE CONTRAST",
        TITLE_WEIGHT=>b"BOLD TITLES",CONTROL_BORDERS=>b"TITLE BTN EDGE",FRAME_DIVIDER=>b"WINDOW EDGE",FILES_PATH=>b"FILES PATH",
        _=>b"",
    }
}

#[cfg(all(test,not(feature="slint-about")))]
mod preset_review_tests{
    use super::*;
    #[test]
    fn review_cancels_safely_and_every_group_is_exact_before_apply(){
        let mut tools=AccessTools::new();let mut focus=None;
        tools.apply(GUIDES,&mut focus);tools.apply(COOL_ACCENT,&mut focus);
        tools.apply(161,&mut focus); // independent reading aid
        let original=tools.flags;let reading=tools.reading;
        tools.apply(PROFILES,&mut focus);tools.apply(LOCATE_PROFILE,&mut focus);
        assert!(tools.reviewing_preset());assert_eq!(focus,Some(0));
        for group in 0..3{
            assert_eq!(tools.page,Page::PresetReview(LOCATE_PROFILE,group));
            let (_,items)=checkpoint_group(group);
            for &(_,is_reading,mask) in items{assert!(!is_reading);assert_eq!(tools.flags&mask,original&mask);}
            tools.apply(REVIEW_NEXT,&mut focus);
        }
        assert_eq!(tools.page,Page::PresetReview(LOCATE_PROFILE,0));
        tools.apply(REVIEW_PREV,&mut focus);
        assert_eq!(tools.page,Page::PresetReview(LOCATE_PROFILE,2));
        tools.apply(RESET_POINTER,&mut focus);tools.apply(UNDO,&mut focus);
        assert_eq!((tools.flags,tools.reading),(original,reading));
        tools.apply(BACK,&mut focus);assert_eq!(tools.page,Page::Presets);
        assert_eq!(tools.flags,original);assert!(!tools.enabled(UNDO));
        tools.apply(LOCATE_PROFILE,&mut focus);tools.apply(REVIEW_APPLY,&mut focus);
        assert_eq!((tools.flags,tools.reading),(LOCATE,reading));assert_eq!(tools.undo,Some(original));
        tools.apply(LOCATE_PROFILE,&mut focus);tools.apply(REVIEW_APPLY,&mut focus);
        assert_eq!(tools.undo,Some(original)); // no-op Apply retains real recovery
        tools.apply(UNDO,&mut focus);
        assert_eq!((tools.flags,tools.reading),(original,reading));assert!(!tools.enabled(UNDO));
    }
    #[test]
    fn reading_review_is_independent_and_only_explicit_apply_changes_flags(){
        let mut tools=AccessTools::new();let mut focus=None;
        tools.apply(LOCATOR,&mut focus);tools.apply(COOL_ACCENT,&mut focus);
        tools.apply(READING_TOOLS,&mut focus);tools.apply(READING_DESKTOP,&mut focus);
        tools.apply(160,&mut focus);tools.apply(BACK,&mut focus);
        let flags=tools.flags;let old=tools.reading;let prior=tools.reading_undo;
        tools.apply(PRESET_CHROME,&mut focus);assert_eq!(focus,Some(0));
        let mut seen=0;
        for group in 0..3{
            assert_eq!(tools.page,Page::PresetReview(PRESET_CHROME,group));
            let (_,items)=checkpoint_group(group+3);
            for &(_,reading,mask) in items{
                assert!(reading);assert_eq!(seen&mask,0);seen|=mask;
                assert!(!compact_reading_name(mask).is_empty());assert!(compact_reading_name(mask).len()*12<=168);
            }
            tools.apply(REVIEW_NEXT,&mut focus);
        }
        assert_eq!(seen,0x03ff);
        tools.apply(RESET_READING,&mut focus);tools.apply(UNDO_READING,&mut focus);
        assert_eq!((tools.flags,tools.reading,tools.reading_undo),(flags,old,prior));
        tools.apply(BACK,&mut focus);assert_eq!(tools.page,Page::Reading);assert_eq!(focus,Some(2));
        tools.apply(PRESET_WINDOWS,&mut focus);tools.close();tools.apply(REVIEW_APPLY,&mut focus);
        assert_eq!((tools.flags,tools.reading),(flags,old));
        tools.apply(READING_TOOLS,&mut focus);tools.apply(PRESET_CHROME,&mut focus);
        tools.apply(REVIEW_APPLY,&mut focus);assert_eq!(tools.reading,CHROME);assert_eq!(tools.reading_undo,Some(old));
        tools.apply(PRESET_CHROME,&mut focus);tools.apply(REVIEW_APPLY,&mut focus);
        assert_eq!(tools.reading_undo,Some(old));tools.apply(UNDO_READING,&mut focus);
        assert_eq!((tools.flags,tools.reading),(flags,old));
        tools.apply(PRESET_CALM,&mut focus);tools.apply(REVIEW_APPLY,&mut focus);
        assert_eq!(tools.reading,CALM);assert_eq!(focus,Some(4));
    }
    #[test]
    fn enlarged_preset_groups_display_all_current_and_candidate_bits_without_mutation(){
        use super::super::{Manager,HIGH_CONTRAST,font};
        for (w,h) in [(640u16,480u16),(1280,800)] {
            let mut raw=[0u8;64];raw[..4].copy_from_slice(b"IWM1");raw[4]=1;raw[12]=2;
            raw[8..10].copy_from_slice(&w.to_le_bytes());raw[10..12].copy_from_slice(&h.to_le_bytes());
            for (at,x,y) in [(16,45u16,75u16),(32,240,150)]{
                for (off,v) in [(0,x),(2,y),(4,320u16),(6,240u16)]{raw[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}
                raw[at+8]=1;
            }
            let mut m=Manager::new(&raw).unwrap();m.open_settings();m.settings=Some(super::super::SettingsPage::Accessibility);
            for code in [LARGE_LABELS,GUIDES,160,161] {m.access_tools.apply(code,&mut m.launcher_focus);}
            let before=(m.access_tools.flags,m.access_tools.reading,m.frame.windows);
            for (profile,base,reading) in [(LOCATE_PROFILE,PROFILES,false),(PRESET_CHROME,READING_TOOLS,true)] {
                m.access_tools.apply(base,&mut m.launcher_focus);m.access_tools.apply(profile,&mut m.launcher_focus);
                for group in 0..3u8{
                    let (heading,items)=checkpoint_group(group+if reading{3}else{0});
                    let label=if reading{READING_HOME[2].2}else{PRESETS[0].2};
                    let page=[b'1'+group,b'/',b'3'];
                    let mut fields=vec![(42,256,304,label),(42,233,236,heading),(286,233,60,&page[..])];
                    let old=if reading{before.1}else{before.0};
                    let next=if reading{reading_preset_mask(profile)}else{preset_mask(profile)};
                    for (i,&(name,is_reading,mask)) in items.iter().enumerate(){
                        assert_eq!(reading,is_reading);
                        let off=210-23*i as u16;
                        let label=if reading{compact_reading_name(mask)}else{name};
                        fields.push((42,off,176,label));
                        let status:&[u8]=match (old&mask!=0,next&mask!=0){
                            (false,false)=>b"OFF > OFF",(false,true)=>b"OFF > ON",(true,false)=>b"ON > OFF",(true,true)=>b"ON > ON",
                        };
                        fields.push((224,off,120,status));
                    }
                    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                        m.access=access;
                        for &(x,off,span,text) in &fields{
                            let scale=if text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
                            assert!((text.len()-1)*pitch+5*scale<=span);
                            for dy in 0..21usize{
                                let mut row=vec![0;w as usize];m.render_row(h-off+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                                for dx in 0..span {
                                    let (i,l)=(dx/pitch,dx%pitch);
                                    let lit=i<text.len()&&l<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-l/scale))!=0;
                                    assert_eq!(row[x+dx]==ink,lit,"{w} {text:?} {dx},{dy}");
                                }
                            }
                        }
                    }
                    assert_eq!((m.access_tools.flags,m.access_tools.reading,m.frame.windows),before);
                    m.access_tools.apply(REVIEW_NEXT,&mut m.launcher_focus);
                }
                m.access_tools.apply(BACK,&mut m.launcher_focus);
                assert_eq!((m.access_tools.flags,m.access_tools.reading,m.frame.windows),before);
            }
        }
    }
    #[test]
    fn redo_reading_review_restores_only_reading_mask_and_invalidates_on_new_change(){
        let mut tools=AccessTools::new();let mut focus=None;
        tools.apply(GUIDES,&mut focus);let flags=tools.flags;
        tools.apply(READING_TOOLS,&mut focus);tools.apply(PRESET_CHROME,&mut focus);tools.apply(REVIEW_APPLY,&mut focus);
        tools.apply(UNDO_READING,&mut focus);assert_eq!(tools.reading,0);assert_eq!(tools.reading_redo,Some(CHROME));
        assert!(matches!(tools.choices().unwrap()[6].1,Setting(REDO_READING)));
        tools.apply(REDO_READING,&mut focus);assert_eq!(tools.title(),b"READING REDO");assert_eq!(focus,Some(0));
        tools.apply(REVIEW_NEXT,&mut focus);tools.apply(161,&mut focus);assert_eq!(tools.reading,0);
        tools.apply(BACK,&mut focus);assert_eq!(focus,Some(6));assert!(tools.reading_redo.is_some());
        tools.apply(REDO_READING,&mut focus);tools.apply(REVIEW_APPLY,&mut focus);
        assert_eq!((tools.flags,tools.reading),(flags,CHROME));assert_eq!(tools.reading_undo,Some(0));assert!(tools.reading_redo.is_none());
        tools.apply(UNDO_READING,&mut focus);tools.apply(RESET_READING,&mut focus);assert!(tools.reading_redo.is_some());
        tools.apply(161,&mut focus);assert!(!tools.enabled(REDO_READING));
    }
    #[test]
    fn redo_preset_requires_review_and_explicit_apply_preserving_reading_flags(){
        let mut tools=AccessTools::new();let mut focus=None;
        tools.apply(GUIDES,&mut focus);tools.apply(161,&mut focus);
        let prior=tools.flags;let reading=tools.reading;
        tools.apply(PROFILES,&mut focus);tools.apply(LOCATE_PROFILE,&mut focus);tools.apply(REVIEW_APPLY,&mut focus);
        tools.apply(UNDO,&mut focus);assert_eq!(tools.flags,prior);assert_eq!(tools.redo,Some(LOCATE));
        assert!(matches!(tools.choices().unwrap()[3].1,Setting(REDO_PROFILE)));
        tools.apply(REDO_PROFILE,&mut focus);assert_eq!(tools.title(),b"PRESET REDO");assert_eq!(focus,Some(0));
        tools.apply(REVIEW_NEXT,&mut focus);tools.apply(GUIDES,&mut focus);assert_eq!(tools.flags,prior);
        tools.apply(BACK,&mut focus);assert_eq!(focus,Some(3));assert_eq!(tools.redo,Some(LOCATE));
        tools.apply(REDO_PROFILE,&mut focus);tools.apply(REVIEW_APPLY,&mut focus);
        assert_eq!((tools.flags,tools.reading),(LOCATE,reading));assert_eq!(tools.undo,Some(prior));assert!(tools.redo.is_none());
        tools.apply(UNDO,&mut focus);tools.apply(RESET_FOCUS,&mut focus);assert!(tools.redo.is_some());
        tools.apply(GUIDES,&mut focus);assert!(!tools.enabled(REDO_PROFILE));assert!(!tools.enabled(UNDO));
    }
    #[test]
    fn close_discards_review_and_manual_edits_cannot_be_erased_by_stale_undo(){
        let mut tools=AccessTools::new();let mut focus=None;
        tools.apply(PROFILES,&mut focus);tools.apply(KEYBOARD_PROFILE,&mut focus);
        tools.close();tools.apply(REVIEW_APPLY,&mut focus);
        assert_eq!(tools.flags,0);assert!(!tools.enabled(UNDO));
        tools.apply(PROFILES,&mut focus);tools.apply(KEYBOARD_PROFILE,&mut focus);
        tools.apply(REVIEW_APPLY,&mut focus);assert_eq!(tools.flags,KEYBOARD);
        tools.apply(RESET_POINTER,&mut focus); // no-op subgroup reset
        assert!(tools.enabled(UNDO));
        tools.apply(GUIDES,&mut focus);
        assert!(!tools.enabled(UNDO));tools.apply(UNDO,&mut focus);
        assert_eq!(tools.flags,KEYBOARD|flag(GUIDES));
    }
}
