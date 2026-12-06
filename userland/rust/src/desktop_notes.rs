//! A bounded form in Terminal's own window. Only the existing physical-Enter
//! broker may dispatch its typed request. The form never opens a descriptor.
use crate::terminal_fs::{Command, Name, MAX_DATA};

const NAME_LIMIT: usize = 13; // HierVfs caps /shared/<name> at 21 bytes.
const EDIT_HINT: &[u8] = b"ENTER SAVE UP COPY";

fn edit_name(buf: &mut [u8; NAME_LIMIT], len: &mut usize, key: u8) -> Result<(), &'static [u8]> {
    if matches!(key, 8 | 127) {
        *len = len.saturating_sub(1);
        buf[*len] = 0;
    } else if key.is_ascii_alphanumeric() || matches!(key, b'.' | b'-' | b'_') {
        if *len == NAME_LIMIT {
            return Err(b"MAX 13 USE BACKSPACE");
        }
        buf[*len] = key;
        *len += 1;
    } else {
        return Err(b"INVALID USE BACKSPACE");
    }
    Ok(())
}

const HELP: &[(&[u8], &[u8], &[u8])] = &[
    (b"NOTES HELP 1 OF 3", b"N NEW NOTE", b"O OPEN BY NAME"),
    (b"NOTES HELP 2 OF 3", b"ENTER SAVES CHANGES", b"UP COPIES OPEN NOTE"),
    (b"NOTES HELP 3 OF 3", b"DOWN REVIEWS CHANGES", b"TAB ASKS TO DISCARD"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Paint,
    Close,
    Submit(Command),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Menu,
    Name { new: bool },
    Body { new: bool },
    Wait { new: bool, opening: bool },
    Confirm { previous: Entry, revert: bool },
    CopyName,
    CopyWait,
    CopySaved,
    Help(usize),
    Saved,
    InputLost,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Name { new: bool },
    Body { new: bool },
}

pub struct Notes {
    page: Page,
    name: [u8; NAME_LIMIT],
    name_len: usize,
    body: [u8; MAX_DATA],
    body_len: usize,
    original: [u8; MAX_DATA],
    original_len: usize,
    status: &'static [u8],
    blocked: bool,
    previous_status: &'static [u8],
    copy: [u8; NAME_LIMIT],
    copy_len: usize,
    copy_blocked: bool,
    show_saved: bool,
}

impl Notes {
    pub const fn new() -> Self {
        Self { page: Page::Menu, name: [0; NAME_LIMIT], name_len: 0,
               body: [0; MAX_DATA], body_len: 0, original: [0; MAX_DATA], original_len: 0,
               status: b"N NEW O OPEN H HELP", blocked: false, previous_status: b"",
               copy: [0; NAME_LIMIT], copy_len: 0, copy_blocked: false, show_saved: true }
    }

    pub fn fields(&self) -> [&[u8]; 4] {
        let (heading, field): (&[u8], &[u8]) = match self.page {
            Page::Menu => (b"HOME CANVAS NOTES", b"CHOOSE NEW OR OPEN"),
            Page::Name { new: true } => (b"NEW NOTE NAME", &self.name[..self.name_len]),
            Page::Name { new: false } => (b"OPEN NOTE NAME", &self.name[..self.name_len]),
            Page::Body { .. } | Page::Wait { opening: false, .. } => (b"NOTE TEXT", &self.body[..self.body_len]),
            Page::Wait { opening: true, .. } => (b"OPEN NOTE NAME", &self.name[..self.name_len]),
            Page::Confirm { revert: false, .. } => (b"DISCARD THIS DRAFT", b"D LEAVES WITHOUT SAVE"),
            Page::Confirm { revert: true, .. } if self.show_saved =>
                (b"SAVED TEXT PREVIEW", &self.original[..self.original_len]),
            Page::Confirm { revert: true, .. } =>
                (b"DRAFT TEXT PREVIEW", &self.body[..self.body_len]),
            Page::CopyName | Page::CopyWait => (b"SAVE NOTE COPY", &self.copy[..self.copy_len]),
            Page::CopySaved => (b"NOTE COPY SAVED", &self.body[..self.body_len]),
            Page::Help(index) => (HELP[index].0, HELP[index].1),
            Page::Saved => (b"NOTE SAVED", &self.body[..self.body_len]),
            Page::InputLost => (b"NOTES PAUSED", b"DRAFT DISCARDED"),
        };
        let target: &[u8] = match self.page {
            Page::Body { .. } | Page::Saved | Page::Wait { .. } | Page::Confirm { revert: false, .. } =>
                &self.name[..self.name_len],
            Page::Confirm { revert: true, .. } => b"R RESTORES SAVED TEXT",
            Page::CopyName | Page::CopyWait => b"UP RETURNS TO DRAFT",
            Page::CopySaved => &self.copy[..self.copy_len],
            Page::Help(index) => HELP[index].2,
            _ => b"TAB CLOSES NOTES",
        };
        [heading, field, target, self.status]
    }

    fn clear_copy(&mut self) {
        self.copy.fill(0);
        self.copy_len = 0;
        self.copy_blocked = false;
    }

    fn forget(&mut self) {
        self.clear_copy();
        self.name.fill(0);
        self.body.fill(0);
        self.name_len = 0;
        self.body_len = 0;
        self.original.fill(0);
        self.original_len = 0;
        self.blocked = false;
    }

    fn dirty(&self, new: bool) -> bool {
        self.blocked || if new {
            self.body_len != 0 || self.name_len != 0
        } else {
            self.body[..self.body_len] != self.original[..self.original_len]
        }
    }

    fn confirm(&mut self, previous: Entry, revert: bool) -> Action {
        self.previous_status = self.status;
        self.page = Page::Confirm { previous, revert };
        self.show_saved = true;
        self.status = if revert { b"DOWN COMPARES ENTER" } else { b"ENTER KEEPS EDITING" };
        Action::Paint
    }

    fn copy_key(&mut self, key: u8, enter: bool) -> Action {
        if matches!(key, b'\t' | 0x10) {
            self.clear_copy();
            self.page = Page::Body { new: false };
            self.status = self.previous_status;
        } else if self.copy_blocked {
            if matches!(key, 8 | 127) {
                self.copy_blocked = false;
                self.status = b"ENTER SAVES COPY";
            }
        } else if enter {
            if self.copy[..self.copy_len] == self.name[..self.name_len] {
                self.status = b"USE A DIFFERENT NAME";
            } else if let Some(name) = Name::parse(&self.copy[..self.copy_len]) {
                self.page = Page::CopyWait;
                self.status = b"SAVING COPY";
                return Action::Submit(Command::CreateNote {
                    name, bytes: self.body, len: self.body_len as u8,
                });
            } else {
                self.status = b"ENTER A VALID NAME";
            }
        } else {
            match edit_name(&mut self.copy, &mut self.copy_len, key) {
                Ok(()) => self.status = b"ENTER SAVES COPY",
                Err(status) => { self.copy_blocked = true; self.status = status; }
            }
        }
        Action::Paint
    }

    pub fn key(&mut self, key: u8) -> Action {
        if key == 0 {
            // A dropped stream cannot append to or save a previous draft.
            self.forget();
            self.page = Page::InputLost;
            self.status = b"ENTER TO RESTART";
            return Action::Paint;
        }
        let enter = matches!(key, b'\n' | b'\r');
        if self.page == Page::CopyName {
            return self.copy_key(key, enter);
        }
        if self.page == Page::CopyWait {
            return Action::Paint;
        }
        if let Page::Help(index) = self.page {
            if enter || key == b'\t' || matches!(key, b'h' | b'H') {
                self.page = Page::Menu;
                self.status = b"N NEW O OPEN H HELP";
            } else if key == 0x10 {
                self.page = Page::Help(index.saturating_sub(1));
            } else if key == 0x0e {
                self.page = Page::Help((index + 1).min(HELP.len() - 1));
            }
            return Action::Paint;
        }
        if let Page::Confirm { previous, revert } = self.page {
            let resume = match previous {
                Entry::Name { new } => Page::Name { new },
                Entry::Body { new } => Page::Body { new },
            };
            if enter || key == b'\t' {
                self.page = resume;
                self.status = self.previous_status;
            } else if revert && key == 0x0e {
                self.show_saved = !self.show_saved;
            } else if !revert && matches!(key, b'd' | b'D') {
                self.forget();
                return Action::Close;
            } else if revert && matches!(key, b'r' | b'R') {
                self.body = self.original;
                self.body_len = self.original_len;
                self.blocked = false;
                self.page = resume;
                self.status = b"SAVED TEXT RESTORED";
            }
            return Action::Paint;
        }
        if key == b'\t' {
            return match self.page {
                Page::Body { new } if self.dirty(new) =>
                    self.confirm(Entry::Body { new }, false),
                Page::Name { new: true } if self.dirty(true) =>
                    self.confirm(Entry::Name { new: true }, false),
                Page::Wait { .. } => Action::Paint,
                _ => { self.forget(); Action::Close }
            };
        }
        if key == 0x0e && self.page == (Page::Body { new: false }) {
            if self.dirty(false) {
                return self.confirm(Entry::Body { new: false }, true);
            }
            self.status = b"NO CHANGES TO RESTORE";
            return Action::Paint;
        }
        if self.blocked {
            if matches!(key, 8 | 127) {
                self.blocked = false;
                self.status = b"INPUT CORRECTED";
            }
            return Action::Paint;
        }
        match self.page {
            Page::Menu if matches!(key, b'h' | b'H') => {
                self.page = Page::Help(0);
                self.status = b"ARROWS PAGE ENTER BACK";
            }
            Page::Menu if matches!(key, b'n' | b'N' | b'o' | b'O') => {
                self.forget();
                self.page = Page::Name { new: matches!(key, b'n' | b'N') };
                self.status = b"ENTER TO CONTINUE";
            }
            Page::Name { new } if enter => {
                if let Some(name) = Name::parse(&self.name[..self.name_len]) {
                    if !new {
                        self.page = Page::Wait { new, opening: true };
                        return Action::Submit(Command::Read(name));
                    }
                    self.page = Page::Body { new };
                    self.status = b"ENTER SAVES NEW NOTE";
                } else {
                    self.status = b"ENTER A VALID NAME";
                }
            }
            Page::Name { .. } => {
                match edit_name(&mut self.name, &mut self.name_len, key) {
                    Ok(()) => self.status = b"ENTER TO CONTINUE",
                    Err(status) => { self.blocked = true; self.status = status; }
                }
            }
            Page::Body { new: true } if key == 0x10 => {
                self.page = Page::Name { new: true };
                self.status = b"ENTER TO CONTINUE";
            }
            Page::Body { new: false } if key == 0x10 => {
                if self.body_len == 0 {
                    self.status = b"ENTER SOME TEXT";
                } else {
                    self.clear_copy();
                    self.previous_status = self.status;
                    self.page = Page::CopyName;
                    self.status = b"ENTER SAVES COPY";
                }
            }
            Page::Body { new } if enter => {
                if !new && !self.dirty(false) {
                    self.status = b"NO CHANGES TO SAVE";
                } else if self.body_len == 0 {
                    self.status = b"ENTER SOME TEXT";
                } else if let Some(name) = Name::parse(&self.name[..self.name_len]) {
                    self.page = Page::Wait { new, opening: false };
                    let len = self.body_len as u8;
                    return Action::Submit(if new {
                        Command::CreateNote { name, bytes: self.body, len }
                    } else {
                        Command::Put { name, bytes: self.body, len }
                    });
                }
            }
            Page::Body { new } if matches!(key, 8 | 127) => {
                self.body_len = self.body_len.saturating_sub(1);
                self.body[self.body_len] = 0;
                self.status = if new { b"ENTER SAVES NEW NOTE" } else { EDIT_HINT };
            }
            Page::Body { new } if (32..=126).contains(&key) => {
                if self.body_len == MAX_DATA {
                    self.blocked = true;
                    self.status = b"MAX 20 USE BACKSPACE";
                } else {
                    self.body[self.body_len] = key;
                    self.body_len += 1;
                    self.status = if new { b"ENTER SAVES NEW NOTE" } else { EDIT_HINT };
                }
            }
            Page::Saved | Page::CopySaved | Page::InputLost if enter => *self = Self::new(),
            _ => {}
        }
        Action::Paint
    }

    /// Called only on a validated reply from PID1. Never retries an operation.
    pub fn reply(&mut self, reply: &[u8]) {
        if self.page == Page::CopyWait {
            if reply == b"O" {
                self.page = Page::CopySaved;
                self.status = b"ORIGINAL NOT CHANGED";
            } else {
                self.page = Page::CopyName;
                self.status = b"COPY NOT SAVED";
            }
            return;
        }
        let Page::Wait { new, opening } = self.page else { return };
        if opening {
            if let Some(data) = reply.strip_prefix(b"D")
                .filter(|data| data.len() <= MAX_DATA && data.iter().all(|b| (32..=126).contains(b))) {
                self.body.fill(0);
                self.body[..data.len()].copy_from_slice(data);
                self.body_len = data.len();
                self.original = self.body;
                self.original_len = self.body_len;
                self.page = Page::Body { new: false };
                self.status = EDIT_HINT;
            } else {
                self.page = Page::Name { new: false };
                self.status = b"COULD NOT OPEN NOTE";
            }
        } else if reply == b"O" {
            self.page = Page::Saved;
            self.status = b"SAVED";
        } else {
            self.page = Page::Body { new };
            self.status = b"NOT SAVED DRAFT KEPT";
        }
    }
}
