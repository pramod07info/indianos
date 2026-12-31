//! Shared PID2 listing and PID4 pointer geometry in client coordinates.
pub const FIELD_HEIGHT: u16 = 14;
pub const FIELD_ROWS: [u16; 7] = [0, 16, 32, 48, 64, 80, 96];
pub const FIELD_X: u16 = 18;
pub const FIELD_WIDTH: u16 = 22 * 12;
pub const OVERLAY_HEIGHT: u16 = FIELD_ROWS[6] + FIELD_HEIGHT;
pub const BADGE_HEIGHT: u16 = 24;
pub const BADGE_X: u16 = 15;
pub const BADGE_WIDTH: u16 = 264;
pub const BADGE_LABEL: &[u8] = b"V BROWSE/CLOSE";
pub const LISTING_ACTIONS: &[u8] = b"D OPEN IN NOTES O READ";
pub const NOTES_ACTION_WIDTH:u16=15*12;
pub const READER_ACTION_X:u16=FIELD_X+16*12;
pub const READER_ACTION_WIDTH:u16=6*12;
pub const FIRST_ACTION_WIDTH:u16=7*12;
pub const READER_HEX_LABEL:&[u8]=b"X HEX  ";
pub const READER_TEXT_LABEL:&[u8]=b"X TEXT ";
pub const READER_HEX_ONLY_LABEL:&[u8]=b"HEX    ";
pub const READER_HELP_LABEL:&[u8]=b"H HELP  ";
pub const READER_RESULTS_LABEL:&[u8]=b"A LIST  ";
pub const READER_BACK_LABEL:&[u8]=b" BACK";
pub const BADGE_TEXT_Y: u16 = OVERLAY_HEIGHT + 5;
const _: () = {
    assert!(OVERLAY_HEIGHT + BADGE_HEIGHT == 134);
    assert!(LISTING_ACTIONS.len()*12==FIELD_WIDTH as usize);
    assert!(READER_ACTION_X+READER_ACTION_WIDTH==FIELD_X+FIELD_WIDTH);
    assert!(READER_HEX_LABEL.len()*12==FIRST_ACTION_WIDTH as usize);
    assert!(READER_TEXT_LABEL.len()==READER_HEX_LABEL.len());
    assert!(READER_HEX_ONLY_LABEL.len()==READER_HEX_LABEL.len());
    assert!((READER_HEX_LABEL.len()+READER_HELP_LABEL.len())*12==NOTES_ACTION_WIDTH as usize);
    assert!(READER_RESULTS_LABEL.len()==READER_HELP_LABEL.len());
    let mut row = 1;
    while row < FIELD_ROWS.len() {
        assert!(FIELD_ROWS[row] == FIELD_ROWS[row - 1] + FIELD_HEIGHT + 2);
        row += 1;
    }
};
