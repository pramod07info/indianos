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
const XL: u8 = 143;
const HOTSPOT: u8 = 144;
const OUTLINE_FOCUS: u8 = 145;
const DOCK_FOCUS: u8 = 146;
const WINDOW_FOCUS: u8 = 147;
const LARGE_LABELS: u8 = 148;
const COOL_ACCENT: u8 = 149;
const AUTO_FOCUS: u8 = 150;

const POINTER_MASK: u16 = 0b00_0000_0011_1111;
const FOCUS_MASK: u16 = 0b111111000000;
const fn flag(code: u8) -> u16 { 1u16 << (code - LOCATOR) }
const LOCATE: u16 = flag(LOCATOR) | flag(ARROW) | flag(XL) | flag(HOTSPOT);
const KEYBOARD: u16 = flag(OUTLINE_FOCUS) | flag(DOCK_FOCUS) | flag(WINDOW_FOCUS) | flag(AUTO_FOCUS);
const READING: u16 = flag(LARGE_LABELS) | flag(COOL_ACCENT) | flag(OUTLINE_FOCUS);

const GROUPS: [LauncherChoice; 4] = [
    ((32, 251, 316, 32), Setting(POINTER), b"POINTER AIDS", b""),
    ((32, 214, 316, 32), Setting(FOCUS), b"FOCUS AND LABELS", b""),
    ((32, 177, 316, 32), Setting(PROFILES), b"SESSION PRESETS", b""),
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

const PRESETS: [LauncherChoice; 5] = [
    ((32,251,316,32),Setting(LOCATE_PROFILE),b"POINTER VISIBILITY",b"POINTER VISIBLE ON"),
    ((32,214,316,32),Setting(KEYBOARD_PROFILE),b"KEYBOARD FOCUS",b"KEYBOARD FOCUS ON"),
    ((32,177,316,32),Setting(READING_PROFILE),b"READING LABELS",b"READING LABELS ON"),
    ((32,141,316,32),Setting(UNDO),b"UNDO LAST PRESET",b""),
    ((32,104,316,32),Setting(BACK),b"BACK",b""),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page { Base, Tools, Pointer, Focus, Presets }

#[derive(Clone, Copy, Debug)]
pub(super) struct AccessTools { page: Page, flags: u16, undo: Option<u16> }

impl AccessTools {
    pub(super) const fn new() -> Self { Self { page: Page::Base, flags: 0, undo: None } }
    pub(super) fn close(&mut self) { self.page = Page::Base; }
    pub(super) fn choices(self) -> Option<&'static [LauncherChoice]> {
        Some(match self.page {
            Page::Base => return None,
            Page::Tools => &GROUPS[..],
            Page::Pointer => &POINTERS[..],
            Page::Focus => &FOCUSES[..],
            Page::Presets => &PRESETS[..],
        })
    }
    pub(super) const fn title(self) -> &'static [u8] {
        match self.page {
            Page::Base => b"ACCESSIBILITY",
            Page::Tools => b"ACCESS TOOLS",
            Page::Pointer => b"POINTER AIDS",
            Page::Focus => b"FOCUS AND LABELS",
            Page::Presets => b"SESSION PRESETS",
        }
    }
    pub(super) fn pointer_page(self) -> bool { self.page == Page::Pointer }
    pub(super) fn tools_page(self) -> bool { self.page == Page::Tools }
    pub(super) fn count(self) -> u32 { self.flags.count_ones() }
    pub(super) fn cool(self) -> bool { self.active(COOL_ACCENT) }
    pub(super) fn dock_focus(self) -> bool { self.active(DOCK_FOCUS) }
    pub(super) fn window_focus(self) -> bool { self.active(WINDOW_FOCUS) }
    pub(super) fn large_labels(self) -> bool { self.active(LARGE_LABELS) }
    pub(super) fn outline_focus(self) -> bool { self.active(OUTLINE_FOCUS) }
    pub(super) fn enabled(self, code: u8) -> bool { code != UNDO || self.undo.is_some() }
    pub(super) fn active(self, code: u8) -> bool {
        match code {
            LOCATOR..=AUTO_FOCUS => self.flags & flag(code) != 0,
            LOCATE_PROFILE => self.flags == LOCATE,
            KEYBOARD_PROFILE => self.flags == KEYBOARD,
            READING_PROFILE => self.flags == READING,
            _ => false,
        }
    }
    fn first(self) -> Option<usize> { self.active(AUTO_FOCUS).then_some(0) }
    pub(super) fn apply(&mut self, code: u8, focus: &mut Option<usize>) {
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
                    Page::Tools => (Page::Base, Some(7)),
                    Page::Base => (Page::Base, None),
                };
                self.page = page;
                *focus = cursor;
            }
            RESET_POINTER | RESET_FOCUS => {
                self.flags &= !if code == RESET_POINTER { POINTER_MASK } else { FOCUS_MASK };
                self.undo = None;
            }
            LOCATE_PROFILE | KEYBOARD_PROFILE | READING_PROFILE => {
                let next = match code {
                    LOCATE_PROFILE => LOCATE, KEYBOARD_PROFILE => KEYBOARD, _ => READING,
                };
                if self.flags != next {
                    self.undo = Some(self.flags);
                    self.flags = next;
                }
            }
            UNDO => { if let Some(previous) = self.undo.take() { self.flags = previous; } }
            LOCATOR..=AUTO_FOCUS => {
                self.flags ^= flag(code);
                if self.active(ARROW) && self.active(TARGET) {
                    self.flags &= !flag(if code == ARROW { TARGET } else { ARROW });
                }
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
        model.apply(READING_PROFILE,&mut focus);
        model.apply(READING_PROFILE,&mut focus);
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
