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
// These two client rows may hold menu buttons or actual document text.
// Preserve exact cell geometry through the authenticated pointer exchange;
// PID3 interprets against its current page instead of trusting compositor
// guesses about what a click means. The old title/footer lanes remain.
pub const TEXT_CELL_FIRST:u8=64;
pub const TEXT_CELL_COLUMNS:u8=22;
pub fn text_cell(origin:(u16,u16),point:(u16,u16))->Option<u8>{
    let x=point.0.checked_sub(origin.0)?.checked_sub(FIELD_X)?;
    let y=point.1.checked_sub(origin.1)?;
    let col=x/12;
    if col>=u16::from(TEXT_CELL_COLUMNS){return None;}
    let row=(1..=2).find(|&row|{
        let top=FIELD_ROWS[row];(top..top+FIELD_HEIGHT).contains(&y)
    })?;
    Some(TEXT_CELL_FIRST+(row as u8-1)*TEXT_CELL_COLUMNS+col as u8)
}
pub fn text_cell_coordinates(code:u8)->Option<(u8,u8)>{
    let slot=code.checked_sub(TEXT_CELL_FIRST)?;
    if slot>=2*TEXT_CELL_COLUMNS{return None;}
    Some((1+slot/TEXT_CELL_COLUMNS,slot%TEXT_CELL_COLUMNS))
}
pub fn text_cell_candidate(code:u8)->Option<u8>{
    let (row,col)=text_cell_coordinates(code)?;
    ACTIONS.iter().find(|&&(_,lane,start,width)|{
        lane==usize::from(row)&&(start..start+width).contains(&u16::from(col))
    }).map(|entry|entry.0)
}

#[cfg(test)]
#[test]
fn exact_text_cell_geometry_matches_existing_menu_lanes_and_rejects_gutters(){
    let origin=(30,45);
    for row in 1..=2{
        for col in 0..TEXT_CELL_COLUMNS{
            let x=origin.0+FIELD_X+u16::from(col)*12;
            let y=origin.1+FIELD_ROWS[row];
            let code=text_cell(origin,(x,y)).unwrap();
            assert_eq!(text_cell(origin,(x+11,y+13)),Some(code));
            assert_eq!(text_cell_coordinates(code),Some((row as u8,col)));
            assert_eq!(text_cell_candidate(code),hit(origin,(x,y)).map(|i|ACTIONS[usize::from(i)].0));
        }
        let y=origin.1+FIELD_ROWS[row];
        for p in [(origin.0+FIELD_X-1,y),(origin.0+FIELD_X+264,y),
            (origin.0+FIELD_X,y-1),(origin.0+FIELD_X,y+14)]{
            assert_eq!(text_cell(origin,p),None);
        }
    }
    for code in 0..=255u8{
        assert_eq!(text_cell_coordinates(code).is_some(),(64..108).contains(&code));
    }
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
