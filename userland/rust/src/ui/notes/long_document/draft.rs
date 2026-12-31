//! Minimal in-memory multiline document editing candidate. No broker,
//! filesystem, renderer, or application authority. Reuse the shared
//! validated body and exact document row model.
use super::{supported_text_bytes,Body,BODY_LIMIT,document_view::BoundedLayout,fragmented::MAX_DOCUMENT,snapshot::Text};
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
struct State<const CAP:usize>{bytes:[u8;CAP],len:usize,cursor:usize}
impl<const CAP:usize> State<CAP>{
    fn from_bytes(bytes:&[u8])->Self{
        let mut state=Self{bytes:[0;CAP],len:bytes.len(),cursor:0};
        state.bytes[..bytes.len()].copy_from_slice(bytes);state
    }
    fn bytes(&self)->&[u8]{&self.bytes[..self.len]}
}
pub struct BoundedDraft<const CAP:usize,const ROWS:usize>{
    live:State<CAP>,original:State<CAP>,undo:Option<State<CAP>>,redo:Option<State<CAP>>,
    vertical_column:Option<usize>,
}
pub type Draft=BoundedDraft<BODY_LIMIT,{BODY_LIMIT+1}>;
pub type LargerDraft=BoundedDraft<MAX_DOCUMENT,{MAX_DOCUMENT+1}>;
impl<const CAP:usize,const ROWS:usize> BoundedDraft<CAP,ROWS>{
    pub fn open(bytes:&[u8])->Option<Self>{
        if CAP>=ROWS||CAP>u16::MAX as usize||bytes.len()>CAP||!supported_text_bytes(bytes){return None;}
        let original=State::from_bytes(bytes);
        Some(Self{live:original,original,undo:None,redo:None,vertical_column:None})
    }
    pub fn bytes(&self)->&[u8]{self.live.bytes()}
    pub fn cursor(&self)->usize{self.live.cursor}
    pub fn dirty(&self)->bool{self.live.bytes()!=self.original.bytes()}
    pub fn layout(&self)->BoundedLayout<ROWS>{BoundedLayout::new(self.bytes()).expect("draft invariant")}
    pub(super) fn mark_saved(&mut self){
        self.original=self.live;self.undo=None;self.redo=None;self.vertical_column=None;
    }
    fn changed(&mut self,prior:State<CAP>){
        self.undo=Some(prior);self.redo=None;self.vertical_column=None;
    }
    pub fn place(&mut self,offset:usize)->bool{
        if offset>self.live.len{return false;}
        self.live.cursor=offset;self.vertical_column=None;true
    }
    pub fn place_row(&mut self,row:usize,column:usize)->bool{
        let Some(next)=self.layout().offset(row,column) else{return false;};
        self.place(next)
    }
    pub fn vertical(&mut self,delta:i32)->bool{
        let rows=self.layout();
        let (row,col)=rows.locate(self.live.cursor).expect("cursor invariant");
        let target=(row as i32).saturating_add(delta);
        if target<0||target as usize>=rows.rows().len(){return false;}
        let target=target as usize;
        let goal=self.vertical_column.unwrap_or(col);
        let span=rows.rows()[target];
        let width=usize::from(span.end-span.start);
        self.live.cursor=rows.offset(target,goal.min(width)).expect("valid row");
        self.vertical_column=Some(goal);
        true
    }
    /// Change one exact range as a single local undo step. No invalid or
    /// over-capacity replacement can modify a prefix or the undo history.
    pub fn replace_range(&mut self,start:usize,end:usize,replacement:&[u8])->bool{
        if start>end||end>self.live.len||!supported_text_bytes(replacement){return false;}
        let Some(len)=(self.live.len-(end-start)).checked_add(replacement.len())else{return false;};
        if len>CAP||&self.live.bytes[start..end]==replacement{return false;}
        let prior=self.live;let next=start+replacement.len();
        self.live.bytes.copy_within(end..self.live.len,next);
        self.live.bytes[start..next].copy_from_slice(replacement);
        if len<prior.len{self.live.bytes[len..prior.len].fill(0);}
        self.live.len=len;self.live.cursor=next;
        self.changed(prior);true
    }
    pub fn insert(&mut self,byte:u8)->bool{
        self.replace_range(self.live.cursor,self.live.cursor,&[byte])
    }
    pub fn erase(&mut self,backward:bool)->bool{
        let at=if backward{
            let Some(at)=self.live.cursor.checked_sub(1)else{return false;};at
        }else{self.live.cursor};
        if at>=self.live.len{return false;}
        self.replace_range(at,at+1,b"")
    }
    pub fn undo(&mut self)->bool{
        let Some(prior)=self.undo.take()else{return false;};
        self.redo=Some(self.live);self.live=prior;self.vertical_column=None;true
    }
    pub fn redo(&mut self)->bool{
        let Some(next)=self.redo.take()else{return false;};
        self.undo=Some(self.live);self.live=next;self.vertical_column=None;true
    }
    pub fn restore_opened(&mut self){
        if self.dirty(){let prior=self.live;self.live=self.original;self.changed(prior);}
    }
}
impl Draft{
    pub fn save_body(&self)->Option<Body>{Body::parse(self.bytes())}
}
impl LargerDraft{
    /// This is merely the exact bounded body; production N3 admission is
    /// not enabled, and this operation cannot dispatch any write.
    pub fn save_text(&self)->Option<Text>{Text::new(self.bytes())}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_range_edit_is_atomic_across_line_breaks_and_undo(){
        let original=b"abc\ndef  ";
        let mut d=LargerDraft::open(original).unwrap();assert!(d.place(1));
        assert!(d.replace_range(2,6,b"XY\n"));
        let expected=b"abXY\nf  ";
        assert_eq!(d.bytes(),expected);assert_eq!(d.cursor(),5);
        assert!(d.undo());assert_eq!(d.bytes(),original);assert_eq!(d.cursor(),1);
        assert!(d.redo());assert_eq!(d.bytes(),expected);
        let cursor=d.cursor();
        for (a,b,text) in [(6,2,b"r".as_slice()),(0,99,b"x"),(0,1,b"\0"),(0,0,&[b'Z';256]),(0,2,b"ab")]{
            assert!(!d.replace_range(a,b,text));assert_eq!(d.bytes(),expected);assert_eq!(d.cursor(),cursor);
        }
        assert!(d.undo());assert_eq!(d.bytes(),original);
    }
    #[test]
    fn exact_middle_insertion_erase_newline_and_single_edit_recovery(){
        let mut d=Draft::open(b"first\nsecond  ").unwrap();
        assert!(!d.dirty());assert!(d.place(5));
        assert!(d.insert(b'!'));assert_eq!(d.bytes(),b"first!\nsecond  ");
        assert!(d.dirty());assert_eq!(d.cursor(),6);
        assert!(d.insert(b'\n'));assert_eq!(d.bytes(),b"first!\n\nsecond  ");
        assert!(d.undo());assert_eq!(d.bytes(),b"first!\nsecond  ");assert_eq!(d.cursor(),6);
        assert!(d.redo());assert_eq!(d.cursor(),7);
        assert!(d.erase(true));assert_eq!(d.bytes(),b"first!\nsecond  ");
        assert!(d.erase(false));assert_eq!(d.bytes(),b"first!second  ");
        d.restore_opened();assert_eq!(d.bytes(),b"first\nsecond  ");assert!(!d.dirty());
        assert!(d.undo());assert_eq!(d.bytes(),b"first!second  ");
    }
    #[test]
    fn capacity_and_invalid_edits_atomically_preserve_text_and_history(){
        let mut d=Draft::open(&[b'x';39]).unwrap();
        assert!(d.place(39));assert!(d.insert(b'\n'));
        let mut original=[0u8;40];original.copy_from_slice(d.bytes());
        assert!(!d.insert(b'!'));assert!(!d.insert(0));assert!(!d.place(41));
        assert_eq!(d.bytes(),&original);assert_eq!(d.cursor(),40);
        assert_eq!(d.save_body().unwrap().as_bytes(),&original);
        assert!(d.undo());assert_eq!(d.bytes(),&[b'x';39]);assert_eq!(d.cursor(),39);
        assert!(d.redo());assert_eq!(d.bytes(),&original);
        assert!(Draft::open(b"a\0").is_none());
        assert!(Draft::open(b"").unwrap().save_body().is_none());
    }
    #[test]
    fn vertical_navigation_keeps_preferred_column_through_short_row(){
        let mut d=Draft::open(b"long row\nx\nanother row").unwrap();
        assert!(d.place_row(0,7));
        assert!(d.vertical(1));assert_eq!(d.layout().locate(d.cursor()),Some((1,1)));
        assert!(d.vertical(1));assert_eq!(d.layout().locate(d.cursor()),Some((2,7)));
        assert!(d.vertical(-2));assert_eq!(d.layout().locate(d.cursor()),Some((0,7)));
        assert!(!d.vertical(-1));
        assert!(d.place_row(1,0));assert!(d.vertical(1));
        assert_eq!(d.layout().locate(d.cursor()),Some((2,0)));
        assert!(!d.dirty());
    }
    #[test]
    fn full_256_candidate_reuses_exact_edits_and_history_at_wide_offsets(){
        let mut d=LargerDraft::open(&[b'x';255]).unwrap();
        assert!(d.place(255));assert!(d.insert(b'\n'));
        assert_eq!(d.cursor(),256);assert_eq!(d.bytes().len(),256);
        assert!(!d.insert(b'q'));assert!(!d.place(257));assert!(!d.insert(0));
        assert_eq!(d.save_text().unwrap().as_bytes(),d.bytes());
        assert!(d.undo());assert_eq!(d.cursor(),255);assert_eq!(d.bytes(),&[b'x';255]);
        assert!(d.redo());assert_eq!(d.cursor(),256);
        assert!(d.erase(true));assert_eq!(d.bytes(),&[b'x';255]);
        assert!(!d.dirty());
        assert!(d.undo());assert_eq!(d.cursor(),256);
        d.restore_opened();assert!(!d.dirty());assert_eq!(d.bytes(),&[b'x';255]);
        assert!(LargerDraft::open(&[b'x';257]).is_none());
        assert!(Draft::open(&[b'x';41]).is_none()); // current native bound remains
    }
    #[test]
    fn larger_draft_all_newlines_and_last_row_are_navigable_without_wrapping(){
        let mut d=LargerDraft::open(&[b'\n';256]).unwrap();
        assert!(d.place_row(256,0));assert_eq!(d.cursor(),256);
        assert!(d.vertical(-1));assert_eq!(d.cursor(),255);
        assert!(d.vertical(1));assert_eq!(d.cursor(),256);
        assert!(!d.vertical(1));assert!(!d.place_row(257,0));
        assert!(d.erase(true));assert_eq!(d.bytes().len(),255);
        assert!(d.undo());assert_eq!(d.layout().locate(d.cursor()),Some((256,0)));
        assert!(d.redo());assert_eq!(d.cursor(),255);
    }

}
