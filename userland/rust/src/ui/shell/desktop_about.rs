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

pub(super) fn draw_support(row: &mut SceneRow<'_>, h: u16, ink: u32) {
    let h = i32::from(h);
    row.text(42, h - 247, b"FIND DESKTOP HELP", ink);
    row.text(42, h - 224, b"CHOOSE A TOPIC BELOW", ink);
}

pub(super) fn return_focus(from: SettingsPage, to: SettingsPage) -> Option<usize> {
    match (from, to) {
        (SettingsPage::About, SettingsPage::Home) => Some(HOME_INDEX),
        (SettingsPage::AboutScope, SettingsPage::About) => Some(SCOPE_ENTRY_INDEX),
        (SettingsPage::AboutSupport, SettingsPage::About) => Some(SUPPORT_ENTRY_INDEX),
        _ => None,
    }
}

pub(super) fn draw_overview(row: &mut SceneRow<'_>, w: u16, h: u16, ink: u32) {
    let (resolution, length) = resolution_label(w, h);
    let h = i32::from(h);
    for (offset, label) in [
        (249, &b"INDIANOS HOME CANVAS"[..]),
        (226, &b"NATIVE RUST DESKTOP"[..]),
        (203, &b"QEMU ALPHA SCOPE"[..]),
        (176, &b"DISPLAY"[..]),
    ] {
        row.text(42, h - offset, label, ink);
    }
    row.text(138, h - 176, &resolution[..length], ink);
}

pub(super) fn draw_scope(row: &mut SceneRow<'_>, h: u16, ink: u32) {
    let h = i32::from(h);
    for (offset, label) in [
        (249, &b"QEMU DESKTOP ALPHA"[..]),
        (226, &b"LAPTOPS NOT QUALIFIED"[..]),
        (203, &b"FILES IS READ ONLY"[..]),
        (180, &b"WORKSTATION AND SERVER"[..]),
        (157, &b"NOT IN THIS ALPHA"[..]),
    ] {
        row.text(42, h - offset, label, ink);
    }
}
