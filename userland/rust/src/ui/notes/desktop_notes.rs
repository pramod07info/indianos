//! A bounded form in Terminal's own window. Only the existing physical-Enter
//! broker may dispatch its typed request. The form never opens a descriptor.
use crate::terminal_fs::{Command, Name, MAX_DATA, NOTE_NAME_LIMIT as NAME_LIMIT, edit_note_name as edit_name};
use crate::long_document::{self,editor::LargeEditor,large_request::{Request as LargeRequest,Reply as LargeReply}};
#[path = "notes_workbench.rs"]
mod workbench;
#[path = "notes_catalog.rs"]
mod catalog;
use catalog::{Catalog, Query};
use workbench::{Result as BenchResult, Workbench};

const EDIT_HINT: &[u8] = b"ENTER SAVE UP COPY";
#[path="../shared/notes_menu_layout.rs"]
pub mod menu_layout;
const MENU_HINT: &[u8] = menu_layout::ENTRY_HINT;
const RECENT_HINT: &[u8] = b"ENTER OPENS C CLEARS";
const RECENT_LIMIT: usize = 4;
const FAVORITES_LIMIT: usize = 4;
const FAVORITES_HINT: &[u8] = b"ENTER OPEN M FIRST";
const FAVORITE_OPTIONS_HINT: &[u8] = b"H E L R C U RECOVER";
const RECENT_OPTIONS_HINT: &[u8] = b"H E U RECOVER TAB";

/// One explicitly shelved draft. This is RAM only, not a saved note.
#[derive(Clone, Copy)]
struct ShelvedDraft {
    source: Name,
    body: [u8; MAX_DATA],
    len: usize,
    was_new: bool,
}

/// Bounded history/pin recovery: names only, never note contents.
#[derive(Clone, Copy)]
struct ListRecovery {
    names: [Option<Name>; 4],
    len: usize,
    index: usize,
}

/// Session-only recent names, favorites and an explicitly shelved draft.
/// Terminal carries it across closing the form; a new session starts empty.
#[derive(Clone, Copy)]
pub struct Recents {
    entries: [Option<Name>; RECENT_LIMIT],
    len: usize,
    favorites: [Option<Name>; FAVORITES_LIMIT],
    favorites_len: usize,
    shelf: Option<ShelvedDraft>,
    history_recovery: Option<ListRecovery>,
    favorite_recovery: Option<ListRecovery>,
}

impl Recents {
    pub const fn new() -> Self {
        Self { entries: [None; RECENT_LIMIT], len: 0,
            favorites: [None; FAVORITES_LIMIT], favorites_len: 0, shelf: None,
            history_recovery: None, favorite_recovery: None }
    }

    fn remember(&mut self, name: Name) {
        if self.at(0) == Some(&name) { return; }
        // An actual new open or save supersedes old history recovery.
        self.history_recovery = None;
        let displaced = self.entries[..self.len].iter().position(|entry| *entry == Some(name))
            .unwrap_or_else(|| {
                self.len = (self.len + 1).min(RECENT_LIMIT);
                self.len - 1
            });
        self.entries.copy_within(..displaced, 1);
        self.entries[0] = Some(name);
    }

    fn forget(&mut self, index: usize) {
        if index < self.len {
            self.history_recovery = Some(ListRecovery { names: self.entries, len: self.len, index });
            self.entries.copy_within(index + 1..self.len, index);
            self.len -= 1;
            self.entries[self.len] = None;
        }
    }

    fn at(&self, index: usize) -> Option<&Name> {
        self.entries.get(index)?.as_ref()
    }

    fn clear_history(&mut self, index: usize) {
        if self.len == 0 { return; }
        self.history_recovery = Some(ListRecovery { names: self.entries, len: self.len, index });
        self.entries.fill(None);
        self.len = 0;
    }

    fn pin(&mut self, name: Name) -> &'static [u8] {
        if self.favorites[..self.favorites_len].contains(&Some(name)) {
            return b"ALREADY FAVORITE";
        }
        if self.favorites_len == FAVORITES_LIMIT { return b"FAVORITES FULL"; }
        self.capture_favorites(self.favorites_len.saturating_sub(1));
        self.favorites[self.favorites_len] = Some(name);
        self.favorites_len += 1;
        b"NOTE PINNED"
    }

    fn favorite_index(&self, name: Name) -> Option<usize> {
        self.favorites[..self.favorites_len].iter().position(|slot| *slot == Some(name))
    }

    fn unpin_name(&mut self, name: Name) -> bool {
        if let Some(index) = self.favorite_index(name) {
            self.unpin(index);
            true
        } else { false }
    }

    fn favorite(&self, index: usize) -> Option<&Name> {
        self.favorites.get(index)?.as_ref()
    }

    fn unpin(&mut self, index: usize) {
        if index < self.favorites_len {
            self.capture_favorites(index);
            self.favorites.copy_within(index + 1..self.favorites_len, index);
            self.favorites_len -= 1;
            self.favorites[self.favorites_len] = None;
        }
    }

    /// Swap only adjacent pinned names; never select or open a different note.
    fn move_favorite_step(&mut self, index: usize, later: bool) -> Option<usize> {
        if index >= self.favorites_len { return None; }
        let next = if later { index.checked_add(1)? } else { index.checked_sub(1)? };
        if next >= self.favorites_len { return None; }
        self.capture_favorites(index);
        self.favorites.swap(index, next);
        Some(next)
    }

    fn clear_favorites(&mut self, index: usize) {
        if self.favorites_len == 0 { return; }
        self.capture_favorites(index);
        self.favorites.fill(None);
        self.favorites_len = 0;
    }

    fn move_favorite_first(&mut self, index: usize) {
        if index > 0 && index < self.favorites_len {
            self.capture_favorites(index);
            let name = self.favorites[index];
            self.favorites.copy_within(..index, 1);
            self.favorites[0] = name;
        }
    }

    fn capture_favorites(&mut self, index: usize) {
        self.favorite_recovery = Some(ListRecovery { names: self.favorites, len: self.favorites_len, index });
    }

    fn recovery(&self, favorite: bool) -> Option<&ListRecovery> {
        if favorite { self.favorite_recovery.as_ref() } else { self.history_recovery.as_ref() }
    }

    fn forget_recovery(&mut self, favorite: bool) {
        if favorite { self.favorite_recovery = None; } else { self.history_recovery = None; }
    }

    fn restore_list(&mut self, favorite: bool) -> Option<usize> {
        let reference = if favorite { self.favorite_recovery.take()? } else { self.history_recovery.take()? };
        if favorite { self.favorites = reference.names; self.favorites_len = reference.len; }
        else { self.entries = reference.names; self.len = reference.len; }
        Some(reference.index.min(reference.len.saturating_sub(1)))
    }
}

/// Both session lists are limited to four entries. No formatted allocation.
fn list_position(index: usize, len: usize) -> &'static [u8] {
    match (index, len) {
        (0, 1) => b"01 OF 01",
        (0, 2) => b"01 OF 02", (1, 2) => b"02 OF 02",
        (0, 3) => b"01 OF 03", (1, 3) => b"02 OF 03", (2, 3) => b"03 OF 03",
        (0, 4) => b"01 OF 04", (1, 4) => b"02 OF 04",
        (2, 4) => b"03 OF 04", (3, 4) => b"04 OF 04",
        _ => b"00 OF 00",
    }
}

// Keep the physical navigation hint visible without allocating or altering
// the existing list position labels. Single/empty snapshots cannot scroll.
fn recovery_position(index: usize, len: usize) -> &'static [u8] {
    match (index, len) {
        (0, 2) => b"01 OF 02 UP DOWN", (1, 2) => b"02 OF 02 UP DOWN",
        (0, 3) => b"01 OF 03 UP DOWN", (1, 3) => b"02 OF 03 UP DOWN",
        (2, 3) => b"03 OF 03 UP DOWN",
        (0, 4) => b"01 OF 04 UP DOWN", (1, 4) => b"02 OF 04 UP DOWN",
        (2, 4) => b"03 OF 04 UP DOWN", (3, 4) => b"04 OF 04 UP DOWN",
        _ => list_position(index, len),
    }
}


