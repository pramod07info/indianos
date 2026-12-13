use super::*;

fn scan(icon: Icon, x: i32, y: i32, scanline: i32, width: usize) -> Vec<u32> {
    let mut out = vec![0; width];
    let mut row = SceneRow { y: scanline, pixels: &mut out };
    draw(&mut row, x, y, icon, 0x65bcf0);
    out
}

#[test]
fn clipped_scanlines_touch_only_pixels_inside_the_icon() {
    assert_eq!(scan(Icon::Files, 2, 4, 3, 16), vec![0; 16]);
    assert_eq!(scan(Icon::Files, 2, 4, 16, 16), vec![0; 16]);
    // Folder's top stroke is at local row 2, pixels 1 through 4.
    let hit = 0x65bcf0;
    assert_eq!(scan(Icon::Files, -3, 4, 6, 5), [hit, hit, 0, 0, 0]);
    assert_eq!(scan(Icon::Files, 2, 4, 6, 5), [0, 0, 0, hit, hit]);
}

#[test]
fn label_and_icon_keep_a_four_pixel_gap_and_tight_rows_stay_text_only() {
    assert_eq!(trailing(42, 10, 178), Some(166));
    assert_eq!(trailing(42, 10, 177), None);
    assert_eq!(trailing(42, 100, 490), Some(478));
    assert_eq!(trailing(42, 100, 489), None);
}

#[test]
fn identity_uses_typed_actions_not_text() {
    use session_panel::{Action, Power};
    assert_eq!(choice(LauncherAction::Focus(1), None), Some(Icon::Files));
    assert_eq!(choice(LauncherAction::Focus(2), None), Some(Icon::Terminal));
    assert_eq!(choice(LauncherAction::CommandSlot(0), None), None);
    assert_eq!(choice(LauncherAction::CommandSlot(0), Some(CommandTarget::Accessibility)),
        Some(Icon::Access));
    assert_eq!(choice(LauncherAction::Theme(super::super::ShellTheme::CrystalLight), None), None);
    assert_eq!(choice(LauncherAction::Session(Action::Select(Power::Off)), None), Some(Icon::Power));
    assert_eq!(quick(dock_quick::Action::Focus(2), true, false), Icon::Restore);
    assert_eq!(quick(dock_quick::Action::Focus(2), false, false), Icon::Terminal);
    assert_eq!(quick(dock_quick::Action::Tile, false, true), Icon::Restore);
}

#[test]
fn launcher_draws_distinct_app_icons_at_both_viewports_and_in_high_contrast() {
    use super::super::{DesktopFrame, Manager, WindowFrame, HIGH_CONTRAST};
    let masks = [0x00ff0000, 0x0000ff00, 0x000000ff];
    for (width, height) in [(640u16, 480u16), (1280, 800)] {
        let frame = DesktopFrame {
            width, height, front: 1, launcher: false,
            windows: [
                WindowFrame { x: 45, y: 75, width: 338, height: 294, minimized: false },
                WindowFrame { x: width - 340, y: height - 359, width: 338, height: 294, minimized: false },
            ],
            pointer_x: width / 2, pointer_y: height / 2,
        };
        let mut policy = Manager::new(&frame.wire()).unwrap();
        policy.control(b"Ka").unwrap();
        let mut line = vec![0; usize::from(width)];
        for (mode, ink, bg) in [(0, 0x263550, 0xd7e0ff), (HIGH_CONTRAST, 0xffffff, 0x161c24)] {
            policy.access = mode;
            for (offset, pattern) in [(177, 0x01e), (141, 0x7fe)] {
                policy.render_row(height - offset + 12, &mut line, masks, |_,_,_| Some(())).unwrap();
                for (i, &pixel) in line[328..340].iter().enumerate() {
                    assert_eq!(pixel, if pattern & (1 << i) != 0 { ink } else { bg });
                }
            }
        }
    }
}
