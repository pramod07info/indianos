//! Keyboard-first modal window selection. Does not mutate app state or
//! deliver client input. Manager applies only a confirmed existing app ID.
use super::{SceneRow, WindowFrame};

pub(super) const WIDTH: u16 = 432;
pub(super) const HEIGHT: u16 = 176;
const ROW_TOP: u16 = 48;
const ROW_PITCH: u16 = 42;
const ROW_HEIGHT: u16 = 34;
// A separate native header target allows pointer-only dismissal without
// clicking outside the modal or activating either client.
#[cfg(not(feature="slint-about"))]
const CANCEL_TARGET:usize=2;
#[cfg(not(feature="slint-about"))]
const CANCEL_LEFT:u16=324;
#[cfg(not(feature="slint-about"))]
const CANCEL_WIDTH:u16=96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Stay,
    Cancel,
    Activate(u8),
}

#[derive(Clone, Copy)]
pub(super) struct Switcher {
    selected: usize,
    pressed: Option<usize>,
    #[cfg(not(feature="slint-about"))]
    hovered: Option<usize>,
    #[cfg(not(feature="slint-about"))]
    access: Access,
}

#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,Default)]
struct Access{large:bool,outline:bool,strong:bool,hindi_titles:bool}
#[derive(Clone,Copy)]
struct Layout{height:u16,pitch:u16,row_height:u16,footer:u16}
const STANDARD:Layout=Layout{height:HEIGHT,pitch:ROW_PITCH,row_height:ROW_HEIGHT,footer:144};
#[cfg(not(feature="slint-about"))]
const LARGE:Layout=Layout{height:204,pitch:56,row_height:49,footer:176};
impl Layout{
    fn origin(self,width:u16,height:u16)->(u16,u16){
        (width.saturating_sub(WIDTH)/2,height.saturating_sub(self.height)/2)
    }
}
#[cfg(test)]
pub(super) fn origin(width:u16,height:u16)->(u16,u16){STANDARD.origin(width,height)}
fn row_hit(layout:Layout,left: u16, top: u16, x: u16, y: u16) -> Option<usize> {
    let x=x.checked_sub(left)?;
    let y=y.checked_sub(top)?;
    if !(12..WIDTH-12).contains(&x){return None;}
    let relative=y.checked_sub(ROW_TOP)?;
    let slot=relative/layout.pitch;
    (slot<2&&relative%layout.pitch<layout.row_height).then_some(slot as usize)
}

