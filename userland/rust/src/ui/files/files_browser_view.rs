//! Text fields for the existing PID2-owned client surface.
//! These fields avoid the note, directory summary and lease evidence rows.
use crate::files_browser::{filename_extension, Browser, Entry, ListingChange, Match as NameMatch, Order, Scope, ShortlistOrderPlan, ShortlistPlan, ViewChoice, ViewLabel, reader::{lines::LineFilter, JumpUnit, MatchRule, RangeEncoding, RangeSource, Reader, Mode, PAGE_ROWS, compare::{Filter, Format, Kind}, inspect::{classify, class_totals, Class, Order as InspectOrder, Scope as InspectScope}}};

const WIDTH: usize = 22;
#[path = "../shared/files_browser_layout.rs"]
mod layout;
pub use layout::{FIELD_HEIGHT, FIELD_ROWS, FIELD_X, FIELD_WIDTH, OVERLAY_HEIGHT, BADGE_HEIGHT, BADGE_TEXT_Y, BADGE_X, BADGE_WIDTH, BADGE_LABEL};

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
        if n >= 100 { self.push(&[b'0' + ((n / 100) % 10) as u8]); }
        if n >= 10 { self.push(&[b'0' + ((n / 10) % 10) as u8]); }
        self.push(&[b'0' + (n % 10) as u8]);
    }
    pub fn bytes(&self) -> &[u8] {
        // Native REPLACE_TEXT accepts spaces, but not a zero-length string.
        &self.text[..self.len.max(1)]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ListingStatus { Ready, Unavailable }

impl ListingStatus {
    pub fn refresh(browser: &mut Browser, listing: &[u8]) -> Self {
        if browser.refresh(listing).is_ok() { return Self::Ready; }
        // Fail closed after a malformed snapshot; never show or open stale rows.
        let _ = browser.refresh(b"");
        Self::Unavailable
    }
}

pub fn can_show_find(browser:&Browser,status:ListingStatus)->bool{
    if status!=ListingStatus::Ready||browser.stats().2==0{return false;}
    browser.extension_filter().is_none_or(|ext|4+if ext.is_empty(){4}else{ext.len()}<=16)
}

pub fn fields(browser: &Browser, status: ListingStatus, filtering: bool, preview: &[u8]) -> [Field; FIELD_ROWS.len()] {
    let mut lines = [Field::new(); FIELD_ROWS.len()];
    let (rows, first, total) = browser.page();
    if let Some(ext) = browser.extension_filter() {
        lines[0].push(b"EXT ");
        lines[0].push(if ext.is_empty() { b"NONE" } else { ext });
    } else {
        lines[0].push(b"SHARED FILES");
    }
    if can_show_find(browser,status){
        while lines[0].len<16{lines[0].push(b" ");}
        lines[0].push(if filtering{b"TAB OK"}else{b"F FIND"});
    }
    if filtering { lines[1].push(b"FIND "); }
    else { lines[1].push(match browser.order() {
        Order::Source => b"DISK ORDER  ",
        Order::NamesAscending => b"NAME A TO Z ",
        Order::NamesDescending => b"NAME Z TO A ",
        Order::DirectoriesFirst => b"FOLDERS FIRST ",
        Order::ExtensionAscending => b"EXT A TO Z ",
        Order::NaturalAscending => b"NATURAL NAME ",
        Order::NaturalDescending => b"NATURAL DESC ",
        Order::FoldedAscending => b"CASELESS A-Z ",
        Order::FoldedDescending => b"CASELESS Z-A ",
    }); }
    if filtering { lines[1].push(browser.query()); }
    else if total > 0 {
        lines[1].number(first + 1);
        lines[1].push(b"/");
        lines[1].number(total);
    }
    let has_entries = browser.stats().2 > 0;
    if status == ListingStatus::Unavailable {
        lines[2].push(b"LIST UNAVAILABLE");
        lines[3].push(b"INVALID LISTING");
    } else if total == 0 {
        lines[2].push(if !has_entries { b"EMPTY DIRECTORY" }
            else if browser.scope() != Scope::All { b"NO MATCH IN THIS VIEW" } else { b"NO MATCH" });
        if !has_entries { lines[3].push(b"SHARED IS READ ONLY"); }
    }
    for (i, entry) in rows.iter().enumerate() {
        if let Some(entry) = entry {
            let line = &mut lines[i + 2];
            line.push(if browser.selected() == Some(*entry) { b"> " } else { b"  " });
            line.push(if entry.directory { b"DIR " } else { b"FILE " });
            line.push(entry.name.as_bytes());
        }
    }
    if filtering&&status==ListingStatus::Ready{
        lines[5].push(b"MATCHES ");lines[5].number(total);lines[5].push(b" UP CANCEL");
    }else{lines[5].push(preview);}
    lines[6].push(if filtering { b"TAB OK BS DEL DN CLEAR" }
        else if status == ListingStatus::Unavailable { b"R RETRY V CLOSE" }
        else if !has_entries { b"R REFRESH V CLOSE" }
        else if preview==b"BOOKMARK FILTERED" { b"Q BOOKMARK REVIEW" }
        else if total == 0 { b"X RESET FILTERS" }
        else { layout::LISTING_ACTIONS });
    lines
}

/// Overlong input is not an accepted shorter search. Suppress all
/// selectable rows and the Done control until explicit recovery/cancel.
pub fn rejected_filter_fields(browser:&Browser)->[Field;FIELD_ROWS.len()]{
    let mut rows=[Field::new();FIELD_ROWS.len()];
    rows[0].push(b"FIND REJECTED");
    rows[1].push(b"FIND ");rows[1].push(browser.query());
    rows[2].push(b"MAX 15 CHARACTERS");
    rows[3].push(b"NO RESULTS ACCEPTED");
    rows[5].push(b"DN CLEAR DRAFT");
    rows[6].push(b"BS RECOVER UP CANCEL");
    rows
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page { Listing, Bookmark, Shortlist, ShortlistBatch(ShortlistPlan), ShortlistOrder(ShortlistOrderPlan), ShortlistHelp, BookmarkRules, ShortlistRules, SavedViews, SavedViewPreview, SavedViewOptions, SavedViewRecovery, SavedViewUpdateRules, SavedViewCurrent, SavedViewName, SavedViewChange { clear: bool, done: bool }, SavedViewImpact, SavedViewCriteria, SavedViewRuleDetail(bool,bool), SavedViewShown, SavedViewHidden, Overview, ViewChoices(u8), JumpResult, ExtensionGroups, ListingChanges, ListingChangeSummary, Details, Help, HelpKeys, HelpTools, Reader, ReaderInfo, ReaderLines, ReaderLineFilter(u8,Option<(usize,LineFilter)>), ReaderLineList(usize,LineFilter), ReaderLineRange(usize,LineFilter), ReaderHelp, ReaderMore, ReaderJump, ReaderTrail(usize), ReaderSearch, ReaderSearchRules(u8), ReaderMatches, ReaderMatchRange, ReaderRange, ReaderRangePreview(RangeEncoding,usize,RangeSource), ReaderChecksum{range:bool,from_range:bool}, ReaderPreviewChecksum(RangeEncoding,usize,RangeSource), ReaderCompare, ReaderCompareInfo, ReaderCompareChecksum, ReaderCompareReplace, ReaderCompareClear, ReaderCompareRun, ReaderCompareHelp, ReaderCompareMore, ReaderInspect, ReaderInspectDetail, ReaderInspectOccurrences, ReaderInspectMark, ReaderInspectRun, ReaderInspectFilter, ReaderInspectFilterMore, ReaderInspectTotals, ReaderInspectPercent, ReaderInspectHelp }
impl Page {
    pub fn is_reader(self) -> bool {
        matches!(self, Self::Reader | Self::ReaderInfo | Self::ReaderHelp | Self::ReaderMore) || self.is_reader_tool() || self.is_reader_compare() || self.is_reader_inspect()
    }
    pub fn is_reader_inspect(self) -> bool {
        matches!(self, Self::ReaderInspect | Self::ReaderInspectDetail | Self::ReaderInspectOccurrences | Self::ReaderInspectMark | Self::ReaderInspectRun | Self::ReaderInspectFilter | Self::ReaderInspectFilterMore | Self::ReaderInspectTotals | Self::ReaderInspectPercent | Self::ReaderInspectHelp)
    }
    pub fn is_reader_compare(self) -> bool {
        matches!(self, Self::ReaderCompare | Self::ReaderCompareInfo | Self::ReaderCompareChecksum | Self::ReaderCompareReplace | Self::ReaderCompareClear | Self::ReaderCompareRun | Self::ReaderCompareHelp | Self::ReaderCompareMore)
    }
    pub fn is_reader_tool(self) -> bool {
        matches!(self, Self::ReaderLines | Self::ReaderLineFilter(..) | Self::ReaderLineList(..) | Self::ReaderLineRange(..) | Self::ReaderJump | Self::ReaderTrail(_) | Self::ReaderSearch | Self::ReaderSearchRules(_) | Self::ReaderMatches | Self::ReaderMatchRange | Self::ReaderRange | Self::ReaderRangePreview(..) | Self::ReaderChecksum{..} | Self::ReaderPreviewChecksum(..))
    }
}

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
        let labels: [&[u8]; 7] = match page {
            Page::HelpTools => [b"FILES LISTING TOOLS", b"A LISTING OVERVIEW", b"T JUMP TO RESULT",
                b"Z EXTENSION GROUPS", b"Y LISTING CHANGES", b"W SAVED VIEWS", b"H PAGE 1 TAB BACK"],
            Page::HelpKeys => [b"FILES HELP 2/2", b"B MARK J GO Q REVIEW", b"G FIRST E LAST", b"N NEXT P PREV PAGE",
                b"I DETAILS O READER", b"M SAVE L SHORTLIST", b"X TOOLS H PAGE 1"],
            _ => [b"FILES HELP 1/2", b"1 ALL 2 FILES 3 DIRS", b"F FIND K MATCH MODE", b"X RESET FILTERS",
                b"UP CANCELS FIND EDIT", b"S SORT R REFRESH", b"H PAGE 2 TAB BACK"],
        };
        for (row, label) in rows.iter_mut().zip(labels) { row.push(label); }
        rows
    }
}

pub fn overview_fields(browser: &Browser, status: ListingStatus) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(if status==ListingStatus::Ready{b"FILES OVERVIEW  F RULE"}else{b"FILES OVERVIEW"});
    if status == ListingStatus::Unavailable {
        rows[1].push(b"LIST UNAVAILABLE");
    } else {
        let labels: [&[u8]; 4] = [b"ALL FILES ", b"ALL FOLDERS ", b"MATCHED FILES ", b"MATCHED FOLDERS "];
        for ((row, label), count) in rows[1..5].iter_mut().zip(labels).zip(browser.overview_counts()) {
            row.push(label);
            row.number(count);
        }
        rows[5].push(if browser.can_return_listing(){b"N NUM R REFRESH KEYS"}else{b"N NUM KEY"});
    }
    rows[6].push(if status==ListingStatus::Ready{
        if browser.can_return_listing(){b"S SORT U UNDO   BACK"}else{b"S SORT R REFRESH BACK"}
    }else{b"       R REFRESH BACK"});
    rows
}

