//! Read-only frequency and occurrence inspector for bounded reader snapshots.
use super::PAGE_ROWS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scope { Snapshot, Page, Range }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Order { Frequency, Ascending, Descending }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Class { All, Letter, Digit, Whitespace, Punctuation, Binary }

// Both byte and text-match reviews use the same stable ordinal rule.
pub(super) fn nearest_rank(offsets:impl Iterator<Item=usize>,target:usize)->Option<usize>{
    offsets.enumerate().min_by_key(|&(_,offset)|offset.abs_diff(target)).map(|(rank,_)|rank)
}

pub fn classify(b: u8) -> Class {
    if b.is_ascii_alphabetic() { Class::Letter }
    else if b.is_ascii_digit() { Class::Digit }
    else if b.is_ascii_whitespace() { Class::Whitespace }
    else if b.is_ascii_graphic() { Class::Punctuation }
    else { Class::Binary }
}
/// Exact distribution of the entire selected inspection span, independent
/// of the active bucket filter. The reader supplies at most 128 bytes.
pub fn class_totals(bytes: &[u8]) -> [usize; 5] {
    let mut totals = [0; 5];
    for &byte in bytes {
        let slot = match classify(byte) {
            Class::Letter => 0, Class::Digit => 1, Class::Whitespace => 2,
            Class::Punctuation => 3, Class::Binary => 4, Class::All => unreachable!(),
        };
        totals[slot] += 1;
    }
    totals
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bucket { pub value: u8, pub count: u8 }
pub struct Inspector {
    pub scope: Scope,
    pub order: Order,
    pub class: Class,
    pub selected: u8,
    occurrence_index: u8,
}
impl Inspector {
    pub const fn new() -> Self {
        Self { scope: Scope::Snapshot, order: Order::Frequency, class: Class::All, selected: 0, occurrence_index: 0 }
    }
    fn counts(bytes: &[u8]) -> [u8; 256] {
        let mut counts = [0u8; 256];
        for &b in bytes { counts[usize::from(b)] = counts[usize::from(b)].saturating_add(1); }
        counts
    }
    fn values(&self, bytes: &[u8]) -> ([u8; 256], [u8; 256], usize) {
        let counts = Self::counts(bytes);
        let mut values = [0; 256];
        let mut n = 0;
        for (i, &count) in counts.iter().enumerate() {
            let b = i as u8;
            if count != 0 && (self.class == Class::All || self.class == classify(b)) {
                values[n] = b;
                n += 1;
            }
        }
        match self.order {
            Order::Frequency => {
                // Counts are bounded u8 values; place each eligible byte in
                // its frequency bucket instead of invoking generic quicksort.
                // Iterating the already ascending input preserves the exact
                // ascending-byte tie break within each bucket.
                let mut positions = [0u16; 256];
                for &b in &values[..n] { positions[usize::from(counts[usize::from(b)])] += 1; }
                let mut next = 0;
                for slot in positions.iter_mut().rev() {
                    let count = *slot;
                    *slot = next;
                    next += count;
                }
                let mut ranked = [0; 256];
                for &b in &values[..n] {
                    let slot = &mut positions[usize::from(counts[usize::from(b)])];
                    ranked[usize::from(*slot)] = b;
                    *slot += 1;
                }
                values = ranked;
            },
            Order::Ascending => {}
            Order::Descending => values[..n].reverse(),
        }
        (values, counts, n)
    }
    pub fn reconcile(&mut self, bytes: &[u8]) {
        let (list, _, n) = self.values(bytes);
        if !list[..n].contains(&self.selected) {
            self.selected = list[0];
        }
    }
    pub fn advance_order(&mut self) {
        self.order = match self.order {
            Order::Frequency => Order::Ascending, Order::Ascending => Order::Descending, Order::Descending => Order::Frequency,
        };
    }
    pub fn move_by(&mut self, bytes: &[u8], delta: i32) {
        let (list, _, n) = self.values(bytes);
        if n == 0 { return; }
        let index = list[..n].iter().position(|&b| b == self.selected).unwrap_or(0) as i32;
        self.selected = list[index.saturating_add(delta).clamp(0, n as i32 - 1) as usize];
    }
    pub fn focus_visible_row(&mut self,bytes:&[u8],row:usize)->bool{
        let Some(bucket)=self.page(bytes).0.get(row).copied().flatten()else{return false;};
        if self.selected!=bucket.value{self.selected=bucket.value;self.occurrence_index=0;}
        true
    }
    pub fn edge(&mut self, bytes: &[u8], last: bool) {
        let (list, _, n) = self.values(bytes);
        if n > 0 { self.selected = list[if last { n - 1 } else { 0 }]; }
    }
    pub fn page(&self, bytes: &[u8]) -> ([Option<Bucket>; PAGE_ROWS], usize, usize) {
        let (list, counts, n) = self.values(bytes);
        let i = list[..n].iter().position(|&b| b == self.selected).unwrap_or(0);
        let start = i / PAGE_ROWS * PAGE_ROWS;
        let mut rows = [None; PAGE_ROWS];
        for (row, &value) in rows.iter_mut().zip(list[start..n].iter()) {
            *row = Some(Bucket { value, count: counts[usize::from(value)] });
        }
        (rows, if n > 0 { i + 1 } else { 0 }, n)
    }
    pub fn most_frequent(&self, bytes: &[u8]) -> Option<Bucket> {
        let counts = Self::counts(bytes);
        let mut best = None;
        for (i, &count) in counts.iter().enumerate() {
            let value = i as u8;
            if count == 0 || (self.class != Class::All && self.class != classify(value)) { continue; }
            if best.is_none_or(|old: Bucket| old.count < count) {
                best = Some(Bucket { value, count });
            }
        }
        best
    }
    pub fn selected(&self, bytes: &[u8]) -> Option<Bucket> {
        let n = bytes.iter().filter(|&&b| b == self.selected).count();
        if n == 0 || (self.class != Class::All && self.class != classify(self.selected)) { return None; }
        Some(Bucket { value: self.selected, count: n as u8 })
    }
    pub fn begin_occurrences(&mut self) { self.occurrence_index = 0; }
    // Pick the nearest matching byte within the active scope. Ties use the
    // lower offset; this changes only the review ordinal, never the cursor.
    pub fn nearest_occurrence(&mut self, bytes: &[u8], target: usize) -> bool {
        let Some(bucket) = self.selected(bytes) else { return false; };
        let offsets = bytes.iter().enumerate().filter_map(|(offset,&b)|(b==bucket.value).then_some(offset));
        if let Some(index) = nearest_rank(offsets,target) { self.occurrence_index = index as u8; true }
        else { false }
    }

    pub fn step_occurrence(&mut self, bytes: &[u8], delta: i16) {
        if let Some(bucket) = self.selected(bytes) {
            self.occurrence_index = (i16::from(self.occurrence_index).saturating_add(delta))
                .clamp(0, i16::from(bucket.count) - 1) as u8;
        }
    }
    pub fn current_occurrence(&self, bytes: &[u8]) -> Option<(usize, usize, usize)> {
        let bucket = self.selected(bytes)?;
        let index = usize::from(self.occurrence_index);
        let offset = bytes.iter().enumerate().filter(|&(_, b)| *b == bucket.value).nth(index)?.0;
        Some((index + 1, usize::from(bucket.count), offset))
    }
    /// Maximal contiguous run of the selected byte, clipped to the active
    /// snapshot/page/range. The returned endpoints are local and inclusive.
    pub fn current_run(&self, bytes: &[u8]) -> Option<(usize, usize)> {
        let (_, _, offset) = self.current_occurrence(bytes)?;
        let mut first = offset;
        let mut last = offset;
        while first > 0 && bytes[first - 1] == self.selected { first -= 1; }
        while last + 1 < bytes.len() && bytes[last + 1] == self.selected { last += 1; }
        Some((first, last))
    }
    /// Preview the adjacent distinct run of the same byte. Moving backward
    /// selects its first occurrence rather than the last byte of that run.
    /// Edges, absent buckets and empty scopes preserve the current ordinal.
    pub fn step_run(&mut self, bytes: &[u8], next: bool) -> bool {
        let Some((first,last)) = self.current_run(bytes) else { return false; };
        let target = if next {
            bytes[last+1..].iter().position(|&byte| byte==self.selected).map(|offset|last+1+offset)
        } else {
            bytes[..first].iter().rposition(|&byte| byte==self.selected)
        };
        let Some(mut target)=target else{return false;};
        while target>0&&bytes[target-1]==self.selected{target-=1;}
        self.occurrence_index=bytes[..target].iter().filter(|&&byte|byte==self.selected).count() as u8;
        true
    }
    pub fn occurrence(&self, bytes: &[u8], last: bool) -> Option<usize> {
        let s = self.selected(bytes)?;
        if last { bytes.iter().rposition(|&b| b == s.value) }
        else { bytes.iter().position(|&b| b == s.value) }
    }
}
