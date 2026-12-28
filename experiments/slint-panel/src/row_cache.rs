//! Exact, bounded RGB565 scanline runs for the opt-in Settings cards.
//! No allocation, sampling, color approximation or partial invalid output.
pub(super) const WIDTH: usize = 300;
const MAX_RUNS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run { end: u16, rgb: u16 }
const EMPTY_RUN: Run = Run { end: 0, rgb: 0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Row { runs: [Run; MAX_RUNS], count: u8 }

impl Row {
    pub(super) const EMPTY: Self = Self { runs: [EMPTY_RUN; MAX_RUNS], count: 0 };

    /// Input must supply exactly one complete 300-pixel row. Adjacent equal
    /// colors combine into one run; excess fragmentation rejects the row.
    pub(super) fn encode(pixels: impl IntoIterator<Item = u16>) -> Option<Self> {
        let mut row = Self::EMPTY;
        let mut seen = 0usize;
        for rgb in pixels {
            if seen == WIDTH { return None; }
            seen += 1;
            let count = usize::from(row.count);
            if count > 0 && row.runs[count - 1].rgb == rgb {
                row.runs[count - 1].end = seen as u16;
            } else {
                *row.runs.get_mut(count)? = Run { end: seen as u16, rgb };
                row.count += 1;
            }
        }
        (seen == WIDTH).then_some(row)
    }

    /// Validate all boundaries before modifying the destination. Expand every
    /// original pixel using the caller's unchanged RGB565 mask conversion.
    pub(super) fn paint(&self, target: &mut [u32], mut color: impl FnMut(u16) -> u32) -> bool {
        let count = usize::from(self.count);
        if target.len() != WIDTH || count == 0 || count > MAX_RUNS { return false; }
        let runs = &self.runs[..count];
        let mut start = 0;
        for run in runs {
            let end = usize::from(run.end);
            if end <= start || end > WIDTH { return false; }
            start = end;
        }
        if start != WIDTH { return false; }
        start = 0;
        for run in runs {
            let end = usize::from(run.end);
            target[start..end].fill(color(run.rgb));
            start = end;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn color(rgb: u16) -> u32 {
        let r = u32::from(rgb >> 11);
        let g = u32::from((rgb >> 5) & 63);
        let b = u32::from(rgb & 31);
        ((r << 3 | r >> 2) << 16) | ((g << 2 | g >> 4) << 8) | (b << 3 | b >> 2)
    }

    #[test]
    fn exact_run_boundaries_black_white_and_all_supported_lengths() {
        for split in [1, 2, 4, 5, 103, 106, 209, 212, 299] {
            let mut input = [0u16; WIDTH];
            input[split..].fill(0xffff);
            let encoded = Row::encode(input).unwrap();
            let mut target = [0xdeadbeef; WIDTH];
            assert!(encoded.paint(&mut target, color));
            assert_eq!(target, input.map(color));
            assert_eq!(encoded.count, 2);
        }
        for rgb in [0, 0x0001, 0x07e0, 0x001f, 0xf800, 0xffff, 0x93ac] {
            let input = [rgb; WIDTH];
            let encoded = Row::encode(input).unwrap();
            let mut target = [0; WIDTH];
            assert!(encoded.paint(&mut target, color));
            assert_eq!(target, input.map(color));
            assert_eq!(encoded.count, 1);
        }
    }

    #[test]
    fn exact_maximum_fragmentation_and_no_silent_truncation() {
        let mut pixels = [0; WIDTH];
        for (i, pixel) in pixels.iter_mut().enumerate() { *pixel = (i / 20) as u16; }
        pixels[299] = 15;
        let row = Row::encode(pixels).unwrap();
        assert_eq!(row.count, MAX_RUNS as u8);
        let mut target = [0; WIDTH];
        assert!(row.paint(&mut target, color));
        assert_eq!(target, pixels.map(color));
        pixels[298] = 16;
        assert!(Row::encode(pixels).is_none());
        assert!(Row::encode((0..WIDTH).map(|i| (i % 2) as u16)).is_none());
        assert!(Row::encode([0; WIDTH - 1]).is_none());
        assert!(Row::encode([0; WIDTH + 1]).is_none());
        assert!(Row::encode([]).is_none());
    }

    #[test]
    fn invalid_row_leaves_every_destination_pixel_untouched() {
        let mut target = [0x123456; WIDTH];
        assert!(!Row::EMPTY.paint(&mut target, color));
        let mut row = Row::encode([0xffff; WIDTH]).unwrap();
        row.runs[0].end = 299;
        assert!(!row.paint(&mut target, color));
        row.runs[0].end = 301;
        assert!(!row.paint(&mut target, color));
        row.runs[0].end = 0;
        assert!(!row.paint(&mut target, color));
        row.count = 17;
        assert!(!row.paint(&mut target, color));
        assert_eq!(target, [0x123456; WIDTH]);
        let mut short = [42; WIDTH - 1];
        assert!(!Row::encode([0; WIDTH]).unwrap().paint(&mut short, color));
        assert_eq!(short, [42; WIDTH - 1]);
    }

    #[test]
    fn equivalent_rows_compare_exactly_and_cache_storage_is_smaller() {
        let a = Row::encode((0..WIDTH).map(|x| if x < 4 { 0x7bef } else { 0x8421 })).unwrap();
        let b = Row::encode((0..WIDTH).map(|x| if x < 4 { 0x7bef } else { 0x8421 })).unwrap();
        let c = Row::encode((0..WIDTH).map(|x| if x < 5 { 0x7bef } else { 0x8421 })).unwrap();
        assert_eq!(a, b); assert_ne!(a, c);
        assert!(core::mem::size_of::<[Row; 12]>() <= 800);
        assert_eq!(core::mem::size_of::<[[u16; WIDTH]; 12]>(), 7200);
    }
}
