//! PID2's authenticated, read-only browser for its existing client surface.
use crate::{app_pixel_call, desktop_pixels::{Dirty, State}, file_handle_call, files_shared_listing,
    files_browser::{Browser, FilterDraft, FilterEdit, ChangeKind, Entry, ListingChange, Scope, NO_CHANGE_SELECTION, ViewLabel, reader::{collect_snapshot, lines::LineFilter, JumpUnit, MatchRule, RangeEncoding, RangeSource, Reader, LIMIT, PAGE_ROWS, compare::Filter, inspect::{Class, Scope as InspectScope}}}, terminal_fs::MAX_NAME, files_browser_view::{fields, extra_fields, reader_fields, bookmark_fields, shortlist_fields, shortlist_batch_fields, shortlist_order_fields, shortlist_help_fields, entry_rule_fields, saved_view_fields, saved_view_options_fields, saved_view_recovery_fields, saved_view_update_rules_fields, saved_view_current_fields, saved_view_preview_fields, saved_view_name_fields, saved_view_change_fields, saved_view_impact_fields, saved_view_criteria_fields, saved_view_rule_detail_fields, saved_view_entry_fields, overview_fields, view_choice, sort_mode_fields, jump_result_fields, extension_group_fields, listing_change_fields, listing_change_summary_fields, ListingStatus, Page, FIELD_HEIGHT, FIELD_ROWS, FIELD_WIDTH, FIELD_X, OVERLAY_HEIGHT},
    gui_protocol::{Command, COMMAND_LIMIT}, pixel_protocol::{Request, NATIVE_CANVAS_WIDTH, PUBLISH_CANVAS},
    r029_command, APP_CANVAS, APP_PIXELS_REGISTERED, FILES_INK, call};

// Cover the entire owned upper client strip, including the compositor's
// fallback header at x=9. Closing publishes transparent pixels in this strip.
const PAD_X: u16 = 0;
const BROWSE_WIDTH: u16 = NATIVE_CANVAS_WIDTH as u16;
const SPACE: &[u8] = b" ";

pub struct Pane {
    model: Browser,
    listing_status: ListingStatus,
    pub active: bool,
    filter_draft: Option<FilterDraft>,
    page: Page,
    listing_tool_index: usize,
    view_name: ViewLabel,
    reader: Reader,
    preview: [u8; 22],
    preview_len: usize,
}

impl Pane {
    pub const fn new() -> Self {
        Self { model: Browser::new(), listing_status: ListingStatus::Ready, active: false, filter_draft: None, page: Page::Listing, listing_tool_index: 0, view_name: ViewLabel::empty(), reader: Reader::new(), preview: [b' '; 22], preview_len: 0 }
    }

    fn set_preview(&mut self, text: &[u8]) {
        self.preview_len = text.len().min(self.preview.len());
        self.preview[..self.preview_len].copy_from_slice(&text[..self.preview_len]);
    }

    /// Clear stale preview data even when the selection survives.
    pub fn refresh(&mut self) {
        self.preview_len = 0;
        // A service refresh invalidates the reader's snapshot.
        if self.page.is_reader() {
            self.reader = Reader::new();
            self.page = Page::Listing;
            self.set_preview(b"READER NEEDS REOPEN");
        }
        if matches!(self.page,Page::ShortlistBatch(_)|Page::ShortlistOrder(_)){
            self.page=Page::Shortlist;
            self.set_preview(b"REVIEW AGAIN");
        }
        let inspecting_changes=matches!(self.page,Page::ListingChanges|Page::ListingChangeSummary);
        let prior=if inspecting_changes && self.listing_status==ListingStatus::Ready {
            self.model.listing_changes(self.listing_tool_index)
                .and_then(|(count,change)|if self.listing_tool_index<count {change}else{None})
        }else{None};
        let mut listing = [0u8; 256];
        let len = files_shared_listing(&mut listing);
        self.listing_status = ListingStatus::refresh(&mut self.model, &listing[..len]);
        if inspecting_changes {
            self.listing_tool_index=self.model.refreshed_change_index(prior,self.listing_tool_index);
            return;
        }
        let count = match self.page {
            Page::ExtensionGroups => self.model.extension_group(0).0,
            _ => return,
        };
        self.listing_tool_index = self.listing_tool_index.min(count.saturating_sub(1));
    }

    // Returns metadata only. Content eligibility is checked by the existing
    // named reader after confirmation; preview and leases are untouched.
    pub fn notes_handoff(&mut self, keyboard: bool, busy: bool) -> Option<crate::terminal_fs::Name> {
        if !self.active || self.page != Page::Listing || self.filter_draft.is_some() {
            if keyboard { self.key(b'd'); }
            return None;
        }
        if self.listing_status != ListingStatus::Ready {
            self.set_preview(b"LIST NEEDS REFRESH");
            return None;
        }
        let Some(entry) = self.model.selected() else {
            self.set_preview(b"SELECT A FILE FIRST");
            return None;
        };
        if entry.directory {
            self.set_preview(b"FOLDERS CANNOT OPEN");
            return None;
        }
        if entry.name.as_bytes().len() > 13 {
            self.set_preview(b"NAME TOO LONG");
            return None;
        }
        if busy {
            self.set_preview(b"CLOSE TERMINAL DRAFT");
            return None;
        }
        Some(entry.name)
    }

