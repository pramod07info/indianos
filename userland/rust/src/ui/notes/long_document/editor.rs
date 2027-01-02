//! Native four-field multiline Notes page model. Physical keys are the
//! existing bounded input codes; no new keyboard or renderer authority.
use super::{save_flow::{SaveFlow,Phase,ResultState},Name,Request,BODY_LIMIT,NAME_LIMIT};
use crate::terminal_fs::edit_note_name;
use super::{draft::BoundedDraft,document_view::{RowStream,locate_direct,stream_page,stream_offset,stream_count},large_save,large_request::{self,Ids},selection::{Selection,Clipboard},find::Find,navigation::GoTo};

pub trait DraftAccess{
    fn bytes(&self)->&[u8];fn cursor(&self)->usize;
    fn dirty(&self)->bool;fn place(&mut self,n:usize)->bool;fn insert(&mut self,b:u8)->bool;
    fn erase(&mut self,back:bool)->bool;fn undo(&mut self)->bool;fn redo(&mut self)->bool;
    fn vertical(&mut self,delta:i32)->bool;
    fn replace_range(&mut self,start:usize,end:usize,replacement:&[u8])->bool;
}
impl<const CAP:usize,const ROWS:usize> DraftAccess for BoundedDraft<CAP,ROWS>{
    fn bytes(&self)->&[u8]{self.bytes()}fn cursor(&self)->usize{self.cursor()}
    fn dirty(&self)->bool{self.dirty()}fn place(&mut self,n:usize)->bool{self.place(n)}
    fn insert(&mut self,b:u8)->bool{self.insert(b)}fn erase(&mut self,back:bool)->bool{self.erase(back)}
    fn undo(&mut self)->bool{self.undo()}fn redo(&mut self)->bool{self.redo()}
    fn vertical(&mut self,delta:i32)->bool{self.vertical(delta)}
    fn replace_range(&mut self,start:usize,end:usize,bytes:&[u8])->bool{self.replace_range(start,end,bytes)}
}
pub trait Flow{
    type Draft:DraftAccess;type Request:Copy+PartialEq;type Reply:?Sized;
    const LARGE:bool;
    fn open(name:Name,new:bool,bytes:&[u8])->Option<Self> where Self:Sized;
    fn name(&self)->Name;fn draft(&self)->&Self::Draft;
    fn edit(&mut self)->Option<&mut Self::Draft>;fn phase(&self)->Phase;
    fn preview(&mut self,id:u64)->bool;fn cancel_preview(&mut self)->bool;
    fn confirm(&mut self,key:u8)->Option<Self::Request>;
    fn begin_verify(&mut self,key:u8,id:u64)->Option<Self::Request>;
    fn receipt(&mut self,reply:&Self::Reply)->ResultState;
    fn verified(&mut self,reply:&Self::Reply)->ResultState;
}
impl Flow for SaveFlow{
    type Draft=super::draft::Draft;type Request=Request;type Reply=[u8];const LARGE:bool=false;
    fn open(name:Name,new:bool,bytes:&[u8])->Option<Self>{Self::open(name,new,bytes)}
    fn name(&self)->Name{self.name()}fn draft(&self)->&Self::Draft{self.draft()}
    fn edit(&mut self)->Option<&mut Self::Draft>{self.edit()}fn phase(&self)->Phase{self.phase()}
    fn preview(&mut self,_:u64)->bool{self.preview()}fn cancel_preview(&mut self)->bool{self.cancel_preview()}
    fn confirm(&mut self,key:u8)->Option<Request>{self.confirm(key)}
    fn begin_verify(&mut self,key:u8,_:u64)->Option<Request>{self.begin_verify(key)}
    fn receipt(&mut self,reply:&[u8])->ResultState{self.receipt(reply)}
    fn verified(&mut self,reply:&[u8])->ResultState{self.verified(reply)}
}
impl Flow for large_save::Save{
    type Draft=super::draft::LargerDraft;type Request=large_request::Request;
    type Reply=large_request::Reply;const LARGE:bool=true;
    fn open(name:Name,new:bool,bytes:&[u8])->Option<Self>{Self::open(name,new,bytes)}
    fn name(&self)->Name{self.name()}fn draft(&self)->&Self::Draft{self.draft()}
    fn edit(&mut self)->Option<&mut Self::Draft>{self.edit()}fn phase(&self)->Phase{self.phase()}
    fn preview(&mut self,id:u64)->bool{self.preview(id)}fn cancel_preview(&mut self)->bool{self.cancel_preview()}
    fn confirm(&mut self,key:u8)->Option<Self::Request>{self.confirm(key)}
    fn begin_verify(&mut self,key:u8,id:u64)->Option<Self::Request>{self.begin_verify(key,id)}
    fn receipt(&mut self,reply:&Self::Reply)->ResultState{self.receipt(*reply)}
    fn verified(&mut self,reply:&Self::Reply)->ResultState{self.verified(*reply)}
}

const CELLS:usize=22;
const UP:u8=0x10;
const DOWN:u8=0x0e;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum Screen{Edit,Tools,GoTo,Select,FindQuery,FindReview,CopyName,Preview,Waiting,Receipt,Uncertain,Verifying,Discard(bool)}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Action<R=Request>{Paint,Request(R),Return}

struct Fields{bytes:[[u8;CELLS];4],len:[usize;4]}
impl Fields{
    const fn empty()->Self{Self{bytes:[[0;CELLS];4],len:[0;4]}}
    fn set(&mut self,row:usize,text:&[u8]){
        assert!(text.len()<=CELLS);
        self.bytes[row].fill(0);
        self.bytes[row][..text.len()].copy_from_slice(text);self.len[row]=text.len();
    }
    fn prefixed(&mut self,row:usize,prefix:&[u8],suffix:&[u8]){
        let mut text=[0;CELLS];let n=prefix.len()+suffix.len();assert!(n<=CELLS);
        text[..prefix.len()].copy_from_slice(prefix);text[prefix.len()..n].copy_from_slice(suffix);
        self.set(row,&text[..n]);
    }
    fn fields(&self)->[&[u8];4]{core::array::from_fn(|row|&self.bytes[row][..self.len[row]])}
}
fn two(n:usize)->[u8;2]{[b'0'+(n/10%10) as u8,b'0'+(n%10) as u8]}
fn three(n:usize)->[u8;3]{[b'0'+(n/100%10) as u8,b'0'+(n/10%10) as u8,b'0'+(n%10) as u8]}
// Tools and Selection use the same bounded caret movement policy. Keeping
// a single native function avoids duplicating the large generic editor
// branch in the fixed-page terminal image.
#[inline(never)]
fn move_cursor<D:DraftAccess>(draft:&mut D,key:u8){
    match key{
        b'l'|b'L'=>{let n=draft.cursor().saturating_sub(1);draft.place(n);},
        b'r'|b'R'=>{let n=(draft.cursor()+1).min(draft.bytes().len());draft.place(n);},
        UP=>{draft.vertical(-1);},DOWN=>{draft.vertical(1);},_=>{},
    }
}

