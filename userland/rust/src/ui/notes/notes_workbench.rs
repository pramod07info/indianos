//! The Notes workbench transforms an in-memory draft. It has no access to
//! filesystem commands, process identities, or the Terminal broker.
use crate::terminal_fs::MAX_DATA;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Text {
    bytes: [u8; MAX_DATA],
    len: usize,
    cursor: usize,
}

impl Text {
    const EMPTY: Self = Self { bytes: [0; MAX_DATA], len: 0, cursor: 0 };

    fn slice(&self) -> &[u8] { &self.bytes[..self.len] }

    fn push(&mut self, byte: u8) {
        if self.len < MAX_DATA {
            self.bytes[self.len] = byte;
            self.len += 1;
            self.cursor = self.len;
        }
    }

    // Query and replacement entry share explicit overflow acknowledgement.
    // Unlike the draft's ordinary character editor, no truncated input may
    // reach a search result or mutation preview.
    fn edit_review(&mut self, rejected: &mut bool, raw: u8) {
        if matches!(raw,8|127) {
            if *rejected { *rejected=false; }
            else { self.remove(self.len.saturating_sub(1)); }
        } else if !*rejected {
            if self.len==MAX_DATA { *rejected=true; }
            else { self.push(raw); }
        }
    }

    fn remove(&mut self, at: usize) {
        if at < self.len {
            self.bytes.copy_within(at + 1..self.len, at);
            self.len -= 1;
            self.bytes[self.len] = 0;
            self.cursor = self.cursor.min(self.len);
        }
    }
}

#[derive(Clone, Copy)]
enum Transform {
    Upper, Lower, Title, Sentence, TrimStart, TrimEnd, Trim, Collapse, StripSpaces,
}

const TRANSFORMS: &[(Transform, &[u8])] = &[
    (Transform::Upper, b"UPPERCASE PREVIEW"),
    (Transform::Lower, b"LOWERCASE PREVIEW"),
    (Transform::Title, b"TITLE CASE PREVIEW"),
    (Transform::Sentence, b"SENTENCE CASE PREVIEW"),
    (Transform::TrimStart, b"TRIM LEADING SPACES"),
    (Transform::TrimEnd, b"TRIM TRAILING SPACES"),
    (Transform::Trim, b"TRIM BOTH ENDS"),
    (Transform::Collapse, b"COLLAPSE SPACES"),
    (Transform::StripSpaces, b"REMOVE ALL SPACES"),
];

