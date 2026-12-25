//! Session-only name picker over the existing shared directory. No file I/O.
use crate::terminal_fs::{Name, shared_listing::{self, CATALOG_LIMIT, CATALOG_REPLY, ROW_LIMIT}};
use super::NAME_LIMIT;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Query {
    text: [u8; NAME_LIMIT],
    len: usize,
}

impl Query {
    pub(super) const fn new() -> Self { Self { text: [0; NAME_LIMIT], len: 0 } }
    pub(super) fn bytes(&self) -> &[u8] { &self.text[..self.len] }
    pub(super) fn edit(&mut self, key: u8) -> Result<(), &'static [u8]> {
        super::edit_name(&mut self.text, &mut self.len, key)
    }
}

#[derive(Clone, Copy)]
struct View {
    query: Query,
    descending: bool,
    prefix_only: bool,
    selected: Option<Name>,
}

pub(super) struct Catalog {
    names: [Option<Name>; ROW_LIMIT],
    query: Query,
    rank: usize,
    descending: bool,
    prefix_only: bool,
    position: [u8; 8],
    previous: Option<View>,
}

impl Catalog {
    pub(super) const fn new() -> Self {
        Self { names: [None; ROW_LIMIT], query: Query::new(), rank: 0,
            descending: false, prefix_only: false, position: *b"00 OF 00", previous: None }
    }

    pub(super) fn refresh(&mut self, reply: &[u8]) -> bool {
        let prior = self.selected().copied();
        self.names.fill(None);
        self.rank = 0;
        self.position = *b"00 OF 00";
        let Some(raw) = reply.strip_prefix(&[CATALOG_REPLY]).filter(|raw| raw.len() <= CATALOG_LIMIT)
            else { return false; };
        let Ok(entries) = shared_listing::parse(raw) else { return false; };
        let mut count = 0;
        for entry in entries.into_iter().flatten() {
            if !entry.directory && entry.name.as_bytes().len() <= NAME_LIMIT {
                self.names[count] = Some(entry.name);
                count += 1;
            }
        }
        self.sort_names(count);
        self.reselect(prior);
        if let Some(previous) = &mut self.previous {
            if previous.selected.is_some_and(|name| !self.names.contains(&Some(name))) {
                previous.selected = None;
            }
        }
        true
    }

    fn sort_names(&mut self, count: usize) {
        let descending = self.descending;
        self.names[..count].sort_unstable_by(|a, b| {
            let (a, b) = (a.as_ref().unwrap().as_bytes(), b.as_ref().unwrap().as_bytes());
            let order = a.iter().map(u8::to_ascii_lowercase).cmp(b.iter().map(u8::to_ascii_lowercase))
                .then_with(|| a.cmp(b));
            if descending { order.reverse() } else { order }
        });
    }

    fn update_position(&mut self) {
        let count = self.matches().count();
        let index = if count == 0 { 0 } else { self.rank + 1 };
        self.position[0] = b'0' + (index / 10) as u8;
        self.position[1] = b'0' + (index % 10) as u8;
        self.position[6] = b'0' + (count / 10) as u8;
        self.position[7] = b'0' + (count % 10) as u8;
    }

    fn reselect(&mut self, prior: Option<Name>) {
        self.rank = prior.and_then(|prior| self.matches().position(|name| *name == prior))
            .unwrap_or(0);
        self.update_position();
    }

    pub(super) fn position(&self) -> &[u8] { &self.position }
    pub(super) fn rules(&self) -> &'static [u8] {
        match (self.prefix_only, self.descending) {
            (false, false) => b"CONTAINS A TO Z",
            (false, true) => b"CONTAINS Z TO A",
            (true, false) => b"PREFIX A TO Z",
            (true, true) => b"PREFIX Z TO A",
        }
    }

    fn remember(&mut self) {
        self.previous = Some(View { query: self.query, descending: self.descending,
            prefix_only: self.prefix_only, selected: self.selected().copied() });
    }

    pub(super) fn reset_rules(&mut self) -> bool {
        if self.query.bytes().is_empty() && !self.descending && !self.prefix_only {
            return false;
        }
        self.remember();
        let prior = self.selected().copied();
        self.query = Query::new();
        self.descending = false;
        self.prefix_only = false;
        let count = self.names.iter().flatten().count();
        self.sort_names(count);
        self.reselect(prior);
        true
    }

    pub(super) fn restore_rules(&mut self) -> bool {
        let Some(previous) = self.previous.take() else { return false; };
        self.query = previous.query;
        self.descending = previous.descending;
        self.prefix_only = previous.prefix_only;
        let count = self.names.iter().flatten().count();
        self.sort_names(count);
        self.reselect(previous.selected);
        true
    }

    pub(super) fn toggle_order(&mut self) {
        self.remember();
        let prior = self.selected().copied();
        self.descending = !self.descending;
        let count = self.names.iter().flatten().count();
        self.sort_names(count);
        self.reselect(prior);
    }

    pub(super) fn toggle_match(&mut self) {
        self.remember();
        let prior = self.selected().copied();
        self.prefix_only = !self.prefix_only;
        self.reselect(prior);
    }

    pub(super) fn edge(&mut self, last: bool) {
        self.rank = if last { self.matches().count().saturating_sub(1) } else { 0 };
        self.update_position();
    }

    fn matches(&self) -> impl Iterator<Item = &Name> {
        let query = self.query.bytes();
        self.names.iter().flatten().filter(move |entry|
            query.is_empty() || if self.prefix_only {
                entry.as_bytes().get(..query.len()).is_some_and(|part| part.eq_ignore_ascii_case(query))
            } else {
                entry.as_bytes().windows(query.len()).any(|part| part.eq_ignore_ascii_case(query))
            })
    }

    pub(super) fn is_empty(&self) -> bool { self.names[0].is_none() }

    pub(super) fn selected(&self) -> Option<&Name> { self.matches().nth(self.rank) }
    pub(super) fn query(&self) -> Query { self.query }
    pub(super) fn query_bytes(&self) -> &[u8] {
        if self.query.bytes().is_empty() { b"NO NAME FILTER" } else { self.query.bytes() }
    }
    pub(super) fn apply(&mut self, query: Query) {
        if self.query == query { return; }
        self.remember();
        self.query = query;
        self.rank = 0;
        self.update_position();
    }

    pub(super) fn step(&mut self, next: bool) {
        self.rank = if next { (self.rank + 1).min(self.matches().count().saturating_sub(1)) }
            else { self.rank.saturating_sub(1) };
        self.update_position();
    }
}