/// Same bounded three-row review for order and filter choices. The
/// current filter or order is marked, and alternate ranks never apply.
pub fn view_choice(page:u8,row:usize)->Option<ViewChoice>{
    use ViewChoice::*;
    let choices=match page{
        0=>[Order(crate::files_browser::Order::Source),Order(crate::files_browser::Order::NamesAscending),Order(crate::files_browser::Order::NamesDescending)],
        1=>[Order(crate::files_browser::Order::DirectoriesFirst),Order(crate::files_browser::Order::ExtensionAscending),Order(crate::files_browser::Order::NaturalAscending)],
        2=>[Order(crate::files_browser::Order::NaturalDescending),Order(crate::files_browser::Order::FoldedAscending),Order(crate::files_browser::Order::FoldedDescending)],
        3=>[Scope(crate::files_browser::Scope::All),Scope(crate::files_browser::Scope::Files),Scope(crate::files_browser::Scope::Folders)],
        4=>[Matching(NameMatch::Contains),Matching(NameMatch::Prefix),Matching(NameMatch::Suffix)],
        5=>[Matching(NameMatch::Exact),ClearQuery,ClearFilters],
        _=>return None,
    };
    choices.get(row).copied()
}

#[cfg(test)]
pub fn sort_choice(page:u8,row:usize)->Option<Order>{
    match view_choice(page,row)?{ViewChoice::Order(order)=>Some(order),_=>None}
}
fn choice_active(browser:&Browser,choice:ViewChoice)->bool{
    match choice{
        ViewChoice::Order(order)=>browser.order()==order,
        ViewChoice::Scope(scope)=>browser.scope()==scope,
        ViewChoice::Matching(matching)=>browser.matching()==matching,
        ViewChoice::ClearQuery=>browser.query().is_empty(),
        ViewChoice::ClearFilters=>browser.query().is_empty()&&browser.extension_filter().is_none()
            &&browser.scope()==Scope::All&&browser.matching()==NameMatch::Contains,
    }
}

fn scope_name(scope:Scope)->&'static[u8]{
    match scope{Scope::All=>b"ALL",Scope::Files=>b"FILES",Scope::Folders=>b"DIRS"}
}
fn short_order_name(order:Order)->&'static[u8]{
    match order{
        Order::Source=>b"DISK",Order::NamesAscending=>b"NAME A-Z",Order::NamesDescending=>b"NAME Z-A",
        Order::DirectoriesFirst=>b"DIRS FIRST",Order::ExtensionAscending=>b"EXT A-Z",
        Order::NaturalAscending=>b"NATURAL",Order::NaturalDescending=>b"NUM DESC",
        Order::FoldedAscending=>b"FOLD A-Z",Order::FoldedDescending=>b"FOLD Z-A",
    }
}

pub fn sort_mode_fields(browser:&Browser,status:ListingStatus,page:u8)->[Field;FIELD_ROWS.len()]{
    let mut rows=[Field::new();FIELD_ROWS.len()];
    rows[0].push(match page{0=>b"FILES SORT 1/3",1=>b"FILES SORT 2/3",2=>b"FILES SORT 3/3",
        3=>b"FILES FILTER 1/3",4=>b"FILES FILTER 2/3",5=>b"FILES FILTER 3/3",_=>b"FILES VIEW ERROR"});
    if status==ListingStatus::Ready&&page<6{
        rows[1].push(b"NOW ");
        if page<3{rows[1].push(short_order_name(browser.order()));}
        else if page==3{rows[1].push(scope_name(browser.scope()));}
        else{rows[1].push(extra_fields::match_label(browser.matching()));}
        let labels:[&[u8];3]=match page{
            0=>[b"A DISK ORDER",b"B NAME A-Z",b"C NAME Z-A"],
            1=>[b"A FOLDERS",b"B EXTENSION",b"C NATURAL"],
            2=>[b"A NUM DESC",b"B CASELESS A-Z",b"C CASELESS Z-A"],
            3=>[b"A ALL ENTRIES",b"B FILES ONLY",b"C FOLDERS ONLY"],
            4=>[b"A CONTAINS",b"B PREFIX",b"C SUFFIX"],
            _=>[b"A EXACT",b"B CLEAR QUERY",b"C RESET RULES"],
        };
        for (i,label) in labels.into_iter().enumerate(){
            let choice=view_choice(page,i).unwrap();
            rows[i+2].push(if choice_active(browser,choice){b"> "}else{b"  "});
            rows[i+2].push(label);
            let (rank,count)=browser.preview_view_choice(choice);
            rows[i+2].push(b" ");rows[i+2].number(rank);
            rows[i+2].push(b"/");rows[i+2].number(count);
        }
        rows[5].push(if page<3{b"A-C APPLY RANK/COUNT"}else{b"0 PICKS FIRST IF ANY"});
    }else{rows[1].push(b"LIST UNAVAILABLE");rows[5].push(b"R REFRESH KEY");}
    rows[6].push(if page==2||page==5{b"P FIRST         BACK"}else{b"P MORE          BACK"});
    rows
}

pub fn jump_result_fields(browser: &Browser, status: ListingStatus, feedback: &[u8])
    -> [Field; FIELD_ROWS.len()]
{
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(b"JUMP TO FILES RESULT");
    if status == ListingStatus::Unavailable {
        rows[1].push(b"LIST UNAVAILABLE");
    } else {
        rows[1].push(b"RESULTS ");
        rows[1].number(browser.stats().1);
        rows[2].push(b"ROW ");
        rows[2].push(browser.result_jump_input());
        rows[3].push(if browser.result_jump_rejected(){b"MAX 2 USE BACKSPACE"}else{b"ACTIVE SORT AND FILTER"});
        if let Ok(entry)=browser.result_jump_target(){
            rows[4].push(if entry.directory{b"DIR "}else{b"FILE "});
            rows[4].push(entry.name.as_bytes());
        }else{rows[4].push(b"NO TARGET");}
    }
    rows[5].push(if status==ListingStatus::Ready&&feedback.iter().all(|&b|b==b' '){b"H FIRST E LAST"}else{feedback});
    rows[6].push(if browser.result_jump_rejected(){b"BS RECOVER TAB BACK"}else{b"ENTER JUMP TAB BACK"});
    rows
}

pub fn extension_group_fields(browser: &Browser, status: ListingStatus, index: usize) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(b"FILE EXTENSION GROUPS");
    let mut select_hint = b"R LIST          BACK".as_slice();
    if status == ListingStatus::Unavailable {
        rows[1].push(b"LIST UNAVAILABLE");
    } else if let (total, Some(group)) = browser.extension_group(index) {
        rows[1].push(b"GROUP ");
        rows[1].number(index.min(total - 1) + 1);
        rows[1].push(b"/");
        rows[1].number(total);
        let ext = filename_extension(&group.first);
        rows[2].push(b"EXT ");
        rows[2].push(if ext.is_empty() { b"NONE" } else { ext });
        let in_listing = browser.group_is_in_listing(&group);
        select_hint=if in_listing{b"SELECT NEXT     BACK"}else{b"FILTER NEXT     BACK"};
        let active = in_listing && browser.extension_filter().is_some();
        rows[3].push(if active { b"ACTIVE FILTER FILES " } else { b"FILES IN GROUP " });
        rows[3].number(group.count);
        rows[4].push(b"FIRST ");
        rows[4].push(group.first.name.as_bytes());
    } else {
        rows[1].push(b"NO FILES IN THIS VIEW");
    }
    rows[5].push(b"F ONLY C CLR S SORT");
    rows[6].push(select_hint);
    rows
}

pub fn listing_change_fields(browser: &Browser, status: ListingStatus, index: usize) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(b"FILES LISTING CHANGES");
    if status == ListingStatus::Unavailable {
        rows[1].push(b"LIST UNAVAILABLE");
    } else {
        match browser.listing_changes(index) {
            None => rows[1].push(b"NO SAVED BASELINE"),
            Some((_, None)) => rows[1].push(b"NO LISTING CHANGES"),
            Some((total, Some(_))) if index>=total=>{
                rows[1].push(b"PREVIOUS CHANGE GONE");
                rows[2].push(b"UP DOWN SELECT CHANGE");
                rows[4].push(b"NO CURRENT TARGET");
            }
            Some((total, Some(change))) => {
                rows[1].push(b"CHANGE ");
                rows[1].number(index.min(total - 1) + 1);
                rows[1].push(b"/");
                rows[1].number(total);
                let (label, entry): (&[u8], _) = match change {
                    ListingChange::Added(entry) => (b"ADDED", entry),
                    ListingChange::Removed(entry) => (b"REMOVED", entry),
                    ListingChange::Retyped(entry) => (b"TYPE CHANGED", entry),
                };
                rows[2].push(label);
                rows[2].push(if entry.directory { b" FOLDER" } else { b" FILE" });
                rows[3].push(entry.name.as_bytes());
                rows[4].push(match change {
                    ListingChange::Removed(_) => b"REMOVED NO TARGET".as_slice(),
                    _ => match browser.entry_blocks(entry) {
                        Some(blocks) if blocks.any() => b"FILTERED P REVEAL",
                        Some(_) => b"VISIBLE ENTER SELECT",
                        None => b"NO CURRENT TARGET",
                    }
                });
            }
        }
    }
    if rows[4].bytes() == b" " { rows[4].push(b"NAMES AND TYPES ONLY"); }
    rows[5].push(b"UP DOWN R REF I INFO");
    rows[6].push(if status==ListingStatus::Ready&&browser.listing_changes(0).is_some_and(|(count,_)|count>0){b"PREV   NEXT     BACK"}else{b"R LIST I INFO   BACK"});
    rows
}

pub fn listing_change_summary_fields(browser:&Browser,status:ListingStatus)->[Field;FIELD_ROWS.len()] {
    let mut rows=[Field::new();FIELD_ROWS.len()];
    rows[0].push(b"LISTING CHANGE SUMMARY");
    if status==ListingStatus::Unavailable {
        rows[1].push(b"LIST UNAVAILABLE");
    } else if let Some([old,live,added,removed,retyped])=browser.listing_change_summary() {
        rows[1].push(b"BASE ");rows[1].number(old);rows[1].push(b" LIVE ");rows[1].number(live);
        for (i,label,count) in [(2,b"ADDED ".as_slice(),added),(3,b"REMOVED ",removed),(4,b"TYPE CHANGED ",retyped)] {
            rows[i].push(label);rows[i].number(count);
        }
        rows[5].push(b"A ADD R REMOVE T TYPE");
    } else { rows[1].push(b"NO SAVED BASELINE"); }
    rows[6].push(b"                BACK");
    rows
}

