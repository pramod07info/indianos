//! Canonical parser for complete directory snapshots, shared by Files and Notes.
use super::Name;

pub const BYTE_LIMIT: usize = 72;
pub const ROW_LIMIT: usize = BYTE_LIMIT / 4;
pub const CATALOG_REQUEST: &[u8] = b"J";
pub const CATALOG_REPLY: u8 = b'J';
pub const CATALOG_LIMIT: usize = 63; // 64-byte authenticated message, minus tag.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry { pub directory: bool, pub name: Name }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { TooLong, Malformed, Duplicate }

pub fn parse(listing: &[u8]) -> Result<[Option<Entry>; ROW_LIMIT], Error> {
    if listing.len() > BYTE_LIMIT { return Err(Error::TooLong); }
    let mut entries = [None; ROW_LIMIT];
    if listing.is_empty() { return Ok(entries); }
    let records = listing.strip_suffix(b"\n").ok_or(Error::Malformed)?;
    for (i, row) in records.split(|&b| b == b'\n').enumerate() {
        if i >= ROW_LIMIT { return Err(Error::Malformed); }
        let directory = if row.starts_with(b"f:") { false }
            else if row.starts_with(b"d:") { true }
            else { return Err(Error::Malformed); };
        let name = Name::parse(&row[2..]).ok_or(Error::Malformed)?;
        if entries[..i].iter().flatten().any(|old: &Entry| old.name == name) {
            return Err(Error::Duplicate);
        }
        entries[i] = Some(Entry { directory, name });
    }
    Ok(entries)
}
