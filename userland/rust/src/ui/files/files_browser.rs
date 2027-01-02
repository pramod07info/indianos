//! Read-only exploration of an existing bounded /shared directory snapshot.
//! This module cannot open files, change permissions, or initiate disk I/O.
use crate::terminal_fs::{Name, MAX_NAME};
#[path = "files_reader.rs"]
pub mod reader;

pub use crate::terminal_fs::shared_listing::{Entry, Error as ListingError, BYTE_LIMIT as LISTING_CAPACITY};
use crate::terminal_fs::shared_listing::{self, ROW_LIMIT as CAPACITY};

const PAGE_SIZE: usize = 3;

fn filter_byte(key:u8)->bool{
    key.is_ascii_alphanumeric()||matches!(key,b'.'|b'-'|b'_')
}

#[derive(Clone,Copy)]
pub struct FilterDraft{
    before:([u8;MAX_NAME],usize,Option<Entry>),
    rejected:bool,
}
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum FilterEdit{Continue,Accepted,Canceled}
impl FilterDraft{
    pub fn begin(browser:&Browser)->Self{Self{before:browser.snapshot(),rejected:false}}
    pub fn rejected(self)->bool{self.rejected}
    pub fn edit(&mut self,browser:&mut Browser,key:u8)->FilterEdit{
        match key{
            0x10=>{browser.restore(self.before);FilterEdit::Canceled},
            0x0e=>{browser.filter_key(0);self.rejected=false;FilterEdit::Continue},
            b'\t'|b'\n' if !self.rejected=>FilterEdit::Accepted,
            8|127 if self.rejected=>{self.rejected=false;FilterEdit::Continue},
            _=>{
                if !self.rejected{
                    if filter_byte(key)&&browser.query().len()==MAX_NAME{self.rejected=true;}
                    else{browser.filter_key(key);}
                }
                FilterEdit::Continue
            }
        }
    }
}
pub const SHORTLIST_LIMIT: usize = 3;
pub const VIEW_SLOTS: usize = 2;
pub const VIEW_LABEL_LIMIT: usize = 12;
pub const NO_CHANGE_SELECTION: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order { Source, NamesAscending, NamesDescending, DirectoriesFirst, ExtensionAscending, NaturalAscending, NaturalDescending, FoldedAscending, FoldedDescending }

