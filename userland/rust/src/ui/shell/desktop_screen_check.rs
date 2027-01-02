//! Read-only screen samples via the stock PID4 Settings renderer.
use super::{LauncherAction, LauncherChoice, Manager, SceneRow, SettingsPage,
    HIGH_CONTRAST, STRONG_FOCUS};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pattern { Tones, Labels, Focus,
    #[cfg(not(feature="slint-about"))] Colors,
    #[cfg(not(feature="slint-about"))] Geometry,
    #[cfg(not(feature="slint-about"))] Pixels,
    #[cfg(not(feature="slint-about"))] Ends,
}

impl Pattern {
    pub(super) const fn index(self) -> usize {
        match self { Self::Tones => 0, Self::Labels => 1, Self::Focus => 2,
            #[cfg(not(feature="slint-about"))] Self::Colors => 4,
            #[cfg(not(feature="slint-about"))] Self::Geometry => 5,
            #[cfg(not(feature="slint-about"))] Self::Pixels => 6,
            #[cfg(not(feature="slint-about"))] Self::Ends => 7,
        }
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
    #[cfg(feature="slint-about")]
    ((32,100,316,28), LauncherAction::Settings(SettingsPage::Display), b"BACK TO DISPLAY", b""),
    #[cfg(not(feature="slint-about"))]
    ((32,100,76,28), LauncherAction::Settings(SettingsPage::Display), b"BACK", b""),
    #[cfg(not(feature="slint-about"))]
    ((116,100,84,28), LauncherAction::Settings(SettingsPage::ScreenCheck(Pattern::Colors)), b"RGB", b"RGB"),
    #[cfg(not(feature="slint-about"))]
    ((204,100,72,28), LauncherAction::Settings(SettingsPage::ScreenCheck(Pattern::Geometry)), b"GRID", b"GRID"),
    #[cfg(not(feature="slint-about"))]
    ((288,285,60,22), LauncherAction::Settings(SettingsPage::ScreenCheck(Pattern::Pixels)), b"PIX", b"PIX"),
    #[cfg(not(feature="slint-about"))]
    ((280,100,68,28), LauncherAction::Settings(SettingsPage::ScreenCheck(Pattern::Ends)), b"ENDS", b"ENDS"),
];

const GRAYS: [u32; 6] = [0, 32, 80, 144, 208, 255];

// Enlarge the descriptive labels without scaling any diagnostic sample.
fn caption(row:&mut SceneRow<'_>,y:i32,text:&[u8],ink:u32,large:bool){
    #[cfg(not(feature="slint-about"))]
    if large { super::dock_quick::fitted_label(row,42,y,304,text,true,ink);return; }
    #[cfg(feature="slint-about")] let _=large;
    row.text(42,y,text,ink);
}


// The caller has already admitted the exact diagnostic scanline. Clip the
// full 256-level ramp once, then write one physical pixel per level.
#[cfg(not(feature="slint-about"))]
fn ramp(row: &mut SceneRow<'_>, color: impl Fn(u32)->u32) {
    if let Some(pixels)=row.pixels.get_mut(42..) {
        for (value, pixel) in pixels.iter_mut().take(256).enumerate() {
            *pixel=color(value as u32);
        }
    }
}

pub(super) fn draw(row: &mut SceneRow<'_>, h: i32, pattern: Pattern, manager: &Manager,
    [ink, title, button, white]: [u32; 4], rgb: impl Fn(u32, u32, u32) -> u32) {
    #[cfg(not(feature="slint-about"))] let large=manager.access_tools.large_labels();
    #[cfg(feature="slint-about")] let large=false;
    match pattern {
        Pattern::Tones => {
            caption(row,h-252,b"SIX TONE STEPS",ink,large);
            for (i, level) in GRAYS.into_iter().enumerate() {
                let x = 42 + 50*i as i32;
                row.fill(x,h-227,45,37,ink);
                row.fill(x+1,h-226,43,35,rgb(level,level,level));
            }
            caption(row,h-if large{181}else{176},b"DARK TO LIGHT",ink,large);
            #[cfg(not(feature="slint-about"))]
            if (h-159..h-145).contains(&row.y) {
                // One framebuffer pixel per integer level: no interpolation,
                // theme conversion, or scale-dependent rounding.
                ramp(row,|value|rgb(value,value,value));
            }
        }
        #[cfg(not(feature="slint-about"))]
        Pattern::Colors => {
            caption(row,h-252,b"SIX COLOR CHANNELS",ink,large);
            for (i,(r,g,b)) in [(255,0,0),(0,255,0),(0,0,255),(0,255,255),(255,0,255),(255,255,0)].into_iter().enumerate() {
                let x=42+50*i as i32;
                row.fill(x,h-227,45,37,ink);
                row.fill(x+1,h-226,43,35,rgb(r,g,b));
            }
            caption(row,h-if large{181}else{176},b"R G B C M Y",ink,large);
            // Three independent full 8-bit primary ramps. The unlit
            // channels must stay exactly zero even under another RGB mask.
            if (h-159..h-144).contains(&row.y) {
                let channel=(row.y-(h-159))/5;
                ramp(row,|value|match channel{0=>rgb(value,0,0),1=>rgb(0,value,0),_=>rgb(0,0,value)});
            }
        }
        #[cfg(not(feature="slint-about"))]
        Pattern::Geometry => {
            caption(row,h-252,b"ONE PIXEL GRID",ink,large);
            let black=rgb(0,0,0);let white=rgb(255,255,255);
            // Fixed framebuffer pixels, independent of theme and reading aids.
            row.fill(42,h-227,294,38,black);
            // The black rectangle is already painted. Each scanline
            // emits only the visible white runs, not 190 off-row rectangles
            // and redundant black writes. Geometry remains physical pixels.
            if (h-225..h-191).contains(&row.y) {
                for i in (0..92).step_by(2) {
                    row.fill(44+i,row.y,1,1,white);
                }
                if (row.y-(h-225))%2==0 {
                    row.fill(144,row.y,92,1,white);
                }
            }
            if (h-224..h-192).contains(&row.y) {
                let parity=((row.y-(h-224))/4)%2;
                for x in (parity..8).step_by(2) {
                    row.fill(244+x*4,row.y,4,1,white);
                }
            }
            caption(row,h-if large{181}else{176},b"VERT HORIZ CHECKER",ink,large);
        }
        #[cfg(not(feature="slint-about"))]
        Pattern::Pixels => {
            caption(row,h-252,b"COLOR PIXEL ALIGNMENT",ink,large);
            if (h-227..h-189).contains(&row.y) {
                row.fill(42,row.y,294,1,rgb(0,0,0));
                let dy=(row.y-(h-227)) as usize;
                for (start,step,colors) in [(42,1,[rgb(255,0,0),rgb(0,255,0),rgb(0,0,255)]),
                                             (192,2,[rgb(0,255,255),rgb(255,0,255),rgb(255,255,0)])]{
                    if let Some(pixels)=row.pixels.get_mut(start..){
                        for (x,pixel) in pixels.iter_mut().take(144).enumerate(){
                            let phase=if step==2{dy/2}else{0};
                            *pixel=colors[(x/step+phase)%3];
                        }
                    }
                }
            }
            caption(row,h-if large{181}else{176},b"RGB 1PX CMY 2PX",ink,large);
        }
        #[cfg(not(feature="slint-about"))]
        Pattern::Ends => {
            // Test the hardest-to-distinguish framebuffer values rather
            // than adjusting contrast or claiming physical panel calibration.
            for (caption,top,levels) in [
                (b"NEAR BLACK 0 TO 16".as_slice(),h-252,[0,1,2,4,8,16]),
                (b"NEAR WHITE 239 TO 255".as_slice(),h-200,[239,247,251,253,254,255]),
            ] {
                self::caption(row,top-if large{2}else{0},caption,ink,large);
                for (i,level) in levels.into_iter().enumerate(){
                    let x=42+50*i as i32;
                    row.fill(x,top+20,45,29,ink);
                    row.fill(x+1,top+21,43,27,rgb(level,level,level));
                }
            }
        }
        Pattern::Labels => {
            #[cfg(not(feature="slint-about"))]
            if manager.access_tools.large_labels() {
                // Same bounded glyph renderer and active shell colors as
                // native controls. Short samples fit at full 3x scale.
                caption(row,h-252,b"LARGE LABEL SAMPLE",ink,true);
                row.fill(42,h-226,294,27,title);
                super::desktop_accessibility_extra::label(row,53,h-223,272,b"PANEL ABC 123",ink);
                row.fill(42,h-191,294,27,button);
                super::desktop_accessibility_extra::label(row,53,h-188,272,b"BUTTON ABC 123",white);
                return;
            }
            row.text(42,h-252,b"READ IN CURRENT THEME",ink);
            row.fill(42,h-226,294,27,title);
            row.text(53,h-220,b"PANEL LABEL 012345",ink);
            row.fill(42,h-191,294,27,button);
            row.text(53,h-185,b"BUTTON LABEL ABCXYZ",white);
        }
        Pattern::Focus => {
            caption(row,h-252,b"TAB TO CHECK FOCUS",ink,large);
            caption(row,h-230,if manager.access & HIGH_CONTRAST != 0 {
                b"HIGH CONTRAST ON"
            } else { b"HIGH CONTRAST OFF" },ink,large);
            let cue: &[u8] = if manager.access_tools.outline_focus() { b"FOCUS OUTLINE" }
                else if manager.access_tools.large_labels() { b"FOCUS UNDERLINE" }
                else if manager.access & STRONG_FOCUS != 0 { b"STRONG FOCUS BAND" }
                else { b"STANDARD FOCUS BAND" };
            caption(row,h-208,cue,ink,large);
            caption(row,h-184,b"NO SETTINGS ARE CHANGED",ink,large);
            #[cfg(not(feature="slint-about"))]
            {
                // Announce the actual keyboard target, not the hover or
                // current diagnostic. The choice table is the same one used
                // by launcher focus and activation, so this cannot drift.
                let focused=manager.launcher_focus.and_then(|i|ACTIONS.get(i))
                    .map_or(b"NONE".as_slice(),|choice|choice.2);
                let mut text=[0;22];
                text[..10].copy_from_slice(b"KEY FOCUS ");
                let n=focused.len().min(12);
                text[10..10+n].copy_from_slice(&focused[..n]);
                caption(row,h-160,&text[..10+n],ink,large);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop(width: u16) -> Manager { desktop_at(width,480) }
    fn desktop_at(width: u16, height: u16) -> Manager {
        let mut raw = [0u8;64];
        raw[..4].copy_from_slice(b"IWM1");
        raw[4..8].copy_from_slice(&1u32.to_le_bytes());
        raw[8..10].copy_from_slice(&width.to_le_bytes());
        raw[10..12].copy_from_slice(&height.to_le_bytes());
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

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn native_color_and_geometry_patterns_are_exact_and_read_only() {
        for width in [640,1280] {
            let mut manager=desktop(width);
            let windows=manager.frame.windows;
            let access=manager.access;
            keys(&mut manager,b"ag\t\t\n\x10\x10\x10\n");
            // Same order: Tones, Labels, Focus, Back, Colors, Grid.
            keys(&mut manager,b"\t\t\t\t\n");
            assert!(manager.settings==Some(SettingsPage::ScreenCheck(Pattern::Colors)));
            let mut pixels=[0u32;1280];
            manager.render_row(260,&mut pixels[..width as usize],[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
            for (i,c) in [0xff0000,0x00ff00,0x0000ff,0x00ffff,0xff00ff,0xffff00].into_iter().enumerate() {
                assert_eq!(pixels[56+i*50],c);
            }
            // Alternate framebuffer masks must change packing, not nominal channels.
            manager.render_row(260,&mut pixels[..width as usize],[0xff,0xff00,0xff0000],|_,_,_|Some(())).unwrap();
            for (i,c) in [0x0000ff,0x00ff00,0xff0000,0xffff00,0xff00ff,0x00ffff].into_iter().enumerate() {
                assert_eq!(pixels[56+i*50],c);
            }
            manager.access|=HIGH_CONTRAST;
            manager.render_row(260,&mut pixels[..width as usize],[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
            for (i,c) in [0xff0000,0x00ff00,0x0000ff,0x00ffff,0xff00ff,0xffff00].into_iter().enumerate() {
                assert_eq!(pixels[56+i*50],c);
            }
            manager.access=access;
            keys(&mut manager,b"\t\n");
            assert!(manager.settings==Some(SettingsPage::ScreenCheck(Pattern::Geometry)));
            for y in [255,256] {
                manager.render_row(y,&mut pixels[..width as usize],[0xff,0xff00,0xff0000],|_,_,_|Some(())).unwrap();
                assert_eq!(&pixels[44..48],&[0xffffff,0,0xffffff,0]);
                assert_eq!(pixels[160],if y==255{0xffffff}else{0});
                assert_eq!(pixels[244],if y==255{0}else{0xffffff});
                assert_eq!(pixels[248],0);
            }
            // Pointer returns to Display, as native action geometry specifies.
            for b in [3,2] {
                assert!(manager.control(&[b'M',100,0,134,1,b]).is_some()); // y390
            }
            assert!(manager.settings==Some(SettingsPage::Display));
            assert_eq!(manager.launcher_focus,Some(DISPLAY_ENTRY_INDEX));
            assert_eq!(manager.frame.windows,windows);
            assert_eq!(manager.access,access);
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn scanline_grid_matches_independent_pixel_predicate_for_entire_rectangle(){
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop_at(w,h);m.open_settings();
            m.settings=Some(SettingsPage::ScreenCheck(Pattern::Geometry));
            let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
            for access in [0,HIGH_CONTRAST]{
                m.access=access;
                for mask in [[0xff0000,0xff00,0xff],[0xff,0xff00,0xff0000]]{
                    for y in h-227..h-189 {
                        let mut pixels=vec![0;w as usize];m.render_row(y,&mut pixels,mask,|_,_,_|Some(())).unwrap();
                        let yy=i32::from(y)-i32::from(h);
                        for x in 42..336usize {
                            let vertical=(44..136).contains(&x)&&(-225..-191).contains(&yy)&&(x-44)%2==0;
                            let horizontal=(144..236).contains(&x)&&(-225..-191).contains(&yy)&&(yy+225)%2==0;
                            let checker=(244..276).contains(&x)&&(-224..-192).contains(&yy)&&((x-244)/4+(yy+224)as usize/4)%2==0;
                            assert_eq!(pixels[x],if vertical||horizontal||checker{0xffffff}else{0},"{w} {access} {x} {yy}");
                        }
                    }
                }
            }
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn clipped_ramp_matches_independent_reference_and_preserves_neighbor_pixels(){
        let sentinel=0xdeadbeefu32;
        for width in [0,1,41,42,43,97,297,298,299,640,1280]{
            for channel in 0..4{
                let color=|value:u32|match channel{0=>value<<16,1=>value<<8,2=>value,_=>value*0x010101};
                let mut actual=vec![sentinel;width];
                ramp(&mut SceneRow{pixels:&mut actual,y:5},color);
                let expected:Vec<_>=(0..width).map(|x|if (42..298).contains(&x){color((x-42) as u32)}else{sentinel}).collect();
                assert_eq!(actual,expected,"width {width} channel {channel}");
            }
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn native_gradients_preserve_all_256_levels_and_channel_packing(){
        for (width,height) in [(640u16,480u16),(1280,800)] {
            let mut m=desktop_at(width,height);let windows=m.frame.windows;
            keys(&mut m,b"ag\t\t\n\x10\x10\x10\n");
            assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Tones)));
            let check=|m:&Manager,colors:bool|{
                for masks in [[0xff0000,0xff00,0xff],[0xff,0xff00,0xff0000]] {
                    for channel in 0..if colors{3}else{1}{
                        let mut pixels=vec![0;usize::from(width)];
                        m.render_row(height-157+5*channel as u16,&mut pixels,masks,|_,_,_|Some(())).unwrap();
                        for v in 0..256usize {
                            let expected=if colors{(masks[channel]/255)*v as u32}else{v as u32*0x010101};
                            assert_eq!(pixels[42+v],expected,"channel {channel}, level {v}, viewport {width}");
                        }
                    }
                }
            };
            check(&m,false);
            m.access=HIGH_CONTRAST;check(&m,false);
            keys(&mut m,b"\t\t\t\t\n");
            assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Colors)));
            check(&m,true);m.access=0;check(&m,true);
            assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
        }
    }

    // Replay externally specified QEMU acceptance tap centers at both
    // resolutions, independently of the menu geometry tables.
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn acceptance_pointer_routes_screen_checks_guide_tools_at_both_sizes() {
        use super::super::display_tools::Page;
        for (width,height) in [(640,480),(1280,800)] {
            let mut m=desktop_at(width,height);
            let windows=m.frame.windows;
            let front=m.front();
            let access=m.access;
            keys(&mut m,b"ag\t\t\n\x10\x10\x10\n");
            assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Tones)));
            for (x,bottom,page) in [
                (190,86,SettingsPage::ScreenCheck(Pattern::Colors)),
                (240,86,SettingsPage::ScreenCheck(Pattern::Geometry)),
                (295,86,SettingsPage::ScreenCheck(Pattern::Ends)),
                (100,86,SettingsPage::Display),
                (190,88,SettingsPage::LayoutGuide),
                (100,84,SettingsPage::Display),
                (295,88,SettingsPage::DisplayTools(Page::Home)),
                (270,111,SettingsPage::DisplayTools(Page::Overlap)),
                (150,94,SettingsPage::DisplayTools(Page::Home)),
            ] {
                let [xl,xh]=u16::to_le_bytes(x);
                let [yl,yh]=u16::to_le_bytes(height-bottom);
                for button in [3,2] { assert!(m.control(&[b'M',xl,xh,yl,yh,button]).is_some()); }
                assert!(m.settings==Some(page),"wrong route at {width}x{height}, tap {x},{bottom}");
                assert_eq!(m.frame.windows,windows);
                assert_eq!(m.front(),front);
                assert_eq!(m.access,access);
            }
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn labels_follow_actual_reading_preference_at_both_sizes_without_setting_changes(){
        for (width,height) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop_at(width,height);
            let windows=m.frame.windows;
            keys(&mut m,b"ag\t\t\n\x10\x10\x10\n\t\n");
            assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Labels)));
            let check=|m:&Manager,top:i32,text:&[u8],ink:u32,large:bool|{
                let rows=if large{21}else{14};
                // Test actual rasterized text against an independently
                // built glyph mask at the appropriate 2x/3x scale.
                let scale=if large{3}else{2};
                for dy in 0..rows{
                    let mut actual=vec![0;usize::from(width)];
                    m.render_row((top+dy) as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                    for (i,&ch) in text.iter().enumerate(){
                        let bits=super::super::font::glyph(ch)[(dy/scale) as usize];
                        for dx in 0..6*scale{
                            let expected=dx<5*scale&&(bits&(1<<(4-dx/scale)))!=0;
                            let x=53+i*6*scale as usize+dx as usize;
                            assert_eq!(actual[x]==ink,expected,"pixel {x},{dy} at {width}x{height}");
                        }
                    }
                }
            };
            let h=i32::from(height);
            check(&m,h-220,b"PANEL LABEL 012345",0x263550,false);
            check(&m,h-185,b"BUTTON LABEL ABCXYZ",0xffffff,false);
            // Same reading flag used by the native accessibility control.
            m.access_tools.apply(148,&mut m.launcher_focus);
            assert!(m.access_tools.large_labels());
            for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                m.access=access;
                check(&m,h-223,b"PANEL ABC 123",ink,true);
                check(&m,h-188,b"BUTTON ABC 123",0xffffff,true);
                assert_eq!(m.access,access);
                assert!(m.access_tools.large_labels());
                assert_eq!(m.frame.windows,windows);
                assert_eq!(m.front(),1);
            }
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn diagnostic_focus_caption_tracks_each_actual_target_without_activation(){
        use super::super::{font,desktop_accessibility_extra::LARGE_LABELS};
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop_at(w,h);let windows=m.frame.windows;let front=m.front();
            m.open_settings();m.settings=Some(SettingsPage::ScreenCheck(Pattern::Focus));
            let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
            for large in [false,true]{
                if large{m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);}
                for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                    m.access=access;m.launcher_focus=None;
                    for (slot,label) in [b"NONE".as_slice(),b"TONES",b"LABELS",b"FOCUS",b"BACK",b"RGB",b"GRID",b"PIX",b"ENDS"].into_iter().enumerate(){
                        if slot>0{keys(&mut m,b"\t");assert_eq!(m.launcher_focus,Some(slot-1));}
                        let mut text=b"KEY FOCUS ".to_vec();text.extend_from_slice(label);
                        let scale=if large{3}else{2};
                        for dy in 0..7*scale{
                            let mut row=vec![0;usize::from(w)];
                            m.render_row(h-160+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                            for dx in 0..304{
                                let i=dx/(6*scale);let x=dx%(6*scale);
                                let lit=i<text.len()&&x<5*scale&&font::glyph(text[i])[dy/scale]&(1<<(4-x/scale))!=0;
                                assert_eq!(row[42+dx]==ink,lit,"{w} {label:?} {dy} {dx}");
                            }
                        }
                        assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Focus)));
                        assert_eq!(m.access,access);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);
                    }
                }
            }
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn enlarged_diagnostic_captions_keep_exact_samples_and_full_labels(){
        use super::super::{font,desktop_accessibility_extra::LARGE_LABELS};
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop_at(w,h);let old=m.frame.windows;let active=m.front();m.open_settings();
            let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
            m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);
            for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                m.access=access;
                for (pattern,labels) in [
                    (Pattern::Tones,vec![(252,b"SIX TONE STEPS".as_slice()),(181,b"DARK TO LIGHT")]),
                    (Pattern::Colors,vec![(252,b"SIX COLOR CHANNELS".as_slice()),(181,b"R G B C M Y")]),
                    (Pattern::Geometry,vec![(252,b"ONE PIXEL GRID".as_slice()),(181,b"VERT HORIZ CHECKER")]),
                    (Pattern::Ends,vec![(254,b"NEAR BLACK 0 TO 16".as_slice()),(202,b"NEAR WHITE 239 TO 255")]),
                    (Pattern::Labels,vec![(252,b"LARGE LABEL SAMPLE".as_slice())]),
                    (Pattern::Focus,vec![(252,b"TAB TO CHECK FOCUS".as_slice()),(230,if access==0{b"HIGH CONTRAST OFF"}else{b"HIGH CONTRAST ON"}),
                         (208,b"FOCUS UNDERLINE"),(184,b"NO SETTINGS ARE CHANGED")]),
                ]{
                    m.settings=Some(SettingsPage::ScreenCheck(pattern));
                    for (off,text) in labels{
                        let span=304;let scale=if text.len()*18<=span{3}else{2};
                        let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
                        assert!((text.len()-1)*pitch+5*scale<=span);
                        for dy in 0..21{
                            let mut row=vec![0;w as usize];m.render_row(h-off+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                            for dx in 0..span{
                                let (i,l)=(dx/pitch,dx%pitch);
                                let lit=i<text.len()&&l<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-l/scale))!=0;
                                assert_eq!(row[42+dx]==ink,lit,"{w} {text:?} {dx},{dy}");
                            }
                        }
                    }
                    let mut row=vec![0;w as usize];
                    if matches!(pattern,Pattern::Tones|Pattern::Colors){
                        m.render_row(h-157,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                        for v in 0..256 {assert_eq!(row[42+v],if pattern==Pattern::Tones{v as u32*0x010101}else{(v as u32)<<16});}
                    }
                    if pattern==Pattern::Ends{
                        for (off,levels) in [(225,[0,1,2,4,8,16]),(173,[239,247,251,253,254,255])]{
                            m.render_row(h-off,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                            for (i,v) in levels.into_iter().enumerate(){assert_eq!(row[43+50*i],v*0x010101);}
                        }
                    }
                    assert_eq!(m.access,access);assert!(m.access_tools.large_labels());assert_eq!(m.frame.windows,old);assert_eq!(m.front(),active);
                }
            }
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn diagnostic_title_stays_exact_with_new_pixel_control(){
        use super::super::font;
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop_at(w,h);m.open_settings();
            m.settings=Some(SettingsPage::ScreenCheck(Pattern::Tones));m.launcher_focus=Some(0);
            let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
            let title=b"SCREEN CHECK";
            for dy in 0..14{
                let mut row=vec![0;usize::from(w)];
                m.render_row(h-281+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                for dx in 0..252{
                    let i=dx/12;let bit=dx%12;
                    let lit=i<title.len()&&bit<10&&font::glyph(title[i])[dy/2]&(1<<(4-bit/2))!=0;
                    assert_eq!(row[36+dx]==0x263550,lit,"{w} title {dx},{dy}");
                }
                let label=b"PIX";
                for dx in 0..36{
                    let lit=dx%12<10&&font::glyph(label[dx/12])[dy/2]&(1<<(4-dx%12/2))!=0;
                    assert_eq!(row[298+dx]==0x263550,lit,"{w} pixel control {dx},{dy}");
                }
            }
            m.activate_launcher_choice(Pattern::Pixels.index());
            assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Pixels)));
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn channel_pixel_patterns_match_every_sample_and_both_color_masks(){
        use super::super::desktop_accessibility_extra::LARGE_LABELS;
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop_at(w,h);let windows=m.frame.windows;let front=m.front();
            m.open_settings();m.settings=Some(SettingsPage::ScreenCheck(Pattern::Pixels));
            for large in [false,true]{
                if large{m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);}
                for access in [0,HIGH_CONTRAST]{
                    m.access=access;
                    for (masks,primary,secondary) in [
                        ([0xff0000,0xff00,0xff],[0xff0000,0xff00,0xff],[0x00ffff,0xff00ff,0xffff00]),
                        ([0xff,0xff00,0xff0000],[0xff,0xff00,0xff0000],[0xffff00,0xff00ff,0x00ffff]),
                    ]{
                        for dy in 0..38{
                            let mut row=vec![0;usize::from(w)];
                            m.render_row(h-227+dy as u16,&mut row,masks,|_,_,_|Some(())).unwrap();
                            for x in 0..144{
                                assert_eq!(row[42+x],primary[x%3]);
                                assert_eq!(row[192+x],secondary[(x/2+dy/2)%3]);
                            }
                            assert_eq!(&row[186..192],&[0;6]);
                        }
                    }
                    assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);assert_eq!(m.access,access);
                }
            }
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn near_endpoint_steps_are_exact_read_only_and_reachable(){
        // Every visible label fits even with the reading aid's 2x fallback.
        for &((_,_,width,_),_,label,_) in ACTIONS {
            assert!(label.len() as i32*12<=i32::from(width)-20);
        }
        for (width,height) in [(640u16,480u16),(1280,800)] {
            let mut m=desktop_at(width,height);
            let original=m.frame.windows;
            keys(&mut m,b"ag\t\t\n\x10\x10\x10\n");
            // Reverse from Tones to the new last choice.
            keys(&mut m,b"\x10\n");
            assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Ends)));
            assert_eq!(m.launcher_focus,Some(7));
            for access in [0,HIGH_CONTRAST] {
                m.access=access;
                for masks in [[0xff0000,0xff00,0xff],[0xff,0xff00,0xff0000]] {
                    for (offset,levels) in [(225,[0,1,2,4,8,16]),(173,[239,247,251,253,254,255])] {
                        let mut row=vec![0;usize::from(width)];
                        m.render_row(height-offset,&mut row,masks,|_,_,_|Some(())).unwrap();
                        for (i,level) in levels.into_iter().enumerate(){
                            assert_eq!(row[43+i*50..86+i*50],[level*0x010101;43]);
                        }
                    }
                }
                assert_eq!(m.frame.windows,original);assert_eq!(m.access,access);
            }
            let click=|m:&mut Manager,x:u16,y:u16|{
                let [xl,xh]=x.to_le_bytes();let [yl,yh]=y.to_le_bytes();
                for b in [3,2]{assert!(m.control(&[b'M',xl,xh,yl,yh,b]).is_some());}
            };
            click(&mut m,240,height-86);
            assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Geometry)));
            click(&mut m,295,height-86);
            assert!(m.settings==Some(SettingsPage::ScreenCheck(Pattern::Ends)));
            click(&mut m,100,height-86);
            assert!(m.settings==Some(SettingsPage::Display));
            assert_eq!(m.launcher_focus,Some(DISPLAY_ENTRY_INDEX));
            assert_eq!(m.frame.windows,original);
        }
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