pub struct Editor<F:Flow=SaveFlow>{
    flow:F,copy:Option<F>,ids:Ids,display_large:bool,selection:Option<Selection>,clipboard:Clipboard,find:Find,goto:GoTo,copy_name:[u8;NAME_LIMIT],copy_len:usize,
    copy_blocked:bool,screen:Screen,view_page:usize,
    message:Option<&'static [u8]>,fields:Fields,
}
impl Editor<SaveFlow>{
    pub fn open(name:Name,new:bool,bytes:&[u8])->Option<Self>{Self::start(name,new,bytes)}
}
pub type LargeEditor=Editor<large_save::Save>;
impl LargeEditor{
    pub fn open_large(name:Name,new:bool,bytes:&[u8])->Option<Self>{Self::start(name,new,bytes)}
    pub fn open_compatible(name:Name,new:bool,bytes:&[u8])->Option<Self>{
        if bytes.len()>BODY_LIMIT{return None;}
        let mut editor=Self::start(name,new,bytes)?;
        editor.display_large=false;editor.render();Some(editor)
    }
}
impl<F:Flow> Editor<F>{
    fn start(name:Name,new:bool,bytes:&[u8])->Option<Self>{
        let mut editor=Self{flow:F::open(name,new,bytes)?,copy:None,ids:Ids::new(),display_large:F::LARGE,selection:None,clipboard:Clipboard::new(),find:Find::new(),goto:GoTo::new(),
            copy_name:[0;NAME_LIMIT],copy_len:0,copy_blocked:false,screen:Screen::Edit,
            view_page:0,message:None,fields:Fields::empty()};
        editor.render();Some(editor)
    }
    pub fn fields(&self)->[&[u8];4]{self.fields.fields()}
    pub fn document_rows(&self)->[bool;3]{
        match self.screen{
            Screen::Tools|Screen::GoTo=>[false;3],Screen::Select=>[false,true,true],Screen::FindQuery|Screen::FindReview=>[false,true,false],
            Screen::CopyName=>[false,true,false],
            _=>[true;3],
        }
    }
    /// Highlight only the selected bytes of the current two visible rows.
    /// No selection styling survives leaving the local selection screen.
    pub fn selection_masks(&self)->[u32;3]{
        let mut masks=[0;3];
        if self.screen!=Screen::Select{return masks;}
        let draft=self.flow.draft();
        let Some((start,end))=self.selection.and_then(|s|s.range(draft.bytes().len()))else{return masks;};
        if let Some((row,_))=locate_direct(draft.bytes(),draft.cursor()){
            let page=stream_page(draft.bytes(),row/2*2);
            for (index,row) in page.rows.into_iter().enumerate(){
                if let Some(row)=row{masks[index+1]=super::selection::row_mask(row,start,end);}
            }
        }
        masks
    }
    pub fn phase(&self)->Phase{self.copy.as_ref().unwrap_or(&self.flow).phase()}
    pub fn bytes(&self)->&[u8]{self.flow.draft().bytes()}
    fn start_review(&mut self){
        let flow=self.copy.as_ref().unwrap_or(&self.flow);
        let (row,_)=locate_direct(flow.draft().bytes(),flow.draft().cursor()).expect("cursor invariant");
        self.view_page=row/2;
    }
    fn change_page(&mut self,key:u8){
        let count=stream_count(self.copy.as_ref().unwrap_or(&self.flow).draft().bytes()).div_ceil(2);
        self.view_page=if key==UP{self.view_page.saturating_sub(1)}
            else{(self.view_page+1).min(count-1)};
    }
    fn render(&mut self){
        if self.screen==Screen::GoTo{
            let draft=self.flow.draft();let length=draft.bytes().len();
            let mut title=*b"GO BYTE 000/000";
            title[8..11].copy_from_slice(&three(draft.cursor()));title[12..15].copy_from_slice(&three(length));
            self.fields.set(0,&title);
            let mut input=*b"BYTE --- H HOME E END";
            let digits=self.goto.digits();input[5..5+digits.len()].copy_from_slice(digits);
            self.fields.set(1,&input);
            if let Some(target)=self.goto.target(length){
                if let Some((row,col))=super::document_view::locate_direct(draft.bytes(),target){
                    let mut preview=*b"ROW 000 COL 00 B/W";
                    preview[4..7].copy_from_slice(&three(row+1));preview[12..14].copy_from_slice(&two(col+1));
                    self.fields.set(2,if self.display_large{&preview}else{&preview[..14]});
                }else{self.fields.set(2,b"OFFSET OUT OF RANGE");}
            }else{self.fields.set(2,if self.goto.overflow(){b"MAX THREE DIGITS"}else if digits.is_empty(){if self.display_large{b"TYPE BYTE B/W WORD"}else{b"TYPE BYTE OFFSET"}}else{b"OFFSET OUT OF RANGE"});}
            self.fields.set(3,self.message.unwrap_or(b"ENT GO TAB BACK UP DN"));return;
        }
        if matches!(self.screen,Screen::FindQuery|Screen::FindReview){
            let text=self.flow.draft().bytes();let count=self.find.count(text);
            self.fields.set(1,self.find.query());
            if self.screen==Screen::FindQuery{
                self.fields.set(0,b"FIND IN DRAFT");
                if self.find.rejected(){
                    self.fields.set(2,b"MAX 20 USE BACKSPACE");
                    self.fields.set(3,b"NO REVIEW  TAB BACK");
                }else{
                    let mut label=*b"MATCHES 000";label[8..11].copy_from_slice(&three(count));self.fields.set(2,&label);
                    self.fields.set(3,self.message.unwrap_or(b"ENT REVIEW TAB BACK"));
                }
            }else{
                let mut title=*b"FIND 000/000";title[5..8].copy_from_slice(&three(self.find.rank(text)));
                title[9..12].copy_from_slice(&three(count));self.fields.set(0,&title);
                let mut label=*b"AT --- C OFF W OFF";
                if let Some((start,_))=self.find.selected(text){label[3..6].copy_from_slice(&three(start));}
                if self.find.exact(){label[9..12].copy_from_slice(b"ON ");}
                if self.find.whole_word(){label[15..18].copy_from_slice(b"ON ");}
                self.fields.set(2,&label);
                self.fields.set(3,self.message.unwrap_or(b"UP DN ENT SELECT TAB"));
            }
            return;
        }
        if self.screen==Screen::CopyName{
            self.fields.set(0,b"COPY LONG NOTE");
            self.fields.set(1,&self.copy_name[..self.copy_len]);
            self.fields.set(2,b"ORIGINAL STAYS OPEN");
            self.fields.set(3,self.message.unwrap_or(b"ENTER REVIEW TAB BACK"));
            return;
        }
        let is_copy=self.copy.is_some();
        let flow=self.copy.as_ref().unwrap_or(&self.flow);
        let name=flow.name();
        let title=match self.screen{
            Screen::Edit=>b"EDIT ".as_slice(),
            Screen::Preview|Screen::Waiting if is_copy=>b"COPY ",
            Screen::Preview|Screen::Waiting=>b"SAVE ",
            Screen::Receipt if is_copy=>b"COPIED ",
            Screen::Receipt=>b"SAVED ",Screen::Uncertain=>b"UNKNOWN ",Screen::Verifying=>b"VERIFY ",
            Screen::Discard(_)=>b"DISCARD ",Screen::Tools|Screen::GoTo|Screen::Select|Screen::FindQuery|Screen::FindReview|Screen::CopyName=>b"",
        };
        let draft=flow.draft();
        let (row,col)=locate_direct(draft.bytes(),draft.cursor()).expect("cursor invariant");
        if self.screen==Screen::Tools{
            if self.display_large{
                let mut title=*b"TOOLS R000 C00 C COPY";
                title[7..10].copy_from_slice(&three(row+1));title[12..14].copy_from_slice(&two(col+1));
                self.fields.set(0,&title);
            }else{
                let mut title=*b"TOOLS R00 C00 C COPY";title[7..9].copy_from_slice(&two(row+1));
                title[11..13].copy_from_slice(&two(col+1));self.fields.set(0,&title);
            }
            self.fields.set(1,b"L LEFT R RIGHT G GO");
            self.fields.set(2,if self.display_large{b"U UNDO Y REDO F FIND"}else{b"U UNDO Y REDO"});
            self.fields.set(3,self.message.unwrap_or(if self.display_large{b"UP/DN S SEL P PST TAB"}else{b"PREV NEXT TAB EDIT"}));
            return;
        }
        if self.screen==Screen::Select{
            let selected=self.selection.expect("selection invariant");
            let (start,end)=selected.range(draft.bytes().len()).unwrap_or((selected.anchor(),selected.anchor()));
            let mut label=*b"SEL 000-000 C COPY ALL";
            label[4..7].copy_from_slice(&three(start));label[8..11].copy_from_slice(&three(end));
            self.fields.set(0,&label);
        }else{self.fields.prefixed(0,title,name.as_bytes());}
        if self.screen==Screen::Edit{
            // Keep the exact name and a one-based insertion column visible;
            // the active row marker identifies which displayed line owns it.
            let at=self.fields.len[0];
            self.fields.bytes[0][at..at+2].copy_from_slice(b" C");
            self.fields.bytes[0][at+2..at+4].copy_from_slice(&two(col+1));
            self.fields.len[0]+=4;
        }
        let page=if matches!(self.screen,Screen::Edit|Screen::Select){row/2}else{self.view_page};
        let visible=stream_page(draft.bytes(),page*2);
        let start=visible.start;
        for slot in 0..2{
            if let Some(span)=visible.rows[slot]{
                let prefix=if matches!(self.screen,Screen::Edit|Screen::Select)&&start+slot==row{b">"}else{b" "};
                self.fields.prefixed(slot+1,prefix,&draft.bytes()[span.start as usize..span.end as usize]);
            }else{self.fields.set(slot+1,b"");}
        }
        if let Some(message)=self.message{self.fields.set(3,message);return;}
        match self.screen{
            Screen::Edit=>self.fields.set(3,b"ENT SAVE DN LF UP TOOL"),
            Screen::Select=>self.fields.set(3,b"L R UP DN XCUT PST TAB"),
            Screen::Preview=>{
                if self.display_large{
                    let mut footer=*b"ENT SAVE TAB L000/000R";
                    footer[14..17].copy_from_slice(&three(page+1));
                    footer[18..21].copy_from_slice(&three(visible.total.div_ceil(2)));
                    self.fields.set(3,&footer);
                }else{
                    let mut footer=*b"ENT WRITE TAB L00/00R";
                    footer[15..17].copy_from_slice(&two(page+1));
                    footer[18..20].copy_from_slice(&two(visible.total.div_ceil(2)));self.fields.set(3,&footer);
                }
            },
            Screen::Waiting=>self.fields.set(3,b"SAVING EXACT BODY"),
            Screen::Receipt if is_copy=>self.fields.set(3,b"TAB BACK TO DRAFT"),
            Screen::Receipt=>self.fields.set(3,b"TAB BACK UP EDIT DN PG"),
            Screen::Uncertain=>self.fields.set(3,b"ENTER VERIFY TAB BACK"),
            Screen::Verifying=>self.fields.set(3,b"READING EXACT BODY"),
            Screen::Discard(false)=>self.fields.set(3,b"D DISCARD TAB KEEP"),
            Screen::Discard(true)=>self.fields.set(3,b"D DROP LOCAL TAB KEEP"),
            Screen::Tools|Screen::GoTo|Screen::FindQuery|Screen::FindReview|Screen::CopyName=>unreachable!(),
        }
    }
    /// A click on an actual visible document cell places the insertion
    /// cursor. It never changes bytes, exits, types a key or submits storage.
    /// Treat the prefix marker as the start and an extra cell as the end.
    pub fn place_visible_cursor(&mut self,row:u8,column:u8)->bool{
        if !matches!(self.screen,Screen::Edit|Screen::Select)||self.copy.is_some()||!(1..=2).contains(&row){return false;}
        let draft=self.flow.draft();
        let Some((caret_row,_))=locate_direct(draft.bytes(),draft.cursor())else{return false;};
        let target=caret_row/2*2+usize::from(row-1);
        let Some(offset)=stream_offset(draft.bytes(),target,usize::from(column.saturating_sub(1)))else{return false;};
        let Some(draft)=self.flow.edit()else{return false;};
        if !draft.place(offset){return false;}
        if self.screen==Screen::Select{
            let Some(selection)=self.selection.as_mut()else{return false;};
            if !selection.extend(offset,draft.bytes().len()){return false;}
        }
        self.message=None;self.render();true
    }
    /// Local pointer controls are page-scoped. In particular the displayed
    /// WRITE/VERIFY confirmation never takes an Enter from a pointer.
    pub fn pointer_cell(&mut self,row:u8,column:u8)->bool{
        if (1..=2).contains(&row)&&matches!(self.screen,Screen::Edit|Screen::Select){return self.place_visible_cursor(row,column);}
        // A transient validation/result message replaces footer labels.
        // Its pixels must not reuse formerly visible control coordinates.
        if row==3&&self.message.is_some(){return false;}
        let key=match (self.screen,row,column){
            // Edit: preview save, insert a local line feed, open tools.
            (Screen::Edit,3,0..=7)=>b'\n',
            (Screen::Edit,3,9..=13)=>DOWN,
            (Screen::Edit,3,15..=21)=>UP,
            // Tools: the printed, nonoverlapping local action buttons.
            (Screen::Tools,1,0..=5)=>b'l',
            (Screen::Tools,1,7..=13)=>b'r',
            (Screen::Tools,1,15..=18)=>b'g',
            // Local Go To: preview endpoints and confirm cursor only.
            (Screen::GoTo,1,9..=14)=>b'h',
            (Screen::GoTo,1,16..=20)=>b'e',
            (Screen::GoTo,2,10) if self.display_large&&self.goto.digits().is_empty()&&!self.goto.overflow()=>b'b',
            (Screen::GoTo,2,12) if self.display_large&&self.goto.digits().is_empty()&&!self.goto.overflow()=>b'w',
            (Screen::GoTo,2,15) if self.display_large&&self.goto.target(self.bytes().len()).is_some()=>b'b',
            (Screen::GoTo,2,17) if self.display_large&&self.goto.target(self.bytes().len()).is_some()=>b'w',
            (Screen::GoTo,3,0..=5)=>b'\n',
            (Screen::GoTo,3,7..=14)=>b'\t',
            (Screen::GoTo,3,16..=17)=>UP,
            (Screen::GoTo,3,19..=20)=>DOWN,
            (Screen::Tools,2,0..=5)=>b'u',
            (Screen::Tools,2,7..=12)=>b'y',
            (Screen::Tools,2,14..=19) if self.display_large=>b'f',
            (Screen::Tools,3,0..=3) if !self.display_large=>UP,
            (Screen::Tools,3,5..=8) if !self.display_large=>DOWN,
            (Screen::Tools,3,10..=17) if !self.display_large=>b'\t',
            (Screen::Tools,3,0..=1) if self.display_large=>UP,
            (Screen::Tools,3,3..=4) if self.display_large=>DOWN,
            (Screen::Tools,3,6..=10) if self.display_large=>b's',
            (Screen::Tools,3,12..=16) if self.display_large=>b'p',
            (Screen::Tools,3,18..=20) if self.display_large=>b'\t',
            (Screen::FindQuery,3,0..=9) if !self.find.rejected()=>b'\n',
            (Screen::FindQuery,3,11..=18)=>b'\t',
            (Screen::FindReview,2,7..=11)=>b'c',
            (Screen::FindReview,2,13..=17)=>b'w',
            (Screen::FindReview,3,0..=1)=>UP,
            (Screen::FindReview,3,3..=4)=>DOWN,
            (Screen::FindReview,3,6..=15)=>b'\n',
            (Screen::FindReview,3,17..=19)=>b'\t',
            // Selection actions are local and never send a read, write or
            // draft discard. Copy lives in the title; cut is an undoable edit.
            (Screen::Select,0,12..=17)=>b'c',
            (Screen::Select,0,19..=21)=>b'a',
            (Screen::Select,3,0)=>b'l',
            (Screen::Select,3,2)=>b'r',
            (Screen::Select,3,4..=5)=>UP,
            (Screen::Select,3,7..=8)=>DOWN,
            (Screen::Select,3,10..=13)=>b'x',
            (Screen::Select,3,15..=17)=>b'p',
            (Screen::Select,3,19..=21)=>b'\t',
            // Copy name may review only; no pointer will issue the create.
            (Screen::CopyName,3,0..=11)=>b'\n',
            (Screen::CopyName,3,13..=20)=>b'\t',
            // Save preview: tab cancellation only (never WRITE).
            (Screen::Preview,3,9..=11) if self.display_large=>b'\t',
            (Screen::Preview,3,13) if self.display_large=>UP,
            (Screen::Preview,3,21) if self.display_large=>DOWN,
            (Screen::Preview,3,10..=12) if !self.display_large=>b'\t',
            (Screen::Preview,3,14) if !self.display_large=>UP,
            (Screen::Preview,3,20) if !self.display_large=>DOWN,
            // Receipt: only a local next page/edit, not return-to-Files.
            (Screen::Receipt,3,9..=15) if self.copy.is_none()=>UP,
            (Screen::Receipt,3,17..=21) if self.copy.is_none()=>DOWN,
            (Screen::Receipt,3,0..=16) if self.copy.is_some()=>b'\t',
            // Discard review: allow KEEP only, never discard a draft.
            (Screen::Discard(false),3,10..=17)=>b'\t',
            (Screen::Discard(true),3,13..=20)=>b'\t',
            _=>return false,
        };
        self.key(key)==Action::Paint
    }