pub fn bookmark_fields(browser:&Browser,status:ListingStatus,preview:&[u8])->[Field; FIELD_ROWS.len()] {
    let mut lines=[Field::new();FIELD_ROWS.len()];
    lines[0].push(b"FILES BOOKMARK");
    if let Some(entry)=browser.marked() {
        lines[1].push(entry.name.as_bytes());
        lines[2].push(if entry.directory { b"TYPE FOLDER" } else { b"TYPE FILE" });
        lines[3].push(if status==ListingStatus::Unavailable { b"LIST UNAVAILABLE" }
            else if !browser.mark_present() { b"BOOKMARK NOT PRESENT" }
            else if browser.mark_visible() { b"BOOKMARK VISIBLE" }
            else { b"BOOKMARK HIDDEN" });
        lines[4].push(b"I RULES U CLEAR R");
    } else { lines[1].push(b"NO BOOKMARK"); }
    lines[5].push(preview);
    lines[6].push(if status==ListingStatus::Unavailable { b"R RETRY         BACK" }
        else if !browser.mark_present(){b"R LIST          BACK"}
        else { b"GO ENT F SHOW   BACK" });
    lines
}

pub fn shortlist_fields(browser: &Browser, status: ListingStatus, preview: &[u8])
    -> [Field; FIELD_ROWS.len()] {
    use crate::files_browser::SHORTLIST_LIMIT;
    let mut lines = [Field::new(); FIELD_ROWS.len()];
    let (entries, selected, count) = browser.shortlist();
    lines[0].push(b"FILES SHORTLIST");
    lines[1].number(count);
    lines[1].push(b" OF ");
    lines[1].number(SHORTLIST_LIMIT);
    lines[1].push(b" SAVED");
    if status == ListingStatus::Ready && count != 0 {
        lines[1].push(if browser.shortlist_visible() { b" VISIBLE" } else { b" HIDDEN" });
    }
    if status == ListingStatus::Unavailable {
        lines[2].push(b"LIST UNAVAILABLE");
    } else if count == 0 {
        lines[2].push(b"SHORTLIST EMPTY");
        lines[3].push(b"USE M IN FILES");
    }
    for (i, entry) in entries.iter().enumerate() {
        if let Some(entry) = entry {
            let line = &mut lines[i + 2];
            line.push(if selected == i { b"> " } else { b"  " });
            line.push(if entry.directory { b"DIR " } else { b"FILE " });
            line.push(entry.name.as_bytes());
        }
    }
    lines[5].push(if preview.iter().all(|b| *b == b' ') {
        if browser.can_undo_shortlist() { b"Z UNDO O ORDER H HELP" } else { b"O ORDER I RULES H HELP" }
    } else if browser.can_undo_shortlist() && preview==b"SHORTLIST REMOVED" { b"REMOVED Z UNDO" }
    else if browser.can_undo_shortlist() && preview==b"MOVED TO FIRST" { b"MOVED FIRST Z UNDO" }
    else if browser.can_undo_shortlist() && preview==b"VISIBLE ITEMS ADDED" {b"ADDED ALL Z UNDO"}
    else if browser.can_undo_shortlist() && preview==b"SHORTLIST REORDERED" {b"REORDERED Z UNDO"} else { preview });
    lines[6].push(if status == ListingStatus::Unavailable { b"R RETRY         BACK" }
        else { b"A ADD  ENTER GO BACK" });
    lines
}

/// A dedicated read-only help page avoids packing the shortlist controls
/// around the status and complete saved names.
pub fn shortlist_help_fields()->[Field;FIELD_ROWS.len()]{
    let mut lines=[Field::new();FIELD_ROWS.len()];
    for (line,text) in lines.iter_mut().zip([
        b"FILES SHORTLIST HELP".as_slice(),
        b"A ADD VISIBLE O ORDER",b"ENTER GO F SHOW",b"P FIRST U REMOVE",
        b"I RULES Z UNDO",b"G FIRST E LAST R LIST",b"TAB             BACK"]){
        line.push(text);
    }
    lines
}

pub fn shortlist_order_fields(plan:ShortlistOrderPlan)->[Field;FIELD_ROWS.len()]{
    let mut lines=[Field::new();FIELD_ROWS.len()];
    let (from,to)=plan.positions();
    lines[0].push(b"SHORTLIST ORDER?");
    lines[1].push(b"MOVE ");lines[1].number(from+1);lines[1].push(b" TO ");lines[1].number(to+1);
    for (i,(line,entry)) in lines[2..5].iter_mut().zip(plan.proposed()).enumerate(){
        if let Some(entry)=entry{
            line.push(if i==to{b"> "}else{b"  "});
            line.push(if entry.directory{b"DIR "}else{b"FILE "});line.push(entry.name.as_bytes());
        }
    }
    lines[5].push(if plan.applicable(){b"REVIEW ONLY P PREV"}else{b"NO ORDER CHANGE"});
    lines[6].push(if plan.applicable(){b"APPLY  N NEXT   BACK"}else{b"       N NEXT   BACK"});
    lines
}

/// All names are complete; overflow is an explicit no-op, not a partial plan.
pub fn shortlist_batch_fields(plan:ShortlistPlan,status:ListingStatus)->[Field;FIELD_ROWS.len()]{
    let mut lines=[Field::new();FIELD_ROWS.len()];
    lines[0].push(b"ADD VISIBLE ITEMS?");
    lines[1].push(b"ADD ");lines[1].number(plan.missing);
    lines[1].push(b" FREE ");lines[1].number(plan.free);
    if status!=ListingStatus::Ready{
        lines[2].push(b"LIST UNAVAILABLE");
    }else if plan.missing==0{
        lines[2].push(b"NOTHING TO ADD");
    }else if !plan.applicable(){
        lines[2].push(b"TOO MANY ITEMS");
        lines[3].push(b"FILTER TO FEWER ITEMS");
    }else{
        for (line,entry) in lines[2..5].iter_mut().zip(plan.additions.into_iter().flatten()){
            line.push(if entry.directory{b"DIR "}else{b"FILE "});line.push(entry.name.as_bytes());
        }
        lines[5].push(b"NO FILES WILL CHANGE");
    }
    lines[6].push(if status==ListingStatus::Ready&&plan.applicable(){b"ADD ENT         BACK"}else{b"TAB             BACK"});
    lines
}

/// The same read-only rule review for a bookmark or focused shortlist row.
pub fn entry_rule_fields(browser: &Browser, status: ListingStatus, bookmark: bool, preview: &[u8])
    -> [Field; FIELD_ROWS.len()] {
    let mut lines = [Field::new(); FIELD_ROWS.len()];
    lines[0].push(if bookmark { b"BOOKMARK VIEW RULES" } else { b"SHORTLIST VIEW RULES" });
    let entry = if bookmark { browser.marked() } else { browser.focused_shortlist_entry() };
    if let Some(entry) = entry {
        lines[1].push(entry.name.as_bytes());
        if status == ListingStatus::Ready {
            if let Some(blocks) = browser.entry_blocks(entry) {
                lines[2].push(if blocks.scope { b"SCOPE BLOCKS" } else { b"SCOPE PASSES" });
                lines[3].push(if blocks.extension { b"EXTENSION BLOCKS" } else { b"EXTENSION PASSES" });
                lines[4].push(if blocks.query { b"NAME RULE BLOCKS" } else { b"NAME RULE PASSES" });
                lines[5].push(if blocks.any() { b"P MINIMAL REVEAL" } else { b"P SELECT VISIBLE" });
            } else { lines[2].push(b"ITEM NOT PRESENT"); }
        } else { lines[2].push(b"LIST UNAVAILABLE"); }
    } else { lines[1].push(b"NO SAVED ITEM"); }
    if !preview.iter().all(|b| *b == b' ') {
        lines[5] = Field::new();
        lines[5].push(preview);
    }
    lines[6].push(if status==ListingStatus::Unavailable{b"R RETRY         BACK"}
        else if entry.is_some_and(|item|browser.entry_blocks(item).is_some()){b"P SHOW R LIST   BACK"}
        else{b"R LIST          BACK"});
    lines
}

pub fn saved_view_fields(browser: &Browser, status: ListingStatus, preview: &[u8])
    -> [Field; FIELD_ROWS.len()] {
    use crate::files_browser::Match;
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    let (slots, selected) = browser.views();
    rows[0].push(b"FILES SAVED VIEWS");
    for (i, slot) in slots.iter().enumerate() {
        rows[i + 1].push(if i == selected { b"> " } else { b"  " });
        rows[i + 1].number(i + 1);
        let label = browser.view_label(i);
        rows[i + 1].push(if slot.is_none() { b" EMPTY" }
            else if label.bytes().is_empty() { b" SAVED" } else { b" " });
        if slot.is_some() { rows[i + 1].push(label.bytes()); }
    }
    if status == ListingStatus::Unavailable {
        rows[3].push(b"LIST UNAVAILABLE");
    } else if let Some(view) = slots[selected] {
        rows[3].push(match view.scope { Scope::All => b"ALL ", Scope::Files => b"FILES ", Scope::Folders => b"DIRS " });
        rows[3].push(match view.order { Order::Source => b"DISK ", Order::NamesAscending => b"A-Z ",
            Order::NamesDescending => b"Z-A ", Order::DirectoriesFirst => b"DIRS ", Order::ExtensionAscending => b"EXT ", Order::NaturalAscending=>b"NUM ",Order::NaturalDescending=>b"REV ",Order::FoldedAscending=>b"CA-Z ",Order::FoldedDescending=>b"CZ-A " });
        rows[3].push(match view.matching { Match::Contains => b"CONTAINS", Match::Prefix => b"PREFIX",
            Match::Suffix => b"SUFFIX", Match::Exact => b"EXACT" });
        if view.extension_filter().is_some() { rows[3].push(b" +EXT"); }
        rows[4].push(b"FIND ");
        rows[4].push(if view.query().is_empty() { b"ANY NAME" } else { view.query() });
    } else {
        rows[3].push(b"WHILE BROWSER IS OPEN");
        rows[4].push(b"SAVE THE CURRENT VIEW");
    }
    rows[5].push(if preview.iter().all(|b| *b == b' ') {
        if slots[selected].is_some(){b"S UPDATE O OPTIONS"}else{b"S SAVE O OPTIONS"}
    } else { preview });
    rows[6].push(if status==ListingStatus::Unavailable{b"R RETRY         BACK"}
        else{b"NEXT   P VIEW   BACK"});
    rows
}

pub fn saved_view_options_fields(browser: &Browser) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(b"SAVED VIEW OPTIONS");
    append_saved_view_slot(&mut rows[1], browser);
    rows[2].push(b"C CURRENT VIEW");
    rows[3].push(b"K COPY TO EMPTY SLOT");
    rows[4].push(b"N NAME VIEW");
    rows[5].push(b"U CLEAR R RECOVERY");
    rows[6].push(b"X SWAP TAB BACK");
    rows
}

