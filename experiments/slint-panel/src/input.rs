//! Narrow experiment IPC. Compiled into the opt-in PID1 broker and PID2 only.
pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 64;
const ACTION: (u16, u16, u16, u16) = (16, 16, 48, 48);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Enter,
    Click(u8, u8),
}
impl Event {
    pub fn decode(wire: &[u8]) -> Option<Self> {
        match wire {
            b"K" => Some(Self::Enter),
            [b'C', x, y] if inside((*x as u16, *y as u16)) => Some(Self::Click(*x, *y)),
            _ => None,
        }
    }
    pub fn encode(self) -> ([u8; 3], usize) {
        match self {
            Self::Enter => (*b"K\0\0", 1),
            Self::Click(x, y) => ([b'C', x, y], 3),
        }
    }
}
fn inside((x, y): (u16, u16)) -> bool {
    let (left, top, right, bottom) = ACTION;
    (left..right).contains(&x) && (top..bottom).contains(&y)
}
#[derive(Default)]
pub struct Pointer {
    down: bool,
    armed_origin: Option<(u16, u16)>,
}
impl Pointer {
    pub fn cancel(&mut self) {
        self.armed_origin = None;
    }
    pub fn update(&mut self, position: (u16, u16), down: bool,
                  origin: Option<(u16, u16)>) -> Option<Event> {
        let local = origin.and_then(|(left, top)| {
            Some((position.0.checked_sub(left)?, position.1.checked_sub(top)?))
        }).filter(|p| inside(*p));
        let previous = core::mem::replace(&mut self.down, down);
        let armed = self.armed_origin;
        if !previous && down {
            self.armed_origin = local.and(origin);
        } else if local.is_none() || armed != origin || !down {
            self.cancel();
        }
        if previous && !down && armed.is_some() && armed == origin {
            let (x, y) = local?;
            return Some(Event::Click(x as u8, y as u8));
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const ORIGIN: Option<(u16, u16)> = Some((54, 119));
    const HIT: (u16, u16) = (78, 143);
    #[test]
    fn complete_inside_gesture_emits_one_checked_local_click() {
        let mut p = Pointer::default();
        assert_eq!(p.update(HIT, true, ORIGIN), None);
        assert_eq!(p.update(HIT, true, ORIGIN), None);
        assert_eq!(p.update(HIT, false, ORIGIN), Some(Event::Click(24, 24)));
        assert_eq!(p.update(HIT, false, ORIGIN), None);
    }
    #[test]
    fn leaving_or_losing_focus_cannot_resume_a_held_press() {
        for (off, origin) in [((0, 0), ORIGIN), (HIT, None), (HIT, Some((55, 119)))] {
            let mut p = Pointer::default();
            assert_eq!(p.update(HIT, true, ORIGIN), None);
            assert_eq!(p.update(off, true, origin), None);
            assert_eq!(p.update(HIT, true, ORIGIN), None);
            assert_eq!(p.update(HIT, false, ORIGIN), None);
        }
    }
    #[test]
    fn input_loss_disarms_without_reinterpreting_button_held() {
        let mut p = Pointer::default();
        p.update(HIT, true, ORIGIN);
        p.cancel();
        assert_eq!(p.update(HIT, true, ORIGIN), None);
        assert_eq!(p.update(HIT, false, ORIGIN), None);
    }
    #[test]
    fn wire_accepts_only_exact_known_shapes_and_in_bounds_coordinates() {
        for e in [Event::Enter, Event::Click(16, 16), Event::Click(47, 47)] {
            let (wire, n) = e.encode();
            assert_eq!(Event::decode(&wire[..n]), Some(e));
        }
        for b in [b"K!".as_slice(), b"C\x0f\x20", b"C\x30\x20", b"C\x20\x30", b"P\x20\x20"] {
            assert_eq!(Event::decode(b), None);
        }
    }
}