    pub fn key(&mut self,key:u8)->Action<F::Request>{
        let enter=matches!(key,b'\n'|b'\r');
        self.message=None;
        let mut action=Action::Paint;
        match self.screen{
            Screen::Edit=>{
                if enter{
                    if self.ids.next().is_some_and(|id|self.flow.preview(id)){self.start_review();self.screen=Screen::Preview;}
                    else{self.message=Some(if self.bytes().is_empty(){b"ENTER SOME TEXT"}else{b"NO CHANGES TO SAVE"});}
                }else if key==b'\t'{
                    if self.flow.draft().dirty(){self.start_review();self.screen=Screen::Discard(false);}
                    else{action=Action::Return;}
                }else if key==UP{self.screen=Screen::Tools;}
                else if key==DOWN||matches!(key,0x20..=0x7e|8|127){
                    let draft=self.flow.edit().expect("edit screen invariant");
                    if matches!(key,8|127){draft.erase(true);}
                    else if (!self.display_large&&draft.bytes().len()>=BODY_LIMIT)||
                        !draft.insert(if key==DOWN{b'\n'}else{key}){
                        self.message=Some(if self.display_large{b"256 BYTE LIMIT"}else{b"40 BYTE LIMIT"});
                    }
                }
            },
            Screen::Tools=>{
                if key==b'\t'{self.screen=Screen::Edit;}
                else if matches!(key,b'g'|b'G'){self.goto=GoTo::new();self.screen=Screen::GoTo;}
                else if matches!(key,b'c'|b'C'){
                    if self.bytes().is_empty(){self.message=Some(b"ENTER SOME TEXT");}
                    else{
                        self.copy_name.fill(0);self.copy_len=0;self.copy_blocked=false;
                        self.screen=Screen::CopyName;
                    }
                }
                else if self.display_large&&matches!(key,b'f'|b'F'){
                    self.find=Find::new();self.screen=Screen::FindQuery;
                }
                else if self.display_large&&matches!(key,b's'|b'S'){
                    let draft=self.flow.draft();
                    self.selection=Selection::new(draft.cursor(),draft.bytes().len());
                    if self.selection.is_some(){self.screen=Screen::Select;}
                }
                else if self.display_large&&matches!(key,b'p'|b'P'){
                    if let Some(d)=self.flow.edit(){
                        self.message=Some(if self.clipboard.paste(d,None){b"PASTED LOCAL TEXT"}else{b"PASTE UNAVAILABLE"});
                    }
                }
                else if let Some(d)=self.flow.edit(){
                    match key{
                        b'u'|b'U'=>{if !d.undo(){self.message=Some(b"NO EDIT TO UNDO");}},
                        b'y'|b'Y'=>{if !d.redo(){self.message=Some(b"NO EDIT TO REDO");}},
                        _=>move_cursor(d,key),
                    }
                }
            },
            Screen::GoTo=>{
                if key==b'\t'{self.goto=GoTo::new();self.screen=Screen::Tools;}
                else if enter{
                    if let Some(offset)=self.goto.target(self.flow.draft().bytes().len()){
                        if self.flow.edit().is_some_and(|d|d.place(offset)){
                            self.goto=GoTo::new();self.screen=Screen::Tools;self.message=Some(b"CURSOR MOVED");
                        }
                    }
                }else if matches!(key,b'h'|b'H'){self.goto.set(0);}
                else if matches!(key,b'e'|b'E'){self.goto.set(self.flow.draft().bytes().len());}
                else if self.display_large&&matches!(key,b'b'|b'B'|b'w'|b'W'){
                    let draft=self.flow.draft();
                    if let Some(at)=self.goto.origin(draft.cursor(),draft.bytes().len()).and_then(|at|super::navigation::word_target(draft.bytes(),at,matches!(key,b'b'|b'B'))){
                        self.goto.set(at);
                    }
                }
                else if matches!(key,UP|DOWN){
                    let draft=self.flow.draft();
                    let selected=self.goto.origin(draft.cursor(),draft.bytes().len());
                    if let Some((row,col))=selected.and_then(|n|locate_direct(draft.bytes(),n)){
                        let next=if key==UP{row.checked_sub(1)}else{row.checked_add(1)};
                        if let Some(span)=next.and_then(|i|RowStream::new(draft.bytes()).nth(i)){
                            self.goto.set(usize::from(span.start)+col.min(usize::from(span.end-span.start)));
                        }
                    }
                }
                else{self.goto.edit(key);}
            },
            Screen::FindQuery=>{
                if key==b'\t'{self.find=Find::new();self.screen=Screen::Tools;}
                else if enter&&!self.find.rejected(){
                    if self.find.query().is_empty(){self.message=Some(b"TYPE SEARCH TEXT");}
                    else{self.screen=Screen::FindReview;}
                }else{self.find.edit(key);}
            },
            Screen::FindReview=>{
                if key==b'\t'{self.screen=Screen::FindQuery;}
                else if matches!(key,b'c'|b'C'){self.find.toggle_case();}
                else if matches!(key,b'w'|b'W'){self.find.toggle_word();}
                else if matches!(key,UP|DOWN){self.find.seek(self.flow.draft().bytes(),key==UP);}
                else if enter{
                    if let Some((start,end))=self.find.selected(self.flow.draft().bytes()){
                        let draft=self.flow.edit().expect("read-only find invariant");
                        if let Some(mut s)=Selection::new(start,draft.bytes().len()){
                            if s.extend(end,draft.bytes().len())&&draft.place(end){
                                self.selection=Some(s);self.find=Find::new();self.screen=Screen::Select;
                            }
                        }
                    }else{self.message=Some(b"NO MATCH TO SELECT");}
                }
            },
            Screen::Select=>{
                if key==b'\t'{self.selection=None;self.screen=Screen::Tools;}
                else if let Some(selected)=self.selection{
                    if matches!(key,b'p'|b'P'){
                        if self.flow.edit().is_some_and(|d|self.clipboard.paste(d,Some(selected))){
                            self.selection=None;self.screen=Screen::Tools;self.message=Some(b"RANGE PASTED LOCAL");
                        }else{self.message=Some(b"PASTE UNAVAILABLE");}
                    }else if matches!(key,b'c'|b'C'|b'x'|b'X'){
                        let copied=if matches!(key,b'x'|b'X'){
                            self.flow.edit().is_some_and(|d|self.clipboard.cut(d,selected))
                        }else{self.clipboard.copy(self.flow.draft().bytes(),selected)};
                        if copied{
                            self.message=Some(if matches!(key,b'x'|b'X'){b"RANGE CUT LOCAL"}else{b"RANGE COPIED LOCAL"});
                            self.selection=None;self.screen=Screen::Tools;
                        }else{self.message=Some(b"SELECT NONEMPTY RANGE");}
                    }else if let Some(d)=self.flow.edit(){
                        if matches!(key,b'a'|b'A'){
                            let length=d.bytes().len();self.selection=Some(Selection::all(length));d.place(length);
                        }else{
                            move_cursor(d,key);
                            if let Some(s)=self.selection.as_mut(){s.extend(d.cursor(),d.bytes().len());}
                        }
                    }
                }
            },
            Screen::CopyName=>{
                if matches!(key,b'\t'|UP){self.screen=Screen::Edit;}
                else if self.copy_blocked{
                    if matches!(key,8|127){self.copy_blocked=false;}
                }else if enter{
                    if let Some(name)=Name::parse(&self.copy_name[..self.copy_len]){
                        if name==self.flow.name(){self.message=Some(b"USE A DIFFERENT NAME");}
                        else if let Some(mut copy)=F::open(name,true,self.bytes()){
                            if self.ids.next().is_some_and(|id|copy.preview(id)){self.copy=Some(copy);self.start_review();self.screen=Screen::Preview;}
                        }
                    }else{self.message=Some(b"ENTER A VALID NAME");}
                }else if let Err(status)=edit_note_name(&mut self.copy_name,&mut self.copy_len,key){
                    self.copy_blocked=true;self.message=Some(status);
                }
            },
            Screen::Preview=>{
                if enter{
                    if let Some(request)=self.copy.as_mut().unwrap_or(&mut self.flow).confirm(key){
                        self.screen=Screen::Waiting;action=Action::Request(request);
                    }
                }else if key==b'\t'{
                    self.copy.as_mut().unwrap_or(&mut self.flow).cancel_preview();
                    self.screen=if self.copy.take().is_some(){Screen::CopyName}else{Screen::Edit};
                }else if matches!(key,UP|b'l'|b'L'){self.change_page(UP);}
                else if matches!(key,DOWN|b'r'|b'R'){self.change_page(DOWN);}
            },
            Screen::Waiting|Screen::Verifying=>{},
            Screen::Receipt=>{
                if key==b'\t'{
                    if self.copy.take().is_some(){self.screen=Screen::Edit;}
                    else{action=Action::Return;}
                }else if key==UP&&self.copy.is_none(){self.flow.edit();self.screen=Screen::Edit;}
                else if key==DOWN{
                    let pages=stream_count(self.copy.as_ref().unwrap_or(&self.flow).draft().bytes()).div_ceil(2);
                    self.view_page=(self.view_page+1)%pages;
                }
            },
            Screen::Uncertain=>{
                if enter{
                    if let Some(request)=self.ids.next().and_then(|id|self.copy.as_mut().unwrap_or(&mut self.flow).begin_verify(key,id)){
                        self.screen=Screen::Verifying;action=Action::Request(request);
                    }
                }else if key==b'\t'{self.screen=Screen::Discard(true);}
            },
            Screen::Discard(uncertain)=>{
                if matches!(key,b'd'|b'D'){
                    if self.copy.take().is_some(){self.screen=Screen::Edit;}
                    else{action=Action::Return;}
                }
                else if key==b'\t'{self.screen=if uncertain{Screen::Uncertain}else{Screen::Edit};}
                else if matches!(key,UP|DOWN){self.change_page(key);}
            },
        }
        self.render();action
    }
    pub fn reply(&mut self,wire:&F::Reply)->Option<Name>{
        let flow=self.copy.as_mut().unwrap_or(&mut self.flow);
        let name=flow.name();
        let outcome=match self.screen{
            Screen::Waiting=>flow.receipt(wire),
            Screen::Verifying=>flow.verified(wire),
            _=>return None,
        };
        self.message=None;
        match outcome{
            ResultState::Committed|ResultState::VerifiedExact=>{
                self.screen=Screen::Receipt;self.view_page=0;
                if outcome==ResultState::VerifiedExact{self.message=Some(b"EXACT MATCH TAB BACK");}
            },
            ResultState::Failed=>{
                if self.copy.take().is_some(){
                    self.screen=Screen::CopyName;self.message=Some(b"COPY NOT SAVED");
                }else{self.screen=Screen::Edit;self.message=Some(b"NOT SAVED DRAFT KEPT");}
            },
            ResultState::Uncertain=>{self.screen=Screen::Uncertain;},
            ResultState::Ignored=>return None,
        }
        self.render();
        matches!(outcome,ResultState::Committed|ResultState::VerifiedExact).then_some(name)
    }
}
const _:()=assert!(BODY_LIMIT==40);

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{Body,ReadReply,receipt::MutationReceipt};
    fn name()->Name{Name::parse(b"draft").unwrap()}
    #[test]
    fn long_note_goto_previews_soft_wrap_boundary_and_rejects_out_of_range_without_writing(){
        let text=b"abcdefghijklmnopqrstZ\nend  ";
        let mut e=LargeEditor::open_large(name(),true,text).unwrap();
        e.key(UP);assert_eq!(e.fields()[1],b"L LEFT R RIGHT G GO");
        assert!(e.pointer_cell(1,15));assert_eq!(e.fields()[0],b"GO BYTE 000/027");
        assert_eq!(e.fields()[2],b"TYPE BYTE B/W WORD");
        assert_eq!(e.document_rows(),[false;3]);assert_eq!(e.selection_masks(),[0;3]);
        for &b in b"20"{assert_eq!(e.key(b),Action::Paint);}
        assert_eq!(e.fields()[2],b"ROW 002 COL 01 B/W");
        assert_eq!(e.flow.draft().cursor(),0);
        e.key(b'\t');assert_eq!(e.flow.draft().cursor(),0);assert_eq!(e.bytes(),text);
        e.key(b'g');for &b in b"999"{e.key(b);}
        assert_eq!(e.fields()[2],b"OFFSET OUT OF RANGE");
        assert_eq!(e.key(b'\n'),Action::Paint);assert_eq!(e.flow.draft().cursor(),0);
        e.key(b'4');assert_eq!(e.fields()[2],b"MAX THREE DIGITS");
        e.key(b'\n');assert_eq!(e.flow.draft().cursor(),0);
        assert!(e.pointer_cell(1,16));assert_eq!(e.fields()[2],b"ROW 003 COL 06 B/W");
        assert!(e.pointer_cell(3,1));assert_eq!(e.flow.draft().cursor(),text.len());
        assert_eq!(e.bytes(),text);
        assert_eq!(e.phase(),Phase::Editing);
    }
    #[test]
    fn goto_adjacent_visual_row_preview_clamps_columns_never_mutates_caret(){
        let original=b"abcdefghijklmnopqrstZ\nend";
        let mut e=LargeEditor::open_large(name(),true,original).unwrap();
        assert!(e.flow.edit().unwrap().place(18));
        e.key(UP);e.key(b'g');assert_eq!(e.fields()[3],b"ENT GO TAB BACK UP DN");
        // Next visual row contains only Z followed by a hard LF.
        assert!(e.pointer_cell(3,19));
        assert_eq!(e.fields()[1],b"BYTE 021 H HOME E END");
        assert_eq!(e.fields()[2],b"ROW 002 COL 02 B/W");
        assert_eq!(e.flow.draft().cursor(),18);
        e.key(DOWN);assert_eq!(e.fields()[1],b"BYTE 023 H HOME E END");
        assert_eq!(e.fields()[2],b"ROW 003 COL 02 B/W");
        e.key(b'\t');assert_eq!(e.flow.draft().cursor(),18);assert_eq!(e.bytes(),original);
        e.key(b'g');for &b in b"999"{e.key(b);}
        e.key(UP);assert_eq!(e.fields()[1],b"BYTE 999 H HOME E END");assert_eq!(e.fields()[2],b"OFFSET OUT OF RANGE");
        e.key(b'h');e.key(DOWN);e.key(b'\n');assert_eq!(e.flow.draft().cursor(),20);
        assert_eq!(e.bytes(),original);
    }
    #[test]
    fn compact_multiline_goto_preserves_draft_undo_and_legacy_confirmation(){
        let text=b"one\ntwo";
        let mut e=Editor::open(name(),true,text).unwrap();
        assert_eq!(e.key(b'!'),Action::Paint);
        let edited=e.bytes().to_vec();assert_eq!(edited,b"!one\ntwo");
        e.key(UP);e.key(b'g');e.key(b'e');assert_eq!(e.fields()[1],b"BYTE 008 H HOME E END");
        assert_eq!(e.key(b'\n'),Action::Paint);assert_eq!(e.flow.draft().cursor(),8);
        assert_eq!(e.bytes(),edited.as_slice());
        e.key(b'u');assert_eq!(e.bytes(),text);assert_eq!(e.flow.draft().cursor(),0);
        e.key(b'y');assert_eq!(e.bytes(),edited.as_slice());assert_eq!(e.flow.draft().cursor(),8);
        e.key(b'\t');assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.phase(),Phase::Preview);
    }
    #[test]
    fn all_exact_multiline_cursor_offsets_preview_independent_wrapping_oracle_without_storage(){
        fn expected(text:&[u8],target:usize)->(usize,usize){
            let mut row=1;let mut start=0;
            for i in 0..target{
                if text[i]==b'\n'{
                    row+=1;start=i+1;
                }else if i+1-start==20&&i+1<text.len()&&text[i+1]!=b'\n'{
                    row+=1;start=i+1;
                }
            }
            (row,target-start+1)
        }
        fn verify<F:Flow>(mut e:Editor<F>,text:&[u8]) where F::Request:core::fmt::Debug{
            e.key(UP);
            for target in 0..=text.len(){
                let previous=e.flow.draft().cursor();
                assert_eq!(e.key(b'g'),Action::Paint);
                for &b in format!("{target:03}").as_bytes(){assert_eq!(e.key(b),Action::Paint);}
                let (row,col)=expected(text,target);
                let suffix=if e.display_large{" B/W"}else{""};
                assert_eq!(e.fields()[2],format!("ROW {row:03} COL {col:02}{suffix}").as_bytes());
                assert_eq!(e.flow.draft().cursor(),previous);
                assert_eq!(e.bytes(),text);
                assert_eq!(e.key(b'\n'),Action::Paint);
                assert_eq!(e.flow.draft().cursor(),target);
                assert_eq!(e.bytes(),text);
                assert_eq!(e.phase(),Phase::Editing);
            }
        }
        let compact=b"abcdefghijklmnopqrst\nsecond row   ";
        verify(Editor::open(name(),true,compact).unwrap(),compact);
        for text in [&[b'x';256][..],&[b'\n';256][..],b"abcdefghijklmnopqrstZ\n\nspaces   and wraps here more words\n".as_slice()]{
            verify(LargeEditor::open_large(name(),true,text).unwrap(),text);
        }
        verify(LargeEditor::open_large(name(),true,b"").unwrap(),b"");
    }
    #[test]
    fn native_word_preview_keyboard_and_pointer_keep_exact_cursor_until_enter(){
        let text=b"alpha  beta\n gamma  ";
        let mut e=LargeEditor::open_large(name(),false,text).unwrap();
        e.key(UP);e.key(b'g');assert_eq!(e.fields()[2],b"TYPE BYTE B/W WORD");
        assert!(!e.pointer_cell(2,11));assert!(e.pointer_cell(2,12)); // next word
        assert_eq!(e.fields()[1],b"BYTE 007 H HOME E END");
        assert_eq!(e.flow.draft().cursor(),0);assert_eq!(e.bytes(),text);
        assert!(e.pointer_cell(2,17));assert_eq!(e.fields()[1],b"BYTE 013 H HOME E END");
        assert!(e.pointer_cell(2,15));assert_eq!(e.fields()[1],b"BYTE 007 H HOME E END");
        e.key(b'W');assert_eq!(e.fields()[1],b"BYTE 013 H HOME E END");
        e.key(b'\t');assert_eq!(e.flow.draft().cursor(),0);assert_eq!(e.bytes(),text);
        e.key(b'g');for b in b"999"{e.key(*b);}
        assert!(!e.pointer_cell(2,17));e.key(b'b');assert_eq!(e.fields()[1],b"BYTE 999 H HOME E END");
        e.key(b'h');e.key(b'w');e.key(b'\n');assert_eq!(e.flow.draft().cursor(),7);
        assert_eq!(e.bytes(),text);assert_eq!(e.phase(),Phase::Editing);
        let mut compact=LargeEditor::open_compatible(name(),false,text).unwrap();
        compact.key(UP);compact.key(b'g');assert_eq!(compact.fields()[2],b"TYPE BYTE OFFSET");
        compact.key(b'w');assert_eq!(compact.fields()[1],b"BYTE --- H HOME E END");
        assert!(!compact.pointer_cell(2,12));
    }
    #[test]
    fn native_larger_find_is_readonly_until_explicit_match_selection(){
        let text=b"Cat CAT cats cat";
        let mut e=LargeEditor::open_large(name(),true,text).unwrap();
        e.key(UP);assert_eq!(e.fields()[2],b"U UNDO Y REDO F FIND");
        assert!(e.pointer_cell(2,14));assert_eq!(e.fields()[0],b"FIND IN DRAFT");
        for &b in b"cat"{assert_eq!(e.key(b),Action::Paint);}
        assert_eq!(e.fields()[2],b"MATCHES 004");
        assert!(e.pointer_cell(3,1));assert_eq!(e.fields()[0],b"FIND 001/004");
        e.key(b'w');assert_eq!(e.fields()[0],b"FIND 001/003");
        e.key(b'c');assert_eq!(e.fields()[2],b"AT 013 C ON  W ON ");
        assert!(e.pointer_cell(3,7));assert_eq!(e.fields()[0],b"SEL 013-016 C COPY ALL");
        assert_eq!(e.bytes(),text);
        assert_eq!(e.selection_masks(),[0,7<<14,0]);
        e.key(b'\t');assert_eq!(e.selection_masks(),[0;3]);
    }
    #[test]
    fn longer_find_overflow_refuses_keyboard_and_stale_pointer_prefix_selection(){
        for content in [&[b'a';40][..],&[b'a';256][..]]{
            let mut e=LargeEditor::open_large(name(),true,content).unwrap();
            e.key(UP);e.key(b'f');
            for _ in 0..20{assert_eq!(e.key(b'a'),Action::Paint);}
            assert_eq!(e.fields()[1],&[b'a';20]);
            e.key(b'b');assert_eq!(e.fields()[2],b"MAX 20 USE BACKSPACE");
            assert_eq!(e.fields()[3],b"NO REVIEW  TAB BACK");
            assert_eq!(e.key(b'\n'),Action::Paint);assert!(!e.pointer_cell(3,1));
            assert_eq!(e.fields()[0],b"FIND IN DRAFT");
            assert_eq!(e.selection_masks(),[0;3]);assert_eq!(e.bytes(),content);
            e.key(b'x');assert_eq!(e.fields()[1],&[b'a';20]);
            assert!(e.pointer_cell(3,14));assert_eq!(e.fields()[2],b"U UNDO Y REDO F FIND");
            e.key(b'f');for _ in 0..20{e.key(b'a');}e.key(b'b');e.key(8);
            assert_eq!(e.fields()[1],&[b'a';20]);assert_eq!(e.fields()[3],b"ENT REVIEW TAB BACK");
            assert!(e.pointer_cell(3,1));assert_eq!(&e.fields()[0][..8],b"FIND 001");
            assert!(e.pointer_cell(3,7));assert_eq!(e.fields()[0],b"SEL 000-020 C COPY ALL");
            assert_eq!(e.bytes(),content);e.key(b'\t');assert_eq!(e.selection_masks(),[0;3]);
        }
    }
    #[test]
    fn visible_selection_masks_follow_cursor_pages_and_clear_on_cancel(){
        let mut e=LargeEditor::open_large(name(),true,b"abcdefghijklmnopqrstZ\nend").unwrap();
        e.key(UP);e.key(b's');
        assert_eq!(e.selection_masks(),[0;3]);
        for _ in 0..22{e.key(b'r');}
        assert_eq!(e.selection_masks(),[0,0,0]); // cursor begins page two after LF
        e.key(b'l');
        assert_eq!(e.selection_masks(),[0,(1<<21)-2,1<<1]); // page one, Z
        e.key(b'\t');assert_eq!(e.selection_masks(),[0;3]);
    }
    #[test]
    fn native_selection_pointer_uses_exact_cells_and_never_saves_or_changes_on_cancel(){
        let mut e=LargeEditor::open_large(name(),true,b"hello world").unwrap();
        e.key(UP);assert!(e.pointer_cell(3,6));
        assert!(e.pointer_cell(1,6));assert_eq!(e.fields()[0],b"SEL 000-005 C COPY ALL");
        assert!(!e.pointer_cell(2,6));assert_eq!(e.bytes(),b"hello world");
        assert!(e.pointer_cell(0,12));assert_eq!(e.bytes(),b"hello world");
        // Transient local confirmation replaces the footer and its input.
        assert!(!e.pointer_cell(3,12));
        e.key(b'p');assert_eq!(e.bytes(),b"hellohello world");e.key(b'u');
        assert!(e.pointer_cell(3,6));assert!(e.pointer_cell(1,1));
        assert!(e.pointer_cell(3,19));assert_eq!(e.bytes(),b"hello world");
        assert!(e.pointer_cell(3,6));assert!(e.pointer_cell(1,6));
        assert_eq!(e.fields()[0],b"SEL 000-005 C COPY ALL");
        assert!(e.pointer_cell(3,10));assert_eq!(e.bytes(),b" world");
        e.key(b'u');assert_eq!(e.bytes(),b"hello world");
    }
    #[test]
    fn larger_local_selection_cut_copy_and_paste_never_emits_storage(){
        let mut e=LargeEditor::open_large(name(),true,b"first\nsecond  ").unwrap();
        e.key(UP);assert_eq!(e.fields()[3],b"UP/DN S SEL P PST TAB");
        e.key(b's');assert_eq!(e.fields()[0],b"SEL 000-000 C COPY ALL");
        for _ in 0..5 {assert_eq!(e.key(b'r'),Action::Paint);}
        assert_eq!(e.fields()[0],b"SEL 000-005 C COPY ALL");
        assert_eq!(e.key(b'c'),Action::Paint);assert_eq!(e.bytes(),b"first\nsecond  ");
        assert_eq!(e.key(b'p'),Action::Paint);assert_eq!(e.bytes(),b"firstfirst\nsecond  ");
        e.key(b'u');assert_eq!(e.bytes(),b"first\nsecond  ");
        e.key(b's');for _ in 0..5{e.key(b'l');}
        assert_eq!(e.key(b'x'),Action::Paint);assert_eq!(e.bytes(),b"\nsecond  ");
        assert_eq!(e.key(b'u'),Action::Paint);assert_eq!(e.bytes(),b"first\nsecond  ");
    }
    #[test]
    fn select_all_is_exact_at_every_document_length_and_never_emits_storage(){
        let mut body=[b'X';256];for i in (7..body.len()).step_by(11){body[i]=b'\n';}
        for len in 0..=256{
            let expected=&body[..len];let mut e=LargeEditor::open_large(name(),true,expected).unwrap();
            assert_eq!(e.key(UP),Action::Paint);assert_eq!(e.key(b's'),Action::Paint);
            assert_eq!(e.key(b'A'),Action::Paint);assert_eq!(e.bytes(),expected);
            assert_eq!(e.flow.draft().cursor(),len);
            assert_eq!(e.selection.unwrap().range(len),if len==0{None}else{Some((0,len))});
            let mut title=*b"SEL 000-000 C COPY ALL";title[8..11].copy_from_slice(&three(len));
            assert_eq!(e.fields()[0],&title);assert_eq!(e.phase(),Phase::Editing);
            assert_eq!(e.key(b'\t'),Action::Paint);assert_eq!(e.selection_masks(),[0;3]);
            assert_eq!(e.bytes(),expected);
        }
    }
    #[test]
    fn select_all_pointer_copy_cut_paste_and_undo_preserve_full_body_and_local_only(){
        let mut body=[b'Q';256];body[19]=b'\n';body[255]=b' ';
        let mut e=LargeEditor::open_large(name(),false,&body).unwrap();
        e.key(UP);e.key(b's');assert!(!e.pointer_cell(0,18));
        assert!(e.pointer_cell(0,19));assert_eq!(e.fields()[0],b"SEL 000-256 C COPY ALL");
        assert!(e.pointer_cell(0,12));assert_eq!(e.clipboard.bytes(),&body);assert_eq!(e.bytes(),&body);
        assert_eq!(e.key(b's'),Action::Paint);assert!(e.pointer_cell(0,21));
        assert_eq!(e.key(b'x'),Action::Paint);assert!(e.bytes().is_empty());
        assert_eq!(e.clipboard.bytes(),&body);assert_eq!(e.key(b'p'),Action::Paint);
        assert_eq!(e.bytes(),&body);assert_eq!(e.key(b'u'),Action::Paint);assert!(e.bytes().is_empty());
        assert_eq!(e.key(b'y'),Action::Paint);assert_eq!(e.bytes(),&body);assert_eq!(e.phase(),Phase::Editing);
    }
    #[test]
    fn selected_range_paste_replaces_exact_bytes_and_undo_preserves_original(){
        let mut e=LargeEditor::open_large(name(),false,b"alpha\nbeta  ").unwrap();
        e.key(UP);e.key(b's');for _ in 0..5{e.key(b'r');}e.key(b'c');
        assert_eq!(e.clipboard.bytes(),b"alpha");
        e.key(b's');for _ in 0..7{e.key(b'r');}
        assert_eq!(e.fields()[0],b"SEL 005-012 C COPY ALL");
        assert_eq!(e.fields()[3],b"L R UP DN XCUT PST TAB");
        assert!(!e.pointer_cell(3,14));assert!(!e.pointer_cell(3,18));
        assert!(e.pointer_cell(3,16));assert_eq!(e.bytes(),b"alphaalpha");
        assert_eq!(e.clipboard.bytes(),b"alpha");assert_eq!(e.fields()[3],b"RANGE PASTED LOCAL");
        assert_eq!(e.selection_masks(),[0;3]);assert_eq!(e.key(b'u'),Action::Paint);
        assert_eq!(e.bytes(),b"alpha\nbeta  ");assert_eq!(e.key(b'y'),Action::Paint);
        assert_eq!(e.bytes(),b"alphaalpha");assert_eq!(e.phase(),Phase::Editing);
    }
    #[test]
    fn selected_range_paste_rejects_missing_empty_and_overflow_without_any_mutation(){
        let body=[b'Q';256];let mut e=LargeEditor::open_large(name(),false,&body).unwrap();
        e.key(UP);e.key(b's');e.key(b'r');assert_eq!(e.key(b'p'),Action::Paint);
        assert_eq!(e.fields()[3],b"PASTE UNAVAILABLE");assert_eq!(e.bytes(),&body);
        assert_eq!(e.selection.unwrap().range(256),Some((0,1)));
        e.key(b'a');e.key(b'c');assert_eq!(e.clipboard.bytes(),&body);
        e.key(b's');assert_eq!(e.key(b'p'),Action::Paint);
        assert_eq!(e.fields()[3],b"PASTE UNAVAILABLE");assert_eq!(e.bytes(),&body);
        e.key(b'l');assert_eq!(e.key(b'p'),Action::Paint);
        assert_eq!(e.fields()[3],b"PASTE UNAVAILABLE");assert_eq!(e.bytes(),&body);
        assert_eq!(e.selection.unwrap().range(256),Some((255,256)));
        assert_eq!(e.clipboard.bytes(),&body);assert_eq!(e.phase(),Phase::Editing);
        e.key(b'\t');e.key(b'u');assert_eq!(e.fields()[3],b"NO EDIT TO UNDO");
    }
    #[test]
    fn full_large_editor_page_count_and_pointer_navigation_remain_exact(){
        use super::super::{fragmented_receipt::Outcome,large_request::{Request as LargeRequest,Reply}};
        let mut e=LargeEditor::open_large(name(),true,b"").unwrap();
        for _ in 0..256{assert_eq!(e.key(DOWN),Action::Paint);}
        assert_eq!(e.bytes(),&[b'\n';256]);
        e.key(b'x');assert_eq!(e.fields()[3],b"256 BYTE LIMIT");
        e.key(UP);assert_eq!(e.fields()[0],b"TOOLS R257 C01 C COPY");
        e.key(b'\t');e.key(b'\n');
        assert_eq!(e.fields()[3],b"ENT SAVE TAB L129/129R");
        assert!(e.pointer_cell(3,13));assert_eq!(e.fields()[3],b"ENT SAVE TAB L128/129R");
        for _ in 0..128{e.key(UP);}
        assert_eq!(e.fields()[3],b"ENT SAVE TAB L001/129R");
        assert!(e.pointer_cell(3,21));assert_eq!(e.fields()[3],b"ENT SAVE TAB L002/129R");
        assert!(!e.pointer_cell(3,0));
        let Action::Request(LargeRequest::Write(m))=e.key(b'\n')else{panic!("physical Enter required")};
        assert_eq!(m.bytes(),&[b'\n';256]);
        assert_eq!(e.reply(&Reply::Write(m,Outcome::Committed)),Some(name()));
        assert_eq!(e.fields()[0],b"SAVED draft");
    }
    #[test]
    fn larger_copy_does_not_replace_original_draft_and_uncertainty_requires_exact_receipt(){
        use super::super::{fragmented::Mode,fragmented_receipt::Outcome,large_request::{Request as LargeRequest,Reply},snapshot::{Snapshot,Text}};
        let mut b=[b'A';256];b[255]=b' ';
        let mut e=LargeEditor::open_large(name(),false,&b).unwrap();
        e.key(UP);e.key(b'c');for &k in b"copy"{e.key(k);}
        e.key(b'\n');let Action::Request(LargeRequest::Write(m))=e.key(b'\n')else{panic!("copy confirmation")};
        assert_eq!(m.header().mode(),Mode::Create);assert_eq!(m.header().name(),Name::parse(b"copy").unwrap());
        assert_eq!(m.bytes(),&b);
        e.reply(&Reply::Write(m,Outcome::Uncertain));assert_eq!(e.phase(),Phase::Uncertain);
        let Action::Request(LargeRequest::Read(q))=e.key(b'\n')else{panic!("verify copy")};
        e.reply(&Reply::Read(q,Snapshot::Text(Text::new(&b).unwrap())));
        assert_eq!(e.fields()[0],b"COPIED copy");
        assert_eq!(e.key(b'\t'),Action::Paint);assert_eq!(e.fields()[0],b"EDIT draft C01");
        assert_eq!(e.bytes(),&b);
    }
    #[test]
    fn actual_four_fields_and_physical_keys_share_exact_multiline_draft(){
        let mut e=Editor::open(name(),true,b"").unwrap();
        assert_eq!(e.fields()[0],b"EDIT draft C01");
        assert_eq!(e.fields()[3],b"ENT SAVE DN LF UP TOOL");
        for &b in b"first"{assert_eq!(e.key(b),Action::Paint);}
        e.key(DOWN);
        for &b in b"second  "{assert_eq!(e.key(b),Action::Paint);}
        assert_eq!(e.bytes(),b"first\nsecond  ");
        assert_eq!(e.fields()[1],b" first");
        assert_eq!(e.fields()[2],b">second  ");
        assert_eq!(e.key(UP),Action::Paint);assert_eq!(e.fields()[0],b"TOOLS R02 C09 C COPY");
        e.key(b'l');e.key(b'\t');assert_eq!(e.key(b'!'),Action::Paint);
        assert_eq!(e.bytes(),b"first\nsecond ! ");
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.fields()[0],b"SAVE draft");
        assert_eq!(e.fields()[3],b"ENT WRITE TAB L01/01R");
        assert_eq!(e.key(b'\t'),Action::Paint);assert_eq!(e.phase(),Phase::Editing);
        assert_eq!(e.key(b'\n'),Action::Paint);
        let Action::Request(request)=e.key(b'\n')else{panic!("no explicit save")};
        assert_eq!(request,Request::Create(name(),Body::parse(e.bytes()).unwrap()));
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.reply(&MutationReceipt::new(request,true).unwrap().encode()),Some(name()));
        assert_eq!(e.fields()[0],b"SAVED draft");
        assert_eq!(e.key(b'\t'),Action::Return);
    }
    #[test]
    fn failed_and_uncertain_save_keep_exact_draft_and_require_recovery_input(){
        let mut e=Editor::open(name(),true,b"").unwrap();
        e.key(b'a');e.key(DOWN);e.key(b'b');
        e.key(b'\n');let Action::Request(request)=e.key(b'\n')else{panic!()};
        assert_eq!(e.reply(&MutationReceipt::new(request,false).unwrap().encode()),None);
        assert_eq!(e.fields()[3],b"NOT SAVED DRAFT KEPT");
        e.key(b'\n');assert!(matches!(e.key(b'\n'),Action::Request(_)));
        assert_eq!(e.reply(b"E"),None);assert_eq!(e.phase(),Phase::Uncertain);
        e.key(b'c');assert_eq!(e.bytes(),b"a\nb");
        assert_eq!(e.key(b'\t'),Action::Paint);assert_eq!(e.fields()[3],b"D DROP LOCAL TAB KEEP");
        e.key(b'\t');assert_eq!(e.key(b'\n'),Action::Request(Request::Read(name())));
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.reply(&ReadReply::Text(Body::parse(b"a\nb").unwrap()).encode()),Some(name()));
        assert_eq!(e.fields()[3],b"EXACT MATCH TAB BACK");
    }
    #[test]
    fn preview_pages_show_every_hard_break_and_discard_is_explicit(){
        let mut e=Editor::open(name(),true,b"").unwrap();
        for _ in 0..40{assert_eq!(e.key(DOWN),Action::Paint);}
        assert_eq!(e.bytes(),&[b'\n';40]);
        e.key(b'x');assert_eq!(e.fields()[3],b"40 BYTE LIMIT");
        e.key(b'\n');assert_eq!(e.fields()[3],b"ENT WRITE TAB L21/21R");
        for _ in 0..21{e.key(UP);}
        assert_eq!(e.fields()[3],b"ENT WRITE TAB L01/21R");
        assert!(e.pointer_cell(3,20));assert_eq!(e.fields()[3],b"ENT WRITE TAB L02/21R");
        assert!(e.pointer_cell(3,14));assert_eq!(e.fields()[3],b"ENT WRITE TAB L01/21R");
        assert!(e.pointer_cell(3,14));assert_eq!(e.fields()[3],b"ENT WRITE TAB L01/21R");
        assert_eq!(e.bytes(),&[b'\n';40]);
        assert_eq!(e.key(b'\t'),Action::Paint);
        assert_eq!(e.key(b'\t'),Action::Paint);
        assert_eq!(e.fields()[3],b"D DISCARD TAB KEEP");
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.key(b'd'),Action::Return);
    }
    #[test]
    fn longer_save_copy_uses_separate_create_and_preserves_original_unsaved_draft(){
        let mut e=Editor::open(name(),false,b"a\nb").unwrap();
        e.key(b'x');let original=e.bytes().to_vec();
        e.key(UP);e.key(b'c');
        assert_eq!(e.fields()[0],b"COPY LONG NOTE");
        for &key in b"draft"{e.key(key);}
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.fields()[3],b"USE A DIFFERENT NAME");
        for _ in 0..5{e.key(8);}for &key in b"copy"{e.key(key);}
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.fields()[0],b"COPY copy");
        assert_eq!(e.key(b'\t'),Action::Paint);assert_eq!(e.fields()[0],b"COPY LONG NOTE");
        assert_eq!(e.key(b'\n'),Action::Paint);
        let Action::Request(request)=e.key(b'\n')else{panic!()};
        let copy=Name::parse(b"copy").unwrap();
        assert_eq!(request,Request::Create(copy,Body::parse(&original).unwrap()));
        assert_eq!(e.reply(&MutationReceipt::new(request,false).unwrap().encode()),None);
        assert_eq!(e.fields()[3],b"COPY NOT SAVED");assert_eq!(e.bytes(),&original);
        e.key(b'\n');assert_eq!(e.key(b'\n'),Action::Request(request));
        assert_eq!(e.reply(&MutationReceipt::new(request,true).unwrap().encode()),Some(copy));
        assert_eq!(e.fields()[0],b"COPIED copy");
        assert_eq!(e.key(b'\t'),Action::Paint);assert_eq!(e.fields()[0],b"EDIT draft C02");
        assert_eq!(e.bytes(),&original);
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.key(b'\n'),Action::Request(Request::Replace(name(),Body::parse(&original).unwrap())));
    }

    #[test]
    fn clicked_visible_cells_place_precise_caret_without_dispatch_or_mutation(){
        let mut e=Editor::open(name(),false,b"alpha\nbeta  ").unwrap();
        let original=e.bytes().to_vec();
        assert!(e.place_visible_cursor(2,3));
        assert_eq!(e.bytes(),&original);
        assert_eq!(e.fields()[1],b" alpha");
        assert_eq!(e.fields()[2],b">beta  ");
        assert!(!e.place_visible_cursor(2,8)); // beyond even the end cell
        assert!(!e.place_visible_cursor(0,0));
        assert_eq!(e.key(b'X'),Action::Paint);
        assert_eq!(e.bytes(),b"alpha\nbeXta  ");
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert!(!e.place_visible_cursor(1,1)); // immutable preview
        assert_eq!(e.key(b'\t'),Action::Paint);
        assert!(e.place_visible_cursor(1,1));
        assert_eq!(e.key(b'Y'),Action::Paint);
        assert_eq!(e.bytes(),b"Yalpha\nbeXta  ");
    }

    #[test]
    fn pointer_tools_and_preview_controls_never_submit_or_discard(){
        let mut e=Editor::open(name(),false,b"alpha").unwrap();
        assert!(e.pointer_cell(3,9)); // explicit LF is local
        assert_eq!(e.bytes(),b"\nalpha");
        assert!(e.pointer_cell(3,15)); // tools
        assert_eq!(e.fields()[3],b"PREV NEXT TAB EDIT");
        assert!(e.pointer_cell(2,0)); // undo
        assert_eq!(e.bytes(),b"alpha");
        assert!(e.pointer_cell(2,7)); // redo
        assert_eq!(e.bytes(),b"\nalpha");
        assert!(!e.pointer_cell(1,6)); // deliberate gap
        assert!(e.pointer_cell(3,10)); // return to edit
        assert!(e.pointer_cell(3,4)); // local save preview
        let before=e.bytes().to_vec();
        assert!(!e.pointer_cell(3,4)); // WRITE needs actual Enter
        assert_eq!(e.bytes(),&before);
        assert!(e.pointer_cell(3,10)); // cancel
        assert_eq!(e.phase(),Phase::Editing);
        assert_eq!(e.key(b'\t'),Action::Paint); // dirty discard review
        assert!(!e.pointer_cell(3,0)); // must not discard on accidental click
        assert!(e.pointer_cell(3,10)); // keep
        assert_eq!(e.bytes(),&before);
        let mut full=Editor::open(name(),false,&[b'x';40]).unwrap();
        full.key(b'x');
        assert_eq!(full.fields()[3],b"40 BYTE LIMIT");
        assert!(!full.pointer_cell(3,4)); // no visible SAVE label
        assert!(full.pointer_cell(1,1)); // restore local caret/control display
        assert_eq!(full.phase(),Phase::Editing);
    }

    #[test]
    fn maximum_name_and_exact_cursor_column_fit_native_title(){
        let mut e=Editor::open(Name::parse(b"abcdefghijklm").unwrap(),false,b"abcdefghijklmnopqrst").unwrap();
        assert_eq!(e.fields()[0],b"EDIT abcdefghijklm C01");
        assert!(e.place_visible_cursor(1,21));
        assert_eq!(e.fields()[0],b"EDIT abcdefghijklm C21");
        assert_eq!(e.fields()[0].len(),22);
    }

}