impl Switcher {
    pub(super) fn new(front: u8) -> Self {
        Self { selected: usize::from(front == 1), pressed: None, #[cfg(not(feature="slint-about"))] hovered:None, #[cfg(not(feature="slint-about"))] access:Access::default() }
    }

    // Preferences cannot change while this modal owns input. Capture the
    // layout once at open, so hit testing, painting and culling agree.
    #[cfg(not(feature="slint-about"))]
    pub(super) fn with_access(mut self,large:bool,outline:bool,strong:bool)->Self{
        self.access=Access{large,outline,strong,..self.access};self
    }
    #[cfg(not(feature="slint-about"))]
    pub(super) fn with_hindi_titles(mut self,enabled:bool)->Self{
        self.access.hindi_titles=enabled;self
    }
    fn layout(self)->Layout{
        #[cfg(not(feature="slint-about"))]
        if self.access.large{return LARGE;}
        STANDARD
    }
    pub(super) fn row_visible(self,width:u16,height:u16,y:u16)->bool{
        let l=self.layout();let (_,top)=l.origin(width,height);(top..top+l.height).contains(&y)
    }
    pub(super) fn key(&mut self, key: u8) -> Decision {
        self.pressed = None;
        #[cfg(not(feature="slint-about"))] {self.hovered=None;}
        match key {
            0 | b'a' => Decision::Cancel,
            b'\n' => Decision::Activate(self.selected as u8 + 1),
            b'\t' | 0x0e | 0x10 => { self.selected ^= 1; Decision::Stay }
            b'1' | b'2' => { self.selected = usize::from(key - b'1'); Decision::Stay }
            _ => Decision::Stay,
        }
    }

    pub(super) fn pointer(&mut self, size: (u16, u16), point: (u16, u16),
                          old: bool, down: bool, quarantine: bool) -> Decision {
        if quarantine {
            self.pressed = None;
            #[cfg(not(feature="slint-about"))] {self.hovered=None;}
            return Decision::Stay;
        }
        let layout=self.layout();
        let (left, top) = layout.origin(size.0, size.1);
        let (x, y) = point;
        let row = row_hit(layout,left, top, x, y);
        #[cfg(not(feature="slint-about"))]
        let row=if (left+CANCEL_LEFT..left+CANCEL_LEFT+CANCEL_WIDTH).contains(&x)
            && (top+8..top+32).contains(&y){Some(CANCEL_TARGET)}else{row};
        let inside = (left..left + WIDTH).contains(&x) && (top..top + layout.height).contains(&y);
        // A released pointer merely paints a cue. It does not select the
        // card or establish release authority; keyboard focus is separate.
        #[cfg(not(feature="slint-about"))]
        {self.hovered=if !old&&!down{row}else{None};}
        match (old, down) {
            (false, true) => {
                if !inside { return Decision::Cancel; }
                self.pressed = row;
                if let Some(index) = row.filter(|index|*index<2) { self.selected = index; }
            }
            (true, true) if row != self.pressed => { self.pressed = None; }
            (true, false) => {
                let pressed = self.pressed.take();
                if let Some(index) = pressed.filter(|_| pressed == row) {
                    #[cfg(not(feature="slint-about"))]
                    if index==CANCEL_TARGET{return Decision::Cancel;}
                    return Decision::Activate(index as u8 + 1);
                }
            }
            _ => (),
        }
        Decision::Stay
    }

    pub(super) fn render(self, row: &mut SceneRow<'_>, width: u16, height: u16,
                         front: u8, windows: [WindowFrame; 2],
                         [shell, title, border, dock, ink, selected, white, accent, dark]: [u32; 9]) {
        let layout=self.layout();
        let (left, top) = layout.origin(width,height);
        let (left, top) = (i32::from(left), i32::from(top));
        let (w, h) = (i32::from(WIDTH), i32::from(layout.height));
        row.fill(left, top, w, h, border);
        row.fill(left + 1, top + 1, w - 2, h - 2, shell);
        row.fill(left + 6, top + 6, w - 12, 28, title);
        #[cfg(not(feature="slint-about"))]
        if self.access.large{super::desktop_accessibility_extra::label(row,left+18,top+10,300,b"WINDOW SWITCHER",ink);}
        else{row.text(left+18,top+13,b"WINDOW SWITCHER",ink);}
        #[cfg(feature="slint-about")]
        row.text(left + 18, top + 13, b"WINDOW SWITCHER", ink);
        #[cfg(not(feature="slint-about"))]
        {
            let x=left+i32::from(CANCEL_LEFT);
            let cw=i32::from(CANCEL_WIDTH);
            row.fill(x,top+8,cw,24,border);
            row.fill(x+1,top+9,cw-2,22,selected);
            if self.pressed==Some(CANCEL_TARGET){
                row.fill(x+1,top+9,cw-2,2,accent);
                row.fill(x+1,top+29,cw-2,2,accent);
            }else if self.hovered==Some(CANCEL_TARGET){
                row.fill(x+cw-3,top+10,2,20,accent);
            }
            if self.access.large{
                super::desktop_accessibility_extra::label(row,x+8,top+10,cw-16,b"CANCEL",white);
            }else{row.text(x+12,top+13,b"CANCEL",white);}
        }
        for (i, name) in [b"1 FILES".as_slice(), b"2 TERMINAL"].into_iter().enumerate() {
            let y = top + i32::from(ROW_TOP) + i as i32 * i32::from(layout.pitch);
            let focus = i == self.selected;
            row.fill(left + 12, y, w - 24, i32::from(layout.row_height), if focus { selected } else { dock });
            if focus {
                let rows=i32::from(layout.row_height);
                #[cfg(feature="slint-about")]
                {row.fill(left+12,y,2,rows,dark);row.fill(left+14,y,2,rows,accent);}
                #[cfg(not(feature="slint-about"))]
                if self.access.outline{
                    row.fill(left+12,y,w-24,1,accent);row.fill(left+12,y+rows-2,w-24,2,accent);
                    row.fill(left+12,y+1,2,rows-3,dark);row.fill(left+13,y+1,1,rows-3,accent);
                    row.fill(left+w-14,y+1,2,rows-3,dark);row.fill(left+w-13,y+1,1,rows-3,accent);
                }else{
                    row.fill(left+12,y,2,rows,dark);
                    row.fill(left+14,y,if self.access.strong{5}else{2},rows,accent);
                }
            }
            #[cfg(not(feature="slint-about"))]
            if !focus&&self.hovered==Some(i){
                let rows=i32::from(layout.row_height);
                // An accent edge in the unused right gutter distinguishes
                // hover from the existing filled keyboard-selection card.
                row.fill(left+w-15,y+2,3,rows-4,accent);
            }
            let fg = if focus { white } else { ink };
            let status: &[u8] = if windows[i].minimized { b"MINIMIZED" }
                else if i as u8 + 1 == front { b"ACTIVE" } else { b"OPEN" };
            #[cfg(feature="slint-about")]
            {row.text(left+23,y+10,name,fg);row.text(left+280,y+10,status,fg);}
            #[cfg(not(feature="slint-about"))]
            {
                let (bounds,n)=geometry_label(windows[i]);
                if self.access.large{
                    use super::desktop_accessibility_extra::label;
                    label(row,left+23,y+3,248,name,fg);label(row,left+280,y+3,132,status,fg);
                    label(row,left+23,y+25,w-46,&bounds[..n],fg);
                }else{
                    row.text(left+23,y+2,name,fg);row.text(left+280,y+2,status,fg);
                    row.text(left+23,y+18,&bounds[..n],fg);
                }
                if self.access.hindi_titles{
                    // The same shaped title assets as the real window bars.
                    // Name, status and geometry retain their original lanes.
                    let label=if i==0{super::help::HindiLabel::Files}else{super::help::HindiLabel::Terminal};
                    let pitch=if self.access.large{18}else{12};
                    let start=left+23+name.len() as i32*pitch+12;
                    if start+super::help::hindi_width(label,self.access.large)<=left+274{
                        super::help::draw_hindi_label(row,start,y+1,if self.access.large{24}else{16},label,self.access.large,fg);
                    }
                }
            }
        }
        #[cfg(feature="slint-about")]
        row.text(left + 18, top + 144, b"TAB MOVE  ENTER SWITCH  A CANCEL", ink);
        #[cfg(not(feature="slint-about"))]
        {
            let hint: &[u8] = if windows[self.selected].minimized {
                b"TAB MOVE  ENTER RESTORE  A CANCEL"
            } else if self.selected + 1 == usize::from(front) {
                b"TAB MOVE  ENTER RETURN  A CANCEL"
            } else {
                b"TAB MOVE  ENTER SWITCH  A CANCEL"
            };
            if self.access.large{super::desktop_accessibility_extra::label(row,left+18,top+i32::from(layout.footer),w-36,hint,ink);}
            else{row.text(left+18,top+i32::from(layout.footer),hint,ink);}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn geometry_formats_exact_outer_bounds_and_max_unsigned_values() {
        for (window, expected) in [
            (WindowFrame{x:45,y:75,width:338,height:294,minimized:false},
                b"X 45 Y 75 W 338 H 294".as_slice()),
            (WindowFrame{x:u16::MAX,y:u16::MAX,width:u16::MAX,height:u16::MAX,minimized:true},
                b"X 65535 Y 65535 W 65535 H 65535".as_slice()),
        ] {
            let (label, n) = geometry_label(window);
            assert_eq!(&label[..n], expected);
            assert!(23 + n * 12 <= usize::from(WIDTH) - 12);
        }
    }
    #[test]
    fn both_sizes_place_a_bounded_dialog() {
        for (width, height) in [(640,480),(800,600),(1280,800),(1600,1600)] {
            let (x,y) = origin(width,height);
            assert!(x > 0 && y > 48 && x + WIDTH < width && y + HEIGHT < height - 42);
        }
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn hover_never_selects_arms_or_restores_and_clears_on_keyboard_and_quarantine(){
        for (w,h) in [(640,480),(1280,800)]{
            for large in [false,true]{
                let mut s=Switcher::new(1).with_access(large,true,true);
                let layout=s.layout();let (x,y)=layout.origin(w,h);
                let files=(x+40,y+ROW_TOP+5);let terminal=(files.0,files.1+layout.pitch);
                let cancel=(x+CANCEL_LEFT+5,y+16);
                for (point,target) in [(files,Some(0)),(terminal,Some(1)),(cancel,Some(CANCEL_TARGET)),((0,0),None)]{
                    assert_eq!(s.pointer((w,h),point,false,false,false),Decision::Stay);
                    assert_eq!(s.hovered,target);assert_eq!(s.selected,1);assert!(s.pressed.is_none());
                }
                s.pointer((w,h),files,false,false,false);
                assert_eq!(s.key(b'\n'),Decision::Activate(2));assert!(s.hovered.is_none());
                s.pointer((w,h),cancel,false,false,false);assert_eq!(s.key(b'1'),Decision::Stay);
                assert!(s.hovered.is_none());assert_eq!(s.selected,0);
                s.pointer((w,h),terminal,false,false,false);
                assert_eq!(s.pointer((w,h),terminal,false,true,true),Decision::Stay);
                assert!(s.hovered.is_none()&&s.pressed.is_none());assert_eq!(s.selected,0);
                assert_eq!(s.pointer((w,h),terminal,true,false,true),Decision::Stay);
                assert!(s.hovered.is_none());
            }
        }
    }
    #[test]
    fn release_must_match_press_and_cannot_rearm_after_leaving() {
        let mut s = Switcher::new(1);
        let (x,y) = origin(800,600);
        let a = (x+40,y+ROW_TOP+5);
        let b = (a.0,a.1+ROW_PITCH);
        assert_eq!(s.pointer((800,600),a,false,true,false),Decision::Stay);
        assert_eq!(s.pointer((800,600),b,true,true,false),Decision::Stay);
        assert_eq!(s.pointer((800,600),a,true,true,false),Decision::Stay);
        assert_eq!(s.pointer((800,600),a,true,false,false),Decision::Stay);
        assert_eq!(s.pointer((800,600),b,false,true,false),Decision::Stay);
        assert_eq!(s.pointer((800,600),b,true,false,false),Decision::Activate(2));
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn native_cancel_is_a_separate_release_bound_target(){
        for size in [(640,480),(1280,800)]{
            for large in [false,true]{
                let mut s=Switcher::new(1).with_access(large,true,true);
                let (x,y)=s.layout().origin(size.0,size.1);
                let cancel=(x+CANCEL_LEFT+20,y+19);
                let card=(x+50,y+ROW_TOP+10);
                let selected=s.selected;
                assert_eq!(s.pointer(size,cancel,false,true,false),Decision::Stay);
                assert_eq!(s.selected,selected);
                assert_eq!(s.pointer(size,card,true,true,false),Decision::Stay);
                assert_eq!(s.pointer(size,cancel,true,true,false),Decision::Stay);
                assert_eq!(s.pointer(size,cancel,true,false,false),Decision::Stay);
                assert_eq!(s.pointer(size,card,false,true,false),Decision::Stay);
                assert_eq!(s.pointer(size,cancel,true,false,false),Decision::Stay);
                assert_eq!(s.pointer(size,cancel,false,true,false),Decision::Stay);
                assert_eq!(s.pointer(size,cancel,true,false,true),Decision::Stay);
                assert_eq!(s.pointer(size,cancel,false,true,false),Decision::Stay);
                assert_eq!(s.pointer(size,cancel,true,false,false),Decision::Cancel);
            }
        }
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn large_switcher_rows_and_culling_share_enlarged_pointer_geometry(){
        for size in [(640,480),(1280,800)]{
            let mut s=Switcher::new(1).with_access(true,true,true);
            let (left,top)=LARGE.origin(size.0,size.1);
            assert!(s.row_visible(size.0,size.1,top));
            assert!(s.row_visible(size.0,size.1,top+LARGE.height-1));
            assert!(!s.row_visible(size.0,size.1,top+LARGE.height));
            // The lower part of the second enlarged row lies outside the
            // original two hitboxes. It must still activate only on release.
            let target=(left+100,top+ROW_TOP+LARGE.pitch+LARGE.row_height-2);
            assert_eq!(s.pointer(size,target,false,true,false),Decision::Stay);
            assert_eq!(s.selected,1);
            assert_eq!(s.pointer(size,target,true,false,false),Decision::Activate(2));
            let gap=(left+100,top+ROW_TOP+LARGE.row_height+1);
            assert_eq!(s.pointer(size,target,false,true,false),Decision::Stay);
            assert_eq!(s.pointer(size,gap,true,true,false),Decision::Stay);
            assert_eq!(s.pointer(size,target,true,false,false),Decision::Stay);
            assert_eq!(s.pointer(size,target,false,true,false),Decision::Stay);
            assert_eq!(s.pointer(size,target,true,false,true),Decision::Stay);
            assert_eq!(s.key(b'a'),Decision::Cancel);
        }
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn large_switcher_full_labels_and_focus_edges_match_live_access_preferences(){
        use super::super::font;
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let (left,top)=LARGE.origin(w,h);
            let s=Switcher::new(1).with_access(true,true,true);
            let wins=[WindowFrame{x:45,y:75,width:338,height:294,minimized:false},
                      WindowFrame{x:290,y:170,width:338,height:294,minimized:true}];
            for (ink,selected) in [(0x263550,0x534191),(0xffffff,0x202830)]{
                let colors=[0xeeeeee,0xcccccc,0x777777,0xdddddd,ink,selected,0xffeedd,0x69d8ff,0x10131c];
                let labels=[
                    (left+18,top+10,300,b"WINDOW SWITCHER".as_slice(),ink),
                    (left+332,top+10,80,b"CANCEL",0xffeedd),
                    (left+23,top+51,248,b"1 FILES",ink),
                    (left+280,top+51,132,b"ACTIVE",ink),
                    (left+23,top+73,386,b"X 45 Y 75 W 338 H 294",ink),
                    (left+23,top+107,248,b"2 TERMINAL",0xffeedd),
                    (left+280,top+107,132,b"MINIMIZED",0xffeedd),
                    (left+23,top+129,386,b"X 290 Y 170 W 338 H 294",0xffeedd),
                    (left+18,top+176,396,b"TAB MOVE  ENTER RESTORE  A CANCEL",ink),
                ];
                for (x,y,lane,text,fg) in labels{
                    let scale=if text.len()*18<=lane as usize{3}else{2};
                    for dy in 0..21{
                        let mut pixels=vec![0;usize::from(w)];let mut r=SceneRow{y:i32::from(y+dy),pixels:&mut pixels};
                        s.render(&mut r,w,h,1,wins,colors);
                        for dx in 0..lane{
                            let i=usize::from(dx)/(6*scale);let bit=usize::from(dx)%(6*scale);
                            let expected=i<text.len()&&bit<5*scale&&font::glyph(text[i])[usize::from(dy/3)]&(1<<(4-bit/scale))!=0;
                            assert_eq!(pixels[usize::from(x+dx)]==fg,expected,"{w} {text:?} {dx} {dy}");
                        }
                    }
                }
                for (x,y) in [(left+100,top+104),(left+100,top+151),(left+13,top+122),(left+419,top+122)]{
                    let mut pixels=vec![0;usize::from(w)];s.render(&mut SceneRow{y:i32::from(y),pixels:&mut pixels},w,h,1,wins,colors);
                    assert_eq!(pixels[usize::from(x)],0x69d8ff);
                }
            }
        }
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn bilingual_switcher_only_changes_the_bounded_name_lanes(){
        use super::super::help::{self,HindiLabel};
        for (w,h) in [(640,480),(1280,800)]{
            for large in [false,true]{
                let ordinary=Switcher::new(1).with_access(large,true,true);
                let localized=ordinary.with_hindi_titles(true);let layout=ordinary.layout();
                let (left,top)=layout.origin(w,h);
                let wins=[WindowFrame{x:45,y:75,width:338,height:294,minimized:false},
                          WindowFrame{x:290,y:170,width:338,height:294,minimized:true}];
                let colors=[0xeeeeee,0xcccccc,0x777777,0xdddddd,0x263550,0x534191,0xffffff,0x69d8ff,0x10131c];
                for dy in 0..layout.height{
                    let mut before=vec![0;usize::from(w)];let mut after=before.clone();
                    let y=i32::from(top+dy);
                    ordinary.render(&mut SceneRow{y,pixels:&mut before},w,h,1,wins,colors);
                    localized.render(&mut SceneRow{y,pixels:&mut after},w,h,1,wins,colors);
                    // Construct only the opt-in mask additions; any unrelated
                    // label, focus cue or geometry pixel difference fails.
                    for (i,name,label,fg) in [(0,b"1 FILES".as_slice(),HindiLabel::Files,colors[4]),
                                                (1,b"2 TERMINAL".as_slice(),HindiLabel::Terminal,colors[6])]{
                        let row_top=i32::from(top+ROW_TOP)+i*i32::from(layout.pitch);
                        let start=i32::from(left)+23+name.len() as i32*if large{18}else{12}+12;
                        assert!(start+help::hindi_width(label,large)<=i32::from(left)+274);
                        help::draw_hindi_label(&mut SceneRow{y,pixels:&mut before},start,row_top+1,if large{24}else{16},label,large,fg);
                    }
                    assert_eq!(before,after,"unexpected switcher geometry or focus change {w}x{h} row {dy}");
                }
                let mut selected=localized;assert_eq!(selected.key(b'\n'),Decision::Activate(2));
            }
        }
    }
    #[test]
    fn quarantine_and_keyboard_disarm_a_held_press() {
        let mut s = Switcher::new(1);
        let (x,y) = origin(800,600);
        let p = (x+40,y+ROW_TOP+5);
        s.pointer((800,600),p,false,true,false);
        assert_eq!(s.pointer((800,600),p,true,false,true),Decision::Stay);
        s.pointer((800,600),p,false,true,false);
        assert_eq!(s.key(b'2'),Decision::Stay);
        assert_eq!(s.pointer((800,600),p,true,false,false),Decision::Stay);
        assert_eq!(s.key(b'\n'),Decision::Activate(2));
    }
}

// The two live cards show actual compositor-owned outer frame bounds. A
// minimized card retains its previous origin and size for the explicit restore.
// Reuse the shell's bounded decimal formatter; no client reads or new state.
#[cfg(not(feature="slint-about"))]
fn geometry_label(window: WindowFrame) -> ([u8; 31], usize) {
    use super::bare_decimal;
    let mut label = [b' '; 31];
    let mut n = 0;
    for (axis, value) in [(b'X', window.x), (b'Y', window.y),
                          (b'W', window.width), (b'H', window.height)] {
        if n != 0 { n += 1; }
        label[n] = axis;
        n += 2;
        n += bare_decimal(value, &mut label[n..]);
    }
    (label, n)
}
