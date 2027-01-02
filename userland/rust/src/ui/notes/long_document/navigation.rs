//! Decimal byte-offset navigation for an existing local multiline draft.
//! No write request, cursor mutation, filename, or storage capability.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) struct GoTo{
    digits:[u8;3],
    len:u8,
    overflow:bool,
}
impl GoTo{
    pub(super) const fn new()->Self{Self{digits:[0;3],len:0,overflow:false}}
    pub(super) fn digits(&self)->&[u8]{&self.digits[..usize::from(self.len)]}
    pub(super) fn overflow(&self)->bool{self.overflow}
    pub(super) fn edit(&mut self,key:u8){
        match key{
            b'0'..=b'9' if !self.overflow=>{
                if usize::from(self.len)==self.digits.len(){self.overflow=true;}
                else{self.digits[usize::from(self.len)]=key;self.len+=1;}
            },
            8|127=>{
                if self.overflow{self.overflow=false;}
                else if self.len>0{self.len-=1;self.digits[usize::from(self.len)]=0;}
            },
            _=>{},
        }
    }
    pub(super) fn set(&mut self,value:usize)->bool{
        if value>super::fragmented::MAX_DOCUMENT{return false;}
        self.digits=[b'0'+(value/100) as u8,b'0'+(value/10%10) as u8,b'0'+(value%10) as u8];
        self.len=3;self.overflow=false;true
    }
    /// A blank preview begins at the actual caret; invalid digits never
    /// silently become a different target when another navigation key arrives.
    pub(super) fn origin(&self,caret:usize,limit:usize)->Option<usize>{
        if !self.overflow&&self.len==0{(caret<=limit).then_some(caret)}else{self.target(limit)}
    }
    pub(super) fn target(&self,limit:usize)->Option<usize>{
        if self.overflow||self.len==0||limit>super::fragmented::MAX_DOCUMENT{return None;}
        let n=self.digits().iter().fold(0usize,|n,&b|n*10+usize::from(b-b'0'));
        (n<=limit).then_some(n)
    }
}
/// Word navigation matches the short editor's space-separated tokens and
/// treats a literal newline as an additional separator in multiline Notes.
pub(super) fn word_target(bytes:&[u8],start:usize,back:bool)->Option<usize>{
    if start>bytes.len(){return None;}
    let separator=|b|matches!(b,b' '|b'\n');
    let mut at=start;
    if back{
        while at>0&&separator(bytes[at-1]){at-=1;}
        while at>0&&!separator(bytes[at-1]){at-=1;}
    }else{
        while at<bytes.len()&&!separator(bytes[at]){at+=1;}
        while at<bytes.len()&&separator(bytes[at]){at+=1;}
    }
    Some(at)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn every_legal_large_and_compact_offset_round_trips_without_truncation(){
        for limit in [0,1,40,256]{
            for n in 0..=limit{
                let mut target=GoTo::new();assert!(target.set(n));assert_eq!(target.target(limit),Some(n));
                assert_eq!(target.digits().len(),3);
                if n>0{assert_eq!(target.target(n-1),None);}
            }
        }
    }
    #[test]
    fn typing_overflow_is_not_a_valid_truncated_target_and_backspace_recovers(){
        let mut target=GoTo::new();assert_eq!(target.target(256),None);
        for key in *b"0259"{target.edit(key);}
        assert!(target.overflow());assert_eq!(target.digits(),b"025");assert_eq!(target.target(256),None);
        target.edit(8);assert!(!target.overflow());assert_eq!(target.target(40),Some(25));
        target.edit(127);assert_eq!(target.digits(),b"02");assert_eq!(target.target(40),Some(2));
        target.edit(b'x');assert_eq!(target.digits(),b"02");
        assert!(!target.set(257));assert_eq!(target.digits(),b"02");
        assert!(target.set(256));assert_eq!(target.target(40),None);assert_eq!(target.target(256),Some(256));
    }
}

#[cfg(test)]
#[test]
fn word_preview_steps_match_independent_token_starts_at_every_offset(){
    let mut body=[b'a';256];
    for i in 0..256{if i%17==0{body[i]=b'\n';}else if i%7==0{body[i]=b' ';}}
    for len in [0,1,2,40,256]{
        let text=&body[..len];
        let starts:Vec<_>=(0..len).filter(|&i|!matches!(text[i],b' '|b'\n')&&(i==0||matches!(text[i-1],b' '|b'\n'))).collect();
        for at in 0..=len{
            let prev=starts.iter().copied().filter(|&i|i<at).last().unwrap_or(0);
            let next=starts.iter().copied().find(|&i|i>at).unwrap_or(len);
            assert_eq!(word_target(text,at,true),Some(prev));
            assert_eq!(word_target(text,at,false),Some(next));
        }
        assert_eq!(word_target(text,len+1,false),None);
    }
}
