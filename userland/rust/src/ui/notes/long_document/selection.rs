//! Session-private multiline selection and clipboard. These operations only
//! update a bounded draft or RAM clipboard; no file or broker authority.
use super::{draft::BoundedDraft,fragmented::MAX_DOCUMENT};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Selection{anchor:usize,focus:usize}
impl Selection{
    pub fn new(anchor:usize,length:usize)->Option<Self>{
        (anchor<=length).then_some(Self{anchor,focus:anchor})
    }
    pub fn extend(&mut self,focus:usize,length:usize)->bool{
        if self.anchor>length||focus>length{return false;}
        self.focus=focus;true
    }
    pub fn range(self,length:usize)->Option<(usize,usize)>{
        let a=self.anchor.min(self.focus);let b=self.anchor.max(self.focus);
        (a<b&&b<=length).then_some((a,b))
    }
    pub fn focus(self)->usize{self.focus}
    pub fn anchor(self)->usize{self.anchor}
}

pub struct Clipboard{bytes:[u8;MAX_DOCUMENT],len:usize}
impl Clipboard{
    pub const fn new()->Self{Self{bytes:[0;MAX_DOCUMENT],len:0}}
    pub fn bytes(&self)->&[u8]{&self.bytes[..self.len]}
    pub fn clear(&mut self){self.bytes.fill(0);self.len=0;}
    pub fn copy(&mut self,text:&[u8],selection:Selection)->bool{
        let Some((start,end))=selection.range(text.len())else{return false;};
        if end-start>MAX_DOCUMENT{return false;}
        let bytes=&text[start..end];
        if !super::supported_text_bytes(bytes){return false;}
        self.clear();self.bytes[..bytes.len()].copy_from_slice(bytes);self.len=bytes.len();true
    }
    pub fn cut<const CAP:usize,const ROWS:usize>(
        &mut self,draft:&mut BoundedDraft<CAP,ROWS>,selection:Selection)->bool{
        let Some((start,end))=selection.range(draft.bytes().len())else{return false;};
        let mut next=Self::new();
        if !next.copy(draft.bytes(),selection)||!draft.replace_range(start,end,b""){return false;}
        self.clear();core::mem::swap(self,&mut next);true
    }
    pub fn paste<const CAP:usize,const ROWS:usize>(
        &self,draft:&mut BoundedDraft<CAP,ROWS>,selection:Option<Selection>)->bool{
        if self.len==0{return false;}
        let (start,end)=match selection{
            Some(s)=>match s.range(draft.bytes().len()){Some(pair)=>pair,None=>return false,},
            None=>(draft.cursor(),draft.cursor()),
        };
        draft.replace_range(start,end,self.bytes())
    }
}
impl Drop for Clipboard{fn drop(&mut self){self.clear();}}

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::draft::{Draft,LargerDraft};
    #[test]
    fn backwards_range_cut_and_paste_preserve_whitespace_and_undo(){
        let mut draft=LargerDraft::open(b"first\nsecond  ").unwrap();
        let mut selected=Selection::new(14,draft.bytes().len()).unwrap();
        assert!(selected.extend(5,draft.bytes().len()));assert_eq!(selected.range(14),Some((5,14)));
        let mut clipboard=Clipboard::new();
        assert!(clipboard.copy(draft.bytes(),selected));
        assert_eq!(clipboard.bytes(),b"\nsecond  ");
        assert!(clipboard.cut(&mut draft,selected));assert_eq!(draft.bytes(),b"first");
        assert!(clipboard.paste(&mut draft,None));assert_eq!(draft.bytes(),b"first\nsecond  ");
        assert!(draft.undo());assert_eq!(draft.bytes(),b"first");
        assert!(draft.undo()==false); // existing single-step undo contract
        clipboard.clear();assert!(clipboard.bytes().is_empty());
    }
    #[test]
    fn stale_or_oversized_operations_change_neither_draft_nor_clipboard(){
        let text=[b'X';256];let mut s=Selection::new(256,256).unwrap();assert!(s.extend(0,256));
        let mut clipboard=Clipboard::new();assert!(clipboard.copy(&text,s));
        let mut draft=Draft::open(b"small").unwrap();
        assert!(!clipboard.paste(&mut draft,None));assert!(!clipboard.cut(&mut draft,s));
        assert!(!clipboard.copy(draft.bytes(),s));assert_eq!(clipboard.bytes(),&text);
        assert_eq!(draft.bytes(),b"small");assert!(!draft.undo());
        assert!(!s.extend(257,256));
    }
}