pub fn saved_view_recovery_fields(browser: &Browser, status: ListingStatus, result: &[u8]) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(b"VIEW RECOVERY");
    rows[1].push(if status != ListingStatus::Ready { b"LIST UNAVAILABLE" }
        else if browser.can_return_listing() { b"J RETURN LAST LIST" } else { b"NO PREVIOUS VIEW" });
    if browser.restorable_swap() {
        rows[2].push(b"U UNDO SLOT SWAP");
    } else if let Some(slot) = browser.restorable_slot() {
        rows[2].push(b"U RESTORE SLOT ");
        rows[2].number(slot + 1);
    } else { rows[2].push(b"NO SLOT TO RESTORE"); }
    rows[3].push(if browser.restorable_swap() { b"NO VIEW WILL APPLY" } else if browser.restorable_empty() { b"SLOT WILL BE EMPTY" } else { b"SLOT RESTORE NOT APPLY" });
    rows[4].push(b"SESSION ONLY");
    rows[5].push(result);
    rows[6].push(b"TAB BACK");
    rows
}

pub fn saved_view_current_fields(browser: &Browser, status: ListingStatus) -> [Field; FIELD_ROWS.len()] {
    use crate::files_browser::Match;
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    let view = browser.current_view();
    rows[0].push(b"CURRENT FILES VIEW");
    rows[1].push(if status == ListingStatus::Ready { b"MATCHES " } else { b"LIST UNAVAILABLE" });
    if status == ListingStatus::Ready { rows[1].number(browser.matched_count()); }
    rows[2].push(match view.scope { Scope::All => b"ALL ", Scope::Files => b"FILES ", Scope::Folders => b"DIRS " });
    rows[2].push(match view.order {
        Order::Source => b"DISK", Order::NamesAscending => b"A-Z", Order::NamesDescending => b"Z-A",
        Order::DirectoriesFirst => b"DIRS FIRST", Order::ExtensionAscending => b"EXT SORT", Order::NaturalAscending=>b"NATURAL SORT",Order::NaturalDescending=>b"NATURAL DESC",Order::FoldedAscending=>b"CASELESS A-Z",Order::FoldedDescending=>b"CASELESS Z-A",
    });
    rows[3].push(match view.matching { Match::Contains => b"CONTAINS", Match::Prefix => b"PREFIX",
        Match::Suffix => b"SUFFIX", Match::Exact => b"EXACT" });
    rows[4].push(b"FIND ");
    rows[4].push(if view.query().is_empty() { b"ANY NAME" } else { view.query() });
    rows[5].push(b"EXT ");
    rows[5].push(match view.extension_filter() { None => b"ANY", Some(ext) if ext.is_empty() => b"NONE", Some(ext) => ext });
    rows[6].push(b"TAB BACK");
    rows
}

pub fn saved_view_preview_fields(browser: &Browser, status: ListingStatus) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    let (slots, index) = browser.views();
    rows[0].push(b"SAVED VIEW PREVIEW");
    rows[1].push(b"SLOT ");
    rows[1].number(index + 1);
    rows[6].push(b"                BACK");
    if status != ListingStatus::Ready {
        rows[2].push(b"LIST UNAVAILABLE");
        return rows;
    }
    let Some(view) = slots[index] else {
        rows[2].push(b"EMPTY VIEW SLOT");
        return rows;
    };
    let Some((count, selected, retained)) = browser.preview_view() else { return rows; };
    rows[1].push(b" MATCHES ");
    rows[1].number(count);
    rows[2].push(b"FIND ");
    rows[2].push(if view.query().is_empty() { b"ANY NAME" } else { view.query() });
    rows[3].push(b"EXT ");
    rows[3].push(match view.extension_filter() {
        None => b"ANY",
        Some(ext) if ext.is_empty() => b"NONE",
        Some(ext) => ext,
    });
    if let Some(entry) = selected {
        rows[4].push(if retained { b"KEEPS SAVED SELECTION" } else { b"USES FIRST MATCH" });
        rows[5].push(entry.name.as_bytes());
    } else {
        rows[4].push(b"NO MATCHING ENTRIES");
    }
    rows[6] = Field::new();
    rows[6].push(b"APPLY  I COMP   BACK");
    rows
}

pub fn saved_view_change_fields(browser: &Browser, status: ListingStatus, clear: bool, done: bool) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    let (_, slot) = browser.views();
    rows[0].push(match (clear, done) {
        (true, false) => b"CONFIRM VIEW CLEAR",
        (false, false) => b"CONFIRM VIEW UPDATE",
        (true, true) => b"VIEW CLEARED",
        (false, true) => b"VIEW UPDATED",
    });
    append_saved_view_slot(&mut rows[1], browser);
    let blocked=!clear&&!done&&status==ListingStatus::Unavailable;
    rows[2].push(if blocked{b"LIST UNAVAILABLE"}else if clear { b"NO FILES DELETED" } else { b"USE CURRENT FILTERS" });
    if !done { rows[3].push(if clear { b"SLOT NAME ALSO CLEARS" } else { b"SLOT NAME STAYS" }); }
    if !clear && !done && !blocked { rows[4].push(b"I REVIEW RULE CHANGES"); }
    rows[6].push(if done{b"R RECOV         BACK"}
        else if blocked{b"                BACK"}
        else if clear{b"YES ENT         BACK"}
        else{b"YES ENT I RULES BACK"});
    rows
}

pub fn saved_view_name_fields(draft: ViewLabel) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(b"NAME SAVED VIEW");
    rows[1].push(b"NAME ");
    rows[1].push(draft.bytes());
    rows[2].push(b"UP TO 12 CHARACTERS");
    rows[3].push(b"EMPTY CLEARS THE NAME");
    rows[4].push(b"O R U RESTORES NAME");
    rows[6].push(b"ENTER NAME TAB CANCEL");
    rows
}

pub fn saved_view_impact_fields(browser: &Browser, status: ListingStatus) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(b"FILES VIEW IMPACT");
    rows[6].push(b"                BACK");
    if status != ListingStatus::Ready {
        rows[1].push(b"LIST UNAVAILABLE");
    } else if let Some(counts) = browser.view_impact() {
        for (i, label) in [b"CURRENT MATCHES " as &[u8], b"SAVED MATCHES ", b"WOULD SHOW ", b"WOULD HIDE "].iter().enumerate() {
            rows[i + 1].push(label);
            rows[i + 1].number(counts[i]);
        }
        append_saved_view_slot(&mut rows[5], browser);
        if rows[5].bytes().len()+8<=WIDTH{rows[5].push(b" C RULES");}
        rows[6] = Field::new();
        rows[6].push(b"S SHOW H HIDE   BACK");
    } else { rows[1].push(b"EMPTY VIEW SLOT"); }
    rows
}

/// Compare the preset's rules, independently of membership in the listing.
pub fn saved_view_criteria_fields(browser: &Browser) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(b"VIEW RULE DIFFERENCES");
    rows[6].push(b"D RULES L LIST  BACK");
    let (slots, slot) = browser.views();
    let Some(saved) = slots[slot] else {
        rows[1].push(b"EMPTY VIEW SLOT");
        return rows;
    };
    let current = browser.current_view();
    append_saved_view_slot(&mut rows[1], browser);
    for (row, (label, differs)) in rows[2..6].iter_mut().zip([
        (b"NAME FILTER " as &[u8], current.query() != saved.query()),
        (b"MATCH RULE ", current.matching != saved.matching),
        (b"EXT FILTER ", current.extension_filter() != saved.extension_filter()),
        (b"SCOPE SORT ", current.scope != saved.scope || current.order != saved.order),
    ]) {
        row.push(label);
        row.push(if differs { b"DIFFERS" } else { b"SAME" });
    }
    rows
}

pub fn saved_view_update_rules_fields(browser: &Browser) -> [Field; FIELD_ROWS.len()] {
    let mut rows = saved_view_criteria_fields(browser);
    rows[0] = Field::new();
    rows[0].push(b"UPDATE RULE CHANGES");
    rows[6] = Field::new();
    rows[6].push(b"D RULES         BACK");
    rows
}

/// Exact values for the previously combined scope/sort and match-rule
/// comparisons. These are bounded labels, not a new preset or apply action.
pub fn saved_view_rule_detail_fields(browser:&Browser,updating:bool,filters:bool)->[Field;FIELD_ROWS.len()]{
    let mut rows=[Field::new();FIELD_ROWS.len()];
    rows[0].push(match(updating,filters){
        (true,true)=>b"UPDATE NAME AND EXT",(false,true)=>b"VIEW NAME AND EXT",
        (true,false)=>b"UPDATE ORDER AND SCOPE",(false,false)=>b"VIEW ORDER AND SCOPE",
    });
    rows[6].push(if filters{b"P ORDER         BACK"}else{b"P NAMES         BACK"});
    let (slots,slot)=browser.views();
    let Some(saved)=slots[slot]else{rows[1].push(b"EMPTY VIEW SLOT");return rows;};
    append_saved_view_slot(&mut rows[1],browser);
    for (i,view) in [browser.current_view(),saved].into_iter().enumerate(){
        let prefix:&[u8]=if i==0{b"NOW "}else{b"SAVED "};
        rows[2+i].push(prefix);
        if filters{
            rows[2+i].push(if view.query().is_empty(){b"ANY NAME"}else{view.query()});
            rows[4+i].push(if i==0{b"NOW EXT "}else{b"SVD EXT "});
            rows[4+i].push(match view.extension_filter(){
                None=>b"ANY",Some(ext) if ext.is_empty()=>b"NONE",Some(ext)=>ext,
            });
            continue;
        }
        rows[2+i].push(scope_name(view.scope));rows[2+i].push(b" ");
        rows[2+i].push(short_order_name(view.order));
        rows[4+i].push(prefix);
        rows[4+i].push(extra_fields::match_label(view.matching));
    }
    rows
}

fn append_saved_view_slot(field: &mut Field, browser: &Browser) {
    let (_, slot) = browser.views();
    field.push(b"SLOT ");
    field.number(slot + 1);
    let label = browser.view_label(slot);
    if !label.bytes().is_empty() {
        field.push(b" ");
        field.push(label.bytes());
    }
}

pub fn saved_view_entry_fields(browser: &Browser, status: ListingStatus, shown: bool, cursor: usize) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    rows[0].push(if shown { b"WOULD SHOW ENTRIES" } else { b"WOULD HIDE ENTRIES" });
    rows[6].push(b"                BACK");
    if status != ListingStatus::Ready {
        rows[1].push(b"LIST UNAVAILABLE");
    } else if let Some((count, entry)) = browser.view_impact_entry(shown, cursor) {
        if let Some(entry) = entry {
            rows[1].push(b"ENTRY ");
            rows[1].number(cursor.min(count - 1) + 1);
            rows[1].push(b" OF ");
            rows[1].number(count);
            rows[6]=Field::new();rows[6].push(b"PREV   NEXT     BACK");
            rows[2].push(entry.name.as_bytes());
            rows[3].push(if entry.directory { b"FOLDER" } else { b"FILE" });
        } else { rows[1].push(b"NO ENTRIES"); }
        append_saved_view_slot(&mut rows[4], browser);
        rows[5].push(if shown { b"H HIDE OR L LIST" } else { b"S SHOW OR L LIST" });
    } else { rows[1].push(b"EMPTY VIEW SLOT"); }
    rows
}

