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
    assert_eq!(populated[6].bytes(), b"F FIND S SORT V CLOSE");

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
    assert_eq!(recovered[6].bytes(), b"F FIND S SORT V CLOSE");
}
