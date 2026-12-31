//! Exact native PID3 Notes menu labels and their client-local pointer lanes.
//! Geometry identifies a candidate only; PID3 must verify that the menu and
//! the matching label are currently visible before accepting a navigation.
pub const FIELD_X:u16=24;
pub const FIELD_HEIGHT:u16=14;
pub const FIELD_WIDTH:u16=270;
pub const FIELD_ROWS:[u16;4]=[123,143,162,181];
pub const SHELF_HELP:&[u8]=b"S SHELF H HELP TAB";
pub const RECENT_FAVORITES:&[u8]=b"R RECENT P FAVORITES";
pub const ENTRY_HINT:&[u8]=b"N NEW O OPEN B BROWSE";
// Help uses the same first and second footer lanes. The authenticated
// receiver, not compositor geometry, interprets them against its page.
pub const HELP_HINT:&[u8]=b"PREV  NEXT   1-6 KEYS";
pub fn help_direction(candidate:u8)->Option<u8>{
    match candidate{b'n'=>Some(0x10),b'o'=>Some(0x0e),_=>None}
}
// Uppercase C is a distinct close-menu intent, never keyboard C.
pub const CLOSE_MENU:u8=b'C';
pub const ACTIONS:[(u8,usize,u16,u16);9]=[
    (b's',1,0,7),(b'h',1,8,6),
    (b'r',2,0,8),(b'p',2,9,11),
    (b'n',3,0,5),(b'o',3,6,6),(b'b',3,13,8),
    (b'\t',0,18,4),(CLOSE_MENU,1,15,3),
];
pub fn allowed(key:u8)->bool{!matches!(key,b'\t'|CLOSE_MENU)&&ACTIONS.iter().any(|entry|entry.0==key)}
pub fn requires_entry_hint(key:u8)->bool{matches!(key,b'n'|b'o'|b'b')}
pub fn hit(origin:(u16,u16),point:(u16,u16))->Option<u8>{
    let dx=point.0.checked_sub(origin.0)?;
    let dy=point.1.checked_sub(origin.1)?;
    ACTIONS.iter().position(|&(_,row,col,width)|{
        let x=FIELD_X+12*col;let y=FIELD_ROWS[row];
        (x..x+12*width).contains(&dx)&&(y..y+FIELD_HEIGHT).contains(&dy)
    }).map(|slot|slot as u8)
}
#[cfg(test)]
#[test]
fn pointer_lanes_match_every_displayed_title_and_are_disjoint(){
    let origin=(30,45);
    for (slot,&(key,row,col,width)) in ACTIONS.iter().enumerate(){
        let label=match row{0=>b"RECENT NOTES      BACK",1=>SHELF_HELP,2=>RECENT_FAVORITES,_=>ENTRY_HINT};
        if row==0{assert_eq!(&label[usize::from(col)..],b"BACK");assert_eq!(key,b'\t');}
        else if key==CLOSE_MENU{assert_eq!(&label[usize::from(col)..],b"TAB");}
        else{assert_eq!(label[usize::from(col)].to_ascii_lowercase(),key);}
        let x=origin.0+FIELD_X+col*12;let y=origin.1+FIELD_ROWS[row];
        assert_eq!(hit(origin,(x,y)),Some(slot as u8));
        assert_eq!(hit(origin,(x+width*12-1,y+13)),Some(slot as u8));
        for p in [(x-1,y),(x+width*12,y),(x,y-1),(x,y+14)]{assert_eq!(hit(origin,p),None);}
    }
    assert_eq!(&HELP_HINT[..4],b"PREV");
    assert_eq!(&HELP_HINT[6..10],b"NEXT");
    assert_eq!(help_direction(ACTIONS[4].0),Some(0x10));
    assert_eq!(help_direction(ACTIONS[5].0),Some(0x0e));
    for key in [b'\n',b'\t',b'q',b'v',0]{assert!(!allowed(key));assert_eq!(help_direction(key),None);}
}
