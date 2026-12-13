#[path = "../src/ui/shell/desktop_window.rs"]
mod policy;

use policy::Manager;

const VIEWPORTS: [(u16, u16); 2] = [(640, 480), (1280, 800)];
const RGB: [u32; 3] = [0xff0000, 0x00ff00, 0x0000ff];
const TAB: &[u8] = b"K\t";
const ENTER: &[u8] = b"K\n";
const UP: &[u8] = &[b'K', 0x10];
const DARK_BAND: u32 = 0x10131c;
const CONTRAST_ACCENT: u32 = 0xf79f3c;

fn desktop(width: u16, height: u16) -> Manager {
    let mut frame = [0u8; 64];
    frame[..4].copy_from_slice(b"IWM1");
    frame[4..8].copy_from_slice(&1u32.to_le_bytes());
    frame[8..10].copy_from_slice(&width.to_le_bytes());
    frame[10..12].copy_from_slice(&height.to_le_bytes());
    frame[12] = 2;
    for (at, x, y) in [(16, 45u16, 75u16), (32, 290, 170)] {
        for (offset, value) in [(0, x), (2, y), (4, 320), (6, 240)] {
            frame[at + offset..at + offset + 2].copy_from_slice(&value.to_le_bytes());
        }
        frame[at + 8] = 1;
    }
    frame[48..50].copy_from_slice(&(width - 30).to_le_bytes());
    frame[50..52].copy_from_slice(&100u16.to_le_bytes());
    Manager::new(&frame).expect("valid desktop boot frame")
}

fn key(m: &mut Manager, keys: &[u8]) {
    assert!(m.control(keys).is_some(), "unhandled input {keys:?}");
}

fn row(m: &Manager, y: u16, client_color: u32) -> Vec<u32> {
    let mut pixels = vec![0xdeadbeef; usize::from(m.dimensions().0)];
    m.render_row(y, &mut pixels, RGB, |_, _, row| {
        row.fill(client_color);
        Some(())
    })
    .expect("visible scene scanline");
    pixels
}

fn pixel(m: &Manager, x: usize, bottom: u16) -> u32 {
    row(m, m.dimensions().1 - bottom, 0x554433)[x]
}

fn assert_band(m: &Manager, bottom: u16, band: u16, cue: u32) {
    for x in [32, 200, 347] {
        for dy in 0..band {
            assert_eq!(pixel(m, x, bottom - dy), cue, "focus band x={x} dy={dy}");
        }
        for dy in band..band + 2 {
            assert_eq!(pixel(m, x, bottom - dy), DARK_BAND, "focus outline x={x} dy={dy}");
        }
    }
}

#[test]
fn keyboard_settings_returns_to_accessibility_and_apps_focus_stays_visible() {
    for (width, height) in VIEWPORTS {
        let mut m = desktop(width, height);
        key(&mut m, b"Ka");
        key(&mut m, b"Kg");
        assert_eq!((m.launcher_mode(), m.front()), (4, 2));
        key(&mut m, TAB);
        key(&mut m, ENTER);
        // High Contrast is the third choice in Accessibility.
        for _ in 0..3 {
            key(&mut m, TAB);
        }
        key(&mut m, ENTER);
        assert_band(&m, 177, 3, CONTRAST_ACCENT);
        key(&mut m, TAB);
        assert_ne!(pixel(&m, 200, 177), CONTRAST_ACCENT, "stale focus");
        key(&mut m, ENTER); // Strong Focus widens the band from 3px to 5px.
        assert_band(&m, 141, 5, CONTRAST_ACCENT);
        key(&mut m, TAB); // Flat Wallpaper
        key(&mut m, TAB); // Back
        key(&mut m, ENTER);
        assert_band(&m, 251, 5, CONTRAST_ACCENT);
        key(&mut m, UP); // Previous from Accessibility wraps to Close.
        key(&mut m, ENTER);
        assert_eq!((m.launcher_mode(), m.front()), (0, 2));
        key(&mut m, b"Ka");
        key(&mut m, TAB); // Files, not the already foreground Terminal.
        assert_band(&m, 177, 5, CONTRAST_ACCENT);
        key(&mut m, ENTER);
        assert_eq!((m.launcher_mode(), m.front()), (0, 1));
    }
}

#[test]
fn settings_contrast_ink_and_opaque_controls_cover_the_client() {
    for (width, height) in VIEWPORTS {
        let mut m = desktop(width, height);
        key(&mut m, b"Ka");
        key(&mut m, b"Kg");
        key(&mut m, TAB);
        key(&mut m, ENTER);
        for _ in 0..3 {
            key(&mut m, TAB);
        }
        key(&mut m, ENTER); // High Contrast
        let top = height - 177;
        // Confirm both an actual white text glyph and untouched button fill.
        let has_white_ink = (top + 9..top + 24).any(|y| {
            row(&m, y, 0xff0000)[42..140].contains(&0xffffff)
        });
        assert!(has_white_ink, "no high-contrast text at {width}x{height}");
        for y in top..top + 32 {
            let red = row(&m, y, 0xff0000);
            let blue = row(&m, y, 0x0000ff);
            assert_eq!(&red[32..348], &blue[32..348], "client leaks through active row {y}");
            assert_ne!(red[500], blue[500], "client probe must differ outside the overlay");
        }
        assert_eq!(pixel(&m, 300, 177 - 16), 0x1a3260);
    }
}
