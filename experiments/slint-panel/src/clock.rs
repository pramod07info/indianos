//! Private experimental clock protocol, shared by the opt-in broker and panel.
//! Ticks are acknowledged hardware interrupts, not dispatches or host time.
pub const SYSCALL_TICKS: u64 = 43;
pub const MILLIS_PER_TICK: u64 = 10;
pub const INTERVAL_TICKS: u64 = 250;
const SCHEDULING_MARGIN: u64 = 2;

pub fn millis(ticks: u64) -> Option<u64> {
    ticks.checked_mul(MILLIS_PER_TICK)
}
pub fn deadline(ticks: u64) -> Option<u64> {
    let due = ticks.checked_add(INTERVAL_TICKS + SCHEDULING_MARGIN)?;
    millis(due)?;
    Some(due)
}
pub fn encode_deadline(ticks: u64) -> [u8; 12] {
    let mut data = *b"TIME\0\0\0\0\0\0\0\0";
    data[4..].copy_from_slice(&ticks.to_le_bytes());
    data
}
pub fn decode_deadline(data: &[u8], now: u64) -> Option<u64> {
    let data: &[u8; 12] = data.try_into().ok()?;
    if &data[..4] != b"TIME" { return None; }
    let due = u64::from_le_bytes(data[4..].try_into().ok()?);
    // An already due message may have been queued before a delayed dispatch.
    // A command cannot schedule arbitrarily far into the future.
    (due != 0 && due <= deadline(now)?).then_some(due)
}
#[derive(Default)]
pub struct Pending(Option<u64>);
impl Pending {
    pub fn set(&mut self, due: Option<u64>) { self.0 = due; }
    pub fn is_armed(&self) -> bool { self.0.is_some() }
    pub fn take_due(&mut self, now: Option<u64>) -> bool {
        if self.0.zip(now).is_some_and(|(due, now)| now >= due) {
            self.0.take();
            return true;
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_interval_and_conversion_never_wrap() {
        assert_eq!(deadline(5), Some(257));
        assert_eq!(millis(257), Some(2570));
        assert_eq!(deadline(u64::MAX - 1), None);
        assert_eq!(millis(u64::MAX), None);
    }
    #[test]
    fn stale_or_unavailable_read_cannot_fire_early_and_late_fires_once() {
        let mut t = Pending::default();
        t.set(Some(300));
        assert!(!t.take_due(None));
        assert!(!t.take_due(Some(299)));
        assert!(t.take_due(Some(900)));
        assert!(!t.take_due(Some(901)));
    }
    #[test]
    fn cancellation_and_rearm_discard_old_deadlines() {
        let mut t = Pending::default();
        t.set(Some(300)); t.set(None);
        assert!(!t.take_due(Some(300)));
        t.set(Some(400)); t.set(Some(600));
        assert!(!t.take_due(Some(500)));
        assert!(t.take_due(Some(600)));
    }
    #[test]
    fn wire_rejects_trailing_bytes_wrong_tag_and_excessive_deadline() {
        assert_eq!(decode_deadline(&encode_deadline(302), 50), Some(302));
        assert_eq!(decode_deadline(&encode_deadline(303), 50), None);
        assert_eq!(decode_deadline(&encode_deadline(300)[..11], 50), None);
        let mut bad=encode_deadline(300);bad[0]=0;
        assert_eq!(decode_deadline(&bad, 50), None);
    }
}
