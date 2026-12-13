//! One sequence-bound PID4 acknowledgement, not a persistent desktop mode.
pub const OPEN_NOTES: u8 = 15;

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
