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

#[test]
fn scoped_search_details_bookmark_and_filter_rollback_remain_read_only() {
    use crate::files_browser::Scope;
    let mut b = Browser::new();
    b.refresh(b"f:readme\nf:notice.txt\nd:docs\n").unwrap();
    assert_eq!(b.stats(), (1,3,3));
    assert!(b.remember());
    b.set_scope(Scope::Folders);
    assert_eq!(b.stats(), (1,1,3));
    assert_eq!(b.jump_mark(), b"BOOKMARK FILTERED");
    b.set_scope(Scope::Files);
    b.at_edge(true);
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"notice.txt");
    assert_eq!(b.jump_mark(), b"BOOKMARK SELECTED");
    assert!(b.clear_mark());
    assert_eq!(b.jump_mark(), b"NO BOOKMARK");
    b.at_edge(true);
    assert!(b.remember());
    let before = b.snapshot();
    for &k in b"txt" { b.filter_key(k); }
    b.cycle_matching(); // Prefix: TXT is not the start of notice.txt.
    assert_eq!(b.stats(), (0,0,3));
    b.cycle_matching(); // Suffix.
    assert_eq!(b.stats(), (1,1,3));
    b.cycle_matching(); // Whole name.
    assert_eq!(b.stats(), (0,0,3));
    b.restore(before);
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"notice.txt");
    b.refresh(b"f:readme\n").unwrap();
    assert_eq!(b.jump_mark(), b"BOOKMARK NOT PRESENT");
    b.reset_filter();
    assert_eq!(b.stats(), (1,1,1));
}
