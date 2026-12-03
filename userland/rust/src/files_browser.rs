//! Read-only exploration of an existing bounded /shared directory snapshot.
//! This module cannot open files, change permissions, or initiate disk I/O.
use crate::terminal_fs::{Name, MAX_NAME};

pub const LISTING_CAPACITY: usize = 72;
const CAPACITY: usize = LISTING_CAPACITY / 4; // Shortest record: f:x\n.
const PAGE_SIZE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry { pub directory: bool, pub name: Name }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingError { TooLong, Malformed, Duplicate }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order { Source, NamesAscending, NamesDescending, DirectoriesFirst }

#[derive(Clone)]
pub struct Browser {
    entries: [Option<Entry>; CAPACITY],
    order: Order,
    query: [u8; MAX_NAME],
    query_len: usize,
    selected: Option<Entry>,
}

impl Browser {
    pub const fn new() -> Self {
        Self {
            entries: [None; CAPACITY], order: Order::Source,
            query: [0; MAX_NAME], query_len: 0, selected: None,
        }
    }

    /// Replace the view only after checking a complete canonical listing.
    pub fn refresh(&mut self, listing: &[u8]) -> Result<(), ListingError> {
        if listing.len() > LISTING_CAPACITY { return Err(ListingError::TooLong); }
        if !listing.is_empty() && !listing.ends_with(b"\n") { return Err(ListingError::Malformed); }
        let mut next = [None; CAPACITY];
        if listing.is_empty() {
            self.entries = next;
            self.revalidate_selection();
            return Ok(());
        }
        let records = &listing[..listing.len() - 1];
        for (i, row) in records.split(|&b| b == b'\n').enumerate() {
            if i >= CAPACITY { return Err(ListingError::Malformed); }
            let directory = if row.starts_with(b"f:") { false }
                else if row.starts_with(b"d:") { true }
                else { return Err(ListingError::Malformed); };
            let name = Name::parse(&row[2..]).ok_or(ListingError::Malformed)?;
            if next[..i].iter().flatten().any(|old: &Entry| old.name == name) {
                return Err(ListingError::Duplicate);
            }
            next[i] = Some(Entry { directory, name });
        }
        self.entries = next;
        self.revalidate_selection();
        Ok(())
    }

    pub fn query(&self) -> &[u8] { &self.query[..self.query_len] }
    pub fn selected(&self) -> Option<Entry> { self.selected }
    pub fn order(&self) -> Order { self.order }

    pub fn cycle_order(&mut self) {
        self.order = match self.order {
            Order::Source => Order::NamesAscending,
            Order::NamesAscending => Order::NamesDescending,
            Order::NamesDescending => Order::DirectoriesFirst,
            Order::DirectoriesFirst => Order::Source,
        };
        self.revalidate_selection();
    }

    pub fn filter_key(&mut self, key: u8) {
        match key {
            0 => self.query_len = 0,
            8 | 127 => self.query_len = self.query_len.saturating_sub(1),
            k if self.query_len < MAX_NAME && (k.is_ascii_alphanumeric() || matches!(k, b'.' | b'-' | b'_')) => {
                self.query[self.query_len] = k.to_ascii_lowercase();
                self.query_len += 1;
            }
            _ => return,
        }
        self.revalidate_selection();
    }

    pub fn ordered_matches(&self) -> ([Option<Entry>; CAPACITY], usize) {
        let mut ranked = [None; CAPACITY];
        let mut count = 0;
        for entry in self.entries.iter().flatten().copied() {
            let name = entry.name.as_bytes();
            if self.query_len == 0 || name.windows(self.query_len).any(|n| n.eq_ignore_ascii_case(self.query())) {
                ranked[count] = Some(entry);
                count += 1;
            }
        }
        if self.order != Order::Source {
            ranked[..count].sort_unstable_by(|a, b| {
                let (a, b) = (a.unwrap(), b.unwrap());
                let names = a.name.as_bytes().cmp(b.name.as_bytes());
                match self.order {
                    Order::NamesDescending => names.reverse(),
                    Order::DirectoriesFirst => b.directory.cmp(&a.directory).then(names),
                    _ => names,
                }
            });
        }
        (ranked, count)
    }

    pub fn move_by(&mut self, rows: i32) {
        let (ordered, count) = self.ordered_matches();
        if count == 0 { self.selected = None; return; }
        let active = self.index(&ordered).unwrap_or(0) as i32;
        self.selected = ordered[active.saturating_add(rows).clamp(0, count as i32 - 1) as usize];
    }

    pub fn page(&self) -> ([Option<Entry>; PAGE_SIZE], usize, usize) {
        let (ordered, count) = self.ordered_matches();
        let mut rows = [None; PAGE_SIZE];
        let start = self.index(&ordered).unwrap_or(0) / PAGE_SIZE * PAGE_SIZE;
        let len = (count - start).min(PAGE_SIZE);
        rows[..len].copy_from_slice(&ordered[start..start + len]);
        (rows, start, count)
    }

    fn index(&self, ordered: &[Option<Entry>]) -> Option<usize> {
        let selected = self.selected?;
        ordered.iter().position(|e| *e == Some(selected))
    }

    fn revalidate_selection(&mut self) {
        let (ordered, _) = self.ordered_matches();
        if self.index(&ordered).is_none() { self.selected = ordered[0]; }
    }
}
