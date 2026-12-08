#![allow(dead_code)]

#[path = "../src/files_browser.rs"]
mod files_browser;
#[path = "../src/files_browser_view.rs"]
mod files_browser_view;
#[path = "../src/terminal_fs.rs"]
mod terminal_fs;

use files_browser::{Browser, Scope};
use files_browser_view::{fields, ListingStatus};

#[test]
fn malformed_listing_discards_stale_rows_and_can_recover_on_refresh() {
    let mut browser = Browser::new();
    let status = ListingStatus::refresh(&mut browser, b"f:readme\n");
    let populated = fields(&browser, status, false, b" ");
    assert_eq!(populated[2].bytes(), b"> FILE readme");
    assert_eq!(populated[6].bytes(), b"F FIND S SORT W VIEWS");

    let status = ListingStatus::refresh(&mut browser, b"f:../etc\n");
    assert!(browser.selected().is_none());
    assert_eq!(browser.jump_mark(), b"NO BOOKMARK");
    let invalid = fields(&browser, status, false, b" ");
    assert_eq!(invalid[2].bytes(), b"LIST UNAVAILABLE");
    assert_eq!(invalid[3].bytes(), b"INVALID LISTING");
    assert_eq!(invalid[4].bytes(), b" ");
    assert_eq!(invalid[6].bytes(), b"R RETRY V CLOSE");

    let status = ListingStatus::refresh(&mut browser, b"");
    let empty = fields(&browser, status, false, b" ");
    assert_eq!(empty[2].bytes(), b"EMPTY DIRECTORY");
    assert_eq!(empty[3].bytes(), b"SHARED IS READ ONLY");
    assert_eq!(empty[6].bytes(), b"R REFRESH V CLOSE");
}

#[test]
fn filtered_empty_list_suggests_reset_only_after_find_edit() {
    let mut browser = Browser::new();
    let status = ListingStatus::refresh(&mut browser, b"f:readme\n");
    browser.set_scope(Scope::Folders);
    let filtered = fields(&browser, status, false, b" ");
    assert_eq!(filtered[2].bytes(), b"NO MATCH IN THIS VIEW");
    assert_eq!(filtered[6].bytes(), b"X RESET FILTERS");

    let editing = fields(&browser, status, true, b" ");
    assert_eq!(editing[6].bytes(), b"TAB DONE  BS DELETE");

    browser.reset_filter();
    let recovered = fields(&browser, status, false, b" ");
    assert_eq!(recovered[2].bytes(), b"> FILE readme");
    assert_eq!(recovered[6].bytes(), b"F FIND S SORT W VIEWS");
}

#[test]
fn saved_views_restore_independent_criteria_and_exact_current_selection() {
    use crate::files_browser::{Match, Order};
    let mut b = Browser::new();
    b.refresh(b"f:readme\nf:report\nd:docs\n").unwrap();
    assert_eq!(b.apply_view(), Err(b"EMPTY VIEW SLOT".as_slice()));
    assert_eq!(b.save_view(), b"VIEW SAVED");
    b.move_view_slot(99);
    assert_eq!(b.views().1, 1);
    b.cycle_order();
    b.set_scope(Scope::Files);
    b.cycle_matching();
    b.filter_key(b'r');
    b.at_edge(true);
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"report");
    assert_eq!(b.save_view(), b"VIEW SAVED");
    assert_eq!(b.save_view(), b"VIEW UPDATED");
    b.move_view_slot(-99);
    assert_eq!(b.views().1, 0);
    assert_eq!(b.apply_view(), Ok(()));
    assert_eq!(b.query(), b"");
    assert_eq!((b.order(), b.scope(), b.matching()), (Order::Source, Scope::All, Match::Contains));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"readme");
    b.move_view_slot(1);
    assert_eq!(b.apply_view(), Ok(()));
    assert_eq!((b.order(), b.scope(), b.matching()), (Order::NamesAscending, Scope::Files, Match::Prefix));
    assert_eq!(b.query(), b"r");
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"report");
    assert_eq!(b.clear_view(), b"VIEW CLEARED");
    assert_eq!(b.apply_view(), Err(b"EMPTY VIEW SLOT".as_slice()));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"report");
    assert!(b.views().0[0].is_some());
}

#[test]
fn refreshing_never_recalls_a_deleted_selection_or_replaces_the_live_listing() {
    let mut b = Browser::new();
    b.refresh(b"f:beta\nf:book\n").unwrap();
    b.filter_key(b'b');
    b.save_view();
    b.refresh(b"f:baker\n").unwrap();
    b.refresh(b"f:baker\nf:beta\n").unwrap();
    assert_eq!(b.apply_view(), Ok(()));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"baker");
    assert_eq!(b.page().2, 2);
    b.refresh(b"d:docs\n").unwrap();
    assert_eq!(b.apply_view(), Ok(()));
    assert!(b.selected().is_none());
    assert_eq!(b.query(), b"b");
    assert!(Browser::new().views().0.iter().all(Option::is_none));
}

#[test]
fn saved_view_panel_shows_the_actual_slot_filters_and_unavailable_state() {
    use files_browser_view::saved_view_fields;
    let mut b = Browser::new();
    let empty = saved_view_fields(&b, ListingStatus::Ready, b"");
    assert_eq!(empty[0].bytes(), b"FILES SAVED VIEWS");
    assert_eq!(empty[1].bytes(), b"> 1 EMPTY");
    assert_eq!(empty[3].bytes(), b"WHILE BROWSER IS OPEN");
    b.filter_key(b'k');
    b.move_view_slot(1);
    b.save_view();
    let saved = saved_view_fields(&b, ListingStatus::Ready, b"VIEW SAVED");
    assert_eq!(saved[2].bytes(), b"> 2 SAVED");
    assert_eq!(saved[3].bytes(), b"ALL DISK CONTAINS");
    assert_eq!(saved[4].bytes(), b"FIND k");
    assert_eq!(saved[5].bytes(), b"VIEW SAVED");
    let unavailable = saved_view_fields(&b, ListingStatus::Unavailable, b"");
    assert_eq!(unavailable[3].bytes(), b"LIST UNAVAILABLE");
    assert_eq!(unavailable[6].bytes(), b"R RETRY TAB BACK");
}

