use crate::files_browser::{Browser, ListingError, Order};

#[test]
fn root_snapshot_is_atomic_and_rejects_partial_or_unsafe_rows() {
    let mut browser = Browser::new();
    browser.refresh(b"f:readme\nd:docs\n").unwrap();
    let selected = browser.selected();
    assert_eq!(browser.refresh(b"f:lost"), Err(ListingError::Malformed));
    assert_eq!(browser.refresh(b"f:../etc\n"), Err(ListingError::Malformed));
    assert_eq!(browser.refresh(b"f:readme\nd:readme\n"), Err(ListingError::Duplicate));
    assert_eq!(browser.refresh(&[b'x'; 73]), Err(ListingError::TooLong));
    assert_eq!(browser.selected(), selected);
    assert_eq!(browser.page().2, 2);
}

#[test]
fn files_filter_paging_sort_and_refresh_keep_a_valid_selection() {
    let mut browser = Browser::new();
    browser.refresh(b"f:b\nf:a\nf:c\nd:docs\nf:README\n").unwrap();
    browser.move_by(3);
    assert_eq!(browser.selected().unwrap().name.as_bytes(), b"docs");
    assert_eq!((browser.page().1, browser.page().2), (3, 5));
    for mode in [Order::NamesAscending, Order::NamesDescending, Order::DirectoriesFirst] {
        browser.cycle_order();
        assert_eq!(browser.order(), mode);
        assert_eq!(browser.selected().unwrap().name.as_bytes(), b"docs");
    }
    assert!(browser.ordered_matches().0[0].unwrap().directory);
    browser.filter_key(b'M');
    browser.filter_key(b'E');
    assert_eq!(browser.selected().unwrap().name.as_bytes(), b"README");
    browser.refresh(b"d:docs\nf:manual\n").unwrap();
    assert_eq!(browser.query(), b"me");
    assert!(browser.selected().is_none());
    browser.filter_key(8);
    assert_eq!(browser.selected().unwrap().name.as_bytes(), b"manual");
    browser.filter_key(0);
    assert_eq!(browser.page().2, 2);
}
