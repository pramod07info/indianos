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
    #[cfg(feature="slint-about")]
    ((32,131,316,28), LauncherAction::ShowTerminal, b"SHOW TERMINAL", b""),
    #[cfg(not(feature="slint-about"))]
    ((32,131,153,28), LauncherAction::ShowTerminal, b"SHOW TERM", b""),
    #[cfg(not(feature="slint-about"))]
    ((195,98,153,28), LauncherAction::Settings(SettingsPage::LayoutDetails), b"DETAILS", b""),
    #[cfg(not(feature="slint-about"))]
    ((195,131,153,28), LauncherAction::Settings(SettingsPage::LayoutGaps), b"EDGE GAPS", b""),
    #[cfg(not(feature="slint-about"))]
    ((32,98,153,28), LauncherAction::Settings(SettingsPage::Display), b"BACK", b""),
    #[cfg(feature="slint-about")]
    ((32,98,316,28), LauncherAction::Settings(SettingsPage::Display), b"BACK TO DISPLAY", b""),
];

pub(super) const DETAIL_ENTRY_INDEX:usize=3;
pub(super) const GAP_ENTRY_INDEX:usize=4;
pub(super) fn returning_from_gaps(from:Option<SettingsPage>,to:SettingsPage)->bool{
    #[cfg(not(feature="slint-about"))]
    {from==Some(SettingsPage::LayoutGaps)&&to==SettingsPage::LayoutGuide}
    #[cfg(feature="slint-about")]
    {let _=(from,to);false}
}
#[cfg(not(feature="slint-about"))]
pub(super) const GAP_ACTIONS:&[LauncherChoice]=&[
    ((32,98,153,28),LauncherAction::Settings(SettingsPage::LayoutGuide),b"BACK",b""),
    ((195,98,153,28),LauncherAction::OpenOrganizer,b"ARRANGE",b""),
];

pub(super) fn returning_from_details(from:Option<SettingsPage>,to:SettingsPage)->bool{
    #[cfg(not(feature="slint-about"))]
    {from==Some(SettingsPage::LayoutDetails)&&to==SettingsPage::LayoutGuide}
    #[cfg(feature="slint-about")]
    {let _=(from,to);false}
}
#[cfg(not(feature="slint-about"))]
pub(super) const ARRANGE_ENTRY_INDEX:usize=2;
#[cfg(not(feature="slint-about"))]
pub(super) const DETAIL_ACTIONS:&[LauncherChoice]=&[
    ((32,140,153,28),LauncherAction::ShowFiles,b"SHOW FILES",b""),
    ((195,140,153,28),LauncherAction::ShowTerminal,b"SHOW TERM",b""),
    ((195,98,153,28),LauncherAction::OpenOrganizer,b"ARRANGE",b""),
    ((32,98,153,28),LauncherAction::Settings(SettingsPage::LayoutGuide),b"BACK",b""),
];

#[cfg(not(feature="slint-about"))]
fn position(x:u16,y:u16)->([u8;15],usize){
    let mut text=[0;15];
    text[..2].copy_from_slice(b"X ");
    let mut n=2+super::bare_decimal(x,&mut text[2..]);
    text[n..n+3].copy_from_slice(b" Y ");n+=3;
    n+=super::bare_decimal(y,&mut text[n..]);
    (text,n)
}

// Compact bounded axis pairs keep all four live values readable even
// with enlarged labels and the unchanged native control hit rectangles.
#[cfg(not(feature="slint-about"))]
fn compact_pair(a:u8,x:u16,b:u8,y:u16)->([u8;13],usize){
    let mut out=[b' ';13];out[0]=a;
    let mut n=1+super::bare_decimal(x,&mut out[1..]);
    n+=1;out[n]=b;n+=1;n+=super::bare_decimal(y,&mut out[n..]);
    (out,n)
}
#[cfg(not(feature="slint-about"))]
fn large_window_row(row:&mut SceneRow<'_>,top:i32,m:&Manager,slot:usize,ink:u32){
    use super::dock_quick::fitted_label;
    fitted_label(row,42,top,144,if slot==0{b"FILES"}else{b"TERMINAL"},true,ink);
    fitted_label(row,190,top,156,status(m,slot),true,ink);
}
#[cfg(not(feature="slint-about"))]
fn large_pair(row:&mut SceneRow<'_>,top:i32,left:(u8,u16,u8,u16),right:(u8,u16,u8,u16),ink:u32){
    use super::dock_quick::fitted_label;
    for (x,span,(a,v,b,w)) in [(42,144,left),(190,156,right)]{
        let (text,n)=compact_pair(a,v,b,w);fitted_label(row,x,top,span,&text[..n],true,ink);
    }
}

