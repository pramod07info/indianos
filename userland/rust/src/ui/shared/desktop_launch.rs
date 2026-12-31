//! Authenticated PID1/PID4 launcher acknowledgements and utility input routing.
pub const OPEN_NOTES: u8 = 15;
pub const FILES_NOTES_PRESS: u8 = 16;
/// Persistent acknowledgement for a native utility modal (never an app launch).
pub const UTILITY_INPUT: u8 = 17;
pub const FILES_BROWSE_PRESS: u8 = 18;
pub const FILES_ROW_FIRST: u8 = 19;
pub const FILES_ROW_LAST: u8 = 21;
pub const FILES_READER_PRESS:u8=22;
pub const FILES_FIRST_PRESS:u8=23;
pub const FILES_FILTER_PRESS:u8=24;
pub const NOTES_MENU_FIRST:u8=25;
#[path="notes_menu_layout.rs"]
mod notes_menu_layout;
pub fn notes_menu_pointer_result(origin:(u16,u16),point:(u16,u16))->Option<u8>{
    notes_menu_layout::text_cell(origin,point)
        .or_else(||notes_menu_layout::hit(origin,point).map(|slot|NOTES_MENU_FIRST+slot))
}
pub fn notes_menu_action(result:u8)->Option<u8>{
    let index=result.checked_sub(NOTES_MENU_FIRST)? as usize;
    notes_menu_layout::ACTIONS.get(index).map(|entry|entry.0)
}
pub fn notes_text_cell_result(result:u8)->Option<u8>{
    notes_menu_layout::text_cell_coordinates(result).map(|_|result)
}
pub fn notes_text_cell_may_close(result:u8)->bool{
    notes_menu_layout::text_cell_candidate(result)==Some(notes_menu_layout::CLOSE_MENU)
}


/// Only these physical keys can enter the utility namespace. Lowercase A
/// remains the desktop's close shortcut; uppercase A is a hex digit.
pub fn utility_input(key: u8) -> bool {
    matches!(key, b'0'..=b'9' | b'b'..=b'f' | b'A'..=b'F' |
        b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'.' | b's' | b'x' |
        b'h' | b'n' | b't' | b'i' | b'k' | b'm' | b'g' | 8 | 127)
}

// Same location as the PID2 listing's action hint, in client coordinates.
#[path = "files_browser_layout.rs"]
mod files_browser_layout;
pub const FILES_NOTES_RECT: (u16, u16, u16, u16) = (
    files_browser_layout::FIELD_X, files_browser_layout::FIELD_ROWS[6],
    files_browser_layout::NOTES_ACTION_WIDTH, files_browser_layout::FIELD_HEIGHT,
);
pub const FILES_READER_RECT:(u16,u16,u16,u16)=(
    files_browser_layout::READER_ACTION_X,files_browser_layout::FIELD_ROWS[6],
    files_browser_layout::READER_ACTION_WIDTH,files_browser_layout::FIELD_HEIGHT,
);

pub fn files_action_press(request: &[u8]) -> bool {
    matches!(request, [b'M', _, _, _, _, buttons] if buttons & 1 != 0)
}