pub fn natural_name_cmp(a:&[u8],b:&[u8])->core::cmp::Ordering{
    use core::cmp::Ordering;
    let (mut left,mut right)=(a,b);
    while !left.is_empty()&&!right.is_empty(){
        if left[0].is_ascii_digit()&&right[0].is_ascii_digit(){
            let n=left.iter().take_while(|v|v.is_ascii_digit()).count();
            let m=right.iter().take_while(|v|v.is_ascii_digit()).count();
            let x=&left[..n];let y=&right[..m];
            let x=&x[x.iter().position(|&v|v!=b'0').unwrap_or(n)..];
            let y=&y[y.iter().position(|&v|v!=b'0').unwrap_or(m)..];
            let order=x.len().cmp(&y.len()).then(x.cmp(y));
            if order!=Ordering::Equal{return order;}
            left=&left[n..];right=&right[m..];
        }else{
            let order=left[0].cmp(&right[0]);if order!=Ordering::Equal{return order;}
            left=&left[1..];right=&right[1..];
        }
    }
    // Equal numeric runs defer to the rest of the filename. Exact raw
    // name order breaks ties (e.g. report02/report2), avoiding unstable rank.
    left.len().cmp(&right.len()).then(a.cmp(b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope { All, Files, Folders }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match { Contains, Prefix, Suffix, Exact }

/// One direct view choice, never file data or an open/write operation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ViewChoice { Order(Order), Scope(Scope), Matching(Match), ClearQuery, ClearFilters }


/// Which active view criteria exclude a present entry. All three are
/// evaluated independently so a minimal reveal need not discard matching rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewBlocks { pub scope: bool, pub extension: bool, pub query: bool }
impl ViewBlocks {
    pub fn any(self) -> bool { self.scope || self.extension || self.query }
}

/// A session filter holds the selected extension bytes, not the file entry.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ExtensionFilter { bytes: [u8; MAX_NAME], len: usize }

impl ExtensionFilter {
    fn from_slice(ext: &[u8]) -> Self {
        let mut bytes = [0; MAX_NAME];
        bytes[..ext.len()].copy_from_slice(ext);
        Self { bytes, len: ext.len() }
    }

    fn as_bytes(&self) -> &[u8] { &self.bytes[..self.len] }
}

/// A preset remembers criteria and at most one selection, never file data.
#[derive(Clone, Copy)]
pub struct SavedView {
    pub order: Order,
    pub scope: Scope,
    pub matching: Match,
    extension: Option<ExtensionFilter>,
    query: [u8; MAX_NAME],
    query_len: usize,
    selected: Option<Entry>,
}

impl SavedView {
    pub fn query(&self) -> &[u8] { &self.query[..self.query_len] }
    pub fn extension_filter(&self) -> Option<&[u8]> { self.extension.as_ref().map(ExtensionFilter::as_bytes) }
}

#[derive(Clone, Copy)]
pub struct ViewLabel { bytes: [u8; VIEW_LABEL_LIMIT], len: usize }
impl ViewLabel {
    pub const fn empty() -> Self { Self { bytes: [0; VIEW_LABEL_LIMIT], len: 0 } }
    pub fn bytes(&self) -> &[u8] { &self.bytes[..self.len] }

    pub fn edit(&mut self, key: u8) {
        if matches!(key, 8 | 127) { self.len = self.len.saturating_sub(1); }
        else if self.len < VIEW_LABEL_LIMIT
            && (key.is_ascii_alphanumeric() || matches!(key, b' ' | b'-' | b'_')) {
            self.bytes[self.len] = key;
            self.len += 1;
        }
    }

    fn trimmed(mut self) -> Self {
        let start = self.bytes().iter().position(|b| *b != b' ').unwrap_or(self.len);
        let end = self.bytes().iter().rposition(|b| *b != b' ').map_or(start, |i| i + 1);
        self.bytes.copy_within(start..end, 0);
        self.len = end - start;
        self
    }
}

/// Exact bounded proposal to append every currently visible unsaved entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortlistPlan {
    pub additions: [Option<Entry>; SHORTLIST_LIMIT],
    pub missing: usize,
    pub free: usize,
    before: [Option<Entry>; SHORTLIST_LIMIT],
}
impl ShortlistPlan {
    pub fn applicable(self) -> bool { self.missing != 0 && self.missing <= self.free }
}

/// A held exact priority proposal. Position changes never alter the live listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortlistOrderPlan {
    before: [Option<Entry>;SHORTLIST_LIMIT],
    from: u8,
    to: u8,
}
impl ShortlistOrderPlan {
    pub fn positions(self)->(usize,usize){(self.from as usize,self.to as usize)}
    pub fn count(self)->usize{self.before.iter().flatten().count()}
    pub fn with_destination(mut self,destination:usize)->Self{
        if destination<self.count(){self.to=destination as u8;}
        self
    }
    pub fn step(self,forward:bool)->Self{
        let count=self.count();
        if count==0{return self;}
        self.with_destination((self.to as usize+if forward{1}else{count-1})%count)
    }
    pub fn proposed(self)->[Option<Entry>;SHORTLIST_LIMIT]{
        let mut result=self.before;
        let (from,to)=self.positions();
        if from<to{result[from..=to].rotate_left(1);}
        else if to<from{result[to..=from].rotate_right(1);}
        result
    }
    pub fn applicable(self)->bool{self.from!=self.to}
}

#[derive(Clone)]
pub struct Browser {
    entries: [Option<Entry>; CAPACITY],
    order: Order,
    query: [u8; MAX_NAME],
    query_len: usize,
    selected: Option<Entry>,
    scope: Scope,
    matching: Match,
    extension: Option<ExtensionFilter>,
    mark: Option<Entry>,
    shortlist: [Option<Entry>; SHORTLIST_LIMIT],
    shortlist_cursor: usize,
    removed_shortlist: Option<(usize, Entry)>,
    priority_undo: Option<u8>,
    shortlist_snapshot_undo: Option<([Option<Entry>; SHORTLIST_LIMIT], usize)>,
    views: [Option<SavedView>; VIEW_SLOTS],
    view_cursor: usize,
    view_labels: [ViewLabel; VIEW_SLOTS],
    previous_listing: Option<SavedView>,
    previous_preset: Option<(usize, Option<SavedView>, ViewLabel)>,
    view_swap_undo: Option<u8>,
    jump_input: [u8; 2],
    jump_len: usize,
    jump_rejected: bool,
    listing_baseline: Option<[Option<Entry>; CAPACITY]>,
}

impl Browser {
    pub const fn new() -> Self {
        Self {
            entries: [None; CAPACITY], order: Order::Source,
            query: [0; MAX_NAME], query_len: 0, selected: None,
            scope: Scope::All, matching: Match::Contains, extension: None, mark: None,
            shortlist: [None; SHORTLIST_LIMIT], shortlist_cursor: 0, removed_shortlist: None, priority_undo: None, shortlist_snapshot_undo: None,
            views: [None; VIEW_SLOTS], view_cursor: 0, view_labels: [ViewLabel::empty(); VIEW_SLOTS],
            previous_listing: None, previous_preset: None, view_swap_undo: None,
            jump_input: [0; 2], jump_len: 0, jump_rejected:false, listing_baseline: None,
        }
    }

    /// Replace the view only after checking a complete canonical listing.
    pub fn refresh(&mut self, listing: &[u8]) -> Result<(), ListingError> {
        self.entries = shared_listing::parse(listing)?;
        self.reconcile_shortlist();
        self.reconcile_views();
        self.revalidate_selection();
        Ok(())
    }

    pub fn query(&self) -> &[u8] { &self.query[..self.query_len] }
    pub fn extension_filter(&self) -> Option<&[u8]> { self.extension.as_ref().map(ExtensionFilter::as_bytes) }
    pub fn selected(&self) -> Option<Entry> { self.selected }
    pub fn order(&self) -> Order { self.order }

    pub fn scope(&self) -> Scope { self.scope }
    pub fn matching(&self) -> Match { self.matching }
    pub fn set_scope(&mut self, scope: Scope) {
        self.scope = scope;
        self.revalidate_selection();
    }
    pub fn cycle_matching(&mut self) {
        self.matching = match self.matching {
            Match::Contains => Match::Prefix,
            Match::Prefix => Match::Suffix,
            Match::Suffix => Match::Exact,
            Match::Exact => Match::Contains,
        };
        self.revalidate_selection();
    }
    pub fn reset_filter(&mut self) {
        self.scope = Scope::All;
        self.matching = Match::Contains;
        self.extension = None;
        self.filter_key(0);
    }
    pub fn remember(&mut self) -> bool {
        if self.selected.is_none() { return false; }
        self.mark = self.selected;
        true
    }
    pub fn clear_mark(&mut self) -> bool { self.mark.take().is_some() }
    pub fn jump_mark(&mut self) -> &'static [u8] {
        let Some(mark) = self.mark else { return b"NO BOOKMARK"; };
        if !self.entries.contains(&Some(mark)) {
            return b"BOOKMARK NOT PRESENT";
        }
        if !self.entry_visible(mark) {
            return b"BOOKMARK FILTERED";
        }
        self.selected = Some(mark);
        b"BOOKMARK SELECTED"
    }
    pub fn marked(&self) -> Option<Entry> { self.mark }
    pub fn mark_present(&self) -> bool {
        self.mark.is_some_and(|entry| self.entries.contains(&Some(entry)))
    }
    pub fn mark_visible(&self) -> bool {
        self.mark.is_some_and(|entry| self.entry_visible(entry))
    }
    /// Explicit reveal is distinct from J, which never changes filters.
    pub fn reveal_mark(&mut self) -> Result<bool, &'static [u8]> {
        let Some(entry)=self.mark else { return Err(b"NO BOOKMARK"); };
        if !self.mark_present() { return Err(b"BOOKMARK NOT PRESENT"); }
        Ok(self.reveal_entry(entry))
    }
    fn reveal_entry(&mut self, entry: Entry) -> bool {
        let hidden=!self.entry_visible(entry);
        if hidden {
            self.previous_listing=Some(self.current_view());
            self.reset_filter();
        }
        self.selected=Some(entry);
        hidden
    }
    /// Read-only diagnosis uses precisely the same predicates as listing rank.
    pub fn entry_blocks(&self, entry: Entry) -> Option<ViewBlocks> {
        self.entries.contains(&Some(entry))
            .then(|| view_blocks(&self.current_view(), &entry, true))
    }
    // Membership is not order-dependent; keep exact entry identity and use
    // the same filter predicates, without sorting the entire listing.
    fn entry_visible(&self,entry:Entry)->bool{
        self.entry_blocks(entry).is_some_and(|blocks|!blocks.any())
    }
    pub fn focused_shortlist_entry(&self) -> Option<Entry> {
        self.shortlist[self.shortlist_cursor]
    }
    /// Explicitly clear only blocking criteria; retain other filters and sort.
    /// The prior-view recovery point is replaced only on a real filter change.
    pub fn reveal_minimal(&mut self, entry: Entry) -> Result<bool, &'static [u8]> {
        let Some(blocks) = self.entry_blocks(entry) else { return Err(b"ITEM NOT PRESENT"); };
        if blocks.any() {
            self.previous_listing = Some(self.current_view());
            if blocks.scope { self.scope = Scope::All; }
            if blocks.extension { self.extension = None; }
            if blocks.query { self.query_len = 0; self.query.fill(0); }
        }
        self.selected = Some(entry);
        Ok(blocks.any())
    }
    fn reconcile_shortlist(&mut self) {
        let focused = self.shortlist[self.shortlist_cursor];
        let mut kept = [None; SHORTLIST_LIMIT];
        let mut count = 0;
        for entry in self.shortlist.iter().flatten() {
            if self.entries.contains(&Some(*entry)) {
                kept[count] = Some(*entry);
                count += 1;
            }
        }
        // If refresh removed or retyped any saved row, its old priority
        // positions are no longer reliable. Never restore an absent entry.
        if count != self.shortlist().2 || self.removed_shortlist.is_some_and(|(_,e)| !self.entries.contains(&Some(e))) {
            self.removed_shortlist=None;
            self.priority_undo=None;
            self.shortlist_snapshot_undo=None;
        }
        self.shortlist = kept;
        self.shortlist_cursor = focused
            .and_then(|entry| kept.iter().position(|saved| *saved == Some(entry)))
            .unwrap_or(self.shortlist_cursor.min(count.saturating_sub(1)));
    }
    pub fn shortlist(&self) -> (&[Option<Entry>; SHORTLIST_LIMIT], usize, usize) {
        (&self.shortlist, self.shortlist_cursor, self.shortlist.iter().flatten().count())
    }
    fn remove_shortlist_at(&mut self, index: usize) {
        self.removed_shortlist=self.shortlist[index].map(|entry|(index,entry));
        self.priority_undo=None;
        self.shortlist_snapshot_undo=None;
        for i in index..SHORTLIST_LIMIT - 1 { self.shortlist[i] = self.shortlist[i + 1]; }
        self.shortlist[SHORTLIST_LIMIT - 1] = None;
        self.shortlist_cursor = self.shortlist_cursor.min(self.shortlist().2.saturating_sub(1));
    }
    pub fn toggle_shortlist(&mut self) -> &'static [u8] {
        let Some(entry) = self.selected else { return b"NO SELECTED ENTRY"; };
        if let Some(i) = self.shortlist.iter().position(|show| *show == Some(entry)) {
            if i < self.shortlist_cursor { self.shortlist_cursor -= 1; }
            self.remove_shortlist_at(i);
            return b"SHORTLIST REMOVED";
        }
        let Some(slot) = self.shortlist.iter_mut().find(|slot| slot.is_none()) else {
            return b"SHORTLIST FULL";
        };
        *slot = Some(entry);
        self.removed_shortlist=None;
        self.priority_undo=None;
        self.shortlist_snapshot_undo=None;
        b"SHORTLIST ADDED"
    }
    pub fn open_shortlist(&mut self) {
        self.shortlist_cursor = self.selected
            .and_then(|entry| self.shortlist.iter().position(|saved| *saved == Some(entry)))
            .unwrap_or(0);
    }
    /// A physical row click only focuses an existing saved entry.
    /// It does not select a live file, reveal filters, or perform I/O.
    pub fn focus_shortlist_row(&mut self, slot: usize) -> bool {
        if self.shortlist.get(slot).is_none_or(Option::is_none) { return false; }
        self.shortlist_cursor=slot;
        true
    }
    pub fn move_shortlist(&mut self, rows: isize) {
        self.shortlist_cursor = self.shortlist_cursor.saturating_add_signed(rows)
            .min(self.shortlist().2.saturating_sub(1));
    }
    pub fn remove_shortlist_selected(&mut self) -> &'static [u8] {
        if self.shortlist[self.shortlist_cursor].is_none() { return b"SHORTLIST EMPTY"; }
        self.remove_shortlist_at(self.shortlist_cursor);
        b"SHORTLIST REMOVED"
    }
    pub fn order_shortlist_plan(&self)->Option<ShortlistOrderPlan>{
        (self.shortlist().2>1).then_some(ShortlistOrderPlan{before:self.shortlist,
            from:self.shortlist_cursor as u8,to:self.shortlist_cursor as u8})
    }
    pub fn apply_shortlist_order(&mut self,plan:ShortlistOrderPlan)->&'static [u8]{
        let Some(live)=self.order_shortlist_plan()else{return b"REVIEW CHANGED";};
        if live.before!=plan.before||live.from!=plan.from{return b"REVIEW CHANGED";}
        if !plan.applicable(){return b"NO ORDER CHANGE";}
        self.shortlist_snapshot_undo=Some((self.shortlist,self.shortlist_cursor));
        self.removed_shortlist=None;self.priority_undo=None;
        self.shortlist=plan.proposed();self.shortlist_cursor=plan.to as usize;
        b"SHORTLIST REORDERED"
    }
    pub fn shortlist_plan(&self) -> ShortlistPlan {
        let mut result=ShortlistPlan{additions:[None;SHORTLIST_LIMIT],missing:0,
            free:SHORTLIST_LIMIT-self.shortlist().2,before:self.shortlist};
        let (ranked,total)=self.rank_ids(&self.current_view(),true);
        for &id in &ranked[..total]{
            let entry=self.entries[usize::from(id)];
            if self.shortlist.contains(&entry){continue;}
            if result.missing<SHORTLIST_LIMIT{result.additions[result.missing]=entry;}
            result.missing+=1;
        }
        result
    }
    pub fn apply_shortlist_plan(&mut self, plan:ShortlistPlan) -> &'static [u8] {
        if plan!=self.shortlist_plan(){return b"REVIEW CHANGED";}
        if plan.missing==0{return b"NOTHING TO ADD";}
        if !plan.applicable(){return b"FILTER TO FEWER ITEMS";}
        let count=self.shortlist().2;
        self.shortlist_snapshot_undo=Some((self.shortlist,self.shortlist_cursor));
        self.removed_shortlist=None;
        self.priority_undo=None;
        self.shortlist[count..count+plan.missing].copy_from_slice(&plan.additions[..plan.missing]);
        b"VISIBLE ITEMS ADDED"
    }
    pub fn can_undo_shortlist(&self) -> bool { self.removed_shortlist.is_some() || self.priority_undo.is_some() || self.shortlist_snapshot_undo.is_some() }
    pub fn undo_shortlist_change(&mut self) -> &'static [u8] {
        if let Some((prior,cursor))=self.shortlist_snapshot_undo.take(){
            if prior.iter().flatten().any(|entry|!self.entries.contains(&Some(*entry))){return b"ITEM NO LONGER VALID";}
            self.shortlist=prior;
            self.shortlist_cursor=cursor;
            return b"SHORTLIST RESTORED";
        }
        // A move-to-first recovery needs only its original bounded index:
        // every real membership edit or stale refresh supersedes it.
        if let Some(index)=self.priority_undo.take().map(usize::from) {
            if index==0 || index>=self.shortlist().2 { return b"ITEM NO LONGER VALID"; }
            let Some(entry)=self.shortlist[0] else { return b"ITEM NO LONGER VALID"; };
            self.shortlist.copy_within(1..=index,0);
            self.shortlist[index]=Some(entry);
            self.shortlist_cursor=index;
            return b"ORDER RESTORED";
        }
        let Some((index, entry))=self.removed_shortlist.take() else { return b"NO SHORTLIST UNDO"; };
        let count=self.shortlist().2;
        if !self.entries.contains(&Some(entry)) || self.shortlist.contains(&Some(entry)) ||
            count>=SHORTLIST_LIMIT || index>count { return b"ITEM NO LONGER VALID"; }
        self.shortlist.copy_within(index..count,index+1);
        self.shortlist[index]=Some(entry);
        self.shortlist_cursor=index;
        b"SHORTLIST RESTORED"
    }
    pub fn select_shortlist(&mut self) -> Result<(), &'static [u8]> {
        let Some(entry) = self.shortlist[self.shortlist_cursor] else {
            return Err(b"SHORTLIST EMPTY");
        };
        if !self.entry_visible(entry) { return Err(b"SHORTLIST FILTERED"); }
        self.selected = Some(entry);
        Ok(())
    }
    /// Show whether the focused shortlist entry is already in this view.
    pub fn shortlist_visible(&self) -> bool {
        self.shortlist[self.shortlist_cursor].is_some_and(|entry|
            self.entry_visible(entry))
    }

    /// Explicitly reveal a hidden entry using the same one-shot listing recovery
    /// as a saved-view apply. Never change a filter for ordinary Enter or a
    /// visible entry; no content read or filesystem request is involved.
    pub fn reveal_shortlist(&mut self) -> Result<bool, &'static [u8]> {
        let Some(entry) = self.shortlist[self.shortlist_cursor] else { return Err(b"SHORTLIST EMPTY"); };
        if !self.entries.contains(&Some(entry)) { return Err(b"SHORTLIST NOT PRESENT"); }
        Ok(self.reveal_entry(entry))
    }

    /// Move the focused name to the front, independent of listing order.
    pub fn prioritize_shortlist(&mut self) -> &'static [u8] {
        let index = self.shortlist_cursor;
        let Some(entry) = self.shortlist[index] else { return b"SHORTLIST EMPTY"; };
        if index == 0 { return b"ALREADY FIRST"; }
        self.removed_shortlist=None;
        self.priority_undo=Some(index as u8);
        self.shortlist_snapshot_undo=None;
        self.shortlist.copy_within(..index, 1);
        self.shortlist[0] = Some(entry);
        self.shortlist_cursor = 0;
        b"MOVED TO FIRST"
    }

    fn reconcile_views(&mut self) {
        for slot in self.views.iter_mut().flatten() {
            if !self.entries.contains(&slot.selected) { slot.selected = None; }
        }
        if let Some(view) = &mut self.previous_listing {
            if !self.entries.contains(&view.selected) { view.selected = None; }
        }
        if let Some((_, Some(view), _)) = &mut self.previous_preset {
            if !self.entries.contains(&view.selected) { view.selected = None; }
        }
    }

    pub fn views(&self) -> (&[Option<SavedView>; VIEW_SLOTS], usize) {
        (&self.views, self.view_cursor)
    }

    pub fn move_view_slot(&mut self, delta: isize) {
        self.view_cursor = self.view_cursor.saturating_add_signed(delta).min(VIEW_SLOTS - 1);
    }

    pub fn save_view(&mut self) -> &'static [u8] {
        let slot = self.view_cursor;
        let replaced = self.views[slot].is_some();
        self.view_swap_undo = None;
        self.previous_preset = Some((slot, self.views[slot], self.view_labels[slot]));
        self.views[slot] = Some(self.current_view());
        if replaced { b"VIEW UPDATED" } else { b"VIEW SAVED" }
    }

    /// Copy a session-only preset into the other slot, never replacing it.
    pub fn copy_view_to_empty_slot(&mut self) -> &'static [u8] {
        let source = self.view_cursor;
        let Some(view) = self.views[source] else { return b"EMPTY VIEW SLOT"; };
        let Some(target) = self.views.iter().position(Option::is_none) else { return b"NO EMPTY VIEW SLOT"; };
        self.view_swap_undo = None;
        self.previous_preset = Some((target, None, self.view_labels[target]));
        self.views[target] = Some(view);
        self.view_labels[target] = self.view_labels[source];
        b"VIEW COPIED"
    }

    /// Reorder both occupied presets as units without applying either.
    pub fn swap_saved_views(&mut self) -> &'static [u8] {
        if self.views.iter().any(Option::is_none) { return b"NEED TWO SAVED VIEWS"; }
        self.previous_preset = None;
        // With both slots occupied, swapping again is the exact inverse.
        // Retain only the pre-swap cursor, not another copied listing.
        self.view_swap_undo = Some(self.view_cursor as u8);
        self.views.swap(0, 1);
        self.view_labels.swap(0, 1);
        self.view_cursor = 1 - self.view_cursor;
        b"VIEWS SWAPPED"
    }

    pub fn current_view(&self) -> SavedView {
        SavedView {
            order: self.order, scope: self.scope, matching: self.matching, extension: self.extension,
            query: self.query, query_len: self.query_len, selected: self.selected,
        }
    }

    /// Forecast matches and focus from the current validated snapshot only.
    pub fn preview_view(&self) -> Option<(usize, Option<Entry>, bool)> {
        let view = self.views[self.view_cursor]?;
        let (ranked,count)=self.rank_ids(&view,true);
        let retained=view.selected.is_some_and(|selected|self.entries.contains(&Some(selected))&&!view_blocks(&view,&selected,true).any());
        Some((count,if retained{view.selected}else{self.entry_for_id(ranked[0])},retained))
    }

    pub fn view_label(&self, slot: usize) -> ViewLabel { self.view_labels[slot] }

    pub fn rename_view(&mut self, label: ViewLabel) -> bool {
        let slot = self.view_cursor;
        let Some(view) = self.views[slot] else { return false; };
        let label = label.trimmed();
        // The existing one-shot preset recovery owns both rules and label.
        // A real rename is recoverable; confirming an identical name must
        // not discard a prior recovery, nor change the current listing.
        if self.view_labels[slot].bytes() != label.bytes() {
            self.view_swap_undo = None;
            self.previous_preset = Some((slot, Some(view), self.view_labels[slot]));
            self.view_labels[slot] = label;
        }
        true
    }

    /// Current, saved, newly shown, and newly hidden; compare exact entries
    /// in the same validated snapshot. Reordering changes neither membership count.
    pub fn view_impact(&self) -> Option<[usize; 4]> {
        let view = self.views[self.view_cursor]?;
        let active=self.current_view();let mut counts=[0;4];
        for entry in self.entries.iter().flatten(){
            let a=!view_blocks(&active,entry,true).any();
            let b=!view_blocks(&view,entry,true).any();
            counts[0]+=usize::from(a);counts[1]+=usize::from(b);
            counts[2]+=usize::from(b&&!a);counts[3]+=usize::from(a&&!b);
        }
        Some(counts)
    }

    /// Enumerate the change in display order using directory entries only.
    /// A cursor beyond the new end after refresh displays the last entry.
    pub fn view_impact_entry(&self, shown: bool, cursor: usize) -> Option<(usize, Option<Entry>)> {
        let view = self.views[self.view_cursor]?;
        let active=self.current_view();
        let (source,other)=if shown{(&view,&active)}else{(&active,&view)};
        let (ranked,total)=self.rank_ids(source,true);
        let mut count=0;let mut entry=None;
        for &id in &ranked[..total]{
            let item=self.entries[usize::from(id)].as_ref().expect("ranked entry");
            if !view_blocks(other,item,true).any(){continue;}
            if count<=cursor{entry=Some(*item);}
            count+=1;
        }
        Some((count,entry))
    }

    pub fn clear_view(&mut self) -> &'static [u8] {
        let slot = self.view_cursor;
        let Some(view) = self.views[slot].take() else { return b"EMPTY VIEW SLOT"; };
        self.view_swap_undo = None;
        self.previous_preset = Some((slot, Some(view), self.view_labels[slot]));
        self.view_labels[slot] = ViewLabel::empty();
        b"VIEW CLEARED"
    }

    /// Independent, single-use snapshots of session metadata only.
    pub fn can_return_listing(&self) -> bool { self.previous_listing.is_some() }
    pub fn restorable_slot(&self) -> Option<usize> { self.previous_preset.map(|(slot, _, _)| slot) }
    pub fn restorable_empty(&self) -> bool { self.previous_preset.is_some_and(|(_, view, _)| view.is_none()) }

    pub fn restorable_swap(&self) -> bool { self.view_swap_undo.is_some() }

    pub fn restore_previous_preset(&mut self) -> &'static [u8] {
        if let Some(slot) = self.view_swap_undo.take() {
            self.views.swap(0, 1);
            self.view_labels.swap(0, 1);
            self.view_cursor = usize::from(slot);
            return b"VIEW SWAP UNDONE";
        }
        let Some((slot, view, label)) = self.previous_preset.take() else { return b"NO SLOT TO RESTORE"; };
        self.views[slot] = view;
        self.view_labels[slot] = label;
        self.view_cursor = slot;
        if view.is_some() { b"PRESET RESTORED" } else { b"EMPTY SLOT RESTORED" }
    }

    pub fn return_previous_listing(&mut self) -> Result<(), &'static [u8]> {
        let Some(view) = self.previous_listing.take() else { return Err(b"NO PREVIOUS VIEW"); };
        self.use_view(view);
        Ok(())
    }

    pub fn apply_view(&mut self) -> Result<(), &'static [u8]> {
        let Some(saved) = self.views[self.view_cursor] else { return Err(b"EMPTY VIEW SLOT"); };
        self.apply_view_with_recovery(saved);
        Ok(())
    }

    fn apply_view_with_recovery(&mut self,saved:SavedView)->bool{
        let before = self.current_view();
        self.use_view(saved);
        // Compare the *actual* validated result, including the fallback
        // selection. A no-op never replaces the useful previous listing.
        let after = self.current_view();
        let changed=before.order != after.order || before.scope != after.scope
            || before.matching != after.matching || before.extension != after.extension
            || before.query() != after.query() || before.selected != after.selected;
        if changed{self.previous_listing=Some(before);}
        changed
    }

    fn use_view(&mut self, saved: SavedView) {
        self.order = saved.order;
        self.scope = saved.scope;
        self.matching = saved.matching;
        self.extension = saved.extension;
        self.restore((saved.query, saved.query_len, saved.selected));
    }

    // Both counts describe the validated listing snapshot.
    pub fn overview_counts(&self) -> [usize; 4] {
        let view=self.current_view();
        let mut counts=[0usize;4];
        for entry in self.entries.iter().flatten(){
            let kind=usize::from(entry.directory);
            counts[kind]+=1;
            if !view_blocks(&view,entry,true).any(){counts[kind+2]+=1;}
        }
        counts
    }

    pub fn clear_result_jump(&mut self){self.jump_len=0;self.jump_rejected=false;}

    pub fn result_jump_rejected(&self)->bool{self.jump_rejected}

    /// Preview either end of the current result set without moving focus.
    /// This explicit choice may recover a rejected numeric input.
    pub fn preview_result_edge(&mut self,last:bool)->bool{
        let count=self.matched_count();
        if count==0{return false;}
        let rank=if last{count}else{1};
        self.jump_rejected=false;
        self.jump_len=if rank>=10{2}else{1};
        if rank>=10{self.jump_input[0]=b'0'+(rank/10) as u8;self.jump_input[1]=b'0'+(rank%10) as u8;}
        else{self.jump_input[0]=b'0'+rank as u8;self.jump_input[1]=0;}
        true
    }

    pub fn result_jump_input(&self) -> &[u8] { &self.jump_input[..self.jump_len] }

    pub fn edit_result_jump(&mut self, key: u8) -> bool {
        match key {
            8|127=>{
                if self.jump_rejected{self.jump_rejected=false;}
                else{self.jump_len=self.jump_len.saturating_sub(1);}
            }
            b'0'..=b'9' if !self.jump_rejected=>{
                if self.jump_len==self.jump_input.len(){self.jump_rejected=true;}
                else{self.jump_input[self.jump_len]=key;self.jump_len+=1;}
            }
            _ => return false,
        }
        true
    }

    /// The preview and eventual selection use exactly the same current
    /// snapshot rank. This returns a name/type only, never a file handle.
    pub fn result_jump_target(&self)->Result<Entry,&'static [u8]>{
        if self.jump_rejected{return Err(b"MAX TWO DIGITS");}
        let digits=self.result_jump_input();
        if digits.is_empty(){return Err(b"TYPE A ROW NUMBER");}
        let rank=digits.iter().fold(0,|rank,&digit|rank*10+usize::from(digit-b'0'));
        let (ranked,count)=self.rank_ids(&self.current_view(),true);
        if rank==0||rank>count{return Err(b"ROW OUT OF RANGE");}
        self.entry_for_id(ranked[rank-1]).ok_or(b"ROW OUT OF RANGE")
    }
    pub fn select_result_jump(&mut self)->Result<(),&'static [u8]>{
        self.selected=Some(self.result_jump_target()?);
        Ok(())
    }

    /// Save only names and entry types from the caller's validated snapshot.
    pub fn capture_listing_baseline(&mut self) { self.listing_baseline = Some(self.entries); }

    pub fn clear_listing_baseline(&mut self) { self.listing_baseline = None; }

    /// Compares full validated listings, regardless of the active view filters.
    /// Yields type changes once, in current listing order, before removed entries.
    fn listing_change_iter(&self) -> Option<impl Iterator<Item=ListingChange> + Clone + '_> {
        let old = self.listing_baseline.as_ref()?;
        let changes = self.entries.iter().flatten().filter_map(|&current| {
            match old.iter().flatten().find(|entry| entry.name == current.name) {
                None => Some(ListingChange::Added(current)),
                Some(entry) if entry.directory != current.directory => Some(ListingChange::Retyped(current)),
                _ => None,
            }
        }).chain(old.iter().flatten().filter_map(|&entry| {
            (!self.entries.iter().flatten().any(|current| current.name == entry.name))
                .then_some(ListingChange::Removed(entry))
        }));
        Some(changes)
    }

    pub fn listing_changes(&self, index: usize) -> Option<(usize, Option<ListingChange>)> {
        let mut changes = self.listing_change_iter()?;
        let total = changes.clone().count();
        Some((total, changes.nth(index.min(total.saturating_sub(1)))))
    }

    /// Baseline/current counts and Added/Removed/Retyped counts. All
    /// results come from the same validated full-list comparison.
    pub fn listing_change_summary(&self) -> Option<[usize;5]> {
        let old = self.listing_baseline.as_ref()?;
        let mut counts=[old.iter().flatten().count(),self.entries.iter().flatten().count(),0,0,0];
        for change in self.listing_change_iter()? {
            counts[match change { ListingChange::Added(_)=>2, ListingChange::Removed(_)=>3, ListingChange::Retyped(_)=>4 }]+=1;
        }
        Some(counts)
    }

    /// Refresh keeps an exact previous diff (including kind and current type)
    /// when it survives. A vanished target remains deliberately unselected.
    pub fn refreshed_change_index(&self, previous: Option<ListingChange>, prior_index:usize) -> usize {
        if prior_index==NO_CHANGE_SELECTION { return NO_CHANGE_SELECTION; }
        match previous {
            Some(change)=>self.listing_change_iter().and_then(|mut changes|changes.position(|item|item==change)).unwrap_or(NO_CHANGE_SELECTION),
            None=>0,
        }
    }

    /// First exact diff index of this kind without touching selection or filters.
    pub fn first_listing_change(&self, kind: ChangeKind) -> Option<usize> {
        self.listing_change_iter()?.position(|change| matches!((kind,change),
            (ChangeKind::Added,ListingChange::Added(_)) |
            (ChangeKind::Removed,ListingChange::Removed(_)) |
            (ChangeKind::Retyped,ListingChange::Retyped(_))))
    }

    /// Select only the exact current name/type represented by the diff.
    /// Enter must not alter the active view; explicit reveal may clear only
    /// its blocking criteria using the same one-shot recovery as saved items.
    pub fn select_listing_change(&mut self, index: usize, reveal: bool) -> Result<bool, &'static [u8]> {
        let Some((count, Some(change))) = self.listing_changes(index) else {
            return Err(b"NO LISTING CHANGES");
        };
        if index >= count { return Err(b"NO CURRENT TARGET"); }
        let entry = match change {
            ListingChange::Added(entry) | ListingChange::Retyped(entry) => entry,
            ListingChange::Removed(_) => return Err(b"REMOVED NO TARGET"),
        };
        let Some(blocks) = self.entry_blocks(entry) else { return Err(b"NO CURRENT TARGET"); };
        if blocks.any() && !reveal { return Err(b"FILTERED P REVEAL"); }
        self.reveal_minimal(entry)
    }

    /// Offer alternative suffixes while retaining the name query and scope.
    /// The listing itself still honors the currently applied suffix.
    fn extension_groups(&self) -> ([Option<ExtensionGroup>; CAPACITY], usize) {
        let (ranked,total)=self.rank_ids(&self.current_view(),false);
        let mut groups=[None::<ExtensionGroup>;CAPACITY];let mut len=0;
        for &id in &ranked[..total]{
            let entry=self.entries[usize::from(id)].expect("ranked entry");
            if entry.directory{continue;}
            let extension=filename_extension(&entry);
            if let Some(group) = groups[..len].iter_mut().flatten()
                .find(|group| filename_extension(&group.first).eq_ignore_ascii_case(extension)) {
                group.count += 1;
            } else {
                groups[len] = Some(ExtensionGroup { first: entry, count: 1 });
                len += 1;
            }
        }
        (groups, len)
    }

    pub fn extension_group(&self, index: usize) -> (usize, Option<ExtensionGroup>) {
        let (groups, len) = self.extension_groups();
        (len, groups[index.min(len.saturating_sub(1))])
    }

    pub fn active_extension_group_index(&self) -> usize {
        let Some(active) = self.extension_filter() else { return 0; };
        let (groups, len) = self.extension_groups();
        groups[..len].iter().flatten().position(|group|
            filename_extension(&group.first).eq_ignore_ascii_case(active)).unwrap_or(0)
    }

    pub fn group_is_in_listing(&self, group: &ExtensionGroup) -> bool {
        self.extension_filter().is_none_or(|active|
            filename_extension(&group.first).eq_ignore_ascii_case(active))
    }

    pub fn select_extension_group(&mut self, index: usize) -> bool {
        let Some(group) = self.extension_group(index).1 else { return false; };
        if !self.group_is_in_listing(&group) { return false; }
        self.selected = Some(group.first);
        true
    }

    pub fn filter_extension_group(&mut self, index: usize) -> bool {
        let Some(group) = self.extension_group(index).1 else { return false; };
        self.extension = Some(ExtensionFilter::from_slice(filename_extension(&group.first)));
        self.revalidate_selection();
        true
    }

    pub fn clear_extension_filter(&mut self) -> bool {
        let cleared = self.extension.take().is_some();
        self.revalidate_selection();
        cleared
    }

    /// Numeric runs are ordered by magnitude, never by integer parsing.
    /// Preserve the exact selected identity and all active filters.
    pub fn sort_by_natural_name(&mut self)->bool {
        self.choose_order(Order::NaturalAscending)
    }

    /// Direct, explicit selection of an ordering. Retain the exact prior
    /// view only on an effective change, including its selected identity.
    /// Legacy cycle/extension tools retain their established semantics.
    pub fn choose_order(&mut self,order:Order)->bool{
        self.choose_view(ViewChoice::Order(order))
    }

    fn proposed_view(&self,choice:ViewChoice)->SavedView{
        let mut view=self.current_view();
        match choice{
            ViewChoice::Order(order)=>view.order=order,
            ViewChoice::Scope(scope)=>view.scope=scope,
            ViewChoice::Matching(matching)=>view.matching=matching,
            ViewChoice::ClearQuery=>view.query_len=0,
            ViewChoice::ClearFilters=>{
                view.scope=Scope::All;view.matching=Match::Contains;
                view.extension=None;view.query_len=0;
            }
        }
        view
    }

    /// Every direct choice shares the saved-view validation and exact
    /// one-shot recovery; selection falls back only if no longer visible.
    pub fn choose_view(&mut self,choice:ViewChoice)->bool{
        self.apply_view_with_recovery(self.proposed_view(choice))
    }

    /// Exact rank of the currently selected entry (zero if excluded), and
    /// result count under an alternate rule without applying the rule.
    pub fn preview_view_choice(&self,choice:ViewChoice)->(usize,usize){
        let view=self.proposed_view(choice);
        let (ranked,count)=self.rank_ids(&view,true);
        (self.ranked_index(&ranked[..count]).map_or(0,|i|i+1),count)
    }

    pub fn order_preview(&self,order:Order)->(usize,usize){
        self.preview_view_choice(ViewChoice::Order(order))
    }

    pub fn sort_by_extension(&mut self) {
        self.order = Order::ExtensionAscending;
        self.revalidate_selection();
    }

    pub fn at_edge(&mut self, last: bool) {
        let (ranked,count)=self.rank_ids(&self.current_view(),true);
        self.selected=self.entry_for_id(ranked[if last&&count>0{count-1}else{0}]);
    }
    pub fn stats(&self) -> (usize, usize, usize) {
        let (ranked,count)=self.rank_ids(&self.current_view(),true);
        (self.ranked_index(&ranked[..count]).map_or(0,|i|i+1),count,self.entries.iter().flatten().count())
    }
    pub fn snapshot(&self) -> ([u8; MAX_NAME], usize, Option<Entry>) {
        (self.query, self.query_len, self.selected)
    }
    pub fn restore(&mut self, saved: ([u8; MAX_NAME], usize, Option<Entry>)) {
        self.query = saved.0;
        self.query_len = saved.1;
        self.selected = saved.2;
        self.revalidate_selection();
    }

    pub fn cycle_order(&mut self) {
        self.order = match self.order {
            Order::Source => Order::NamesAscending,
            Order::NamesAscending => Order::NamesDescending,
            Order::NamesDescending => Order::DirectoriesFirst,
            Order::DirectoriesFirst | Order::ExtensionAscending | Order::NaturalAscending | Order::NaturalDescending | Order::FoldedAscending | Order::FoldedDescending => Order::Source,
        };
        self.revalidate_selection();
    }

    pub fn filter_key(&mut self, key: u8) {
        match key {
            0 => self.query_len = 0,
            8 | 127 => self.query_len = self.query_len.saturating_sub(1),
            k if self.query_len < MAX_NAME && filter_byte(k) => {
                self.query[self.query_len] = k.to_ascii_lowercase();
                self.query_len += 1;
            }
            _ => return,
        }
        self.revalidate_selection();
    }

    pub fn matched_count(&self)->usize{
        let view=self.current_view();
        self.entries.iter().flatten().filter(|entry|!view_blocks(&view,entry,true).any()).count()
    }

    #[cfg(test)]
    pub fn ordered_matches(&self) -> ([Option<Entry>; CAPACITY], usize) {
        self.rank_matches(true)
    }

    #[cfg(test)]
    fn rank_matches(&self, filter_extension: bool) -> ([Option<Entry>; CAPACITY], usize) {
        self.rank_view(&self.current_view(), filter_extension)
    }

    #[cfg(test)]
    fn rank_view(&self, view: &SavedView, filter_extension: bool) -> ([Option<Entry>; CAPACITY], usize) {
        let (ranked,count)=self.rank_ids(view,filter_extension);
        (ranked.map(|id|self.entry_for_id(id)),count)
    }

    // IDs are local to this exact snapshot. Never retain them across refresh
    // or expose them as file handles; selected entries keep their full identity.
    fn entry_for_id(&self,id:u8)->Option<Entry>{
        self.entries.get(usize::from(id)).copied().flatten()
    }

    fn rank_ids(&self,view:&SavedView,filter_extension:bool)->([u8;CAPACITY],usize){
        const _:()=assert!(CAPACITY<u8::MAX as usize);
        let mut ranked=[u8::MAX;CAPACITY];
        let mut count=0;
        for (id,entry) in self.entries.iter().enumerate() {
            if let Some(entry)=entry{
                if !view_blocks(view,entry,filter_extension).any(){
                    ranked[count]=id as u8;count+=1;
                }
            }
        }
        if view.order != Order::Source {
            // At most 18 entries can fit the authenticated 72-byte
            // directory snapshot. Insertion into this fixed array avoids
            // pulling a generic large-slice sorting implementation into PID2.
            let compare = |a:u8,b:u8| {
                let a=self.entries[usize::from(a)].as_ref().expect("ranked entry");
                let b=self.entries[usize::from(b)].as_ref().expect("ranked entry");
                let names = a.name.as_bytes().cmp(b.name.as_bytes());
                match view.order {
                    Order::NaturalAscending => natural_name_cmp(a.name.as_bytes(),b.name.as_bytes()),
                    Order::NaturalDescending => natural_name_cmp(b.name.as_bytes(),a.name.as_bytes()),
                    Order::FoldedAscending | Order::FoldedDescending =>{
                        let folded=a.name.as_bytes().iter().map(u8::to_ascii_lowercase)
                            .cmp(b.name.as_bytes().iter().map(u8::to_ascii_lowercase)).then(names);
                        if view.order==Order::FoldedAscending{folded}else{folded.reverse()}
                    },
                    Order::NamesDescending => names.reverse(),
                    Order::DirectoriesFirst => b.directory.cmp(&a.directory).then(names),
                    Order::ExtensionAscending => a.directory.cmp(&b.directory).then_with(||
                        filename_extension(&a).iter().map(u8::to_ascii_lowercase)
                            .cmp(filename_extension(&b).iter().map(u8::to_ascii_lowercase))
                    ).then(names),
                    _ => names,
                }
            };
            for i in 1..count {
                let current=ranked[i];let mut j=i;
                while j>0&&compare(ranked[j-1],current).is_gt(){
                    ranked[j]=ranked[j-1];j-=1;
                }
                ranked[j]=current;
            }
        }
        (ranked, count)
    }

    pub fn move_by(&mut self, rows: i32) {
        let (ranked,count)=self.rank_ids(&self.current_view(),true);
        if count==0{self.selected=None;return;}
        let active=self.ranked_index(&ranked[..count]).unwrap_or(0) as i32;
        self.selected=self.entry_for_id(ranked[active.saturating_add(rows).clamp(0,count as i32-1) as usize]);
    }

    pub fn page(&self) -> ([Option<Entry>; PAGE_SIZE], usize, usize) {
        let (ranked,count)=self.rank_ids(&self.current_view(),true);
        let mut rows=[None;PAGE_SIZE];
        let start=self.ranked_index(&ranked[..count]).unwrap_or(0)/PAGE_SIZE*PAGE_SIZE;
        for (slot,&id) in rows.iter_mut().zip(&ranked[start..count]){*slot=self.entry_for_id(id);}
        (rows,start,count)
    }

    /// Select only a row in the currently displayed filtered/sorted page.
    /// A blank row or empty/replaced listing is inert; no path or read
    /// request is created from the pointer coordinates.
    pub fn select_visible_row(&mut self,slot:usize)->bool{
        let (rows,_,_)=self.page();
        let Some(Some(entry))=rows.get(slot)else{return false;};
        self.selected=Some(*entry);true
    }

    fn ranked_index(&self,ranked:&[u8])->Option<usize>{
        let selected=self.selected?;
        ranked.iter().position(|&id|self.entries[usize::from(id)]==Some(selected))
    }

    fn revalidate_selection(&mut self){
        let (ranked,count)=self.rank_ids(&self.current_view(),true);
        if self.ranked_index(&ranked[..count]).is_none(){self.selected=self.entry_for_id(ranked[0]);}
    }
}


