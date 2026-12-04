//! PID2's authenticated, read-only browser for its existing client surface.
use crate::{app_pixel_call, desktop_pixels::{Dirty, State}, file_handle_call, files_shared_listing,
    files_browser::{Browser, Entry, Scope}, terminal_fs::MAX_NAME, files_browser_view::{fields, extra_fields, Page, FIELD_ROWS, FIELD_WIDTH, FIELD_X},
    gui_protocol::{Command, COMMAND_LIMIT}, pixel_protocol::{Request, NATIVE_CANVAS_WIDTH, PUBLISH_CANVAS},
    r029_command, APP_CANVAS, APP_PIXELS_REGISTERED, FILES_INK, call};

const PAD_X: u16 = FIELD_X - 2;
const BROWSE_WIDTH: u16 = FIELD_WIDTH + 4;
const BROWSE_HEIGHT: u16 = 100;
const SPACE: &[u8] = b" ";

pub struct Pane {
    model: Browser,
    pub active: bool,
    filter_draft: Option<([u8; MAX_NAME], usize, Option<Entry>)>,
    page: Page,
    preview: [u8; 22],
    preview_len: usize,
}

impl Pane {
    pub const fn new() -> Self {
        Self { model: Browser::new(), active: false, filter_draft: None, page: Page::Listing, preview: [b' '; 22], preview_len: 0 }
    }

    fn set_preview(&mut self, text: &[u8]) {
        self.preview_len = text.len().min(self.preview.len());
        self.preview[..self.preview_len].copy_from_slice(&text[..self.preview_len]);
    }

    /// Clear stale preview data even when the selection survives.
    pub fn refresh(&mut self) {
        self.preview_len = 0;
        let mut listing = [0u8; 256];
        let len = files_shared_listing(&mut listing);
        if self.model.refresh(&listing[..len]).is_err() {
            let _ = self.model.refresh(b"");
            self.set_preview(b"LIST UNAVAILABLE");
        }
    }

    pub fn key(&mut self, key: u8) {
        if !self.active {
            if key == b'v' {
                *self = Self::new();
                self.active = true;
                self.refresh();
            }
            return;
        }
        if key == 0 {
            *self = Self::new();
        } else if let Some(before) = self.filter_draft {
            match key {
                b'\t' | b'\n' => self.filter_draft = None,
                0x10 => {
                    self.model.restore(before);
                    self.filter_draft = None;
                    self.set_preview(b"FILTER EDIT CANCELED");
                }
                k => { self.model.filter_key(k); self.preview_len = 0; }
            }
        } else if self.page != Page::Listing {
            match key {
                b'v' => *self = Self::new(),
                b'\t' | b'\n' => self.page = Page::Listing,
                b'h' if self.page == Page::Help => self.page = Page::HelpKeys,
                b'h' => self.page = Page::Help,
                b'i' => self.page = Page::Details,
                _ => {}
            }
        } else {
            match key {
                b'v' => *self = Self::new(),
                b'f' => { self.filter_draft = Some(self.model.snapshot()); self.preview_len = 0; },
                b'1' | b'2' | b'3' => {
                    let (scope, label): (Scope, &[u8]) = match key {
                        b'1' => (Scope::All, b"ALL ENTRIES"),
                        b'2' => (Scope::Files, b"FILES ONLY"),
                        _ => (Scope::Folders, b"FOLDERS ONLY"),
                    };
                    self.model.set_scope(scope);
                    self.set_preview(label);
                }
                b'k' => {
                    self.model.cycle_matching();
                    self.set_preview(extra_fields::match_label(self.model.matching()));
                }
                b'x' => {
                    self.model.reset_filter();
                    self.set_preview(b"VIEW FILTERS RESET");
                }
                b'g' | b'e' => {
                    self.model.at_edge(key == b'e');
                    self.preview_len = 0;
                }
                b'b' => {
                    let ok = self.model.remember();
                    self.set_preview(if ok { b"BOOKMARK SET" } else { b"NO SELECTED ENTRY" });
                }
                b'j' => {
                    let status = self.model.jump_mark();
                    self.set_preview(status);
                }
                b'u' => {
                    let ok = self.model.clear_mark();
                    self.set_preview(if ok { b"BOOKMARK CLEARED" } else { b"NO BOOKMARK" });
                }
                b'h' => self.page = Page::Help,
                b'i' => self.page = Page::Details,
                b'c' => { self.model.filter_key(0); self.preview_len = 0; },
                b's' => { self.model.cycle_order(); self.preview_len = 0; },
                b'r' => self.refresh(),
                b'n' => { self.model.move_by(3); self.preview_len = 0; },
                b'p' => { self.model.move_by(-3); self.preview_len = 0; },
                0x0e => { self.model.move_by(1); self.preview_len = 0; },
                0x10 => { self.model.move_by(-1); self.preview_len = 0; },
                b'\n' => self.open_preview(),
                _ => {}
            }
        }
    }