impl Transform {
    fn apply(self, source: Text) -> Text {
        let mut out = Text::EMPTY;
        let input = source.slice();
        let start = if matches!(self, Self::TrimStart | Self::Trim) {
            input.iter().position(|&b| b != b' ').unwrap_or(input.len())
        } else { 0 };
        let end = if matches!(self, Self::TrimEnd | Self::Trim) {
            input.iter().rposition(|&b| b != b' ').map_or(start, |i| i + 1)
        } else { input.len() };
        let mut capitalize = true;
        for &byte in &input[start..end] {
            match self {
                Self::Upper => out.push(byte.to_ascii_uppercase()),
                Self::Lower => out.push(byte.to_ascii_lowercase()),
                Self::Title | Self::Sentence => {
                    if byte.is_ascii_alphabetic() {
                        out.push(if capitalize { byte.to_ascii_uppercase() } else { byte.to_ascii_lowercase() });
                        capitalize = false;
                    } else {
                        out.push(byte);
                        if (matches!(self, Self::Title) && byte == b' ')
                            || (matches!(self, Self::Sentence) && matches!(byte, b'.' | b'!' | b'?')) {
                            capitalize = true;
                        }
                    }
                }
                Self::Collapse if byte == b' ' && out.slice().last() == Some(&b' ') => {}
                Self::StripSpaces if byte == b' ' => {}
                _ => out.push(byte),
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RangeEdit { Upper, Lower, Compact, Delete }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HistorySource { Undo, Redo, Entry }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DiffSource { History(HistorySource), Checkpoint }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectionReturn { Match(usize), Word(usize) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page { Edit, Insert, Cleanup, Counts, Composition, Clear, Keys(u8), FindQuery, FindResults, MatchInfo, ReplaceText, ReplacePreview, ReplaceAllText, ReplaceAllPreview, SelectRange, RangeCounts, PastePreview, Checkpoint, WordTools, WordPreview(bool), WordNav, Separators, SeparatorPreview, SwapPreview, RangePreview(RangeEdit), CheckpointCompare, HistoryReview(HistorySource), HistoryCompare(HistorySource), DiffInspect(DiffSource) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Result { Paint, Use, Cancel }

pub(super) struct Workbench {
    page: Page,
    text: Text,
    entry: Text,
    undo: Option<Text>,
    redo: Option<Text>,
    transform: usize,
    preview: Text,
    stats: [[u8; 22]; 3],
    indicator: [u8; 22],
    hint: &'static [u8],
    find: Find,
    replacement: Text,
    input_rejected: bool,
    selection_end: usize,
    selection_return: Option<SelectionReturn>,
    clip: Text,
    nav_index: usize,
    checkpoint: Option<Text>,
}

const KEYS: &[(&[u8], &[u8], &[u8])] = &[
    (b"EDIT KEYS 1 OF 17", b"UP LEFT DOWN RIGHT", b"H START E END"),
    (b"EDIT KEYS 2 OF 17", b"P PREV W NEXT WORD", b"I INSERT TAB TO EDIT"),
    (b"EDIT KEYS 3 OF 17", b"B BACKSPACE X DELETE", b"U UNDO Y REDO"),
    (b"EDIT KEYS 4 OF 17", b"K CLEAR F RESET", b"ENTER USE Q CANCEL"),
    (b"EDIT KEYS 5 OF 17", b"2 CLEAN 3 INFO 5 FIND", b"ARROWS PICK R REPLACE"),
    (b"EDIT KEYS 6 OF 17", b"C CASE E EDIT QUERY", b"ENTER JUMP TAB BACK"),
    (b"EDIT KEYS 7 OF 17", b"6 SELECT Y COPY X CUT", b"V PASTE C PREVIEW"),
    (b"EDIT KEYS 8 OF 17", b"7 DRAFT CHECKPOINT", b"S KEEP ENTER RESTORE"),
    (b"EDIT KEYS 9 OF 17", b"8 DRAFT WORD TOOLS", b"D DUPLICATE X DELETE"),
    (b"EDIT KEYS 10 OF 17", b"9 WORD NAV 0 SEPARATOR", b"H/E ARROWS S ENTER"),
    (b"EDIT KEYS 11 OF 17", b"8 THEN S SWAPS WORDS", b"TAB CANCEL ENTER USE"),
    (b"EDIT KEYS 12 OF 17", b"6 I INFO U/L/S/D", b"CASE SPACES OR DELETE"),
    (b"EDIT KEYS 13 OF 17", b"7 THEN D COMPARES", b"ENTER JUMP TAB BACK"),
    (b"EDIT KEYS 14 OF 17", b"FIND H FIRST L LAST", b"M MATCH A REPLACE ALL"),
    (b"EDIT KEYS 15 OF 17", b"W WHOLE WORD ON/OFF", b"C CASE E EDIT QUERY"),
    (b"EDIT KEYS 16 OF 17", b"J REVIEW U Y F PICKS", b"D DIFF ENTER APPLY"),
    (b"EDIT KEYS 17 OF 17", b"DIFF I INSPECT COLUMNS", b"H E ARROWS TAB BACK"),
];

fn pair<const N: usize>(label: &[u8; N], at: usize, n: usize) -> [u8; 22] {
    let mut line = [b' '; 22];
    line[..N].copy_from_slice(label);
    decimal(&mut line, at, n);
    line
}

fn decimal(line: &mut [u8], at: usize, n: usize) {
    line[at] = b'0' + (n / 10) as u8;
    line[at + 1] = b'0' + (n % 10) as u8;
}

/// Draft-only ASCII search. Offsets are recalculated from the current draft;
/// no file data or permissions are accessed by this view.
struct Find {
    query: Text,
    offsets: [u8; MAX_DATA],
    count: usize,
    selected: usize,
    exact_case: bool,
    whole_word: bool,
}

impl Find {
    const EMPTY: Self = Self { query: Text::EMPTY, offsets: [0; MAX_DATA],
        count: 0, selected: 0, exact_case: false, whole_word: false };

    fn scan(&mut self, draft: &[u8]) {
        let query = self.query.slice();
        self.count = 0;
        self.selected = 0;
        if query.is_empty() { return; }
        for (offset, _) in draft.windows(query.len()).enumerate() {
            if crate::long_document::ascii_match::at(draft,query,offset,self.exact_case,self.whole_word) {
                self.offsets[self.count] = offset as u8;
                self.count += 1;
            }
        }
    }

    fn offset(&self) -> Option<usize> {
        (self.selected < self.count).then(|| self.offsets[self.selected] as usize)
    }
}

impl Workbench {
    pub(super) const fn empty() -> Self {
        Self { page: Page::Edit, text: Text::EMPTY, entry: Text::EMPTY, undo: None,
            redo: None, transform: 0, preview: Text::EMPTY, stats: [[b' '; 22]; 3],
            indicator: [b' '; 22], hint: b"4 KEYS J REVIEW", find: Find::EMPTY,
            replacement: Text::EMPTY, input_rejected: false, selection_end: 0, selection_return: None, clip: Text::EMPTY, checkpoint: None, nav_index: 0 }
    }

    pub(super) fn start(&mut self, bytes: &[u8]) {
        *self = Self::empty();
        for &byte in bytes { self.text.push(byte); }
        self.entry = self.text;
        self.update();
    }

    pub(super) fn text(&self) -> &[u8] { self.text.slice() }

    pub(super) fn fields(&self) -> [&[u8]; 4] {
        match self.page {
            Page::Edit => [b"NOTES EDIT TOOLS", self.text(), &self.indicator, self.hint],
            Page::Insert => [b"INSERT AT CURSOR", self.text(), &self.indicator, self.hint],
            Page::Cleanup => [TRANSFORMS[self.transform].1, self.preview.slice(),
                b"UP DOWN PICK ENTER USE", self.hint],
            Page::Counts => [b"NOTE TEXT COUNTS", &self.stats[0], &self.stats[1], self.hint],
            Page::Composition => [b"NOTE COMPOSITION", &self.stats[0], &self.stats[1], &self.stats[2]],
            Page::SelectRange => {
                let (start, end) = self.selection();
                [b"SELECT DRAFT RANGE", &self.text()[start..end], &self.stats[0], self.hint]
            }
            Page::RangeCounts => [&self.stats[2], &self.stats[0], &self.stats[1], b"TAB BACK NO EDIT"],
            Page::PastePreview => [b"PASTE DRAFT PREVIEW",
                if self.paste_candidate().is_ok(){self.preview.slice()}else{self.clip.slice()},
                &self.stats[0], self.hint],
            Page::RangePreview(edit) => [
                match edit {
                    RangeEdit::Upper => b"RANGE UPPERCASE",
                    RangeEdit::Lower => b"RANGE LOWERCASE",
                    RangeEdit::Compact => b"RANGE COMPACT SPACES",
                    RangeEdit::Delete => b"DELETE RANGE PREVIEW",
                },
                self.preview.slice(), b"ENTER APPLY TAB BACK", b"DRAFT ONLY NOT SAVED"],
            Page::HistoryReview(source) => {
                let title = match source {
                    HistorySource::Undo => b"UNDO DRAFT PREVIEW".as_slice(),
                    HistorySource::Redo => b"REDO DRAFT PREVIEW",
                    HistorySource::Entry => b"ENTRY DRAFT PREVIEW",
                };
                match self.history_snapshot(source) {
                    Some(snapshot) => [title, snapshot.slice(), &self.stats[0],
                        b"ENTER APPLY D DIFF"],
                    None => [title, b"NO SNAPSHOT", b"U UNDO Y REDO F ENTRY", b"TAB BACK"],
                }
            },
            Page::HistoryCompare(source) => {
                let title = match source {
                    HistorySource::Undo => b"UNDO DRAFT DIFFERENCE".as_slice(),
                    HistorySource::Redo => b"REDO DRAFT DIFFERENCE",
                    HistorySource::Entry => b"ENTRY DRAFT DIFFERENCE",
                };
                [title, self.text(), self.history_snapshot(source).map_or(&b""[..], Text::slice),
                    &self.stats[0]]
            },
            Page::DiffInspect(source) => [
                match source { DiffSource::History(_) => b"HISTORY DIFF INSPECT".as_slice(),
                    DiffSource::Checkpoint => b"CHECKPOINT DIFF LIST" },
                &self.stats[0], &self.stats[1], b"H E ARROWS TAB BACK"],
            Page::CheckpointCompare => [b"CHECKPOINT DIFFERENCE", self.text(),
                self.checkpoint.as_ref().map_or(&b""[..], Text::slice), &self.stats[0]],
            Page::WordNav => [b"DRAFT WORD NAVIGATOR",
                self.indexed_word(self.nav_index).map_or(&b"NO WORDS IN DRAFT"[..], |(lo, hi)| &self.text()[lo..hi]),
                &self.stats[0], b"H/E ENDS S SEL ENTER"],
            Page::Separators => [b"INSERT SEPARATOR", b"1 DASH 2 SLASH 3 COLON", &self.indicator, self.hint],
            Page::SeparatorPreview => [b"SEPARATOR PREVIEW", self.preview.slice(),
                b"ENTER APPLY TAB BACK", b"DRAFT ONLY NOT SAVED"],
            Page::SwapPreview => [b"SWAP WORDS PREVIEW", self.preview.slice(),
                b"ENTER APPLY TAB BACK", b"DRAFT ONLY NOT SAVED"],
            Page::WordTools => [b"DRAFT WORD TOOLS",
                self.word_range().map_or(&b"NO WORD AT CURSOR"[..], |(start, end)| &self.text()[start..end]),
                b"D DUPLICATE X DELETE", self.hint],
            Page::WordPreview(duplicate) => [
                if duplicate { b"DUPLICATE WORD PREVIEW" } else { b"DELETE WORD PREVIEW" },
                self.preview.slice(), b"ENTER APPLY TAB BACK", b"DRAFT ONLY NOT SAVED"],
            Page::Checkpoint => match self.checkpoint.as_ref() {
                Some(snapshot) => [b"DRAFT CHECKPOINT", snapshot.slice(), &self.stats[0], self.hint],
                None => [b"DRAFT CHECKPOINT", b"NO CHECKPOINT YET", b"NOT SAVED TO DISK", self.hint],
            },
            Page::FindQuery => [b"FIND IN DRAFT", self.find.query.slice(),
                b"SEARCH CURRENT DRAFT", self.hint],
            Page::FindResults => [b"FIND RESULTS", self.text(), &self.stats[0], self.hint],
            Page::MatchInfo => [b"SELECTED DRAFT MATCH", self.find.offset().map_or(&b""[..],
                |i| &self.text()[i..i + self.find.query.len]), &self.stats[0], b"H/L S SELECT TAB BACK"],
            Page::ReplaceText => [b"REPLACE MATCH", self.replacement.slice(),
                b"EMPTY REMOVES MATCH", self.hint],
            Page::ReplacePreview => [b"REPLACEMENT PREVIEW", self.preview.slice(),
                b"ENTER APPLY TAB BACK", b"DRAFT ONLY NOT SAVED"],
            Page::ReplaceAllText => [b"REPLACE ALL MATCHES", self.replacement.slice(),
                b"EMPTY REMOVES MATCHES", self.hint],
            Page::ReplaceAllPreview => [b"REPLACE ALL PREVIEW", self.preview.slice(),
                &self.stats[1], b"ENTER APPLY TAB BACK"],
            Page::Clear => [b"CLEAR DRAFT TEXT", b"Y CLEARS TEXT", b"ENTER CANCELS", b"NO FILE IS CHANGED"],
            Page::Keys(i) => [KEYS[i as usize].0, KEYS[i as usize].1, KEYS[i as usize].2,
                b"ARROWS PAGE TAB BACK"],
        }
    }

    fn update(&mut self) {
        self.indicator = pair(b"COL 00 USED 00/20", 4, self.text.cursor + 1);
        decimal(&mut self.indicator, 12, self.text.len);
        if self.page == Page::WordNav {
            let total = self.word_total();
            self.stats[0] = pair(b"WORD 00 OF 00 COL 00", 5, if total == 0 { 0 } else { self.nav_index + 1 });
            decimal(&mut self.stats[0], 11, total);
            let column=self.indexed_word(self.nav_index).map_or(0, |(start,_)|start+1);
            decimal(&mut self.stats[0], 18, column);
        } else if self.page == Page::SelectRange {
            let (start, end) = self.selection();
            self.stats[0] = if end == start { *b"NO TEXT SELECTED      " } else {
                let mut row = pair(b"COL 00-00 LEN 00", 4, start + 1);
                decimal(&mut row, 7, end);
                decimal(&mut row, 14, end - start);
                row
            };
        } else if self.page==Page::PastePreview {
            self.stats[0]=pair(b"CLIP 00 AT COL 00",5,self.clip.len);
            decimal(&mut self.stats[0],15,self.text.cursor+1);
        } else if matches!(self.page, Page::FindResults | Page::MatchInfo) {
            self.stats[0] = if let Some(i) = self.find.offset() {
                let mut row = pair(b"00/00 COL 00 CI", 0, self.find.selected + 1);
                decimal(&mut row, 3, self.find.count);
                decimal(&mut row, 10, i + 1);
                if self.find.exact_case { row[13..15].copy_from_slice(b"CS"); }
                if self.find.whole_word { row[16..17].copy_from_slice(b"W"); }
                row
            } else if self.find.whole_word { *b"NO WHOLE WORD MATCH   " }
            else if self.find.exact_case { *b"NO EXACT CASE MATCH   " }
            else { *b"NO MATCHES IN DRAFT   " };
        } else if let Page::HistoryReview(source) = self.page {
            if let Some(snapshot) = self.history_snapshot(source).copied() {
                self.stats[0] = pair(b"COL 00 USED 00/20", 4, snapshot.cursor + 1);
                decimal(&mut self.stats[0], 12, snapshot.len);
            }
        } else if let Page::HistoryCompare(source) = self.page {
            self.stats[0] = Self::inspect_hint(self.diff_column(DiffSource::History(source), 0).1);
        } else if self.page == Page::CheckpointCompare {
            self.stats[0] = Self::inspect_hint(self.checkpoint_difference());
        } else if let Page::DiffInspect(source) = self.page {
            let (count, offset, current, target) = self.diff_column(source, self.nav_index);
            self.stats[0] = if let Some(i) = offset {
                let mut row = pair(b"DIFF 00/00 COL 00", 5, self.nav_index + 1);
                decimal(&mut row, 8, count);
                decimal(&mut row, 15, i + 1);
                row
            } else { *b"NO TEXT DIFFERENCE    " };
            self.stats[1] = *b"CUR -- TARGET -- HEX  ";
            if offset.is_some() {
                Self::hex_byte(&mut self.stats[1][4..6], current);
                Self::hex_byte(&mut self.stats[1][14..16], target);
            }
        } else if self.page == Page::Checkpoint {
            if let Some(snapshot) = self.checkpoint {
                self.stats[0] = pair(b"COL 00 USED 00/20", 4, snapshot.cursor + 1);
                decimal(&mut self.stats[0], 12, snapshot.len);
            }
        } else if self.page == Page::Cleanup {
            self.preview = TRANSFORMS[self.transform].0.apply(self.text);
        } else if self.page == Page::Counts {
            let words = self.text.slice().split(|&byte| byte == b' ')
                .filter(|token| !token.is_empty()).count();
            self.stats[0] = pair(b"USED 00 FREE 00", 5, self.text.len);
            decimal(&mut self.stats[0], 13, MAX_DATA - self.text.len);
            self.stats[1] = pair(b"WORDS 00", 6, words);
        } else if matches!(self.page, Page::Composition | Page::RangeCounts) {
            // Use the same definition of letter/digit/space/symbol for both
            // the complete draft and the exact selected substring.
            let input = if self.page == Page::RangeCounts {
                let (start,end)=self.selection(); &self.text.slice()[start..end]
            } else { self.text.slice() };
            let spaces = input.iter().filter(|&&b| b == b' ').count();
            let letters = input.iter().filter(|b| b.is_ascii_alphabetic()).count();
            let digits = input.iter().filter(|b| b.is_ascii_digit()).count();
            self.stats[0] = pair(b"LETTERS 00 DIGITS 00", 8, letters);
            decimal(&mut self.stats[0], 18, digits);
            self.stats[1] = pair(b"SPACES 00 SYMBOLS 00", 7, spaces);
            decimal(&mut self.stats[1], 18, input.len() - spaces - letters - digits);
            if self.page == Page::RangeCounts {
                let words=input.split(|&byte| byte==b' ').filter(|token| !token.is_empty()).count();
                self.stats[2]=pair(b"RANGE WORDS 00",12,words);
                return;
            }
            let at = self.entry.slice().iter().zip(input).position(|(a,b)| a != b)
                .or_else(|| (self.entry.len != input.len()).then_some(self.entry.len.min(input.len())));
            self.stats[2] = at.map_or(*b"NO DRAFT CHANGE       ", |i| {
                pair(b"FIRST CHANGE COL 00", 17, i + 1)
            });
        }
    }

    fn apply(&mut self, next: Text) -> bool {
        if self.text.slice() == next.slice() { return false; }
        self.undo = Some(self.text);
        self.text = next;
        self.redo = None;
        true
    }

    fn inspect_hint(offset: Option<usize>) -> [u8; 22] {
        let mut row = offset.map_or(*b"NO TEXT DIFFERENCE    ",
            |i| pair(b"FIRST DIFF COL 00", 15, i + 1));
        row[19] = b'I';
        row
    }

    // Compare exact columns, not inferred insertions or deletions. Missing
    // bytes remain distinct from a real space, and the inspection index is
    // independent from draft cursor, saved checkpoint and undo/redo.
    fn diff_column(&self, source: DiffSource, index: usize) -> (usize, Option<usize>, Option<u8>, Option<u8>) {
        let snapshot = match source {
            DiffSource::History(history) => self.history_snapshot(history),
            DiffSource::Checkpoint => self.checkpoint.as_ref(),
        };
        let Some(snapshot) = snapshot else { return (0, None, None, None); };
        let mut count = 0;
        let mut selected = (None, None, None);
        for i in 0..self.text.len.max(snapshot.len) {
            let current = self.text().get(i).copied();
            let target = snapshot.slice().get(i).copied();
            if current != target {
                if count == index { selected = (Some(i), current, target); }
                count += 1;
            }
        }
        (count, selected.0, selected.1, selected.2)
    }

    fn hex_byte(out: &mut [u8], byte: Option<u8>) {
        if let Some(byte) = byte {
            let digits = b"0123456789ABCDEF";
            out[0] = digits[(byte >> 4) as usize];
            out[1] = digits[(byte & 15) as usize];
        }
    }

    fn history_snapshot(&self, source: HistorySource) -> Option<&Text> {
        match source {
            HistorySource::Undo => self.undo.as_ref(),
            HistorySource::Redo => self.redo.as_ref(),
            HistorySource::Entry => Some(&self.entry),
        }
    }

    fn apply_history(&mut self, source: HistorySource) {
        self.hint = match source {
            HistorySource::Undo => {
                if let Some(undo) = self.undo.take() {
                    self.redo = Some(self.text);
                    self.text = undo;
                    b"CHANGE UNDONE"
                } else { b"NO CHANGE TO UNDO" }
            },
            HistorySource::Redo => {
                if let Some(redo) = self.redo.take() {
                    self.undo = Some(self.text);
                    self.text = redo;
                    b"CHANGE REDONE"
                } else { b"NO CHANGE TO REDO" }
            },
            HistorySource::Entry => {
                if self.apply(self.entry) { b"ENTRY TEXT RESTORED" }
                else { b"DRAFT UNCHANGED" }
            },
        };
    }

    fn cursor(&mut self, key: u8) {
        let mut i = self.text.cursor;
        let line = self.text.slice();
        match key {
            0x10 => i = i.saturating_sub(1),
            0x0e => i = (i + 1).min(line.len()),
            b'h' => i = 0,
            b'e' => i = line.len(),
            b'p' => {
                while i > 0 && line[i - 1] == b' ' { i -= 1; }
                while i > 0 && line[i - 1] != b' ' { i -= 1; }
            }
            b'w' => {
                while i < line.len() && line[i] != b' ' { i += 1; }
                while i < line.len() && line[i] == b' ' { i += 1; }
            }
            _ => {}
        }
        self.text.cursor = i;
    }

    fn delete(&mut self, forward: bool) {
        let mut next = self.text;
        if forward {
            next.remove(next.cursor);
        } else if next.cursor > 0 {
            next.cursor -= 1;
            next.remove(next.cursor);
        }
        self.hint = if self.apply(next) { b"TEXT REMOVED" } else { b"NOTHING TO DELETE" };
    }

    fn word_range(&self) -> Option<(usize, usize)> {
        let line = self.text();
        let mut start = if self.text.cursor == line.len() { self.text.cursor.checked_sub(1)? }
            else { self.text.cursor };
        if line[start] == b' ' { return None; }
        let mut end = start + 1;
        while start > 0 && line[start - 1] != b' ' { start -= 1; }
        while end < line.len() && line[end] != b' ' { end += 1; }
        Some((start, end))
    }

    fn preview_word(&mut self, duplicate: bool) {
        let Some((start, end)) = self.word_range() else {
            self.hint = b"MOVE CURSOR TO WORD";
            return;
        };
        let line = self.text();
        let mut next = Text::EMPTY;
        if duplicate {
            if line.len() + (end - start) + 1 > MAX_DATA {
                self.hint = b"DRAFT LIMIT 20 CHARS";
                return;
            }
            for &byte in &line[..end] { next.push(byte); }
            next.push(b' ');
            for &byte in &line[start..end] { next.push(byte); }
            let cursor = next.len;
            for &byte in &line[end..] { next.push(byte); }
            next.cursor = cursor;
        } else {
            // Remove at most one separator so unrelated spacing is retained.
            let (lo, hi) = if end < line.len() { (start, end + 1) }
                else if start > 0 { (start - 1, end) }
                else { (start, end) };
            for &byte in line[..lo].iter().chain(&line[hi..]) { next.push(byte); }
            next.cursor = lo;
        }
        self.preview = next;
        self.page = Page::WordPreview(duplicate);
    }

    fn word_total(&self) -> usize {
        self.text().split(|&byte| byte == b' ').filter(|word| !word.is_empty()).count()
    }

    fn indexed_word(&self, index: usize) -> Option<(usize, usize)> {
        let mut words = 0;
        let line = self.text();
        for lo in 0..line.len() {
            if line[lo] != b' ' && (lo == 0 || line[lo - 1] == b' ') {
                if words == index {
                    let mut hi = lo + 1;
                    while hi < line.len() && line[hi] != b' ' { hi += 1; }
                    return Some((lo, hi));
                }
                words += 1;
            }
        }
        None
    }

    fn preview_separator(&mut self, literal: &[u8]) {
        let at = self.text.cursor;
        if self.text.len + literal.len() > MAX_DATA {
            self.hint = b"DRAFT LIMIT 20 CHARS";
            return;
        }
        let mut next = Text::EMPTY;
        for &byte in self.text()[..at].iter().chain(literal).chain(&self.text()[at..]) {
            next.push(byte);
        }
        next.cursor = at + literal.len();
        self.preview = next;
        self.page = Page::SeparatorPreview;
    }

    fn preview_swap_words(&mut self) {
        let Some((lo, hi)) = self.word_range() else {
            self.hint = b"MOVE CURSOR TO WORD";
            return;
        };
        let line = self.text();
        let mut next_lo = hi;
        while next_lo < line.len() && line[next_lo] == b' ' { next_lo += 1; }
        if next_lo == line.len() {
            self.hint = b"NO NEXT WORD";
            return;
        }
        let mut next_hi = next_lo + 1;
        while next_hi < line.len() && line[next_hi] != b' ' { next_hi += 1; }
        let mut next = Text::EMPTY;
        for &byte in line[..lo].iter().chain(&line[next_lo..next_hi]).chain(&line[hi..next_lo])
            .chain(&line[lo..hi]).chain(&line[next_hi..]) { next.push(byte); }
        next.cursor = lo;
        self.preview = next;
        self.page = Page::SwapPreview;
    }

    fn selection(&self) -> (usize, usize) {
        (self.text.cursor.min(self.selection_end), self.text.cursor.max(self.selection_end))
    }

    fn preview_range_edit(&mut self, edit: RangeEdit) {
        let (start, end) = self.selection();
        if start == end {
            self.hint = b"SELECT TEXT FIRST";
            return;
        }
        let source = self.text();
        let mut next = Text::EMPTY;
        for &byte in &source[..start] { next.push(byte); }
        let mut previous_space = false;
        for &byte in &source[start..end] {
            match edit {
                RangeEdit::Upper => next.push(byte.to_ascii_uppercase()),
                RangeEdit::Lower => next.push(byte.to_ascii_lowercase()),
                RangeEdit::Compact if byte == b' ' && previous_space => {},
                RangeEdit::Compact => next.push(byte),
                RangeEdit::Delete => {},
            }
            previous_space = byte == b' ';
        }
        let cursor = next.len;
        for &byte in &source[end..] { next.push(byte); }
        next.cursor = cursor;
        self.preview = next;
        self.page = Page::RangePreview(edit);
    }

    fn checkpoint_difference(&self) -> Option<usize> {
        self.diff_column(DiffSource::Checkpoint, 0).1
    }

    fn select_exact_range(&mut self, start: usize, end: usize, origin: SelectionReturn) {
        if start < end && end <= self.text.len {
            self.selection_return = Some(origin);
            self.text.cursor = start;
            self.selection_end = end;
            self.page = Page::SelectRange;
            self.hint = b"I INFO Y COPY X CUT";
        }
    }

    fn finish_selection(&mut self) {
        if matches!(self.selection_return.take(), Some(SelectionReturn::Match(_))) {
            self.find = Find::EMPTY;
            self.replacement = Text::EMPTY;
        }
        self.page = Page::Edit;
    }

    fn copy_range(&mut self, cut: bool) {
        let (start, end) = self.selection();
        if start == end {
            self.hint = b"SELECT SOME TEXT FIRST";
            return;
        }
        let mut clip = Text::EMPTY;
        for &byte in &self.text.slice()[start..end] { clip.push(byte); }
        self.clip = clip;
        if cut {
            let mut next = self.text;
            let remaining = next.len - (end - start);
            next.bytes.copy_within(end..next.len, start);
            next.bytes[remaining..next.len].fill(0);
            next.len = remaining;
            next.cursor = start;
            self.apply(next);
        } else {
            self.text.cursor = self.selection_end;
        }
        self.finish_selection();
        self.hint = if cut { b"RANGE CUT V TO PASTE" } else { b"RANGE COPIED V PASTE" };
    }

    fn paste_candidate(&self) -> core::result::Result<Text,&'static [u8]> {
        if self.clip.len==0 {return Err(b"LOCAL CLIP IS EMPTY");}
        if self.clip.len>MAX_DATA-self.text.len {return Err(b"PASTE NEEDS MORE SPACE");}
        let mut next=self.text;
        let end=next.cursor+self.clip.len;
        next.bytes.copy_within(next.cursor..next.len,end);
        next.bytes[next.cursor..end].copy_from_slice(self.clip.slice());
        next.len+=self.clip.len;next.cursor=end;
        Ok(next)
    }

    fn paste(&mut self) {
        match self.paste_candidate(){
            Ok(next)=>{self.apply(next);self.hint=b"PASTED INTO DRAFT";}
            Err(message)=>self.hint=message,
        }
    }

    fn preview_paste(&mut self) {
        self.page=Page::PastePreview;
        match self.paste_candidate(){
            Ok(next)=>{self.preview=next;self.hint=b"ENTER PASTE TAB BACK";}
            Err(message)=>{self.preview=Text::EMPTY;self.hint=message;}
        }
    }

    fn end_find(&mut self, jumped: bool) {
        self.find = Find::EMPTY;
        self.replacement = Text::EMPTY;
        self.input_rejected = false;
        self.preview = Text::EMPTY;
        self.page = Page::Edit;
        self.hint = if jumped { b"CURSOR AT MATCH" } else { b"FIND CANCELED" };
    }

    fn scan_draft(&mut self) {
        self.find.scan(self.text.slice());
        self.page = Page::FindResults;
        self.hint = b"C CASE E EDIT TAB BACK";
    }

    fn replacement_preview(&self) -> Option<Text> {
        let start = self.find.offset()?;
        let end = start + self.find.query.len;
        if self.text.len - self.find.query.len + self.replacement.len > MAX_DATA {
            return None;
        }
        let mut next = Text::EMPTY;
        for &byte in self.text()[..start].iter()
            .chain(self.replacement.slice()).chain(&self.text()[end..])
        {
            next.push(byte);
        }
        next.cursor = start + self.replacement.len;
        Some(next)
    }

    // Rebuild from the original draft left-to-right. Overlapping occurrences
    // are skipped, and replacement bytes are never searched again.
    fn replacement_all_preview(&self) -> Option<(Text, usize)> {
        if self.find.count == 0 || self.find.query.len == 0 { return None; }
        let mut next = Text::EMPTY;
        let mut source = 0;
        let mut count = 0;
        let mut cursor = 0;
        for &offset in &self.find.offsets[..self.find.count] {
            let start = offset as usize;
            if start < source { continue; }
            let prefix = &self.text()[source..start];
            if next.len + prefix.len() + self.replacement.len > MAX_DATA { return None; }
            for &byte in prefix.iter().chain(self.replacement.slice()) { next.push(byte); }
            cursor = next.len;
            source = start + self.find.query.len;
            count += 1;
        }
        let tail = &self.text()[source..];
        if next.len + tail.len() > MAX_DATA { return None; }
        for &byte in tail { next.push(byte); }
        next.cursor = cursor;
        Some((next, count))
    }

    pub(super) fn key(&mut self, raw: u8) -> Result {
        let key = raw.to_ascii_lowercase();
        let enter = matches!(key, b'\n' | b'\r');
        match self.page {
            Page::WordNav => match key {
                b'\t' => { self.page = Page::Edit; self.hint = b"WORD JUMP CANCELED"; }
                0x10 | 0x0e => {
                    let total = self.word_total();
                    if total != 0 {
                        let delta = if key == 0x10 { total - 1 } else { 1 };
                        self.nav_index = (self.nav_index + delta) % total;
                    }
                }
                b'h' => self.nav_index=0,
                b'e' => self.nav_index=self.word_total().saturating_sub(1),
                b's' => if let Some((start, end)) = self.indexed_word(self.nav_index) {
                    self.select_exact_range(start, end, SelectionReturn::Word(self.text.cursor));
                },
                _ if enter => if let Some((start, _)) = self.indexed_word(self.nav_index) {
                    self.text.cursor = start;
                    self.page = Page::Edit;
                    self.hint = b"CURSOR AT WORD";
                },
                _ => {}
            },
            Page::Separators => match key {
                b'1' => self.preview_separator(b" - "),
                b'2' => self.preview_separator(b" / "),
                b'3' => self.preview_separator(b": "),
                b'\t' => { self.page = Page::Edit; self.hint = b"SEPARATOR CANCELED"; }
                _ => {}
            },
            Page::SeparatorPreview | Page::SwapPreview => match key {
                b'\t' => {
                    let is_swap = self.page == Page::SwapPreview;
                    self.preview = Text::EMPTY;
                    self.page = if is_swap { Page::WordTools } else { Page::Separators };
                    self.hint = b"PREVIEW CANCELED";
                }
                _ if enter => {
                    let is_swap = self.page == Page::SwapPreview;
                    let changed = self.apply(self.preview);
                    self.preview = Text::EMPTY;
                    self.page = Page::Edit;
                    self.hint = if !changed { b"DRAFT UNCHANGED" }
                        else if is_swap { b"WORDS SWAPPED" } else { b"SEPARATOR INSERTED" };
                }
                _ => {}
            },
            Page::WordTools => match key {
                b's' => self.preview_swap_words(),
                b'd' => self.preview_word(true),
                b'x' => self.preview_word(false),
                b'\t' => { self.page = Page::Edit; self.hint = b"WORD TOOLS CLOSED"; }
                _ => {}
            },
            Page::WordPreview(duplicate) => match key {
                b'\t' => {
                    self.preview = Text::EMPTY;
                    self.page = Page::WordTools;
                    self.hint = b"WORD PREVIEW CANCELED";
                }
                _ if enter => {
                    self.apply(self.preview);
                    self.preview = Text::EMPTY;
                    self.page = Page::Edit;
                    self.hint = if duplicate { b"WORD DUPLICATED" } else { b"WORD DELETED" };
                }
                _ => {}
            },
            Page::HistoryReview(source) => match key {
                b'u' => self.page = Page::HistoryReview(HistorySource::Undo),
                b'y' => self.page = Page::HistoryReview(HistorySource::Redo),
                b'f' => self.page = Page::HistoryReview(HistorySource::Entry),
                b'd' if self.history_snapshot(source).is_some() => self.page = Page::HistoryCompare(source),
                b'\t' | b'q' => { self.page = Page::Edit; self.hint = b"REVIEW CANCELED"; }
                _ if enter && self.history_snapshot(source).is_some() => {
                    self.apply_history(source);
                    self.page = Page::Edit;
                }
                _ => {}
            },
            Page::HistoryCompare(source) => match key {
                b'i' => { self.nav_index = 0; self.page = Page::DiffInspect(DiffSource::History(source)); }
                b'\t' | b'd' => self.page = Page::HistoryReview(source),
                _ => {} // Enter is deliberately inert in a comparison.
            },
            Page::DiffInspect(source) => {
                let (count, _, _, _) = self.diff_column(source, self.nav_index);
                match key {
                    b'h' => self.nav_index = 0,
                    b'e' => self.nav_index = count.saturating_sub(1),
                    0x10 => self.nav_index = self.nav_index.saturating_sub(1),
                    0x0e => self.nav_index = (self.nav_index + 1).min(count.saturating_sub(1)),
                    b'\t' => self.page = match source {
                        DiffSource::History(history) => Page::HistoryCompare(history),
                        DiffSource::Checkpoint => Page::CheckpointCompare,
                    },
                    _ => {} // Never applies text or changes the draft cursor.
                }
            },
            Page::CheckpointCompare => match key {
                b'i' => { self.nav_index = 0; self.page = Page::DiffInspect(DiffSource::Checkpoint); }
                b'\t' => { self.page = Page::Checkpoint; self.hint = b"D DIFF ENTER RESTORE"; }
                _ if enter => {
                    if let Some(offset) = self.checkpoint_difference() {
                        self.text.cursor = offset;
                        self.page = Page::Edit;
                        self.hint = b"CURSOR AT DIFFERENCE";
                    }
                }
                _ => {}
            },
            Page::Checkpoint => match key {
                b'd' if self.checkpoint.is_some() => self.page = Page::CheckpointCompare,
                b'd' => self.hint = b"KEEP CHECKPOINT FIRST",
                b's' => {
                    self.checkpoint = Some(self.text);
                    self.hint = b"D DIFF ENTER RESTORE";
                }
                b'c' => {
                    self.checkpoint = None;
                    self.hint = b"S KEEP TAB BACK";
                }
                b'\t' => {
                    self.page = Page::Edit;
                    self.hint = b"CHECKPOINT CLOSED";
                }
                _ if enter => {
                    if let Some(snapshot) = self.checkpoint {
                        let changed = self.apply(snapshot);
                        if !changed { self.text.cursor = snapshot.cursor; }
                        self.page = Page::Edit;
                        self.hint = b"CHECKPOINT RESTORED";
                    }
                }
                _ => {}
            },
            Page::RangePreview(_) => match key {
                b'\t' => {
                    self.preview = Text::EMPTY;
                    self.page = Page::SelectRange;
                    self.hint = b"RANGE PREVIEW CANCELED";
                }
                _ if enter => {
                    let changed = self.apply(self.preview);
                    self.preview = Text::EMPTY;
                    self.finish_selection();
                    self.hint = if changed { b"RANGE UPDATED" } else { b"DRAFT UNCHANGED" };
                }
                _ => {}
            },
            Page::PastePreview => match key{
                b'\t'|b'q'=>{self.preview=Text::EMPTY;self.page=Page::Edit;self.hint=b"PASTE PREVIEW CANCELED";}
                _ if enter && self.paste_candidate().is_ok()=>{
                    self.paste();self.preview=Text::EMPTY;self.page=Page::Edit;
                }
                _=>{}
            },
            Page::RangeCounts => {
                if matches!(key,b'\t'|b'q') {
                    self.page=Page::SelectRange;
                    self.hint=b"I INFO Y COPY X CUT";
                }
            },
            Page::SelectRange => match key {
                b'i' => self.page=Page::RangeCounts,
                b'u' => self.preview_range_edit(RangeEdit::Upper),
                b'l' => self.preview_range_edit(RangeEdit::Lower),
                b's' => self.preview_range_edit(RangeEdit::Compact),
                b'd' => self.preview_range_edit(RangeEdit::Delete),
                0x10 => self.selection_end = self.selection_end.saturating_sub(1),
                0x0e => self.selection_end = (self.selection_end + 1).min(self.text.len),
                b'h' => self.selection_end = 0,
                b'e' => self.selection_end = self.text.len,
                b'y' => self.copy_range(false),
                b'x' => self.copy_range(true),
                b'\t' | b'q' => {
                    if let Some(origin) = self.selection_return.take() {
                        let (cursor, page) = match origin {
                            SelectionReturn::Match(cursor) => (cursor, Page::MatchInfo),
                            SelectionReturn::Word(cursor) => (cursor, Page::WordNav),
                        };
                        self.text.cursor = cursor;
                        self.page = page;
                    } else {
                        self.page = Page::Edit;
                        self.hint = b"SELECTION CANCELED";
                    }
                }
                _ => {}
            },
            Page::FindQuery => match raw {
                b'\t' => self.end_find(false),
                8 | 127 | 32..=126 => {
                    self.find.query.edit_review(&mut self.input_rejected, raw);
                    self.hint = if self.input_rejected { b"MAX 20 USE BACKSPACE" } else { b"ENTER FIND TAB BACK" };
                }
                _ if enter && !self.input_rejected => {
                    if self.find.query.len != 0 {
                        self.scan_draft();
                        if self.find.count > 0 { self.hint = b"R ONE A ALL M MATCH"; }
                    } else { self.hint = b"TYPE SEARCH TEXT FIRST"; }
                }
                _ => {}
            },
            Page::MatchInfo => match key {
                b'\t' | b'm' => {
                    self.page = Page::FindResults;
                    self.hint = b"R ONE A ALL M MATCH";
                }
                b'h' => self.find.selected = 0,
                b'l' if self.find.count > 0 => self.find.selected = self.find.count - 1,
                0x10 | 0x0e if self.find.count > 0 => {
                    let delta = if key == 0x10 { self.find.count - 1 } else { 1 };
                    self.find.selected = (self.find.selected + delta) % self.find.count;
                }
                b's' => {
                    if let Some(start) = self.find.offset() {
                        let end = start + self.find.query.len;
                        self.select_exact_range(start, end, SelectionReturn::Match(self.text.cursor));
                    }
                }
                // Enter remains inert; S explicitly creates a draft range.
                _ => {}
            },
            Page::FindResults => match key {
                b'\t' => self.end_find(false),
                b'h' if self.find.count > 0 => {
                    self.find.selected = 0;
                    self.hint = b"R ONE A ALL M MATCH";
                }
                b'l' if self.find.count > 0 => {
                    self.find.selected = self.find.count - 1;
                    self.hint = b"R ONE A ALL M MATCH";
                }
                b'm' if self.find.offset().is_some() => self.page = Page::MatchInfo,
                b'a' if self.find.offset().is_some() => {
                    self.replacement = Text::EMPTY;
                    self.page = Page::ReplaceAllText;
                    self.hint = b"ENTER PREVIEW TAB BACK";
                }
                b'r' if self.find.offset().is_some() => {
                    self.replacement = Text::EMPTY;
                    self.page = Page::ReplaceText;
                    self.hint = b"ENTER PREVIEW TAB BACK";
                }
                b'e' => {
                    self.find.count = 0;
                    self.page = Page::FindQuery;
                    self.hint = b"ENTER FIND TAB BACK";
                }
                b'w' => {
                    self.find.whole_word = !self.find.whole_word;
                    self.scan_draft();
                    self.hint = if self.find.whole_word { b"WHOLE WORD ON" } else { b"WHOLE WORD OFF" };
                }
                b'c' => {
                    self.find.exact_case = !self.find.exact_case;
                    self.scan_draft();
                    self.hint = if self.find.exact_case { b"CASE SENSITIVE ON" } else { b"CASE SENSITIVE OFF" };
                }
                0x10 | 0x0e if self.find.count > 0 => {
                    let delta = if key == 0x10 { self.find.count - 1 } else { 1 };
                    self.find.selected = (self.find.selected + delta) % self.find.count;
                    self.hint = b"ENTER JUMP R REPLACE";
                }
                _ if enter => {
                    if let Some(offset) = self.find.offset() {
                        self.text.cursor = offset;
                        self.end_find(true);
                    } else {
                        self.hint = b"E EDIT TAB BACK";
                    }
                }
                _ => {}
            },
            Page::ReplaceText | Page::ReplaceAllText => match raw {
                b'\t' => {
                    self.replacement = Text::EMPTY;
                    self.input_rejected = false;
                    self.page = Page::FindResults;
                    self.hint = b"ENTER JUMP R REPLACE";
                }
                8 | 127 | 32..=126 => {
                    self.replacement.edit_review(&mut self.input_rejected,raw);
                    self.hint = if self.input_rejected { b"MAX 20 USE BACKSPACE" } else { b"ENTER PREVIEW TAB BACK" };
                }
                _ if enter && !self.input_rejected => {
                    if self.page == Page::ReplaceAllText {
                        if let Some((next, count)) = self.replacement_all_preview() {
                            self.preview = next;
                            self.stats[1] = pair(b"00 MATCHES NOT SAVED", 0, count);
                            self.page = Page::ReplaceAllPreview;
                        } else { self.hint = b"DRAFT LIMIT 20 CHARS"; }
                    } else if let Some(next) = self.replacement_preview() {
                        self.preview = next;
                        self.page = Page::ReplacePreview;
                    } else {
                        self.hint = b"DRAFT LIMIT 20 CHARS";
                    }
                }
                _ => {}
            },
            Page::ReplacePreview | Page::ReplaceAllPreview => match key {
                b'\t' => {
                    self.preview = Text::EMPTY;
                    self.page = if self.page == Page::ReplaceAllPreview { Page::ReplaceAllText } else { Page::ReplaceText };
                    self.hint = b"ENTER PREVIEW TAB BACK";
                }
                _ if enter => {
                    let all = self.page == Page::ReplaceAllPreview;
                    let changed = self.apply(self.preview);
                    self.end_find(false);
                    self.hint = if !changed { b"DRAFT UNCHANGED" } else if all { b"ALL MATCHES REPLACED" } else { b"MATCH REPLACED" };
                }
                _ => {}
            },
            Page::Insert => {
                match raw {
                    b'\t' | b'\n' | b'\r' => { self.page = Page::Edit; self.hint = b"ENTER USE Q CANCEL"; }
                    0x10 | 0x0e => self.cursor(raw),
                    8 | 127 => self.delete(false),
                    32..=126 if self.text.len < MAX_DATA => {
                        let mut next = self.text;
                        next.bytes.copy_within(next.cursor..next.len, next.cursor + 1);
                        next.bytes[next.cursor] = raw;
                        next.cursor += 1;
                        next.len += 1;
                        self.apply(next);
                        self.hint = b"TAB STOPS INSERT";
                    }
                    32..=126 => self.hint = b"NOTE LIMIT 20 CHARS",
                    _ => {}
                }
            }
            Page::Clear => {
                if key == b'y' {
                    let changed = self.apply(Text::EMPTY);
                    self.page = Page::Edit;
                    self.hint = if changed { b"DRAFT CLEARED" } else { b"DRAFT WAS EMPTY" };
                } else if enter || key == b'\t' {
                    self.page = Page::Edit;
                    self.hint = b"CLEAR CANCELED";
                }
            }
            Page::Keys(i) => {
                if enter || key == b'\t' {
                    self.page = Page::Edit;
                    self.hint = b"4 KEYS J REVIEW";
                } else if key == 0x10 { self.page = Page::Keys(i.saturating_sub(1)); }
                else if key == 0x0e { self.page = Page::Keys((i + 1).min(KEYS.len() as u8 - 1)); }
            }
            Page::Cleanup => {
                match key {
                    b'\t' => { self.page = Page::Edit; self.hint = b"ENTER USE Q CANCEL"; }
                    0x10 => self.transform = self.transform.saturating_sub(1),
                    0x0e => self.transform = (self.transform + 1).min(TRANSFORMS.len() - 1),
                    _ if enter => {
                        self.hint = if self.apply(self.preview) { b"APPLIED TO DRAFT" } else { b"DRAFT UNCHANGED" };
                        self.page = Page::Edit;
                    }
                    _ => {}
                }
            }
            Page::Counts | Page::Composition => match key {
                b'\t' => { self.page = Page::Edit; self.hint = b"ENTER USE Q CANCEL"; }
                0x10 | 0x0e => {
                    self.page = if self.page == Page::Counts { Page::Composition } else { Page::Counts };
                    self.hint = b"ARROWS INFO TAB BACK";
                }
                _ => {}
            },
            Page::Edit => match key {
                _ if enter => return Result::Use,
                b'q' | b'\t' => return Result::Cancel,
                b'i' => { self.page = Page::Insert; self.hint = b"TAB STOPS INSERT"; }
                b'2' => { self.page = Page::Cleanup; self.hint = b"TAB CANCELS PREVIEW"; }
                b'3' => { self.page = Page::Counts; self.hint = b"ARROWS INFO TAB BACK"; }
                b'4' => self.page = Page::Keys(0),
                b'5' => {
                    self.find = Find::EMPTY;
                    self.page = Page::FindQuery;
                    self.hint = b"ENTER FIND TAB BACK";
                }
                b'6' => {
                    self.selection_end = self.text.cursor;
                    self.selection_return = None;
                    self.page = Page::SelectRange;
                    self.hint = b"I INFO Y COPY X CUT";
                }
                b'7' => {
                    self.page = Page::Checkpoint;
                    self.hint = if self.checkpoint.is_some() { b"D DIFF S KEEP C CLEAR" }
                        else { b"S KEEP TAB BACK" };
                }
                b'8' => { self.page = Page::WordTools; self.hint = b"TAB BACK"; }
                b'9' => { self.page = Page::WordNav; self.nav_index = 0; }
                b'0' => { self.page = Page::Separators; self.hint = b"PICK A SEPARATOR"; }
                b'v' => self.paste(),
                b'c' => self.preview_paste(),
                b'k' => self.page = Page::Clear,
                b'j' => self.page = Page::HistoryReview(HistorySource::Undo),
                b'f' => self.apply_history(HistorySource::Entry),
                b'x' => self.delete(true),
                b'b' | 8 | 127 => self.delete(false),
                b'u' => self.apply_history(HistorySource::Undo),
                b'y' => self.apply_history(HistorySource::Redo),
                0x10 | 0x0e | b'h' | b'e' | b'p' | b'w' => {
                    self.cursor(key);
                    self.hint = b"6 SELECT V PASTE";
                }
                _ => {}
            },
        }
        self.update();
        Result::Paint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bench(text: &[u8]) -> Workbench {
        let mut bench = Workbench::empty();
        bench.start(text);
        bench
    }

    fn find(b: &mut Workbench, query: &[u8]) {
        assert_eq!(b.key(b'5'), Result::Paint);
        for &byte in query { assert_eq!(b.key(byte), Result::Paint); }
        assert_eq!(b.key(b'\n'), Result::Paint);
    }


    #[test]
    fn history_column_inspector_distinguishes_spaces_and_missing_bytes() {
        let mut b = bench(b"a b");
        b.key(b'h'); b.key(b'x'); b.key(b'i'); b.key(b'z'); b.key(b'\t');
        b.key(b'e'); b.key(b'i'); b.key(b'!'); b.key(b'\t');
        let old = b.text; let undo = b.undo; let redo = b.redo;
        for key in [b'j', b'f', b'd', b'i'] { b.key(key); }
        assert_eq!(b.fields()[0], b"HISTORY DIFF INSPECT");
        assert!(b.fields()[1].starts_with(b"DIFF 01/02 COL 01"));
        assert!(b.fields()[2].starts_with(b"CUR 7A TARGET 61 HEX"));
        b.key(b'e'); b.key(0x0e);
        assert!(b.fields()[1].starts_with(b"DIFF 02/02 COL 04"));
        assert!(b.fields()[2].starts_with(b"CUR 21 TARGET -- HEX"));
        b.key(0x10); b.key(0x10); b.key(b'\n');
        assert!(b.fields()[1].starts_with(b"DIFF 01/02 COL 01"));
        assert_eq!(b.text, old); assert_eq!(b.undo, undo); assert_eq!(b.redo, redo);
        b.key(b'\t'); assert_eq!(b.fields()[0], b"ENTRY DRAFT DIFFERENCE");
        b.key(b'\t'); b.key(b'\t'); assert_eq!(b.text, old);
        // The absent draft byte is different from an actual saved ASCII space.
        b = bench(b"a "); b.key(b'b');
        for key in [b'j', b'f', b'd', b'i'] { b.key(key); }
        assert!(b.fields()[2].starts_with(b"CUR -- TARGET 20 HEX"));
    }

    #[test]
    fn checkpoint_inspector_is_independent_and_empty_comparison_is_inert() {
        let mut b = bench(b"abc");
        for key in [b'7', b's', b'd', b'i', b'e', 0x0e, b'\n'] { b.key(key); }
        assert_eq!(b.fields()[0], b"CHECKPOINT DIFF LIST");
        assert!(b.fields()[1].starts_with(b"NO TEXT DIFFERENCE"));
        assert!(b.fields()[2].starts_with(b"CUR -- TARGET -- HEX"));
        assert_eq!(b.nav_index,0); assert!(b.undo.is_none());
        for key in [b'\t', b'\t', b'\t', b'h', b'x', b'7', b'd', b'i'] { b.key(key); }
        let old=b.text; let undo=b.undo; let checkpoint=b.checkpoint;
        assert!(b.fields()[1].starts_with(b"DIFF 01/03 COL 01"));
        b.key(b'e'); assert!(b.fields()[1].starts_with(b"DIFF 03/03 COL 03"));
        assert!(b.fields()[2].starts_with(b"CUR -- TARGET 63 HEX"));
        b.key(b'h'); b.key(0x0e); b.key(b'\n');
        assert!(b.fields()[1].starts_with(b"DIFF 02/03 COL 02"));
        assert_eq!(b.text,old); assert_eq!(b.undo,undo); assert_eq!(b.checkpoint,checkpoint);
        b.key(b'\t'); assert_eq!(b.fields()[0],b"CHECKPOINT DIFFERENCE");
        b.key(b'\n'); assert_eq!(b.text.cursor,0); assert_eq!(b.text(),b"bc");
        assert_eq!(b.undo,undo); assert_eq!(b.checkpoint,checkpoint);
    }

    #[test]
    fn draft_history_review_is_read_only_until_explicit_apply() {
        let mut b = bench(b"viole");
        b.key(b'h'); b.key(b'i'); b.key(b'x'); b.key(b'\t');
        let changed=b.text;
        let previous=b.undo;
        b.key(b'j');
        assert_eq!(b.fields()[0], b"UNDO DRAFT PREVIEW");
        assert_eq!(b.fields()[1], b"viole");
        assert_eq!(&b.fields()[2][..17], b"COL 01 USED 05/20");
        b.key(b'd');
        assert_eq!(b.fields()[0], b"UNDO DRAFT DIFFERENCE");
        assert_eq!(b.fields()[1], b"xviole");
        assert_eq!(b.fields()[2], b"viole");
        assert_eq!(&b.fields()[3][..17], b"FIRST DIFF COL 01");
        assert_eq!(b.key(b'\n'), Result::Paint);
        assert_eq!(b.page,Page::HistoryCompare(HistorySource::Undo));
        assert_eq!(b.text,changed);assert_eq!(b.undo,previous);assert!(b.redo.is_none());
        b.key(b'\t');b.key(b'\t');
        assert_eq!(b.page,Page::Edit);assert_eq!(b.text,changed);assert_eq!(b.undo,previous);
        b.key(b'j');b.key(b'\n');
        assert_eq!(b.text,previous.unwrap());assert_eq!(b.redo,Some(changed));
        b.key(b'j');assert_eq!(b.fields()[1],b"NO SNAPSHOT");
        assert_eq!(b.key(b'\n'), Result::Paint);assert_eq!(b.page,Page::HistoryReview(HistorySource::Undo));
        b.key(b'y');assert_eq!(b.fields()[1],b"xviole");
        b.key(b'\n');assert_eq!(b.text,changed);assert_eq!(b.undo,previous);
        assert!(b.redo.is_none());
    }

    #[test]
    fn entry_preview_and_cancel_keep_independent_checkpoint_clip_and_history() {
        let mut b=bench(b"a b");
        b.key(b'h');b.key(b'6');b.key(0x0e);b.key(b'y'); // copy selection
        b.key(b'7');b.key(b's');b.key(b'\t'); // keep checkpoint
        b.key(b'e');b.key(b'i');b.key(b'c');b.key(b'\t');b.key(b'u');
        let redo=b.redo;let old=b.text;let clip=b.clip;let checkpoint=b.checkpoint;
        b.key(b'j');b.key(b'f');b.key(b'd');
        assert_eq!(b.fields()[0],b"ENTRY DRAFT DIFFERENCE");
        assert_eq!(&b.fields()[3][..18],b"NO TEXT DIFFERENCE");
        b.key(b'\t');b.key(b'\n'); // identical bytes: no new history.
        assert_eq!(b.text,old);assert_eq!(b.redo,redo);assert_eq!(b.clip,clip);assert_eq!(b.checkpoint,checkpoint);
        b.key(b'y');
        assert_eq!(b.text(),b"a bc");
        b.key(b'j');b.key(b'f');b.key(b'd');
        assert_eq!(&b.fields()[3][..17],b"FIRST DIFF COL 04");
        b.key(b'\t');b.key(b'\n');
        assert_eq!(b.text(),b"a b");assert_eq!(b.text.cursor,3);
        b.key(b'u');assert_eq!(b.text(),b"a bc");
        assert_eq!(b.clip,clip);assert_eq!(b.checkpoint,checkpoint);
    }

    #[test]
    fn replace_all_nonoverlap_previews_and_undoes_as_one_edit() {
        let mut b = bench(b"aAaA aaa");
        find(&mut b, b"aa");
        assert_eq!(b.find.count, 5);
        b.key(b'a'); b.key(b'X'); b.key(b'\n');
        assert_eq!(b.fields()[0], b"REPLACE ALL PREVIEW");
        assert_eq!(b.fields()[1], b"XX Xa");
        assert_eq!(&b.fields()[2][..20], b"03 MATCHES NOT SAVED");
        assert_eq!(b.text(), b"aAaA aaa");
        assert!(b.undo.is_none());
        b.key(b'\n');
        assert_eq!(b.text(), b"XX Xa");
        assert_eq!(b.text.cursor, 4);
        b.key(b'u'); assert_eq!(b.text(), b"aAaA aaa");
        b.key(b'y'); assert_eq!(b.text(), b"XX Xa");
    }

    #[test]
    fn replace_all_exact_case_overflow_cancel_and_empty_replacement() {
        let mut b = bench(b"aA aA aA aA aA aA");
        find(&mut b, b"a");
        b.key(b'c'); b.key(b'a');
        for &key in b"long" { b.key(key); }
        b.key(b'\n');
        assert_eq!(b.fields()[3], b"DRAFT LIMIT 20 CHARS");
        let before = (b.text, b.undo, b.redo);
        for _ in 0..4 { b.key(8); }
        b.key(b'\n');
        assert_eq!(b.fields()[1], b"A A A A A A");
        b.key(b'\t'); b.key(b'\t'); b.key(b'\t');
        assert_eq!((b.text, b.undo, b.redo), before);
        find(&mut b, b"a"); b.key(b'c'); b.key(b'a'); b.key(b'\n'); b.key(b'\n');
        assert_eq!(b.text(), b"A A A A A A");
        b.key(b'u'); assert_eq!(b.text(), b"aA aA aA aA aA aA");
    }

    #[test]
    fn replace_all_does_not_rescan_replacements_and_noop_preserves_redo() {
        let mut b = bench(b"aa");
        b.key(b'h'); b.key(b'x'); b.key(b'u');
        let before = (b.text, b.undo, b.redo);
        find(&mut b, b"a"); b.key(b'a'); b.key(b'a'); b.key(b'\n'); b.key(b'\n');
        assert_eq!((b.text, b.undo, b.redo), before);
        find(&mut b, b"a"); b.key(b'a'); b.key(b'a'); b.key(b'a'); b.key(b'\n');
        assert_eq!(b.fields()[1], b"aaaa");
        assert_eq!(&b.fields()[2][..20], b"02 MATCHES NOT SAVED");
        b.key(b'\n'); assert_eq!(b.text(), b"aaaa");
    }

    #[test]
    fn match_inspector_and_edges_preserve_draft_cursor_and_history() {
        let mut b = bench(b"one ONE one");
        let before = (b.text,b.undo,b.redo);
        find(&mut b,b"one");
        b.key(b'l'); assert_eq!(b.find.offset(),Some(8));
        b.key(b'm'); assert_eq!(b.fields()[0],b"SELECTED DRAFT MATCH");
        assert_eq!(b.fields()[1],b"one");
        b.key(0x10); assert_eq!(b.fields()[1],b"ONE");
        b.key(b'\n'); assert_eq!(b.page,Page::MatchInfo);
        b.key(b'h'); assert_eq!(b.fields()[1],b"one");
        b.key(b'\t'); assert_eq!(b.page,Page::FindResults);
        assert_eq!((b.text,b.undo,b.redo),before);
        b.key(b'l'); b.key(b'\n'); assert_eq!(b.text.cursor,8);
        assert_eq!(b.text.slice(),before.0.slice());
        assert!(b.undo.is_none());
    }

    #[test]
    fn selected_match_can_become_range_and_cancel_returns_exact_inspection(){
        let mut w=bench(b"one ONE one");
        let original=w.text;let old_history=(w.undo,w.redo);
        find(&mut w,b"one");w.key(b'l');w.key(b'm');w.key(b's');
        assert_eq!(w.fields()[0],b"SELECT DRAFT RANGE");assert_eq!(w.fields()[1],b"one");
        assert_eq!(w.selection(),(8,11));assert_eq!(w.text(),original.slice());
        w.key(0x10);w.key(b'u');w.key(b'\t');w.key(b'\t');
        assert_eq!(w.page,Page::MatchInfo);assert_eq!(w.find.offset(),Some(8));
        assert_eq!(w.text,original);assert_eq!((w.undo,w.redo),old_history);
        w.key(0x10);w.key(b's');assert_eq!(w.fields()[1],b"ONE");
        w.key(b'l');w.key(b'\n');assert_eq!(w.page,Page::Edit);
        assert_eq!(w.text(),b"one one one");assert!(w.selection_return.is_none());assert_eq!(w.find.count,0);
        w.key(b'u');assert_eq!(w.text(),original.slice());
        find(&mut w,b"ONE");w.key(b'm');w.key(b's');w.key(b'y');
        assert_eq!(w.clip.slice(),b"one");assert_eq!(w.find.count,0);assert!(w.selection_return.is_none());
    }

    #[test]
    fn no_match_cannot_open_match_inspector_or_replace_all() {
        let mut b=bench(b"abc");
        find(&mut b,b"missing");
        for key in [b'h',b'l',b'm',b'a'] {
            b.key(key);assert_eq!(b.page,Page::FindResults);
        }
        assert_eq!(b.text(),b"abc");
        assert!(b.undo.is_none());
    }

    #[test]
    fn whole_word_filter_excludes_substrings_and_combines_case_and_replace_all() {
        let mut b = bench(b"cat CAT cat2 _cat");
        find(&mut b,b"cat");
        assert_eq!(b.find.count,4);
        b.key(b'w'); assert_eq!(b.find.count,2);
        assert_eq!(&b.fields()[2][..17],b"01/02 COL 01 CI W");
        b.key(b'c'); assert_eq!(b.find.count,1);
        b.key(b'a'); b.key(b'X'); b.key(b'\n');
        assert_eq!(b.fields()[1],b"X CAT cat2 _cat");
        b.key(b'\n'); assert_eq!(b.text(),b"X CAT cat2 _cat");
        b.key(b'u'); assert_eq!(b.text(),b"cat CAT cat2 _cat");
    }

    #[test]
    fn whole_word_filter_handles_edges_punctuation_and_zero_matches() {
        let mut b = bench(b"a,a a_a aa");
        find(&mut b,b"a"); b.key(b'w'); assert_eq!(b.find.count,2);
        b.key(b'l'); assert_eq!(b.find.offset(),Some(2));
        b.key(b'e'); b.key(8); b.key(b'_'); b.key(b'\n');
        assert_eq!(b.find.count,0);
        assert_eq!(&b.fields()[2][..19],b"NO WHOLE WORD MATCH");
        b.key(b'a'); assert_eq!(b.page,Page::FindResults);
        b.key(b'w'); assert_eq!(b.find.count,1);
        b.key(b'\t'); assert_eq!(b.text(),b"a,a a_a aa");
    }

    #[test]
    fn word_nav_wraps_and_jumps_without_mutating_history() {
        let mut b = bench(b"one  Two three");
        b.key(b'h'); b.key(b'9'); b.key(0x10);
        assert_eq!(b.fields()[1], b"three");
        b.key(0x0e); b.key(0x0e);
        assert_eq!(b.fields()[1], b"Two");
        assert_eq!(&b.fields()[2][..20], b"WORD 02 OF 03 COL 06");
        b.key(b'e');assert_eq!(&b.fields()[2][..20],b"WORD 03 OF 03 COL 10");
        b.key(b'h');assert_eq!(&b.fields()[2][..20],b"WORD 01 OF 03 COL 01");
        b.key(0x0e);assert_eq!(b.fields()[1],b"Two");
        assert_eq!(b.text.cursor, 0);
        b.key(b'\t');
        assert_eq!(b.text.cursor, 0);
        b.key(b'9'); b.key(0x0e);
        assert_eq!(b.key(b'\r'), Result::Paint);
        assert_eq!(b.text.cursor, 5);
        assert_eq!(b.text(), b"one  Two three");
        assert!(b.undo.is_none());
        b.start(b"  ");
        b.key(b'9'); b.key(0x0e); b.key(b'e'); b.key(b'h'); b.key(b'\r');
        assert_eq!(b.fields()[1], b"NO WORDS IN DRAFT");
        assert_eq!(&b.fields()[2][..20],b"WORD 00 OF 00 COL 00");
    }

    #[test]
    fn word_nav_selects_exact_word_reuses_range_tools_and_cancels_to_origin() {
        let mut b = bench(b"one  Two three");
        b.key(b'e'); let cursor = b.text.cursor;
        b.key(b'9'); b.key(0x0e); b.key(b's');
        assert_eq!(b.page,Page::SelectRange); assert_eq!(b.selection(),(5,8));
        assert_eq!(b.fields()[1],b"Two");
        b.key(b'i'); assert_eq!(b.page,Page::RangeCounts);
        b.key(b'\t'); b.key(b'\t'); assert_eq!(b.page,Page::WordNav);
        assert_eq!(b.fields()[1],b"Two"); assert_eq!(b.text.cursor,cursor);
        assert!(b.undo.is_none()); assert!(b.clip.slice().is_empty());
        b.key(b's'); b.key(b'u'); assert_eq!(b.fields()[1],b"one  TWO three");
        b.key(b'\t'); b.key(b'\t'); assert_eq!(b.page,Page::WordNav);
        assert_eq!(b.text.cursor,cursor);
        b.key(b's'); b.key(b'y'); assert_eq!(b.page,Page::Edit);
        assert_eq!(b.clip.slice(),b"Two"); assert_eq!(b.text(),b"one  Two three");
        assert!(b.undo.is_none()); assert!(b.selection_return.is_none());
        b.key(b'9'); b.key(0x0e); b.key(b's'); b.key(b'd'); b.key(b'\n');
        assert_eq!(b.text(),b"one   three"); b.key(b'u'); assert_eq!(b.text(),b"one  Two three");
        b.start(b"   "); b.key(b'9'); b.key(b's'); assert_eq!(b.page,Page::WordNav);
        assert!(b.selection_return.is_none());
    }

    #[test]
    fn separator_preview_applies_atomically_and_respects_capacity() {
        let mut b = bench(b"aabb");
        for key in [b'h', 0x0e, 0x0e, b'0', b'1'] { b.key(key); }
        assert_eq!(b.fields()[1], b"aa - bb");
        assert_eq!(b.text(), b"aabb");
        b.key(b'\t'); b.key(b'2');
        assert_eq!(b.fields()[1], b"aa / bb");
        assert_eq!(b.key(b'\r'), Result::Paint);
        assert_eq!(b.text(), b"aa / bb");
        assert_eq!(b.text.cursor, 5);
        b.key(b'u');
        assert_eq!(b.text(), b"aabb");
        b.start(b"1234567890123456789");
        b.key(b'0'); b.key(b'3');
        assert_eq!(b.fields()[3], b"DRAFT LIMIT 20 CHARS");
        assert!(b.undo.is_none());
    }

    #[test]
    fn adjacent_swap_keeps_case_spacing_and_boundary_noop() {
        let mut b = bench(b"one  Two end");
        for key in [b'h', b'8', b's'] { b.key(key); }
        assert_eq!(b.fields()[1], b"Two  one end");
        assert_eq!(b.text(), b"one  Two end");
        b.key(b'\t');
        assert!(b.undo.is_none());
        b.key(b's'); b.key(b'\r');
        assert_eq!(b.text(), b"Two  one end");
        b.key(b'u');
        assert_eq!(b.text(), b"one  Two end");
        b.key(b'e'); b.key(b'8'); b.key(b's');
        assert_eq!(b.fields()[3], b"NO NEXT WORD");
        assert_eq!(b.text(), b"one  Two end");
    }

    #[test]
    fn word_duplicate_preview_is_cancelable_and_apply_is_undoable() {
        let mut b = bench(b"viole two");
        for key in [b'h', b'8', b'd'] { assert_eq!(b.key(key), Result::Paint); }
        assert_eq!(b.fields()[0], b"DUPLICATE WORD PREVIEW");
        assert_eq!(b.fields()[1], b"viole viole two");
        assert_eq!(b.text(), b"viole two");
        b.key(b'\t');
        assert_eq!(b.fields()[0], b"DRAFT WORD TOOLS");
        assert!(b.undo.is_none());
        b.key(b'd');
        assert_eq!(b.key(b'\r'), Result::Paint);
        assert_eq!(b.fields()[3], b"WORD DUPLICATED");
        assert_eq!(b.text(), b"viole viole two");
        b.key(b'u');
        assert_eq!(b.text(), b"viole two");
        b.key(b'y');
        assert_eq!(b.text(), b"viole viole two");
    }

    #[test]
    fn word_delete_handles_boundaries_and_preserves_other_spacing() {
        let mut b = bench(b"one  two  three");
        for key in [b'h', b'w', b'8', b'x'] { b.key(key); }
        assert_eq!(b.fields()[1], b"one   three");
        assert_eq!(b.text(), b"one  two  three");
        b.key(b'\r');
        assert_eq!(b.text(), b"one   three");
        for key in [b'e', b'8', b'x', b'\r'] { b.key(key); }
        assert_eq!(b.text(), b"one  ");
        b.start(b"only");
        for key in [b'8', b'x', b'\r'] { b.key(key); }
        assert!(b.text().is_empty());
        b.key(b'u');
        assert_eq!(b.text(), b"only");
    }

    #[test]
    fn word_tools_reject_separator_empty_and_over_limit_without_mutation() {
        let mut b = bench(b"one two");
        for key in [b'h', 0x0e, 0x0e, 0x0e, b'8', b'd'] { b.key(key); }
        assert_eq!(b.fields()[1], b"NO WORD AT CURSOR");
        assert_eq!(b.fields()[3], b"MOVE CURSOR TO WORD");
        assert_eq!(b.text(), b"one two");
        assert!(b.undo.is_none());
        b.start(b"");
        b.key(b'8');
        b.key(b'x');
        assert_eq!(b.fields()[1], b"NO WORD AT CURSOR");
        b.start(b"12345678901234567890");
        for key in [b'8', b'd', b'\r'] { assert_eq!(b.key(key), Result::Paint); }
        assert_eq!(b.fields()[3], b"DRAFT LIMIT 20 CHARS");
        assert_eq!(b.text(), b"12345678901234567890");
        assert!(b.undo.is_none());
    }

    #[test]
    fn checkpoint_previews_old_draft_and_restores_it_as_one_undoable_edit() {
        let mut b = bench(b"viole");
        b.key(b'h');
        b.key(b'7');
        assert_eq!(b.fields()[1], b"NO CHECKPOINT YET");
        assert_eq!(b.key(b'\r'), Result::Paint);
        b.key(b's');
        assert_eq!(b.fields()[1], b"viole");
        assert_eq!(&b.fields()[2][..17], b"COL 01 USED 05/20");
        b.key(b'\t');
        b.key(b'i');
        b.key(b'x');
        b.key(b'\t');
        b.key(b'7');
        assert_eq!(b.fields()[1], b"viole");
        assert_eq!(b.text(), b"xviole");
        assert_eq!(b.key(b'\r'), Result::Paint);
        assert_eq!((b.text(), b.text.cursor), (b"viole".as_slice(), 0));
        assert_eq!(b.fields()[3], b"CHECKPOINT RESTORED");
        b.key(b'u');
        assert_eq!((b.text(), b.text.cursor), (b"xviole".as_slice(), 1));
        b.key(b'y');
        assert_eq!(b.text(), b"viole");
    }

    #[test]
    fn checkpoint_cancel_update_clear_and_new_edit_session_are_non_mutating() {
        let mut b = bench(b"note");
        b.key(b'7');
        b.key(b's');
        b.key(b'\t');
        b.key(b'b');
        b.key(b'7');
        b.key(b'\t');
        assert_eq!(b.text(), b"not");
        b.key(b'7');
        b.key(b's');
        assert_eq!(b.fields()[1], b"not");
        b.key(b'c');
        assert_eq!(b.fields()[1], b"NO CHECKPOINT YET");
        assert_eq!(b.text(), b"not");
        b.key(b's');
        b.start(b"another");
        b.key(b'7');
        assert_eq!(b.fields()[1], b"NO CHECKPOINT YET");
    }

    #[test]
    fn checkpoint_cursor_only_restore_preserves_redo_and_can_hold_an_empty_draft() {
        let mut b = bench(b"a");
        b.key(b'h');
        b.key(b'7');
        b.key(b's');
        b.key(b'\t');
        b.key(b'e');
        b.key(b'b');
        b.key(b'u');
        b.key(b'7');
        b.key(b'\r');
        assert_eq!(b.text.cursor, 0);
        assert!(b.redo.is_some());
        b.key(b'y');
        assert_eq!(b.text(), b"");
        b.key(b'7');
        b.key(b's');
        assert_eq!(b.fields()[1], b"");
        assert_eq!(&b.fields()[2][..17], b"COL 01 USED 00/20");
    }

    #[test]
    fn replace_previews_only_selected_match_then_supports_undo_and_redo() {
        let mut b = bench(b"one ONE one");
        find(&mut b, b"one");
        b.key(0x0e);
        b.key(b'r');
        for &key in b"Two" { b.key(key); }
        assert_eq!(b.key(b'\n'), Result::Paint);
        assert_eq!(b.fields()[0], b"REPLACEMENT PREVIEW");
        assert_eq!(b.fields()[1], b"one Two one");
        assert_eq!(b.text(), b"one ONE one");
        assert!(b.undo.is_none());
        assert_eq!(b.key(b'\n'), Result::Paint);
        assert_eq!(b.text(), b"one Two one");
        assert_eq!(b.text.cursor, 7);
        b.key(b'u');
        assert_eq!(b.text(), b"one ONE one");
        b.key(b'y');
        assert_eq!(b.text(), b"one Two one");
        assert_eq!(b.key(b'\n'), Result::Use);
    }

    #[test]
    fn replace_cancel_and_identical_text_preserve_draft_cursor_and_history() {
        let mut b = bench(b"cat cat");
        b.key(b'h');
        b.key(b'x');
        b.key(b'u'); // Keep an existing redo entry alive.
        let before = (b.text, b.undo, b.redo);
        find(&mut b, b"cat");
        b.key(0x0e);
        b.key(b'r');
        for &key in b"dog" { b.key(key); }
        b.key(b'\n');
        b.key(b'\t');
        assert_eq!(b.fields()[1], b"dog");
        b.key(b'\t');
        assert_eq!(b.find.offset(), Some(4));
        b.key(b'r');
        for &key in b"car" { b.key(key); }
        b.key(8);
        b.key(b't');
        b.key(b'\n');
        b.key(b'\n');
        assert_eq!((b.text, b.undo, b.redo), before);
        assert_eq!(b.fields()[3], b"DRAFT UNCHANGED");
    }

    #[test]
    fn replace_rejects_overflow_atomically_and_empty_preview_can_remove_match() {
        let mut b = bench(b"1234567890123456789a");
        find(&mut b, b"a");
        b.key(b'r');
        b.key(b'b');
        b.key(b'c');
        b.key(b'\n');
        assert_eq!(b.fields()[3], b"DRAFT LIMIT 20 CHARS");
        assert_eq!(b.text(), b"1234567890123456789a");
        assert!(b.undo.is_none());
        b.key(8);
        b.key(8);
        b.key(b'\n');
        assert_eq!(b.fields()[1], b"1234567890123456789");
        assert_eq!(b.text(), b"1234567890123456789a");
        b.key(b'\n');
        assert_eq!(b.text(), b"1234567890123456789");
        b.key(b'u');
        assert_eq!(b.text(), b"1234567890123456789a");
    }

    #[test]
    fn replace_requires_a_match_and_respects_exact_case() {
        let mut b = bench(b"One one");
        find(&mut b, b"ONE");
        b.key(b'c');
        b.key(b'r');
        assert_eq!(b.page, Page::FindResults);
        b.key(b'e');
        for _ in 0..3 { b.key(8); }
        for &key in b"one" { b.key(key); }
        b.key(b'\n');
        b.key(b'r');
        b.key(b'X');
        b.key(b'\n');
        b.key(b'\n');
        assert_eq!(b.text(), b"One X");
    }

    #[test]
    fn find_wraps_both_ways_and_enter_moves_only_the_cursor() {
        let mut b = bench(b"one ONE stone");
        find(&mut b, b"one");
        assert_eq!(&b.fields()[2][..15], b"01/03 COL 01 CI");
        b.key(0x10);
        assert_eq!(&b.fields()[2][..15], b"03/03 COL 11 CI");
        b.key(0x0e);
        assert_eq!(b.find.offset(), Some(0));
        b.key(0x0e);
        assert_eq!(b.key(b'\r'), Result::Paint);
        assert_eq!(b.text.cursor, 4);
        assert_eq!(b.text(), b"one ONE stone");
        assert!(b.undo.is_none() && b.redo.is_none());
        assert!(b.find.query.slice().is_empty());
    }

    #[test]
    fn find_case_toggle_and_query_edits_update_live_result_positions() {
        let mut b = bench(b"aAaA");
        find(&mut b, b"aa");
        assert_eq!(b.find.count, 3); // overlapping matches
        b.key(b'c');
        assert_eq!(&b.fields()[2][..19], b"NO EXACT CASE MATCH");
        b.key(b'e');
        b.key(8);
        b.key(8);
        b.key(b'A');
        b.key(b'\n');
        assert_eq!(&b.fields()[2][..15], b"01/02 COL 02 CS");
        assert_eq!(b.text.cursor, 4);
        b.key(b'\t');
        assert_eq!(b.text.cursor, 4);
        assert_eq!(b.text(), b"aAaA");
        find(&mut b, b"A");
        assert_eq!(b.find.count, 4);
    }

    #[test]
    fn empty_no_match_and_maximum_queries_never_apply_or_save() {
        let mut b = bench(b"12345678901234567890");
        find(&mut b, b"");
        assert_eq!(b.fields()[3], b"TYPE SEARCH TEXT FIRST");
        for &byte in b"12345678901234567890x" { b.key(byte); }
        assert_eq!(b.fields()[3], b"MAX 20 USE BACKSPACE");
        b.key(b'\r');assert_eq!(b.page,Page::FindQuery);assert_eq!(b.find.offset(),None);
        b.key(b'y');assert_eq!(b.find.query.len,20);assert!(b.input_rejected);
        b.key(8);assert!(!b.input_rejected);assert_eq!(b.find.query.len,20);
        b.key(b'\r');
        assert_eq!(b.find.offset(), Some(0));
        b.key(b'\t');
        find(&mut b, b"missing");
        assert_eq!(&b.fields()[2][..19], b"NO MATCHES IN DRAFT");
        assert_eq!(b.key(b'\n'), Result::Paint);
        assert_eq!(b.text.cursor, 20);
        assert_eq!(b.text(), b"12345678901234567890");
    }

    #[test]
    fn query_edit_and_single_or_all_overflow_cannot_use_a_truncated_prefix() {
        let original=b"12345678901234567890";
        for (mode,edit,preview) in [(b'r',Page::ReplaceText,Page::ReplacePreview),
                                     (b'a',Page::ReplaceAllText,Page::ReplaceAllPreview)] {
            let mut b=bench(original);
            b.key(b'h');b.key(b'x');b.key(b'u'); // preserve existing redo
            let before=(b.text,b.undo,b.redo);
            find(&mut b,b"1");assert!(b.find.offset().is_some());
            b.key(b'e');assert_eq!(b.find.offset(),None);
            b.key(8);
            for &key in original { b.key(key); }b.key(b'x');b.key(b'\n');
            assert_eq!(b.page,Page::FindQuery);assert_eq!(b.find.offset(),None);
            b.key(8);assert_eq!(b.find.query.slice(),original);b.key(b'\n');
            assert_eq!(b.find.offset(),Some(0));
            b.key(mode);for _ in 0..20{b.key(b'z');}b.key(b'q');
            assert_eq!(b.page,edit);assert_eq!(b.fields()[3],b"MAX 20 USE BACKSPACE");
            assert_eq!(b.replacement.slice(),&[b'z';20]);
            b.key(b'\n');b.key(b'\n');assert_eq!(b.page,edit);
            assert_eq!((b.text,b.undo,b.redo),before);
            b.key(8);assert_eq!(b.replacement.slice(),&[b'z';20]);b.key(b'\n');
            assert_eq!(b.page,preview);assert_eq!(b.fields()[1],&[b'z';20]);
            b.key(b'\t');b.key(b'\t');assert_eq!(b.page,Page::FindResults);
            assert_eq!((b.text,b.undo,b.redo),before);
            b.key(mode);for _ in 0..21{b.key(b'y');}
            b.key(b'\t');b.key(mode);assert!(!b.input_rejected);assert!(b.replacement.slice().is_empty());
            b.key(b'\t');b.key(b'\t');assert_eq!((b.text,b.undo,b.redo),before);
        }
    }

    #[test]
    fn paste_review_is_exact_cancelable_and_reuses_checked_paste(){
        let mut b=bench(b"abc");b.key(b'6');b.key(0x10);b.key(0x10);b.key(b'y');
        let prior=(b.text,b.clip,b.undo,b.redo,b.checkpoint);
        b.key(b'c');
        assert_eq!(b.fields()[0],b"PASTE DRAFT PREVIEW");
        assert_eq!(b.fields()[1],b"abcbc");
        assert_eq!(&b.fields()[2][..17],b"CLIP 02 AT COL 02");
        for key in [b'v',b'x',b'y',b'u',0x10,0x0e] {assert_eq!(b.key(key),Result::Paint);}
        assert!(b.text==prior.0&&b.clip==prior.1&&b.undo==prior.2&&b.redo==prior.3&&b.checkpoint==prior.4);
        b.key(b'\t');assert_eq!(b.text(),b"abc");
        b.key(b'c');b.key(b'\n');assert_eq!(b.text(),b"abcbc");
        b.key(b'u');assert_eq!(b.text(),b"abc");
        b.key(b'v');assert_eq!(b.text(),b"abcbc");
        let mut empty=bench(b"");empty.key(b'c');
        assert_eq!(empty.fields()[3],b"LOCAL CLIP IS EMPTY");empty.key(b'\n');assert_eq!(empty.page,Page::PastePreview);
        let mut full=bench(b"abcdefghijklmnopqrst");full.key(b'6');full.key(0x10);full.key(b'y');full.key(b'c');
        assert_eq!(full.fields()[3],b"PASTE NEEDS MORE SPACE");full.key(b'\n');
        assert_eq!(full.text(),b"abcdefghijklmnopqrst");assert!(full.undo.is_none());
    }

    #[test]
    fn selected_range_can_copy_backwards_and_paste_without_saving() {
        let mut b = bench(b"abc");
        for key in [b'6', 0x10, 0x10] {
            assert_eq!(b.key(key), Result::Paint);
        }
        assert_eq!(b.fields()[1], b"bc");
        assert_eq!(&b.fields()[2][..16], b"COL 02-03 LEN 02");
        assert_eq!(b.key(b'\r'), Result::Paint); // Enter cannot apply from selection.
        assert_eq!(b.key(b'y'), Result::Paint);
        assert_eq!(b.text(), b"abc");
        assert_eq!(b.text.cursor, 1);
        assert!(b.undo.is_none());
        assert_eq!(b.key(b'v'), Result::Paint);
        assert_eq!(b.text(), b"abcbc");
        b.key(b'u');
        assert_eq!(b.text(), b"abc");
        b.key(b'y');
        assert_eq!(b.text(), b"abcbc");
    }

    #[test]
    fn cut_is_undoable_and_clipboard_does_not_outlive_edit_tools() {
        let mut b = bench(b"abcd");
        for key in [b'6', b'h', b'x'] { assert_eq!(b.key(key), Result::Paint); }
        assert_eq!(b.text(), b"");
        assert_eq!(b.clip.slice(), b"abcd");
        b.key(b'u');
        assert_eq!(b.text(), b"abcd");
        b.key(b'y');
        assert_eq!(b.text(), b"");
        b.key(b'v');
        assert_eq!(b.text(), b"abcd");
        b.start(b"another");
        b.key(b'v');
        assert_eq!(b.fields()[3], b"LOCAL CLIP IS EMPTY");
        assert_eq!(b.text(), b"another");
    }

    #[test]
    fn cancel_empty_selection_and_oversized_paste_do_not_change_the_draft() {
        let mut b = bench(b"12345678901234567890");
        b.key(b'6');
        b.key(b'x');
        assert_eq!(b.fields()[3], b"SELECT SOME TEXT FIRST");
        b.key(b'h');
        b.key(b'\t');
        assert_eq!(b.text.cursor, 20);
        assert!(b.clip.slice().is_empty());
        for key in [b'6', 0x10, b'y', b'v'] { assert_eq!(b.key(key), Result::Paint); }
        assert_eq!(b.fields()[3], b"PASTE NEEDS MORE SPACE");
        assert_eq!(b.text(), b"12345678901234567890");
        assert!(b.undo.is_none());
    }

    #[test]
    fn cursor_motion_is_bounded_and_word_jumps_observe_space_boundaries() {
        let mut b = bench(b"one  two");
        for (key, expected) in [(0x0e, 8), (b'h', 0), (0x10, 0), (0x0e, 1),
                                (0x10, 0), (b'w', 5), (b'w', 8), (b'p', 5),
                                (b'p', 0), (b'e', 8)] {
            assert_eq!(b.key(key), Result::Paint);
            assert_eq!(b.text.cursor, expected);
        }
        assert_eq!(&b.fields()[2][..17], b"COL 09 USED 08/20");
        assert_eq!(b.text(), b"one  two");
    }

    #[test]
    fn insertion_and_both_deletes_use_the_cursor_and_undo_redo_preserve_it() {
        let mut b = bench(b"abc");
        b.key(b'h');
        b.key(0x0e);
        b.key(b'i');
        b.key(b'X');
        b.key(b'\t');
        assert_eq!(b.text(), b"aXbc");
        b.key(b'x');
        assert_eq!(b.text(), b"aXc");
        b.key(b'b');
        assert_eq!(b.text(), b"ac");
        b.key(b'u');
        assert_eq!(b.text(), b"aXc");
        assert_eq!(b.text.cursor, 2);
        b.key(b'y');
        assert_eq!(b.text(), b"ac");
        assert_eq!(b.text.cursor, 1);
        b.key(b'i');
        b.key(b'Y');
        b.key(b'\t');
        b.key(b'y');
        assert_eq!(b.text(), b"aYc");
        assert_eq!(b.fields()[3], b"NO CHANGE TO REDO");
    }

    #[test]
    fn capacity_rejection_is_non_mutating_and_clear_can_be_canceled_or_undone() {
        let mut b = bench(b"12345678901234567890");
        b.key(b'i');
        b.key(b'!');
        assert_eq!(b.fields()[3], b"NOTE LIMIT 20 CHARS");
        assert_eq!(b.text(), b"12345678901234567890");
        b.key(b'\t');
        b.key(b'k');
        b.key(b'\n');
        assert_eq!(b.text(), b"12345678901234567890");
        b.key(b'k');
        b.key(b'y');
        assert!(b.text().is_empty());
        b.key(b'u');
        assert_eq!(b.text(), b"12345678901234567890");
        b.key(b'b');
        b.key(b'f');
        assert_eq!(b.text(), b"12345678901234567890");
    }

    #[test]
    fn nine_text_cleanup_actions_preview_exact_output_before_accepting() {
        let input = b"  aBC.  dEf  ";
        let expected: &[&[u8]] = &[b"  ABC.  DEF  ", b"  abc.  def  ",
            b"  Abc.  Def  ", b"  Abc.  Def  ", b"aBC.  dEf  ", b"  aBC.  dEf",
            b"aBC.  dEf", b" aBC. dEf ", b"aBC.dEf"];
        for (index, &output) in expected.iter().enumerate() {
            let mut b = bench(input);
            b.key(b'2');
            for _ in 0..index { b.key(0x0e); }
            assert_eq!(b.fields()[1], output);
            assert_eq!(b.text(), input);
            b.key(b'\n');
            assert_eq!(b.text(), output);
            b.key(b'u');
            assert_eq!(b.text(), input);
        }
        let b = bench(b"aBC dEf. GhI");
        assert_eq!(Transform::Title.apply(b.text).slice(), b"Abc Def. Ghi");
        assert_eq!(Transform::Sentence.apply(b.text).slice(), b"Abc def. Ghi");
        assert!(Transform::Trim.apply(bench(b"   ").text).slice().is_empty());
    }

    #[test]
    fn information_distinguishes_words_characters_spaces_symbols_and_draft_changes() {
        let mut b = bench(b"A1  b!");
        b.key(b'3');
        assert_eq!(&b.fields()[1][..15], b"USED 06 FREE 14");
        assert_eq!(&b.fields()[2][..8], b"WORDS 02");
        b.key(0x0e);
        assert_eq!(&b.fields()[1][..20], b"LETTERS 02 DIGITS 01");
        assert_eq!(&b.fields()[2][..20], b"SPACES 02 SYMBOLS 01");
        assert_eq!(&b.fields()[3][..15], b"NO DRAFT CHANGE");
        b.key(b'\t');
        b.key(b'h');
        b.key(b'x');
        b.key(b'3');
        b.key(0x0e);
        assert_eq!(&b.fields()[3][..19], b"FIRST CHANGE COL 01");
    }

    #[test]
    fn selection_composition_only_counts_exact_slice_and_returns_to_same_selection() {
        let mut b=bench(b"xA1  b!z");
        b.key(b'h');b.key(0x0e); // anchor after x
        b.key(b'6');
        for _ in 0..6 {b.key(0x0e);}
        assert_eq!(b.fields()[1],b"A1  b!");
        let prior=(b.text,b.selection_end,b.clip,b.undo,b.redo,b.checkpoint,b.selection_return);
        b.key(b'i');
        assert_eq!(&b.fields()[0][..14],b"RANGE WORDS 02");
        assert_eq!(&b.fields()[1][..20],b"LETTERS 02 DIGITS 01");
        assert_eq!(&b.fields()[2][..20],b"SPACES 02 SYMBOLS 01");
        for key in [b'x',b'y',b'u',b'd',b'\n',0x10,0x0e] {assert_eq!(b.key(key),Result::Paint);}
        assert!(b.text==prior.0&&b.selection_end==prior.1&&b.clip==prior.2&&b.undo==prior.3&&b.redo==prior.4&&b.checkpoint==prior.5&&b.selection_return==prior.6);
        b.key(b'\t');assert_eq!(b.fields()[1],b"A1  b!");
        b.key(b'\t');b.key(b'6');b.key(b'i');
        assert_eq!(&b.fields()[0][..14],b"RANGE WORDS 00");
        assert_eq!(&b.fields()[1][..20],b"LETTERS 00 DIGITS 00");
        assert_eq!(&b.fields()[2][..20],b"SPACES 00 SYMBOLS 00");
    }

    #[test]
    fn range_case_preview_only_changes_selected_ascii_letters_and_undoes() {
        let mut w = Workbench::empty();
        w.start(b"a1 Bc");
        for &key in &[b'6', 0x10, 0x10, b'u'] { w.key(key); }
        assert_eq!(w.fields()[1], b"a1 BC");
        assert_eq!(w.text(), b"a1 Bc");
        w.key(b'\t');
        assert_eq!(w.fields()[1], b"Bc");
        w.key(b'l');
        w.key(b'\n');
        assert_eq!(w.text(), b"a1 bc");
        w.key(b'u');
        assert_eq!(w.text(), b"a1 Bc");
    }

    #[test]
    fn range_compact_never_consumes_spaces_outside_selection() {
        let mut w = Workbench::empty();
        w.start(b"a    b");
        w.key(b'p');
        for &key in &[b'6', 0x10, 0x10, b's'] { w.key(key); }
        assert_eq!(w.fields()[1], b"a   b");
        w.key(b'\n');
        assert_eq!(w.text(), b"a   b");
        w.key(b'u');
        assert_eq!(w.text(), b"a    b");
        w.key(b'6');
        w.key(b's');
        assert_eq!(w.fields()[3], b"SELECT TEXT FIRST");
    }

    #[test]
    fn range_delete_preview_does_not_change_clipboard_and_is_atomic(){
        let mut w=Workbench::empty();w.start(b"abcd ef");
        // Seed an independent clipboard using the existing Copy action.
        w.key(b'h');w.key(b'6');w.key(0x0e);w.key(b'y');
        assert_eq!(w.clip.slice(),b"a");
        w.key(b'e');w.key(b'6');w.key(0x10);w.key(0x10);
        let before=w.text;let undo=w.undo;let redo=w.redo;
        w.key(b'd');assert_eq!(w.fields()[0],b"DELETE RANGE PREVIEW");
        assert_eq!(w.fields()[1],b"abcd ");assert_eq!(w.text,before);
        w.key(b'x');assert_eq!(w.text,before);assert_eq!(w.clip.slice(),b"a");
        w.key(b'\t');assert_eq!(w.text,before);assert_eq!(w.undo,undo);assert_eq!(w.redo,redo);
        assert_eq!(w.fields()[1],b"ef");
        w.key(b'd');assert_eq!(w.key(b'\n'),Result::Paint);
        assert_eq!(w.text(),b"abcd ");assert_eq!(w.text.cursor,5);assert_eq!(w.clip.slice(),b"a");
        w.key(b'u');assert_eq!(w.text,before);w.key(b'y');assert_eq!(w.text(),b"abcd ");
        w.key(b'h');w.key(b'6');w.key(b'd');assert_eq!(w.fields()[3],b"SELECT TEXT FIRST");
        w.key(b'e');w.key(b'd');w.key(b'\n');assert!(w.text().is_empty());assert_eq!(w.clip.slice(),b"a");
        w.key(b'u');assert_eq!(w.text(),b"abcd ");
    }

    #[test]
    fn checkpoint_difference_jumps_to_removed_tail_without_editing() {
        let mut w = Workbench::empty();
        w.start(b"abc");
        for &key in b"7s\tb7d" { w.key(key); }
        assert_eq!(w.fields()[0], b"CHECKPOINT DIFFERENCE");
        assert_eq!(w.fields()[1], b"ab");
        assert_eq!(w.fields()[2], b"abc");
        assert!(w.fields()[3].starts_with(b"FIRST DIFF COL 03"));
        w.key(b'\n');
        assert_eq!(w.text.cursor, 2);
        assert_eq!(w.text(), b"ab");
        w.key(b'u');
        assert_eq!(w.text(), b"abc");
        for &key in b"7d\n" { w.key(key); }
        assert!(w.fields()[3].starts_with(b"NO TEXT DIFFERENCE"));
        w.key(b'\t');
        assert_eq!(w.fields()[0], b"DRAFT CHECKPOINT");
    }

    #[test]
    fn exact_guest_range_and_difference_path_leaves_original_draft() {
        let mut w = Workbench::empty();
        w.start(b"viole");
        for &key in b"h7s\te6hu" { w.key(key); }
        assert_eq!(w.fields()[1], b"VIOLE");
        for &key in b"\nuhi" { w.key(key); }
        for &key in b"  \t6hs" { w.key(key); }
        assert_eq!(w.fields()[1], b" viole");
        for &key in b"\n7\nhix\t7d" { w.key(key); }
        assert_eq!(w.fields()[1], b"xviole");
        assert_eq!(w.fields()[2], b"viole");
        for &key in b"\nu" { w.key(key); }
        assert_eq!(w.text(), b"viole");
    }
}
