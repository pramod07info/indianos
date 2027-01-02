//! Bounded, session-only reader over a snapshot acquired by the existing Files service.
#[path = "files_reader_compare.rs"]
pub mod compare;
#[path = "files_reader_inspect.rs"]
pub mod inspect;
#[path = "files_reader_lines.rs"]
pub mod lines;
pub const LIMIT: usize = 128;
pub const SEARCH_LIMIT: usize = 12;
pub const TEXT_WIDTH: usize = 20;
pub const PAGE_ROWS: usize = 3;
const HEX_WIDTH: usize = 4;
const VISITS: usize = 8;

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum JumpUnit { Byte, Row, Percent, Line }
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum MatchRule { Anywhere, Word, Prefix, Suffix, WholeLine, LineStart, LineEnd }

pub struct Tools {
    pub jump_unit: JumpUnit,
    pub jump: [u8; 3],
    pub jump_len: usize,
    pub jump_invalid:bool,
    pub exact_case: bool,
    pub rule: MatchRule,
    pub page_scope: Option<Span>,
    pub anchor: Option<usize>,
    pub end: Option<usize>,
    visits: [usize; VISITS],
    visit_count: usize,
    visit_cursor: usize,
}

impl Tools {
    const fn new() -> Self {
        Self { jump_unit: JumpUnit::Byte, jump: [0; 3], jump_len: 0, jump_invalid:false, exact_case: false,
            rule: MatchRule::Anywhere, page_scope: None, anchor: None, end: None,
            visits: [0; VISITS], visit_count: 0, visit_cursor: 0 }
    }
    fn remember(&mut self, offset: usize) {
        if self.visit_count > 0 {
            if self.visits[self.visit_cursor] == offset { return; }
            self.visit_count = self.visit_cursor + 1;
        }
        if self.visit_count == VISITS {
            self.visits.copy_within(1..VISITS, 0);
            self.visit_count -= 1;
        }
        self.visits[self.visit_count] = offset;
        self.visit_cursor = self.visit_count;
        self.visit_count += 1;
    }
    pub fn visit_at(&self, index: usize) -> Option<usize> {
        (index < self.visit_count).then(|| self.visits[index])
    }
    /// Resolve one visible history row without mutating the reader or history.
    pub fn visible_visit(&self,cursor:usize,row:usize)->Option<usize>{
        if row>=PAGE_ROWS||cursor>=self.visit_count{return None;}
        let index=cursor/PAGE_ROWS*PAGE_ROWS+row;
        self.visit_at(index).map(|_|index)
    }
    pub fn visit_position(&self) -> (usize, usize) {
        (if self.visit_count == 0 { 0 } else { self.visit_cursor + 1 }, self.visit_count)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode { Text, Hex }
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Span { pub start: u8, pub end: u8 }
impl Span {
    pub fn start(self) -> usize { usize::from(self.start) }
    pub fn range(self) -> core::ops::Range<usize> { self.start()..usize::from(self.end) }
}

/// A diagnostic CRC-32/ISO-HDLC of captured bytes only. This is not a
/// cryptographic proof, and a clipped capture never claims a whole-file hash.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CaptureChecksum{
    pub start:usize,
    pub len:usize,
    pub crc32:u32,
    pub clipped:bool,
}
fn capture_crc32(bytes:&[u8])->u32{
    let mut crc=u32::MAX;
    for &byte in bytes{
        crc^=u32::from(byte);
        for _ in 0..8{
            crc=(crc>>1)^(0xedb8_8320 & 0u32.wrapping_sub(crc&1));
        }
    }
    !crc
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RangeEncoding{Hex,Decimal}
impl RangeEncoding{
    pub const fn row_bytes(self)->usize{match self{Self::Hex=>6,Self::Decimal=>4}}
    pub const fn page_bytes(self)->usize{self.row_bytes()*PAGE_ROWS}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RangeSource{Marked,Line(usize,lines::LineFilter),Match}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct RangeWindow{
    pub page:usize,
    pub pages:usize,
    pub rows:[Option<Span>;PAGE_ROWS],
}
pub struct Reader {
    bytes: [u8; LIMIT],
    len: usize,
    clipped: bool,
    text: bool,
    mode: Mode,
    current: usize,
    query: [u8; SEARCH_LIMIT],
    query_len: usize,
    query_backup:Option<([u8;SEARCH_LIMIT],usize,Option<usize>)>,
    query_invalid:bool,
    editing: bool,
    hit: Option<usize>,
    match_cursor: usize,
    mode_anchor: Option<usize>,
    mark: Option<usize>,
    pub tools: Tools,
    pub comparison: compare::Compare,
    pub inspector: inspect::Inspector,
}

impl Reader {
    pub const fn new() -> Self {
        Self { bytes: [0; LIMIT], len: 0, clipped: false, text: true, mode: Mode::Text,
            current: 0, query: [0; SEARCH_LIMIT], query_len: 0, query_backup:None, query_invalid:false, editing: false,
            hit: None, match_cursor: 0, mode_anchor: None, mark: None, tools: Tools::new(), comparison: compare::Compare::new(), inspector: inspect::Inspector::new() }
    }

    pub fn load(&mut self, input: &[u8], reload: bool) {
        let old_mode = self.mode;
        let offset = self.mode_anchor.unwrap_or_else(|| self.selected_offset());
        let query=if reload{self.query_backup.map(|(q,n,_)|(q,n)).unwrap_or((self.query,self.query_len))}else{([0;SEARCH_LIMIT],0)};
        let old_case = self.tools.exact_case;
        let old_rule = self.tools.rule;
        let comparison = if reload {
            core::mem::replace(&mut self.comparison, compare::Compare::new())
        } else { compare::Compare::new() };
        *self = Self::new();
        self.comparison = comparison;
        if reload { self.tools.exact_case = old_case; self.tools.rule = old_rule; }
        self.len = input.len().min(LIMIT);
        self.clipped = input.len() > LIMIT;
        self.bytes[..self.len].copy_from_slice(&input[..self.len]);
        self.text = self.bytes().iter().enumerate().all(|(i, &b)| match b {
            32..=126 | b'\n' | b'\t' => true,
            // At a clipped boundary the returned sentinel may still verify CRLF.
            b'\r' => input.get(i + 1) == Some(&b'\n'),
            _ => false,
        });
        self.mode = if !self.text || (reload && old_mode == Mode::Hex) { Mode::Hex } else { Mode::Text };
        (self.query, self.query_len) = query;
        if reload { self.seek_offset(offset); }
        self.with_comparison(|model, bytes, _| model.reconcile(bytes));
    }

    pub fn bytes(&self) -> &[u8] { &self.bytes[..self.len] }
    pub fn clipped(&self) -> bool { self.clipped }
    pub fn text_available(&self) -> bool { self.text }
    pub fn mode(&self) -> Mode { self.mode }
    pub fn selected(&self) -> usize { self.current }
    pub fn query(&self) -> &[u8] { &self.query[..self.query_len] }
    pub fn editing(&self) -> bool { self.editing }
    pub fn query_invalid(&self)->bool{self.query_invalid}
    pub fn hit(&self) -> Option<usize> { self.hit }
    pub fn bookmark(&self) -> Option<usize> { self.mark }

    fn rows(&self)->lines::Rows<'_>{lines::Rows::new(self.bytes(),self.clipped,self.mode==Mode::Hex)}
    pub fn spans(&self) -> ([Span; LIMIT], usize) {
        let mut out=[Span::default();LIMIT];let mut count=0;
        for row in self.rows(){out[count]=row;count+=1;}
        (out,count)
    }
    /// Collect just the active three visible visual rows plus total count.
    pub fn visible_rows(&self)->([Span;PAGE_ROWS],usize){
        let mut visible=[Span::default();PAGE_ROWS];
        let start=self.current/PAGE_ROWS*PAGE_ROWS;
        let mut count=0;
        for span in self.rows(){
            if count>=start&&count-start<PAGE_ROWS{visible[count-start]=span;}
            count+=1;
        }
        (visible,count)
    }
    fn row_count(&self)->usize{self.rows().count()}
    fn row_at(&self,rank:usize)->Option<Span>{self.rows().nth(rank)}
    fn row_rank(&self,offset:usize)->usize{
        self.rows().enumerate().take_while(|(_,row)|row.start()<=offset).last().map_or(0,|(rank,_)|rank)
    }

    pub fn line_summary(&self)->Option<lines::LineSummary>{
        self.text.then(||lines::summary(self.bytes(),self.clipped))
    }
    pub fn logical_line(&self,index:usize)->Option<lines::Line>{
        if !self.text{return None;}lines::Lines::new(self.bytes(),self.clipped).nth(index)
    }
    fn filtered_lines(&self,filter:lines::LineFilter)->impl Iterator<Item=(usize,lines::Line)>+'_ {
        let bytes=if self.text{self.bytes()}else{&[]};
        lines::Lines::new(bytes,self.clipped).enumerate().filter(move|&(_,line)|filter.accepts(line))
    }
    pub fn filtered_line(&self,filter:lines::LineFilter,rank:usize)->Option<(usize,lines::Line)>{
        self.filtered_lines(filter).nth(rank)
    }
    pub fn filtered_line_count(&self,filter:lines::LineFilter)->usize{
        self.filtered_lines(filter).count()
    }
    /// Nearest filtered rank to an absolute logical line, stable toward
    /// the earlier line on equal distance. No selection changes here.
    pub fn filtered_line_near(&self,filter:lines::LineFilter,index:usize)->usize{
        self.filtered_lines(filter).enumerate().min_by_key(|&(_, (i,_))|i.abs_diff(index)).map_or(0,|(rank,_)|rank)
    }
    pub fn logical_line_at_location(&self)->usize{
        if !self.text{return 0;}
        let current=self.location();
        lines::Lines::new(self.bytes(),self.clipped).enumerate().take_while(|(_,l)|l.content.start()<=current).last().map_or(0,|(i,_)|i)
    }
    pub fn jump_logical_line(&mut self,index:usize)->bool{
        let Some(line)=self.logical_line(index)else{return false;};
        self.go_to(line.content.start());true
    }
    /// A line's content excludes LF/CRLF. An empty line cannot replace
    /// an existing closed range; clipped tails mark only captured content.
    pub fn logical_line_span(&self,index:usize)->Option<(usize,usize)>{
        let line=self.logical_line(index)?;let range=line.content.range();
        (!range.is_empty()).then(||(range.start,range.end-1))
    }
    pub fn mark_logical_line(&mut self,index:usize)->bool{
        let Some((start,end))=self.logical_line_span(index)else{return false;};
        self.go_to(start);self.tools.anchor=Some(start);self.tools.end=Some(end);true
    }
    pub fn selected_offset(&self) -> usize {
        self.row_at(self.current).map_or(0,Span::start)
    }

    fn seek_offset(&mut self, offset: usize) {
        self.current=self.row_rank(offset);
    }

    pub fn toggle_mode(&mut self) -> bool {
        if !self.text { return false; }
        let offset = self.hit.or(self.mode_anchor).unwrap_or_else(|| self.selected_offset());
        self.mode_anchor = Some(offset);
        self.mode = match self.mode { Mode::Text => Mode::Hex, Mode::Hex => Mode::Text };
        self.seek_offset(offset);
        true
    }

    pub fn move_by(&mut self, delta: i32) {
        let count=self.row_count();
        self.current = (self.current as i32).saturating_add(delta).clamp(0, count.saturating_sub(1) as i32) as usize;
        self.hit = None;
        self.mode_anchor = None;
    }
    /// The three displayed rows select only a captured text/hex row on
    /// the current page. Blank rows and a query edit are inert.
    pub fn select_visible_row(&mut self,slot:usize)->bool{
        if self.editing||slot>=PAGE_ROWS{return false;}
        let count=self.row_count();
        let rank=self.current/PAGE_ROWS*PAGE_ROWS+slot;
        if rank>=count{return false;}
        if rank!=self.current{self.move_by(rank as i32-self.current as i32);}
        true
    }
    pub fn jump_edge(&mut self, last: bool) {
        self.current = if last { self.row_count().saturating_sub(1) } else { 0 };
        self.hit = None;
        self.mode_anchor = None;
    }

    pub fn begin_query(&mut self){
        if self.editing{return;}
        self.query_backup=Some((self.query,self.query_len,self.hit));
        self.editing=true;self.query_invalid=false;self.hit=None;
    }
    pub fn finish_query(&mut self)->bool{
        if self.query_invalid{return false;}
        self.editing=false;self.query_backup=None;true
    }
    pub fn cancel_query(&mut self){
        if let Some((query,len,hit))=self.query_backup.take(){self.query=query;self.query_len=len;self.hit=hit;}
        self.editing=false;self.query_invalid=false;
    }
    pub fn query_key(&mut self,key:u8){
        match key{
            8|127=>{
                if self.query_invalid{self.query_invalid=false;}
                else{self.query_len=self.query_len.saturating_sub(1);self.query[self.query_len]=0;}
            },
            k if k.is_ascii_alphanumeric()||matches!(k,b'.'|b'-'|b'_')=>{
                if self.query_invalid{return;}
                if self.query_len==SEARCH_LIMIT{self.query_invalid=true;}
                else{self.query[self.query_len]=k;self.query_len+=1;}
            },
            _=>{},
        }
    }
    pub fn clear_query(&mut self) {
        self.query.fill(0);
        self.query_len=0;self.query_invalid=false;self.query_backup=None;self.editing=false;
        self.hit=None;
    }
    fn word_byte(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'_' }
    fn in_query_scope(&self, start: usize) -> bool {
        self.tools.page_scope.is_none_or(|scope| start >= scope.start() && start + self.query_len <= usize::from(scope.end))
    }
    fn query_match(&self, start: usize) -> bool {
        self.in_query_scope(start) && self.query_matches_bytes(start)
    }
    fn query_matches_bytes(&self,start:usize)->bool {
        if self.query_invalid{return false;}
        let end = start + self.query_len;
        let candidate = &self.bytes()[start..end];
        if if self.tools.exact_case { candidate != self.query() }
            else { !candidate.eq_ignore_ascii_case(self.query()) } { return false; }
        let begins = start == 0 || !Self::word_byte(self.bytes[start - 1]);
        let ends = end == self.len || !Self::word_byte(self.bytes[end]);
        match self.tools.rule {
            MatchRule::Anywhere => true,
            MatchRule::Word => begins && ends,
            MatchRule::Prefix => begins,
            MatchRule::Suffix => ends,
            rule=>{
                if !self.text{return false;}
                let line_start=start==0||self.bytes[start-1]==b'\n';
                let line_end=if end==self.len{!self.clipped}
                    else{self.bytes[end]==b'\n'||self.bytes[end]==b'\r'&&end+1<self.len&&self.bytes[end+1]==b'\n'};
                match rule{MatchRule::WholeLine=>line_start&&line_end,MatchRule::LineStart=>line_start,MatchRule::LineEnd=>line_end,_=>false}
            },
        }
    }
    pub fn set_page_scope(&mut self, use_page: bool) {
        self.hit = None;
        if !use_page { self.tools.page_scope = None; return; }
        self.tools.page_scope = Some(self.visible_page_span());
    }
    fn visible_page_span(&self) -> Span {
        let start=self.current/PAGE_ROWS*PAGE_ROWS;
        let mut rows=self.rows().skip(start).take(PAGE_ROWS);
        let Some(first)=rows.next()else{return Span::default();};
        Span{start:first.start,end:rows.last().map_or(first.end,|last|last.end)}
    }
    fn inspection_range(&self) -> core::ops::Range<usize> {
        match self.inspector.scope {
            inspect::Scope::Snapshot => 0..self.len,
            inspect::Scope::Page => self.visible_page_span().range(),
            inspect::Scope::Range => {
                let (Some(a), Some(b)) = (self.tools.anchor, self.tools.end) else { return 0..0; };
                a.min(b)..a.max(b) + 1
            }
        }
    }
    pub fn inspection(&self) -> (&[u8], usize) {
        let range = self.inspection_range();
        (&self.bytes[range.clone()], range.start)
    }
    pub fn with_inspector<T>(&mut self, f: impl FnOnce(&mut inspect::Inspector, &[u8]) -> T) -> T {
        let range = self.inspection_range();
        f(&mut self.inspector, &self.bytes[range])
    }
    pub fn set_inspection_scope(&mut self, scope: inspect::Scope) -> bool {
        if scope == inspect::Scope::Range && self.selected_range().is_empty() { return false; }
        self.inspector.scope = scope;
        self.with_inspector(|model, bytes| model.reconcile(bytes));
        true
    }
    pub fn review_nearest_occurrence(&mut self) -> bool {
        let scope = self.inspection_range();
        let target = self.location().saturating_sub(scope.start);
        self.inspector.nearest_occurrence(&self.bytes[scope], target)
    }
    pub fn jump_current_occurrence(&mut self) -> bool {
        let Some(offset) = self.current_occurrence_offset() else { return false; };
        self.go_to(offset);
        true
    }
    pub fn current_occurrence_offset(&self) -> Option<usize> {
        let (bytes, start) = self.inspection();
        self.inspector.current_occurrence(bytes).map(|(_, _, local)| start + local)
    }
    // A one-byte session range is explicitly confirmed by the reader UI.
    // Resolve the absolute target before modifying the previous range, since
    // the existing range may itself be the active inspection scope.
    pub fn mark_current_occurrence(&mut self) -> bool {
        let Some(offset) = self.current_occurrence_offset() else { return false; };
        self.go_to(offset);
        self.tools.anchor = Some(offset);
        self.tools.end = Some(offset);
        true
    }
    pub fn current_occurrence_run(&self) -> Option<(usize, usize)> {
        let (bytes, start) = self.inspection();
        self.inspector.current_run(bytes).map(|(first, last)| (start + first, start + last))
    }
    /// A matching captured neighbor outside the selected inspection scope
    /// proves that the preview is scope-limited. A clipped capture ending
    /// at the run reports uncertainty instead of asserting a complete run.
    pub fn occurrence_run_boundary(&self, first:usize, last:usize) -> (bool,bool) {
        let scope=self.inspection_range();
        let value=self.inspector.selected;
        let scope_limited=(first==scope.start&&first>0&&self.bytes[first-1]==value)||
            (last+1==scope.end&&last+1<self.len&&self.bytes[last+1]==value);
        (scope_limited,self.clipped()&&last+1==self.len)
    }
    /// Resolve both endpoints before replacing a range which might also be
    /// the inspection scope. This only navigates the captured reader bytes.
    pub fn mark_current_occurrence_run(&mut self) -> bool {
        let Some((first, last)) = self.current_occurrence_run() else { return false; };
        self.go_to(first);
        self.tools.anchor = Some(first);
        self.tools.end = Some(last);
        true
    }
    pub fn jump_occurrence(&mut self, last: bool) -> bool {
        let (bytes, start) = self.inspection();
        let Some(local) = self.inspector.occurrence(bytes, last) else { return false; };
        self.go_to(local + start);
        true
    }

    pub fn change_rule(&mut self, rule: MatchRule) {
        self.tools.rule = rule;
        self.hit = None;
    }
    pub fn toggle_case(&mut self) { self.tools.exact_case = !self.tools.exact_case; self.hit = None; }
    pub fn choose_case(&mut self,exact:bool){
        if self.tools.exact_case!=exact{self.toggle_case();}
    }

    pub fn matches(&self) -> usize {
        if self.query_len == 0 { return 0; }
        let Some(last) = self.len.checked_sub(self.query_len) else { return 0; };
        (0..=last).filter(|&i| self.query_match(i)).count()
    }
    // Both totals use the same case and whole-snapshot word boundaries.
    // Only the captured page interval differs. No scope or selection changes.
    pub fn scope_match_counts(&self)->(usize,usize) {
        if self.query_len == 0 { return (0,0); }
        let Some(last)=self.len.checked_sub(self.query_len) else { return (0,0); };
        let mut scoped=0;let mut all=0;
        for offset in 0..=last {
            if self.query_matches_bytes(offset) {
                all+=1;
                if self.in_query_scope(offset){scoped+=1;}
            }
        }
        (scoped,all)
    }
    // The list cursor is separate from the reading position. Merely
    // inspecting a result must not change the selection or jump history.
    pub fn match_offset(&self, rank: usize) -> Option<usize> {
        if self.query_len == 0 { return None; }
        let last = self.len.checked_sub(self.query_len)?;
        (0..=last).filter(|&i| self.query_match(i)).nth(rank)
    }
    pub fn begin_match_list(&mut self) {
        let location = self.location();
        let total = self.matches();
        let before = (0..location.min(self.len)).filter(|&offset| {
            self.query_len > 0 && offset + self.query_len <= self.len && self.query_match(offset)
        }).count();
        self.match_cursor = if before < total { before } else { 0 };
    }
    pub fn match_cursor(&self) -> usize { self.match_cursor }
    /// Recenter the reviewed text-match start nearest the actual reader
    /// cursor, not the currently highlighted review row. Scope and query
    /// rule remain unchanged; ties reuse the byte-inspector ordinal rule.
    pub fn nearest_match_cursor(&mut self)->bool {
        if self.query_len==0{return false;}
        let Some(last)=self.len.checked_sub(self.query_len)else{return false;};
        let Some(rank)=inspect::nearest_rank((0..=last).filter(|&offset|self.query_match(offset)),self.location())else{return false;};
        self.match_cursor=rank;
        true
    }

    pub fn move_match_cursor(&mut self, delta: i32) {
        self.match_cursor = (self.match_cursor as i32).saturating_add(delta)
            .clamp(0, self.matches().saturating_sub(1) as i32) as usize;
    }
    /// Preview only a real match row in the currently displayed page.
    /// Do not change the reading position, matched offset or travel history.
    pub fn select_visible_match(&mut self,slot:usize)->bool{
        if slot>=PAGE_ROWS{return false;}
        let rank=self.match_cursor/PAGE_ROWS*PAGE_ROWS+slot;
        if self.match_offset(rank).is_none(){return false;}
        self.match_cursor=rank;true
    }
    pub fn commit_match_cursor(&mut self) -> bool {
        let Some(offset) = self.match_offset(self.match_cursor) else { return false; };
        self.go_to(offset);
        self.hit = Some(offset);
        true
    }
    // The preview and confirmation use the same validated match offsets.
    // No position or range is changed by reviewing a candidate.
    pub fn match_cursor_span(&self) -> Option<(usize, usize)> {
        let start = self.match_offset(self.match_cursor)?;
        Some((start, start + self.query_len.checked_sub(1)?))
    }
    pub fn mark_match_cursor_range(&mut self) -> bool {
        let Some((start, end)) = self.match_cursor_span() else { return false; };
        if !self.commit_match_cursor() { return false; }
        self.tools.anchor = Some(start);
        self.tools.end = Some(end);
        true
    }
    pub fn seek_match(&mut self, backward: bool) -> bool {
        if self.query_len == 0 { return false; }
        let Some(last) = self.len.checked_sub(self.query_len) else { return false; };
        let offset = self.hit.unwrap_or_else(|| self.selected_offset());
        let on_match = |i: &usize| self.query_match(*i);
        let found = if backward {
            (0..=last).rev().find(|&i| i < offset && on_match(&i))
                .or_else(|| (0..=last).rev().find(on_match))
        } else {
            (0..=last).find(|&i| (i > offset || (i == offset && self.hit.is_none())) && on_match(&i))
                .or_else(|| (0..=last).find(on_match))
        };
        if let Some(i) = found {
            self.seek_offset(i);
            self.hit = Some(i);
            self.mode_anchor = Some(i);
            true
        } else { false }
    }

    pub fn set_bookmark(&mut self) -> bool {
        if self.len == 0 { return false; }
        self.mark = Some(self.hit.or(self.mode_anchor).unwrap_or_else(|| self.selected_offset()));
        true
    }
    pub fn select_bookmark(&mut self) -> bool {
        let Some(offset) = self.mark else { return false; };
        self.seek_offset(offset);
        self.hit = None;
        self.mode_anchor = Some(offset);
        true
    }
    pub fn clear_bookmark(&mut self) -> bool { self.mark.take().is_some() }

    pub fn with_comparison<T>(&mut self, action: impl FnOnce(&mut compare::Compare, &[u8], bool) -> T) -> T {
        action(&mut self.comparison, &self.bytes[..self.len], self.clipped)
    }
    pub fn comparison_jump(&mut self) -> bool {
        let Some(offset) = self.comparison.selected_offset(self.bytes()) else { return false; };
        if offset >= self.len { return false; }
        self.go_to(offset);
        true
    }

    /// Inspecting the comparison never changes the reader. Explicitly jump
    /// or mark only when the complete run exists in the current snapshot.
    pub fn comparison_run_action(&mut self, end: bool, mark: bool) -> bool {
        let Some((first, last)) = self.comparison.selected_run(self.bytes()).and_then(|r| r.current_bounds()) else { return false; };
        if first > last || last >= self.len { return false; }
        self.go_to(if end && !mark { last } else { first });
        if mark {
            self.tools.anchor = Some(first);
            self.tools.end = Some(last);
        }
        true
    }

    pub fn location(&self) -> usize {
        self.hit.or(self.mode_anchor).unwrap_or_else(|| self.selected_offset())
    }
    fn go_to(&mut self, offset: usize) {
        let previous = self.location();
        self.tools.remember(previous);
        self.tools.remember(offset);
        self.present_offset(offset);
    }
    fn present_offset(&mut self, offset: usize) {
        self.seek_offset(offset);
        self.hit = None;
        self.mode_anchor = Some(offset);
    }

    pub fn choose_jump(&mut self, unit: JumpUnit) {
        self.tools.jump_unit = unit;
        self.tools.jump_len = 0;self.tools.jump_invalid=false;
    }
    pub fn digit(&mut self, key: u8) {
        match key {
            8 | 127 => {
                if self.tools.jump_invalid{self.tools.jump_invalid=false;}
                else{self.tools.jump_len=self.tools.jump_len.saturating_sub(1);}
            }
            b'0'..=b'9' if self.tools.jump_invalid=>{},
            b'0'..=b'9' if self.tools.jump_len < self.tools.jump.len() => {
                self.tools.jump[self.tools.jump_len] = key;
                self.tools.jump_len += 1;
            }
            b'0'..=b'9'=>self.tools.jump_invalid=true,
            _ => {}
        }
    }
    pub fn jump_target(&self) -> Option<usize> {
        if self.tools.jump_invalid||self.tools.jump_len == 0 || self.len == 0 { return None; }
        let value = self.tools.jump[..self.tools.jump_len].iter()
            .fold(0usize, |n, &digit| n * 10 + usize::from(digit - b'0'));
        let offset = match self.tools.jump_unit {
            JumpUnit::Byte if value < self.len => value,
            JumpUnit::Row if value > 0=>self.row_at(value-1)?.start(),
            JumpUnit::Percent if value <= 100 => (self.len - 1) * value / 100,
            JumpUnit::Line if value>0=>self.logical_line(value-1)?.content.start(),
            _ => return None,
        };
        Some(offset)
    }
    pub fn submit_jump(&mut self) -> bool {
        let Some(offset)=self.jump_target() else{return false;};
        self.go_to(offset);
        true
    }
    pub fn travel(&mut self, forward: bool) -> bool {
        if self.tools.visit_count == 0 { return false; }
        let cursor = self.tools.visit_cursor;
        let target = if forward { cursor.checked_add(1).filter(|&i| i < self.tools.visit_count) }
            else { cursor.checked_sub(1) };
        let Some(index) = target else { return false; };
        self.select_visit(index)
    }
    pub fn select_visit(&mut self, index: usize) -> bool {
        let Some(offset) = self.tools.visit_at(index).filter(|&offset| offset < self.len) else { return false; };
        self.tools.visit_cursor = index;
        self.present_offset(offset);
        true
    }
    pub fn clear_travel(&mut self) {
        self.tools.visit_count = 0;
        self.tools.visit_cursor = 0;
    }

    pub fn mark_range(&mut self, end: bool) -> bool {
        if self.len == 0 || (end && self.tools.anchor.is_none()) { return false; }
        let offset = self.location();
        if end { self.tools.end = Some(offset); }
        else { self.tools.anchor = Some(offset); self.tools.end = None; }
        true
    }
    pub fn swap_range(&mut self) -> bool {
        if self.tools.anchor.is_none() || self.tools.end.is_none() { return false; }
        core::mem::swap(&mut self.tools.anchor, &mut self.tools.end);
        true
    }
    pub fn jump_range(&mut self, end: bool) -> bool {
        let Some(offset) = (if end { self.tools.end } else { self.tools.anchor }) else { return false; };
        self.go_to(offset);
        true
    }
    pub fn clear_range(&mut self) { self.tools.anchor = None; self.tools.end = None; }
    /// Inspect either the exact existing capture or its inclusive marked range.
    /// No lease, read, selection, or range mutation is performed.
    pub fn capture_checksum(&self,range:bool)->Option<CaptureChecksum>{
        if range {self.preview_checksum(RangeSource::Marked)}
        else{self.checksum_slice(0,self.len)}
    }
    /// CRC32 of exactly the reviewed source content, not the current view
    /// page and not an unrelated marked range. Invalid spans fail closed.
    pub fn preview_checksum(&self,source:RangeSource)->Option<CaptureChecksum>{
        let (start,end)=self.preview_bounds(source)?;
        self.checksum_slice(start,end)
    }
    fn checksum_slice(&self,start:usize,end:usize)->Option<CaptureChecksum>{
        let bytes=self.bytes().get(start..end)?;
        Some(CaptureChecksum{start,len:bytes.len(),crc32:capture_crc32(bytes),clipped:self.clipped})
    }
    fn preview_bounds(&self,source:RangeSource)->Option<(usize,usize)>{
        let (start,end)=match source{
            RangeSource::Marked=>{
                let (a,b)=(self.tools.anchor?,self.tools.end?);
                (a.min(b),a.max(b))
            }
            RangeSource::Line(index,_)=>self.logical_line_span(index)?,
            RangeSource::Match=>self.match_cursor_span()?,
        };
        Some((start,end.checked_add(1)?))
    }
    /// A page of complete exact bytes within the existing marked endpoints;
    /// the reader cursor, history and selected range are never moved.
    pub fn range_window(&self,encoding:RangeEncoding,page:usize)->Option<RangeWindow>{
        self.preview_window(RangeSource::Marked,encoding,page)
    }
    /// Preview the logical line's captured content, never its terminator.
    pub fn line_window(&self,index:usize,encoding:RangeEncoding,page:usize)->Option<RangeWindow>{
        self.preview_window(RangeSource::Line(index,lines::LineFilter::All),encoding,page)
    }
    /// Exact captured bytes of the highlighted match, including original
    /// letter case. Do not commit the search location or alter an old mark.
    pub fn match_window(&self,encoding:RangeEncoding,page:usize)->Option<RangeWindow>{
        self.preview_window(RangeSource::Match,encoding,page)
    }
    pub fn preview_window(&self,source:RangeSource,encoding:RangeEncoding,page:usize)->Option<RangeWindow>{
        let (start,end)=self.preview_bounds(source)?;
        self.slice_window(start,end,encoding,page)
    }
    fn slice_window(&self,start:usize,end:usize,encoding:RangeEncoding,page:usize)->Option<RangeWindow>{
        let bytes=self.bytes().get(start..end)?;
        let pages=bytes.len().div_ceil(encoding.page_bytes());
        if pages==0{return None;}
        let page=page.min(pages-1);
        let mut rows=[None;PAGE_ROWS];
        for (line,row) in rows.iter_mut().enumerate(){
            let at=start+page*encoding.page_bytes()+line*encoding.row_bytes();
            if at>=end{break;}
            *row=Some(Span{start:at as u8,end:(at+encoding.row_bytes()).min(end) as u8});
        }
        Some(RangeWindow{page,pages,rows})
    }
    pub fn selected_range(&self) -> &[u8] {
        let (Some(a), Some(b)) = (self.tools.anchor, self.tools.end) else { return b""; };
        &self.bytes()[a.min(b)..=a.max(b)]
    }
}

// Native descriptor reads (action 2) permit a maximum of 72 bytes. Fill one
// bounded snapshot from the same leased handle without changing authority.
const TRANSFER_BYTES: usize = 72;
pub fn collect_snapshot(out: &mut [u8], mut read: impl FnMut(&mut [u8; 256], usize) -> Option<usize>) -> Option<usize> {
    let mut count = 0;
    let mut chunk = [0; 256];
    for dest in out.chunks_mut(TRANSFER_BYTES) {
        let Some(n) = read(&mut chunk, dest.len()).filter(|n| *n <= dest.len()) else {
            out.fill(0); // Do not retain a prefix assembled before a later error.
            return None;
        };
        dest[..n].copy_from_slice(&chunk[..n]);
        count += n;
        if n < dest.len() { break; } // Existing descriptor READ returns a short count only at EOF.
    }
    Some(count)
}
