//! Live layout status with the compositor's existing window actions.
use super::{tile_layout, LauncherAction, LauncherChoice, Manager, SceneRow, SettingsPage};

pub(super) const DISPLAY_ENTRY_INDEX: usize = 4;
pub(super) const DISPLAY_ENTRY: LauncherChoice = (
    (140, 104, 100, 32),
    LauncherAction::Settings(SettingsPage::LayoutGuide),
    b"GUIDE", b"",
);
pub(super) const ACTIONS: &[LauncherChoice] = &[
    ((32,197,316,28), LauncherAction::WindowLayout, b"TILE WINDOWS", b"RESTORE WINDOW POSITIONS"),
    ((32,164,316,28), LauncherAction::CenterWindow, b"CENTER ACTIVE WINDOW", b""),
    ((32,131,316,28), LauncherAction::ShowTerminal, b"SHOW TERMINAL", b""),
    ((32,98,316,28), LauncherAction::Settings(SettingsPage::Display), b"BACK TO DISPLAY", b""),
];

fn status(manager: &Manager, slot: usize) -> &'static [u8] {
    if manager.frame.windows[slot].minimized { b"MINIMIZED" }
    else if usize::from(manager.frame.front) == slot + 1 { b"ACTIVE" }
    else { b"VISIBLE" }
}

fn layout(manager: &Manager) -> &'static [u8] {
    if manager.floating.is_some() { b"WINDOWS TILED" }
    else if tile_layout(&manager.frame).is_some() { b"TILING AVAILABLE" }
    else { b"TILING NEEDS MORE SPACE" }
}

pub(super) fn draw(row: &mut SceneRow<'_>, height: i32, manager: &Manager, ink: u32) {
    if !(height - 252..height - 202).contains(&row.y) { return; }
    row.text(42, height - 252, b"FILES", ink);
    row.text(150, height - 252, status(manager, 0), ink);
    row.text(42, height - 234, b"TERMINAL", ink);
    row.text(150, height - 234, status(manager, 1), ink);
    row.text(42, height - 216, layout(manager), ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn desktop(width: u16) -> Manager {
        let mut raw = [0u8; 64];
        raw[..4].copy_from_slice(b"IWM1");
        raw[4..8].copy_from_slice(&1u32.to_le_bytes());
        raw[8..10].copy_from_slice(&width.to_le_bytes());
        raw[10..12].copy_from_slice(&480u16.to_le_bytes());
        raw[12] = 1;
        for (at, x, y) in [(16,45u16,75u16),(32,300,170)] {
            for (offset,value) in [(0,x),(2,y),(4,320u16),(6,240u16)] {
                raw[at+offset..at+offset+2].copy_from_slice(&value.to_le_bytes());
            }
            raw[at+8] = 1;
        }
        Manager::new(&raw).unwrap()
    }

    fn open(manager: &mut Manager) {
        manager.open_settings();
        manager.activate_launcher_choice(1);
        manager.advance_launcher_focus(true);
        manager.advance_launcher_focus(true);
        assert_eq!(manager.launcher_focus, Some(DISPLAY_ENTRY_INDEX));
        manager.activate_launcher_choice(DISPLAY_ENTRY_INDEX);
        assert!(manager.settings == Some(SettingsPage::LayoutGuide));
        assert_eq!(manager.launcher_focus, None);
    }

    #[test]
    fn wide_guide_tiles_restores_and_returns_focus() {
        let mut manager = desktop(1280);
        open(&mut manager);
        let original = manager.frame.windows;
        assert_eq!(layout(&manager), b"TILING AVAILABLE");
        manager.activate_launcher_choice(0);
        assert_eq!(layout(&manager), b"WINDOWS TILED");
        assert!(!manager.launcher_choice_enabled(LauncherAction::CenterWindow));
        manager.activate_launcher_choice(0);
        assert_eq!(manager.frame.windows, original);
        manager.activate_launcher_choice(3);
        assert!(manager.settings == Some(SettingsPage::Display));
        assert_eq!(manager.launcher_focus, Some(DISPLAY_ENTRY_INDEX));
    }

    #[test]
    fn compact_guide_skips_unavailable_tiling_and_reports_terminal_restore() {
        let mut manager = desktop(640);
        manager.minimize_terminal();
        assert_eq!(status(&manager, 0), b"ACTIVE");
        assert_eq!(status(&manager, 1), b"MINIMIZED");
        open(&mut manager);
        assert_eq!(layout(&manager), b"TILING NEEDS MORE SPACE");
        manager.advance_launcher_focus(false);
        assert_eq!(manager.launcher_focus, Some(1));
        manager.activate_launcher_choice(0);
        assert!(manager.floating.is_none());
        manager.activate_launcher_choice(2);
        assert_eq!(status(&manager, 0), b"VISIBLE");
        assert_eq!(status(&manager, 1), b"ACTIVE");
        assert!(manager.settings == Some(SettingsPage::LayoutGuide));
    }
    #[test]
    fn pointer_routes_guide_tools_and_back_to_distinct_regions() {
        fn click(manager: &mut Manager, x: u16, y: u16) {
            let [xl, xh] = x.to_le_bytes();
            let [yl, yh] = y.to_le_bytes();
            for button in [3, 2] {
                assert!(manager.control(&[b'M', xl, xh, yl, yh, button]).is_some());
            }
        }
        let mut manager = desktop(640);
        manager.open_settings();
        manager.activate_launcher_choice(1);
        click(&mut manager, 190, 390);
        assert!(manager.settings == Some(SettingsPage::LayoutGuide));
        click(&mut manager, 100, 396);
        assert!(manager.settings == Some(SettingsPage::Display));
        click(&mut manager, 295, 390);
        assert!(manager.settings == Some(SettingsPage::DisplayTools(super::super::display_tools::Page::Home)));
        click(&mut manager, 100, 396);
        assert!(manager.settings == Some(SettingsPage::Display));
        click(&mut manager, 100, 390);
        assert!(manager.settings == Some(SettingsPage::Home));
        // Reject any overlapping visible button rectangles, not just sample points.
        for (i, (a, _, _, _)) in super::super::SETTINGS_DISPLAY.iter().enumerate() {
            for (b, _, _, _) in &super::super::SETTINGS_DISPLAY[i+1..] {
                let overlap = a.0 < b.0+b.2 && b.0 < a.0+a.2
                    && a.1-a.3 < b.1 && b.1-b.3 < a.1;
                assert!(!overlap, "display choices overlap: {a:?} {b:?}");
            }
        }
    }
}
