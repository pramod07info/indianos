//! Text fields for the existing PID2-owned client surface.
//! These fields avoid the note, directory summary and lease evidence rows.
use crate::files_browser::{Browser, Order};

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
        lines[2].push(if browser.query().is_empty() { b"EMPTY DIRECTORY" } else { b"NO MATCH" });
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
