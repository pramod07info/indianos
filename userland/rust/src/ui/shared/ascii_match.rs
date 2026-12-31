//! One exact ASCII substring predicate for Notes search. Offsets are byte
//! positions, not visual columns; soft wrapping never creates extra bytes.
pub fn at(text:&[u8],query:&[u8],offset:usize,exact_case:bool,whole_word:bool)->bool{
    let Some(end)=offset.checked_add(query.len())else{return false;};
    if query.is_empty(){return false;}
    let Some(candidate)=text.get(offset..end)else{return false;};
    let equal=if exact_case{candidate==query}else{candidate.eq_ignore_ascii_case(query)};
    if !equal{return false;}
    let word=|b:u8|b.is_ascii_alphanumeric()||b==b'_';
    !whole_word||(offset.checked_sub(1).is_none_or(|i|!word(text[i]))&&
        text.get(end).is_none_or(|&b|!word(b)))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_case_word_boundaries_and_overlapping_literal_offsets(){
        let text=b"cat CAT cats cat_cat\ncat";
        assert!(at(text,b"cat",0,true,true));
        assert!(at(text,b"cat",4,false,true));
        assert!(!at(text,b"cat",4,true,true));
        assert!(!at(text,b"cat",8,false,true));
        assert!(!at(text,b"cat",13,false,true));
        assert!(at(text,b"cat",21,true,true));
        assert!(at(b"aaaa",b"aa",1,true,false));
        assert!(!at(text,b"",0,false,false));
        assert!(!at(text,b"a",usize::MAX,false,false));
    }
}
