//! Compact case-sensitive printable ASCII face for the native document
//! fields. Reuses the existing glyphs for shared uppercase/digits/symbols;
//! the added lowercase and punctuation are original 5x7 bitmap shapes.
//! Legacy shell fields still use font5x7 unchanged.

pub const fn glyph(ch:u8)->[u8;7]{
    match ch{
        b'a'=>[0,0,14,1,15,17,15],
        b'b'=>[16,16,30,17,17,17,30],
        b'c'=>[0,0,14,16,16,17,14],
        b'd'=>[1,1,15,17,17,17,15],
        b'e'=>[0,0,14,17,31,16,14],
        b'f'=>[6,9,8,28,8,8,8],
        b'g'=>[0,0,15,17,15,1,14],
        b'h'=>[16,16,30,17,17,17,17],
        b'i'=>[4,0,12,4,4,4,14],
        b'j'=>[2,0,6,2,2,18,12],
        b'k'=>[16,16,18,20,24,20,18],
        b'l'=>[12,4,4,4,4,4,14],
        b'm'=>[0,0,26,21,21,21,21],
        b'n'=>[0,0,30,17,17,17,17],
        b'o'=>[0,0,14,17,17,17,14],
        b'p'=>[0,0,30,17,30,16,16],
        b'q'=>[0,0,15,17,15,1,1],
        b'r'=>[0,0,22,25,16,16,16],
        b's'=>[0,0,15,16,14,1,30],
        b't'=>[8,8,30,8,8,9,6],
        b'u'=>[0,0,17,17,17,19,13],
        b'v'=>[0,0,17,17,17,10,4],
        b'w'=>[0,0,17,17,21,21,10],
        b'x'=>[0,0,17,10,4,10,17],
        b'y'=>[0,0,17,17,15,1,14],
        b'z'=>[0,0,31,2,4,8,31],
        b'"'=>[10,10,10,0,0,0,0],
        b'#'=>[10,10,31,10,31,10,10],
        b'$'=>[4,15,20,14,5,30,4],
        b'%'=>[25,26,2,4,8,11,19],
        b'&'=>[12,18,20,8,21,18,13],
        b'\''=>[4,4,8,0,0,0,0],
        b'('=>[2,4,8,8,8,4,2],
        b')'=>[8,4,2,2,2,4,8],
        b'*'=>[0,21,14,31,14,21,0],
        b'+'=>[0,4,4,31,4,4,0],
        b','=>[0,0,0,0,0,4,8],
        b';'=>[0,4,4,0,4,4,8],
        b'<'=>[1,2,4,8,4,2,1],
        b'@'=>[14,17,23,21,23,16,14],
        b'\\'=>[16,16,8,4,2,1,1],
        b'^'=>[4,10,17,0,0,0,0],
        b'`'=>[8,4,2,0,0,0,0],
        b'{'=>[2,4,4,8,4,4,2],
        b'|'=>[4,4,4,4,4,4,4],
        b'}'=>[8,4,4,2,4,4,8],
        b'~'=>[0,0,9,22,0,0,0],
        _=>super::font5x7::glyph(ch),
    }
}

#[cfg(test)]
#[test]
fn printable_ascii_has_distinct_case_and_no_unsupported_fallback(){
    for a in 32..=126u8{
        let mask=glyph(a);
        assert!(mask.iter().all(|row|*row<32));
        assert_eq!(mask==[0;7],a==b' ');
        for b in a+1..=126{assert_ne!(mask,glyph(b),"duplicate glyph {a} {b}");}
    }
    for c in b'A'..=b'Z'{assert_eq!(glyph(c),super::font5x7::glyph(c));}
    for c in b'0'..=b'9'{assert_eq!(glyph(c),super::font5x7::glyph(c));}
    assert_ne!(glyph(b'a'),glyph(b'A'));
}
