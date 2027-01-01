//! Compare two bounded read-only snapshots, aligned by byte offset.
use super::{LIMIT, PAGE_ROWS};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind { Changed, Added, Removed, Equal }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Filter { Differences, Changed, Added, Removed, All, Equal }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format { Pair, Before, After, Xor, Text }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Delta { pub offset: usize, pub before: Option<u8>, pub after: Option<u8>, pub kind: Kind }
/// A maximal run of one comparison category, within the two captured buffers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Run { pub first: Delta, pub last: Delta }
impl Run {
    pub fn len(self) -> usize { self.last.offset - self.first.offset + 1 }
    pub fn current_bounds(self) -> Option<(usize, usize)> {
        self.first.after.zip(self.last.after).map(|_| (self.first.offset, self.last.offset))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Totals { pub changed: usize, pub added: usize, pub removed: usize, pub equal: usize }

pub struct Compare {
    baseline: [u8; LIMIT],
    len: Option<usize>,
    clipped: bool,
    previous: Option<([u8; LIMIT], usize, bool, usize)>,
    pub filter: Filter,
    pub format: Format,
    pub selected: usize,
}
impl Compare {
    pub const fn new() -> Self {
        Self { baseline: [0; LIMIT], len: None, clipped: false, previous: None, filter: Filter::Differences,
            format: Format::Pair, selected: 0 }
    }
    pub fn baseline_len(&self) -> Option<usize> { self.len }
    pub fn baseline_clipped(&self) -> bool { self.clipped }
    /// Inspect the held baseline, including its independent capture extent.
    /// Reuses the Reader checksum implementation; no additional file read.
    pub fn baseline_checksum(&self)->Option<super::CaptureChecksum>{
        let len=self.len?;
        Some(super::CaptureChecksum{start:0,len,crc32:super::capture_crc32(&self.baseline[..len]),clipped:self.clipped})
    }

    pub fn capture(&mut self, current: &[u8], clipped: bool, replace: bool) -> bool {
        if !replace && self.len.is_some() { return false; }
        if replace && self.len.is_none() { return false; }
        if current.len() > LIMIT { return false; }
        if let Some(len) = self.len {
            // A real replacement records only one previous bounded capture.
            // Replacing with identical bytes and extent must not erase undo.
            if len == current.len() && self.clipped == clipped && &self.baseline[..len] == current { return true; }
            self.previous = Some((self.baseline, len, self.clipped, self.selected));
        }
        self.baseline.fill(0);
        self.baseline[..current.len()].copy_from_slice(current);
        self.len = Some(current.len());
        self.clipped = clipped;
        self.reconcile(current);
        true
    }
    pub fn clear(&mut self) -> bool {
        if self.len.is_none() { return false; }
        self.baseline.fill(0);
        if let Some((bytes, _, _, _)) = &mut self.previous { bytes.fill(0); }
        self.previous = None;
        self.len = None;
        self.clipped = false;
        self.selected = 0;
        true
    }
    pub fn can_restore(&self) -> bool { self.previous.is_some() }
    pub fn restore(&mut self, current: &[u8]) -> bool {
        let Some((baseline,len,clipped,selected)) = self.previous.take() else { return false; };
        self.baseline = baseline;
        self.len = Some(len);
        self.clipped = clipped;
        self.selected = selected;
        // Reconcile against the current validated read-only capture and
        // existing view filter, without moving the actual Reader location.
        self.reconcile(current);
        true
    }
    pub fn advance_format(&mut self) {
        self.format = match self.format {
            Format::Pair => Format::Before, Format::Before => Format::After,
            Format::After => Format::Xor, Format::Xor => Format::Text, Format::Text => Format::Pair,
        };
    }
    pub fn set_filter(&mut self, filter: Filter, current: &[u8]) {
        self.filter = filter;
        self.reconcile(current);
    }
    fn byte(&self, current: &[u8], offset: usize) -> Option<Delta> {
        let old_len = self.len?;
        let before = self.baseline[..old_len].get(offset).copied();
        let after = current.get(offset).copied();
        let kind = match (before, after) {
            (Some(a), Some(b)) if a == b => Kind::Equal,
            (Some(_), Some(_)) => Kind::Changed,
            (None, Some(_)) => Kind::Added,
            (Some(_), None) => Kind::Removed,
            (None, None) => return None,
        };
        Some(Delta { offset, before, after, kind })
    }
    fn visible(&self, delta: Delta) -> bool {
        match self.filter {
            Filter::Differences => delta.kind != Kind::Equal, Filter::All => true,
            Filter::Changed => delta.kind == Kind::Changed, Filter::Added => delta.kind == Kind::Added,
            Filter::Removed => delta.kind == Kind::Removed, Filter::Equal => delta.kind == Kind::Equal,
        }
    }
    fn offsets(&self, current: &[u8]) -> ([usize; LIMIT], usize) {
        let mut list = [0; LIMIT];
        let mut n = 0;
        if let Some(old_len) = self.len {
            for offset in 0..old_len.max(current.len()).min(LIMIT) {
                if self.byte(current, offset).is_some_and(|d| self.visible(d)) {
                    list[n] = offset;
                    n += 1;
                }
            }
        }
        (list, n)
    }
    pub fn reconcile(&mut self, current: &[u8]) {
        let (list, n) = self.offsets(current);
        if n == 0 { self.selected = 0; return; }
        if !list[..n].contains(&self.selected) {
            self.selected = list[..n].iter().find(|&&i| i >= self.selected).copied().unwrap_or(list[n-1]);
        }
    }
    pub fn move_by(&mut self, current: &[u8], delta: i32) {
        let (list, n) = self.offsets(current);
        if n == 0 { return; }
        let i = list[..n].iter().position(|&x| x == self.selected).unwrap_or(0) as i32;
        self.selected = list[i.saturating_add(delta).clamp(0, n as i32 - 1) as usize];
    }
    pub fn focus_visible_row(&mut self,current:&[u8],row:usize)->bool{
        let Some(delta)=self.page(current).0.get(row).copied().flatten()else{return false;};
        self.selected=delta.offset;
        true
    }
    pub fn edge(&mut self, current: &[u8], last: bool) {
        let (list, n) = self.offsets(current);
        if n > 0 { self.selected = list[if last { n - 1 } else { 0 }]; }
    }
    pub fn region(&mut self, current: &[u8], backward: bool) -> bool {
        let (list, n) = self.offsets(current);
        if n == 0 { return false; }
        let active = self.selected;
        let begins = |i: usize| i == 0 || list[i] != list[i - 1] + 1
            || self.byte(current, list[i-1]).map(|d| d.kind) == Some(Kind::Equal);
        let candidate = |i: &usize| begins(*i)
            && self.byte(current, list[*i]).map(|d| d.kind) != Some(Kind::Equal);
        let next = if backward { (0..n).rev().filter(candidate).find(|&i| list[i] < active) }
            else { (0..n).filter(candidate).find(|&i| list[i] > active) };
        if let Some(i) = next { self.selected = list[i]; true } else { false }
    }
    pub fn selected_run(&self, current: &[u8]) -> Option<Run> {
        if self.selected >= LIMIT { return None; }
        let selected = self.byte(current, self.selected).filter(|&d| self.visible(d))?;
        let same = |offset| self.byte(current, offset).filter(|d| d.kind == selected.kind);
        let mut first = selected;
        let mut last = selected;
        while let Some(previous) = first.offset.checked_sub(1).and_then(same) { first = previous; }
        while last.offset + 1 < LIMIT {
            let Some(next) = same(last.offset + 1) else { break; };
            last = next;
        }
        Some(Run { first, last })
    }
    pub fn selected_offset(&self, current: &[u8]) -> Option<usize> {
        self.byte(current, self.selected).filter(|&d| self.visible(d)).map(|d| d.offset)
    }
    pub fn page(&self, current: &[u8]) -> ([Option<Delta>; PAGE_ROWS], usize, usize) {
        let (list, n) = self.offsets(current);
        let index = list[..n].iter().position(|&x| x == self.selected).unwrap_or(0);
        let start = index / PAGE_ROWS * PAGE_ROWS;
        let mut rows = [None; PAGE_ROWS];
        for (row, &offset) in rows.iter_mut().zip(list[start..n].iter()) {
            *row = self.byte(current, offset);
        }
        (rows, if n > 0 { index + 1 } else { 0 }, n)
    }
    pub fn totals(&self, current: &[u8]) -> Totals {
        let Some(old_len) = self.len else { return Totals::default(); };
        let mut out = Totals::default();
        for offset in 0..old_len.max(current.len()).min(LIMIT) {
            match self.byte(current, offset).map(|d| d.kind) {
                Some(Kind::Changed) => out.changed += 1, Some(Kind::Added) => out.added += 1,
                Some(Kind::Removed) => out.removed += 1, Some(Kind::Equal) => out.equal += 1,
                None => {}
            }
        }
        out
    }
}
