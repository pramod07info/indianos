//! A bounded form in Terminal's own window. Only the existing physical-Enter
//! broker may dispatch its typed request. The form never opens a descriptor.
use crate::terminal_fs::{Command, Name, MAX_DATA};

const NAME_LIMIT: usize = 13; // HierVfs caps /shared/<name> at 21 bytes.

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
    Saved,
    InputLost,
}

pub struct Notes {
    page: Page,
    name: [u8; NAME_LIMIT],
    name_len: usize,
    body: [u8; MAX_DATA],
    body_len: usize,
    status: &'static [u8],
    blocked: bool,
}

impl Notes {
    pub const fn new() -> Self {
        Self { page: Page::Menu, name: [0; NAME_LIMIT], name_len: 0,
               body: [0; MAX_DATA], body_len: 0, status: b"N NEW O OPEN", blocked: false }
    }

    pub fn fields(&self) -> [&[u8]; 4] {
        let (heading, field): (&[u8], &[u8]) = match self.page {
            Page::Menu => (b"HOME CANVAS NOTES", b"CHOOSE NEW OR OPEN"),
            Page::Name { new: true } => (b"NEW NOTE NAME", &self.name[..self.name_len]),
            Page::Name { new: false } => (b"OPEN NOTE NAME", &self.name[..self.name_len]),
            Page::Body { .. } | Page::Wait { opening: false, .. } => (b"NOTE TEXT", &self.body[..self.body_len]),
            Page::Wait { opening: true, .. } => (b"OPEN NOTE NAME", &self.name[..self.name_len]),
            Page::Saved => (b"NOTE SAVED", &self.body[..self.body_len]),
            Page::InputLost => (b"NOTES PAUSED", b"DRAFT DISCARDED"),
        };
        let target: &[u8] = match self.page {
            Page::Body { .. } | Page::Saved | Page::Wait { .. } => &self.name[..self.name_len],
            _ => b"TAB CLOSES NOTES",
        };
        [heading, field, target, self.status]
    }

    fn forget(&mut self) {
        self.name.fill(0);
        self.body.fill(0);
        self.name_len = 0;
        self.body_len = 0;
        self.blocked = false;
    }

    pub fn key(&mut self, key: u8) -> Action {
        if key == b'\t' {
            self.forget();
            return Action::Close;
        }
        if key == 0 {
            // A dropped stream cannot append to or save a previous draft.
            self.forget();
            self.page = Page::InputLost;
            self.status = b"ENTER TO RESTART";
            return Action::Paint;
        }
        if self.blocked {
            if matches!(key, 8 | 127) {
                self.blocked = false;
                self.status = b"INPUT CORRECTED";
            }
            return Action::Paint;
        }
        let enter = matches!(key, b'\n' | b'\r');
        match self.page {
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
            Page::Name { .. } if matches!(key, 8 | 127) => {
                self.name_len = self.name_len.saturating_sub(1);
                self.name[self.name_len] = 0;
                self.status = b"ENTER TO CONTINUE";
            }
            Page::Name { .. } if key.is_ascii_alphanumeric() || matches!(key, b'.' | b'-' | b'_') => {
                if self.name_len == NAME_LIMIT {
                    self.blocked = true;
                    self.status = b"MAX 13 USE BACKSPACE";
                } else {
                    self.name[self.name_len] = key;
                    self.name_len += 1;
                    self.status = b"ENTER TO CONTINUE";
                }
            }
            Page::Name { .. } => { self.blocked = true; self.status = b"INVALID USE BACKSPACE"; },
            Page::Body { new: true } if key == 0x10 => {
                self.page = Page::Name { new: true };
                self.status = b"ENTER TO CONTINUE";
            }
            Page::Body { new } if enter => {
                if self.body_len == 0 {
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
                self.status = if new { b"ENTER SAVES NEW NOTE" } else { b"ENTER SAVES CHANGES" };
            }
            Page::Body { new } if (32..=126).contains(&key) => {
                if self.body_len == MAX_DATA {
                    self.blocked = true;
                    self.status = b"MAX 20 USE BACKSPACE";
                } else {
                    self.body[self.body_len] = key;
                    self.body_len += 1;
                    self.status = if new { b"ENTER SAVES NEW NOTE" } else { b"ENTER SAVES CHANGES" };
                }
            }
            Page::Saved | Page::InputLost if enter => *self = Self::new(),
            _ => {}
        }
        Action::Paint
    }

    /// Called only on a validated reply from PID1. Never retries an operation.
    pub fn reply(&mut self, reply: &[u8]) {
        let Page::Wait { new, opening } = self.page else { return };
        if opening {
            if let Some(data) = reply.strip_prefix(b"D")
                .filter(|data| data.len() <= MAX_DATA && data.iter().all(|b| (32..=126).contains(b))) {
                self.body.fill(0);
                self.body[..data.len()].copy_from_slice(data);
                self.body_len = data.len();
                self.page = Page::Body { new: false };
                self.status = b"ENTER SAVES CHANGES";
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