    fn open_preview(&mut self) {
        let Some(entry) = self.model.selected() else { self.set_preview(b"NO SELECTED FILE"); return; };
        if entry.directory { self.set_preview(b"FOLDER NO TEXT PREVIEW"); return; }
        let mut path = [0; 24];
        let n = entry.name.path(&mut path);
        let mut bytes = [0; 256];
        match read_preview(entry, &path[..n], &mut bytes) {
            Some(0) => self.set_preview(b"EMPTY FILE"),
            Some(n @ 1..=20) if bytes[..n].iter().all(|&b| (32..=126).contains(&b)) =>
                self.set_preview(&bytes[..n]),
            Some(n) if n > 20 => self.set_preview(b"TEXT PREVIEW TOO LONG"),
            Some(_) => self.set_preview(b"NO TEXT PREVIEW"),
            None => self.set_preview(b"PREVIEW UNAVAILABLE"),
        }
    }

    /// Publishes one atomic bounded region via the existing owned canvas.
    /// No legacy draw slots are added, nor is any other client region altered.
    pub fn publish(&self) -> bool {
        if call(4,0,0) != 2 || !unsafe { APP_PIXELS_REGISTERED } { return false; }
        let mut commands = [Command::EMPTY; COMMAND_LIMIT];
        let count = if self.active {
            let fill = r029_command(1,1,PAD_X,0,BROWSE_WIDTH,BROWSE_HEIGHT,0x00f7faff,&[]);
            let Ok(base) = Command::parse(&fill) else { return false; };
            commands[0] = base;
            let preview = if self.preview_len == 0 { SPACE } else { &self.preview[..self.preview_len] };
            for (i, (y, field)) in FIELD_ROWS.iter().copied().zip(match self.page {
                Page::Listing => fields(&self.model, self.filter_draft.is_some(), preview),
                page => extra_fields::render(&self.model, page),
            }).enumerate() {
                let packet = r029_command(1,2,FIELD_X,y,FIELD_WIDTH,14,FILES_INK,field.bytes());
                let Ok(draw) = Command::parse(&packet) else { return false; };
                commands[i+1] = draw;
            }
            commands.len()
        } else { 0 };
        let Some(state) = State::from_commands(1,&commands[..count]) else { return false; };
        let dirty = Dirty { x:PAD_X,y:0,width:BROWSE_WIDTH,height:BROWSE_HEIGHT };
        let canvas = unsafe { &mut *core::ptr::addr_of_mut!(APP_CANVAS.pixels) };
        if !state.raster_canvas(dirty, canvas, NATIVE_CANVAS_WIDTH) { return false; }
        let mut publish = Request::new(PUBLISH_CANVAS,1);
        publish.x = dirty.x; publish.y = dirty.y;
        publish.width = dirty.width; publish.height = dirty.height;
        app_pixel_call(publish) == 0
    }
}

fn read_preview(entry: Entry, path: &[u8], bytes: &mut [u8; 256]) -> Option<usize> {
    if entry.directory { return None; }
    let fd = file_handle_call(1,path,0,1,bytes,0);
    if fd == 0 || fd == u64::MAX { return None; }
    let got_lease = file_handle_call(34,b"",fd,0,bytes,0) == 0;
    let count = if got_lease { file_handle_call(2,b"",fd,0,bytes,21) } else { u64::MAX };
    let released = !got_lease || file_handle_call(36,b"",fd,0,bytes,0) == 0;
    let closed = file_handle_call(5,b"",fd,0,bytes,0) == 0;
    (released && closed && count <= 21).then_some(count as usize)
}
