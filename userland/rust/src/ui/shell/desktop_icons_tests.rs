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

#[test]
fn native_utility_icons_are_distinct_in_hub_and_indexed_results() {
    use super::super::{DesktopFrame, Manager, WindowFrame, HIGH_CONTRAST};
    let glyphs = [
        (SettingsPage::Calculator, CommandTarget::Calculator, Icon::Calculator, b"calc".as_slice(),
            214, [0x000,0x3fc,0x204,0x2f4,0x204,0x3fc,0x294,0x204,0x294,0x204,0x3fc,0x000]),
        (SettingsPage::Converter, CommandTarget::Converter, Icon::Converter, b"radix".as_slice(),
            164, [0x000,0x080,0x100,0x7fc,0x100,0x080,0x010,0x008,0x3fe,0x008,0x010,0x000]),
        (SettingsPage::Capacity, CommandTarget::Capacity, Icon::DataSize, b"capacity".as_slice(),
            114, [0x000,0x01e,0x012,0x01e,0x0fe,0x082,0x0fe,0x000,0x7fe,0x402,0x7fe,0x000]),
    ];
    let masks = [0x00ff0000, 0x0000ff00, 0x000000ff];
    for (width,height) in [(640u16,480u16),(1280,800)] {
        let frame = DesktopFrame {
            width,height,front:1,launcher:false,
            windows:[
                WindowFrame{x:45,y:75,width:338,height:294,minimized:false},
                WindowFrame{x:width-340,y:height-359,width:338,height:294,minimized:false},
            ],
            pointer_x:width-8,pointer_y:height/2,
        };
        for (mode,ink,bg) in [(0,0x263550,0xd7e0ff),(HIGH_CONTRAST,0xffffff,0x161c24)] {
            let mut m=Manager::new(&frame.wire()).unwrap();
            m.access=mode;
            m.control(b"Ka").unwrap();m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
            assert!(m.settings==Some(SettingsPage::Utilities));
            let check=|m:&Manager,x:usize,top:u16,pattern:[u16;12]| {
                let mut row=vec![0;usize::from(width)];
                for (dy,bits) in pattern.into_iter().enumerate() {
                    m.render_row(top+dy as u16,&mut row,masks,|_,_,_|Some(())).unwrap();
                    for (dx,pixel) in row[x..x+12].iter().copied().enumerate() {
                        assert_eq!(pixel,if bits&(1<<dx)!=0 {ink}else{bg},"{width}x{height} icon ({x},{top}) pixel ({dx},{dy})");
                    }
                }
            };
            for &(page,target,icon,_,bottom,pattern) in &glyphs {
                assert_eq!(settings(page),icon);
                assert_eq!(choice(LauncherAction::Settings(page),None),Some(icon));
                assert_eq!(choice(LauncherAction::CommandSlot(0),Some(target)),Some(icon));
                assert_eq!(choice(LauncherAction::RecentSlot(0),Some(target)),Some(icon));
                check(&m,328,height-bottom+6,pattern);
            }
            m.control(b"Ka").unwrap();
            for &(_,target,_,query,_,pattern) in &glyphs {
                m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
                for &key in b"commands"{m.control(&[b'Q',key]).unwrap();}
                m.control(b"K\n").unwrap();
                for &key in query{m.control(&[b'Q',key]).unwrap();}
                assert_eq!(m.command_palette().unwrap().single().unwrap().target,target);
                check(&m,268,height-222+8,pattern);
                m.control(b"Ka").unwrap();
            }
            assert_eq!(m.frame.windows,frame.windows);
            assert_eq!(m.front(),1);assert!(!m.open_notes);
        }
    }
}
