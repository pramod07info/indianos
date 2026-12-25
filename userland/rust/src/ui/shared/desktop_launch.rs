//! One sequence-bound PID4 acknowledgement, not a persistent desktop mode.
pub const OPEN_NOTES: u8 = 15;
pub const FILES_NOTES_PRESS: u8 = 16;
// Same location as the PID2 listing's action hint, in client coordinates.
#[path = "files_browser_layout.rs"]
mod files_browser_layout;
pub const FILES_NOTES_RECT: (u16, u16, u16, u16) = (
    files_browser_layout::FIELD_X, files_browser_layout::FIELD_ROWS[6],
    files_browser_layout::FIELD_WIDTH, files_browser_layout::FIELD_HEIGHT,
);

pub fn files_notes_press(request: &[u8]) -> bool {
    matches!(request, [b'M', _, _, _, _, buttons] if buttons & 1 != 0)
}

pub fn files_notes_hit(origin: (u16, u16), point: (u16, u16)) -> bool {
    let (x, y, w, h) = FILES_NOTES_RECT;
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