    pub fn reader_left_from_pointer(&mut self,first:bool)->bool{
        if !self.active||self.reader.editing(){return false;}
        match self.page{
            Page::Bookmark=>{
                if self.listing_status==ListingStatus::Ready&&self.model.mark_present(){
                    self.key(if first{b'\n'}else{b'f'});
                }else if first{self.key(b'r');}
                true
            },
            Page::BookmarkRules|Page::ShortlistRules=>{
                let entry=if self.page==Page::BookmarkRules{self.model.marked()}else{self.model.focused_shortlist_entry()};
                if self.listing_status==ListingStatus::Ready&&entry.is_some_and(|item|self.model.entry_blocks(item).is_some()){
                    self.key(if first{b'p'}else{b'r'});
                }else if first{self.key(b'r');}
                true
            },
            Page::Shortlist=>{
                if self.listing_status==ListingStatus::Ready{
                    self.key(if first {b'a'}else{b'\n'});
                }else if first{self.key(b'r');}
                true
            },
            Page::ShortlistHelp=>true,
            Page::ShortlistOrder(plan)=>{
                if first{if plan.applicable(){self.key(b'\n');}}
                else{self.key(b'n');}
                true
            },
            Page::ShortlistBatch(plan)=>{
                if first&&plan.applicable(){self.key(b'\n');}
                true
            },
            Page::Overview=>{
                if first{
                    if self.listing_status==ListingStatus::Ready{self.key(b's');}
                }else if self.listing_status==ListingStatus::Ready&&self.model.can_return_listing(){
                    self.key(b'u');
                }else{self.key(b'r');}
                true
            },
            Page::ViewChoices(_)=>{
                if first{self.key(b'p');}
                true
            },
            Page::ExtensionGroups=>{
                let (count,group)=self.model.extension_group(self.listing_tool_index);
                if self.listing_status==ListingStatus::Ready&&count>0{
                    if first{
                        if let Some(group)=group{
                            self.key(if self.model.group_is_in_listing(&group){b'\n'}else{b'f'});
                        }
                    }else{
                        self.listing_tool_index=(self.listing_tool_index+1)%count;
                    }
                }else if first{self.key(b'r');}
                true
            },
            Page::ListingChanges=>{
                if self.listing_status==ListingStatus::Ready&&self.model.listing_changes(0).is_some_and(|(count,_)|count>0){
                    self.key(if first{0x10}else{0x0e});
                }else{self.key(if first{b'r'}else{b'i'});}
                true
            },
            Page::ListingChangeSummary=>true,
            Page::SavedViews=>{
                if self.listing_status==ListingStatus::Ready{
                    if first{
                        let current=self.model.views().1;
                        self.model.move_view_slot(if current==0{1}else{-1});
                        self.preview_len=0;
                    }else{self.key(b'p');}
                }else if first{self.key(b'r');}
                true
            },
            Page::SavedViewPreview=>{
                let (slots,current)=self.model.views();
                if self.listing_status==ListingStatus::Ready&&slots[current].is_some(){
                    self.key(if first{b'\n'}else{b'i'});
                }
                true
            },
            Page::SavedViewImpact=>{
                if self.listing_status==ListingStatus::Ready{
                    self.key(if first{b's'}else{b'h'});
                }
                true
            },
            Page::SavedViewShown|Page::SavedViewHidden=>{
                self.key(if first{0x10}else{0x0e});
                true
            },
            Page::SavedViewChange{clear,done}=>{
                if done{if first{self.key(b'r');}}
                else if clear||self.listing_status==ListingStatus::Ready{
                    if first{self.key(b'\n');}else if !clear{self.key(b'i');}
                }
                true
            },
            Page::SavedViewCriteria|Page::SavedViewUpdateRules=>{
                if first{self.key(b'd');}
                else if self.page==Page::SavedViewCriteria{self.key(b'l');}
                true
            },
            Page::SavedViewRuleDetail(_,_)=>{if first{self.key(b'p');}true},
            Page::ReaderInspect=>{
                self.reader_key(if first{b'i'}else{b'c'});
                true
            },
            Page::ReaderInspectDetail=>{
                if self.reader.inspector.selected(self.reader.inspection().0).is_some(){
                    self.reader_key(if first{b'o'}else{b'n'});
                }
                true
            },
            Page::ReaderInspectOccurrences=>{
                if self.reader.current_occurrence_offset().is_some(){
                    self.reader_key(if first{b'\n'}else{b'm'});
                }
                true
            },
            Page::ReaderInspectMark|Page::ReaderInspectRun=>{
                if self.reader.current_occurrence_offset().is_some(){
                    self.reader_key(if first{b'\n'}else if self.page==Page::ReaderInspectRun{b'b'}else{b'r'});
                }
                true
            },
            Page::ReaderInspectTotals=>{
                if first{self.reader_key(b'p');}
                true
            },
            Page::ReaderInspectFilter|Page::ReaderInspectFilterMore=>{
                if first{self.reader_key(b'n');}
                true
            },
            Page::ReaderInspectPercent|Page::ReaderInspectHelp=>true,
            Page::ReaderCompare=>{
                let model=&self.reader.comparison;
                let key=if model.baseline_len().is_none(){if first{b'b'}else{b'h'}}
                    else if model.can_restore(){if first{b'y'}else{b'h'}}
                    else if first{b'h'}else{b'm'};
                self.reader_key(key);
                true
            },
            Page::ReaderCompareRun=>{
                if self.reader.comparison.selected_run(self.reader.bytes()).is_some_and(|run|run.current_bounds().is_some()){
                    self.reader_key(if first{b'o'}else{b'e'});
                }
                true
            },
            Page::ReaderCompareClear|Page::ReaderCompareReplace=>{
                if first&&self.reader.comparison.baseline_len().is_some(){self.reader_key(b'\n');}
                true
            },
            Page::ReaderCompareHelp|Page::ReaderCompareMore=>{
                if first{self.reader_key(b'h');}
                true
            },
            Page::ReaderCompareInfo=>{
                if first{self.reader_key(b'c');}
                true
            },
            Page::ReaderCompareChecksum=>true,
            Page::ReaderHelp|Page::ReaderMore=>{
                if first{self.reader_key(b'h');}
                true
            },
            Page::ReaderInfo=>{
                self.reader_key(if first{b'c'}else{b'l'});
                true
            },
            Page::ReaderLines=>{
                self.reader_tool_key(if first{b'l'}else{b'g'});
                true
            },
            Page::ReaderLineFilter(group,_)=>{
                if first{self.reader_tool_key(if group==0{b'n'}else{b'p'});}
                true
            },
            Page::ReaderLineList(cursor,filter)=>{
                if let Some((_,line))=self.reader.filtered_line(filter,cursor){
                    self.reader_tool_key(if first{b'\n'}else if line.bytes()!=0{b'r'}else{b'n'});
                }else if first&&self.reader.line_summary().is_some(){
                    self.reader_tool_key(b'f');
                }
                true
            },
            Page::ReaderLineRange(index,_)=>{
                if self.reader.logical_line_span(index).is_some(){self.reader_tool_key(if first{b'\n'}else{b'i'});}
                true
            },
            Page::ReaderRange=>{
                self.reader_tool_key(if first{b's'}else{b'e'});
                true
            },
            Page::ReaderRangePreview(encoding,page,source)=>{
                if let Some(window)=self.reader.preview_window(source,encoding,page){
                    self.reader_tool_key(if first{b'x'}else if source!=RangeSource::Marked&&window.pages==1{b'i'}else{b'n'});
                }
                true
            },
            Page::ReaderPreviewChecksum(..)=>true,
            Page::ReaderChecksum{range,..}=>{
                if first{self.reader_tool_key(if range{b's'}else{b'r'});}
                true
            },
            Page::ReaderJump=>{
                self.reader_tool_key(if first{b'\n'}else{b'h'});
                true
            },
            Page::ReaderTrail(_)=>{
                self.reader_tool_key(if first{b'\n'}else{b'n'});
                true
            },
            Page::ReaderSearchRules(_)=>{
                if first{self.reader_tool_key(b'n');}
                true
            },
            Page::ReaderSearch=>{
                self.reader_tool_key(if first{b'y'}else{b'u'});
                true
            },
            Page::Reader=>{
                let key=if first{b'x'}else if self.reader.query().is_empty(){b'h'}else{b'a'};
                self.reader_key(key);true
            },
            Page::ReaderMatches=>{
                // Go and Review are distinct explicit actions on the
                // highlighted captured match, not a file-open request.
                self.reader_tool_key(if first{b'\n'}else{b'r'});true
            },
            Page::ReaderMatchRange=>{
                // This is the explicit confirmation, not the list preview.
                // The same checked action marks only the captured bytes.
                if self.reader.match_cursor_span().is_some(){self.reader_tool_key(if first{b'\n'}else{b'i'});}
                true
            },
            _=>false,
        }
    }

    pub fn reader_footer_from_pointer(&mut self){
        if !self.active{return;}
        if self.page==Page::Listing&&self.filter_draft.is_none()&&self.listing_status==ListingStatus::Ready{
            self.open_reader(false);
        }else if matches!(self.page,Page::Bookmark|Page::BookmarkRules|Page::ShortlistRules|Page::Shortlist|Page::ShortlistHelp|Page::ShortlistBatch(_)|Page::ShortlistOrder(_)|Page::Overview|Page::ViewChoices(_)|Page::SavedViews|Page::SavedViewPreview|Page::SavedViewImpact|Page::SavedViewShown|Page::SavedViewHidden|Page::SavedViewChange{..}|Page::ExtensionGroups|Page::ListingChanges|Page::ListingChangeSummary|Page::SavedViewCriteria|Page::SavedViewUpdateRules|Page::SavedViewRuleDetail(_,_)){
            self.key(b'\t');
        }else if self.page.is_reader()&&!self.reader.editing(){
            // The right lane now displays BACK, not O READ. Use the same
            // listing return as physical Tab. Never interpret a query
            // editor or another tool page as an implicit close.
            self.reader_key(b'\t');
        }
    }

    pub fn select_visible_row(&mut self,row:u8){
        if !self.active{return;}
        if let Page::ViewChoices(second)=self.page{
            self.choose_view_rule(second,usize::from(row));
            return;
        }
        if let Page::ShortlistOrder(plan)=self.page{
            self.page=Page::ShortlistOrder(plan.with_destination(row as usize));
            return;
        }
        if self.page==Page::ListingChangeSummary{
            if let Some(key)=[b'a',b'r',b't'].get(row as usize){self.key(*key);}
            return;
        }
        if self.page==Page::ListingChanges{
            // Only the displayed action lane of a concrete change can select
            // or reveal; removed/stale rows and every other row stay inert.
            if row==2&&self.listing_status==ListingStatus::Ready{
                if let Some((count,Some(change)))=self.model.listing_changes(self.listing_tool_index){
                    if self.listing_tool_index<count{
                        let entry=match change{ListingChange::Added(e)|ListingChange::Retyped(e)=>Some(e),_=>None};
                        if let Some(blocks)=entry.and_then(|e|self.model.entry_blocks(e)){
                            self.key(if blocks.any(){b'p'}else{b'\n'});
                        }
                    }
                }
            }
            return;
        }
        if self.page==Page::ReaderSearch{
            if row==0{self.page=Page::ReaderSearchRules(0);}
            return;
        }
        if let Page::ReaderSearchRules(second)=self.page{
            if let Some((choice,_))=crate::files_browser_view::search_choices(second).get(row as usize){
                use crate::files_browser_view::SearchChoice;
                match *choice{
                    SearchChoice::Rule(rule)=>{if self.reader.tools.rule!=rule{self.reader.change_rule(rule);}}
                    SearchChoice::Case(exact)=>self.reader.choose_case(exact),
                }
                self.page=Page::ReaderSearch;
            }
            return;
        }
        if self.page==Page::ReaderLines{
            if row==2&&self.reader.line_summary().is_some(){self.page=Page::ReaderLineFilter(0,None);}
            return;
        }
        if let Page::ReaderLineFilter(group,_)=self.page{
            if let Some((_,key,_))=crate::files_browser_view::line_filter_choices(group).get(row as usize){
                self.reader_tool_key(*key);
            }
            return;
        }
        if let Page::ReaderLineList(cursor,filter)=self.page{
            if row<PAGE_ROWS as u8{
                let rank=cursor/PAGE_ROWS*PAGE_ROWS+usize::from(row);
                if self.reader.filtered_line(filter,rank).is_some(){self.page=Page::ReaderLineList(rank,filter);}
            }
            return;
        }
        if let Page::ReaderTrail(cursor)=self.page{
            if let Some(index)=self.reader.tools.visible_visit(cursor,row as usize){
                self.page=Page::ReaderTrail(index);
                self.preview_len=0;
            }
            return;
        }
        if matches!(self.page,Page::ReaderInspectFilter|Page::ReaderInspectFilterMore){
            let second=self.page==Page::ReaderInspectFilterMore;
            if let Some((key,_,_))=crate::files_browser_view::byte_class_choices(second).get(row as usize){
                self.reader_key(*key);
            }
            return;
        }
        let selected=match self.page{
            Page::Listing if self.filter_draft.is_none()&&self.listing_status==ListingStatus::Ready=>
                self.model.select_visible_row(usize::from(row)),
            Page::Shortlist if self.listing_status==ListingStatus::Ready=>
                self.model.focus_shortlist_row(usize::from(row)),
            Page::Reader=>self.reader.select_visible_row(usize::from(row)),
            Page::ReaderMatches=>self.reader.select_visible_match(usize::from(row)),
            Page::ReaderCompare=>self.reader.with_comparison(|model,bytes,_|model.focus_visible_row(bytes,row as usize)),
            Page::ReaderInspect=>self.reader.with_inspector(|model,bytes|model.focus_visible_row(bytes,row as usize)),
            _=>false,
        };
        if selected{self.preview_len=0;}
    }

