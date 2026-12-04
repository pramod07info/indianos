//! Bounded, session-only reader over a snapshot acquired by the existing Files service.
pub const LIMIT: usize = 128;
pub const SEARCH_LIMIT: usize = 12;
pub const TEXT_WIDTH: usize = 20;
pub const PAGE_ROWS: usize = 3;
const HEX_WIDTH: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode { Text, Hex }
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Span { pub start: u8, pub end: u8 }
impl Span {
    pub fn start(self) -> usize { usize::from(self.start) }
    pub fn range(self) -> core::ops::Range<usize> { self.start()..usize::from(self.end) }
}

pub struct Reader {
    bytes: [u8; LIMIT],
    len: usize,
    clipped: bool,
    text: bool,
    mode: Mode,
    current: usize,
    query: [u8; SEARCH_LIMIT],
    query_len: usize,
    editing: bool,
    hit: Option<usize>,
    mode_anchor: Option<usize>,
    mark: Option<usize>,
}

impl Reader {
    pub const fn new() -> Self {
        Self { bytes: [0; LIMIT], len: 0, clipped: false, text: true, mode: Mode::Text,
            current: 0, query: [0; SEARCH_LIMIT], query_len: 0, editing: false,
            hit: None, mode_anchor: None, mark: None }
    }

    pub fn load(&mut self, input: &[u8], reload: bool) {
        let old_mode = self.mode;
        let offset = self.mode_anchor.unwrap_or_else(|| self.selected_offset());
        let query = if reload { (self.query, self.query_len) } else { ([0; SEARCH_LIMIT], 0) };
        *self = Self::new();
        self.len = input.len().min(LIMIT);
        self.clipped = input.len() > LIMIT;
        self.bytes[..self.len].copy_from_slice(&input[..self.len]);
        self.text = self.bytes().iter().enumerate().all(|(i, &b)| match b {
            32..=126 | b'\n' | b'\t' => true,
            // At a clipped boundary the returned sentinel may still verify CRLF.
            b'\r' => input.get(i + 1) == Some(&b'\n'),
            _ => false,
        });
        self.mode = if !self.text || (reload && old_mode == Mode::Hex) { Mode::Hex } else { Mode::Text };
        (self.query, self.query_len) = query;
        if reload { self.seek_offset(offset); }
    }

    pub fn bytes(&self) -> &[u8] { &self.bytes[..self.len] }
    pub fn clipped(&self) -> bool { self.clipped }
    pub fn text_available(&self) -> bool { self.text }
    pub fn mode(&self) -> Mode { self.mode }
    pub fn selected(&self) -> usize { self.current }
    pub fn query(&self) -> &[u8] { &self.query[..self.query_len] }
    pub fn editing(&self) -> bool { self.editing }
    pub fn hit(&self) -> Option<usize> { self.hit }
    pub fn bookmark(&self) -> Option<usize> { self.mark }

    pub fn spans(&self) -> ([Span; LIMIT], usize) {
        let mut out = [Span::default(); LIMIT];
        let mut count = 0;
        if self.mode == Mode::Hex {
            for start in (0..self.len).step_by(HEX_WIDTH) {
                out[count] = Span { start: start as u8, end: (start + HEX_WIDTH).min(self.len) as u8 };
                count += 1;
            }
            return (out, count);
        }
        let bytes = self.bytes();
        let mut line = 0;
        while line < self.len {
            let end = bytes[line..].iter().position(|&b| b == b'\n').map_or(self.len, |n| line + n);
            let content_end = if end > line && bytes[end - 1] == b'\r' { end - 1 } else { end };
            if line == content_end {
                out[count] = Span { start: line as u8, end: line as u8 };
                count += 1;
            } else {
                for start in (line..content_end).step_by(TEXT_WIDTH) {
                    out[count] = Span { start: start as u8, end: (start + TEXT_WIDTH).min(content_end) as u8 };
                    count += 1;
                }
            }
            line = end + 1;
        }
        (out, count)
    }

    pub fn selected_offset(&self) -> usize {
        self.spans().0[self.current].start()
    }

    fn seek_offset(&mut self, offset: usize) {
        let (rows, count) = self.spans();
        self.current = rows[..count].iter().rposition(|row| row.start() <= offset).unwrap_or(0);
    }