const HELP: &[(&[u8], &[u8], &[u8])] = &[
    (b"NOTES HELP 1 OF 6 BACK", b"N NEW B BROWSE", b"O OPEN BY NAME"),
    (b"NOTES HELP 2 OF 6 BACK", b"R RECENT P FAVORITES", b"ENTER OPENS CHOSEN"),
    (b"NOTES HELP 3 OF 6 BACK", b"ENTER SAVES CHANGES", b"UP COPIES OPEN NOTE"),
    (b"NOTES HELP 4 OF 6 BACK", b"DOWN REVIEWS CHANGES", b"REVIEW T OPENS TOOLS"),
    (b"NOTES HELP 5 OF 6 BACK", b"TAB THEN S SHELVES", b"S SHELF SESSION ONLY"),
    (b"NOTES HELP 6 OF 6 BACK", b"V REVIEW SAVED TEXT", b"ENTER CHECKS READBACK"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Paint,
    Close,
    Submit(Command),
    LongSubmit(long_document::Request),
    LargeSubmit(LargeRequest),
    ListShared,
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
    VerifySaved { copy: bool, waiting: bool },
    VerifyResult { copy: bool },
    Help(usize),
    Recent,
    RecentWait,
    Favorites,
    FavoriteWait,
    PinInspect { catalog: bool },
    ClearRecents,
    ListOptions { favorite: bool },
    ListRecovery { favorite: bool, preview: usize },
    ClearFavorites,
    Shelf,
    ClearShelf,
    ShelfReview { new: bool, incoming: bool },
    ReplaceShelf { new: bool },
    CatalogPrompt { refresh: bool },
    CatalogWait,
    Catalog,
    CatalogFind,
    CatalogOptions,
    CatalogDetails,
    CatalogPrevious { target: bool },
    CatalogOpen,
    FilesConfirm,
    FilesWait,
    Workbench { new: bool },
    LongOpenConfirm,
    LongOpenWait,
    LargeOpenConfirm,
    LargeOpenWait,
    LongActive,
    LargeActive,
    LongFilesDone,
    Saved,
    InputLost,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Name { new: bool },
    Body { new: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ListOrigin { Browse, Recent, Favorites }

pub struct Notes {
    page: Page,
    origin: Option<ListOrigin>,
    resumed_shelf: bool,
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
    recent: Recents,
    recent_index: usize,
    favorite_index: usize,
    favorite_return: Option<(bool, Name)>, // exact Pin Inspect source (catalog vs recent)
    bench: Workbench,
    large: Option<LargeEditor>,
    compatible_pending: Option<LargeRequest>,
    large_query: Option<long_document::fragmented_read::Query>,
    long_from_files: bool,
    catalog: Catalog,
    catalog_query: Option<Query>,
    catalog_ready: bool,
    named_from_catalog: bool,
}

impl Notes {
    #[cfg(test)]
    pub const fn new() -> Self { Self::with_recents(Recents::new()) }

    pub const fn with_recents(recent: Recents) -> Self {
        Self { page: Page::Menu, origin: None, resumed_shelf: false, name: [0; NAME_LIMIT], name_len: 0,
               body: [0; MAX_DATA], body_len: 0, original: [0; MAX_DATA], original_len: 0,
               status: MENU_HINT, blocked: false, previous_status: b"",
               copy: [0; NAME_LIMIT], copy_len: 0, copy_blocked: false, show_saved: true,
               recent, recent_index: 0, favorite_index: 0, favorite_return: None, bench: Workbench::empty(), large: None, compatible_pending: None, large_query: None, long_from_files: false, catalog: Catalog::new(),
               catalog_query: None, catalog_ready: false, named_from_catalog: false }
    }

    pub fn from_files(recent: Recents, name: Name) -> Option<Self> {
        let mut form = Self::with_recents(recent);
        if name.as_bytes().len() > NAME_LIMIT { return None; }
        form.name_len = name.as_bytes().len();
        form.name[..form.name_len].copy_from_slice(name.as_bytes());
        form.page = Page::FilesConfirm;
        form.status = b"ENTER SHORT DOWN LONG";
        Some(form)
    }

    pub fn recents(&self) -> Recents { self.recent }

    /// Select the case-sensitive private font only for the actual longer
    /// document's visible name/body, not short Notes or the Terminal shell.
    pub fn document_rows(&self)->[bool;3]{
        match self.page{
            Page::LongActive|Page::LargeActive=>self.large.as_ref().expect("large editor invariant").document_rows(),
            Page::LongOpenConfirm|Page::LongOpenWait|Page::LargeOpenConfirm|Page::LargeOpenWait|Page::LongFilesDone=>[false,true,false],
            _=>[false;3],
        }
    }

    pub fn selection_masks(&self)->[u32;3]{
        if self.page==Page::LargeActive{
            self.large.as_ref().map_or([0;3],LargeEditor::selection_masks)
        }else{[0;3]}
    }

    pub fn fields(&self) -> [&[u8]; 4] {
        let (heading, field): (&[u8], &[u8]) = match self.page {
            Page::Menu => (b"HOME CANVAS NOTES", menu_layout::SHELF_HELP),
            Page::Name { new: true } => (b"NEW NOTE NAME", &self.name[..self.name_len]),
            Page::FilesConfirm | Page::FilesWait => (b"OPEN FILE IN NOTES", &self.name[..self.name_len]),
            Page::Name { new: false } => (b"OPEN NOTE NAME", &self.name[..self.name_len]),
            Page::LongOpenConfirm | Page::LongOpenWait => (b"OPEN LONG NOTE", &self.name[..self.name_len]),
            Page::LongActive|Page::LargeActive => return self.large.as_ref().expect("large editor invariant").fields(),
            Page::LargeOpenConfirm | Page::LargeOpenWait => (b"OPEN 256 BYTE NOTE", &self.name[..self.name_len]),
            Page::LongFilesDone => (b"LONG DRAFT DISCARDED", &self.name[..self.name_len]),
            Page::Body { .. } | Page::Wait { opening: false, .. } => (b"NOTE TEXT", &self.body[..self.body_len]),
            Page::Wait { opening: true, .. } => (b"OPEN NOTE NAME", &self.name[..self.name_len]),
            Page::Confirm { revert: false, .. } => (b"DISCARD THIS DRAFT", b"D DISCARD S SHELVE"),
            Page::Confirm { revert: true, .. } if self.show_saved =>
                (b"SAVED TEXT PREVIEW", &self.original[..self.original_len]),
            Page::Confirm { revert: true, .. } =>
                (b"DRAFT TEXT PREVIEW", &self.body[..self.body_len]),
            Page::CopyName | Page::CopyWait => (b"SAVE NOTE COPY", &self.copy[..self.copy_len]),
            Page::CopySaved => (b"NOTE COPY SAVED", &self.body[..self.body_len]),
            Page::VerifySaved { .. } => (b"VERIFY SAVED TEXT", b"READ ONLY"),
            Page::VerifyResult { .. } => (b"SAVE CHECK RESULT", b"TAB BACK TO RECEIPT"),
            Page::Help(index) => (HELP[index].0, HELP[index].1),
            Page::Recent | Page::RecentWait => (if self.page==Page::Recent{b"RECENT NOTES      BACK"}else{b"RECENT NOTES".as_slice()}, self.recent.at(self.recent_index)
                .map_or(b"NO RECENT NOTES", Name::as_bytes)),
            Page::Favorites | Page::FavoriteWait => (if self.page==Page::Favorites{b"FAVORITE NOTES    BACK"}else{b"FAVORITE NOTES".as_slice()}, self.recent.favorite(self.favorite_index)
                .map_or(b"NO FAVORITE NOTES", Name::as_bytes)),
            Page::PinInspect { catalog } => (b"NOTE PIN STATUS",
                self.pin_target(catalog).map_or(b"NO NOTE", Name::as_bytes)),
            Page::ClearRecents => (b"CLEAR RECENT NOTES", b"Y CLEARS HISTORY"),
            Page::ListOptions { favorite: true } => (b"FAVORITE OPTIONS", self.recent.favorite(self.favorite_index)
                .map_or(b"NO FAVORITE NOTES", Name::as_bytes)),
            Page::ListOptions { favorite: false } => (b"RECENT OPTIONS", self.recent.at(self.recent_index)
                .map_or(b"NO RECENT NOTES", Name::as_bytes)),
            Page::ClearFavorites => (b"CLEAR FAVORITES", b"Y REMOVES ALL PINS"),
            Page::ListRecovery { favorite, preview } => (
                if favorite { b"FAVORITE RECOVERY" } else { b"RECENT RECOVERY" },
                self.recent.recovery(favorite).map_or(b"NO LIST RECOVERY".as_slice(), |r|
                    r.names.get(preview).and_then(Option::as_ref).map_or(b"EMPTY LIST", Name::as_bytes))),
            Page::Shelf => (b"DRAFT SHELF       BACK", self.recent.shelf.as_ref()
                .map_or(b"NO SHELVED DRAFT".as_slice(), |draft| &draft.body[..draft.len])),
            Page::ClearShelf => (b"CLEAR DRAFT SHELF", self.recent.shelf.as_ref()
                .map_or(b"NO SHELVED DRAFT".as_slice(), |draft| &draft.body[..draft.len])),
            Page::ShelfReview { incoming: false, .. } => (b"CURRENT DRAFT SHELF",
                self.recent.shelf.as_ref().map_or(b"NO SHELVED DRAFT".as_slice(), |draft| &draft.body[..draft.len])),
            Page::ShelfReview { incoming: true, .. } => (b"INCOMING DRAFT", &self.body[..self.body_len]),
            Page::ReplaceShelf { .. } => (b"REPLACE DRAFT SHELF", &self.body[..self.body_len]),
            Page::CatalogPrompt { .. } | Page::CatalogWait => (b"BROWSE SHARED FILES", b"NAMES ONLY"),
            Page::Catalog | Page::CatalogOpen => (if self.page==Page::Catalog{b"FIND SHARED NOTES BACK"}else{b"FIND SHARED NOTES".as_slice()}, self.catalog.selected()
                .map_or(if !self.catalog_ready { b"LIST UNAVAILABLE" }
                    else if self.catalog.is_empty() { b"NO BROWSABLE FILES" }
                    else { b"NO MATCHING FILES" }, Name::as_bytes)),
            Page::CatalogOptions => (b"BROWSE OPTIONS", self.catalog.position()),
            Page::CatalogDetails => (b"ACTIVE BROWSE RULES", self.catalog.query_bytes()),
            Page::CatalogPrevious { target: false } => (b"PRIOR BROWSE RULES", self.catalog.previous_query()),
            Page::CatalogPrevious { target: true } => (b"BROWSE RESTORE TARGET", self.catalog.previous_target()
                .map_or(b"NO MATCHING FILES", Name::as_bytes)),
            Page::CatalogFind => (b"FILTER NOTE NAMES", self.catalog_query.as_ref()
                .map_or(b"", Query::bytes)),
            Page::Saved => (b"NOTE SAVED", &self.body[..self.body_len]),
            Page::InputLost => (b"NOTES PAUSED", b"DRAFT DISCARDED"),
            Page::Workbench { .. } => return self.bench.fields(),
        };
        let target: &[u8] = match self.page {
            Page::Body { .. } | Page::Saved | Page::Wait { .. } | Page::Confirm { revert: false, .. } =>
                &self.name[..self.name_len],
            Page::Confirm { revert: true, .. } => b"R RESTORE T TOOLS",
            Page::CopyName | Page::CopyWait => b"UP RETURNS TO DRAFT",
            Page::CopySaved | Page::VerifySaved { copy: true, .. } | Page::VerifyResult { copy: true } =>
                &self.copy[..self.copy_len],
            Page::VerifySaved { copy: false, .. } | Page::VerifyResult { copy: false } =>
                &self.name[..self.name_len],
            Page::Help(index) => HELP[index].2,
            Page::Recent | Page::RecentWait => b"D DEL V PIN I OPT",
            Page::PinInspect { catalog } => if self.pin_target(catalog).is_some_and(|name|
                self.recent.favorite_index(*name).is_some()) { b"PINNED IN FAVORITES" }
                else { b"NOT PINNED" },
            Page::Favorites | Page::FavoriteWait => b"D UNPIN I OPTIONS",
            Page::ClearRecents | Page::ClearFavorites => b"FILES ARE NOT DELETED",
            Page::Shelf | Page::ClearShelf | Page::ShelfReview { incoming: false, .. } => self.recent.shelf.as_ref()
                .map_or(b"SESSION ONLY".as_slice(), |draft| draft.source.as_bytes()),
            Page::ShelfReview { incoming: true, .. } | Page::ReplaceShelf { .. } =>
                &self.name[..self.name_len],
            Page::ListOptions { favorite: true } =>
                list_position(self.favorite_index, self.recent.favorites_len),
            Page::ListOptions { favorite: false } =>
                list_position(self.recent_index, self.recent.len),
            Page::ListRecovery { favorite, preview } => self.recent.recovery(favorite)
                .map_or(b"SESSION ONLY".as_slice(), |r| recovery_position(preview, r.len)),
            Page::Catalog if !self.catalog_ready || self.catalog.is_empty() => b"O OPEN BY NAME",
            Page::Catalog if self.catalog.selected().is_none() => b"C CLEAR  F FILTER",
            Page::Catalog => b"F FILTER I OPT V PIN",
            Page::CatalogOptions | Page::CatalogDetails => self.catalog.rules(),
            Page::CatalogPrevious { target: false } => self.catalog.previous_rules(),
            Page::CatalogPrevious { target: true } => self.catalog.previous_position(),
            Page::Name { new: false } if self.named_from_catalog => if self.status==b"ENTER SHORT DOWN LONG"{b"UP 256 TAB BROWSE"}else{b"TAB BACK TO BROWSE"},
            Page::CatalogFind => b"TAB KEEPS OLD FILTER",
            Page::FilesConfirm if matches!(self.status,b"FILE OVER 20 BYTES"|b"NOT PLAIN TEXT"|b"UNREADABLE OR NOT TEXT") => b"TAB THEN O READER",
            Page::FilesConfirm if self.status==b"ENTER SHORT DOWN LONG" => b"UP 256 TAB FILES",
            Page::FilesConfirm | Page::FilesWait => b"TAB BACK TO FILES",
            Page::CatalogPrompt { .. } => b"TAB BACK",
            Page::LongOpenConfirm | Page::LongOpenWait => b"40 BYTES LF TEXT",
            Page::LargeOpenConfirm | Page::LargeOpenWait => b"256 BYTES LF TEXT",
            Page::Name {..} if self.status==b"ENTER SHORT DOWN LONG" => b"UP 256 BYTE EDITOR",
            Page::LongFilesDone => b"NO STORAGE REQUEST",
            Page::Menu => menu_layout::RECENT_FAVORITES,
            _ => b"TAB CLOSES NOTES",
        };
        [heading, field, target, self.status]
    }

    fn show_saved_receipt(&mut self, copy: bool) {
        self.page = if copy { Page::CopySaved } else { Page::Saved };
        self.status = if copy { b"COPY SAVED V VERIFY" } else { b"SAVED V VERIFY" };
    }

    fn verify_saved_key(&mut self, key: u8, enter: bool) -> Option<Action> {
        match self.page {
            Page::Saved | Page::CopySaved if matches!(key, b'v' | b'V') => {
                let copy = self.page == Page::CopySaved;
                self.page = Page::VerifySaved { copy, waiting: false };
                self.status = b"ENTER READS TAB BACK";
            }
            Page::VerifySaved { copy, waiting: false } if key == b'\t' => self.show_saved_receipt(copy),
            Page::VerifySaved { copy, waiting: false } if enter => {
                let target = if copy { &self.copy[..self.copy_len] } else { &self.name[..self.name_len] };
                let Some(name) = Name::parse(target) else { return Some(Action::Paint) };
                self.page = Page::VerifySaved { copy, waiting: true };
                self.status = b"READING SAVED TEXT";
                return Some(Action::Submit(Command::Read(name)));
            }
            Page::VerifyResult { copy } if enter || key == b'\t' => self.show_saved_receipt(copy),
            Page::VerifySaved { .. } | Page::VerifyResult { .. } => {}
            _ => return None,
        }
        Some(Action::Paint)
    }

    fn clear_copy(&mut self) {
        self.copy.fill(0);
        self.copy_len = 0;
        self.copy_blocked = false;
    }

    fn forget(&mut self) {
        self.origin = None;
        self.resumed_shelf = false;
        self.named_from_catalog = false;
        self.bench = Workbench::empty();
        self.large = None;self.compatible_pending=None;self.large_query=None;
        self.long_from_files = false;
        self.clear_copy();
        self.name.fill(0);
        self.body.fill(0);
        self.name_len = 0;
        self.body_len = 0;
        self.original.fill(0);
        self.original_len = 0;
        self.blocked = false;
    }

    fn resume_list(&mut self) -> bool {
        let Some(origin) = self.origin else { return false; };
        // Clear all editor data but retain only the validated directory
        // snapshot and session name lists. No storage or broker action.
        self.forget();
        match origin {
            ListOrigin::Browse => {
                self.page = Page::Catalog;
                self.catalog_hint();
            }
            ListOrigin::Recent => {
                self.page = Page::Recent;
                // A successful read moved this name to the front of recents.
                self.recent_index = 0;
                self.status = RECENT_HINT;
            }
            ListOrigin::Favorites => {
                self.page = Page::Favorites;
                self.favorite_hint();
            }
        }
        true
    }

    // The candidate is validated once at entry and again at confirmation.
    // Neither a review nor a shelf mutation submits a storage command.
    fn shelf_candidate(&self, new: bool) -> Result<ShelvedDraft, &'static [u8]> {
        if self.blocked || self.body_len == 0 { return Err(b"CORRECT DRAFT FIRST"); }
        let source = Name::parse(&self.name[..self.name_len]).ok_or(b"CORRECT NAME FIRST".as_slice())?;
        Ok(ShelvedDraft { source, body: self.body, len: self.body_len, was_new: new })
    }

    fn finish_shelving(&mut self, draft: ShelvedDraft) -> Action {
        self.recent.shelf = Some(draft);
        if !self.resume_list() {
            *self = Self::with_recents(self.recent);
        }
        self.status = b"DRAFT SHELVED";
        Action::Paint
    }

    fn shelve(&mut self, previous: Entry) -> Action {
        let Entry::Body { new } = previous else {
            self.status = b"ENTER KEEPS EDITING";
            return Action::Paint;
        };
        match self.shelf_candidate(new) {
            Ok(draft) if self.recent.shelf.is_none() => self.finish_shelving(draft),
            Ok(_) => { self.status = b"SHELF USED I REVIEW"; Action::Paint }
            Err(status) => { self.status = status; Action::Paint }
        }
    }

    fn shelf_conflict_key(&mut self, new: bool, key: u8, enter: bool) -> Action {
        match self.page {
            Page::ShelfReview { incoming, .. } => {
                if key == b'\t' {
                    self.page = Page::Confirm { previous: Entry::Body { new }, revert: false };
                    self.status = b"SHELF USED I REVIEW";
                } else if matches!(key, 0x10 | 0x0e) {
                    self.page = Page::ShelfReview { new, incoming: !incoming };
                } else if key.eq_ignore_ascii_case(&b'r') && self.recent.shelf.is_some() {
                    self.page = Page::ReplaceShelf { new };
                    self.status = b"Y REPLACES TAB BACK";
                }
            }
            Page::ReplaceShelf { .. } => {
                if enter || key == b'\t' {
                    self.page = Page::ShelfReview { new, incoming: true };
                    self.status = b"UP DOWN R REPLACE";
                } else if key.eq_ignore_ascii_case(&b'y') && self.recent.shelf.is_some() {
                    match self.shelf_candidate(new) {
                        Ok(draft) => return self.finish_shelving(draft),
                        Err(status) => {
                            self.page = Page::Confirm { previous: Entry::Body { new }, revert: false };
                            self.status = status;
                        }
                    }
                }
            }
            _ => {}
        }
        Action::Paint
    }

    fn shelf_hint(&mut self) {
        self.status = if self.recent.shelf.is_some() { b"E EDIT C CLEAR TAB" }
            else { b"TAB BACK TO MENU" };
    }

    fn shelf_key(&mut self, key: u8) -> Action {
        if key == b'\t' {
            self.page = Page::Menu;
            self.status = MENU_HINT;
        } else if key.eq_ignore_ascii_case(&b'c') && self.recent.shelf.is_some() {
            self.page = Page::ClearShelf;
            self.status = b"Y CLEARS TAB CANCEL";
        } else if key.eq_ignore_ascii_case(&b'e') {
            if let Some(draft) = self.recent.shelf {
                self.forget();
                // The only resume path is a NEW note. An existing note's old
                // draft must never overwrite a newer saved version.
                self.body = draft.body;
                self.body_len = draft.len;
                if draft.was_new {
                    let bytes = draft.source.as_bytes();
                    self.name[..bytes.len()].copy_from_slice(bytes);
                    self.name_len = bytes.len();
                }
                self.resumed_shelf = true;
                self.page = Page::Name { new: true };
                self.status = if draft.was_new { b"ENTER CONTINUES" } else { b"USE NEW NOTE NAME" };
            }
        }
        Action::Paint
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

    fn recent_key(&mut self, key: u8, enter: bool) -> Action {
        match key {
            b'\t' => { self.page = Page::Menu; self.status = MENU_HINT; }
            0x10 => {
                self.recent_index = self.recent_index.saturating_sub(1);
                self.status = RECENT_HINT;
            }
            0x0e if self.recent.len > 0 => {
                self.recent_index = (self.recent_index + 1).min(self.recent.len - 1);
                self.status = RECENT_HINT;
            }
            b'i' | b'I' => {
                self.page = Page::ListOptions { favorite: false };
                self.status = RECENT_OPTIONS_HINT;
            }
            b'v' | b'V' if self.recent.at(self.recent_index).is_some() => {
                self.page = Page::PinInspect { catalog: false };
                self.status = b"P PIN U UNPIN G GO";
            }
            b'p' | b'P' => {
                if let Some(name) = self.recent.at(self.recent_index).copied() {
                    self.status = self.recent.pin(name);
                }
            }
            b'd' | b'D' if self.recent.len > 0 => {
                self.recent.forget(self.recent_index);
                self.recent_index = self.recent_index.min(self.recent.len.saturating_sub(1));
                self.status = b"REMOVED FROM HISTORY";
            }
            b'c' | b'C' if self.recent.len > 0 => {
                self.page = Page::ClearRecents;
                self.status = b"ENTER CANCELS";
            }
            _ if enter => {
                if let Some(name) = self.recent.at(self.recent_index).copied() {
                    self.forget();
                    self.name_len = name.as_bytes().len();
                    self.name[..self.name_len].copy_from_slice(name.as_bytes());
                    self.page = Page::RecentWait;
                    self.status = b"OPENING NOTE";
                    return Action::Submit(Command::Read(name));
                }
            }
            _ => {}
        }
        Action::Paint
    }

    fn pin_target(&self, catalog: bool) -> Option<&Name> {
        if catalog { self.catalog.selected() } else { self.recent.at(self.recent_index) }
    }

    fn pin_inspect_key(&mut self, catalog: bool, key: u8) -> Action {
        if key == b'\t' {
            if catalog {
                self.page = Page::Catalog;
                self.catalog_hint();
            } else {
                self.page = Page::Recent;
                self.status = RECENT_HINT;
            }
        } else if let Some(name) = self.pin_target(catalog).copied() {
            if key.eq_ignore_ascii_case(&b'p') {
                self.status = self.recent.pin(name);
            } else if key.eq_ignore_ascii_case(&b'u') {
                self.status = if self.recent.unpin_name(name) { b"FAVORITE REMOVED" }
                    else { b"NOT PINNED" };
            } else if key.eq_ignore_ascii_case(&b'g') {
                if let Some(slot) = self.recent.favorite_index(name) {
                    self.favorite_return = Some((catalog, name));
                    self.favorite_index = slot;
                    self.page = Page::Favorites;
                    self.favorite_hint();
                } else { self.status = b"PIN BEFORE GO"; }
            }
        }
        Action::Paint
    }

    fn favorite_hint(&mut self) {
        self.status = if self.favorite_return.is_some() {
            if self.recent.favorites_len == 0 { b"TAB BACK TO PIN" } else { b"ENTER OPEN TAB PIN" }
        } else if self.recent.favorites_len == 0 { b"TAB BACK TO MENU" }
            else { FAVORITES_HINT };
    }

    fn favorite_key(&mut self, key: u8, enter: bool) -> Action {
        match key {
            b'\t' => {
                if let Some((catalog, name)) = self.favorite_return.take() {
                    if catalog && self.catalog.selected() == Some(&name) {
                        self.page = Page::PinInspect { catalog: true };
                        self.status = b"P PIN U UNPIN G GO";
                    } else if !catalog {
                        // A successful note read may have reordered Recent.
                        // Restore the exact source name rather than its old slot.
                        self.page = Page::Recent;
                        if let Some(index) = self.recent.entries[..self.recent.len].iter()
                            .position(|entry| *entry == Some(name)) {
                            self.recent_index = index;
                            self.page = Page::PinInspect { catalog: false };
                            self.status = b"P PIN U UNPIN G GO";
                        } else {
                            self.recent_index = self.recent_index.min(self.recent.len.saturating_sub(1));
                            self.status = b"SOURCE NOT IN HISTORY";
                        }
                    } else {
                        self.page = Page::Catalog;
                        self.catalog_hint();
                    }
                } else { self.page = Page::Menu; self.status = MENU_HINT; }
            }
            0x10 => {
                self.favorite_index = self.favorite_index.saturating_sub(1);
                self.favorite_hint();
            }
            0x0e => {
                self.favorite_index = (self.favorite_index + 1)
                    .min(self.recent.favorites_len.saturating_sub(1));
                self.favorite_hint();
            }
            b'i' | b'I' => {
                self.page = Page::ListOptions { favorite: true };
                self.status = FAVORITE_OPTIONS_HINT;
            }
            b'd' | b'D' if self.recent.favorite(self.favorite_index).is_some() => {
                self.recent.unpin(self.favorite_index);
                self.favorite_index = self.favorite_index.min(self.recent.favorites_len.saturating_sub(1));
                self.status = b"FAVORITE REMOVED";
            }
            b'm' | b'M' if self.recent.favorite(self.favorite_index).is_some() => {
                self.recent.move_favorite_first(self.favorite_index);
                self.favorite_index = 0;
                self.status = b"MOVED TO FIRST";
            }
            _ if enter => {
                if let Some(name) = self.recent.favorite(self.favorite_index).copied() {
                    self.forget();
                    self.name_len = name.as_bytes().len();
                    self.name[..self.name_len].copy_from_slice(name.as_bytes());
                    self.page = Page::FavoriteWait;
                    self.status = b"OPENING NOTE";
                    return Action::Submit(Command::Read(name));
                }
            }
            _ => {}
        }
        Action::Paint
    }

    fn list_options_key(&mut self, favorite: bool, key: u8) -> Action {
        let hint = if favorite { FAVORITE_OPTIONS_HINT } else { RECENT_OPTIONS_HINT };
        if key == b'\t' {
            if favorite { self.page = Page::Favorites; self.favorite_hint(); }
            else {
                self.page = Page::Recent;
                self.status = if self.recent.len > 0 { RECENT_HINT } else { b"TAB RETURNS TO MENU" };
            }
            return Action::Paint;
        }
        if key.eq_ignore_ascii_case(&b'u') {
            let preview = self.recent.recovery(favorite).map_or(0, |r| r.index.min(r.len.saturating_sub(1)));
            self.page = Page::ListRecovery { favorite, preview };
            self.recovery_hint(favorite);
            return Action::Paint;
        }
        if favorite && key.eq_ignore_ascii_case(&b'c') {
            if self.recent.favorites_len > 0 {
                self.page = Page::ClearFavorites;
                self.status = b"ENTER TAB CANCEL";
            } else { self.status = b"NO PINS TO CLEAR"; }
            return Action::Paint;
        }
        if favorite && matches!(key, b'l' | b'L' | b'r' | b'R') {
            let later = key.eq_ignore_ascii_case(&b'r');
            if let Some(next) = self.recent.move_favorite_step(self.favorite_index, later) {
                self.favorite_index = next;
                self.status = if later { b"MOVED ONE LATER" } else { b"MOVED ONE EARLIER" };
            } else {
                self.status = if self.recent.favorites_len == 0 { b"NO FAVORITE NOTES" }
                    else if later { b"ALREADY LAST" } else { b"ALREADY FIRST" };
            }
            return Action::Paint;
        }
        let (index, len) = if favorite { (&mut self.favorite_index, self.recent.favorites_len) }
            else { (&mut self.recent_index, self.recent.len) };
        match key {
            b'h' | b'H' => *index = 0,
            b'e' | b'E' => *index = len.saturating_sub(1),
            0x10 => *index = (*index).saturating_sub(1),
            0x0e => *index = (*index + 1).min(len.saturating_sub(1)),
            _ => return Action::Paint,
        }
        self.status = hint;
        Action::Paint
    }

    fn recovery_hint(&mut self, favorite: bool) {
        self.status = if self.recent.recovery(favorite).is_some() { b"U RESTORE X FORGET TAB" }
            else { b"TAB BACK TO OPTIONS" };
    }

    fn list_recovery_key(&mut self, favorite: bool, preview: usize, key: u8) -> Action {
        match key {
            b'\t' => {
                self.page = Page::ListOptions { favorite };
                self.status = if favorite { FAVORITE_OPTIONS_HINT } else { RECENT_OPTIONS_HINT };
            }
            b'u' | b'U' => {
                if let Some(index) = self.recent.restore_list(favorite) {
                    if favorite { self.favorite_index = index; }
                    else { self.recent_index = index; }
                    self.page = Page::ListOptions { favorite };
                    self.status = if favorite { b"PINS RESTORED" } else { b"HISTORY RESTORED" };
                }
            }
            b'x' | b'X' if self.recent.recovery(favorite).is_some() => {
                self.recent.forget_recovery(favorite);
                self.status = b"RECOVERY FORGOTTEN";
            }
            key @ (0x10 | 0x0e | b'h' | b'H' | b'e' | b'E') => {
                if let Some(saved) = self.recent.recovery(favorite) {
                    let last = saved.len.saturating_sub(1);
                    let preview = match key {
                        0x10 => preview.saturating_sub(1),
                        0x0e => (preview + 1).min(last),
                        b'h' | b'H' => 0,
                        _ => last,
                    };
                    // Scanning the snapshot changes only the preview cursor,
                    // never the saved selection or active list.
                    self.page = Page::ListRecovery { favorite, preview };
                    self.recovery_hint(favorite);
                }
            }
            _ => {}
        }
        Action::Paint
    }

    fn catalog_hint(&mut self) {
        self.status = if !self.catalog_ready { b"R RETRY TAB BACK" }
            else if self.catalog.selected().is_some() { b"ENTER OPEN R REFRESH" }
            else if self.catalog.is_empty() { b"R REFRESH TAB BACK" }
            else { b"O OPEN BY NAME" };
    }

    fn catalog_key(&mut self, key: u8, enter: bool) -> Action {
        match self.page {
            Page::CatalogPrompt { .. } if enter => {
                self.page = Page::CatalogWait;
                self.status = b"LOADING SHARED FILES";
                return Action::ListShared;
            }
            Page::CatalogPrompt { refresh } if key == b'\t' => {
                if refresh { self.page = Page::Catalog; self.catalog_hint(); }
                else { self.page = Page::Menu; self.status = MENU_HINT; }
            }
            Page::CatalogFind if enter => {
                if let Some(query) = self.catalog_query.take() { self.catalog.apply(query); }
                self.page = Page::Catalog;
                self.catalog_hint();
            }
            Page::CatalogFind if key == b'\t' => {
                self.catalog_query = None;
                self.page = Page::Catalog;
                self.catalog_hint();
            }
            Page::CatalogFind => {
                if let Some(query) = &mut self.catalog_query {
                    self.status = query.edit(key).err().unwrap_or(b"ENTER APPLIES SEARCH");
                }
            }
            Page::CatalogDetails if key == b'\t' => {
                self.page = Page::CatalogOptions;
                self.status = b"S SORT M MATCH Q MORE";
            }
            Page::CatalogDetails if key.eq_ignore_ascii_case(&b'c') => {
                self.status = if self.catalog.reset_rules() { b"RESET P PREVIEW U" }
                    else { b"ALREADY DEFAULT" };
            }
            Page::CatalogDetails if key.eq_ignore_ascii_case(&b'p') => {
                if self.catalog_ready && self.catalog.prepare_previous() {
                    self.page = Page::CatalogPrevious { target: false };
                    self.status = b"D TARGET U X TAB";
                } else { self.status = b"NO PRIOR RULES"; }
            }
            Page::CatalogPrevious { .. } if key == b'\t' => {
                self.page = Page::CatalogDetails;
                self.status = b"C P U TAB";
            }
            Page::CatalogPrevious { target: false } if key.eq_ignore_ascii_case(&b'd') => {
                self.page = Page::CatalogPrevious { target: true };
                self.status = b"Q RULES U X TAB";
            }
            Page::CatalogPrevious { target: true } if key.eq_ignore_ascii_case(&b'q') => {
                self.page = Page::CatalogPrevious { target: false };
                self.status = b"D TARGET U X TAB";
            }
            Page::CatalogPrevious { .. } if key.eq_ignore_ascii_case(&b'u') => {
                self.page = Page::CatalogDetails;
                self.status = if self.catalog.restore_rules() { b"PRIOR RULES RESTORED" }
                    else { b"NO PRIOR RULES" };
            }
            Page::CatalogPrevious { .. } if key.eq_ignore_ascii_case(&b'x') => {
                self.catalog.forget_previous();
                self.page = Page::CatalogDetails;
                self.status = b"PRIOR RULES FORGOT";
            }
            Page::CatalogDetails if key.eq_ignore_ascii_case(&b'u') => {
                self.status = if self.catalog.restore_rules() { b"PRIOR RULES RESTORED" }
                    else { b"NO PRIOR RULES" };
            }
            Page::CatalogOptions if key.eq_ignore_ascii_case(&b'q') => {
                self.page = Page::CatalogDetails;
                self.status = b"C RESET P PREVIEW U";
            }
            Page::CatalogOptions if key == b'\t' => {
                self.page = Page::Catalog;
                self.catalog_hint();
            }
            Page::CatalogOptions if key.eq_ignore_ascii_case(&b's') => self.catalog.toggle_order(),
            Page::CatalogOptions if key.eq_ignore_ascii_case(&b'm') => self.catalog.toggle_match(),
            Page::CatalogOptions if key.eq_ignore_ascii_case(&b'h') => self.catalog.edge(false),
            Page::CatalogOptions if key.eq_ignore_ascii_case(&b'e') => self.catalog.edge(true),
            Page::Catalog if self.catalog_ready && self.catalog.selected().is_some()
                && key.eq_ignore_ascii_case(&b'v') => {
                self.page = Page::PinInspect { catalog: true };
                self.status = b"P PIN U UNPIN G GO";
            }
            Page::Catalog if self.catalog_ready && key.eq_ignore_ascii_case(&b'p') => {
                if let Some(name) = self.catalog.selected().copied() {
                    self.status = self.recent.pin(name);
                }
            }
            Page::Catalog if self.catalog_ready && key.eq_ignore_ascii_case(&b'i') => {
                self.page = Page::CatalogOptions;
                self.status = b"S SORT M MATCH Q MORE";
            }
            Page::Catalog if self.catalog_ready && key.eq_ignore_ascii_case(&b'h') => self.catalog.edge(false),
            Page::Catalog if self.catalog_ready && key.eq_ignore_ascii_case(&b'e') => self.catalog.edge(true),
            Page::Catalog if key == b'\t' => {
                self.page = Page::Menu;
                self.status = MENU_HINT;
            }
            Page::Catalog if key.eq_ignore_ascii_case(&b'r') => {
                self.page = Page::CatalogPrompt { refresh: true };
                self.status = b"ENTER TO REFRESH";
            }
            Page::Catalog if key.eq_ignore_ascii_case(&b'o') => {
                self.name.fill(0);
                self.name_len = 0;
                self.blocked = false;
                self.named_from_catalog = true;
                self.page = Page::Name { new: false };
                self.status = b"ENTER SHORT DOWN LONG";
            }
            Page::Catalog if self.catalog_ready && key.eq_ignore_ascii_case(&b'c') => {
                self.catalog.apply(Query::new());
                self.catalog_hint();
            }
            Page::Catalog if self.catalog_ready && !self.catalog.is_empty() && key.eq_ignore_ascii_case(&b'f') => {
                self.catalog_query = Some(self.catalog.query());
                self.page = Page::CatalogFind;
                self.status = b"ENTER APPLIES SEARCH";
            }
            Page::Catalog if self.catalog_ready && matches!(key, 0x10 | 0x0e) => {
                self.catalog.step(key == 0x0e);
                self.catalog_hint();
            }
            Page::Catalog if enter => {
                if let Some(name) = self.catalog.selected().copied() {
                    self.name_len = name.as_bytes().len();
                    self.name.fill(0);
                    self.name[..self.name_len].copy_from_slice(name.as_bytes());
                    self.page = Page::CatalogOpen;
                    self.status = b"OPENING SELECTED FILE";
                    return Action::Submit(Command::Read(name));
                }
            }
            _ => {}
        }
        Action::Paint
    }

    fn open_bench(&mut self, new: bool) -> Action {
        self.bench.start(&self.body[..self.body_len]);
        self.page = Page::Workbench { new };
        Action::Paint
    }

    /// Physical pointer candidates may navigate visible Notes menu
    /// controls only. They never simulate Enter, type into a draft, or
    /// dispatch a filesystem operation. An ordinary Terminal ignores them.
    pub fn menu_close_from_pointer(&mut self)->bool{
        // Only the main menu paints the explicit TAB close label. An
        // active name, draft or confirmation never uses this route.
        if self.page!=Page::Menu||self.blocked{return false;}
        self.key(b'\t')==Action::Close
    }

    fn return_long_editor(&mut self,key:u8)->Action{
        if self.long_from_files{
            // Only actual Tab can close the authenticated editing exchange.
            if key==b'\t'{self.forget();self.page=Page::Menu;self.status=MENU_HINT;Action::Close}
            else{self.large=None;self.compatible_pending=None;self.page=Page::LongFilesDone;
                self.status=b"TAB BACK TO FILES";Action::Paint}
        }else{
            if !self.resume_list(){*self=Self::with_recents(self.recent);}
            Action::Paint
        }
    }
    pub fn long_text_pointer(&mut self,cell:u8)->bool{
        let Some((row,column))=menu_layout::text_cell_coordinates(cell)else{return false;};
        match self.page{
            Page::LongActive|Page::LargeActive=>self.large.as_mut().is_some_and(|editor|editor.pointer_cell(row,column)),
            _=>false,
        }
    }

    pub fn menu_pointer(&mut self,key:u8)->bool{
        if self.blocked{return false;}
        if key==b'\t'{
            // The existing authenticated title lane covers columns 18..21.
            // In the longer editor its rightmost visible action is INFO or
            // ALL, not keyboard Tab. The editor independently validates
            // the current page and returns only a local Paint action.
            if matches!(self.page,Page::LongActive|Page::LargeActive){
                return self.large.as_mut().is_some_and(|editor|editor.pointer_cell(0,19));
            }
            // Only these titles actually paint BACK. Their Tab handlers
            // are local navigation, never the dirty-draft close path.
            if !matches!(self.page,Page::Help(_)|Page::Recent|Page::Favorites|Page::Shelf|Page::Catalog){return false;}
        }else if matches!(self.page,Page::Help(_)){
            // Only the displayed PREV/NEXT footer lanes navigate help.
            // No click can execute the teaching examples or enter a draft.
            let Some(direction)=menu_layout::help_direction(key)else{return false;};
            return self.key(direction)==Action::Paint;
        }else if self.page==Page::Catalog{
            // Existing row-two candidates identify the first and second
            // visible label lanes; never pass a pointer through as a key.
            if !self.catalog_ready||self.catalog.is_empty(){return false;}
            let action=match (self.catalog.selected().is_some(),key){
                (true,b'r')|(false,b'p')=>b'f',
                (false,b'r')=>b'c',
                _=>return false,
            };
            return self.key(action)==Action::Paint;
        }else if self.page!=Page::Menu||!menu_layout::allowed(key)||
            (menu_layout::requires_entry_hint(key)&&self.status!=MENU_HINT){return false;}
        self.key(key)==Action::Paint
    }

    pub fn key(&mut self, key: u8) -> Action {
        if key == 0 {
            // A dropped stream cannot append to or save a previous draft.
            self.forget();
            self.favorite_return = None;
            self.page = Page::InputLost;
            self.status = b"ENTER TO RESTART";
            return Action::Paint;
        }
        let enter = matches!(key, b'\n' | b'\r');
        if matches!(self.page,Page::LongActive|Page::LargeActive){
            use long_document::editor::Action as LongAction;
            let action=self.large.as_mut().expect("document editor invariant").key(key);
            return match action{
                LongAction::Paint=>Action::Paint,
                LongAction::Request(request) if self.page==Page::LongActive=>{
                    let Some(legacy)=request.legacy()else{return Action::Paint;};
                    self.compatible_pending=Some(request);Action::LongSubmit(legacy)
                },
                LongAction::Request(request)=>Action::LargeSubmit(request),
                LongAction::Return=>self.return_long_editor(key),
            };
        }
        if self.page==Page::LongFilesDone{
            if key==b'\t'{self.forget();self.page=Page::Menu;self.status=MENU_HINT;return Action::Close;}
            return Action::Paint;
        }
        if self.page==Page::LargeOpenConfirm{
            if key==b'\t'{
                self.page=if self.long_from_files{self.long_from_files=false;Page::FilesConfirm}
                    else{Page::Name{new:false}};
                self.status=b"ENTER SHORT DOWN LONG";
            }else if enter{
                if let Some(query)=Name::parse(&self.name[..self.name_len]).and_then(|n|long_document::fragmented_read::Query::new(n,1)){
                    self.large_query=Some(query);self.page=Page::LargeOpenWait;self.status=b"READING 256 BYTE NOTE";
                    return Action::LargeSubmit(LargeRequest::Read(query));
                }
            }
            return Action::Paint;
        }
        if self.page==Page::LargeOpenWait{return Action::Paint;}
        if self.page==Page::LongOpenConfirm{
            if key==b'\t'{
                self.page=if self.long_from_files{self.long_from_files=false;Page::FilesConfirm}
                    else{Page::Name{new:false}};
                self.status=b"ENTER SHORT DOWN LONG";
            }else if enter{
                if let Some(name)=Name::parse(&self.name[..self.name_len]){
                    self.page=Page::LongOpenWait;self.status=b"READING LONG NOTE";
                    return Action::LongSubmit(long_document::Request::Read(name));
                }
            }
            return Action::Paint;
        }
        if self.page==Page::LongOpenWait{return Action::Paint;}
        if let Some(action) = self.verify_saved_key(key, enter) { return action; }
        if self.page == Page::FilesConfirm {
            if key == b'\t' { self.forget(); return Action::Close; }
            if key==0x10{
                self.long_from_files=true;self.page=Page::LargeOpenConfirm;
                self.status=b"ENTER READS TAB BACK";return Action::Paint;
            }
            if key==0x0e{
                self.long_from_files=true;self.page=Page::LongOpenConfirm;
                self.status=b"ENTER READS TAB BACK";return Action::Paint;
            }
            if enter {
                if let Some(name) = Name::parse(&self.name[..self.name_len]) {
                    self.page = Page::FilesWait;
                    self.status = b"OPENING NOTE";
                    return Action::Submit(Command::Read(name));
                }
            }
            return Action::Paint;
        }
        if self.page == Page::FilesWait { return Action::Paint; }
        if let Page::Workbench { new } = self.page {
            match self.bench.key(key) {
                BenchResult::Paint => return Action::Paint,
                BenchResult::Use => {
                    let edited = self.bench.text();
                    self.body.fill(0);
                    self.body[..edited.len()].copy_from_slice(edited);
                    self.body_len = edited.len();
                    self.status = b"DRAFT UPDATED";
                }
                BenchResult::Cancel => self.status = b"TOOLS CANCELED",
            }
            self.bench = Workbench::empty();
            self.page = Page::Body { new };
            return Action::Paint;
        }
        match self.page {
            Page::CatalogPrompt { .. } | Page::CatalogWait | Page::Catalog | Page::CatalogFind |
                Page::CatalogOptions | Page::CatalogDetails | Page::CatalogPrevious { .. } | Page::CatalogOpen => return self.catalog_key(key, enter),
            Page::PinInspect { catalog } => return self.pin_inspect_key(catalog, key),
            Page::Recent => return self.recent_key(key, enter),
            Page::RecentWait | Page::FavoriteWait => return Action::Paint,
            Page::Favorites => return self.favorite_key(key, enter),
            Page::Shelf => return self.shelf_key(key),
            Page::ShelfReview { new, .. } | Page::ReplaceShelf { new } =>
                return self.shelf_conflict_key(new, key, enter),
            Page::ClearShelf => {
                if matches!(key, b'y' | b'Y') {
                    self.recent.shelf = None;
                    self.page = Page::Shelf;
                    self.status = b"SHELF CLEARED";
                } else if enter || key == b'\t' {
                    self.page = Page::Shelf;
                    self.status = b"CLEAR CANCELED";
                }
                return Action::Paint;
            }
            Page::ListOptions { favorite } => return self.list_options_key(favorite, key),
            Page::ListRecovery { favorite, preview } => return self.list_recovery_key(favorite, preview, key),
            Page::ClearFavorites => {
                if matches!(key, b'y' | b'Y') {
                    self.recent.clear_favorites(self.favorite_index);
                    self.favorite_index = 0;
                    self.page = Page::ListOptions { favorite: true };
                    self.status = b"ALL PINS CLEARED";
                } else if enter || key == b'\t' {
                    self.page = Page::ListOptions { favorite: true };
                    self.status = b"CLEAR CANCELED";
                }
                return Action::Paint;
            }
            Page::ClearRecents => {
                if matches!(key, b'y' | b'Y') {
                    self.recent.clear_history(self.recent_index);
                    self.recent_index = 0;
                    self.status = b"HISTORY CLEARED";
                    self.page = Page::Recent;
                } else if enter || key == b'\t' {
                    self.page = Page::Recent;
                    self.status = RECENT_HINT;
                }
                return Action::Paint;
            }
            _ => {}
        }
        if self.page == Page::CopyName {
            return self.copy_key(key, enter);
        }
        if self.page == Page::CopyWait {
            return Action::Paint;
        }
        if let Page::Help(index) = self.page {
            if enter || key == b'\t' || matches!(key, b'h' | b'H') {
                self.page = Page::Menu;
                self.status = MENU_HINT;
            } else if key == 0x10 {
                self.page = Page::Help(index.saturating_sub(1));
            } else if key == 0x0e {
                self.page = Page::Help((index + 1).min(HELP.len() - 1));
            } else if let Some(target) = key.checked_sub(b'1').map(usize::from).filter(|&i| i < HELP.len()) {
                // Digits are strictly local topic selection, not file names,
                // editor actions, desktop shortcuts, or storage requests.
                self.page = Page::Help(target);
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
            } else if revert && matches!(key, b't' | b'T') && !self.blocked {
                return self.open_bench(false);
            } else if !revert && matches!(key, b'i' | b'I') && self.recent.shelf.is_some() {
                if let Entry::Body { new } = previous {
                    if self.shelf_candidate(new).is_ok() {
                        self.page = Page::ShelfReview { new, incoming: false };
                        self.status = b"UP DOWN R REPLACE";
                    }
                }
            } else if !revert && matches!(key, b's' | b'S') {
                return self.shelve(previous);
            } else if !revert && matches!(key, b'd' | b'D') {
                // Discard is local; the input broker only permits Tab to
                // close the Terminal editor transaction.
                if !self.resume_list() {
                    *self = Self::with_recents(self.recent);
                }
                self.status = b"DRAFT DISCARDED";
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
                Page::Name { new: false } if self.named_from_catalog => {
                    self.name.fill(0);
                    self.name_len = 0;
                    self.blocked = false;
                    self.named_from_catalog = false;
                    self.page = Page::Catalog;
                    self.catalog_hint();
                    Action::Paint
                }
                Page::Body { new } if self.dirty(new) =>
                    self.confirm(Entry::Body { new }, false),
                Page::Name { new: true } if self.dirty(true) =>
                    self.confirm(Entry::Name { new: true }, false),
                Page::Body { new: false } | Page::Saved if self.origin.is_some() => {
                    self.resume_list();
                    Action::Paint
                }
                Page::Wait { .. } => Action::Paint,
                _ => { self.forget(); Action::Close }
            };
        }
        if key == 0x0e {
            if let Page::Body { new } = self.page {
                if !new && self.dirty(false) {
                    return self.confirm(Entry::Body { new: false }, true);
                }
                if !self.blocked {
                    return self.open_bench(new);
                }
            }
        }
        if self.blocked {
            if matches!(key, 8 | 127) {
                self.blocked = false;
                self.status = b"INPUT CORRECTED";
            }
            return Action::Paint;
        }
        match self.page {
            Page::Menu if matches!(key, b'b' | b'B') => {
                self.forget();
                self.catalog = Catalog::new();
                self.catalog_ready = false;
                self.page = Page::CatalogPrompt { refresh: false };
                self.status = b"ENTER TO LIST FILES";
            }
            Page::Menu if matches!(key, b's' | b'S') => {
                self.page = Page::Shelf;
                self.shelf_hint();
            }
            Page::Menu if matches!(key, b'p' | b'P') => {
                self.page = Page::Favorites;
                self.favorite_index = 0;
                self.favorite_hint();
            }
            Page::Menu if matches!(key, b'r' | b'R') => {
                self.page = Page::Recent;
                self.recent_index = 0;
                self.status = if self.recent.len > 0 { RECENT_HINT } else { b"TAB RETURNS TO MENU" };
            }
            Page::Menu if matches!(key, b'h' | b'H') => {
                self.page = Page::Help(0);
                self.status = menu_layout::HELP_HINT;
            }
            Page::Menu if matches!(key, b'n' | b'N' | b'o' | b'O') => {
                self.forget();
                self.page = Page::Name { new: matches!(key, b'n' | b'N') };
                self.status = b"ENTER SHORT DOWN LONG";
            }
            Page::Name { new } if key==0x10=>{
                if let Some(name)=Name::parse(&self.name[..self.name_len]){
                    if new{
                        if let Some(editor)=LargeEditor::open_large(name,true,b""){
                            self.large=Some(editor);self.page=Page::LargeActive;
                        }
                    }else{self.page=Page::LargeOpenConfirm;self.status=b"ENTER READS TAB BACK";}
                }else{self.status=b"ENTER A VALID NAME";}
            }
            Page::Name { new } if key==0x0e=>{
                if let Some(name)=Name::parse(&self.name[..self.name_len]){
                    if new{
                        if let Some(editor)=LargeEditor::open_compatible(name,true,b""){
                            self.large=Some(editor);self.page=Page::LongActive;
                        }
                    }else{
                        self.page=Page::LongOpenConfirm;self.status=b"ENTER READS TAB BACK";
                    }
                }else{self.status=b"ENTER A VALID NAME";}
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
                    Ok(()) => self.status = b"ENTER SHORT DOWN LONG",
                    Err(status) => { self.blocked = true; self.status = status; }
                }
            }
            Page::Body { new: true } if key == 0x10 => {
                self.page = Page::Name { new: true };
                self.status = b"ENTER SHORT DOWN LONG";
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
            Page::Saved | Page::CopySaved | Page::InputLost if enter => *self = Self::with_recents(self.recent),
            _ => {}
        }
        Action::Paint
    }

    fn opened(&mut self, reply: &[u8]) -> bool {
        let Some(data) = reply.strip_prefix(b"D")
            .filter(|data| data.len() <= MAX_DATA && data.iter().all(|b| (32..=126).contains(b)))
            else { return false };
        self.body.fill(0);
        self.body[..data.len()].copy_from_slice(data);
        self.body_len = data.len();
        self.original = self.body;
        self.original_len = self.body_len;
        self.origin = match self.page {
            Page::CatalogOpen => Some(ListOrigin::Browse),
            Page::Wait { opening: true, .. } if self.named_from_catalog => Some(ListOrigin::Browse),
            Page::RecentWait => Some(ListOrigin::Recent),
            Page::FavoriteWait => Some(ListOrigin::Favorites),
            _ => None,
        };
        self.named_from_catalog = false;
        self.page = Page::Body { new: false };
        self.status = if self.origin.is_some() { b"ENTER SAVE TAB LIST" } else { EDIT_HINT };
        self.remember_current();
        true
    }

    fn remember_current(&mut self) {
        if let Some(name) = Name::parse(&self.name[..self.name_len]) {
            self.recent.remember(name);
        }
    }

    /// Only the broker can classify content after a successful authorized
    /// read. All other malformed/denied/unavailable responses retain the
    /// original generic failure and never populate the editor.
    fn read_failure(reply:&[u8],fallback:&'static [u8])->&'static [u8]{
        match reply { b"XL"=>b"FILE OVER 20 BYTES", b"XB"=>b"NOT PLAIN TEXT", _=>fallback }
    }

    /// D2/S2 is consumed only by the longer-document page that explicitly
    /// submitted it. Legacy reply handling and short drafts remain separate.
    pub fn reply_large(&mut self,reply:LargeReply){
        if self.page==Page::LargeActive{
            if let Some(saved)=self.large.as_mut().expect("large editor invariant").reply(&reply){
                self.recent.remember(saved);
            }
            return;
        }
        if self.page!=Page::LargeOpenWait{return;}
        use long_document::snapshot::Snapshot;
        let Some(expected)=self.large_query.take()else{return;};
        let result=match reply{LargeReply::Read(query,snapshot) if query==expected=>snapshot,_=>Snapshot::Unavailable};
        let editor=match result{
            Snapshot::Text(body)=>LargeEditor::open_large(expected.name(),false,body.as_bytes()),
            Snapshot::Empty=>LargeEditor::open_large(expected.name(),false,b""),_=>None,
        };
        if let Some(editor)=editor{
            self.large=Some(editor);
            self.origin=if self.named_from_catalog{Some(ListOrigin::Browse)}else{None};
            self.named_from_catalog=false;self.page=Page::LargeActive;self.remember_current();
        }else{
            self.page=Page::LargeOpenConfirm;self.status=match result{
                Snapshot::TooLong=>b"FILE OVER 256 BYTES",
                Snapshot::Unsupported=>b"NOT SUPPORTED TEXT",_=>b"CANNOT READ LONG NOTE",
            };
        }
    }
    pub fn reply_long(&mut self,reply:&[u8]){
        if self.page==Page::LongActive{
            let Some(request)=self.compatible_pending.take()else{return;};
            if let Some(saved)=self.large.as_mut().expect("document editor invariant").reply(&request.legacy_reply(reply)){
                self.recent.remember(saved);
            }
            return;
        }
        if self.page!=Page::LongOpenWait{return;}
        use long_document::ReadReply;
        let result=ReadReply::decode(reply);
        let name=Name::parse(&self.name[..self.name_len]);
        let editor=match (name,result){
            (Some(name),Some(ReadReply::Text(body)))=>LargeEditor::open_compatible(name,false,body.as_bytes()),
            (Some(name),Some(ReadReply::Empty))=>LargeEditor::open_compatible(name,false,b""),
            _=>None,
        };
        if let Some(editor)=editor{
            self.large=Some(editor);
            self.origin=if self.named_from_catalog{Some(ListOrigin::Browse)}else{None};
            self.named_from_catalog=false;self.page=Page::LongActive;self.remember_current();
        }else{
            self.page=Page::LongOpenConfirm;
            self.status=match result{
                Some(ReadReply::TooLong)=>b"FILE OVER 40 BYTES",
                Some(ReadReply::Unsupported)=>b"NOT SUPPORTED TEXT",
                _=>b"CANNOT READ LONG NOTE",
            };
        }
    }

    /// Called only on a validated reply from PID1. Never retries an operation.
    pub fn reply(&mut self, reply: &[u8]) {
        if let Page::VerifySaved { copy, waiting: true } = self.page {
            self.page = Page::VerifyResult { copy };
            self.status = match reply.strip_prefix(b"D") {
                Some(data) if data == &self.body[..self.body_len] => b"EXACT TEXT MATCH",
                Some(_) => b"SAVED TEXT DIFFERS",
                None => Self::read_failure(reply,b"CANNOT READ SAVED TEXT"),
            };
            return;
        }
        if self.page == Page::FilesWait {
            if !self.opened(reply) {
                self.page = Page::FilesConfirm;
                self.status = Self::read_failure(reply,b"UNREADABLE OR NOT TEXT");
            }
            return;
        }
        if self.page == Page::CatalogWait {
            self.catalog_ready = self.catalog.refresh(reply);
            self.page = Page::Catalog;
            self.catalog_hint();
            return;
        }
        if self.page == Page::CatalogOpen {
            if !self.opened(reply) {
                self.page = Page::Catalog;
                self.status = Self::read_failure(reply,b"CANNOT OPEN R REFRESH");
            }
            return;
        }
        if self.page == Page::FavoriteWait {
            if !self.opened(reply) {
                self.page = Page::Favorites;
                self.status = Self::read_failure(reply,b"COULD NOT OPEN NOTE");
            }
            return;
        }
        if self.page == Page::RecentWait {
            if !self.opened(reply) {
                self.page = Page::Recent;
                self.status = Self::read_failure(reply,b"COULD NOT OPEN NOTE");
            }
            return;
        }
        if self.page == Page::CopyWait {
            if reply == b"O" {
                self.show_saved_receipt(true);
                if let Some(name) = Name::parse(&self.copy[..self.copy_len]) {
                    self.recent.remember(name);
                }
            } else {
                self.page = Page::CopyName;
                self.status = b"COPY NOT SAVED";
            }
            return;
        }
        let Page::Wait { new, opening } = self.page else { return };
        if opening {
            if !self.opened(reply) {
                self.page = Page::Name { new: false };
                self.status = Self::read_failure(reply,b"COULD NOT OPEN NOTE");
            }
        } else if reply == b"O" {
            // Consume the snapshot only after an explicit successful new
            // note create. Failed saves and cancellations retain it.
            if new && self.resumed_shelf {
                self.recent.shelf = None;
                self.resumed_shelf = false;
            }
            self.show_saved_receipt(false);
            self.remember_current();
        } else {
            self.page = Page::Body { new };
            self.status = b"NOT SAVED DRAFT KEPT";
        }
    }
}
