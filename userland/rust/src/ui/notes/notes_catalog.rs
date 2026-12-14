//! Session-only name picker over the existing shared directory. No file I/O.
use crate::terminal_fs::{Name, shared_listing::{self, CATALOG_LIMIT, CATALOG_REPLY, ROW_LIMIT}};
use super::NAME_LIMIT;

#[derive(Clone, Copy)]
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

pub(super) struct Catalog {
    names: [Option<Name>; ROW_LIMIT],
    query: Query,
    rank: usize,
}

impl Catalog {
    pub(super) const fn new() -> Self {
        Self { names: [None; ROW_LIMIT], query: Query::new(), rank: 0 }
    }

    pub(super) fn refresh(&mut self, reply: &[u8]) -> bool {
        let prior = self.selected().copied();
        self.names.fill(None);
        self.rank = 0;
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
        self.names[..count].sort_unstable_by(|a, b| {
            let (a, b) = (a.as_ref().unwrap().as_bytes(), b.as_ref().unwrap().as_bytes());
            a.iter().map(u8::to_ascii_lowercase).cmp(b.iter().map(u8::to_ascii_lowercase))
                .then_with(|| a.cmp(b))
        });
        if let Some(prior) = prior {
            let found = self.matches().position(|name| *name == prior);
            self.rank = found.unwrap_or(0);
        }
        true
    }

    fn matches(&self) -> impl Iterator<Item = &Name> {
        let query = self.query.bytes();
        self.names.iter().flatten().filter(move |entry|
            query.is_empty() || entry.as_bytes().windows(query.len()).any(|part|
                part.eq_ignore_ascii_case(query)))
    }

    pub(super) fn is_empty(&self) -> bool { self.names[0].is_none() }

    pub(super) fn selected(&self) -> Option<&Name> { self.matches().nth(self.rank) }
    pub(super) fn query(&self) -> Query { self.query }
    pub(super) fn apply(&mut self, query: Query) { self.query = query; self.rank = 0; }

    pub(super) fn step(&mut self, next: bool) {
        self.rank = if next { (self.rank + 1).min(self.matches().count().saturating_sub(1)) }
            else { self.rank.saturating_sub(1) };
    }
}