pub fn reader_fields(reader: &Reader, page: Page, entry: Option<Entry>, status: &[u8])
    -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    if page.is_reader_inspect() { return inspector_fields(reader, page, status); }
    if page.is_reader_compare() { return comparison_fields(reader, page, status); }
    if page.is_reader_tool() { return tool_fields(reader, page, status); }
    if matches!(page, Page::ReaderHelp | Page::ReaderMore) {
        let labels: [&[u8]; 7] = if page == Page::ReaderHelp {
            [b"READER HELP 1/2", b"UP DOWN SELECT ROW", b"N NEXT P PREV PAGE", b"G FIRST E LAST",
             b"X HEX S INSPECTOR", b"I INFO R RELOAD", b"H MORE          BACK"]
        } else {
            [b"READER HELP 2/2", b"F FIND C CLEAR QUERY", b"J/K MATCH A RESULTS",
             b"B MARK M JUMP U CLEAR", b"Y/Z TRAIL T COMPARE", b"L JUMP W FIND D RANGE",
             b"H FIRST         BACK"]
        };
        for (row, label) in rows.iter_mut().zip(labels) { row.push(label); }
        return rows;
    }
    let (spans, count) = reader.visible_rows();
    if page == Page::ReaderInfo {
        rows[0].push(b"READER INFO");
        if let Some(f) = entry { rows[1].push(f.name.as_bytes()); }
        rows[2].push(if reader.clipped() { b"FIRST " } else { b"SIZE " });
        rows[2].number(reader.bytes().len());
        rows[2].push(if reader.clipped() { b" BYTES ONLY" } else { b" BYTES" });
        rows[3].push(if reader.text_available() { b"TEXT AND HEX" } else { b"BINARY HEX ONLY" });
        rows[4].push(b"ROW ");
        rows[4].number(if count > 0 { reader.selected() + 1 } else { 0 });
        rows[4].push(b"/");
        rows[4].number(count);
        rows[5].push(b"BOOKMARK ");
        if let Some(offset) = reader.bookmark() { rows[5].push(b"BYTE "); rows[5].number(offset); }
        else { rows[5].push(b"NONE"); }
        rows[6].push(b"C CRC  L LINES  BACK");
        return rows;
    }
    rows[0].push(if reader.mode() == Mode::Text { b"READER TEXT" } else { b"READER HEX" });
    if reader.clipped() { rows[0].push(b" 128 MAX"); }
    else {
        while rows[0].len<16{rows[0].push(b" ");}
        rows[0].push(if reader.query_invalid(){b"BS FIX"}else if reader.editing(){b"TAB OK"}else{b"F FIND"});
    }
    if let Some(f) = entry { rows[1].push(f.name.as_bytes()); }
    if count == 0 { rows[2].push(b"EMPTY FILE"); }
    let start = reader.selected() / PAGE_ROWS * PAGE_ROWS;
    for (i, span) in spans.iter().copied().enumerate().take(count.saturating_sub(start).min(PAGE_ROWS)) {
        let row = &mut rows[i + 2];
        row.push(if start+i == reader.selected() { b"> " } else { b"  " });
        let content = &reader.bytes()[span.range()];
        if reader.mode() == Mode::Hex {
            row.number(span.start());
            row.push(b": ");
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            for (n, &b) in content.iter().enumerate() {
                if n > 0 { row.push(b" "); }
                row.push(&[HEX[(b >> 4) as usize], HEX[(b & 0x0f) as usize]]);
            }
        } else if content.is_empty() { row.push(b"(BLANK LINE)"); }
        else {
            for &b in content { row.push(&[if b == b'\t' { b' ' } else { b }]); }
        }
    }
    if reader.editing() {
        rows[5].push(b"FIND ");
        rows[5].push(reader.query());
        rows[6].push(if reader.query_invalid(){b"MAX 12 BS FIX UP BACK"}else{b"ENT OK BS DEL UP BACK"});
    } else {
        if status != b" " { rows[5].push(status); }
        else if !reader.query().is_empty() {
            rows[5].push(b"MATCHES ");
            rows[5].number(reader.matches());
            if let Some(hit) = reader.hit() {
                rows[5].push(b" AT BYTE ");
                rows[5].number(hit);
            }
        } else if count > 0 {
            rows[5].push(b"ROW ");
            rows[5].number(reader.selected() + 1);
            rows[5].push(b"/");
            rows[5].number(count);
        }
        rows[6].push(if !reader.text_available(){layout::READER_HEX_ONLY_LABEL}
            else if reader.mode()==Mode::Text{layout::READER_HEX_LABEL}else{layout::READER_TEXT_LABEL});
        rows[6].push(if reader.query().is_empty(){layout::READER_HELP_LABEL}else{layout::READER_RESULTS_LABEL});
        rows[6].push(layout::READER_BACK_LABEL);
    }
    rows
}

fn put_hex(row: &mut Field, b: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    row.push(&[HEX[(b >> 4) as usize], HEX[(b & 15) as usize]]);
}