pub const FILES_BROWSE_RECT: (u16,u16,u16,u16) = (
    files_browser_layout::BADGE_X,files_browser_layout::OVERLAY_HEIGHT,
    files_browser_layout::BADGE_WIDTH,files_browser_layout::BADGE_HEIGHT,
);
pub fn files_notes_hit(origin:(u16,u16),point:(u16,u16))->bool{
    files_action_hit(FILES_NOTES_RECT,origin,point)
}
pub fn files_browse_hit(origin:(u16,u16),point:(u16,u16))->bool{
    files_action_hit(FILES_BROWSE_RECT,origin,point)
}
pub fn files_reader_hit(origin:(u16,u16),point:(u16,u16))->bool{
    files_action_hit(FILES_READER_RECT,origin,point)
}
/// Only three visible listing rows, never the search field, preview,
/// gaps, Notes footer or browse badge. The PID2 page still decides whether
/// the pressed row is a valid selectable entry.
pub fn files_row_hit(origin:(u16,u16),point:(u16,u16))->Option<u8>{
    (0..3u8).find(|&slot|files_action_hit((
        files_browser_layout::FIELD_X,files_browser_layout::FIELD_ROWS[2+usize::from(slot)],
        files_browser_layout::FIELD_WIDTH,files_browser_layout::FIELD_HEIGHT),origin,point))
}
pub fn files_row_result(result:u8)->Option<u8>{
    (FILES_ROW_FIRST..=FILES_ROW_LAST).contains(&result).then(||result-FILES_ROW_FIRST)
}
/// At most one transient intent can come from a visible client coordinate.
/// The PID1/PID2 guards still independently require foreground/active page.
pub fn files_pointer_result(origin:(u16,u16),point:(u16,u16))->Option<u8>{
    if files_action_hit((files_browser_layout::READER_ACTION_X,files_browser_layout::FIELD_ROWS[0],
        files_browser_layout::READER_ACTION_WIDTH,files_browser_layout::FIELD_HEIGHT),origin,point){
        Some(FILES_FILTER_PRESS)
    }
    else if files_action_hit((files_browser_layout::FIELD_X,files_browser_layout::FIELD_ROWS[6],
        files_browser_layout::FIRST_ACTION_WIDTH,files_browser_layout::FIELD_HEIGHT),origin,point){
        Some(FILES_FIRST_PRESS)
    }
    else if files_notes_hit(origin,point){Some(FILES_NOTES_PRESS)}
    else if files_reader_hit(origin,point){Some(FILES_READER_PRESS)}
    else if files_browse_hit(origin,point){Some(FILES_BROWSE_PRESS)}
    else {files_row_hit(origin,point).map(|row|FILES_ROW_FIRST+row)}
}
fn files_action_hit(rect:(u16,u16,u16,u16),origin:(u16,u16),point:(u16,u16))->bool{
    let (x,y,w,h)=rect;
    matches!((point.0.checked_sub(origin.0), point.1.checked_sub(origin.1)),
        (Some(dx), Some(dy)) if (x..x+w).contains(&dx) && (y..y+h).contains(&dy))
}

/// PID1 only honors a launch result on a real Apps/Search activation.
pub fn notes_activation(mode: u8, request: &[u8]) -> bool {
    matches!(mode, 1 | 2) && notes_input(request)
}

pub fn notes_input(request: &[u8]) -> bool {
    request == b"K\n" || matches!(request, [b'M', _, _, _, _, buttons] if buttons & 1 != 0)
}

#[cfg(test)]
#[test]
fn only_physical_activation_of_the_apps_surfaces_admits_notes() {
    for mode in 0..=15 {
        for request in [b"K\n".as_slice(), b"M\0\0\0\0\x01", b"M\0\0\0\0\0", b"K\t", b"Kn", b"V p"] {
            assert_eq!(notes_activation(mode, request),
                matches!(mode, 1 | 2) && (request == b"K\n" || request.last() == Some(&1)));
        }
    }
}

#[cfg(test)]
#[test]
fn files_notes_hit_uses_visible_footer_and_rejects_adjacent_rows() {
    let origin=(54,119);
    let (x,y,w,h)=FILES_NOTES_RECT;
    assert!(files_notes_hit(origin,(origin.0+x,origin.1+y)));
    assert!(files_notes_hit(origin,(origin.0+x+w-1,origin.1+y+h-1)));
    assert!(!files_notes_hit(origin,(origin.0+x,origin.1+y-1)));
    assert!(!files_notes_hit(origin,(origin.0+x,origin.1+y+h)));
    assert!(!files_notes_hit(origin,(origin.0+x-1,origin.1+y)));
    assert!(!files_notes_hit(origin,(origin.0+x+w,origin.1+y)));
}


#[cfg(test)]
#[test]
fn utility_keyboard_has_no_global_power_focus_or_activation_shortcut() {
    for key in [b'a', b'q', b'R', b'S', b'j', b'p', b'y', b'\n', b'\t', 0] {
        assert!(!utility_input(key));
    }
    for &key in b"0123456789ABCDEFbcdef+-*/%=.sxhntikmg" {
        assert!(utility_input(key));
    }
    assert!(utility_input(8));
    assert!(utility_input(127));
}