#[cfg(not(feature="slint-about"))]
pub(super) fn draw_details(row:&mut SceneRow<'_>,h:i32,manager:&Manager,ink:u32){
    if manager.access_tools.large_labels(){
        if (h-262..h-155).contains(&row.y){
            for (slot,w) in manager.frame.windows.iter().enumerate(){
                let top=h-262+slot as i32*46;
                large_window_row(row,top,manager,slot,ink);
                large_pair(row,top+23,(b'X',w.x,b'Y',w.y),(b'W',w.width,b'H',w.height),ink);
            }
        }
        return;
    }
    if !(h-252..h-154).contains(&row.y){return;}
    for (slot,app) in [b"FILES".as_slice(),b"TERMINAL"].into_iter().enumerate(){
        let w=manager.frame.windows[slot];
        let top=h-252+slot as i32*50;
        row.text(42,top,app,ink);
        row.text(150,top,status(manager,slot),ink);
        let (pos,len)=position(w.x,w.y);
        row.text(42,top+16,&pos[..len],ink);
        let (dimensions,len)=super::resolution_label(w.width,w.height);
        row.text(42,top+32,b"SIZE",ink);
        row.text(102,top+32,&dimensions[..len],ink);
    }
}

#[cfg(not(feature="slint-about"))]
fn edge_gaps(frame:&super::DesktopFrame,slot:usize)->Option<[u16;4]>{
    let w=frame.windows.get(slot)?;
    let right=frame.width.checked_sub(w.x)?.checked_sub(w.width)?;
    let top=w.y.checked_sub(48)?;
    let bottom=frame.height.checked_sub(42)?.checked_sub(w.y)?.checked_sub(w.height)?;
    Some([w.x,right,top,bottom])
}
#[cfg(not(feature="slint-about"))]
pub(super) fn draw_gaps(row:&mut SceneRow<'_>,h:i32,m:&Manager,ink:u32){
    if m.access_tools.large_labels(){
        use super::dock_quick::fitted_label;
        if (h-262..h-149).contains(&row.y){
            for slot in 0..2{
                let top=h-262+slot as i32*46;
                large_window_row(row,top,m,slot,ink);
                if let Some([l,r,t,b])=edge_gaps(&m.frame,slot){
                    large_pair(row,top+23,(b'L',l,b'R',r),(b'T',t,b'B',b),ink);
                }else{fitted_label(row,42,top+23,304,b"BOUNDS UNAVAILABLE",true,ink);}
            }
            fitted_label(row,42,h-170,304,b"DISTANCES IN PX",true,ink);
        }
        return;
    }
    if !(h-252..h-154).contains(&row.y){return;}
    for (slot,app) in [b"FILES".as_slice(),b"TERMINAL"].into_iter().enumerate(){
        let top=h-252+slot as i32*50;
        row.text(42,top,app,ink);row.text(150,top,status(m,slot),ink);
        if let Some(gaps)=edge_gaps(&m.frame,slot){
            for (i,(label,gap)) in [b"L ".as_slice(),b"R ",b"T ",b"B "].into_iter().zip(gaps).enumerate(){
                let mut caption=[0;10];caption[..2].copy_from_slice(label);
                let n=2+super::bare_decimal(gap,&mut caption[2..]);
                caption[n..n+3].copy_from_slice(b" PX");
                row.text(if i%2==0{42}else{195},top+16+16*(i/2) as i32,&caption[..n+3],ink);
            }
        }else{row.text(42,top+16,b"BOUNDS UNAVAILABLE",ink);}
    }
}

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
    #[cfg(not(feature="slint-about"))]
    if manager.access_tools.large_labels(){
        if (height-262..height-197).contains(&row.y){
            large_window_row(row,height-262,manager,0,ink);
            large_window_row(row,height-240,manager,1,ink);
            super::dock_quick::fitted_label(row,42,height-218,304,layout(manager),true,ink);
        }
        return;
    }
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
        manager.activate_launcher_choice(ACTIONS.len()-1);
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
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn enlarged_layout_live_geometry_and_gaps_have_complete_labels_and_safe_navigation(){
        use super::super::{desktop_accessibility_extra,font,HIGH_CONTRAST};
        for (width,height) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop(width);m.frame.height=height;m.minimize_terminal();
            let windows=m.frame.windows;let front=m.front();
            m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
            open(&mut m);
            let verify=|m:&mut Manager,fields:&[(usize,u16,usize,&[u8])]|{
                for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                    m.access=access;
                    for &(x,off,span,label) in fields{
                        let scale=if label.len()*18<=span{3}else{2};
                        let pitch=if label.len()*6*scale<=span{scale*6}else{scale*5+1};
                        assert!((label.len()-1)*pitch+5*scale<=span);
                        for dy in 0..21{
                            let mut actual=vec![0;width as usize];
                            m.render_row(height-off+dy as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                            for dx in 0..span{
                                let (i,local)=(dx/pitch,dx%pitch);
                                let lit=i<label.len()&&local<5*scale&&font::glyph(label[i])[dy/3]&(1<<(4-local/scale))!=0;
                                assert_eq!(actual[x+dx]==ink,lit,"{width} {label:?} {dx},{dy}");
                            }
                        }
                    }
                }
            };
            verify(&mut m,&[(42,262,144,b"FILES"),(190,262,156,b"ACTIVE"),(42,240,144,b"TERMINAL"),
                (190,240,156,b"MINIMIZED"),(42,218,304,if width==640{b"TILING NEEDS MORE SPACE"}else{b"TILING AVAILABLE"})]);
            // Keyboard reaches Details using the existing menu, and pointer
            // Back returns to the exact originating control.
            m.launcher_focus=Some(DETAIL_ENTRY_INDEX);m.control(b"K\n").unwrap();
            verify(&mut m,&[(42,262,144,b"FILES"),(190,262,156,b"ACTIVE"),(42,239,144,b"X45 Y75"),(190,239,156,b"W320 H240"),
                (42,216,144,b"TERMINAL"),(190,216,156,b"MINIMIZED"),(42,193,144,b"X300 Y170"),(190,193,156,b"W320 H240")]);
            let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
                for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
            click(&mut m,100,height-84);assert_eq!(m.launcher_focus,Some(DETAIL_ENTRY_INDEX));
            click(&mut m,270,height-117);
            let left=format!("L45 R{}",width-365);let right=format!("T27 B{}",height-357);
            let term_left=format!("L300 R{}",width-620);let term_right=format!("T122 B{}",height-452);
            verify(&mut m,&[(42,262,144,b"FILES"),(190,262,156,b"ACTIVE"),(42,239,144,left.as_bytes()),(190,239,156,right.as_bytes()),
                (42,216,144,b"TERMINAL"),(190,216,156,b"MINIMIZED"),(42,193,144,term_left.as_bytes()),(190,193,156,term_right.as_bytes()),
                (42,170,304,b"DISTANCES IN PX")]);
            // The guide remains read-only on return and the windows are unchanged.
            m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();assert_eq!(m.launcher_focus,Some(GAP_ENTRY_INDEX));
            assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),front);
        }
        let (pair,n)=compact_pair(b'X',u16::MAX,b'Y',u16::MAX);assert_eq!(&pair[..n],b"X65535 Y65535");
        assert!(n*11<=144);
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn details_show_actual_geometry_and_activate_existing_windows_without_leaving_guide(){
        for (width,height) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop(width);m.frame.height=height;
            m.minimize_terminal();let before=m.frame.windows;
            open(&mut m);
            m.activate_launcher_choice(DETAIL_ENTRY_INDEX);
            assert!(m.settings==Some(SettingsPage::LayoutDetails));
            for (access,ink) in [(0,0x263550),(super::super::HIGH_CONTRAST,0xffffff)]{
                m.access=access;
                for (x,offset,label,count) in [(42,252,b"FILES".as_slice(),108),(150,252,b"ACTIVE",108),
                    (42,236,b"X 45 Y 75",300),(102,220,b"320 X 240",240),(42,202,b"TERMINAL",108),
                    (150,202,b"MINIMIZED",108),(42,186,b"X 300 Y 170",300),(102,170,b"320 X 240",240)]{
                    for y in height-offset..height-offset+14{
                        let mut actual=vec![0;width as usize];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                        let mut expected=vec![0;width as usize];SceneRow{y:y as i32,pixels:&mut expected}.text(x as i32,(height-offset) as i32,label,ink);
                        assert!(actual[x..x+count].iter().zip(expected[x..x+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),"{label:?} at {width}x{height}");
                    }
                }
            }
            // Restore Terminal via pointer, then focus Files via keyboard.
            for down in [1,0]{
                let y=height-126;let [a,b]=250u16.to_le_bytes();let [c,d]=y.to_le_bytes();
                m.control(&[b'M',a,b,c,d,down]).unwrap();
            }
            assert_eq!(m.frame.front,2);assert!(!m.frame.windows[1].minimized);
            assert!(m.settings==Some(SettingsPage::LayoutDetails));
            m.launcher_focus=Some(1);m.control(b"K\x10").unwrap();m.control(b"K\n").unwrap();
            assert_eq!(m.frame.front,1);assert_eq!(m.frame.windows[0],before[0]);
            assert_eq!(m.frame.windows[1],super::super::WindowFrame{minimized:false,..before[1]});
            assert!(!m.open_notes);m.activate_launcher_choice(DETAIL_ACTIONS.len()-1);
            assert!(m.settings==Some(SettingsPage::LayoutGuide));assert_eq!(m.launcher_focus,Some(DETAIL_ENTRY_INDEX));
        }
        assert_eq!(&position(u16::MAX,u16::MAX).0,b"X 65535 Y 65535");
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn arrange_from_details_reuses_live_organizer_history_and_returns_to_same_view() {
        use super::super::{OrganizerPage,WindowOrganizer};
        for (width,height) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop(width);m.frame.height=height;
            m.frame.front=2;
            open(&mut m);m.activate_launcher_choice(DETAIL_ENTRY_INDEX);
            let before=m.frame.windows;let positions=WindowOrganizer::positions(&m.frame);
            // Open via physical pointer, with Terminal as the active target.
            for down in [3,2]{
                let [a,b]=270u16.to_le_bytes();let [c,d]=(height-84).to_le_bytes();
                m.control(&[b'M',a,b,c,d,down]).unwrap();
            }
            assert_eq!(m.organizer.page,Some(OrganizerPage::Home));
            assert_eq!(m.organizer.target,1);assert!(m.organizer.diagnostic_origin==Some(SettingsPage::LayoutDetails));
            assert_eq!(m.frame.windows,before);assert_eq!(m.frame.front,2);
            // Open Precision, move left by one pixel via existing policies.
            m.activate_launcher_choice(9);
            m.activate_launcher_choice(2);m.activate_launcher_choice(0);
            assert_eq!(m.frame.windows[1].x,before[1].x-1);
            assert_eq!(m.frame.windows[0],before[0]);assert_eq!(m.organizer.undo,Some(positions));
            m.activate_launcher_choice(super::super::ORGANIZER_PRECISION.len()-1);
            assert_eq!(m.organizer.page,Some(OrganizerPage::Home));
            // Home Back restores exactly this Details view and Arrange focus.
            m.launcher_focus=Some(8);m.control(b"K\n").unwrap();
            assert!(m.settings==Some(SettingsPage::LayoutDetails));assert_eq!(m.launcher_focus,Some(ARRANGE_ENTRY_INDEX));
            assert_eq!(m.frame.front,2);assert!(!m.open_notes);
            // Reopen by keyboard and confirm the ordinary history persists.
            m.control(b"K\n").unwrap();assert_eq!(m.organizer.undo,Some(positions));
            m.activate_launcher_choice(5);assert_eq!(m.organizer.page,Some(OrganizerPage::Memory));
            let undo=super::super::ORGANIZER_MEMORY.iter().position(|&(_,action,_,_)|
                matches!(action,LauncherAction::OrganizerAction(super::super::Organize::Undo))).unwrap();
            m.activate_launcher_choice(undo);
            assert_eq!(m.frame.windows,before);
            m.set_launcher(false);assert!(m.organizer.diagnostic_origin==None);
            m.open_organizer(true);assert!(m.organizer.diagnostic_origin==None);
            m.activate_launcher_choice(8);assert!(m.settings==Some(SettingsPage::Home));
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn diagnostics_open_existing_organizer_and_return_to_live_origin(){
        use super::super::{OrganizerPage,display_tools,WindowOrganizer};
        for (width,height) in [(640u16,480u16),(1280,800)]{
            for origin in [SettingsPage::LayoutGaps,SettingsPage::DisplayTools(display_tools::Page::OverlapDetails)]{
                let mut m=desktop(width);m.frame.height=height;m.frame.front=2;
                m.open_settings();m.settings=Some(origin);m.launcher_focus=Some(1);
                let before=m.frame.windows;let positions=WindowOrganizer::positions(&m.frame);
                // Enter opens but does not rearrange; existing precision
                // action commits a movement only on its own explicit input.
                m.control(b"K\n").unwrap();
                assert!(m.organizer.diagnostic_origin==Some(origin));
                assert_eq!(m.organizer.page,Some(OrganizerPage::Home));assert_eq!(m.frame.windows,before);
                m.activate_launcher_choice(9);m.activate_launcher_choice(2);m.activate_launcher_choice(0);
                assert_eq!(m.frame.windows[1].x,before[1].x-1);
                assert_eq!(m.organizer.undo,Some(positions));
                m.activate_launcher_choice(super::super::ORGANIZER_PRECISION.len()-1);
                m.activate_launcher_choice(8);
                assert!(m.settings==Some(origin));assert_eq!(m.launcher_focus,Some(1));assert_eq!(m.frame.front,2);
                m.control(b"K\n").unwrap();
                m.activate_launcher_choice(5);
                let undo=super::super::ORGANIZER_MEMORY.iter().position(|&(_,action,_,_)|
                    matches!(action,LauncherAction::OrganizerAction(super::super::Organize::Undo))).unwrap();
                m.activate_launcher_choice(undo);assert_eq!(m.frame.windows,before);
                m.set_launcher(false);assert!(m.organizer.diagnostic_origin==None);
                m.open_organizer(true);m.activate_launcher_choice(8);assert!(m.settings==Some(SettingsPage::Home));
            }
        }
    }

    #[cfg(not(feature="slint-about"))]
    #[test]
    fn edge_gaps_are_exact_read_only_and_return_focus_in_both_viewports(){
        for (width,height) in [(640u16,480u16),(1280,800)]{
            let mut m=desktop(width);m.frame.height=height;m.minimize_terminal();
            let original=m.frame.windows;let active=m.frame.front;
            open(&mut m);
            m.launcher_focus=Some(GAP_ENTRY_INDEX);m.control(b"K\n").unwrap();
            assert!(m.settings==Some(SettingsPage::LayoutGaps));
            assert_eq!(edge_gaps(&m.frame,0),Some([45,width-365,27,height-357]));
            assert_eq!(edge_gaps(&m.frame,1),Some([300,width-620,122,height-452]));
            for (access,ink) in [(0,0x263550),(super::super::HIGH_CONTRAST,0xffffff)]{
                m.access=access;
                for (slot,values) in [(0,[45,width-365,27,height-357]),(1,[300,width-620,122,height-452])]{
                    for (i,value) in values.into_iter().enumerate(){
                        let label=format!("{} {} PX",["L","R","T","B"][i],value);
                        let x=if i%2==0{42}else{195};
                        let top=height as i32-252+slot*50+16+16*(i/2) as i32;
                        for y in top..top+14{
                            let mut actual=vec![0;width as usize];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                            let mut expected=vec![0;width as usize];SceneRow{y,pixels:&mut expected}.text(x as i32,top,label.as_bytes(),ink);
                            assert!(actual[x..x+144].iter().zip(expected[x..x+144].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
                        }
                    }
                }
            }
            assert_eq!(m.frame.windows,original);assert_eq!(m.frame.front,active);
            let [a,b]=100u16.to_le_bytes();let [c,d]=(height-84).to_le_bytes();
            for down in [3,2]{m.control(&[b'M',a,b,c,d,down]).unwrap();}
            assert!(m.settings==Some(SettingsPage::LayoutGuide));assert_eq!(m.launcher_focus,Some(GAP_ENTRY_INDEX));
            // Tiled or edge-aligned windows report zeros at the corresponding boundary.
            let mut frame=m.frame;frame.windows[0].x=0;frame.windows[0].y=48;
            assert_eq!(edge_gaps(&frame,0),Some([0,width-320,0,height-330]));
            frame.windows[0].x=width-320;frame.windows[0].y=height-42-240;
            assert_eq!(edge_gaps(&frame,0),Some([width-320,0,height-330,0]));
            frame.windows[0].y=47;assert_eq!(edge_gaps(&frame,0),None);
            assert_eq!(edge_gaps(&frame,2),None);
        }
    }

}
