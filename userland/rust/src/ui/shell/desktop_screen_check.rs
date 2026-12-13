//! Read-only screen samples via the stock PID4 Settings renderer.
use super::{LauncherAction, LauncherChoice, Manager, SceneRow, SettingsPage,
    HIGH_CONTRAST, STRONG_FOCUS};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pattern { Tones, Labels, Focus }

impl Pattern {
    pub(super) const fn index(self) -> usize {
        match self { Self::Tones => 0, Self::Labels => 1, Self::Focus => 2 }
    }
}

pub(super) const DISPLAY_ENTRY_INDEX: usize = 3;
pub(super) const DISPLAY_ENTRY: LauncherChoice = (
    (195,141,153,32), LauncherAction::Settings(SettingsPage::ScreenCheck(Pattern::Tones)),
    b"SCREEN CHECK", b"",
);

pub(super) const ACTIONS: &[LauncherChoice] = &[
    ((32,138,100,28), LauncherAction::Settings(SettingsPage::ScreenCheck(Pattern::Tones)), b"TONES", b"TONES"),
    ((140,138,100,28), LauncherAction::Settings(SettingsPage::ScreenCheck(Pattern::Labels)), b"LABELS", b"LABELS"),
    ((248,138,100,28), LauncherAction::Settings(SettingsPage::ScreenCheck(Pattern::Focus)), b"FOCUS", b"FOCUS"),
    ((32,100,316,28), LauncherAction::Settings(SettingsPage::Display), b"BACK TO DISPLAY", b""),
];

const GRAYS: [u32; 6] = [0, 32, 80, 144, 208, 255];

pub(super) fn draw(row: &mut SceneRow<'_>, h: i32, pattern: Pattern, manager: &Manager,
    [ink, title, button, white]: [u32; 4], rgb: impl Fn(u32, u32, u32) -> u32) {
    match pattern {
        Pattern::Tones => {
            row.text(42,h-252,b"SIX TONE STEPS",ink);
            for (i, level) in GRAYS.into_iter().enumerate() {
                let x = 42 + 50*i as i32;
                row.fill(x,h-227,45,37,ink);
                row.fill(x+1,h-226,43,35,rgb(level,level,level));
            }
            row.text(42,h-176,b"DARK TO LIGHT",ink);
        }
        Pattern::Labels => {
            row.text(42,h-252,b"READ IN CURRENT THEME",ink);
            row.fill(42,h-226,294,27,title);
            row.text(53,h-220,b"PANEL LABEL 012345",ink);
            row.fill(42,h-191,294,27,button);
            row.text(53,h-185,b"BUTTON LABEL ABCXYZ",white);
        }
        Pattern::Focus => {
            row.text(42,h-252,b"TAB TO CHECK FOCUS",ink);
            row.text(42,h-230,if manager.access & HIGH_CONTRAST != 0 {
                b"HIGH CONTRAST ON"
            } else { b"HIGH CONTRAST OFF" },ink);
            let cue: &[u8] = if manager.access_tools.outline_focus() { b"FOCUS OUTLINE" }
                else if manager.access_tools.large_labels() { b"FOCUS UNDERLINE" }
                else if manager.access & STRONG_FOCUS != 0 { b"STRONG FOCUS BAND" }
                else { b"STANDARD FOCUS BAND" };
            row.text(42,h-208,cue,ink);
            row.text(42,h-184,b"NO SETTINGS ARE CHANGED",ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop(width: u16) -> Manager {
        let mut raw = [0u8;64];
        raw[..4].copy_from_slice(b"IWM1");
        raw[4..8].copy_from_slice(&1u32.to_le_bytes());
        raw[8..10].copy_from_slice(&width.to_le_bytes());
        raw[10..12].copy_from_slice(&480u16.to_le_bytes());
        raw[12] = 1;
        for (at,x,y) in [(16,45u16,75u16),(32,300,170)] {
            for (offset,value) in [(0,x),(2,y),(4,320u16),(6,240u16)] {
                raw[at+offset..at+offset+2].copy_from_slice(&value.to_le_bytes());
            }
            raw[at+8]=1;
        }
        Manager::new(&raw).unwrap()
    }
    fn keys(manager:&mut Manager, keys:&[u8]) {
        for &key in keys { assert!(manager.control(&[b'K',key]).is_some()); }
    }

    #[test]
    fn keyboard_enters_cycles_and_returns_without_changing_desktop() {
        let mut manager=desktop(1280);
        let windows=manager.frame.windows;
        let access=manager.access;
        keys(&mut manager,b"ag\t\t\n\x10\x10\x10\n");
        assert!(manager.settings==Some(SettingsPage::ScreenCheck(Pattern::Tones)));
        keys(&mut manager,b"\t\n");
        assert!(manager.settings==Some(SettingsPage::ScreenCheck(Pattern::Labels)));
        keys(&mut manager,b"\t\n");
        assert!(manager.settings==Some(SettingsPage::ScreenCheck(Pattern::Focus)));
        keys(&mut manager,b"\t\n");
        assert!(manager.settings==Some(SettingsPage::Display));
        assert_eq!(manager.launcher_focus,Some(DISPLAY_ENTRY_INDEX));
        keys(&mut manager,b"\na");
        assert!(!manager.frame.launcher);
        assert_eq!(manager.frame.windows,windows);
        assert_eq!(manager.access,access);
    }

    #[test]
    fn compact_pointer_routes_and_live_tones_follow_pixel_masks() {
        let mut manager=desktop(640);
        keys(&mut manager,b"ag\t\t\n");
        fn click(m:&mut Manager,x:u16,y:u16) {
            let [xl,xh]=x.to_le_bytes(); let [yl,yh]=y.to_le_bytes();
            for b in [3,2] { assert!(m.control(&[b'M',xl,xh,yl,yh,b]).is_some()); }
        }
        click(&mut manager,280,350);
        assert!(manager.settings==Some(SettingsPage::ScreenCheck(Pattern::Tones)));
        let mut pixels=[0u32;640];
        manager.render_row(260,&mut pixels,[0xff,0xff00,0xff0000],|_,_,_|Some(())).unwrap();
        for (i,gray) in GRAYS.into_iter().enumerate() {
            assert_eq!(pixels[56+i*50],gray*0x010101);
        }
        click(&mut manager,190,350);
        assert!(manager.settings==Some(SettingsPage::ScreenCheck(Pattern::Labels)));
        click(&mut manager,100,390);
        assert!(manager.settings==Some(SettingsPage::Display));
        assert_eq!(manager.launcher_focus,Some(DISPLAY_ENTRY_INDEX));
    }
}
