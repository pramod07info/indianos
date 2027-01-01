//! Read-only exact byte-offset lookup for the larger draft. Search never
//! changes the draft or stores a file. Query and rank are session-private.
use super::{ascii_match,document_view::ROW_WIDTH};

pub struct Find{
    query:[u8;ROW_WIDTH],len:usize,rank:usize,
    exact:bool,word:bool,rejected:bool,
}
impl Find{
    pub const fn new()->Self{Self{query:[0;ROW_WIDTH],len:0,rank:0,exact:false,word:false,rejected:false}}
    pub fn query(&self)->&[u8]{&self.query[..self.len]}
    pub fn rejected(&self)->bool{self.rejected}
    pub fn exact(&self)->bool{self.exact}
    pub fn whole_word(&self)->bool{self.word}
    pub fn edit(&mut self,key:u8)->bool{
        if matches!(key,8|127){
            if self.rejected{self.rejected=false;}
            else if self.len==0{return false;}
            else{self.len-=1;self.query[self.len]=0;}
        }else if (0x20..=0x7e).contains(&key)&&!self.rejected{
            if self.len==ROW_WIDTH{self.rejected=true;}
            else{self.query[self.len]=key;self.len+=1;}
        }else{return false;}
        self.rank=0;true
    }
    fn offsets<'a>(&'a self,text:&'a[u8])->impl Iterator<Item=usize>+'a{
        (0..if self.rejected{0}else{text.len()}).filter(move|&i|ascii_match::at(text,self.query(),i,self.exact,self.word))
    }
    pub fn count(&self,text:&[u8])->usize{self.offsets(text).count()}
    pub fn rank(&self,text:&[u8])->usize{if self.count(text)==0{0}else{self.rank+1}}
    pub fn toggle_case(&mut self){self.exact=!self.exact;self.rank=0;}
    pub fn toggle_word(&mut self){self.word=!self.word;self.rank=0;}
    pub fn seek(&mut self,text:&[u8],backward:bool){
        let n=self.count(text);
        self.rank=if n==0{0}else if backward{(self.rank+n-1)%n}else{(self.rank+1)%n};
    }
    pub fn selected(&self,text:&[u8])->Option<(usize,usize)>{
        self.offsets(text).nth(self.rank).map(|start|(start,start+self.len))
    }
}
impl Drop for Find{fn drop(&mut self){self.query.fill(0);}}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_rank_wraps_and_matches_across_soft_visual_rows_not_literal_lf(){
        let text=b"abcdefghijklmnopqrsCAT\nCAT cat cats";
        let mut f=Find::new();
        assert_eq!(f.count(text),0);
        for &b in b"cat"{assert!(f.edit(b));}
        assert_eq!(f.count(text),4);assert_eq!(f.selected(text),Some((19,22)));
        f.seek(text,true);assert_eq!(f.rank(text),4);
        f.seek(text,false);assert_eq!(f.rank(text),1);
        f.toggle_word();assert_eq!(f.count(text),2);assert_eq!(f.selected(text),Some((23,26)));
        f.toggle_case();assert_eq!(f.count(text),1);assert_eq!(f.selected(text),Some((27,30)));
        f.edit(b'x');assert_eq!(f.count(text),0);assert_eq!(f.selected(text),None);
        assert_eq!(f.rank(text),0);
    }
    #[test]
    fn full_query_and_invalid_keys_never_truncate_or_create_a_match(){
        let mut f=Find::new();
        for _ in 0..20{assert!(f.edit(b'a'));}
        assert!(f.edit(b'b'));assert!(f.rejected());
        assert!(!f.edit(b'c'));assert!(!f.edit(0));assert!(!f.edit(b'\n'));
        assert_eq!(f.query(),&[b'a';20]);
        for body in [&[b'a';40][..],&[b'a';256][..]]{
            f.seek(body,true);assert_eq!(f.count(body),0);assert_eq!(f.rank(body),0);assert_eq!(f.selected(body),None);
        }
        f.toggle_case();f.toggle_word();assert!(f.rejected());assert_eq!(f.count(&[b'a';256]),0);
        f.toggle_case();f.toggle_word();
        assert!(f.edit(8));assert!(!f.rejected());assert_eq!(f.query(),&[b'a';20]);
        assert_eq!(f.count(&[b'a';256]),237);
        f.seek(&[b'a';256],true);assert_eq!(f.selected(&[b'a';256]),Some((236,256)));
        assert!(f.edit(8));assert_eq!(f.query(),&[b'a';19]);assert_eq!(f.rank(&[b'a';256]),1);
    }
}