#[cfg(test)]
#[test]
fn browse_button_uses_the_shared_badge_bounds_and_not_notes_footer(){
    let origin=(54,119);
    let (x,y,w,h)=FILES_BROWSE_RECT;
    for point in [(origin.0+x,origin.1+y),(origin.0+x+w-1,origin.1+y+h-1)]{
        assert!(files_browse_hit(origin,point));assert!(!files_notes_hit(origin,point));
    }
    for point in [(origin.0+x-1,origin.1+y),(origin.0+x+w,origin.1+y),(origin.0+x,origin.1+y-1),(origin.0+x,origin.1+y+h)]{
        assert!(!files_browse_hit(origin,point));
    }
    assert!(files_action_press(b"M\0\0\0\0\x01"));
    assert!(!files_action_press(b"M\0\0\0\0\0"));
    assert!(!files_action_press(b"Kv"));
}


#[cfg(test)]
#[test]
fn listing_row_hits_admit_only_three_exact_text_lanes(){
    let origin=(54,119);let x=origin.0+files_browser_layout::FIELD_X;
    for slot in 0..3u8{
        let y=origin.1+files_browser_layout::FIELD_ROWS[2+usize::from(slot)];
        assert_eq!(files_row_hit(origin,(x,y)),Some(slot));
        assert_eq!(files_row_hit(origin,(x+263,y+13)),Some(slot));
        for point in [(x-1,y),(x+264,y),(x,y+14),(x,y-1)]{
            assert_eq!(files_row_hit(origin,point),None);
        }
        assert_eq!(files_row_result(FILES_ROW_FIRST+slot),Some(slot));
    }
    for i in [0,18,22,255]{assert_eq!(files_row_result(i),None);}
}


#[cfg(test)]
#[test]
fn notes_and_reader_buttons_have_disjoint_exact_visible_label_lanes(){
    let origin=(54,119);
    let (x,y,w,h)=FILES_READER_RECT;
    assert!(files_reader_hit(origin,(origin.0+x,origin.1+y)));
    assert!(files_reader_hit(origin,(origin.0+x+w-1,origin.1+y+h-1)));
    assert!(!files_reader_hit(origin,(origin.0+x-1,origin.1+y)));
    assert!(!files_reader_hit(origin,(origin.0+x+w,origin.1+y)));
    assert!(!files_notes_hit(origin,(origin.0+x,origin.1+y)));
    assert!(!files_browse_hit(origin,(origin.0+x,origin.1+y)));
}

#[cfg(test)]
#[test]
fn every_client_pixel_has_at_most_one_files_pointer_intent(){
    let origin=(54,119);
    let mut count=[0usize;7];
    for y in 0..140u16{
        for x in 0..320u16{
            let point=(origin.0+x,origin.1+y);
            let notes=files_notes_hit(origin,point);
            let reader=files_reader_hit(origin,point);
            let browse=files_browse_hit(origin,point);
            let row=files_row_hit(origin,point);
            assert!(notes as u8+reader as u8+browse as u8+row.is_some() as u8<=1);
            let result=files_pointer_result(origin,point);
            match result{
                Some(FILES_NOTES_PRESS)=>{assert!(notes);count[0]+=1;},
                Some(FILES_FIRST_PRESS)=>{assert!(notes);count[5]+=1;},
                Some(FILES_FILTER_PRESS)=>{assert!(!notes&&!reader&&!browse&&row.is_none());count[6]+=1;},
                Some(FILES_READER_PRESS)=>{assert!(reader);count[1]+=1;},
                Some(FILES_BROWSE_PRESS)=>{assert!(browse);count[2]+=1;},
                Some(n @ FILES_ROW_FIRST..=FILES_ROW_LAST)=>{assert_eq!(row,Some(n-FILES_ROW_FIRST));count[3]+=1;},
                None=>{assert!(!notes&&!reader&&!browse&&row.is_none());count[4]+=1;},
                other=>panic!("unexpected pointer action {other:?}")
            }
        }
    }
    assert_eq!(count[..4],[96*14,72*14,264*24,3*264*14]);
    assert_eq!(count[5],84*14);
    assert_eq!(count[6],72*14);
    assert_eq!(count.iter().sum::<usize>(),320*140);
}