#[derive(Clone,Copy)]
pub enum SearchChoice{Rule(MatchRule),Case(bool)}
/// Pointer choices and rendered labels use one exact table.
pub fn search_choices(page:u8)->[(SearchChoice,&'static [u8]);3]{
    match page{
        1=>[(SearchChoice::Rule(MatchRule::Suffix),b"WORD END"),(SearchChoice::Case(false),b"CASE FOLDED"),(SearchChoice::Case(true),b"CASE EXACT")],
        2=>[(SearchChoice::Rule(MatchRule::WholeLine),b"WHOLE LINE"),(SearchChoice::Rule(MatchRule::LineStart),b"LINE START"),(SearchChoice::Rule(MatchRule::LineEnd),b"LINE END")],
        _=>[(SearchChoice::Rule(MatchRule::Anywhere),b"ANYWHERE"),(SearchChoice::Rule(MatchRule::Word),b"WHOLE WORD"),(SearchChoice::Rule(MatchRule::Prefix),b"WORD START")],
    }
}

fn line_filter_name(filter:LineFilter)->&'static [u8]{
    use LineFilter::*;
    match filter{All=>b"ALL",Content=>b"CONTENT",Empty=>b"EMPTY",Lf=>b"LF",CrLf=>b"CRLF",NoBreak=>b"NO BREAK"}
}
pub fn line_filter_choices(group:u8)->[(LineFilter,u8,&'static [u8]);PAGE_ROWS] {
    use LineFilter::*;
    let choices=if group==0{[(All,b'a'),(Content,b'c'),(Empty,b'e')]}
        else{[(Lf,b'l'),(CrLf,b'r'),(NoBreak,b't')]};
    choices.map(|(filter,key)|(filter,key,line_filter_name(filter)))
}
fn tool_fields(reader: &Reader, page: Page, status: &[u8]) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    let t = &reader.tools;
    match page {
        Page::ReaderLines => {
            rows[0].push(b"READER TEXT LINES");
            if let Some(summary)=reader.line_summary(){
                rows[1].push(b"LINES ");rows[1].number(summary.lines);rows[1].push(b" ROWS ");rows[1].number(summary.display_rows);
                rows[2].push(b"LF ");rows[2].number(summary.lf);rows[2].push(b" CRLF ");rows[2].number(summary.crlf);
                rows[3].push(b"EMPTY ");rows[3].number(summary.empty);rows[3].push(b" TABS ");rows[3].number(summary.tabs);
                rows[4].push(b"LONGEST ");rows[4].number(summary.longest);rows[4].push(b"B F FILTER");
                rows[5].push(if summary.partial{b"CLIPPED TAIL PARTIAL"}else if reader.clipped(){b"CAPTURE CLIPPED"}else{b"CAPTURE COMPLETE"});
                rows[6].push(if summary.lines>0{b"L LIST G LONG   BACK"}else{b"                BACK"});
            }else{
                rows[1].push(b"BINARY HEX ONLY");
                rows[5].push(if reader.clipped(){b"CAPTURE CLIPPED"}else{b"CAPTURE COMPLETE"});
                rows[6].push(b"                BACK");
            }
        }
        Page::ReaderLineFilter(group,origin) => {
            rows[0].push(if group==0{b"LINE FILTER 1/2"}else{b"LINE FILTER 2/2"});
            if let Some((rank,filter))=origin{
                rows[1].push(b"FROM ");
                if let Some((index,_))=reader.filtered_line(filter,rank){
                    rows[1].push(b"LINE ");rows[1].number(index+1);
                }else{rows[1].push(b"NO LINE");}
            }else{rows[1].push(b"SELECT CAPTURED LINES");}
            for ((filter,key,label),row) in line_filter_choices(group).into_iter().zip(rows[2..5].iter_mut()){
                row.push(&[key.to_ascii_uppercase(),b' ']);row.push(label);row.push(b" ");row.number(reader.filtered_line_count(filter));
            }
            if let Some((_,filter))=origin{
                rows[5].push(b"ACTIVE ");rows[5].push(line_filter_name(filter));
                if reader.clipped(){rows[5].push(b" CLIP");}
            }else{rows[5].push(if reader.clipped(){b"CAPTURE CLIPPED"}else{b"PREVIEW ONLY"});}
            rows[6].push(if group==0{b"N NEXT          BACK"}else{b"P PREV          BACK"});
        }
        Page::ReaderLineList(cursor,filter) => {
            use crate::files_browser::reader::lines::Ending;
            rows[0].push(match filter{
                LineFilter::All=>b"LOGICAL LINES",LineFilter::Content=>b"CONTENT LINES",LineFilter::Empty=>b"EMPTY LINES",
                LineFilter::Lf=>b"LF LINES",LineFilter::CrLf=>b"CRLF LINES",LineFilter::NoBreak=>b"NO BREAK LINES",
            });
            let total=reader.filtered_line_count(filter);
            let current=if cursor<total{cursor+1}else{0};
            let can_mark=reader.filtered_line(filter,cursor).is_some_and(|(_,line)|line.bytes()!=0);
            rows[1].push(if filter==LineFilter::All{b"LINE "}else{b"MATCH "});rows[1].number(current);rows[1].push(b"/");rows[1].number(total);rows[1].push(b" BYTE/LEN");
            if current==0{rows[2].push(b"NO LINE SELECTED");}
            else{
                let start=cursor/PAGE_ROWS*PAGE_ROWS;
                for rank in start..(start+PAGE_ROWS).min(total){
                    if let Some((index,line))=reader.filtered_line(filter,rank){
                        let row=&mut rows[rank-start+2];
                        row.push(if rank==cursor{b"> "}else{b"  "});
                        row.number(index+1);row.push(b":");row.number(line.content.start());row.push(b"/");row.number(line.bytes());row.push(b" ");
                        row.push(match line.ending{Ending::Lf=>b"LF",Ending::CrLf=>b"CRLF",Ending::Final=>b"EOF",Ending::Clipped=>b"TAIL"});
                    }
                }
            }
            rows[5].push(if status!=b" "{status}else if reader.clipped(){b"CAPTURE CLIPPED"}else if current>0&&!can_mark{b"EMPTY LINE NO RANGE"}else if filter!=LineFilter::All{b"F FILTER C NEAR"}else{b"UP/DN N/P G/E C NEAR"});
            rows[6].push(if current==0{if reader.line_summary().is_some(){b"F FILTER        BACK"}else{b"                BACK"}}else if can_mark{b"GO ENT R REVIEW BACK"}else{b"GO ENT N PAGE   BACK"});
        }
        Page::ReaderLineRange(index,_) => {
            use crate::files_browser::reader::lines::Ending;
            rows[0].push(b"MARK LINE CONTENT");
            if let Some((start,end))=reader.logical_line_span(index){
                rows[1].push(b"LINE ");rows[1].number(index+1);
                for (row,label,value) in [(2,b"OLD START ".as_slice(),t.anchor),(3,b"OLD END ",t.end)]{
                    rows[row].push(label);if let Some(value)=value{rows[row].number(value);}else{rows[row].push(b"NONE");}
                }
                rows[4].push(b"NEW ");rows[4].number(start);rows[4].push(b" TO ");rows[4].number(end);
                rows[5].push(if reader.logical_line(index).is_some_and(|line|line.ending==Ending::Clipped){b"CAPTURED PREFIX ONLY"}else{b"LINE CONTENT ONLY"});
                rows[6].push(b"MARK    I VIEW  CANCEL");
            }else{rows[1].push(b"NO CONTENT TO MARK");rows[6].push(b"                CANCEL");}
        }
        Page::ReaderJump => {
            rows[0].push(b"READER GO TO");
            rows[1].push(match t.jump_unit {
                JumpUnit::Byte => b"BYTE > ",
                JumpUnit::Row => b"ROW > ",
                JumpUnit::Percent => b"PERCENT > ",
                JumpUnit::Line=>b"LINE > ",
            });
            rows[1].push(&t.jump[..t.jump_len]);
            rows[2].push(b"B BYTE R ROW L LINE");
            rows[3].push(b"CURRENT BYTE ");
            rows[3].number(reader.location());
            rows[4].push(b"HISTORY ");
            let (position, total) = t.visit_position();
            rows[4].number(position);
            rows[4].push(b"/");
            rows[4].number(total);rows[4].push(b" P PCT");
            if t.jump_invalid{rows[5].push(b"3 DIGITS MAX BS FIX");}
            else if status != b" " { rows[5].push(status); }
            else if t.jump_len==0 { rows[5].push(b"H HISTORY C CLEAR"); }
            else if let Some(offset)=reader.jump_target() { rows[5].push(b"TARGET BYTE ");rows[5].number(offset); }
            else { rows[5].push(b"TARGET OUT OF RANGE"); }
            rows[6].push(b"GO ENT H HIST   BACK");
        }
        Page::ReaderTrail(cursor) => {
            let (current, total) = t.visit_position();
            rows[0].push(b"READER HISTORY");
            rows[1].push(b"VISIT "); rows[1].number(if total == 0 { 0 } else { cursor + 1 });
            rows[1].push(b"/"); rows[1].number(total);
            let start = cursor / PAGE_ROWS * PAGE_ROWS;
            if total == 0 { rows[2].push(b"NO RECORDED LOCATIONS"); }
            for index in start..(start + PAGE_ROWS).min(total) {
                if let Some(offset) = t.visit_at(index) {
                    let row = &mut rows[index-start+2];
                    row.push(if index == cursor { b"> " } else { b"  " });
                    row.number(index + 1); row.push(b": BYTE "); row.number(offset);
                    if index + 1 == current { row.push(b" CURRENT"); }
                }
            }
            rows[5].push(b"UP/DN G/E MOVE");
            rows[6].push(if total>0{b"GO ENT N PAGE   BACK"}else{b"                BACK"});
        }
        Page::ReaderSearch => {
            rows[0].push(b"READER SEARCH OPTIONS");
            rows[1].push(if t.exact_case { b"X CASE EXACT" } else { b"X CASE FOLDED" });
            rows[2].push(match t.rule {
                MatchRule::Anywhere => b"MODE ANYWHERE",
                MatchRule::Word => b"MODE WHOLE WORD",
                MatchRule::Prefix => b"MODE WORD START",
                MatchRule::Suffix => b"MODE WORD END",
                MatchRule::WholeLine=>b"MODE WHOLE LINE",MatchRule::LineStart=>b"MODE LINE START",MatchRule::LineEnd=>b"MODE LINE END",
            });
            rows[3].push(if t.page_scope.is_some() { b"SCOPE THIS PAGE" } else { b"SCOPE SNAPSHOT" });
            let (scoped,all)=reader.scope_match_counts();
            rows[4].push(b"MATCHES ");
            rows[4].number(scoped);
            if t.page_scope.is_some(){rows[4].push(b" ALL ");rows[4].number(all);}
            rows[5].push(if !reader.text_available()&&matches!(t.rule,MatchRule::WholeLine|MatchRule::LineStart|MatchRule::LineEnd){b"TEXT LINES ONLY"}else{b"M RULES L/B/E LINE"});
            rows[6].push(b"Y PAGE U ALL    BACK");
        }
        Page::ReaderSearchRules(page)=>{
            rows[0].push(match page{1=>b"SEARCH RULES 2/3",2=>b"SEARCH RULES 3/3",_=>b"SEARCH RULES 1/3"});
            rows[1].push(match t.rule{MatchRule::Anywhere=>b"NOW ANYWHERE",MatchRule::Word=>b"NOW WHOLE WORD",
                MatchRule::Prefix=>b"NOW WORD START",MatchRule::Suffix=>b"NOW WORD END",
                MatchRule::WholeLine=>b"NOW WHOLE LINE",MatchRule::LineStart=>b"NOW LINE START",MatchRule::LineEnd=>b"NOW LINE END"});
            for (line,(choice,label)) in rows[2..5].iter_mut().zip(search_choices(page)){
                let active=match choice{SearchChoice::Rule(rule)=>t.rule==rule,SearchChoice::Case(exact)=>t.exact_case==exact};
                line.push(if active{b"> "}else{b"  "});line.push(label);
            }
            rows[5].push(if page==2{b"L WHOLE B START E END"}else if t.exact_case{b"CASE EXACT"}else{b"CASE FOLDED"});
            rows[6].push(b"NEXT            BACK");
        }
        Page::ReaderMatches => {
            rows[0].push(b"READER MATCH LIST");
            let total = reader.matches();
            let cursor = reader.match_cursor();
            rows[1].push(b"MATCH ");
            rows[1].number(if total == 0 { 0 } else { cursor + 1 });
            rows[1].push(b"/");
            rows[1].number(total);
            rows[1].push(if t.page_scope.is_some() { b" PAGE" } else { b" SNAPSHOT" });
            if total == 0 {
                rows[2].push(if reader.query().is_empty() { b"NO SEARCH QUERY" } else { b"NO MATCH" });
            }
            let first = cursor / PAGE_ROWS * PAGE_ROWS;
            for rank in first..(first + PAGE_ROWS).min(total) {
                if let Some(offset) = reader.match_offset(rank) {
                    let row = &mut rows[rank - first + 2];
                    row.push(if rank == cursor { b"> " } else { b"  " });
                    row.number(rank + 1);
                    row.push(b":");
                    row.number(offset);
                    row.push(b" ");
                    row.push(&reader.bytes()[offset..offset + reader.query().len()]);
                }
            }
            rows[5].push(if status != b" " { status } else { b"UP/DN N/P G/E C NEAR" });
            rows[6].push(b"GO ENT R REVIEW BACK");
        }
        Page::ReaderMatchRange => {
            rows[0].push(b"MARK MATCH RANGE");
            if let Some((start, end)) = reader.match_cursor_span() {
                rows[1].push(b"MATCH "); rows[1].number(reader.match_cursor()+1);
                rows[1].push(b"/"); rows[1].number(reader.matches());
                for (row,label,value) in [(2,b"OLD START ".as_slice(),t.anchor),(3,b"OLD END ",t.end)] {
                    rows[row].push(label);
                    if let Some(value)=value { rows[row].number(value); } else { rows[row].push(b"NONE"); }
                }
                rows[4].push(b"NEW "); rows[4].number(start); rows[4].push(b" TO "); rows[4].number(end);
                rows[5].push(b"SESSION ONLY NO WRITE");
                rows[6].push(b"MARK    I VIEW  CANCEL");
            } else {
                rows[1].push(b"NO MATCH TO SELECT");
                rows[6].push(b"                CANCEL");
            }
        }
        Page::ReaderRange => {
            rows[0].push(b"READER BYTE RANGE");
            rows[1].push(b"START ");
            if let Some(offset) = t.anchor { rows[1].number(offset); } else { rows[1].push(b"NONE"); }
            rows[1].push(b" END ");
            if let Some(offset) = t.end { rows[1].number(offset); } else { rows[1].push(b"NONE"); }
            let range = reader.selected_range();
            rows[2].push(b"BYTES ");
            rows[2].number(range.len());
            rows[2].push(b" PRINTABLE ");
            rows[2].number(range.iter().filter(|&&b| (32..=126).contains(&b)).count());
            rows[3].push(b"LINE BREAKS ");
            rows[3].number(range.iter().filter(|&&b| b == b'\n').count());
            if let (Some(&first), Some(&last)) = (range.first(), range.last()) {
                rows[3].push(b"  ");
                put_hex(&mut rows[3], first);
                rows[3].push(b" ");
                put_hex(&mut rows[3], last);
            }
            rows[4].push(if status == b" " { b"S/E SET X SWAP C CLEAR" } else { status });
            rows[5].push(b"P VIEW I CRC G/L GO");
            rows[6].push(b"S START E END   BACK");
        }
        Page::ReaderRangePreview(encoding,page,source)=>{
            rows[0].push(match (source,encoding){
                (RangeSource::Marked,RangeEncoding::Hex)=>b"RANGE HEX PREVIEW",(RangeSource::Marked,RangeEncoding::Decimal)=>b"RANGE DECIMAL VIEW",
                (RangeSource::Line(..),RangeEncoding::Hex)=>b"LINE HEX PREVIEW",(RangeSource::Line(..),RangeEncoding::Decimal)=>b"LINE DECIMAL VIEW",
                (RangeSource::Match,RangeEncoding::Hex)=>b"MATCH HEX PREVIEW",(RangeSource::Match,RangeEncoding::Decimal)=>b"MATCH DECIMAL VIEW",
            });
            if let Some(window)=reader.preview_window(source,encoding,page){
                match source{
                    RangeSource::Line(index,_)=>{rows[1].push(b"L");rows[1].number(index+1);rows[1].push(b" ");}
                    RangeSource::Match=>{rows[1].push(b"M");rows[1].number(reader.match_cursor()+1);rows[1].push(b" ");}
                    RangeSource::Marked=>{}
                }
                rows[1].push(b"PAGE ");rows[1].number(window.page+1);rows[1].push(b"/");rows[1].number(window.pages);
                if reader.clipped(){rows[1].push(if source!=RangeSource::Marked{b" CLIPPED"}else{b" 128 LIMIT"});}
                for (line,span) in rows[2..5].iter_mut().zip(window.rows){
                    let Some(span)=span else{continue;};
                    line.number(span.start());line.push(b":");
                    for &byte in &reader.bytes()[span.range()]{
                        line.push(b" ");
                        if encoding==RangeEncoding::Hex{put_hex(line,byte);}else{line.number(byte as usize);}
                    }
                }
                if source!=RangeSource::Marked{
                    rows[5].push(b"P PREV G/E I CRC");
                    rows[6].push(if window.pages==1{b"X MODE I CRC    BACK"}else{b"X MODE N NEXT   BACK"});
                }else{
                    rows[5].push(b"P PREV G FIRST E LAST");
                    rows[6].push(b"X MODE N NEXT   BACK");
                }
            }else{
                rows[1].push(match source{RangeSource::Line(..)=>b"NO LINE CONTENT",RangeSource::Match=>b"NO MATCH TO SELECT",RangeSource::Marked=>b"SET BOTH RANGE ENDS"});
                rows[6].push(b"                BACK");
            }
        }
        Page::ReaderChecksum{..}|Page::ReaderPreviewChecksum(..)=>{
            let (name,checksum,footer,review):(&[u8],_,&[u8],bool)=match page{
                Page::ReaderChecksum{range,..}=>(
                    if range{b"RANGE"}else{b"CAPTURE"},reader.capture_checksum(range),
                    if range{b"S SNAP          BACK"}else{b"R RANGE         BACK"},false),
                Page::ReaderPreviewChecksum(_,_,source)=>(
                    match source{RangeSource::Marked=>b"RANGE",RangeSource::Line(..)=>b"LINE",RangeSource::Match=>b"MATCH"},
                    reader.preview_checksum(source),b"                BACK",true),
                _=>unreachable!(),
            };
            rows[0].push(name);rows[0].push(b" CRC32");
            if let Some(checksum)=checksum{
                rows[1].push(name);rows[1].push(b" ");
                rows[1].number(checksum.len);rows[1].push(b" BYTES");
                rows[2].push(b"CRC32 ");
                for byte in checksum.crc32.to_be_bytes(){put_hex(&mut rows[2],byte);}
                write_span(&mut rows[3],checksum.start,checksum.len);
                rows[4].push(if checksum.clipped{if review{b"CAPTURE CLIPPED"}else{b"FIRST 128 ONLY"}}else{b"COMPLETE CAPTURE"});
                rows[5].push(b"NOT CRYPTOGRAPHIC");
            }else if review{
                rows[1].push(b"NO SOURCE TO VIEW");
            }else{
                rows[1].push(b"SET BOTH RANGE ENDS");
                rows[5].push(b"NO CRC UNTIL MARKED");
            }
            rows[6].push(footer);
        }
        _ => {}
    }
    rows
}

