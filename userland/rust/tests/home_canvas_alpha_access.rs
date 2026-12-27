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

#[cfg(not(feature="slint-about"))]
#[path = "../../../rust/kernel_core/src/font5x7.rs"]
mod preset_review_font;

#[cfg(not(feature="slint-about"))]
#[test]
fn native_preset_review_exact_values_and_safe_keyboard_confirmation(){
    for (width,height) in VIEWPORTS{
        for contrast in [false,true]{
            let mut m=desktop(width,height);
            let pointer=|m:&mut Manager,x:u16,y:u16,down:bool|{
                m.control(&[b'M',x as u8,(x>>8) as u8,y as u8,(y>>8) as u8,2|u8::from(down)]).unwrap();
            };
            let click=|m:&mut Manager,x:u16,bottom:u16|{
                pointer(m,x,height-bottom,true);pointer(m,x,height-bottom,false);
                pointer(m,width-30,100,false);
            };
            let ink=if contrast{0xffffff}else{0x263550};
            let text=|m:&Manager,x:usize,bottom:u16,label:&[u8],count:usize|{
                for dy in 0..14u16{
                    let pixels=row(m,height-bottom+dy,0x554433);
                    for dx in 0..count{
                        let i=dx/12;let inside=dx%12;
                        let on=i<label.len()&&inside<10&&preset_review_font::glyph(label[i])[usize::from(dy/2)]&(1<<(4-inside/2))!=0;
                        assert_eq!(pixels[x+dx]==ink,on,"{width}x{height} wrong preset review pixels at {dx}:{dy}, {label:?}");
                    }
                }
            };
            click(&mut m,460,25);click(&mut m,115,237);
            if contrast{click(&mut m,115,163);}
            click(&mut m,275,274);click(&mut m,110,200);
            click(&mut m,110,242); // Outline.
            click(&mut m,110,118); // Cool accent.
            click(&mut m,72,55);click(&mut m,110,163); // Presets.
            let before=m.wire();
            click(&mut m,110,237);
            text(&m,36,281,b"PRESET REVIEW",252);
            text(&m,42,249,b"POINTER VISIBILITY",276);
            text(&m,42,229,b"POINTER MARKS",240);
            text(&m,286,229,b"1/3",36);
            text(&m,224,205,b"OFF > ON",108);
            text(&m,224,185,b"OFF > OFF",108);
            key(&mut m,ENTER); // Cancel is the initial focused action, not Apply.
            text(&m,36,281,b"SESSION PRESETS",252);
            assert_eq!(&m.wire()[16..48],&before[16..48]);
            assert_eq!(m.front(),2);
            click(&mut m,110,237);key(&mut m,TAB);key(&mut m,TAB);key(&mut m,ENTER); // Next.
            text(&m,42,229,b"POINTER AND FOCUS",240);
            text(&m,224,165,b"ON > OFF",108);
            key(&mut m,ENTER); // Next again.
            text(&m,42,229,b"FOCUS AND LABELS",240);
            text(&m,224,165,b"ON > OFF",108);
            key(&mut m,TAB);key(&mut m,ENTER); // Apply explicitly.
            text(&m,36,281,b"SESSION PRESETS",252);
            assert_eq!(m.front(),2);
            assert_eq!(&m.wire()[16..48],&before[16..48]);
            click(&mut m,110,127); // Undo the exact preceding preset changes.
            click(&mut m,110,91);click(&mut m,110,200); // Focus labels page.
            // The active buttons have white ink. Require both exact restored
            // labels, instead of treating any changed pixel as evidence.
            for (bottom,label) in [(248u16,b"OUTLINE ON".as_slice()),(124,b"COOL ACCENT ON")] {
                for dy in 0..14u16 {
                    let pixels=row(&m,height-bottom+dy,0x554433);
                    for dx in 0..216 {
                        let i=dx/12;let inside=dx%12;
                        let on=i<label.len()&&inside<10&&preset_review_font::glyph(label[i])[usize::from(dy/2)]&(1<<(4-inside/2))!=0;
                        assert_eq!(pixels[42+dx]==0xffffff,on,"restored aid label {label:?} at {dx}:{dy}");
                    }
                }
            }
            let mut chrome=vec![0;usize::from(width)];
            m.render_row(4,&mut chrome,RGB,|_,_,_|Some(())).unwrap();
            assert_eq!(chrome[usize::from(width-6)],if contrast{0x0a0c12}else{0xf7f9ff});
        }
    }
}
