//! Text fields for the existing PID2-owned client surface.
//! These fields avoid the note, directory summary and lease evidence rows.
use crate::files_browser::{Browser, Order, Scope};

const WIDTH: usize = 22;
pub const FIELD_ROWS: [u16; 7] = [2, 16, 30, 44, 58, 72, 86];
pub const FIELD_X: u16 = 18;
pub const FIELD_WIDTH: u16 = WIDTH as u16 * 12;

#[derive(Clone, Copy)]
pub struct Field { text: [u8; WIDTH], len: usize }
impl Field {
    const fn new() -> Self { Self { text: [b' '; WIDTH], len: 0 } }
    fn push(&mut self, text: &[u8]) {
        let len = text.len().min(WIDTH - self.len);
        self.text[self.len..self.len + len].copy_from_slice(&text[..len]);
        self.len += len;
    }
    fn number(&mut self, n: usize) {
        // The native listing budget bounds the maximum count at 18.
        if n >= 10 { self.push(&[b'0' + ((n / 10) % 10) as u8]); }
        self.push(&[b'0' + (n % 10) as u8]);
    }
    pub fn bytes(&self) -> &[u8] {
        // Native REPLACE_TEXT accepts spaces, but not a zero-length string.
        &self.text[..self.len.max(1)]
    }
}

pub fn fields(browser: &Browser, filtering: bool, preview: &[u8]) -> [Field; FIELD_ROWS.len()] {
    let mut lines = [Field::new(); FIELD_ROWS.len()];
    let (rows, first, total) = browser.page();
    lines[0].push(b"SHARED FILES");
    if filtering { lines[1].push(b"FIND "); }
    else { lines[1].push(match browser.order() {
        Order::Source => b"DISK ORDER  ",
        Order::NamesAscending => b"NAME A TO Z ",
        Order::NamesDescending => b"NAME Z TO A ",
        Order::DirectoriesFirst => b"FOLDERS FIRST ",
    }); }
    if filtering { lines[1].push(browser.query()); }
    else if total > 0 {
        lines[1].number(first + 1);
        lines[1].push(b"/");
        lines[1].number(total);
    }
    if total == 0 {
        lines[2].push(if browser.stats().2 == 0 { b"EMPTY DIRECTORY" }
            else if browser.scope() != Scope::All { b"NO MATCH IN THIS VIEW" } else { b"NO MATCH" });
    }
    for (i, entry) in rows.iter().enumerate() {
        if let Some(entry) = entry {
            let line = &mut lines[i + 2];
            line.push(if browser.selected() == Some(*entry) { b"> " } else { b"  " });
            line.push(if entry.directory { b"DIR " } else { b"FILE " });
            line.push(entry.name.as_bytes());
        }
    }
    lines[5].push(preview);
    lines[6].push(if filtering { b"TAB DONE  BS DELETE" } else { b"F FIND S SORT V CLOSE" });
    lines
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page { Listing, Details, Help, HelpKeys }

pub mod extra_fields {
    use super::{Browser, Field, Page, FIELD_ROWS};
    use crate::files_browser::{Match, Scope};

    pub fn match_label(mode: Match) -> &'static [u8] {
        match mode {
            Match::Contains => b"MATCH CONTAINS",
            Match::Prefix => b"MATCH PREFIX",
            Match::Suffix => b"MATCH SUFFIX",
            Match::Exact => b"MATCH EXACT",
        }
    }
    pub fn render(browser: &Browser, page: Page) -> [Field; FIELD_ROWS.len()] {
        let mut rows = [Field::new(); FIELD_ROWS.len()];
        if page == Page::Details {
            let (position, count, total) = browser.stats();
            rows[0].push(b"ENTRY DETAILS");
            if let Some(entry) = browser.selected() {
                let name = entry.name.as_bytes();
                rows[1].push(name);
                rows[2].push(if entry.directory { b"TYPE FOLDER" } else { b"TYPE FILE" });
                let extension = if entry.directory { None } else {
                    name.iter().rposition(|b| *b == b'.').filter(|i| *i > 0 && i + 1 < name.len()).map(|i| &name[i + 1..])
                };
                rows[3].push(b"EXT ");
                rows[3].push(extension.unwrap_or(b"NONE"));
            } else { rows[1].push(b"NO SELECTED ENTRY"); }
            rows[4].push(b"ROW ");
            rows[4].number(position);
            rows[4].push(b"/");
            rows[4].number(count);
            rows[4].push(b"  TOTAL ");
            rows[4].number(total);
            rows[5].push(match browser.scope() {
                Scope::All => b"SCOPE ALL",
                Scope::Files => b"SCOPE FILES",
                Scope::Folders => b"SCOPE FOLDERS",
            });
            rows[6].push(b"TAB BACK");
            return rows;
        }
        let labels: [&[u8]; 7] = if page == Page::HelpKeys {
            [b"FILES HELP 2/2", b"B MARK J JUMP U CLEAR", b"G FIRST E LAST", b"N NEXT P PREV PAGE",
             b"I ENTRY DETAILS", b"ENTER PREVIEW", b"H PAGE 1 TAB BACK"]
        } else {
            [b"FILES HELP 1/2", b"1 ALL 2 FILES 3 DIRS", b"F FIND K MATCH MODE", b"X RESET FILTERS",
             b"UP CANCELS FIND EDIT", b"S SORT R REFRESH", b"H PAGE 2 TAB BACK"]
        };
        for (row, label) in rows.iter_mut().zip(labels) { row.push(label); }
        rows
    }
}