fn optional_hex(row: &mut Field, byte: Option<u8>) {
    if let Some(byte) = byte { put_hex(row, byte); }
    else { row.push(b"--"); }
}

fn comparison_fields(reader: &Reader, page: Page, status: &[u8]) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    let model = &reader.comparison;
    let current = reader.bytes();
    if matches!(page, Page::ReaderCompareHelp | Page::ReaderCompareMore) {
        let labels: [&[u8]; 7] = if page == Page::ReaderCompareHelp {
            [b"COMPARE KEYS 1/2", b"B SAVE X REVIEW",
             b"U CLEAR Y UNDO F FMT", b"D DIFF C CHANGE",
             b"A ADDED R REMOVED", b"S ALL E EQUAL", b"H MORE          BACK"]
        } else {
            [b"COMPARE KEYS 2/2", b"UP DOWN SELECT",
             b"N NEXT P PREV PAGE", b"G FIRST L LAST", b"J/K NEXT/PREV REGION",
             b"O JUMP I INFO M RUN", b"H FIRST         BACK"]
        };
        for (row, label) in rows.iter_mut().zip(labels) { row.push(label); }
        return rows;
    }
    if page == Page::ReaderCompareRun {
        rows[0].push(b"COMPARE BYTE RUN");
        if let Some(run) = model.selected_run(current) {
            rows[1].push(match run.first.kind {
                Kind::Changed => b"CHANGED ", Kind::Added => b"ADDED ",
                Kind::Removed => b"REMOVED ", Kind::Equal => b"EQUAL ",
            });
            rows[1].number(run.len()); rows[1].push(b" BYTES");
            rows[2].push(b"START "); rows[2].number(run.first.offset);
            rows[2].push(b" END "); rows[2].number(run.last.offset);
            for (i, label, a, b) in [(3,b"OLD ".as_slice(),run.first.before,run.last.before),
                (4,b"NEW ".as_slice(),run.first.after,run.last.after)] {
                rows[i].push(label); optional_hex(&mut rows[i],a);
                rows[i].push(b" TO "); optional_hex(&mut rows[i],b);
            }
            rows[5].push(if reader.clipped()||model.baseline_clipped(){
                if run.current_bounds().is_some(){b"128 LIMIT R MARK"}else{b"128 LIMIT NO CURRENT"}
            }else if run.current_bounds().is_some(){b"O FIRST E LAST R MARK"}else{b"NO CURRENT BYTES"});
        } else { rows[2].push(b"NO SELECTED BYTE");
            if reader.clipped()||model.baseline_clipped(){rows[5].push(b"128 LIMIT");}
        }
        rows[6].push(if model.selected_run(current).is_some_and(|run|run.current_bounds().is_some()){b"O FIRST E LAST  BACK"}else{b"                BACK"});
        return rows;
    }
    if page==Page::ReaderCompareClear {
        rows[0].push(b"CLEAR BASELINE?");
        if let Some(len)=model.baseline_len(){
            rows[1].push(b"BASELINE ");rows[1].number(len);rows[1].push(b" BYTES");
            rows[2].push(if model.can_restore(){b"RECOVERY ALSO CLEARED"}else{b"NO PRIOR BASELINE"});
            rows[3].push(b"CURRENT READER KEPT");
            rows[4].push(b"NO DISK WRITE NO UNDO");
            rows[6].push(b"CLEAR           BACK");
        }else{
            rows[1].push(b"NO BASELINE TO CLEAR");rows[6].push(b"                BACK");
        }
        return rows;
    }
    if page==Page::ReaderCompareChecksum{
        rows[0].push(b"COMPARE CRC32");
        let old=model.baseline_checksum();
        let new=reader.capture_checksum(false).expect("current capture");
        rows[1].push(b"OLD ");
        if let Some(old)=old{rows[1].number(old.len);}else{rows[1].push(b"NONE");}
        rows[1].push(b" NEW ");rows[1].number(new.len);
        rows[2].push(b"OLD CRC ");
        if let Some(old)=old{for byte in old.crc32.to_be_bytes(){put_hex(&mut rows[2],byte);}}
        else{rows[2].push(b"NONE");}
        rows[3].push(b"NEW CRC ");for byte in new.crc32.to_be_bytes(){put_hex(&mut rows[3],byte);}
        rows[4].push(match(old.is_some_and(|c|c.clipped),new.clipped){
            (true,true)=>b"BOTH FIRST 128 ONLY",
            (true,false)=>b"OLD FIRST 128 ONLY",
            (false,true)=>b"NEW FIRST 128 ONLY",
            (false,false)=>b"COMPLETE CAPTURES",
        });
        rows[5].push(b"NOT PROOF OF EQUALITY");
        rows[6].push(b"                BACK");
        return rows;
    }
    if matches!(page,Page::ReaderCompareInfo|Page::ReaderCompareReplace) {
        let replacing=page==Page::ReaderCompareReplace;
        rows[0].push(if replacing {b"REPLACE BASELINE?"} else {b"COMPARISON SUMMARY"});
        rows[1].push(b"OLD ");
        if let Some(n) = model.baseline_len() { rows[1].number(n); }
        else { rows[1].push(b"NONE"); }
        rows[1].push(b" NEW ");
        rows[1].number(current.len());
        if model.baseline_len().is_some() {
            let totals = model.totals(current);
            rows[2].push(b"CHANGE ");
            rows[2].number(totals.changed);
            rows[2].push(b" EQUAL ");
            rows[2].number(totals.equal);
            rows[3].push(b"ADD ");
            rows[3].number(totals.added);
            rows[3].push(b" REMOVE ");
            rows[3].number(totals.removed);
        } else {
            rows[2].push(b"NO BASELINE");
        }
        rows[4].push(if reader.clipped() || model.baseline_clipped() { b"FIRST 128 ONLY" } else { b"COMPLETE SNAPSHOTS" });
        if replacing {
            rows[5].push(if model.baseline_len().is_some(){b"READ ONLY  SESSION ONLY"}else{b"SAVE BASELINE FIRST"});
            rows[6].push(if model.baseline_len().is_some(){b"APPLY           BACK"}else{b"                BACK"});
        }else{
            rows[5].push(b"MATCH BY BYTE OFFSET");
            rows[6].push(b"C CRC           BACK");
        }
        return rows;
    }
    rows[0].push(b"SNAPSHOT COMPARE");
    rows[1].push(match model.filter {
        Filter::Differences => b"DIFF", Filter::Changed => b"CHANGED", Filter::Added => b"ADDED",
        Filter::Removed => b"REMOVED", Filter::All => b"ALL", Filter::Equal => b"EQUAL",
    });
    rows[1].push(b"  ");
    rows[1].push(match model.format {
        Format::Pair => b"HEX PAIR", Format::Before => b"BEFORE HEX", Format::After => b"AFTER HEX",
        Format::Xor => b"XOR HEX", Format::Text => b"TEXT PAIR",
    });
    let (data, index, total) = model.page(current);
    if total == 0 {
        rows[2].push(if model.baseline_len().is_none() { b"NO BASELINE B SAVE" }
            else if model.filter == Filter::Differences { b"NO DIFFERENCES" } else { b"NO BYTES IN FILTER" });
    }
    for (i, delta) in data.iter().enumerate() {
        let Some(delta) = delta else { continue; };
        let row = &mut rows[i + 2];
        row.push(if delta.offset == model.selected { b"> " } else { b"  " });
        row.number(delta.offset);
        row.push(match delta.kind {
            Kind::Changed => b" C ", Kind::Added => b" A ", Kind::Removed => b" R ", Kind::Equal => b" E ",
        });
        match model.format {
            Format::Pair => {
                optional_hex(row, delta.before);
                row.push(b"/");
                optional_hex(row, delta.after);
            }
            Format::Before => optional_hex(row, delta.before),
            Format::After => optional_hex(row, delta.after),
            Format::Xor => optional_hex(row, delta.before.zip(delta.after).map(|(a, b)| a ^ b)),
            Format::Text => {
                let glyph = |b: Option<u8>| match b { None => b'-', Some(32..=126) => b.unwrap(), Some(_) => b'.' };
                row.push(&[glyph(delta.before), b'/', glyph(delta.after)]);
            }
        }
    }
    if status != b" " { rows[5].push(status); }
    else if total > 0 {
        rows[5].push(b"ROW ");
        rows[5].number(index);
        rows[5].push(b"/");
        rows[5].number(total);
    } else if reader.clipped() || model.baseline_clipped() { rows[5].push(b"FIRST 128 ONLY"); }
    rows[6].push(if model.baseline_len().is_none(){b"B SAVE H KEYS   BACK"}else if model.can_restore(){b"Y UNDO H KEYS   BACK"}else{b"H KEYS M RUN    BACK"});
    rows
}