    /// The visible Browse/Close button is an explicit surface action,
    /// not a simulated character. Closing discards the read-only pane's
    /// private session state, never types V into a filter or Reader query.
    pub fn filter_from_pointer(&mut self){
        if self.active&&self.page==Page::Overview&&self.listing_status==ListingStatus::Ready{
            self.key(b'f');
        }else if self.active&&self.page==Page::Listing&&
            crate::files_browser_view::can_show_find(&self.model,self.listing_status){
            self.key(if self.filter_draft.is_some(){b'\t'}else{b'f'});
        }else if self.active&&self.page==Page::Reader&&!self.reader.clipped(){
            self.reader_key(if self.reader.editing(){b'\t'}else{b'f'});
        }
    }

    pub fn toggle_browser_from_pointer(&mut self){
        if self.active{*self=Self::new();}else{self.key(b'v');}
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
        } else if let Some(mut draft)=self.filter_draft {
            match draft.edit(&mut self.model,key){
                FilterEdit::Accepted=>self.filter_draft=None,
                FilterEdit::Canceled=>{self.filter_draft=None;self.set_preview(b"FILTER EDIT CANCELED");},
                FilterEdit::Continue=>{self.filter_draft=Some(draft);self.preview_len=0;}
            }
        } else if matches!(self.page, Page::BookmarkRules | Page::ShortlistRules) {
            self.entry_rule_key(key);
        } else if self.page == Page::Bookmark {
            self.bookmark_key(key);
        } else if let Page::ShortlistBatch(plan)=self.page {
            match key{
                b'v'=>*self=Self::new(),
                b'\t'=>{self.page=Page::Shortlist;self.preview_len=0;}
                b'r'=>self.refresh(),
                b'\n' if self.listing_status==ListingStatus::Ready&&plan.applicable()=>{
                    self.page=Page::Shortlist;
                    let status=self.model.apply_shortlist_plan(plan);
                    self.set_preview(status);
                }
                _=>{}
            }
        } else if let Page::ShortlistOrder(plan)=self.page {
            match key{
                b'v'=>*self=Self::new(),
                b'\t'=>{self.page=Page::Shortlist;self.preview_len=0;}
                b'r'=>self.refresh(),
                b'n'|0x0e=>self.page=Page::ShortlistOrder(plan.step(true)),
                b'p'|0x10=>self.page=Page::ShortlistOrder(plan.step(false)),
                b'\n' if self.listing_status==ListingStatus::Ready&&plan.applicable()=>{
                    self.page=Page::Shortlist;
                    let result=self.model.apply_shortlist_order(plan);
                    self.set_preview(result);
                }
                _=>{}
            }
        } else if self.page == Page::ShortlistHelp {
            match key{
                b'v'=>*self=Self::new(),
                b'\t'=>{self.page=Page::Shortlist;self.preview_len=0;}
                _=>{}
            }
        } else if self.page == Page::Shortlist {
            self.shortlist_key(key);
        } else if self.page == Page::SavedViews {
            self.saved_view_key(key);
        } else if self.page == Page::SavedViewOptions {
            match key {
                b'\t' => { self.page = Page::SavedViews; self.preview_len = 0; }
                b'r' => { self.page = Page::SavedViewRecovery; self.preview_len = 0; }
                b'x' => {
                    self.page = Page::SavedViews;
                    let label = self.model.swap_saved_views();
                    self.set_preview(label);
                }
                b'c' | b'k' | b'n' | b'u' => {
                    self.page = Page::SavedViews;
                    self.saved_view_key(key);
                }
                _ => {}
            }
        } else if self.page == Page::SavedViewRecovery {
            match key {
                b'\t' => { self.page = Page::SavedViewOptions; self.preview_len = 0; }
                b'j' if self.listing_status == ListingStatus::Ready => {
                    self.restore_previous_view();
                }
                b'j' => self.set_preview(b"R RETRY LISTING"),
                b'u' => { let label = self.model.restore_previous_preset(); self.set_preview(label); }
                b'r' => self.refresh(),
                _ => {}
            }
        } else if self.page == Page::SavedViewUpdateRules {
            if key == b'\t' { self.page = Page::SavedViewChange { clear: false, done: false }; }
            else if key==b'd'{self.page=Page::SavedViewRuleDetail(true,false);}
        } else if let Page::SavedViewRuleDetail(updating,filters)=self.page{
            match key{
                b'\t'=>self.page=if updating{Page::SavedViewUpdateRules}else{Page::SavedViewCriteria},
                b'p'=>self.page=Page::SavedViewRuleDetail(updating,!filters),
                _=>{}
            }
        } else if self.page == Page::SavedViewCurrent {
            if key == b'\t' { self.page = Page::SavedViews; self.preview_len = 0; }
        } else if let Page::SavedViewChange { clear, done } = self.page {
            match key {
                b'\t' => { self.page = Page::SavedViews; self.preview_len = 0; }
                b'i' if !clear && !done => self.page = Page::SavedViewUpdateRules,
                b'r' if done => { self.page = Page::SavedViewRecovery; self.preview_len = 0; }
                b'\n' if !done && (clear || self.listing_status == ListingStatus::Ready) => {
                    if clear { self.model.clear_view(); } else { self.model.save_view(); }
                    // Do not let a repeated Enter fall through and apply a view.
                    self.page = Page::SavedViewChange { clear, done: true };
                }
                _ => {}
            }
        } else if self.page == Page::SavedViewName {
            match key {
                b'\t' => { self.page = Page::SavedViews; self.preview_len = 0; }
                b'\n' => {
                    let slot = self.model.views().1;
                    let before = self.model.view_label(slot);
                    let renamed = self.model.rename_view(self.view_name);
                    self.page = Page::SavedViews;
                    self.set_preview(if !renamed { b"EMPTY VIEW SLOT" }
                        else if before.bytes() == self.model.view_label(slot).bytes() { b"VIEW NAME UNCHANGED" }
                        else { b"VIEW NAME UPDATED" });
                }
                k => self.view_name.edit(k),
            }
        } else if self.page == Page::SavedViewImpact {
            match key {
                b'\t' | b'i' => self.page = Page::SavedViewPreview,
                b'l' => self.leave_saved_view_inspection(),
                b's' | b'h' => self.open_saved_view_entries(key),
                b'c' => self.page = Page::SavedViewCriteria,
                b'v' => *self = Self::new(),
                0x10 | 0x0e => self.model.move_view_slot(if key == 0x10 { -1 } else { 1 }),
                _ => {}
            }
        } else if self.page == Page::SavedViewCriteria {
            match key {
                b'\t' => self.page = Page::SavedViewImpact,
                b'l' => self.leave_saved_view_inspection(),
                b'd'=>self.page=Page::SavedViewRuleDetail(false,false),
                _ => {}
            }
        } else if matches!(self.page, Page::SavedViewShown | Page::SavedViewHidden) {
            match key {
                b'\t' => self.page = Page::SavedViewImpact,
                b'l' => self.leave_saved_view_inspection(),
                b's' if self.page == Page::SavedViewHidden => self.open_saved_view_entries(key),
                b'h' if self.page == Page::SavedViewShown => self.open_saved_view_entries(key),
                b'v' => *self = Self::new(),
                0x10 | 0x0e if self.listing_status == ListingStatus::Ready => {
                    let shown = self.page == Page::SavedViewShown;
                    let count = self.model.view_impact_entry(shown, 0).map_or(0, |(count, _)| count);
                    let last = count.saturating_sub(1);
                    let index = self.listing_tool_index.min(last);
                    self.listing_tool_index = if key == 0x10 { index.saturating_sub(1) } else { (index + 1).min(last) };
                }
                _ => {}
            }
        } else if self.page == Page::SavedViewPreview {
            match key {
                b'\t' => self.page = Page::SavedViews,
                b'i' => self.page = Page::SavedViewImpact,
                b'v' => *self = Self::new(),
                0x10 | 0x0e => self.model.move_view_slot(if key == 0x10 { -1 } else { 1 }),
                b'\n' if self.listing_status == ListingStatus::Ready => self.apply_saved_view(),
                _ => {}
            }
        } else if self.page == Page::Overview {
            match key {
                b'v' => *self = Self::new(),
                b'\t' => { self.page = Page::Listing; self.preview_len = 0; }
                b's' if self.listing_status==ListingStatus::Ready=>self.page=Page::ViewChoices(0),
                b'f' if self.listing_status==ListingStatus::Ready=>self.page=Page::ViewChoices(3),
                b'n' if self.listing_status==ListingStatus::Ready => {
                    let changed=self.model.sort_by_natural_name();self.page=Page::Listing;
                    self.set_preview(if changed{b"NATURAL SORT APPLIED"}else{b"SORT UNCHANGED"});
                },
                b'u' if self.listing_status==ListingStatus::Ready => self.restore_previous_view(),
                b'r' => self.refresh(),
                b'y' | b'z' => self.open_listing_tool(key),
                _ => {}
            }
        } else if let Page::ViewChoices(second)=self.page{
            match key{
                b'\t'=>self.page=Page::Overview,
                b'p'=>self.page=Page::ViewChoices(match second{2=>0,5=>3,_=>second+1}),
                b'a'..=b'c'=>self.choose_view_rule(second,usize::from(key-b'a')),
                b'r'=>self.refresh(),
                b'v'=>*self=Self::new(),
                _=>{}
            }
        } else if self.page == Page::JumpResult {
            self.jump_result_key(key);
        } else if self.page == Page::ListingChangeSummary {
            match key {
                b'v' => *self=Self::new(),
                b'\t' => self.page=Page::ListingChanges,
                b'a' | b'r' | b't' if self.listing_status==ListingStatus::Ready => {
                    let kind=match key { b'a'=>ChangeKind::Added,b'r'=>ChangeKind::Removed,_=>ChangeKind::Retyped };
                    if let Some(index)=self.model.first_listing_change(kind) {
                        self.listing_tool_index=index;
                        self.page=Page::ListingChanges;
                    }
                }
                _=>{}
            }
        } else if matches!(self.page, Page::ExtensionGroups | Page::ListingChanges) {
            self.listing_inspection_key(key);
        } else if self.page.is_reader() {
            self.reader_key(key);
        } else if self.page != Page::Listing {
            match key {
                b'v' => *self = Self::new(),
                b'\t' | b'\n' => self.page = Page::Listing,
                b'a' | b't' | b'y' | b'z' if matches!(self.page, Page::Help | Page::HelpKeys | Page::HelpTools) =>
                    self.open_listing_tool(key),
                b'w' if self.page == Page::HelpTools => self.page = Page::SavedViews,
                b'x' if self.page == Page::HelpKeys => self.page = Page::HelpTools,
                b'h' if self.page == Page::Help => self.page = Page::HelpKeys,
                b'h' => self.page = Page::Help,
                b'i' => self.page = Page::Details,
                _ => {}
            }
        } else {
            match key {
                b'v' => *self = Self::new(),
                b'f' => { self.filter_draft = Some(FilterDraft::begin(&self.model)); self.preview_len = 0; },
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
                b'q' => { self.page=Page::Bookmark; self.preview_len=0; }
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
                b'm' => { let status = self.model.toggle_shortlist(); self.set_preview(status); }
                b'l' => {
                    self.model.open_shortlist();
                    self.preview_len = 0;
                    self.page = Page::Shortlist;
                }
                b'w' => { self.page = Page::SavedViews; self.preview_len = 0; }
                b'a' | b't' | b'y' | b'z' => self.open_listing_tool(key),
                b'o' => self.open_reader(false),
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

    fn choose_view_rule(&mut self,second:u8,row:usize){
        if self.listing_status!=ListingStatus::Ready{return;}
        let Some(choice)=view_choice(second,row)else{return;};
        let changed=self.model.choose_view(choice);
        self.page=Page::Listing;
        self.set_preview(match(second<3,changed){
            (true,true)=>b"SORT APPLIED",(true,false)=>b"SORT UNCHANGED",
            (false,true)=>b"FILTER APPLIED",(false,false)=>b"FILTER UNCHANGED",
        });
    }

    fn restore_previous_view(&mut self){
        match self.model.return_previous_listing(){
            Ok(())=>{self.page=Page::Listing;self.set_preview(b"PREVIOUS VIEW RETURNED");},
            Err(label)=>self.set_preview(label),
        }
    }

    fn open_listing_tool(&mut self, key: u8) {
        self.preview_len = 0;
        self.model.clear_result_jump();
        self.listing_tool_index = if key == b'z' && self.listing_status == ListingStatus::Ready {
            self.model.active_extension_group_index()
        } else { 0 };
        self.page = match key {
            b'a' => Page::Overview,
            b't' => Page::JumpResult,
            b'y' => Page::ListingChanges,
            _ => Page::ExtensionGroups,
        };
    }

    fn listing_inspection_key(&mut self, key: u8) {
        let changes = self.page == Page::ListingChanges;
        let ready = self.listing_status == ListingStatus::Ready;
        match key {
            b'v' => *self = Self::new(),
            b'\t' => self.page = Page::Listing,
            b'r' => self.refresh(),
            b'i' if changes => self.page=Page::ListingChangeSummary,
            b's' if changes && ready => {
                self.model.capture_listing_baseline();
                self.listing_tool_index = 0;
            }
            b'f' if !changes && ready && self.model.filter_extension_group(self.listing_tool_index) => {
                self.page = Page::Listing;
                self.set_preview(b"EXT FILTER APPLIED");
            }
            b's' if !changes && ready => {
                self.model.sort_by_extension();
                self.page = Page::Listing;
                self.set_preview(b"EXT SORT APPLIED");
            }
            b'c' if !changes => {
                let removed = self.model.clear_extension_filter();
                self.page = Page::Listing;
                self.set_preview(if removed { b"EXT FILTER CLEARED" } else { b"NO EXT FILTER" });
            }
            b'c' if changes => {
                self.model.clear_listing_baseline();
                self.listing_tool_index = 0;
            }
            0x10 if changes && ready && self.listing_tool_index==NO_CHANGE_SELECTION => {
                self.listing_tool_index=self.model.listing_changes(0).map_or(0,|(count,_)|count.saturating_sub(1));
            }
            0x0e if changes && ready && self.listing_tool_index==NO_CHANGE_SELECTION => self.listing_tool_index=0,
            0x10 if ready => self.listing_tool_index = self.listing_tool_index.saturating_sub(1),
            0x0e if ready => {
                let count = if changes { self.model.listing_changes(0).map_or(0, |(count, _)| count) }
                    else { self.model.extension_group(0).0 };
                self.listing_tool_index = (self.listing_tool_index + 1).min(count.saturating_sub(1));
            }
            b'\n' | b'p' if changes && ready => {
                if let Ok(revealed) = self.model.select_listing_change(self.listing_tool_index, key == b'p') {
                    self.page = Page::Listing;
                    self.set_preview(if revealed { b"MINIMAL W O R J BACK" } else { b"CHANGE SELECTED" });
                }
            }
            b'\n' if !changes && ready && self.model.select_extension_group(self.listing_tool_index) => {
                self.page = Page::Listing;
                self.set_preview(b"GROUP RESULT SELECTED");
            }
            _ => {}
        }
    }

    fn jump_result_key(&mut self, key: u8) {
        match key {
            b'v' => *self = Self::new(),
            b'\t' => { self.page = Page::Listing; self.preview_len = 0; }
            b'\n' if self.listing_status == ListingStatus::Unavailable =>
                self.set_preview(b"LIST UNAVAILABLE"),
            b'\n' => match self.model.select_result_jump() {
                Ok(()) => { self.page = Page::Listing; self.set_preview(b"ROW SELECTED"); }
                Err(label) => self.set_preview(label),
            },
            b'h'|b'e' if self.listing_status==ListingStatus::Ready=>{
                if self.model.preview_result_edge(key==b'e'){self.preview_len=0;}
                else{self.set_preview(b"NO RESULTS");}
            }
            k if self.model.edit_result_jump(k) => self.preview_len = 0,
            _ => {}
        }
    }

    fn bookmark_key(&mut self,key:u8) {
        match key {
            b'v' => *self=Self::new(),
            b'\t' => {self.page=Page::Listing; self.preview_len=0;}
            b'r' => self.refresh(),
            b'i' => {self.page=Page::BookmarkRules; self.preview_len=0;}
            b'u' => {let ok=self.model.clear_mark(); self.set_preview(if ok {b"BOOKMARK CLEARED"}else{b"NO BOOKMARK"});}
            b'f' | b'\n' if self.listing_status==ListingStatus::Unavailable => self.set_preview(b"R RETRY LISTING"),
            b'f' => match self.model.reveal_mark() {
                Ok(hidden)=>{self.page=Page::Listing; self.set_preview(if hidden {b"REVEALED W O R J BACK"}else{b"BOOKMARK SELECTED"});}
                Err(label)=>self.set_preview(label),
            },
            b'\n' => {
                let label=self.model.jump_mark();
                if label==b"BOOKMARK SELECTED" {self.page=Page::Listing;}
                self.set_preview(label);
            }
            _=>{}
        }
    }

    fn shortlist_key(&mut self, key: u8) {
        match key {
            b'v' => *self = Self::new(),
            b'\t' => { self.page = Page::Listing; self.preview_len = 0; }
            0x10 | 0x0e => {
                self.model.move_shortlist(if key == 0x10 { -1 } else { 1 });
                self.preview_len = 0;
            }
            b'g' | b'e' => {
                self.model.move_shortlist(if key == b'g' { -3 } else { 3 });
                self.preview_len = 0;
            }
            b'a' if self.listing_status==ListingStatus::Ready=>{
                self.page=Page::ShortlistBatch(self.model.shortlist_plan());
                self.preview_len=0;
            }
            b'a'=>self.set_preview(b"R RETRY LISTING"),
            b'o' if self.listing_status==ListingStatus::Ready=>{
                if let Some(plan)=self.model.order_shortlist_plan(){
                    self.page=Page::ShortlistOrder(plan);
                    self.preview_len=0;
                }else{self.set_preview(b"NEED TWO SAVED ITEMS");}
            }
            b'o'=>self.set_preview(b"R RETRY LISTING"),
            b'h'=>{self.page=Page::ShortlistHelp;self.preview_len=0;}
            b'i' => { self.page = Page::ShortlistRules; self.preview_len = 0; }
            b'p' => { let status = self.model.prioritize_shortlist(); self.set_preview(status); }
            b'u' => { let status = self.model.remove_shortlist_selected(); self.set_preview(status); }
            b'z' if self.listing_status == ListingStatus::Ready => {let status=self.model.undo_shortlist_change(); self.set_preview(status);}
            b'z' => self.set_preview(b"R RETRY LISTING"),
            b'r' => { self.preview_len = 0; self.refresh(); }
            b'f' | b'\n' if self.listing_status == ListingStatus::Unavailable => self.set_preview(b"R RETRY LISTING"),
            b'f' => match self.model.reveal_shortlist() {
                Ok(hidden) => {
                    self.page = Page::Listing;
                    self.set_preview(if hidden { b"REVEALED W O R J BACK" } else { b"SHORTLIST SELECTED" });
                }
                Err(status) => self.set_preview(status),
            },
            b'\n' => match self.model.select_shortlist() {
                Ok(()) => { self.page = Page::Listing; self.set_preview(b"SHORTLIST SELECTED"); }
                Err(status) => self.set_preview(status),
            },
            _ => {}
        }
    }

    fn entry_rule_key(&mut self, key: u8) {
        let bookmark = self.page == Page::BookmarkRules;
        match key {
            b'v' => *self = Self::new(),
            b'\t' => {
                self.page = if bookmark { Page::Bookmark } else { Page::Shortlist };
                self.preview_len = 0;
            }
            b'r' => self.refresh(),
            b'p' if self.listing_status != ListingStatus::Ready => self.set_preview(b"R RETRY LISTING"),
            b'p' => {
                let entry = if bookmark { self.model.marked() } else { self.model.focused_shortlist_entry() };
                let Some(entry) = entry else { self.set_preview(b"NO SAVED ITEM"); return; };
                match self.model.reveal_minimal(entry) {
                    Ok(changed) => {
                        self.page = Page::Listing;
                        self.set_preview(if changed { b"MINIMAL W O R J BACK" } else { b"SAVED ITEM SELECTED" });
                    }
                    Err(label) => self.set_preview(label),
                }
            }
            _ => {}
        }
    }

    fn saved_view_key(&mut self, key: u8) {
        match key {
            b'v' => *self = Self::new(),
            b'\t' => { self.page = Page::Listing; self.preview_len = 0; }
            0x10 | 0x0e => {
                self.model.move_view_slot(if key == 0x10 { -1 } else { 1 });
                self.preview_len = 0;
            }
            b'r' => self.refresh(),
            b'u' => {
                let (slots, index) = self.model.views();
                if slots[index].is_some() {
                    self.page = Page::SavedViewChange { clear: true, done: false };
                } else { self.set_preview(b"EMPTY VIEW SLOT"); }
            }
            b'p' => { self.page = Page::SavedViewPreview; self.preview_len = 0; }
            b'o' => { self.page = Page::SavedViewOptions; self.preview_len = 0; }
            b'c' => { self.page = Page::SavedViewCurrent; self.preview_len = 0; }
            b'k' => { let label = self.model.copy_view_to_empty_slot(); self.set_preview(label); }
            b'n' => {
                let (slots, index) = self.model.views();
                if slots[index].is_some() {
                    self.view_name = self.model.view_label(index);
                    self.page = Page::SavedViewName;
                    self.preview_len = 0;
                } else { self.set_preview(b"EMPTY VIEW SLOT"); }
            }
            b's' | b'\n' if self.listing_status == ListingStatus::Unavailable => {
                self.set_preview(b"R RETRY LISTING");
            }
            b's' => {
                let (slots, index) = self.model.views();
                if slots[index].is_some() {
                    self.page = Page::SavedViewChange { clear: false, done: false };
                } else {
                    let label = self.model.save_view();
                    self.set_preview(label);
                }
            }
            b'\n' => self.apply_saved_view(),
            _ => {}
        }
    }

    fn open_saved_view_entries(&mut self, key: u8) {
        let (slots, slot) = self.model.views();
        if self.listing_status != ListingStatus::Ready || slots[slot].is_none() { return; }
        self.page = if key == b's' { Page::SavedViewShown } else { Page::SavedViewHidden };
        self.listing_tool_index = 0;
    }

    fn leave_saved_view_inspection(&mut self) {
        self.page = Page::Listing;
        self.preview_len = 0;
        self.listing_tool_index = 0;
    }

    fn apply_saved_view(&mut self) {
        match self.model.apply_view() {
            Ok(()) => { self.page = Page::Listing; self.set_preview(b"VIEW APPLIED"); }
            Err(label) => self.set_preview(label),
        }
    }

    fn reader_key(&mut self, key: u8) {
        if self.reader.editing() {
            if matches!(key,b'\t'|b'\n'){self.reader.finish_query();}
            else if key==0x10{self.reader.cancel_query();}
            else{self.reader.query_key(key);}
            return;
        }
        if key == b'v' { *self = Self::new(); return; }
        if self.page.is_reader_inspect() { self.inspector_key(key); return; }
        if self.page.is_reader_compare() { self.comparison_key(key); return; }
        if self.page.is_reader_tool() { self.reader_tool_key(key); return; }
        if self.page != Page::Reader {
            if self.page==Page::ReaderInfo&&key==b'c'{self.page=Page::ReaderChecksum{range:false,from_range:false};}
            else if self.page==Page::ReaderInfo&&key==b'l'{self.page=Page::ReaderLines;}
            else if matches!(key, b'\t' | b'\n') { self.page = Page::Reader; }
            else if key == b'h' {
                self.page = if self.page == Page::ReaderHelp { Page::ReaderMore } else { Page::ReaderHelp };
            }
            return;
        }
        self.preview_len = 0;
        match key {
            b'\t' => {
                self.reader = Reader::new();
                self.page = Page::Listing;
            }
            0x10 => self.reader.move_by(-1),
            0x0e => self.reader.move_by(1),
            b'n' => self.reader.move_by(PAGE_ROWS as i32),
            b'p' => self.reader.move_by(-(PAGE_ROWS as i32)),
            b'g' | b'e' => self.reader.jump_edge(key == b'e'),
            b'f' => self.reader.begin_query(),
            b'c' => self.reader.clear_query(),
            b'j' | b'k' => {
                if !self.reader.seek_match(key == b'k') {
                    self.set_preview(if self.reader.query().is_empty() { b"NO SEARCH QUERY" } else { b"NO MATCH" });
                }
            }
            b'x' => {
                if !self.reader.toggle_mode() { self.set_preview(b"BINARY HEX ONLY"); }
            }
            b'b' => {
                let ok = self.reader.set_bookmark();
                self.set_preview(if ok { b"READER MARK SET" } else { b"NO READER ROW" });
            }
            b'm' => {
                let ok = self.reader.select_bookmark();
                self.set_preview(if ok { b"READER MARK SELECTED" } else { b"NO READER MARK" });
            }
            b'u' => {
                let ok = self.reader.clear_bookmark();
                self.set_preview(if ok { b"READER MARK CLEARED" } else { b"NO READER MARK" });
            }
            b'r' => self.open_reader(true),
            b'l' => { self.reader.choose_jump(JumpUnit::Byte); self.page = Page::ReaderJump; }
            b'w' => self.page = Page::ReaderSearch,
            b'a' => { self.reader.begin_match_list(); self.page = Page::ReaderMatches; },
            b'd' => self.page = Page::ReaderRange,
            b's' => {
                self.reader.with_inspector(|model, bytes| model.reconcile(bytes));
                self.page = Page::ReaderInspect;
            }
            b't' => {
                self.reader.with_comparison(|model, bytes, _| model.reconcile(bytes));
                self.page = Page::ReaderCompare;
            }
            b'y' | b'z' => {
                let ok = self.reader.travel(key == b'z');
                self.set_preview(if ok { b"LOCATION RESTORED" } else { b"NO FURTHER LOCATION" });
            }
            b'i' => self.page = Page::ReaderInfo,
            b'h' => self.page = Page::ReaderHelp,
            _ => {}
        }
    }

    fn inspector_key(&mut self, key: u8) {
        self.preview_len = 0;
        if key == b'\t' {
            self.page = match self.page {
                Page::ReaderInspect => Page::Reader,
                Page::ReaderInspectOccurrences => Page::ReaderInspectDetail,
                Page::ReaderInspectMark | Page::ReaderInspectRun => Page::ReaderInspectOccurrences,
                Page::ReaderInspectPercent => Page::ReaderInspectTotals,
                _ => Page::ReaderInspect,
            };
            return;
        }
        if self.page == Page::ReaderInspectTotals {
            if key == b'p' { self.page = Page::ReaderInspectPercent; }
            return;
        }
        if matches!(self.page, Page::ReaderInspectMark | Page::ReaderInspectRun) {
            let run=self.page==Page::ReaderInspectRun;
            if self.reader.current_occurrence_offset().is_some() {
                if !run&&key==b'r'{self.page=Page::ReaderInspectRun;}
                else if run&&key==b'b'{self.page=Page::ReaderInspectMark;}
                else if run&&matches!(key,0x10|0x0e){
                    self.reader.with_inspector(|model,bytes|model.step_run(bytes,key==0x0e));
                }
                else if matches!(key, b'\r' | b'\n') &&
                    if run{self.reader.mark_current_occurrence_run()}else{self.reader.mark_current_occurrence()} {
                    self.page = Page::ReaderRange;
                    self.set_preview(b"BYTE RANGE SELECTED");
                }
            }
            return;
        }
        if self.page == Page::ReaderInspectOccurrences {
            if key == b'm' && self.reader.current_occurrence_offset().is_some() {
                self.page = Page::ReaderInspectMark;
            } else if key == b'\r' || key == b'\n' {
                if self.reader.jump_current_occurrence() {
                    self.page = Page::Reader;
                    self.set_preview(b"OCCURRENCE SELECTED");
                }
            } else {
                let delta = match key { 0x10 => -1, 0x0e => 1, b'g' => -128, b'e' => 128, _ => return };
                self.reader.with_inspector(|model, bytes| model.step_occurrence(bytes, delta));
            }
            return;
        }
        if self.page == Page::ReaderInspectDetail {
            if key == b'o' {
                self.reader.inspector.begin_occurrences();
                self.page = Page::ReaderInspectOccurrences;
            } else if key == b'n' {
                if self.reader.review_nearest_occurrence() { self.page = Page::ReaderInspectOccurrences; }
                else { self.set_preview(b"NO MATCHING BYTE"); }
            } else if matches!(key, b'g' | b'l') {
                if self.reader.jump_occurrence(key == b'l') {
                    self.page = Page::Reader;
                    self.set_preview(b"OCCURRENCE SELECTED");
                } else { self.set_preview(b"NO MATCHING BYTE"); }
            }
            return;
        }
        if matches!(self.page,Page::ReaderInspectFilter|Page::ReaderInspectFilterMore) {
            if key==b'n'{
                self.page=if self.page==Page::ReaderInspectFilter{Page::ReaderInspectFilterMore}else{Page::ReaderInspectFilter};
                return;
            }
            let class = match key {
                b'a' => Class::All, b'l' => Class::Letter, b'd' => Class::Digit,
                b'w' => Class::Whitespace, b'p' => Class::Punctuation, b'b' => Class::Binary,
                _ => return,
            };
            self.reader.with_inspector(|model, bytes| { model.class = class; model.reconcile(bytes); });
            return;
        }
        if self.page != Page::ReaderInspect { return; }
        match key {
            b'f' => self.page = Page::ReaderInspectFilter,
            b'c' => self.page = Page::ReaderInspectTotals,
            b'i' => self.page = Page::ReaderInspectDetail,
            b'h' => self.page = Page::ReaderInspectHelp,
            b's' | b'y' | b'r' => {
                let scope = match key { b's' => InspectScope::Snapshot, b'y' => InspectScope::Page, _ => InspectScope::Range };
                if !self.reader.set_inspection_scope(scope) { self.set_preview(b"SET RANGE ENDPOINTS"); }
            }
            _ => self.reader.with_inspector(|model, bytes| match key {
                b'o' => model.advance_order(),
                0x10 => model.move_by(bytes, -1),
                0x0e => model.move_by(bytes, 1),
                b'n' => model.move_by(bytes, PAGE_ROWS as i32),
                b'p' => model.move_by(bytes, -(PAGE_ROWS as i32)),
                b'g' | b'e' => model.edge(bytes, key == b'e'),
                _ => {}
            }),
        }
    }

    fn comparison_key(&mut self, key: u8) {
        self.preview_len = 0;
        if key == b'\t' {
            self.page = match self.page{Page::ReaderCompare=>Page::Reader,Page::ReaderCompareChecksum=>Page::ReaderCompareInfo,_=>Page::ReaderCompare};
            return;
        }
        if self.page==Page::ReaderCompareInfo&&key==b'c'{self.page=Page::ReaderCompareChecksum;return;}
        if self.page == Page::ReaderCompareClear {
            if key == b'\n' && self.reader.comparison.clear() {
                self.page=Page::ReaderCompare;
                self.set_preview(b"BASELINE CLEARED");
            }
            return;
        }
        if self.page == Page::ReaderCompareReplace {
            if key == b'\n' && self.reader.with_comparison(|model,bytes,clipped|model.capture(bytes,clipped,true)) {
                self.page=Page::ReaderCompare;
                self.set_preview(b"BASELINE REPLACED");
            }
            return;
        }
        if key == b'h' {
            self.page = if self.page == Page::ReaderCompareHelp { Page::ReaderCompareMore }
                else { Page::ReaderCompareHelp };
            return;
        }
        if self.page == Page::ReaderCompareRun {
            if matches!(key, b'o' | b'e' | b'r') && self.reader.comparison_run_action(key == b'e', key == b'r') {
                self.page = if key == b'r' { Page::ReaderRange } else { Page::Reader };
                self.set_preview(if key == b'r' { b"RUN RANGE SELECTED" } else { b"COMPARISON RUN JUMP" });
            }
            return;
        }
        if self.page != Page::ReaderCompare { return; }
        if key == b'm' { self.page = Page::ReaderCompareRun; return; }
        if key == b'i' { self.page = Page::ReaderCompareInfo; return; }
        if key == b'x' { self.page = Page::ReaderCompareReplace; return; }
        if key == b'u' { self.page = Page::ReaderCompareClear; return; }
        if key == b'o' {
            if self.reader.comparison_jump() {
                self.page = Page::Reader;
                self.set_preview(b"COMPARISON LOCATION");
            } else { self.set_preview(b"NO CURRENT BYTE HERE"); }
            return;
        }
        let status = self.reader.with_comparison(|model, bytes, clipped| -> &'static [u8] {
            match key {
                b'b' => {
                    return if model.capture(bytes, clipped, false) { b"BASELINE SAVED" } else { b"BASELINE EXISTS" };
                }
                b'y' => return if model.restore(bytes) { b"BASELINE RESTORED" } else { b"NO BASELINE TO UNDO" },
                b'd' => model.set_filter(Filter::Differences, bytes),
                b'c' => model.set_filter(Filter::Changed, bytes),
                b'a' => model.set_filter(Filter::Added, bytes),
                b'r' => model.set_filter(Filter::Removed, bytes),
                b's' => model.set_filter(Filter::All, bytes),
                b'e' => model.set_filter(Filter::Equal, bytes),
                b'f' => model.advance_format(),
                0x10 => model.move_by(bytes, -1),
                0x0e => model.move_by(bytes, 1),
                b'n' => model.move_by(bytes, PAGE_ROWS as i32),
                b'p' => model.move_by(bytes, -(PAGE_ROWS as i32)),
                b'g' => model.edge(bytes, false),
                b'l' => model.edge(bytes, true),
                b'j' | b'k' => {
                    if !model.region(bytes, key == b'k') { return b"NO FURTHER DIFF REGION"; }
                }
                _ => {}
            }
            b""
        });
        self.set_preview(status);
    }

    fn reader_tool_key(&mut self, key: u8) {
        self.preview_len = 0;
        if key == b'\t' {
            self.page = match self.page { Page::ReaderMatchRange => Page::ReaderMatches, Page::ReaderLines=>Page::ReaderInfo, Page::ReaderLineFilter(_,origin)=>match origin{Some((rank,filter))=>Page::ReaderLineList(rank,filter),None=>Page::ReaderLines}, Page::ReaderLineList(..)=>Page::ReaderLines, Page::ReaderLineRange(index,filter)=>Page::ReaderLineList(self.reader.filtered_line_near(filter,index),filter), Page::ReaderTrail(_) => Page::ReaderJump, Page::ReaderSearchRules(_)=>Page::ReaderSearch, Page::ReaderRangePreview(_,_,source)=>match source{RangeSource::Line(index,filter)=>Page::ReaderLineRange(index,filter),RangeSource::Match=>Page::ReaderMatchRange,RangeSource::Marked=>Page::ReaderRange}, Page::ReaderChecksum{from_range,..}=>if from_range{Page::ReaderRange}else{Page::ReaderInfo}, Page::ReaderPreviewChecksum(encoding,page,source)=>Page::ReaderRangePreview(encoding,page,source), _ => Page::Reader };
            return;
        }
        match self.page {
            Page::ReaderLines=>{
                if let Some(summary)=self.reader.line_summary(){
                    if key==b'l'&&summary.lines>0{self.page=Page::ReaderLineList(self.reader.logical_line_at_location(),LineFilter::All);}
                    if key==b'g'{if let Some(index)=summary.longest_index{self.page=Page::ReaderLineList(index,LineFilter::All);}}
                    if key==b'f'{self.page=Page::ReaderLineFilter(0,None);}
                }
            },
            Page::ReaderLineFilter(group,origin)=>{
                if (group==0&&key==b'n')||(group!=0&&key==b'p'){self.page=Page::ReaderLineFilter(if group==0{1}else{0},origin);}
                else if let Some((filter,_,_))=crate::files_browser_view::line_filter_choices(group).into_iter().find(|&(_,k,_)|k==key){
                    let index=origin.and_then(|(rank,old)|self.reader.filtered_line(old,rank)).map_or_else(||self.reader.logical_line_at_location(),|(index,_)|index);
                    self.page=Page::ReaderLineList(self.reader.filtered_line_near(filter,index),filter);
                }
            },
            Page::ReaderLineList(cursor,filter)=>{
                if key==b'f'{self.page=Page::ReaderLineFilter(0,Some((cursor,filter)));return;}
                let total=self.reader.filtered_line_count(filter);
                if total==0{return;}
                let last=total-1;
                let selected=self.reader.filtered_line(filter,cursor);
                self.page=match key{
                    0x10=>Page::ReaderLineList(cursor.saturating_sub(1).min(last),filter),
                    0x0e=>Page::ReaderLineList((cursor+1).min(last),filter),
                    b'n'=>Page::ReaderLineList((cursor+PAGE_ROWS).min(last),filter),
                    b'p'=>Page::ReaderLineList(cursor.saturating_sub(PAGE_ROWS).min(last),filter),
                    b'g'=>Page::ReaderLineList(0,filter),b'e'=>Page::ReaderLineList(last,filter),
                    b'c'=>Page::ReaderLineList(self.reader.filtered_line_near(filter,self.reader.logical_line_at_location()),filter),
                    b'r'=>selected.filter(|(_,line)|line.bytes()!=0).map_or(self.page,|(index,_)|Page::ReaderLineRange(index,filter)),
                    b'\n'|b'\r' if selected.is_some_and(|(index,_)|self.reader.jump_logical_line(index))=>{self.set_preview(b"LINE SELECTED");Page::Reader},
                    _=>self.page,
                };
            },
            Page::ReaderLineRange(index,filter)=>{
                if key==b'i'&&self.reader.logical_line_span(index).is_some(){
                    self.page=Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Line(index,filter));
                }else if matches!(key,b'\r'|b'\n')&&self.reader.mark_logical_line(index){
                    self.page=Page::ReaderRange;self.set_preview(b"LINE RANGE SELECTED");
                }
            },
            Page::ReaderJump => match key {
                b'b' => self.reader.choose_jump(JumpUnit::Byte),
                b'r' => self.reader.choose_jump(JumpUnit::Row),
                b'p' => self.reader.choose_jump(JumpUnit::Percent),
                b'l' => self.reader.choose_jump(JumpUnit::Line),
                b'h' => { self.page = Page::ReaderTrail(self.reader.tools.visit_position().0.saturating_sub(1)); }
                b'c' => { self.reader.clear_travel(); self.set_preview(b"LOCATIONS CLEARED"); }
                b'\n' => {
                    if self.reader.submit_jump() {
                        self.page = Page::Reader;
                        self.set_preview(b"LOCATION SELECTED");
                    } else { self.set_preview(b"TARGET OUT OF RANGE"); }
                }
                k => self.reader.digit(k),
            },
            Page::ReaderTrail(cursor) => {
                let last = self.reader.tools.visit_position().1.saturating_sub(1);
                self.page = match key {
                    0x10 => Page::ReaderTrail(cursor.saturating_sub(1)),
                    0x0e => Page::ReaderTrail((cursor + 1).min(last)),
                    b'n' => Page::ReaderTrail((cursor+PAGE_ROWS).min(last)),
                    b'p' => Page::ReaderTrail(cursor.saturating_sub(PAGE_ROWS)),
                    b'g' => Page::ReaderTrail(0),
                    b'e' => Page::ReaderTrail(last),
                    b'\n' if self.reader.select_visit(cursor) => { self.set_preview(b"LOCATION RESTORED"); Page::Reader }
                    _ => self.page,
                };
            }
            Page::ReaderSearchRules(page)=>{
                if key==b'n'{self.page=Page::ReaderSearchRules((page+1)%3);}
                else if page==2{
                    let rule=match key{b'l'=>Some(MatchRule::WholeLine),b'b'=>Some(MatchRule::LineStart),b'e'=>Some(MatchRule::LineEnd),_=>None};
                    if let Some(rule)=rule{self.reader.change_rule(rule);self.page=Page::ReaderSearch;}
                }
            },
            Page::ReaderSearch => match key {
                b'm'=>self.page=Page::ReaderSearchRules(0),
                b'x' => self.reader.toggle_case(),
                b'a' => self.reader.change_rule(MatchRule::Anywhere),
                b'w' => self.reader.change_rule(MatchRule::Word),
                b'p' => self.reader.change_rule(MatchRule::Prefix),
                b's' => self.reader.change_rule(MatchRule::Suffix),
                b'l'=>self.reader.change_rule(MatchRule::WholeLine),b'b'=>self.reader.change_rule(MatchRule::LineStart),b'e'=>self.reader.change_rule(MatchRule::LineEnd),
                b'y' => self.reader.set_page_scope(true),
                b'u' => self.reader.set_page_scope(false),
                _ => {}
            },
            Page::ReaderMatches => match key {
                0x10 => self.reader.move_match_cursor(-1),
                0x0e => self.reader.move_match_cursor(1),
                b'n' => self.reader.move_match_cursor(PAGE_ROWS as i32),
                b'p' => self.reader.move_match_cursor(-(PAGE_ROWS as i32)),
                b'g' => self.reader.move_match_cursor(-128),
                b'e' => self.reader.move_match_cursor(128),
                b'c' => {
                    if !self.reader.nearest_match_cursor(){self.set_preview(b"NO MATCH TO SELECT");}
                },
                b'r' => {
                    if self.reader.match_cursor_span().is_some() {
                        self.page = Page::ReaderMatchRange;
                    } else { self.set_preview(b"NO MATCH TO SELECT"); }
                }
                b'\n' => {
                    if self.reader.commit_match_cursor() {
                        self.page = Page::Reader;
                    } else { self.set_preview(b"NO MATCH TO SELECT"); }
                }
                _ => {}
            },
            Page::ReaderMatchRange => {
                if key==b'i'&&self.reader.match_cursor_span().is_some(){
                    self.page=Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Match);
                }else if matches!(key, b'\r' | b'\n') && self.reader.mark_match_cursor_range() {
                    self.page = Page::ReaderRange;
                    self.set_preview(b"MATCH RANGE SELECTED");
                }
            }
            Page::ReaderRangePreview(encoding,page,source)=>{
                if let Some(window)=self.reader.preview_window(source,encoding,page){
                    let next=match key{
                        b'n'|0x0e=>Page::ReaderRangePreview(encoding,(window.page+1)%window.pages,source),
                        b'p'|0x10=>Page::ReaderRangePreview(encoding,window.page.saturating_sub(1),source),
                        b'g'=>Page::ReaderRangePreview(encoding,0,source),
                        b'e'=>Page::ReaderRangePreview(encoding,window.pages-1,source),
                        b'i' if source!=RangeSource::Marked=>Page::ReaderPreviewChecksum(encoding,window.page,source),
                        b'x'=>{
                            let mode=if encoding==RangeEncoding::Hex{RangeEncoding::Decimal}else{RangeEncoding::Hex};
                            Page::ReaderRangePreview(mode,window.page*encoding.page_bytes()/mode.page_bytes(),source)
                        }
                        _=>self.page,
                    };
                    self.page=next;
                }
            }
            Page::ReaderChecksum{from_range,..}=>{
                if matches!(key,b'r'|b's'){self.page=Page::ReaderChecksum{range:key==b'r',from_range};}
            }
            Page::ReaderRange => {
                if key==b'i'{self.page=Page::ReaderChecksum{range:true,from_range:true};return;}
                if key==b'p'{self.page=Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Marked);return;}
                let message: &[u8] = match key {
                    b's' => if self.reader.mark_range(false) { b"RANGE START SET".as_slice() } else { b"NO BYTES" },
                    b'e' => if self.reader.mark_range(true) { b"RANGE END SET".as_slice() } else { b"SET START FIRST" },
                    b'c' => { self.reader.clear_range(); b"RANGE CLEARED" }
                    b'x' => if self.reader.swap_range() { b"RANGE ENDS SWAPPED".as_slice() } else { b"SET BOTH ENDS" },
                    b'g' | b'l' => if self.reader.jump_range(key == b'l') {
                        self.page = Page::Reader;
                        b"RANGE ENDPOINT".as_slice()
                    } else { b"NO RANGE ENDPOINT" },
                    _ => b"",
                };
                self.set_preview(message);
            },
            _ => {}
        }
    }

    fn open_reader(&mut self, reload: bool) {
        let Some(entry) = self.model.selected() else { self.set_preview(b"NO SELECTED FILE"); return; };
        if entry.directory { self.set_preview(b"FOLDER NO TEXT PREVIEW"); return; }
        let mut path = [0; 24];
        let n = entry.name.path(&mut path);
        let mut bytes = [0; 256];
        let Some(count) = read_preview(entry, &path[..n], &mut bytes, LIMIT + 1) else {
            self.reader = Reader::new();
            self.page = Page::Listing;
            self.set_preview(b"READER UNAVAILABLE");
            return;
        };
        self.reader.load(&bytes[..count], reload);
        self.page = Page::Reader;
        self.preview_len = 0;
        if reload { self.set_preview(b"READER RELOADED"); }
    }

    fn open_preview(&mut self) {
        let Some(entry) = self.model.selected() else { self.set_preview(b"NO SELECTED FILE"); return; };
        if entry.directory { self.set_preview(b"FOLDER NO TEXT PREVIEW"); return; }
        let mut path = [0; 24];
        let n = entry.name.path(&mut path);
        let mut bytes = [0; 256];
        match read_preview(entry, &path[..n], &mut bytes, 21) {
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
            let fill = r029_command(1,1,PAD_X,0,BROWSE_WIDTH,OVERLAY_HEIGHT,0x00f7faff,&[]);
            let Ok(base) = Command::parse(&fill) else { return false; };
            commands[0] = base;
            let preview = if self.preview_len == 0 { SPACE } else { &self.preview[..self.preview_len] };
            for (i, (y, field)) in FIELD_ROWS.iter().copied().zip(match self.page {
                Page::Listing if self.filter_draft.is_some_and(FilterDraft::rejected)=>crate::files_browser_view::rejected_filter_fields(&self.model),
                Page::Listing => fields(&self.model, self.listing_status, self.filter_draft.is_some(), preview),
                Page::Bookmark => bookmark_fields(&self.model, self.listing_status, preview),
                Page::Shortlist => shortlist_fields(&self.model, self.listing_status, preview),
                Page::ShortlistBatch(plan)=>shortlist_batch_fields(plan,self.listing_status),
                Page::ShortlistOrder(plan)=>shortlist_order_fields(plan),
                Page::ShortlistHelp=>shortlist_help_fields(),
                Page::BookmarkRules | Page::ShortlistRules => entry_rule_fields(&self.model, self.listing_status, self.page == Page::BookmarkRules, preview),
                Page::SavedViews => saved_view_fields(&self.model, self.listing_status, preview),
                Page::SavedViewOptions => saved_view_options_fields(&self.model),
                Page::SavedViewRecovery => saved_view_recovery_fields(&self.model, self.listing_status, preview),
                Page::SavedViewUpdateRules => saved_view_update_rules_fields(&self.model),
                Page::SavedViewCurrent => saved_view_current_fields(&self.model, self.listing_status),
                Page::SavedViewPreview => saved_view_preview_fields(&self.model, self.listing_status),
                Page::SavedViewName => saved_view_name_fields(self.view_name),
                Page::SavedViewChange { clear, done } => saved_view_change_fields(&self.model, self.listing_status, clear, done),
                Page::SavedViewImpact => saved_view_impact_fields(&self.model, self.listing_status),
                Page::SavedViewCriteria => saved_view_criteria_fields(&self.model),
                Page::SavedViewRuleDetail(updating,filters)=>saved_view_rule_detail_fields(&self.model,updating,filters),
                page @ (Page::SavedViewShown | Page::SavedViewHidden) =>
                    saved_view_entry_fields(&self.model, self.listing_status, page == Page::SavedViewShown, self.listing_tool_index),
                Page::Overview => overview_fields(&self.model, self.listing_status),
                Page::ViewChoices(second)=>sort_mode_fields(&self.model,self.listing_status,second),
                Page::JumpResult => jump_result_fields(&self.model, self.listing_status, preview),
                Page::ExtensionGroups => extension_group_fields(&self.model, self.listing_status, self.listing_tool_index),
                Page::ListingChanges => listing_change_fields(&self.model, self.listing_status, self.listing_tool_index),
                Page::ListingChangeSummary => listing_change_summary_fields(&self.model, self.listing_status),
                page if page.is_reader() => reader_fields(&self.reader, page, self.model.selected(), preview),
                page => extra_fields::render(&self.model, page),
            }).enumerate() {
                let packet = r029_command(1,2,FIELD_X,y,FIELD_WIDTH,FIELD_HEIGHT,FILES_INK,field.bytes());
                let Ok(draw) = Command::parse(&packet) else { return false; };
                commands[i+1] = draw;
            }
            commands.len()
        } else { 0 };
        let Some(state) = State::from_commands(1,&commands[..count]) else { return false; };
        let dirty = Dirty { x:PAD_X,y:0,width:BROWSE_WIDTH,height:OVERLAY_HEIGHT };
        let canvas = unsafe { &mut *core::ptr::addr_of_mut!(APP_CANVAS.pixels) };
        if !state.raster_canvas(dirty, canvas, NATIVE_CANVAS_WIDTH) { return false; }
        let mut publish = Request::new(PUBLISH_CANVAS,1);
        publish.x = dirty.x; publish.y = dirty.y;
        publish.width = dirty.width; publish.height = dirty.height;
        app_pixel_call(publish) == 0
    }
}

fn read_preview(entry: Entry, path: &[u8], bytes: &mut [u8; 256], limit: usize) -> Option<usize> {
    if entry.directory { return None; }
    let fd = file_handle_call(1,path,0,1,bytes,0);
    if fd == 0 || fd == u64::MAX { return None; }
    let got_lease = file_handle_call(34,b"",fd,0,bytes,0) == 0;
    let count = if got_lease {
        collect_snapshot(&mut bytes[..limit], |chunk, requested| {
            let n = file_handle_call(2,b"",fd,0,chunk,requested);
            (n <= requested as u64).then_some(n as usize)
        })
    } else { None };
    let released = !got_lease || file_handle_call(36,b"",fd,0,bytes,0) == 0;
    let closed = file_handle_call(5,b"",fd,0,bytes,0) == 0;
    if released && closed { count } else { None }
}