    pub fn toggle_mode(&mut self) -> bool {
        if !self.text { return false; }
        let offset = self.hit.or(self.mode_anchor).unwrap_or_else(|| self.selected_offset());
        self.mode_anchor = Some(offset);
        self.mode = match self.mode { Mode::Text => Mode::Hex, Mode::Hex => Mode::Text };
        self.seek_offset(offset);
        true
    }

    pub fn move_by(&mut self, delta: i32) {
        let count = self.spans().1;
        self.current = (self.current as i32).saturating_add(delta).clamp(0, count.saturating_sub(1) as i32) as usize;
        self.hit = None;
        self.mode_anchor = None;
    }
    pub fn jump_edge(&mut self, last: bool) {
        self.current = if last { self.spans().1.saturating_sub(1) } else { 0 };
        self.hit = None;
        self.mode_anchor = None;
    }

    pub fn begin_query(&mut self) { self.editing = true; self.hit = None; }
    pub fn finish_query(&mut self) { self.editing = false; }
    pub fn query_key(&mut self, key: u8) {
        match key {
            8 | 127 => { self.query_len = self.query_len.saturating_sub(1); self.query[self.query_len] = 0; }
            k if self.query_len < SEARCH_LIMIT && (k.is_ascii_alphanumeric() || matches!(k,b'.'|b'-'|b'_')) => {
                self.query[self.query_len] = k;
                self.query_len += 1;
            }
            _ => {}
        }
    }
    pub fn clear_query(&mut self) {
        self.query.fill(0);
        self.query_len = 0;
        self.hit = None;
    }
    pub fn matches(&self) -> usize {
        if self.query_len == 0 { return 0; }
        self.bytes().windows(self.query_len).filter(|w| w.eq_ignore_ascii_case(self.query())).count()
    }
    pub fn seek_match(&mut self, backward: bool) -> bool {
        if self.query_len == 0 { return false; }
        let Some(last) = self.len.checked_sub(self.query_len) else { return false; };
        let offset = self.hit.unwrap_or_else(|| self.selected_offset());
        let on_match = |i: &usize| self.bytes()[*i..*i + self.query_len].eq_ignore_ascii_case(self.query());
        let found = if backward {
            (0..=last).rev().find(|&i| i < offset && on_match(&i))
                .or_else(|| (0..=last).rev().find(on_match))
        } else {
            (0..=last).find(|&i| (i > offset || (i == offset && self.hit.is_none())) && on_match(&i))
                .or_else(|| (0..=last).find(on_match))
        };
        if let Some(i) = found {
            self.seek_offset(i);
            self.hit = Some(i);
            self.mode_anchor = Some(i);
            true
        } else { false }
    }

    pub fn set_bookmark(&mut self) -> bool {
        if self.len == 0 { return false; }
        self.mark = Some(self.hit.or(self.mode_anchor).unwrap_or_else(|| self.selected_offset()));
        true
    }
    pub fn select_bookmark(&mut self) -> bool {
        let Some(offset) = self.mark else { return false; };
        self.seek_offset(offset);
        self.hit = None;
        self.mode_anchor = Some(offset);
        true
    }
    pub fn clear_bookmark(&mut self) -> bool { self.mark.take().is_some() }
}

// Native descriptor reads (action 2) permit a maximum of 72 bytes. Fill one
// bounded snapshot from the same leased handle without changing authority.
const TRANSFER_BYTES: usize = 72;
pub fn collect_snapshot(out: &mut [u8], mut read: impl FnMut(&mut [u8; 256], usize) -> Option<usize>) -> Option<usize> {
    let mut count = 0;
    let mut chunk = [0; 256];
    for dest in out.chunks_mut(TRANSFER_BYTES) {
        let Some(n) = read(&mut chunk, dest.len()).filter(|n| *n <= dest.len()) else {
            out.fill(0); // Do not retain a prefix assembled before a later error.
            return None;
        };
        dest[..n].copy_from_slice(&chunk[..n]);
        count += n;
        if n < dest.len() { break; } // Existing descriptor READ returns a short count only at EOF.
    }
    Some(count)
}