fn class_name(class: Class) -> &'static [u8] {
    match class {
        Class::All => b"ALL", Class::Letter => b"LETTER", Class::Digit => b"DIGIT",
        Class::Whitespace => b"SPACE", Class::Punctuation => b"PUNCT", Class::Binary => b"BINARY",
    }
}
fn write_span(row: &mut Field, start: usize, len: usize) {
    row.push(b"SPAN ");
    if len == 0 { row.push(b"EMPTY"); return; }
    row.number(start);
    row.push(b" TO ");
    row.number(start + len - 1);
}

/// Exact rendered class order is also the pointer dispatch table.
pub fn byte_class_choices(second:bool)->[(u8,Class,&'static [u8]);3]{
    if second{[(b'w',Class::Whitespace,b"W WHITESPACE"),(b'p',Class::Punctuation,b"P PUNCTUATION"),(b'b',Class::Binary,b"B BINARY")]}
    else{[(b'a',Class::All,b"A ALL"),(b'l',Class::Letter,b"L LETTERS"),(b'd',Class::Digit,b"D DIGITS")]}
}

fn inspector_fields(reader: &Reader, page: Page, status: &[u8]) -> [Field; FIELD_ROWS.len()] {
    let mut rows = [Field::new(); FIELD_ROWS.len()];
    let model = &reader.inspector;
    let (bytes, start) = reader.inspection();
    if matches!(page,Page::ReaderInspectFilter|Page::ReaderInspectFilterMore){
        let second=page==Page::ReaderInspectFilterMore;
        rows[0].push(if second{b"BYTE CLASS FILTER 2/2"}else{b"BYTE CLASS FILTER 1/2"});
        rows[1].push(b"ACTIVE ");rows[1].push(class_name(model.class));
        for (line,(_,class,label)) in rows[2..5].iter_mut().zip(byte_class_choices(second)){
            line.push(if model.class==class{b"> "}else{b"  "});line.push(label);
        }
        write_span(&mut rows[5],start,bytes.len());
        rows[6].push(b"NEXT            BACK");
        return rows;
    }
    if page==Page::ReaderInspectHelp{
        let labels:[&[u8];7]=[b"INSPECTOR KEYS",b"S FULL Y PAGE R RANGE",b"O SORT F FILTER",b"UP DOWN N/P PAGE",
            b"G FIRST E LAST",b"I DETAIL C TOTALS",b"                BACK"];
        for (row,label) in rows.iter_mut().zip(labels){row.push(label);}
        return rows;
    }
    if matches!(page, Page::ReaderInspectTotals | Page::ReaderInspectPercent) {
        let percent = page == Page::ReaderInspectPercent;
        rows[0].push(match (model.scope, percent) {
            (InspectScope::Snapshot, false) => b"SNAP TOTAL ".as_slice(),
            (InspectScope::Page, false) => b"PAGE TOTAL ", (InspectScope::Range, false) => b"RANGE TOTAL ",
            (InspectScope::Snapshot, true) => b"SNAP PCT ",
            (InspectScope::Page, true) => b"PAGE PCT ", (InspectScope::Range, true) => b"RANGE PCT ",
        });
        rows[0].number(bytes.len()); rows[0].push(b" BYTES");
        for ((row, label), count) in rows[1..6].iter_mut()
            .zip([b"LETTERS ".as_slice(), b"DIGITS ", b"SPACE ", b"PUNCT ", b"BINARY "])
            .zip(class_totals(bytes)) {
            row.push(label);
            if percent {
                if bytes.is_empty() { row.push(b"N/A"); }
                else { row.number(count * 100 / bytes.len()); row.push(b" PCT"); }
            } else { row.number(count); }
        }
        rows[6].push(if percent { b"FLOOR PCT       BACK" } else { b"P PCT           BACK" });
        return rows;
    }
    if matches!(page, Page::ReaderInspectMark | Page::ReaderInspectRun) {
        let run = page == Page::ReaderInspectRun;
        if let Some(offset) = reader.current_occurrence_offset() {
            let (first,last) = if run { reader.current_occurrence_run().unwrap_or((offset,offset)) } else { (offset,offset) };
            let (scope_limited,capture_limited)=if run{reader.occurrence_run_boundary(first,last)}else{(false,false)};
            rows[0].push(if !run{b"MARK BYTE RANGE".as_slice()}else if capture_limited&&scope_limited{b"MARK EDGE+CAP RUN"}else if capture_limited{b"MARK CAP LIMIT RUN"}else{
                match (model.scope,scope_limited){
                    (InspectScope::Snapshot,_)=>b"MARK BYTE RUN",
                    (InspectScope::Page,false)=>b"MARK PAGE RUN",
                    (InspectScope::Page,true)=>b"MARK PAGE EDGE RUN",
                    (InspectScope::Range,false)=>b"MARK RANGE RUN",
                    (InspectScope::Range,true)=>b"MARK RANGE EDGE RUN",
                }
            });
            rows[1].push(b"BYTE "); put_hex(&mut rows[1], model.selected);
            rows[1].push(b" AT "); rows[1].number(offset);
            for (row, label, value) in [(2, b"OLD START ".as_slice(), reader.tools.anchor),
                                        (3, b"OLD END ", reader.tools.end)] {
                rows[row].push(label);
                if let Some(value) = value { rows[row].number(value); } else { rows[row].push(b"NONE"); }
            }
            rows[4].push(b"NEW "); rows[4].number(first); rows[4].push(b" TO "); rows[4].number(last);
            if run {
                rows[5].number(last-first+1); rows[5].push(b"B UP/DN NO WRITE");
            } else { rows[5].push(b"SESSION ONLY NO WRITE"); }
            rows[6].push(if run { b"MARK   B BYTE   BACK" } else { b"MARK   R RUN    BACK" });
        } else {
            rows[0].push(if run { b"MARK BYTE RUN".as_slice() } else { b"MARK BYTE RANGE" });
            rows[1].push(b"NO MATCHING BYTE"); rows[6].push(b"                BACK");
        }
        return rows;
    }
    if page == Page::ReaderInspectOccurrences {
        rows[0].push(b"BYTE OCCURRENCES");
        if let Some((index, count, offset)) = model.current_occurrence(bytes) {
            rows[1].push(b"BYTE "); put_hex(&mut rows[1], model.selected);
            rows[2].push(b"OCC "); rows[2].number(index); rows[2].push(b" OF "); rows[2].number(count);
            rows[3].push(b"OFFSET "); rows[3].number(start + offset);
            write_span(&mut rows[4], start, bytes.len());
            rows[5].push(b"UP/DN G/E M MARK BYTE");
            rows[6].push(b"GO ENT M MARK   BACK");
        } else {
            rows[1].push(b"NO MATCHING BYTE"); rows[6].push(b"                BACK");
        }
        return rows;
    }
    if page == Page::ReaderInspectDetail {
        rows[0].push(b"BYTE DETAIL");
        if let Some(bucket) = model.selected(bytes) {
            rows[1].push(b"BYTE ");
            put_hex(&mut rows[1], bucket.value);
            rows[1].push(b" CHAR ");
            if bucket.value == b' ' { rows[1].push(b"SPACE"); }
            else if bucket.value.is_ascii_graphic() { rows[1].push(&[bucket.value]); }
            else { rows[1].push(b"NONE"); }
            rows[2].push(b"COUNT ");
            rows[2].number(usize::from(bucket.count));
            rows[2].push(b" PCT ");
            rows[2].number(usize::from(bucket.count) * 100 / bytes.len());
            rows[3].push(b"CLASS ");
            rows[3].push(class_name(classify(bucket.value)));
            rows[4].push(b"FIRST ");
            rows[4].number(start + model.occurrence(bytes, false).unwrap_or(0));
            rows[4].push(b" LAST ");
            rows[4].number(start + model.occurrence(bytes, true).unwrap_or(0));
        } else { rows[1].push(b"NO MATCHING BYTE"); }
        if status==b" "{write_span(&mut rows[5],start,bytes.len());}else{rows[5].push(status);}
        rows[6].push(if model.selected(bytes).is_some(){b"O ALL  N NEAR   BACK"}else{b"                BACK"});
        return rows;
    }
    rows[0].push(b"BYTE INSPECTOR");
    rows[1].push(match model.scope { InspectScope::Snapshot => b"SNAP ", InspectScope::Page => b"PAGE ", InspectScope::Range => b"RANGE " });
    rows[1].push(match model.order {
        InspectOrder::Frequency => b"FREQ ", InspectOrder::Ascending => b"ASC ", InspectOrder::Descending => b"DESC ",
    });
    rows[1].push(class_name(model.class));
    let (data, _, count) = model.page(bytes);
    if count == 0 {
        rows[2].push(if bytes.is_empty() { b"EMPTY INSPECTION" } else { b"NO BYTES IN CLASS" });
    }
    for (i, entry) in data.iter().enumerate() {
        let Some(bucket) = entry else { continue; };
        let row = &mut rows[i + 2];
        row.push(if bucket.value == model.selected { b"> " } else { b"  " });
        put_hex(row, bucket.value);
        row.push(b" X");
        row.number(usize::from(bucket.count));
    }
    if status != b" " { rows[5].push(status); } else {
        rows[5].push(b"UNIQUE ");
        rows[5].number(count);
        if let Some(top) = model.most_frequent(bytes) {
            rows[5].push(b" TOP ");
            put_hex(&mut rows[5], top.value);
            rows[5].push(b" X");
            rows[5].number(usize::from(top.count));
        }
    }
    rows[6].push(b"I INFO C TOTAL  BACK");
    rows
}
