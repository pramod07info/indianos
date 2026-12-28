//! Keyboard-first modal window selection. Does not mutate app state or
//! deliver client input. Manager applies only a confirmed existing app ID.
use super::{SceneRow, WindowFrame};

pub(super) const WIDTH: u16 = 432;
pub(super) const HEIGHT: u16 = 176;
const ROW_TOP: u16 = 48;
const ROW_PITCH: u16 = 42;
const ROW_HEIGHT: u16 = 34;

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
}

pub(super) fn row_visible(width:u16,height:u16,y:u16)->bool{
    let (_,top)=origin(width,height);
    (top..top+HEIGHT).contains(&y)
}
pub(super) fn origin(width: u16, height: u16) -> (u16, u16) {
    (width.saturating_sub(WIDTH) / 2, height.saturating_sub(HEIGHT) / 2)
}
fn row_hit(left: u16, top: u16, x: u16, y: u16) -> Option<usize> {
    let x = x.checked_sub(left)?;
    let y = y.checked_sub(top)?;
    if !(12..WIDTH - 12).contains(&x) { return None; }
    let relative = y.checked_sub(ROW_TOP)?;
    let slot = relative / ROW_PITCH;
    (slot < 2 && relative % ROW_PITCH < ROW_HEIGHT).then_some(slot as usize)
}

impl Switcher {
    pub(super) fn new(front: u8) -> Self {
        Self { selected: usize::from(front == 1), pressed: None }
    }

    pub(super) fn key(&mut self, key: u8) -> Decision {
        self.pressed = None;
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
            return Decision::Stay;
        }
        let (left, top) = origin(size.0, size.1);
        let (x, y) = point;
        let row = row_hit(left, top, x, y);
        let inside = (left..left + WIDTH).contains(&x) && (top..top + HEIGHT).contains(&y);
        match (old, down) {
            (false, true) => {
                if !inside { return Decision::Cancel; }
                self.pressed = row;
                if let Some(index) = row { self.selected = index; }
            }
            (true, true) if row != self.pressed => { self.pressed = None; }
            (true, false) => {
                let pressed = self.pressed.take();
                if let Some(index) = pressed.filter(|_| pressed == row) {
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
        let (left, top) = origin(width, height);
        let (left, top) = (i32::from(left), i32::from(top));
        let (w, h) = (i32::from(WIDTH), i32::from(HEIGHT));
        row.fill(left, top, w, h, border);
        row.fill(left + 1, top + 1, w - 2, h - 2, shell);
        row.fill(left + 6, top + 6, w - 12, 28, title);
        row.text(left + 18, top + 13, b"WINDOW SWITCHER", ink);
        for (i, name) in [b"1 FILES".as_slice(), b"2 TERMINAL"].into_iter().enumerate() {
            let y = top + i32::from(ROW_TOP) + i as i32 * i32::from(ROW_PITCH);
            let focus = i == self.selected;
            row.fill(left + 12, y, w - 24, i32::from(ROW_HEIGHT), if focus { selected } else { dock });
            if focus {
                row.fill(left + 12, y, 2, i32::from(ROW_HEIGHT), dark);
                row.fill(left + 14, y, 2, i32::from(ROW_HEIGHT), accent);
            }
            let fg = if focus { white } else { ink };
            row.text(left + 23, y + if cfg!(feature="slint-about") { 10 } else { 2 }, name, fg);
            let status: &[u8] = if windows[i].minimized { b"MINIMIZED" }
                else if i as u8 + 1 == front { b"ACTIVE" } else { b"OPEN" };
            row.text(left + 280, y + if cfg!(feature="slint-about") { 10 } else { 2 }, status, fg);
            #[cfg(not(feature="slint-about"))]
            {
                let (bounds, n) = geometry_label(windows[i]);
                row.text(left + 23, y + 18, &bounds[..n], fg);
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
            row.text(left + 18, top + 144, hint, ink);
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