fn view_blocks(view: &SavedView, entry: &Entry, filter_extension: bool) -> ViewBlocks {
    let query = view.query();
    let name = entry.name.as_bytes();
    let scope = matches!((view.scope, entry.directory), (Scope::Files, true) | (Scope::Folders, false));
    let extension = view.extension_filter().filter(|_| filter_extension).is_some_and(|ext|
        entry.directory || !filename_extension(entry).eq_ignore_ascii_case(ext));
    let matched = query.is_empty() || match view.matching {
        Match::Contains => name.windows(query.len()).any(|n| n.eq_ignore_ascii_case(query)),
        Match::Prefix => name.get(..query.len()).is_some_and(|n| n.eq_ignore_ascii_case(query)),
        Match::Suffix => name.len().checked_sub(query.len()).is_some_and(|start| name[start..].eq_ignore_ascii_case(query)),
        Match::Exact => name.eq_ignore_ascii_case(query),
    };
    ViewBlocks { scope, extension, query: !matched }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingChange { Added(Entry), Removed(Entry), Retyped(Entry) }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind { Added, Removed, Retyped }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtensionGroup { pub first: Entry, pub count: usize }

pub fn filename_extension(entry: &Entry) -> &[u8] {
    if entry.directory { return b""; }
    let name = entry.name.as_bytes();
    name.iter().rposition(|b| *b == b'.')
        .filter(|&i| i > 0 && i + 1 < name.len())
        .map_or(b"", |i| &name[i + 1..])
}

#[cfg(test)]
mod compact_rank_tests{
 use super::*;

 #[test]
 fn direct_membership_counts_and_ordered_impact_match_materialized_snapshot_reference(){
  let mut b=Browser::new();
  b.refresh(b"f:r02\nf:R2\nd:doc\nf:r10\nf:a.txt\nf:b.TXT\nf:r1\nd:Z\n").unwrap();
  let base=b.current_view();
  let mut views=Vec::new();
  for scope in [Scope::All,Scope::Files,Scope::Folders]{
   for order in [Order::Source,Order::NamesDescending,Order::NaturalAscending,Order::ExtensionAscending]{
    for ext in [None,Some(b"txt".as_slice()),Some(b"".as_slice())]{
     let mut v=base;v.scope=scope;v.order=order;v.extension=ext.map(ExtensionFilter::from_slice);
     views.push(v);
    }
   }
  }
  for active in &views{
   b.use_view(*active);
   let (a,n)=b.ordered_matches();
   let all=b.entries.iter().flatten().collect::<Vec<_>>();
   assert_eq!(b.overview_counts(),[all.iter().filter(|e|!e.directory).count(),all.iter().filter(|e|e.directory).count(),
      a[..n].iter().flatten().filter(|e|!e.directory).count(),a[..n].iter().flatten().filter(|e|e.directory).count()]);
   for entry in all{assert_eq!(b.entry_visible(*entry),a[..n].contains(&Some(*entry)));}
   for saved in &views{
    b.views[0]=Some(*saved);b.view_cursor=0;
    let (s,m)=b.rank_view(saved,true);
    let shown=s[..m].iter().copied().filter(|e|!a[..n].contains(e)).collect::<Vec<_>>();
    let hidden=a[..n].iter().copied().filter(|e|!s[..m].contains(e)).collect::<Vec<_>>();
    assert_eq!(b.view_impact(),Some([n,m,shown.len(),hidden.len()]));
    for (is_shown,list) in [(true,shown),(false,hidden)]{
     for cursor in 0..=list.len()+1{
      let expected=if list.is_empty(){None}else{list[cursor.min(list.len()-1)]};
      assert_eq!(b.view_impact_entry(is_shown,cursor),Some((list.len(),expected)));
     }
    }
   }
  }
 }
 #[test]
 fn compact_listing_rank_and_page_match_full_record_reference_across_all_rules(){
  let listings=[b"f:r02\nf:R2\nd:doc\nf:r10\nf:a.txt\nf:b.TXT\nf:r1\nd:Z\n".as_slice(),
                b"d:Z\nf:r1\nf:b.TXT\nf:a.txt\nf:r10\nd:doc\nf:R2\nf:r02\n",b""];
  let orders=[Order::Source,Order::NamesAscending,Order::NamesDescending,Order::DirectoriesFirst,Order::ExtensionAscending,
              Order::NaturalAscending,Order::NaturalDescending,Order::FoldedAscending,Order::FoldedDescending];
  for listing in listings{
   for order in orders{
    for scope in [Scope::All,Scope::Files,Scope::Folders]{
     for rule in [Match::Contains,Match::Prefix,Match::Suffix,Match::Exact]{
      for query in [b"".as_slice(),b"r",b"txt",b"doc",b"missing"]{
       for extension in [None,Some(b"txt".as_slice()),Some(b"".as_slice())]{
        let mut browser=Browser::new();browser.refresh(listing).unwrap();
        browser.order=order;browser.scope=scope;browser.matching=rule;
        for &key in query{browser.filter_key(key);}
        browser.extension=extension.map(ExtensionFilter::from_slice);browser.revalidate_selection();
        let view=browser.current_view();
        let mut expected:Vec<Entry>=browser.entries.iter().flatten().copied().filter(|e|!view_blocks(&view,e,true).any()).collect();
        if order!=Order::Source{
         expected.sort_by(|a,b|{
          let names=a.name.as_bytes().cmp(b.name.as_bytes());
          match order{
           Order::NaturalAscending=>natural_name_cmp(a.name.as_bytes(),b.name.as_bytes()),
           Order::NaturalDescending=>natural_name_cmp(b.name.as_bytes(),a.name.as_bytes()),
           Order::FoldedAscending|Order::FoldedDescending=>{
            let l:Vec<_>=a.name.as_bytes().iter().map(u8::to_ascii_lowercase).collect();
            let r:Vec<_>=b.name.as_bytes().iter().map(u8::to_ascii_lowercase).collect();
            let cmp=l.cmp(&r).then(names);if order==Order::FoldedAscending{cmp}else{cmp.reverse()}
           },
           Order::NamesDescending=>names.reverse(),
           Order::DirectoriesFirst=>b.directory.cmp(&a.directory).then(names),
           Order::ExtensionAscending=>{
            let l:Vec<_>=filename_extension(a).iter().map(u8::to_ascii_lowercase).collect();
            let r:Vec<_>=filename_extension(b).iter().map(u8::to_ascii_lowercase).collect();
            a.directory.cmp(&b.directory).then(l.cmp(&r)).then(names)
           },
           _=>names,
          }
         });
        }
        let (ids,count)=browser.rank_ids(&view,true);assert_eq!(count,expected.len());
        assert!(ids[count..].iter().all(|&id|id==u8::MAX));
        assert_eq!(ids[..count].iter().map(|&id|browser.entry_for_id(id).unwrap()).collect::<Vec<_>>(),expected);
        let (entries,count2)=browser.ordered_matches();assert_eq!(count2,count);
        assert_eq!(entries.into_iter().flatten().collect::<Vec<_>>(),expected);
        browser.at_edge(false);
        for pos in 0..count.max(1){
         assert_eq!(browser.selected(),expected.get(pos).copied());let (rows,start,total)=browser.page();
         assert_eq!(total,count);assert_eq!(start,pos/PAGE_SIZE*PAGE_SIZE);
         assert_eq!(rows.into_iter().flatten().collect::<Vec<_>>(),expected[start..(start+PAGE_SIZE).min(count)]);
         assert_eq!(browser.stats().0,if count==0{0}else{pos+1});
         browser.move_by(1);
        }
       }
      }
     }
    }
   }
  }
 }
}
