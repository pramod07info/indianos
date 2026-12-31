//! Minimal in-memory multiline document editing candidate. No broker,
//! filesystem, renderer, or application authority. Reuse the shared
//! validated body and exact document row model.
use super::{body_bytes_valid,Body,BODY_LIMIT,document_view::Layout};
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
struct State{bytes:[u8;BODY_LIMIT],len:usize,cursor:usize}
impl State{
    fn from_bytes(bytes:&[u8])->Self{
        let mut state=Self{bytes:[0;BODY_LIMIT],len:bytes.len(),cursor:0};
        state.bytes[..bytes.len()].copy_from_slice(bytes);state
    }
    fn bytes(&self)->&[u8]{&self.bytes[..self.len]}
}
pub struct Draft{
    live:State,original:State,undo:Option<State>,redo:Option<State>,
    vertical_column:Option<usize>,
}
impl Draft{
    pub fn open(bytes:&[u8])->Option<Self>{
        if !body_bytes_valid(bytes){return None;}
        let original=State::from_bytes(bytes);
        Some(Self{live:original,original,undo:None,redo:None,vertical_column:None})
    }
    pub fn bytes(&self)->&[u8]{self.live.bytes()}
    pub fn cursor(&self)->usize{self.live.cursor}
    pub fn dirty(&self)->bool{self.live.bytes()!=self.original.bytes()}
    pub fn layout(&self)->Layout{Layout::new(self.bytes()).expect("draft invariant")}
    pub fn save_body(&self)->Option<Body>{Body::parse(self.bytes())}
    pub(super) fn mark_saved(&mut self){
        self.original=self.live;self.undo=None;self.redo=None;self.vertical_column=None;
    }
    fn changed(&mut self,prior:State){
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
    pub fn insert(&mut self,byte:u8)->bool{
        if self.live.len==BODY_LIMIT||!body_bytes_valid(&[byte]){return false;}
        let prior=self.live;
        self.live.bytes.copy_within(self.live.cursor..self.live.len,self.live.cursor+1);
        self.live.bytes[self.live.cursor]=byte;self.live.cursor+=1;self.live.len+=1;
        self.changed(prior);true
    }
    pub fn erase(&mut self,backward:bool)->bool{
        let at=if backward{
            let Some(at)=self.live.cursor.checked_sub(1)else{return false;};
            at
        }else{self.live.cursor};
        if at>=self.live.len{return false;}
        let prior=self.live;
        self.live.bytes.copy_within(at+1..self.live.len,at);
        self.live.len-=1;self.live.bytes[self.live.len]=0;self.live.cursor=at;
        self.changed(prior);true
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
#[cfg(test)]
mod tests{
    use super::*;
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
}
