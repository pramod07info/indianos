#![allow(dead_code)]

#[path = "../src/ui/files/files_browser.rs"]
mod files_browser;
#[path = "../src/ui/files/files_browser_view.rs"]
mod files_browser_view;
#[path = "../src/ui/terminal/terminal_fs.rs"]
mod terminal_fs;

use files_browser::{Browser, Scope};
use files_browser_view::{fields, ListingStatus};

#[test]
fn malformed_listing_discards_stale_rows_and_can_recover_on_refresh() {
    let mut browser = Browser::new();
    let status = ListingStatus::refresh(&mut browser, b"f:readme\n");
    let populated = fields(&browser, status, false, b" ");
    assert_eq!(populated[2].bytes(), b"> FILE readme");
    assert_eq!(populated[6].bytes(), b"D OPEN IN NOTES O READ");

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
    assert_eq!(editing[5].bytes(),b"MATCHES 0 UP CANCEL");
    assert_eq!(editing[6].bytes(), b"TAB OK BS DEL DN CLEAR");

    browser.reset_filter();
    let recovered = fields(&browser, status, false, b" ");
    assert_eq!(recovered[2].bytes(), b"> FILE readme");
    assert_eq!(recovered[6].bytes(), b"D OPEN IN NOTES O READ");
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
    assert_eq!(unavailable[6].bytes(), b"R RETRY         BACK");
}


#[test]
fn overview_counts_match_live_scope_and_never_claim_an_unavailable_snapshot() {
    use files_browser_view::overview_fields;
    let mut b = Browser::new();
    let status = ListingStatus::refresh(&mut b, b"f:readme\nd:run\nf:note\n");
    b.filter_key(b'r');
    let rows = overview_fields(&b, status);
    assert_eq!(rows[0].bytes(), b"FILES OVERVIEW  F RULE");
    assert_eq!(rows[1].bytes(), b"ALL FILES 2");
    assert_eq!(rows[2].bytes(), b"ALL FOLDERS 1");
    assert_eq!(rows[3].bytes(), b"MATCHED FILES 1");
    assert_eq!(rows[4].bytes(), b"MATCHED FOLDERS 1");
    b.set_scope(Scope::Folders);
    assert_eq!(b.overview_counts(), [2, 1, 0, 1]);
    let status = ListingStatus::refresh(&mut b, b"f:../bad\n");
    let rows = overview_fields(&b, status);
    assert_eq!(rows[1].bytes(), b"LIST UNAVAILABLE");
    assert_eq!(rows[2].bytes(), b" ");
}

#[test]
fn jump_to_result_uses_current_rank_and_invalid_input_does_not_move_selection() {
    use files_browser_view::jump_result_fields;
    let mut b = Browser::new();
    b.refresh(b"f:zulu\nf:alpha\nd:delta\n").unwrap();
    b.cycle_order();
    b.set_scope(Scope::Files);
    b.at_edge(false);
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"alpha");
    assert_eq!(b.select_result_jump(), Err(b"TYPE A ROW NUMBER".as_slice()));
    assert!(b.edit_result_jump(b'9'));
    assert!(b.edit_result_jump(b'9'));
    assert!(b.edit_result_jump(b'2'));assert!(b.result_jump_rejected());
    assert_eq!(b.select_result_jump(), Err(b"MAX TWO DIGITS".as_slice()));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"alpha");
    assert!(b.edit_result_jump(8));assert!(!b.result_jump_rejected());
    assert_eq!(b.result_jump_input(),b"99");
    assert_eq!(b.select_result_jump(), Err(b"ROW OUT OF RANGE".as_slice()));
    assert!(b.edit_result_jump(8));
    assert_eq!(b.result_jump_input(), b"9");
    b.clear_result_jump();
    assert!(b.edit_result_jump(b'2'));
    let rows = jump_result_fields(&b, ListingStatus::Ready, b"");
    assert_eq!(rows[0].bytes(), b"JUMP TO FILES RESULT");
    assert_eq!(rows[1].bytes(), b"RESULTS 2");
    assert_eq!(rows[2].bytes(), b"ROW 2");
    assert_eq!(b.select_result_jump(), Ok(()));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"zulu");
}

#[test]
fn extension_groups_use_visible_files_and_current_order_without_opening() {
    use files_browser::{filename_extension, Match};
    use files_browser_view::extension_group_fields;
    let mut b = Browser::new();
    let status = ListingStatus::refresh(&mut b, b"f:a.TXT\nf:b.TxT\nf:c.tar.gz\nf:.hidden\nf:tail.\nd:dir.txt\n");
    assert!(status == ListingStatus::Ready);
    let (total, group) = b.extension_group(0);
    let txt = group.unwrap();
    assert_eq!((total, filename_extension(&txt.first), txt.count), (3, b"TXT".as_slice(), 2));
    assert_eq!(filename_extension(&b.extension_group(1).1.unwrap().first), b"gz");
    assert_eq!(b.extension_group(99).1.unwrap().count, 2);
    let rows = extension_group_fields(&b, status, 99);
    assert_eq!(rows[1].bytes(), b"GROUP 3/3");
    assert_eq!(rows[2].bytes(), b"EXT NONE");
    assert_eq!(rows[3].bytes(), b"FILES IN GROUP 2");
    b.cycle_order();
    b.cycle_order();
    assert!(b.select_extension_group(2));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"b.TxT");
    b.set_scope(Scope::Folders);
    assert_eq!(b.extension_group(0), (0, None));
    assert!(!b.select_extension_group(0));
    assert!(b.selected().unwrap().directory);
    b.set_scope(Scope::All);
    b.filter_key(b'c');
    b.cycle_matching();
    assert_eq!(b.matching(), Match::Prefix);
    assert_eq!(b.extension_group(0).0, 1);
    assert!(b.select_extension_group(0));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"c.tar.gz");
    let rows = extension_group_fields(&b, ListingStatus::Unavailable, 0);
    assert_eq!(rows[1].bytes(), b"LIST UNAVAILABLE");
    assert_eq!(rows[2].bytes(), b" ");
}

#[test]
fn listing_changes_compare_membership_and_type_not_filters_or_order() {
    use files_browser::ListingChange;
    use files_browser_view::listing_change_fields;
    let mut b = Browser::new();
    let initial = ListingStatus::refresh(&mut b, b"f:old\nf:stable\nd:change\n");
    assert_eq!(listing_change_fields(&b, initial, 0)[1].bytes(), b"NO SAVED BASELINE");
    b.capture_listing_baseline();
    let reordered = ListingStatus::refresh(&mut b, b"d:change\nf:old\nf:stable\n");
    assert_eq!(listing_change_fields(&b, reordered, 0)[1].bytes(), b"NO LISTING CHANGES");
    let status = ListingStatus::refresh(&mut b, b"f:stable\nf:change\nd:new\n");
    b.set_scope(Scope::Folders);
    b.filter_key(b'x');
    assert!(b.selected().is_none());
    assert!(matches!(b.listing_changes(0), Some((3, Some(ListingChange::Retyped(_))))));
    assert!(matches!(b.listing_changes(1), Some((3, Some(ListingChange::Added(_))))));
    assert!(matches!(b.listing_changes(99), Some((3, Some(ListingChange::Removed(_))))));
    let rows = listing_change_fields(&b, status, 0);
    assert_eq!(rows[1].bytes(), b"CHANGE 1/3");
    assert_eq!(rows[2].bytes(), b"TYPE CHANGED FILE");
    assert_eq!(rows[3].bytes(), b"change");
    assert_eq!(listing_change_fields(&b, status, 1)[2].bytes(), b"ADDED FOLDER");
    assert_eq!(listing_change_fields(&b, status, 2)[2].bytes(), b"REMOVED FILE");
    let unavailable = ListingStatus::refresh(&mut b, b"f:../bad\n");
    let invalid = listing_change_fields(&b, unavailable, 0);
    assert_eq!(invalid[1].bytes(), b"LIST UNAVAILABLE");
    assert_eq!(invalid[2].bytes(), b" ");
    let recovered = ListingStatus::refresh(&mut b, b"f:old\nf:stable\nd:change\n");
    assert_eq!(listing_change_fields(&b, recovered, 5)[1].bytes(), b"NO LISTING CHANGES");
    b.clear_listing_baseline();
    assert_eq!(b.listing_changes(0), None);
}

#[test]
fn listing_change_select_or_reveal_uses_exact_current_entry_and_existing_recovery() {
    use files_browser_view::listing_change_fields;
    let mut b=Browser::new();
    ListingStatus::refresh(&mut b,b"f:stable.txt\nf:old.txt\nd:change.txt\n");
    b.capture_listing_baseline();
    let ready=ListingStatus::refresh(&mut b,b"f:stable.txt\nf:change.txt\nd:new\n");
    b.set_scope(Scope::Folders);b.filter_key(b'n');
    assert_eq!(b.selected().unwrap().name.as_bytes(),b"new");
    let active=b.current_view();
    assert_eq!(listing_change_fields(&b,ready,0)[4].bytes(),b"FILTERED P REVEAL");
    assert_eq!(listing_change_fields(&b,ready,1)[4].bytes(),b"VISIBLE ENTER SELECT");
    assert_eq!(listing_change_fields(&b,ready,2)[4].bytes(),b"REMOVED NO TARGET");
    assert_eq!(b.select_listing_change(2,true),Err(b"REMOVED NO TARGET".as_slice()));
    assert_eq!(b.select_listing_change(99,true),Err(b"NO CURRENT TARGET".as_slice()));
    assert_eq!(b.select_listing_change(0,false),Err(b"FILTERED P REVEAL".as_slice()));
    assert_eq!(b.selected().unwrap().name.as_bytes(),b"new");
    assert!(!b.can_return_listing());
    assert_eq!(b.select_listing_change(1,false),Ok(false));
    assert!(!b.can_return_listing());
    assert_eq!(b.select_listing_change(0,true),Ok(true));
    let selected=b.selected().unwrap();
    assert_eq!(selected.name.as_bytes(),b"change.txt");assert!(!selected.directory);
    assert!(b.can_return_listing());
    assert_eq!(b.return_previous_listing(),Ok(()));
    assert_eq!(b.selected().unwrap().name.as_bytes(),b"new");
    assert_eq!(b.current_view().scope,active.scope);
    assert_eq!(b.current_view().query(),active.query());
    assert!(!b.can_return_listing());
    b.filter_key(0);for &k in b"txt"{b.filter_key(k);}
    b.cycle_order();let prior=b.current_view();
    assert_eq!(b.select_listing_change(0,true),Ok(true));
    assert_eq!(b.current_view().query(),b"txt");
    assert_eq!(b.current_view().order,prior.order);
    assert_eq!(b.return_previous_listing(),Ok(()));
    assert_eq!(b.current_view().scope,Scope::Folders);
    assert_eq!(b.current_view().query(),b"txt");
    let unavailable=ListingStatus::refresh(&mut b,b"f:../bad\n");
    assert!(unavailable==ListingStatus::Unavailable);
    assert!(b.select_listing_change(0,true).is_err());
    assert!(b.selected().is_none());
}

#[test]
fn listing_change_summary_and_kind_jump_share_full_diff_without_changing_view() {
    use files_browser::{ChangeKind,ListingChange};
    use files_browser_view::listing_change_summary_fields;
    let mut b=Browser::new();
    let ready=ListingStatus::refresh(&mut b,b"f:old\nf:stable\nd:change\n");
    assert_eq!(listing_change_summary_fields(&b,ready)[1].bytes(),b"NO SAVED BASELINE");
    assert_eq!(b.first_listing_change(ChangeKind::Added),None);
    b.capture_listing_baseline();
    let ready=ListingStatus::refresh(&mut b,b"f:stable\nf:change\nd:new\nf:fresh\n");
    b.set_scope(Scope::Folders);b.filter_key(b'n');
    assert_eq!(b.listing_change_summary(),Some([3,4,2,1,1]));
    let rows=listing_change_summary_fields(&b,ready);
    assert_eq!(rows[1].bytes(),b"BASE 3 LIVE 4");
    assert_eq!(rows[2].bytes(),b"ADDED 2");assert_eq!(rows[3].bytes(),b"REMOVED 1");
    assert_eq!(rows[4].bytes(),b"TYPE CHANGED 1");
    for (kind,index) in [(ChangeKind::Retyped,0),(ChangeKind::Added,1),(ChangeKind::Removed,3)] {
        assert_eq!(b.first_listing_change(kind),Some(index));
    }
    assert!(matches!(b.listing_changes(3),Some((4,Some(ListingChange::Removed(_))))));
    assert_eq!(b.selected().unwrap().name.as_bytes(),b"new");
    assert_eq!(b.current_view().query(),b"n");assert_eq!(b.current_view().scope,Scope::Folders);
    let unavailable=ListingStatus::refresh(&mut b,b"f:../bad\n");
    assert_eq!(listing_change_summary_fields(&b,unavailable)[1].bytes(),b"LIST UNAVAILABLE");
    assert_eq!(listing_change_summary_fields(&b,unavailable)[2].bytes(),b" ");
}

#[test]
fn listing_change_refresh_preserves_exact_identity_or_requires_new_choice() {
    use files_browser::NO_CHANGE_SELECTION;
    use files_browser_view::listing_change_fields;
    let mut b=Browser::new();
    ListingStatus::refresh(&mut b,b"f:old\nd:change\n");b.capture_listing_baseline();
    ListingStatus::refresh(&mut b,b"f:change\nf:new\n");
    let prior=b.listing_changes(1).unwrap().1;
    assert!(prior.is_some());
    let ready=ListingStatus::refresh(&mut b,b"f:new\nf:change\n");
    let index=b.refreshed_change_index(prior,1);
    assert_eq!(index,0);assert_eq!(b.listing_changes(index).unwrap().1,prior);
    assert_eq!(listing_change_fields(&b,ready,index)[3].bytes(),b"new");
    let ready=ListingStatus::refresh(&mut b,b"f:change\nf:other\n");
    let missing=b.refreshed_change_index(prior,index);
    assert_eq!(missing,NO_CHANGE_SELECTION);
    assert_eq!(listing_change_fields(&b,ready,missing)[1].bytes(),b"PREVIOUS CHANGE GONE");
    let selected=b.selected();
    assert!(b.select_listing_change(missing,false).is_err());
    assert!(b.select_listing_change(missing,true).is_err());
    assert_eq!(b.selected(),selected);
    assert_eq!(b.refreshed_change_index(None,missing),NO_CHANGE_SELECTION);
    assert_eq!(b.select_listing_change(0,false),Ok(false)); // a new explicit choice
}

#[test]
fn listing_changes_can_capture_a_valid_empty_baseline_and_render_long_names() {
    use files_browser_view::listing_change_fields;
    let mut b = Browser::new();
    assert!(ListingStatus::refresh(&mut b, b"") == ListingStatus::Ready);
    b.capture_listing_baseline();
    let status = ListingStatus::refresh(&mut b, b"f:fifteenlettersx\n");
    let added = listing_change_fields(&b, status, 0);
    assert_eq!(added[1].bytes(), b"CHANGE 1/1");
    assert_eq!(added[3].bytes(), b"fifteenlettersx");
    b.capture_listing_baseline();
    let status = ListingStatus::refresh(&mut b, b"");
    let removed = listing_change_fields(&b, status, 0);
    assert_eq!(removed[2].bytes(), b"REMOVED FILE");
    assert_eq!(removed[3].bytes(), b"fifteenlettersx");
}

#[test]
fn extension_filter_is_case_insensitive_and_composes_with_name_and_saved_views() {
    let mut b = Browser::new();
    let status = ListingStatus::refresh(&mut b, b"f:one.TXT\nf:two.txt\nf:one.gz\nf:bare\nd:dir.txt\n");
    assert!(b.filter_extension_group(0));
    assert_eq!(b.extension_filter(), Some(&b"TXT"[..]));
    assert_eq!(b.stats().1, 2);
    assert_eq!(fields(&b, status, false, b"")[0].bytes(), b"EXT TXT         F FIND");
    b.filter_key(b'o');
    assert_eq!(b.stats().1, 2);
    b.filter_key(b'n');
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"one.TXT");
    assert_eq!(b.stats().1, 1);
    b.save_view();
    assert!(b.clear_extension_filter());
    assert_eq!(b.query(), b"on");
    assert_eq!(b.stats().1, 2);
    b.reset_filter();
    assert_eq!(b.stats().1, 5);
    assert!(b.apply_view().is_ok());
    assert_eq!(b.stats().1, 1);
    assert_eq!(b.extension_filter(), Some(&b"TXT"[..]));
    assert!(b.refresh(b"f:one.gz\nf:bare\n").is_ok());
    assert_eq!(b.selected(), None);
    assert_eq!(b.stats().1, 0);
    assert!(b.filter_extension_group(0)); // Recover directly from an empty TXT view.
    assert_eq!(b.extension_filter(), Some(&b"gz"[..]));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"one.gz");
}

#[test]
fn extension_switch_keeps_name_scope_and_saved_view() {
    use files_browser_view::extension_group_fields;
    let mut b = Browser::new();
    let status = ListingStatus::refresh(&mut b, b"f:a.TXT\nf:a.log\nf:z.txt\nd:a.txt.dir\n");
    b.filter_key(b'a');
    b.set_scope(Scope::Files);
    assert_eq!(b.extension_group(0).0, 2);
    assert!(b.filter_extension_group(1));
    b.save_view();
    assert_eq!(b.active_extension_group_index(), 1);
    assert_eq!(extension_group_fields(&b, status, 1)[3].bytes(), b"ACTIVE FILTER FILES 1");
    assert_eq!(extension_group_fields(&b, status, 0)[6].bytes(), b"FILTER NEXT     BACK");
    assert!(!b.select_extension_group(0));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"a.log");
    assert!(b.filter_extension_group(0));
    assert_eq!(b.query(), b"a");
    assert!(b.scope() == Scope::Files);
    assert_eq!(b.stats().1, 1);
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"a.TXT");
    assert!(b.apply_view().is_ok());
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"a.log");
}

#[test]
fn extension_sort_groups_last_suffixes_and_preserves_the_selected_row() {
    let mut b = Browser::new();
    let status = ListingStatus::refresh(&mut b, b"d:docs.txt\nf:z.TXT\nf:bare\nf:b.tAr.gz\nf:a.txt\nf:.hidden\nf:tail.\n");
    b.move_by(1);
    let selected = b.selected();
    b.sort_by_extension();
    assert_eq!(b.selected(), selected);
    let (entries, len) = b.ordered_matches();
    assert_eq!(len, 7);
    let names: Vec<_> = entries[..len].iter().flatten().map(|e| e.name.as_bytes()).collect();
    assert_eq!(names, [b".hidden".as_slice(), b"bare", b"tail.", b"b.tAr.gz", b"a.txt", b"z.TXT", b"docs.txt"]);
    assert_eq!(fields(&b, status, false, b"")[1].bytes(), b"EXT A TO Z 4/7");
    assert!(b.filter_extension_group(0));
    assert_eq!(b.extension_filter(), Some(&b""[..]));
    assert_eq!(b.stats().1, 3);
    b.cycle_order();
    assert_eq!(b.order(), files_browser::Order::Source);
}

#[test]
fn saved_view_preview_and_apply_choose_the_same_current_match() {
    let mut b = Browser::new();
    b.refresh(b"d:src\nf:alpha.txt\nf:beta.TXT\nf:notes.md\n").unwrap();
    b.set_scope(Scope::Files);
    b.move_by(1);
    let original = b.selected();
    assert_eq!(original.unwrap().name.as_bytes(), b"beta.TXT");
    let first = b.extension_group(0).1.unwrap();
    assert_eq!(files_browser::filename_extension(&first.first), b"txt");
    assert!(b.filter_extension_group(0));
    assert_eq!(b.save_view(), b"VIEW SAVED");
    b.reset_filter();
    b.set_scope(Scope::Folders);
    let current = b.selected();
    assert_eq!(b.preview_view(), Some((2, original, true)));
    assert_eq!(b.scope(), Scope::Folders);
    assert_eq!(b.selected(), current);
    b.refresh(b"d:src\nf:alpha.txt\nf:notes.md\n").unwrap();
    let (count, fallback, retained) = b.preview_view().unwrap();
    assert_eq!(count, 1);
    assert!(!retained);
    assert_eq!(fallback.unwrap().name.as_bytes(), b"alpha.txt");
    b.apply_view().unwrap();
    assert_eq!(b.selected(), fallback);
}

#[test]
fn preview_disambiguates_empty_slot_unavailable_listing_and_zero_matches() {
    use files_browser_view::saved_view_preview_fields;
    let mut b = Browser::new();
    assert_eq!(saved_view_preview_fields(&b, ListingStatus::Ready)[2].bytes(), b"EMPTY VIEW SLOT");
    b.refresh(b"f:readme\n").unwrap();
    b.filter_key(b'x');
    b.save_view();
    let no_matches = saved_view_preview_fields(&b, ListingStatus::Ready);
    assert_eq!(no_matches[1].bytes(), b"SLOT 1 MATCHES 0");
    assert_eq!(no_matches[4].bytes(), b"NO MATCHING ENTRIES");
    assert_eq!(no_matches[6].bytes(), b"APPLY  I COMP   BACK");
    let status = ListingStatus::refresh(&mut b, b"f:../bad\n");
    let invalid = saved_view_preview_fields(&b, status);
    assert_eq!(invalid[2].bytes(), b"LIST UNAVAILABLE");
    assert_eq!(invalid[6].bytes(), b"                BACK");
}

#[test]
fn labels_are_bounded_local_and_survive_updating_the_same_slot() {
    use files_browser::ViewLabel;
    let mut b = Browser::new();
    let mut draft = ViewLabel::empty();
    for key in b"  work/ notes 12345" { draft.edit(*key); }
    assert_eq!(draft.bytes(), b"  work notes");
    assert!(!b.rename_view(draft));
    b.save_view();
    assert!(b.rename_view(draft));
    assert_eq!(b.view_label(0).bytes(), b"work notes");
    b.save_view();
    assert_eq!(b.view_label(0).bytes(), b"work notes");
    b.move_view_slot(1);
    b.save_view();
    assert!(b.view_label(1).bytes().is_empty());
    b.move_view_slot(-1);
    b.clear_view();
    b.save_view();
    assert!(b.view_label(0).bytes().is_empty());
}

#[test]
fn impact_counts_membership_changes_without_applied_filter_or_reordering_noise() {
    use files_browser_view::saved_view_impact_fields;
    let mut b = Browser::new();
    assert_eq!(b.view_impact(), None);
    b.refresh(b"f:alpha\nf:beta\nd:docs\n").unwrap();
    b.set_scope(Scope::Files);
    b.save_view();
    b.cycle_order();
    assert_eq!(b.view_impact(), Some([2, 2, 0, 0]));
    b.set_scope(Scope::Folders);
    assert_eq!(b.view_impact(), Some([1, 2, 2, 1]));
    assert_eq!(b.scope(), Scope::Folders);
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"docs");
    let status = ListingStatus::refresh(&mut b, b"f:../bad\n");
    let fields = saved_view_impact_fields(&b, status);
    assert_eq!(fields[1].bytes(), b"LIST UNAVAILABLE");
    assert_eq!(fields[2].bytes(), b" ");
}

#[test]
fn impact_entries_show_names_in_each_views_order_without_changing_the_listing() {
    use files_browser_view::saved_view_entry_fields;
    let mut b = Browser::new();
    assert!(b.view_impact_entry(true, 0).is_none());
    b.refresh(b"f:beta\nf:alpha\nd:docs\n").unwrap();
    b.set_scope(Scope::Files);
    b.save_view();
    b.cycle_order();
    assert_eq!(b.view_impact_entry(true, 0), Some((0, None)));
    b.set_scope(Scope::Folders);
    let before = b.selected();
    for (cursor, expected) in [(0, b"beta" as &[u8]), (1, b"alpha"), (12, b"alpha")] {
        let (count, row) = b.view_impact_entry(true, cursor).unwrap();
        assert_eq!(count, 2);
        assert_eq!(row.unwrap().name.as_bytes(), expected);
    }
    let mut name = files_browser::ViewLabel::empty();
    for &key in b"work" { name.edit(key); }
    assert!(b.rename_view(name));
    let hidden = saved_view_entry_fields(&b, ListingStatus::Ready, false, 0);
    assert_eq!(hidden[1].bytes(), b"ENTRY 1 OF 1");
    assert_eq!(hidden[2].bytes(), b"docs");
    assert_eq!(hidden[3].bytes(), b"FOLDER");
    assert_eq!(hidden[4].bytes(), b"SLOT 1 work");
    assert_eq!(hidden[5].bytes(), b"S SHOW OR L LIST");
    assert_eq!(b.selected(), before);
    assert_eq!(b.scope(), Scope::Folders);
    let unavailable = saved_view_entry_fields(&b, ListingStatus::Unavailable, true, 0);
    assert_eq!(unavailable[1].bytes(), b"LIST UNAVAILABLE");
    assert_eq!(unavailable[2].bytes(), b" ");
}

#[test]
fn saved_view_change_confirmation_shows_slot_and_distinguishes_completion() {
    use files_browser_view::saved_view_change_fields;
    let mut b = Browser::new();
    b.save_view();
    let mut label = files_browser::ViewLabel::empty();
    for key in b"work" { label.edit(*key); }
    assert!(b.rename_view(label));
    let update = saved_view_change_fields(&b, ListingStatus::Ready, false, false);
    assert_eq!(update[0].bytes(), b"CONFIRM VIEW UPDATE");
    assert_eq!(update[1].bytes(), b"SLOT 1 work");
    assert_eq!(update[6].bytes(), b"YES ENT I RULES BACK");
    let clear = saved_view_change_fields(&b, ListingStatus::Ready, true, false);
    assert_eq!(clear[0].bytes(), b"CONFIRM VIEW CLEAR");
    assert_eq!(clear[2].bytes(), b"NO FILES DELETED");
    assert_eq!(clear[6].bytes(),b"YES ENT         BACK");
    let blocked=saved_view_change_fields(&b,ListingStatus::Unavailable,false,false);
    assert_eq!(blocked[2].bytes(),b"LIST UNAVAILABLE");
    assert_eq!(blocked[6].bytes(),b"                BACK");
    let done = saved_view_change_fields(&b, ListingStatus::Ready, false, true);
    assert_eq!(done[0].bytes(), b"VIEW UPDATED");
    assert_eq!(done[6].bytes(), b"R RECOV         BACK");
}

#[test]
fn copy_named_view_requires_empty_destination_and_does_not_apply() {
    let mut b = Browser::new();
    assert_eq!(b.copy_view_to_empty_slot(), b"EMPTY VIEW SLOT");
    b.filter_key(b'a');
    b.save_view();
    let mut name = files_browser::ViewLabel::empty();
    for key in b"work" { name.edit(*key); }
    assert!(b.rename_view(name));
    b.filter_key(b'b');
    assert_eq!(b.copy_view_to_empty_slot(), b"VIEW COPIED");
    assert_eq!(b.views().1, 0);
    assert_eq!(b.current_view().query(), b"ab");
    assert_eq!(b.views().0[1].unwrap().query(), b"a");
    assert_eq!(b.view_label(1).bytes(), b"work");
    assert_eq!(b.copy_view_to_empty_slot(), b"NO EMPTY VIEW SLOT");
}

#[test]
fn current_view_panel_shows_active_criteria_not_the_saved_slot() {
    use files_browser_view::saved_view_current_fields;
    let mut b = Browser::new();
    b.save_view();
    b.filter_key(b'z');
    let live = saved_view_current_fields(&b, ListingStatus::Ready);
    assert_eq!(live[0].bytes(), b"CURRENT FILES VIEW");
    assert_eq!(live[1].bytes(), b"MATCHES 0");
    assert_eq!(live[4].bytes(), b"FIND z");
    let unavailable = saved_view_current_fields(&b, ListingStatus::Unavailable);
    assert_eq!(unavailable[1].bytes(), b"LIST UNAVAILABLE");
}

#[test]
fn saved_view_rule_comparison_is_independent_of_membership() {
    use files_browser_view::saved_view_criteria_fields;
    let mut b = Browser::new();
    assert_eq!(saved_view_criteria_fields(&b)[1].bytes(), b"EMPTY VIEW SLOT");
    b.save_view();
    assert_eq!(saved_view_criteria_fields(&b)[2].bytes(), b"NAME FILTER SAME");
    b.filter_key(b'z');
    let rows = saved_view_criteria_fields(&b);
    assert_eq!(b.view_impact(), Some([0, 0, 0, 0]));
    assert_eq!(rows[2].bytes(), b"NAME FILTER DIFFERS");
    assert_eq!(rows[3].bytes(), b"MATCH RULE SAME");
    assert_eq!(rows[4].bytes(), b"EXT FILTER SAME");
    assert_eq!(rows[5].bytes(), b"SCOPE SORT SAME");
    assert_eq!(b.current_view().query(), b"z");
}

#[test]
fn swapping_two_presets_moves_labels_rules_and_highlight_as_units() {
    let mut b = Browser::new();
    b.filter_key(b'a');
    b.save_view();
    let mut label = files_browser::ViewLabel::empty();
    label.edit(b'A');
    assert!(b.rename_view(label));
    assert_eq!(b.swap_saved_views(), b"NEED TWO SAVED VIEWS");
    assert_eq!(b.views().1, 0);
    assert_eq!(b.view_label(0).bytes(), b"A");
    assert!(b.views().0[1].is_none());

    b.filter_key(b'b');
    b.move_view_slot(1);
    b.save_view();
    let mut label = files_browser::ViewLabel::empty();
    label.edit(b'B');
    assert!(b.rename_view(label));
    b.filter_key(b'c');
    assert_eq!(b.swap_saved_views(), b"VIEWS SWAPPED");
    assert_eq!(b.views().1, 0);
    assert_eq!(b.view_label(0).bytes(), b"B");
    assert_eq!(b.view_label(1).bytes(), b"A");
    assert_eq!(b.views().0[0].unwrap().query(), b"ab");
    assert_eq!(b.views().0[1].unwrap().query(), b"a");
    assert_eq!(b.current_view().query(), b"abc");
    assert!(b.restorable_swap());
    b.move_view_slot(1); // Browsing another slot does not discard the origin.
    assert_eq!(b.restore_previous_preset(), b"VIEW SWAP UNDONE");
    assert_eq!(b.views().1, 1);
    assert_eq!(b.view_label(0).bytes(), b"A");
    assert_eq!(b.view_label(1).bytes(), b"B");
    assert_eq!(b.views().0[0].unwrap().query(), b"a");
    assert_eq!(b.views().0[1].unwrap().query(), b"ab");
    assert_eq!(b.current_view().query(), b"abc");
    assert!(!b.restorable_swap());
    assert_eq!(b.restore_previous_preset(), b"NO SLOT TO RESTORE");

    assert_eq!(b.swap_saved_views(), b"VIEWS SWAPPED");
    assert_eq!(b.swap_saved_views(), b"VIEWS SWAPPED");
    assert_eq!(b.views().1, 1);
    assert_eq!(b.view_label(0).bytes(), b"A");
}

#[test]
fn swapped_view_recovery_preserves_valid_rules_and_prunes_stale_focus() {
    use files_browser_view::saved_view_recovery_fields;
    let mut b = Browser::new();
    let status=ListingStatus::refresh(&mut b,b"f:alpha\nf:beta\n");
    b.save_view();b.move_view_slot(1);b.at_edge(true);b.save_view();
    assert_eq!(b.swap_saved_views(),b"VIEWS SWAPPED");
    assert!(b.restorable_swap());
    let rows=saved_view_recovery_fields(&b,status,b"");
    assert!(rows[2].bytes().starts_with(b"U UNDO SLOT SWAP"));
    assert!(rows[3].bytes().starts_with(b"NO VIEW WILL APPLY"));
    b.refresh(b"f:alpha\n").unwrap();
    let view=b.current_view();let selected=b.selected();
    assert_eq!(b.restore_previous_preset(),b"VIEW SWAP UNDONE");
    assert_eq!(b.current_view().query(),view.query());
    assert_eq!(b.selected(),selected);
    assert_eq!(b.views().1,1);
    assert!(!b.preview_view().unwrap().2);
    assert_eq!(b.preview_view().unwrap().1.unwrap().name.as_bytes(),b"alpha");
}

#[test]
fn previous_listing_restores_full_rules_and_reconciles_stale_focus() {
    use files_browser::{Match, Order};
    let mut b = Browser::new();
    b.refresh(b"f:ra.txt\nf:rb.txt\nf:rc.txt\nd:docs\n").unwrap();
    b.save_view();
    b.set_scope(Scope::Files);
    b.cycle_matching();
    b.filter_key(b'r');
    assert!(b.filter_extension_group(0));
    b.sort_by_extension();
    b.at_edge(true);
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"rc.txt");
    assert_eq!(b.apply_view(), Ok(()));
    assert!(b.can_return_listing());
    b.refresh(b"f:ra.txt\nf:rb.txt\nd:docs\n").unwrap();
    b.refresh(b"f:ra.txt\nf:rb.txt\nf:rc.txt\nd:docs\n").unwrap();
    assert_eq!(b.return_previous_listing(), Ok(()));
    assert_eq!((b.scope(), b.matching(), b.order()), (Scope::Files, Match::Prefix, Order::ExtensionAscending));
    assert_eq!(b.extension_filter(), Some(&b"txt"[..]));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"ra.txt");
    assert_eq!(b.query(), b"r");
    assert_eq!(b.return_previous_listing(), Err(b"NO PREVIOUS VIEW".as_slice()));
    assert_eq!(b.return_previous_listing(), Err(b"NO PREVIOUS VIEW".as_slice()));
}

#[test]
fn recover_cleared_or_replaced_preset_without_applying_or_replaying() {
    let mut b = Browser::new();
    b.refresh(b"f:alpha\nf:beta\n").unwrap();
    b.filter_key(b'a');
    b.save_view();
    let mut name = files_browser::ViewLabel::empty();
    name.edit(b'A');
    b.rename_view(name);
    b.filter_key(0);
    b.filter_key(b'b');
    assert_eq!(b.save_view(), b"VIEW UPDATED");
    assert_eq!(b.restorable_slot(), Some(0));
    assert_eq!(b.restore_previous_preset(), b"PRESET RESTORED");
    assert_eq!(b.views().0[0].unwrap().query(), b"a");
    assert_eq!(b.current_view().query(), b"b");
    assert_eq!(b.restore_previous_preset(), b"NO SLOT TO RESTORE");
    assert_eq!(b.clear_view(), b"VIEW CLEARED");
    assert_eq!(b.restore_previous_preset(), b"PRESET RESTORED");
    assert_eq!(b.view_label(0).bytes(), b"A");
    assert_eq!(b.current_view().query(), b"b");
    assert_eq!(b.save_view(), b"VIEW UPDATED");
    b.move_view_slot(1);
    b.save_view(); // a newer mutation supersedes the old recovery.
    assert_eq!(b.restorable_slot(), Some(1));
    assert_eq!(b.restore_previous_preset(), b"EMPTY SLOT RESTORED");
    assert_eq!(b.restore_previous_preset(), b"NO SLOT TO RESTORE");
    b.move_view_slot(-1);
    b.copy_view_to_empty_slot();
    assert_eq!(b.restorable_slot(), Some(1));
    assert_eq!(b.restore_previous_preset(), b"EMPTY SLOT RESTORED");
}

#[test]
fn recovery_panel_and_update_comparison_show_separate_actions() {
    use files_browser_view::{saved_view_recovery_fields, saved_view_update_rules_fields};
    let mut b = Browser::new();
    b.save_view();
    b.filter_key(b'z');
    let rules = saved_view_update_rules_fields(&b);
    assert_eq!(rules[0].bytes(), b"UPDATE RULE CHANGES");
    assert_eq!(rules[2].bytes(), b"NAME FILTER DIFFERS");
    assert_eq!(rules[6].bytes(), b"D RULES         BACK");
    b.apply_view().unwrap();
    b.clear_view();
    let panel = saved_view_recovery_fields(&b, ListingStatus::Ready, b" ");
    assert_eq!(panel[1].bytes(), b"J RETURN LAST LIST");
    assert_eq!(panel[2].bytes(), b"U RESTORE SLOT 1");
    assert_eq!(saved_view_recovery_fields(&b, ListingStatus::Unavailable, b" ")[1].bytes(), b"LIST UNAVAILABLE");
}

#[test]
fn no_op_saved_view_apply_preserves_previous_listing_even_after_query_edits() {
    let mut b=Browser::new();
    b.refresh(b"f:alpha\nf:beta\nd:docs\n").unwrap();
    b.save_view();
    assert_eq!(b.apply_view(),Ok(()));assert!(!b.can_return_listing());
    b.set_scope(Scope::Files);b.filter_key(b'b');b.at_edge(true);
    let previous=b.selected();
    assert_eq!(b.apply_view(),Ok(()));assert!(b.can_return_listing());
    // A cleared query may retain discarded buffer bytes internally;
    // only the visible logical query participates in no-op comparison.
    b.filter_key(b'a');b.filter_key(8);
    assert_eq!(b.query(),b"");b.at_edge(false);
    assert_eq!(b.apply_view(),Ok(()));assert!(b.can_return_listing());
    assert_eq!(b.return_previous_listing(),Ok(()));
    assert_eq!(b.scope(),Scope::Files);
    assert_eq!(b.query(),b"b");
    assert_eq!(b.selected(),previous);
    assert!(!b.can_return_listing());
}
#[test]
fn newer_applies_replace_return_point_but_failed_actions_do_not() {
    let mut b = Browser::new();
    b.refresh(b"f:alpha\nf:beta\n").unwrap();
    b.save_view();
    b.filter_key(b'b');
    b.move_view_slot(1);
    assert_eq!(b.apply_view(), Err(b"EMPTY VIEW SLOT".as_slice()));
    assert!(!b.can_return_listing());
    b.save_view();
    b.move_view_slot(-1);
    b.apply_view().unwrap();
    b.at_edge(true);
    b.move_view_slot(1);
    b.apply_view().unwrap();
    assert_eq!(b.return_previous_listing(), Ok(()));
    assert_eq!(b.query(), b"");
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"beta");
    b.clear_view();
    assert_eq!(b.clear_view(), b"EMPTY VIEW SLOT");
    assert_eq!(b.restorable_slot(), Some(1));
    b.restore_previous_preset();
    b.move_view_slot(-1);
    b.save_view();
    assert_eq!(b.restorable_slot(), Some(0));
    b.swap_saved_views();
    assert_eq!(b.restorable_slot(), None);
    assert!(b.restorable_swap());
    b.save_view();
    assert!(!b.restorable_swap());
    assert!(b.rename_view(files_browser::ViewLabel::empty()));
    assert_eq!(b.restorable_slot(), Some(b.views().1)); // identical name preserves prior recovery
}

#[test]
fn shortlist_labels_visibility_and_safe_reveal_action() {
    use files_browser_view::shortlist_fields;
    let mut b=Browser::new();
    let ready=ListingStatus::refresh(&mut b,b"f:readme\nd:docs\n");
    b.toggle_shortlist();b.open_shortlist();
    let visible=shortlist_fields(&b,ready,b"");
    assert_eq!(visible[1].bytes(),b"1 OF 3 SAVED VISIBLE");
    assert_eq!(visible[5].bytes(),b"O ORDER I RULES H HELP");
    assert_eq!(visible[6].bytes(),b"A ADD  ENTER GO BACK");
    b.set_scope(Scope::Folders);
    let hidden=shortlist_fields(&b,ready,b"SHORTLIST FILTERED");
    assert_eq!(hidden[1].bytes(),b"1 OF 3 SAVED HIDDEN");
    assert_eq!(hidden[5].bytes(),b"SHORTLIST FILTERED");
    let unavailable=ListingStatus::refresh(&mut b,b"f:../bad\n");
    let failed=shortlist_fields(&b,unavailable,b"");
    assert_eq!(failed[1].bytes(),b"0 OF 3 SAVED");
    assert_eq!(failed[2].bytes(),b"LIST UNAVAILABLE");
    assert_eq!(failed[6].bytes(),b"R RETRY         BACK");
}

#[test]
fn bookmark_review_distinguishes_hidden_missing_and_unavailable(){
    use files_browser_view::bookmark_fields;
    let mut b=Browser::new();
    b.refresh(b"f:alpha.txt\nd:docs\n").unwrap();
    assert!(b.remember());
    b.set_scope(Scope::Folders);
    let hidden=bookmark_fields(&b,ListingStatus::Ready,b" ");
    assert_eq!(hidden[1].bytes(),b"alpha.txt");
    assert_eq!(hidden[3].bytes(),b"BOOKMARK HIDDEN");
    assert_eq!(fields(&b,ListingStatus::Ready,false,b"BOOKMARK FILTERED")[6].bytes(),b"Q BOOKMARK REVIEW");
    assert_eq!(bookmark_fields(&b,ListingStatus::Unavailable,b" ")[3].bytes(),b"LIST UNAVAILABLE");
    b.refresh(b"d:docs\n").unwrap();
    assert_eq!(bookmark_fields(&b,ListingStatus::Ready,b" ")[3].bytes(),b"BOOKMARK NOT PRESENT");
    b.clear_mark();
    assert_eq!(bookmark_fields(&b,ListingStatus::Ready,b" ")[1].bytes(),b"NO BOOKMARK");
}

#[test]
fn reader_match_list_inspection_does_not_move_until_confirmed() {
    use files_browser::reader::{Reader, MatchRule};
    use files_browser_view::{reader_fields, Page};
    let mut r = Reader::new();
    r.load(b"alpha Alpha alphabet alpha", false);
    for &key in b"alpha" { r.query_key(key); }
    r.change_rule(MatchRule::Word);
    assert_eq!(r.matches(), 3);
    assert!(r.seek_match(false));
    assert_eq!(r.hit(), Some(0));
    r.begin_match_list();
    r.move_match_cursor(1);
    let rows = reader_fields(&r, Page::ReaderMatches, None, b" ");
    assert_eq!(rows[0].bytes(), b"READER MATCH LIST");
    assert_eq!(rows[1].bytes(), b"MATCH 2/3 SNAPSHOT");
    assert_eq!(rows[2].bytes(), b"  1:0 alpha");
    assert_eq!(rows[3].bytes(), b"> 2:6 Alpha");
    assert_eq!(r.location(), 0);
    assert_eq!(r.tools.visit_position(), (0, 0));
    // Reopening after cancellation picks the live location, not the preview.
    r.begin_match_list();
    assert_eq!(r.match_cursor(), 0);
    r.move_match_cursor(128);
    assert!(r.commit_match_cursor());
    assert_eq!(r.hit(), Some(21));
    assert_eq!(r.location(), 21);
    assert!(r.travel(false));
    assert_eq!(r.location(), 0);
    assert!(r.travel(true));
    assert_eq!(r.location(), 21);
    assert_eq!(r.bytes(), b"alpha Alpha alphabet alpha");
    r.begin_match_list();
    r.move_match_cursor(-1);
    assert!(r.mark_match_cursor_range());
    assert_eq!(r.hit(), Some(6));
    assert_eq!(r.selected_range(), b"Alpha");
    assert_eq!((r.tools.anchor, r.tools.end), (Some(6), Some(10)));
}

#[test]
fn reader_match_list_is_bounded_and_honors_query_policy() {
    use files_browser::reader::{Reader, MatchRule};
    use files_browser_view::{reader_fields, Page};
    let mut r = Reader::new();
    r.load(&[b'a'; 129], false);
    r.begin_match_list();
    assert!(!r.commit_match_cursor());
    assert_eq!(reader_fields(&r, Page::ReaderMatches, None, b" ")[2].bytes(), b"NO SEARCH QUERY");
    r.query_key(b'a');
    r.begin_match_list();
    r.move_match_cursor(999);
    assert_eq!(r.matches(), 128);
    assert_eq!(r.match_cursor(), 127);
    assert_eq!(r.match_offset(127), Some(127));
    assert!(r.commit_match_cursor());
    assert_eq!(r.location(), 127);
    let rows = reader_fields(&r, Page::ReaderMatches, None, b" ");
    assert_eq!(rows[1].bytes(), b"MATCH 128/128 SNAPSHOT");
    assert_eq!(rows[3].bytes(), b"> 128:127 a");
    r.change_rule(MatchRule::Word);
    r.begin_match_list();
    assert_eq!(r.matches(), 0);
    assert!(!r.commit_match_cursor());
    assert!(!r.mark_match_cursor_range());
    assert_eq!(r.location(), 127);
    r.load(b"AB ab AB", false);
    for &key in b"AB" { r.query_key(key); }
    r.toggle_case();
    r.set_page_scope(true);
    r.begin_match_list();
    assert_eq!(r.matches(), 2);
    assert_eq!(r.match_offset(1), Some(6));
    assert_eq!(reader_fields(&r, Page::ReaderMatches, None, b" ")[1].bytes(), b"MATCH 1/2 PAGE");
    r.load(b"none", true);
    r.begin_match_list();
    assert!(!r.commit_match_cursor());
    assert!(r.tools.page_scope.is_none());
}

#[test]
fn comparison_run_details_are_exact_and_actions_preserve_invalid_ranges() {
    use files_browser::reader::{Reader, compare::{Filter, Kind}};
    use files_browser_view::{reader_fields, Page};
    let mut r = Reader::new();
    r.load(b"abcdefgh", false);
    assert!(r.with_comparison(|c, bytes, clipped| c.capture(bytes, clipped, false)));
    r.load(b"aXYZefg", true);
    r.with_comparison(|c, bytes, _| { c.set_filter(Filter::Changed, bytes); c.move_by(bytes, 1); });
    let run = r.comparison.selected_run(r.bytes()).unwrap();
    assert_eq!((run.first.offset, run.last.offset, run.len(), run.first.kind), (1, 3, 3, Kind::Changed));
    let rows = reader_fields(&r, Page::ReaderCompareRun, None, b" ");
    assert_eq!(rows[0].bytes(), b"COMPARE BYTE RUN");
    assert_eq!(rows[1].bytes(), b"CHANGED 3 BYTES");
    assert_eq!(rows[2].bytes(), b"START 1 END 3");
    assert_eq!(rows[3].bytes(), b"OLD 62 TO 64");
    assert_eq!(rows[4].bytes(), b"NEW 58 TO 5A");
    assert_eq!(r.location(), 0);
    assert_eq!(r.tools.visit_position(), (0, 0));
    assert!(r.comparison_run_action(true, false));
    assert_eq!(r.location(), 3);
    assert!(r.travel(false)); assert_eq!(r.location(), 0);
    assert!(r.comparison_run_action(false, true));
    assert_eq!((r.location(), r.tools.anchor, r.tools.end), (1, Some(1), Some(3)));
    assert_eq!(r.selected_range(), b"XYZ");
    let history = r.tools.visit_position();
    r.with_comparison(|c, bytes, _| c.set_filter(Filter::Removed, bytes));
    let rows = reader_fields(&r, Page::ReaderCompareRun, None, b" ");
    assert_eq!(rows[1].bytes(), b"REMOVED 1 BYTES");
    assert_eq!(rows[2].bytes(), b"START 7 END 7");
    assert_eq!(rows[4].bytes(), b"NEW -- TO --");
    assert_eq!(rows[5].bytes(), b"NO CURRENT BYTES");
    assert!(!r.comparison_run_action(false, false));
    assert!(!r.comparison_run_action(true, false));
    assert!(!r.comparison_run_action(false, true));
    assert_eq!(r.selected_range(), b"XYZ");
    assert_eq!(r.location(), 1);
    assert_eq!(r.tools.visit_position(), history);
    r.with_comparison(|c, bytes, _| c.set_filter(Filter::Added, bytes));
    assert_eq!(reader_fields(&r, Page::ReaderCompareRun, None, b" ")[2].bytes(), b"NO SELECTED BYTE");
    assert!(!r.comparison_run_action(false, true));
    assert_eq!(r.selected_range(), b"XYZ");
}

#[test]
fn comparison_replace_recovers_exact_prior_capture_without_changing_reader_location(){
    use files_browser::reader::{Reader, compare::Filter};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();
    r.load(&[b'a';129],false);
    assert!(r.with_comparison(|c,b,k|c.capture(b,k,false)));
    assert!(!r.comparison.can_restore());
    r.load(b"aXYZ",true);
    r.with_comparison(|c,b,_|c.set_filter(Filter::Differences,b));
    assert!(r.with_comparison(|c,b,k|c.capture(b,k,true)));
    assert!(r.comparison.can_restore());
    assert!(r.with_comparison(|c,b,k|c.capture(b,k,true))); // identical replacement keeps recovery
    let before=r.location();let visits=r.tools.visit_position();
    assert_eq!(reader_fields(&r,Page::ReaderCompare,None,b" ")[6].bytes(),b"Y UNDO H KEYS   BACK");
    assert!(r.with_comparison(|c,b,_|c.restore(b)));
    assert!(!r.comparison.can_restore());assert_eq!(r.comparison.baseline_len(),Some(128));
    assert!(r.comparison.baseline_clipped());
    let totals=r.comparison.totals(r.bytes());
    assert_eq!((totals.changed,totals.added,totals.removed,totals.equal),(3,0,124,1));
    assert_eq!(r.location(),before);assert_eq!(r.tools.visit_position(),visits);
    assert!(!r.with_comparison(|c,b,_|c.restore(b)));
    assert!(r.with_comparison(|c,b,k|c.capture(b,k,true)));
    assert!(r.comparison.can_restore());
    assert!(r.with_comparison(|c,_,_|c.clear()));
    assert!(!r.comparison.can_restore());assert_eq!(r.comparison.baseline_len(),None);
    assert!(!r.with_comparison(|c,b,_|c.restore(b)));
}

#[test]
fn compare_runs_split_at_each_kind_and_never_extend_past_capture_limit() {
    use files_browser::reader::{Reader, compare::{Filter, Kind}};
    use files_browser_view::{reader_fields, Page};
    let mut r = Reader::new(); r.load(b"abc", false);
    assert!(r.with_comparison(|c, bytes, clipped| c.capture(bytes, clipped, false)));
    r.load(b"aXYZ", true);
    r.with_comparison(|c, bytes, _| c.set_filter(Filter::Differences, bytes));
    let run = r.comparison.selected_run(r.bytes()).unwrap();
    assert_eq!((run.first.offset, run.last.offset, run.first.kind), (1, 2, Kind::Changed));
    r.with_comparison(|c, bytes, _| c.edge(bytes, true));
    let run = r.comparison.selected_run(r.bytes()).unwrap();
    assert_eq!((run.first.offset, run.last.offset, run.first.kind), (3, 3, Kind::Added));
    assert!(r.comparison_run_action(false, true)); assert_eq!(r.selected_range(), b"Z");
    r.load(&[b'x'; 129], false);
    assert!(r.with_comparison(|c, bytes, clipped| c.capture(bytes, clipped, false)));
    r.with_comparison(|c, bytes, _| { c.set_filter(Filter::Equal, bytes); c.edge(bytes, true); });
    let run = r.comparison.selected_run(r.bytes()).unwrap();
    assert_eq!((run.first.offset,run.last.offset,run.len()), (0,127,128));
    let rows = reader_fields(&r, Page::ReaderCompareRun, None, b" ");
    assert_eq!(rows[5].bytes(), b"128 LIMIT R MARK");
    assert_eq!(rows[6].bytes(), b"O FIRST E LAST  BACK");
    assert!(r.comparison_run_action(false, true)); assert_eq!(r.selected_range().len(), 128);
    r.load(b"new file", false);
    assert!(!r.comparison_run_action(false, true));
    assert!(r.selected_range().is_empty());
}

#[test]
fn saved_entry_rule_diagnosis_and_minimal_reveal_preserve_passing_filters() {
    use files_browser_view::entry_rule_fields;
    use files_browser::ViewBlocks;
    let mut b=Browser::new();
    b.refresh(b"f:alpha.txt\nf:beta.log\nd:docs\n").unwrap();
    let target=b.selected().unwrap();
    b.remember(); b.toggle_shortlist(); b.open_shortlist();
    b.set_scope(Scope::Files);
    b.sort_by_extension();
    // Choose log by name rather than relying on source ordering.
    let log=(0..b.extension_group(0).0).find(|&i|
        b.extension_group(i).1.is_some_and(|g| files_browser::filename_extension(&g.first)==b"log")).unwrap();
    assert!(b.filter_extension_group(log));
    b.cycle_matching();
    for k in b"al" { b.filter_key(*k); }
    let blocks=b.entry_blocks(target).unwrap();
    assert_eq!(blocks, ViewBlocks {scope:false, extension:true, query:false});
    let before=b.selected();
    let view=entry_rule_fields(&b, ListingStatus::Ready,true,b"");
    assert_eq!(view[0].bytes(),b"BOOKMARK VIEW RULES");
    assert_eq!(view[1].bytes(),b"alpha.txt");
    assert_eq!(view[2].bytes(),b"SCOPE PASSES");
    assert_eq!(view[3].bytes(),b"EXTENSION BLOCKS");
    assert_eq!(view[4].bytes(),b"NAME RULE PASSES");
    assert_eq!(view[5].bytes(),b"P MINIMAL REVEAL");
    assert_eq!(b.selected(),before);
    assert_eq!(entry_rule_fields(&b, ListingStatus::Ready,false,b"")[3].bytes(),b"EXTENSION BLOCKS");
    assert_eq!(b.reveal_minimal(target),Ok(true));
    assert_eq!(b.selected(),Some(target));
    assert_eq!(b.scope(),Scope::Files);
    assert_eq!(b.query(),b"al");
    assert_eq!(b.matching(),files_browser::Match::Prefix);
    assert_eq!(b.extension_filter(),None);
    assert_eq!(b.order(),files_browser::Order::ExtensionAscending);
    assert_eq!(b.reveal_minimal(target),Ok(false));
    assert_eq!(b.return_previous_listing(),Ok(()));
    assert_eq!(b.extension_filter(),Some(b"log".as_slice()));
    assert_eq!(b.selected(),before);
    assert_eq!(b.query(),b"al");
    assert_eq!(b.scope(),Scope::Files);
    assert_eq!(b.return_previous_listing(),Err(b"NO PREVIOUS VIEW".as_slice()));
}

#[test]
fn saved_entry_rule_review_reports_all_blockers_and_rejects_stale_entry() {
    use files_browser_view::entry_rule_fields;
    use files_browser::ViewBlocks;
    let mut b=Browser::new();
    b.refresh(b"d:docs\nf:beta.log\n").unwrap();
    let target=b.selected().unwrap();
    b.remember(); b.toggle_shortlist(); b.open_shortlist();
    b.set_scope(Scope::Files);
    assert!(b.filter_extension_group(0));
    b.filter_key(b'b');
    assert_eq!(b.entry_blocks(target),Some(ViewBlocks {scope:true,extension:true,query:true}));
    let rows=entry_rule_fields(&b,ListingStatus::Ready,false,b"");
    assert_eq!(rows[2].bytes(),b"SCOPE BLOCKS");
    assert_eq!(rows[3].bytes(),b"EXTENSION BLOCKS");
    assert_eq!(rows[4].bytes(),b"NAME RULE BLOCKS");
    assert_eq!(b.reveal_minimal(target),Ok(true));
    assert_eq!(b.selected(),Some(target));
    assert_eq!(b.query(),b"");
    assert_eq!(b.scope(),Scope::All);
    assert_eq!(b.extension_filter(),None);
    b.refresh(b"f:docs\nf:beta.log\n").unwrap();
    let before=b.selected();
    assert_eq!(b.entry_blocks(target),None);
    assert_eq!(b.reveal_minimal(target),Err(b"ITEM NOT PRESENT".as_slice()));
    assert_eq!(b.selected(),before);
    assert_eq!(entry_rule_fields(&b,ListingStatus::Ready,true,b"")[2].bytes(),b"ITEM NOT PRESENT");
    assert_eq!(entry_rule_fields(&b,ListingStatus::Unavailable,true,b"")[2].bytes(),b"LIST UNAVAILABLE");
    assert_eq!(entry_rule_fields(&b,ListingStatus::Ready,false,b"")[1].bytes(),b"NO SAVED ITEM");
}

#[test]
fn byte_occurrence_review_is_bounded_absolute_and_read_only_until_jump() {
    use files_browser::reader::{Reader, JumpUnit, inspect::Scope};
    use files_browser_view::{reader_fields, Page};
    let mut r = Reader::new();
    r.load(b"xx aabaabax", false);
    r.choose_jump(JumpUnit::Byte); r.digit(b'3'); assert!(r.submit_jump());
    assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte); r.digit(b'9'); assert!(r.submit_jump());
    assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));
    r.inspector.selected = b'a';
    r.inspector.begin_occurrences();
    let location = r.location();
    let visits = r.tools.visit_position();
    let range = r.selected_range().to_vec();
    let review = |r: &Reader| reader_fields(r, Page::ReaderInspectOccurrences, None, b" ");
    assert_eq!(review(&r)[2].bytes(), b"OCC 1 OF 5");
    assert_eq!(review(&r)[3].bytes(), b"OFFSET 3");
    r.with_inspector(|i, b| i.step_occurrence(b, 2));
    assert_eq!(review(&r)[2].bytes(), b"OCC 3 OF 5");
    assert_eq!(review(&r)[3].bytes(), b"OFFSET 6");
    r.with_inspector(|i, b| i.step_occurrence(b, 128));
    assert_eq!(review(&r)[3].bytes(), b"OFFSET 9");
    r.with_inspector(|i, b| i.step_occurrence(b, -128));
    assert_eq!(review(&r)[3].bytes(), b"OFFSET 3");
    assert_eq!(r.location(), location);
    assert_eq!(r.tools.visit_position(), visits);
    assert_eq!(r.selected_range(), range.as_slice());
    r.with_inspector(|i, b| i.step_occurrence(b, 2));
    assert!(r.jump_current_occurrence());
    assert_eq!(r.location(), 6);
    assert_eq!(r.selected_range(), range.as_slice());
    r.inspector.selected = b'z';
    assert_eq!(review(&r)[1].bytes(), b"NO MATCHING BYTE");
    assert!(!r.jump_current_occurrence());
    assert_eq!(r.location(), 6);
    r.load(b"", false);
    assert!(!r.jump_current_occurrence());
}

#[test]
fn nearest_text_match_reuses_stable_offsets_without_moving_reader(){
    use files_browser::reader::{Reader,JumpUnit};
    let mut r=Reader::new();r.load(b"ab x ab x ab",false);
    r.begin_query();r.query_key(b'a');r.query_key(b'b');r.finish_query();
    r.choose_jump(JumpUnit::Byte);r.digit(b'2');assert!(r.submit_jump());
    r.begin_match_list();r.move_match_cursor(128);
    let position=r.location();let visits=r.tools.visit_position();
    assert!(r.nearest_match_cursor());assert_eq!(r.match_offset(r.match_cursor()),Some(0));
    assert_eq!(r.location(),position);assert_eq!(r.tools.visit_position(),visits);
    r.choose_jump(JumpUnit::Byte);r.digit(b'1');r.digit(b'0');assert!(r.submit_jump());
    assert!(r.nearest_match_cursor());assert_eq!(r.match_offset(r.match_cursor()),Some(10));
    r.clear_query();assert!(!r.nearest_match_cursor());assert_eq!(r.location(),10);
}
#[test]
fn nearest_byte_occurrence_review_respects_scope_ties_and_preserves_location(){
    use files_browser::reader::{Reader, JumpUnit, inspect::{Scope,Class}};
    let mut r=Reader::new();r.load(b"xx aabaabax",false);
    r.choose_jump(JumpUnit::Byte);r.digit(b'3');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'9');assert!(r.submit_jump());assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));r.inspector.selected=b'a';
    r.choose_jump(JumpUnit::Byte);r.digit(b'5');assert!(r.submit_jump());
    let location=r.location();let visits=r.tools.visit_position();let range=r.selected_range().to_vec();
    assert!(r.review_nearest_occurrence());assert_eq!(r.current_occurrence_offset(),Some(4));
    assert_eq!(r.location(),location);assert_eq!(r.tools.visit_position(),visits);assert_eq!(r.selected_range(),range);
    r.choose_jump(JumpUnit::Byte);r.digit(b'0');assert!(r.submit_jump());
    assert!(r.review_nearest_occurrence());assert_eq!(r.current_occurrence_offset(),Some(3));
    r.choose_jump(JumpUnit::Byte);r.digit(b'1');r.digit(b'0');assert!(r.submit_jump());
    assert!(r.review_nearest_occurrence());assert_eq!(r.current_occurrence_offset(),Some(9));
    r.inspector.class=Class::Digit;assert!(!r.review_nearest_occurrence());assert_eq!(r.location(),10);
    r.inspector.class=Class::All;assert!(r.review_nearest_occurrence());assert!(r.jump_current_occurrence());assert_eq!(r.location(),9);
}
#[test]
fn frequency_buckets_match_independent_sort_for_every_class_and_distribution() {
    use files_browser::reader::inspect::{classify, Class, Inspector, Order};
    let mut inputs = vec![vec![], vec![0;128], (0..128u8).collect(), (128..=255u8).collect()];
    let mut seed=57u32;
    for len in 0..=128 {
        let mut bytes=Vec::new();
        for _ in 0..len {
            seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
            bytes.push(((seed>>16) % (1+len as u32)).wrapping_add((len*3) as u32) as u8);
        }
        inputs.push(bytes);
    }
    for bytes in inputs {
        for class in [Class::All,Class::Letter,Class::Digit,Class::Whitespace,Class::Punctuation,Class::Binary] {
            let mut expected:Vec<(u8,u8)>=(0..=255u8).filter_map(|b|{
                let count=bytes.iter().filter(|&&v|v==b).count() as u8;
                (count>0&&(class==Class::All||classify(b)==class)).then_some((b,count))
            }).collect();
            expected.sort_by_key(|&(b,n)|(core::cmp::Reverse(n),b));
            let mut model=Inspector::new();model.class=class;model.order=Order::Frequency;
            model.edge(&bytes,false);
            for (index,&(value,count)) in expected.iter().enumerate() {
                let (rows,rank,total)=model.page(&bytes);
                assert_eq!((rank,total),(index+1,expected.len()));
                assert_eq!(model.selected, value);
                let bucket=rows[index%3].unwrap();assert_eq!((bucket.value,bucket.count),(value,count));
                model.move_by(&bytes,1);
            }
            if expected.is_empty(){assert_eq!(model.page(&bytes).2,0);}
            else {assert_eq!(model.selected,expected.last().unwrap().0);}
        }
    }
}

#[test]
fn occurrence_mark_review_preserves_old_range_until_explicit_single_byte_commit(){
    use files_browser::reader::{Reader, JumpUnit, inspect::Scope};
    use files_browser_view::{reader_fields, Page};
    let mut r=Reader::new();r.load(b"xx aabaabax",false);
    r.choose_jump(JumpUnit::Byte);r.digit(b'3');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'9');assert!(r.submit_jump());assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));r.inspector.selected=b'a';r.inspector.begin_occurrences();
    r.with_inspector(|i,b|i.step_occurrence(b,2));
    let loc=r.location();let visits=r.tools.visit_position();let original=r.bytes().to_vec();
    let view=reader_fields(&r,Page::ReaderInspectMark,None,b" ");
    for (row,expected) in [(0,b"MARK BYTE RANGE".as_slice()),(1,b"BYTE 61 AT 6"),(2,b"OLD START 3"),(3,b"OLD END 9"),
                            (4,b"NEW 6 TO 6"),(5,b"SESSION ONLY NO WRITE"),(6,b"MARK   R RUN    BACK")]{
        assert_eq!(view[row].bytes(),expected);
    }
    assert_eq!(r.location(),loc);assert_eq!(r.tools.visit_position(),visits);assert_eq!(r.selected_range(),b"aabaaba");
    assert!(r.mark_current_occurrence());assert_eq!(r.location(),6);
    assert_eq!((r.tools.anchor,r.tools.end),(Some(6),Some(6)));assert_eq!(r.selected_range(),b"a");
    assert_eq!(r.bytes(),original.as_slice());
    r.inspector.selected=b'z';let now=r.tools.visit_position();
    assert!(!r.mark_current_occurrence());assert_eq!(r.tools.visit_position(),now);
    assert_eq!(r.selected_range(),b"a");
}

#[test]
fn bounded_listing_rank_matches_reference_across_permutations_orders_and_scopes(){
    use files_browser::{Order,Scope};
    let entries=[(false,"z.TXT"),(true,"d.txt"),(false,"a.txt"),(false,".hidden"),
                 (false,"b.TAR.GZ"),(false,"tail."),(true,"alpha"),(false,"c")];
    let ext=|name:&str|name.rsplit_once('.').filter(|(left,right)|!left.is_empty()&&!right.is_empty())
        .map_or(String::new(),|(_,right)|right.to_ascii_lowercase());
    let mut seed=2341u32;let mut indices=[0,1,2,3,4,5,6,7];
    for _ in 0..150{
        for i in (1..indices.len()).rev(){seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);indices.swap(i,seed as usize%(i+1));}
        let source:Vec<_>=indices.iter().map(|&i|entries[i]).collect();
        let listing: String=source.iter().map(|&(dir,name)|format!("{}:{name}\n",if dir{'d'}else{'f'})).collect();
        for scope in [Scope::All,Scope::Files,Scope::Folders]{
            let mut b=Browser::new();b.refresh(listing.as_bytes()).unwrap();b.set_scope(scope);
            for order in [Order::Source,Order::NamesAscending,Order::NamesDescending,Order::DirectoriesFirst,Order::ExtensionAscending]{
                if order==Order::ExtensionAscending{b.sort_by_extension();}
                else if order!=Order::Source{b.cycle_order();}
                assert_eq!(b.order(),order);
                let mut expected:Vec<_>=source.iter().copied().filter(|&(dir,_)|scope==Scope::All||(dir==(scope==Scope::Folders))).collect();
                match order{
                    Order::Source=>{},
                    Order::NamesAscending=>expected.sort_by_key(|e|e.1),
                    Order::NamesDescending=>expected.sort_by_key(|e|core::cmp::Reverse(e.1)),
                    Order::DirectoriesFirst=>expected.sort_by_key(|e|(core::cmp::Reverse(e.0),e.1)),
                    Order::ExtensionAscending=>expected.sort_by_key(|e|(e.0,if e.0{String::new()}else{ext(e.1)},e.1)),
                    Order::NaturalAscending|Order::NaturalDescending|Order::FoldedAscending|Order::FoldedDescending=>unreachable!("covered by direct ordering tests"),
                }
                let (ranked,n)=b.ordered_matches();assert_eq!(n,expected.len());
                for (actual,&(dir,name)) in ranked[..n].iter().zip(&expected){let actual=actual.unwrap();assert_eq!((actual.directory,actual.name.as_bytes()),(dir,name.as_bytes()));}
                assert!(ranked[n..].iter().all(Option::is_none));
            }
        }
    }
}


#[test]
fn match_range_review_preserves_live_range_location_and_query_until_confirmation() {
    use files_browser::reader::{Reader, MatchRule};
    use files_browser_view::{reader_fields, Page};
    let mut r=Reader::new();
    r.load(b"alpha Alpha alphabet alpha",false);
    for &key in b"alpha" {r.query_key(key);}
    r.change_rule(MatchRule::Word);
    assert!(r.seek_match(false));
    assert!(r.mark_range(false));
    assert!(r.mark_range(true));
    let prior=(r.location(),r.hit(),r.tools.visit_position(),r.tools.anchor,r.tools.end);
    r.begin_match_list();
    r.move_match_cursor(1);
    assert_eq!(r.match_cursor_span(),Some((6,10)));
    let review=reader_fields(&r,Page::ReaderMatchRange,None,b" ");
    for (index,text) in [b"MARK MATCH RANGE".as_slice(),b"MATCH 2/3",b"OLD START 0",b"OLD END 0",b"NEW 6 TO 10",b"SESSION ONLY NO WRITE",b"MARK    I VIEW  CANCEL"].into_iter().enumerate() {
        assert_eq!(review[index].bytes(),text);
    }
    assert_eq!((r.location(),r.hit(),r.tools.visit_position(),r.tools.anchor,r.tools.end),prior);
    assert_eq!(reader_fields(&r,Page::ReaderMatches,None,b" ")[3].bytes(),b"> 2:6 Alpha");
    assert!(r.mark_match_cursor_range());assert_eq!(r.selected_range(),b"Alpha");
    assert_eq!(r.location(),6);assert_eq!(r.query(),b"alpha");
    r.clear_query();
    assert!(r.match_cursor_span().is_none());
    assert!(!r.mark_match_cursor_range());
    assert_eq!(r.selected_range(),b"Alpha");
    assert_eq!(reader_fields(&r,Page::ReaderMatchRange,None,b" ")[1].bytes(),b"NO MATCH TO SELECT");
    assert_eq!(r.bytes(),b"alpha Alpha alphabet alpha");
}

#[test]
fn class_totals_show_complete_scoped_distribution_without_mutating_reader() {
    use files_browser::reader::{Reader, JumpUnit, inspect::{Scope, Class, class_totals}};
    use files_browser_view::{reader_fields, Page};
    let bytes = b"Ab12 !\t\n?\x00\xff";
    assert_eq!(class_totals(bytes), [2, 2, 3, 2, 2]);
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(class_totals(&all).iter().sum::<usize>(), 256);
    let mut r = Reader::new(); r.load(bytes, false);
    r.inspector.class = Class::Digit; r.inspector.selected = b'1';
    let read = |r: &Reader| reader_fields(r, Page::ReaderInspectTotals, None, b" ");
    let rows = read(&r);
    for (row, expected) in rows.iter().zip([b"SNAP TOTAL 11 BYTES".as_slice(), b"LETTERS 2",
        b"DIGITS 2", b"SPACE 3", b"PUNCT 2", b"BINARY 2", b"P PCT           BACK"]) {
        assert_eq!(row.bytes(), expected);
    }
    r.choose_jump(JumpUnit::Byte); r.digit(b'2'); assert!(r.submit_jump()); assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte); r.digit(b'5'); assert!(r.submit_jump()); assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));
    let location = r.location(); let visits = r.tools.visit_position(); let selected = r.inspector.selected;
    let rows = read(&r);
    for (row, expected) in rows.iter().zip([b"RANGE TOTAL 4 BYTES".as_slice(), b"LETTERS 0",
        b"DIGITS 2", b"SPACE 1", b"PUNCT 1", b"BINARY 0"]) {
        assert_eq!(row.bytes(), expected);
    }
    let ratios = reader_fields(&r, Page::ReaderInspectPercent, None, b" ");
    for (row, expected) in ratios.iter().zip([b"RANGE PCT 4 BYTES".as_slice(), b"LETTERS 0 PCT",
        b"DIGITS 50 PCT", b"SPACE 25 PCT", b"PUNCT 25 PCT", b"BINARY 0 PCT", b"FLOOR PCT       BACK"]) {
        assert_eq!(row.bytes(), expected);
    }
    assert_eq!(r.location(), location); assert_eq!(r.tools.visit_position(), visits);
    assert_eq!(r.inspector.class, Class::Digit); assert_eq!(r.inspector.selected, selected);
    r.load(b"", false); assert!(r.set_inspection_scope(Scope::Snapshot));
    assert_eq!(read(&r)[0].bytes(), b"SNAP TOTAL 0 BYTES");
    assert_eq!(read(&r)[5].bytes(), b"BINARY 0");
    let empty = reader_fields(&r, Page::ReaderInspectPercent, None, b" ");
    assert_eq!(empty[0].bytes(), b"SNAP PCT 0 BYTES");
    assert_eq!(empty[5].bytes(), b"BINARY N/A");
}

#[test]
fn saved_view_rename_reuses_one_shot_slot_recovery_and_preserves_live_filters() {
    use files_browser::ViewLabel;
    use files_browser_view::{saved_view_fields,saved_view_recovery_fields};
    let label = |name:&[u8]| { let mut l=ViewLabel::empty();for &key in name {l.edit(key);}l };
    let mut b=Browser::new();b.refresh(b"f:alpha\nf:beta\n").unwrap();b.save_view();
    assert!(b.rename_view(label(b"  work ")));assert_eq!(b.view_label(0).bytes(),b"work");
    assert_eq!(b.restorable_slot(),Some(0));b.filter_key(b'b');
    assert!(b.rename_view(label(b"work")));assert_eq!(b.restorable_slot(),Some(0));
    assert_eq!(saved_view_recovery_fields(&b,ListingStatus::Ready,b" ")[2].bytes(),b"U RESTORE SLOT 1");
    assert_eq!(b.restore_previous_preset(),b"PRESET RESTORED");assert!(b.view_label(0).bytes().is_empty());
    assert_eq!(b.restore_previous_preset(),b"NO SLOT TO RESTORE");assert_eq!(b.query(),b"b");
    assert_eq!(b.selected().unwrap().name.as_bytes(),b"beta");
    assert!(b.rename_view(label(b"new")));assert!(b.rename_view(label(b"last")));
    assert_eq!(b.restore_previous_preset(),b"PRESET RESTORED");assert_eq!(b.view_label(0).bytes(),b"new");
    assert_eq!(saved_view_fields(&b,ListingStatus::Ready,b" ")[1].bytes(),b"> 1 new");
    assert_eq!(b.views().0[0].unwrap().query(),b"");assert_eq!(b.query(),b"b");
}

#[test]
fn undo_new_saved_view_and_copy_returns_only_destination_to_empty(){
    use files_browser::ViewLabel;
    use files_browser_view::saved_view_recovery_fields;
    let mut b=Browser::new();b.refresh(b"f:alpha\nf:beta\n").unwrap();
    b.filter_key(b'a');b.save_view();assert_eq!(b.restorable_slot(),Some(0));assert!(b.restorable_empty());
    let preview=saved_view_recovery_fields(&b,ListingStatus::Ready,b" ");
    assert_eq!(preview[3].bytes(),b"SLOT WILL BE EMPTY");
    assert_eq!(b.restore_previous_preset(),b"EMPTY SLOT RESTORED");assert!(b.views().0[0].is_none());
    assert_eq!(b.query(),b"a");b.save_view();
    let mut label=ViewLabel::empty();label.edit(b'X');assert!(b.rename_view(label));
    b.copy_view_to_empty_slot();assert_eq!(b.restorable_slot(),Some(1));assert!(b.restorable_empty());
    assert_eq!(b.copy_view_to_empty_slot(),b"NO EMPTY VIEW SLOT");assert_eq!(b.restorable_slot(),Some(1));
    b.filter_key(b'b');assert_eq!(b.restore_previous_preset(),b"EMPTY SLOT RESTORED");
    assert_eq!(b.views().0[0].unwrap().query(),b"a");assert_eq!(b.view_label(0).bytes(),b"X");
    assert!(b.views().0[1].is_none());assert!(b.view_label(1).bytes().is_empty());
    assert_eq!(b.query(),b"ab");assert_eq!(b.restore_previous_preset(),b"NO SLOT TO RESTORE");
}

#[test]
fn reader_trail_preview_and_direct_selection_preserve_exact_history_and_range() {
    use files_browser::reader::{Reader, JumpUnit};
    use files_browser_view::{reader_fields, Page};
    let mut r=Reader::new();r.load(b"abcdefghijklmnop",false);
    assert_eq!(reader_fields(&r,Page::ReaderTrail(0),None,b" ")[2].bytes(),b"NO RECORDED LOCATIONS");
    for digit in b"123456789" { r.choose_jump(JumpUnit::Byte);r.digit(*digit);assert!(r.submit_jump()); }
    assert_eq!(r.tools.visit_position(),(8,8));
    assert_eq!(r.tools.visit_at(0),Some(2));
    assert!(r.mark_range(false));let before=(r.location(),r.tools.visit_position(),r.tools.anchor);
    let rows=reader_fields(&r,Page::ReaderTrail(1),None,b" ");
    assert_eq!(rows[1].bytes(),b"VISIT 2/8");
    assert_eq!(rows[3].bytes(),b"> 2: BYTE 3");
    assert_eq!((r.location(),r.tools.visit_position(),r.tools.anchor),before);
    assert!(!r.select_visit(8));assert_eq!(r.location(),9);
    assert!(r.select_visit(1));assert_eq!(r.location(),3);assert_eq!(r.tools.visit_position(),(2,8));
    assert_eq!(r.tools.anchor,before.2);assert!(r.travel(true));assert_eq!(r.location(),4);
    r.load(b"short",true);assert!(!r.select_visit(0));assert_eq!(r.tools.visit_position(),(0,0));
}

#[test]
fn reader_search_scope_counts_compare_exact_page_and_snapshot_without_mutation() {
    use files_browser::reader::{Reader, MatchRule};
    use files_browser_view::{reader_fields, Page};
    let mut r=Reader::new();r.load(b"AB ab\nAB\nxxAB\nAB\nAb",false);
    for &key in b"AB"{r.query_key(key);}
    r.toggle_case();r.change_rule(MatchRule::Word);r.set_page_scope(true);
    let before=(r.location(),r.tools.page_scope,r.query().to_vec(),r.hit(),r.tools.visit_position());
    assert_eq!(r.matches(),2);assert_eq!(r.scope_match_counts(),(2,3));
    assert_eq!(reader_fields(&r,Page::ReaderSearch,None,b" ")[4].bytes(),b"MATCHES 2 ALL 3");
    assert_eq!((r.location(),r.tools.page_scope,r.query().to_vec(),r.hit(),r.tools.visit_position()),before);
    r.set_page_scope(false);assert_eq!(r.scope_match_counts(),(3,3));
    r.toggle_case();assert_eq!(r.scope_match_counts(),(5,5));
    r.clear_query();assert_eq!(r.scope_match_counts(),(0,0));
}

#[test]
fn baseline_replace_review_reports_exact_old_and_new_without_mutating_recovery() {
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"abc",false);
    let review=reader_fields(&r,Page::ReaderCompareReplace,None,b" ");
    assert_eq!(review[5].bytes(),b"SAVE BASELINE FIRST");assert_eq!(review[6].bytes(),b"                BACK");
    assert!(r.with_comparison(|m,b,c|m.capture(b,c,false)));
    r.load(b"ad",true);
    let old=r.comparison.totals(r.bytes());
    let review=reader_fields(&r,Page::ReaderCompareReplace,None,b" ");
    assert_eq!(review[0].bytes(),b"REPLACE BASELINE?");
    assert_eq!(review[1].bytes(),b"OLD 3 NEW 2");
    assert_eq!(review[2].bytes(),b"CHANGE 1 EQUAL 1");
    assert_eq!(review[3].bytes(),b"ADD 0 REMOVE 1");
    assert_eq!(review[6].bytes(),b"APPLY           BACK");
    assert_eq!(r.comparison.totals(r.bytes()),old);assert!(!r.comparison.can_restore());
    assert!(r.with_comparison(|m,b,c|m.capture(b,c,true)));assert!(r.comparison.can_restore());
    assert!(r.with_comparison(|m,b,_|m.restore(b)));assert_eq!(r.comparison.totals(r.bytes()),old);
}

#[test]
fn baseline_clear_review_discards_only_explicitly_and_reports_prior_recovery() {
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"abc",false);
    assert_eq!(reader_fields(&r,Page::ReaderCompareClear,None,b" ")[1].bytes(),b"NO BASELINE TO CLEAR");
    assert!(r.with_comparison(|m,b,c|m.capture(b,c,false)));
    r.load(b"xyz",true);assert!(r.with_comparison(|m,b,c|m.capture(b,c,true)));
    r.choose_jump(files_browser::reader::JumpUnit::Byte);r.digit(b'1');assert!(r.submit_jump());assert!(r.mark_range(false));
    let original=(r.location(),r.tools.anchor,r.tools.visit_position(),r.bytes().to_vec());
    let review=reader_fields(&r,Page::ReaderCompareClear,None,b" ");
    assert_eq!(review[1].bytes(),b"BASELINE 3 BYTES");
    assert_eq!(review[2].bytes(),b"RECOVERY ALSO CLEARED");
    assert_eq!(review[4].bytes(),b"NO DISK WRITE NO UNDO");
    assert!(r.comparison.can_restore());assert!(r.comparison.clear());assert!(!r.comparison.can_restore());
    assert!(r.comparison.baseline_len().is_none());
    assert_eq!((r.location(),r.tools.anchor,r.tools.visit_position(),r.bytes().to_vec()),original);
}

#[test]
fn reader_jump_preview_resolves_exact_byte_row_and_percent_without_moving() {
    use files_browser::reader::{Reader,JumpUnit};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"ab\ncde\nfgh",false);
    for (unit,digits,offset) in [(JumpUnit::Byte,b"5".as_slice(),5),(JumpUnit::Row,b"2",3),(JumpUnit::Percent,b"100",9)] {
      r.choose_jump(unit);for &d in digits{r.digit(d);}
      let before=(r.location(),r.tools.visit_position(),r.hit(),r.bookmark());
      assert_eq!(r.jump_target(),Some(offset));
      let rows=reader_fields(&r,Page::ReaderJump,None,b" ");
      assert_eq!(rows[5].bytes(),format!("TARGET BYTE {offset}").as_bytes());
      assert_eq!((r.location(),r.tools.visit_position(),r.hit(),r.bookmark()),before);
      assert!(r.submit_jump());assert_eq!(r.location(),offset);
    }
    r.choose_jump(JumpUnit::Percent);for &d in b"101"{r.digit(d);}
    assert_eq!(r.jump_target(),None);assert!(!r.submit_jump());assert_eq!(r.location(),9);
    assert_eq!(reader_fields(&r,Page::ReaderJump,None,b" ")[5].bytes(),b"TARGET OUT OF RANGE");
    r.choose_jump(JumpUnit::Byte);assert_eq!(reader_fields(&r,Page::ReaderJump,None,b" ")[5].bytes(),b"H HISTORY C CLEAR");
}

#[test]
fn pointer_row_selection_is_exact_current_filtered_page_and_blank_is_inert(){
    let mut b=Browser::new();
    b.refresh(b"f:a\nf:b\nf:c\nf:d\nf:e\n").unwrap();
    assert!(b.select_visible_row(2));assert_eq!(b.selected().unwrap().name.as_bytes(),b"c");
    b.move_by(1);assert_eq!(b.selected().unwrap().name.as_bytes(),b"d");
    assert!(b.select_visible_row(1));assert_eq!(b.selected().unwrap().name.as_bytes(),b"e");
    assert!(!b.select_visible_row(2));assert_eq!(b.selected().unwrap().name.as_bytes(),b"e");
    assert!(!b.select_visible_row(99));
    b.filter_key(b'b');
    assert!(b.select_visible_row(0));assert_eq!(b.selected().unwrap().name.as_bytes(),b"b");
    assert!(!b.select_visible_row(1));assert_eq!(b.query(),b"b");
    b.refresh(b"f:a\nf:d\n").unwrap();
    assert!(!b.select_visible_row(0));assert!(b.selected().is_none());
    assert_eq!(b.query(),b"b");
}

#[test]
fn reader_back_pointer_label_occupies_the_read_action_lane_only_when_not_editing(){
    use files_browser::reader::Reader;
    use files_browser_view::{Page,reader_fields};
    let mut b=Browser::new();b.refresh(b"f:a\n").unwrap();
    let mut reader=Reader::new();reader.load(b"sample bytes",false);
    let rows=reader_fields(&reader,Page::Reader,b.selected(),b" ");
    assert_eq!(rows[6].bytes(),b"X HEX  H HELP   BACK");
    assert_eq!(&rows[6].bytes()[16..],b"BACK");
    reader.begin_query();
    let rows=reader_fields(&reader,Page::Reader,b.selected(),b" ");
    assert_eq!(rows[6].bytes(),b"ENT OK BS DEL UP BACK");
    reader.query_key(b's');reader.finish_query();
    let rows=reader_fields(&reader,Page::Reader,b.selected(),b" ");
    assert_eq!(rows[6].bytes(),b"X HEX  A LIST   BACK");
    assert_eq!(&rows[6].bytes()[16..],b"BACK");
}

#[test]
fn reader_pointer_rows_select_current_text_or_hex_page_and_preserve_snapshot(){
    use files_browser::reader::{Reader,Mode};
    let mut r=Reader::new();
    let bytes=b"abcdefghijklmnopqrstuvwx";
    r.load(bytes,false);
    assert!(r.set_bookmark());
    assert!(r.select_visible_row(1));assert_eq!(r.selected_offset(),20);
    assert!(!r.select_visible_row(2));assert_eq!(r.selected_offset(),20);
    assert_eq!(r.bookmark(),Some(0));
    assert!(r.toggle_mode());assert_eq!(r.mode(),Mode::Hex);
    assert_eq!(r.selected_offset(),20);
    assert!(r.select_visible_row(0));assert_eq!(r.selected_offset(),12);
    assert!(r.select_visible_row(1));assert_eq!(r.selected_offset(),16);
    r.begin_query();r.query_key(b'a');
    assert!(!r.select_visible_row(2));assert_eq!(r.selected_offset(),16);
    r.finish_query();assert_eq!(r.query(),b"a");
    assert!(r.select_visible_row(2));assert_eq!(r.selected_offset(),20);
    assert_eq!(r.bytes(),bytes);
    assert_eq!(r.bookmark(),Some(0));
    assert!(!r.select_visible_row(3));assert_eq!(r.selected_offset(),20);
}

#[test]
fn native_find_button_is_visible_in_the_listing_header_and_explicit_edit_state(){
    let mut b=Browser::new();
    let ready=ListingStatus::refresh(&mut b,b"f:readme\nf:a\n");
    assert!(files_browser_view::can_show_find(&b,ready));
    assert_eq!(fields(&b,ready,false,b"")[0].bytes(),b"SHARED FILES    F FIND");
    assert_eq!(fields(&b,ready,true,b"")[0].bytes(),b"SHARED FILES    TAB OK");
    b.filter_key(b'z');
    assert!(files_browser_view::can_show_find(&b,ready)); // no match, can correct it
    let bad=ListingStatus::refresh(&mut b,b"f:../not\n");
    assert!(!files_browser_view::can_show_find(&b,bad));
    assert_eq!(fields(&b,bad,false,b"")[0].bytes(),b"SHARED FILES");
}

#[test]
fn reader_find_header_reflects_query_state_and_retains_clipped_snapshot_warning(){
    use files_browser::reader::Reader;
    use files_browser_view::{Page,reader_fields};
    let mut r=Reader::new();r.load(b"alphabet",false);
    assert_eq!(reader_fields(&r,Page::Reader,None,b" ")[0].bytes(),b"READER TEXT     F FIND");
    r.begin_query();r.query_key(b'a');
    assert_eq!(reader_fields(&r,Page::Reader,None,b" ")[0].bytes(),b"READER TEXT     TAB OK");
    r.finish_query();assert!(r.toggle_mode());
    assert_eq!(reader_fields(&r,Page::Reader,None,b" ")[0].bytes(),b"READER HEX      F FIND");
    r.load(&[b'a';129],false);
    assert_eq!(reader_fields(&r,Page::Reader,None,b" ")[0].bytes(),b"READER TEXT 128 MAX");
}

#[test]
fn reader_pointer_match_preview_uses_current_match_page_without_jumping_or_changing_scope(){
    use files_browser::reader::Reader;
    let mut r=Reader::new();r.load(b"ab ab ab ab ab",false);
    r.begin_query();for k in b"ab"{r.query_key(*k);}r.finish_query();
    r.begin_match_list();
    let start=r.location();
    assert!(r.select_visible_match(2));assert_eq!(r.match_cursor(),2);
    assert_eq!(r.match_cursor_span(),Some((6,7)));assert_eq!(r.location(),start);
    r.move_match_cursor(1);
    assert!(r.select_visible_match(1));assert_eq!(r.match_cursor(),4);
    assert_eq!(r.match_cursor_span(),Some((12,13)));
    assert!(!r.select_visible_match(2));assert_eq!(r.match_cursor(),4);
    assert!(!r.select_visible_match(3));assert_eq!(r.location(),start);
    assert!(r.commit_match_cursor());assert_eq!(r.location(),12);
    assert_eq!(r.bytes(),b"ab ab ab ab ab");assert_eq!(r.query(),b"ab");
}

#[test]
fn match_list_footer_has_distinct_go_review_back_labels_and_no_match_is_inert(){
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"ab ab",false);r.begin_query();r.query_key(b'a');r.finish_query();
    r.begin_match_list();
    let rows=reader_fields(&r,Page::ReaderMatches,None,b" ");
    assert_eq!(rows[6].bytes(),b"GO ENT R REVIEW BACK");
    assert_eq!(&rows[6].bytes()[..7],b"GO ENT ");
    assert_eq!(&rows[6].bytes()[7..15],b"R REVIEW");
    assert_eq!(&rows[6].bytes()[16..],b"BACK");
    r.clear_query();r.begin_match_list();let origin=r.location();
    assert!(!r.commit_match_cursor());assert!(!r.mark_match_cursor_range());assert_eq!(r.location(),origin);
}

#[test]
fn match_range_pointer_footer_has_explicit_mark_view_and_cancel_actions(){
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"abc",false);r.begin_query();r.query_key(b'b');r.finish_query();r.begin_match_list();
    let prior=(r.location(),r.selected_range().len());
    let view=reader_fields(&r,Page::ReaderMatchRange,None,b" ");
    assert_eq!(&view[6].bytes()[..7],b"MARK   ");
    assert_eq!(&view[6].bytes()[7..15],b" I VIEW ");
    assert_eq!(&view[6].bytes()[16..],b"CANCEL");
    assert_eq!((r.location(),r.selected_range().len()),prior);
    assert!(r.mark_match_cursor_range());assert_eq!(r.selected_range(),b"b");
    assert_eq!(&reader_fields(&r,Page::ReaderRange,None,b" ")[6].bytes()[16..],b"BACK");
    r.clear_query();
    assert_eq!(&reader_fields(&r,Page::ReaderMatchRange,None,b" ")[6].bytes()[..7],b"       ");
    assert!(!r.mark_match_cursor_range());assert_eq!(r.selected_range(),b"b");
}

#[test]
fn natural_name_order_is_exact_total_and_survives_saved_view_restore(){
    use files_browser::{natural_name_cmp,Order,Scope};
    let names=["file1","file02","file2","file10","file10a","file002b","file3","file000"];
    let mut sorted=names;sorted.sort_by(|a,b|natural_name_cmp(a.as_bytes(),b.as_bytes()));
    assert_eq!(sorted,["file000","file1","file02","file2","file002b","file3","file10","file10a"]);
    for a in names{for b in names{
        let ab=natural_name_cmp(a.as_bytes(),b.as_bytes());
        assert_eq!(ab,natural_name_cmp(b.as_bytes(),a.as_bytes()).reverse());
        for c in names{if ab.is_le()&&natural_name_cmp(b.as_bytes(),c.as_bytes()).is_le(){
            assert!(natural_name_cmp(a.as_bytes(),c.as_bytes()).is_le());
        }}
    }}
    let mut b=files_browser::Browser::new();
    b.refresh(b"f:file10\nf:file2\nd:file1\nf:file02\n").unwrap();
    let selected=b.selected();
    b.sort_by_natural_name();assert_eq!(b.selected(),selected);assert_eq!(b.order(),Order::NaturalAscending);
    let (r,n)=b.ordered_matches();
    assert_eq!(n,4);assert_eq!(r[..n].iter().map(|e|e.unwrap().name.as_bytes().to_vec()).collect::<Vec<_>>(),
        [b"file1".to_vec(),b"file02".to_vec(),b"file2".to_vec(),b"file10".to_vec()]);
    b.set_scope(Scope::Files);assert_eq!(b.order(),Order::NaturalAscending);
    assert_eq!(b.save_view(),b"VIEW SAVED");
    b.cycle_order();assert_eq!(b.order(),Order::Source);
    assert_eq!(b.apply_view(),Ok(()));assert_eq!(b.order(),Order::NaturalAscending);
    assert_eq!(b.scope(),Scope::Files);assert_eq!(b.selected(),selected);
}

#[test]
fn overview_numeric_sort_label_and_saved_view_preview_have_exact_readonly_fields(){
    use files_browser_view::{overview_fields,ListingStatus,saved_view_current_fields,saved_view_fields};
    let mut b=Browser::new();b.refresh(b"f:file10\nf:file2\n").unwrap();
    let fields=overview_fields(&b,ListingStatus::Ready);
    assert_eq!(fields[6].bytes(),b"S SORT R REFRESH BACK");
    assert_eq!(overview_fields(&b,ListingStatus::Unavailable)[6].bytes(),b"       R REFRESH BACK");
    b.sort_by_natural_name();
    let fields=overview_fields(&b,ListingStatus::Ready);
    assert_eq!(fields[5].bytes(),b"N NUM R REFRESH KEYS");assert_eq!(fields[6].bytes(),b"S SORT U UNDO   BACK");
    assert_eq!(b.save_view(),b"VIEW SAVED");
    let rows=saved_view_current_fields(&b,ListingStatus::Ready);
    assert_eq!(rows[2].bytes(),b"ALL NATURAL SORT");
    let slots=saved_view_fields(&b,ListingStatus::Ready,b"");
    assert!(slots.iter().any(|field|field.bytes().windows(3).any(|v|v==b"NUM")));
}

#[test]
fn numeric_sort_uses_existing_one_shot_previous_listing_and_preserves_reference_on_noop(){
    use files_browser::Order;
    let mut b=Browser::new();b.refresh(b"f:file10\nf:file2\nd:docs\n").unwrap();
    b.set_scope(Scope::Files);
    for &c in b"file"{b.filter_key(c);}
    let before=b.current_view();let selected=b.selected();assert!(b.sort_by_natural_name());assert!(!b.sort_by_natural_name());
    assert!(b.can_return_listing());
    assert_eq!(b.order(),Order::NaturalAscending);assert_eq!(b.selected(),selected);
    assert_eq!(b.return_previous_listing(),Ok(()));assert_eq!(b.order(),before.order);
    assert_eq!(b.query(),before.query());assert_eq!(b.selected(),selected);
    assert!(!b.can_return_listing());assert_eq!(b.return_previous_listing(),Err(b"NO PREVIOUS VIEW".as_slice()));
}

#[test]
fn direct_sort_all_modes_preserve_identity_and_undo_only_effective_changes(){
    use files_browser::{Order,Scope};
    let mut b=Browser::new();
    b.refresh(b"f:file10\nf:file2\nd:docs\nf:file02\n").unwrap();
    b.set_scope(Scope::Files);
    for &c in b"file"{b.filter_key(c);}
    let selected=b.selected();let before=b.current_view();
    assert!(!b.choose_order(Order::Source));assert!(!b.can_return_listing());
    for order in [Order::NamesAscending,Order::NamesDescending,Order::DirectoriesFirst,
        Order::ExtensionAscending,Order::NaturalAscending]{
        assert!(b.choose_order(order));assert!(!b.choose_order(order));
        assert_eq!(b.order(),order);assert_eq!(b.selected(),selected);assert_eq!(b.query(),b"file");
        assert_eq!(b.scope(),Scope::Files);assert_eq!(b.stats().1,3);
        assert_eq!(b.return_previous_listing(),Ok(()));assert_eq!(b.order(),before.order);
        assert_eq!(b.selected(),selected);assert!(!b.can_return_listing());
    }
    assert!(b.choose_order(Order::NamesAscending));assert!(b.choose_order(Order::Source));
    assert_eq!(b.return_previous_listing(),Ok(()));assert_eq!(b.order(),Order::NamesAscending);
}

#[test]
fn direct_sort_chooser_maps_each_visible_row_and_marks_only_the_active_mode(){
    use files_browser::Order;
    use files_browser_view::{sort_choice,sort_mode_fields,ListingStatus};
    let mut b=Browser::new();
    b.refresh(b"f:file10\nf:file2\n").unwrap();
    let expected=[Order::Source,Order::NamesAscending,Order::NamesDescending,
        Order::DirectoriesFirst,Order::ExtensionAscending,Order::NaturalAscending,
        Order::NaturalDescending,Order::FoldedAscending,Order::FoldedDescending];
    for second in 0..3u8{
        for row in 0..3{
            let order=expected[usize::from(second)*3+row];
            assert_eq!(sort_choice(second,row),Some(order));b.choose_order(order);
            let fields=sort_mode_fields(&b,ListingStatus::Ready,second);
            for other in 0..3{
                assert_eq!(fields[other+2].bytes().starts_with(b"> "),row==other);
                assert!(fields[other+2].bytes().len()<=22);
            }
            let other=sort_mode_fields(&b,ListingStatus::Ready,(second+1)%3);
            assert!(other[2..5].iter().all(|f|!f.bytes().starts_with(b"> ")));
        }
        assert_eq!(sort_choice(second,3),None);
        let unavailable=sort_mode_fields(&b,ListingStatus::Unavailable,second);
        assert_eq!(unavailable[1].bytes(),b"LIST UNAVAILABLE");
        assert!(unavailable[2..5].iter().all(|f|f.bytes()==b" "));
    }
}

#[test]
fn sort_chooser_rank_previews_are_exact_and_never_mutate_the_current_view(){
    use files_browser::Order;
    use files_browser_view::{sort_mode_fields,ListingStatus};
    let mut b=Browser::new();
    b.refresh(b"f:file10\nf:file2\nf:file02\nd:docs\n").unwrap();
    for &c in b"file"{b.filter_key(c);}
    let selected=b.selected();let order=b.order();
    assert_eq!(b.order_preview(Order::Source),(1,3));
    assert_eq!(b.order_preview(Order::NaturalAscending),(3,3));
    assert_eq!(b.order_preview(Order::NamesDescending),(2,3));
    let fields=sort_mode_fields(&b,ListingStatus::Ready,1);
    assert_eq!(fields[4].bytes(),b"  C NATURAL 3/3");
    assert_eq!(b.order(),order);assert_eq!(b.selected(),selected);
    assert!(!b.can_return_listing());
    b.filter_key(b'z');assert_eq!(b.order_preview(Order::NaturalAscending),(0,0));
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,1)[4].bytes(),b"  C NATURAL 0/0");
    assert_eq!(b.selected(),None);assert!(!b.can_return_listing());
}


#[test]
fn reverse_natural_and_casefold_modes_are_total_exact_and_preserve_file_identity(){
    use files_browser::Order;
    let mut b=Browser::new();
    b.refresh(b"f:file10\nf:File2\nf:file02\nf:FILE1\nf:file2\n").unwrap();
    let before=b.current_view();let chosen=b.selected();
    for (order,expected) in [
        (Order::NaturalDescending,["file10","file2","file02","File2","FILE1"]),
        (Order::FoldedAscending,["file02","FILE1","file10","File2","file2"]),
        (Order::FoldedDescending,["file2","File2","file10","FILE1","file02"]),
    ]{
        assert!(b.choose_order(order));assert_eq!(b.selected(),chosen);
        let (rows,n)=b.ordered_matches();assert_eq!(n,expected.len());
        for (row,name) in rows[..n].iter().zip(expected){
            assert_eq!(row.unwrap().name.as_bytes(),name.as_bytes());
        }
        assert_eq!(b.return_previous_listing(),Ok(()));assert_eq!(b.order(),before.order);
    }
    assert!(b.choose_order(Order::FoldedAscending));assert_eq!(b.save_view(),b"VIEW SAVED");
    b.cycle_order();assert_eq!(b.order(),Order::Source);
    assert_eq!(b.apply_view(),Ok(()));assert_eq!(b.order(),Order::FoldedAscending);assert_eq!(b.selected(),chosen);
}

#[test]
fn direct_filter_choices_preview_exclusion_and_reuse_exact_shared_recovery(){
    use files_browser::{Match,Order,Scope,ViewChoice};
    let mut b=Browser::new();b.refresh(b"f:file.txt\nd:files\nf:tailfile\n").unwrap();
    b.choose_order(Order::NamesAscending);b.return_previous_listing().unwrap();
    for &c in b"file"{b.filter_key(c);}
    let chosen=b.selected();let prior=b.current_view();
    assert_eq!(b.preview_view_choice(ViewChoice::Scope(Scope::Folders)),(0,1));
    assert_eq!(b.preview_view_choice(ViewChoice::Matching(Match::Prefix)),(1,2));
    assert_eq!(b.preview_view_choice(ViewChoice::Matching(Match::Suffix)),(0,1));
    assert_eq!(b.preview_view_choice(ViewChoice::Matching(Match::Exact)),(0,0));
    assert_eq!(b.selected(),chosen);assert!(!b.can_return_listing());
    assert!(b.choose_view(ViewChoice::Matching(Match::Exact)));assert_eq!(b.selected(),None);
    assert!(!b.choose_view(ViewChoice::Matching(Match::Exact)));
    b.return_previous_listing().unwrap();assert_eq!(b.selected(),chosen);assert_eq!(b.query(),prior.query());
    assert!(b.choose_view(ViewChoice::Scope(Scope::Folders)));assert!(b.selected().unwrap().directory);
    b.return_previous_listing().unwrap();assert_eq!(b.selected(),chosen);
    assert!(b.choose_view(ViewChoice::ClearFilters));assert!(b.query().is_empty());
    assert!(!b.choose_view(ViewChoice::ClearFilters));b.return_previous_listing().unwrap();
    assert_eq!(b.query(),b"file");assert_eq!(b.selected(),chosen);assert_eq!(b.scope(),Scope::All);
}

#[test]
fn shared_filter_chooser_reports_actual_counts_even_when_selection_is_excluded(){
    use files_browser_view::{sort_mode_fields,view_choice,ListingStatus};
    use files_browser::{ViewChoice,Scope,Match};
    let mut b=Browser::new();b.refresh(b"f:file.txt\nd:files\nf:tailfile\n").unwrap();
    for &c in b"file"{b.filter_key(c);}
    let fields=sort_mode_fields(&b,ListingStatus::Ready,3);
    assert_eq!(fields[2].bytes(),b"> A ALL ENTRIES 1/3");
    assert_eq!(fields[3].bytes(),b"  B FILES ONLY 1/2");
    assert_eq!(fields[4].bytes(),b"  C FOLDERS ONLY 0/1");
    assert_eq!(view_choice(3,2),Some(ViewChoice::Scope(Scope::Folders)));
    assert_eq!(view_choice(4,1),Some(ViewChoice::Matching(Match::Prefix)));
    assert_eq!(view_choice(5,0),Some(ViewChoice::Matching(Match::Exact)));
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,5)[2].bytes(),b"  A EXACT 0/0");
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,5)[3].bytes(),b"  B CLEAR QUERY 1/3");
    b.choose_view(ViewChoice::Scope(Scope::Folders));b.choose_view(ViewChoice::Matching(Match::Prefix));
    b.choose_view(ViewChoice::ClearQuery);
    assert!(b.query().is_empty());assert_eq!(b.scope(),Scope::Folders);assert_eq!(b.matching(),Match::Prefix);
    assert_eq!(b.return_previous_listing(),Ok(()));assert_eq!(b.query(),b"file");
    assert_eq!(view_choice(6,2),None);assert_eq!(view_choice(3,3),None);
}

#[test]
fn direct_view_preview_matches_every_applied_choice_across_scopes_and_query_modes(){
    use files_browser::{Match,Order,Scope,ViewChoice};
    use files_browser_view::{sort_mode_fields,view_choice,ListingStatus};
    for scope in [Scope::All,Scope::Files,Scope::Folders]{
        for query in [b"".as_slice(),b"file",b"txt",b"no-match"]{
            let mut b=Browser::new();
            b.refresh(b"f:file2.txt\nf:File10.txt\nd:files\nf:file02\nf:z.TXT\n").unwrap();
            b.set_scope(scope);for &c in query{b.filter_key(c);}
            for matching in [Match::Contains,Match::Prefix,Match::Suffix,Match::Exact]{
                while b.matching()!=matching{b.cycle_matching();}
                for order in [Order::Source,Order::NaturalDescending,Order::FoldedAscending]{
                    b.choose_order(order);
                    for page in 0..6{
                        let fields=sort_mode_fields(&b,ListingStatus::Ready,page);
                        for row in 0..3{
                            let choice=view_choice(page,row).unwrap();
                            let old=b.selected();let before=b.current_view();
                            let (rank,count)=b.preview_view_choice(choice);
                            let mut applied=b.clone();let changed=applied.choose_view(choice);
                            let (ranked,n)=applied.ordered_matches();assert_eq!(count,n);
                            let actual=old.and_then(|e|ranked[..n].iter().position(|v|*v==Some(e))).map_or(0,|i|i+1);
                            assert_eq!(rank,actual);assert_eq!(applied.selected(),if rank>0{old}else{ranked[0]});
                            if changed{applied.return_previous_listing().unwrap();assert_eq!(applied.selected(),old);}
                            assert_eq!(before.order,b.order());assert_eq!(before.query(),b.query());assert_eq!(old,b.selected());
                            assert!(fields[2+row].bytes().len()<=22);
                        }
                    }
                }
            }
        }
    }
    // Eighteen minimal names fit the real bounded snapshot; ensure two-
    // digit ranks and counts fit the longest row, with no suffix clipping.
    let mut b=Browser::new();b.refresh(b"f:a\nf:b\nf:c\nf:d\nf:e\nf:f\nf:g\nf:h\nf:i\nf:j\nf:k\nf:l\nf:m\nf:n\nf:o\nf:p\nf:q\nf:r\n").unwrap();
    b.at_edge(true);
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,2)[3].bytes(),b"  B CASELESS A-Z 18/18");
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,3)[2].bytes(),b"> A ALL ENTRIES 18/18");
}

#[test]
fn saved_rule_details_show_exact_current_and_saved_scope_sort_and_match_without_apply(){
    use files_browser::{Match,Order,Scope,ViewChoice};
    use files_browser_view::saved_view_rule_detail_fields;
    let mut b=Browser::new();b.refresh(b"f:file2\nd:files\nf:file10\n").unwrap();
    assert_eq!(saved_view_rule_detail_fields(&b,false,false)[1].bytes(),b"EMPTY VIEW SLOT");
    b.choose_view(ViewChoice::Scope(Scope::Files));b.choose_order(Order::FoldedAscending);
    b.choose_view(ViewChoice::Matching(Match::Prefix));b.save_view();
    b.choose_view(ViewChoice::Scope(Scope::Folders));b.choose_order(Order::NaturalDescending);
    b.choose_view(ViewChoice::Matching(Match::Exact));let current=b.current_view();let chosen=b.selected();
    let rows=saved_view_rule_detail_fields(&b,false,false);
    assert_eq!(rows[0].bytes(),b"VIEW ORDER AND SCOPE");
    assert_eq!(rows[2].bytes(),b"NOW DIRS NUM DESC");
    assert_eq!(rows[3].bytes(),b"SAVED FILES FOLD A-Z");
    assert_eq!(rows[4].bytes(),b"NOW MATCH EXACT");
    assert_eq!(rows[5].bytes(),b"SAVED MATCH PREFIX");
    assert_eq!(saved_view_rule_detail_fields(&b,true,false)[0].bytes(),b"UPDATE ORDER AND SCOPE");
    assert_eq!(b.current_view().order,current.order);assert_eq!(b.selected(),chosen);
    assert_eq!(b.return_previous_listing(),Ok(()));assert_eq!(b.matching(),Match::Prefix);
}


#[test]
fn saved_name_and_extension_values_are_complete_and_distinguish_none_from_any(){
    use files_browser_view::saved_view_rule_detail_fields;
    let mut b=Browser::new();
    b.refresh(b"f:a.1234567890123\nf:noext\n").unwrap();
    for &c in b"a.1234567890123"{b.filter_key(c);}
    let (_,group)=b.extension_group(0);assert!(group.is_some());
    // Only the matching long extension appears in the existing group tool.
    assert!(b.filter_extension_group(0));b.save_view();
    b.reset_filter();for &c in b"noext"{b.filter_key(c);}
    assert!(b.filter_extension_group(0));
    let before=b.current_view();let selected=b.selected();
    let rows=saved_view_rule_detail_fields(&b,false,true);
    assert_eq!(rows[0].bytes(),b"VIEW NAME AND EXT");
    assert_eq!(rows[2].bytes(),b"NOW noext");
    assert_eq!(rows[3].bytes(),b"SAVED a.1234567890123");
    assert_eq!(rows[4].bytes(),b"NOW EXT NONE");
    assert_eq!(rows[5].bytes(),b"SVD EXT 1234567890123");
    assert_eq!(b.current_view().query(),before.query());assert_eq!(b.selected(),selected);
    b.clear_extension_filter();
    assert_eq!(saved_view_rule_detail_fields(&b,true,true)[4].bytes(),b"NOW EXT ANY");
}

#[test]
fn paged_view_chooser_names_the_current_rule_when_its_active_row_is_on_another_page(){
    use files_browser_view::{sort_mode_fields,ListingStatus};
    use files_browser::{Match,Order,Scope,ViewChoice};
    let mut b=Browser::new();b.refresh(b"f:file2\nd:files\n").unwrap();
    b.choose_order(Order::FoldedDescending);
    b.choose_view(ViewChoice::Scope(Scope::Folders));
    b.choose_view(ViewChoice::Matching(Match::Exact));
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,0)[1].bytes(),b"NOW FOLD Z-A");
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,1)[1].bytes(),b"NOW FOLD Z-A");
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,3)[1].bytes(),b"NOW DIRS");
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,4)[1].bytes(),b"NOW MATCH EXACT");
    assert_eq!(sort_mode_fields(&b,ListingStatus::Ready,4)[5].bytes(),b"0 PICKS FIRST IF ANY");
}

#[test]
fn shortlist_batch_preview_is_atomic_with_exact_order_and_undo() {
    let mut b=Browser::new();
    b.refresh(b"f:b\nf:a\nd:docs\n").unwrap();
    assert_eq!(b.toggle_shortlist(),b"SHORTLIST ADDED");
    b.set_scope(Scope::Files);
    let plan=b.shortlist_plan();
    assert_eq!((plan.missing,plan.free),(1,2));
    assert_eq!(plan.additions[0].unwrap().name.as_bytes(),b"a");
    assert_eq!(b.shortlist().2,1);
    assert_eq!(b.apply_shortlist_plan(plan),b"VISIBLE ITEMS ADDED");
    assert_eq!(b.shortlist().2,2);
    assert_eq!(b.undo_shortlist_change(),b"SHORTLIST RESTORED");
    assert_eq!(b.shortlist().2,1);
    assert_eq!(b.shortlist().0[0].unwrap().name.as_bytes(),b"b");
    assert_eq!(b.scope(),Scope::Files);
    assert_eq!(b.selected().unwrap().name.as_bytes(),b"b");
}

#[test]
fn shortlist_batch_refuses_partial_admission_and_stale_proposals() {
    let mut b=Browser::new();
    b.refresh(b"f:a\nf:b\nf:c\nf:d\n").unwrap();
    let full=b.shortlist_plan();
    assert_eq!((full.missing,full.free),(4,3));
    assert_eq!(b.apply_shortlist_plan(full),b"FILTER TO FEWER ITEMS");
    assert_eq!(b.shortlist().2,0);
    b.filter_key(b'a');
    let one=b.shortlist_plan();
    assert_eq!(b.apply_shortlist_plan(full),b"REVIEW CHANGED");
    b.refresh(b"d:a\nf:b\n").unwrap();
    assert_eq!(b.apply_shortlist_plan(one),b"REVIEW CHANGED");
    assert_eq!(b.shortlist().2,0);
    let now=b.shortlist_plan();
    assert_eq!(b.apply_shortlist_plan(now),b"VISIBLE ITEMS ADDED");
    b.refresh(b"f:b\n").unwrap();
    assert!(!b.can_undo_shortlist());
    assert_eq!(b.shortlist().2,0);
}

#[test]
fn shortlist_batch_labels_show_exact_names_capacity_and_no_write() {
    use files_browser_view::shortlist_batch_fields;
    let mut b=Browser::new();
    let status=ListingStatus::refresh(&mut b,b"f:123456789012345\nd:docs\n");
    let view=shortlist_batch_fields(b.shortlist_plan(),status);
    assert_eq!(view[0].bytes(),b"ADD VISIBLE ITEMS?");
    assert_eq!(view[1].bytes(),b"ADD 2 FREE 3");
    assert_eq!(view[2].bytes(),b"FILE 123456789012345");
    assert_eq!(view[3].bytes(),b"DIR docs");
    assert_eq!(view[5].bytes(),b"NO FILES WILL CHANGE");
    assert_eq!(view[6].bytes(),b"ADD ENT         BACK");
    b.refresh(b"f:a\nf:b\nf:c\nf:d\n").unwrap();
    let denied=shortlist_batch_fields(b.shortlist_plan(),status);
    assert_eq!(denied[1].bytes(),b"ADD 4 FREE 3");
    assert_eq!(denied[2].bytes(),b"TOO MANY ITEMS");
    assert_eq!(denied[6].bytes(),b"TAB             BACK");
}

#[test]
fn shortlist_batch_never_replaces_existing_order_or_partially_fills() {
    use files_browser::Order;
    let raw=b"f:c\nf:a\nf:b\nd:docs\n";
    // Every prior subset of up to three names, each scope and ordering.
    for prior in 0u8..16 {
        if prior.count_ones()>3 {continue;}
        for scope in [Scope::All,Scope::Files,Scope::Folders] {
            let mut b=Browser::new();
            b.refresh(raw).unwrap();
            for i in 0..4 {
                if prior & (1<<i)!=0 { b.at_edge(false); b.move_by(i); b.toggle_shortlist(); }
            }
            b.set_scope(scope);
            for order in [Order::Source,Order::NamesAscending,Order::NamesDescending] {
                let mut state=b.clone();
                state.choose_order(order);
                let before=*state.shortlist().0;
                let expected:Vec<_>=state.ordered_matches().0.into_iter().flatten()
                    .filter(|e|!before.contains(&Some(*e))).collect();
                let plan=state.shortlist_plan();
                assert_eq!(plan.missing,expected.len());
                assert_eq!(plan.free,3-before.iter().flatten().count());
                if expected.is_empty()||expected.len()>plan.free{
                    state.apply_shortlist_plan(plan);
                    assert_eq!(*state.shortlist().0,before);
                }else{
                    let cursor=state.shortlist().1;
                    let selection=state.selected();
                    assert_eq!(state.apply_shortlist_plan(plan),b"VISIBLE ITEMS ADDED");
                    let expected:Vec<_>=before.into_iter().flatten().chain(expected).collect();
                    assert_eq!(state.shortlist().0.iter().flatten().copied().collect::<Vec<_>>(),expected);
                    assert_eq!(state.selected(),selection);
                    let empty=state.shortlist_plan();
                    assert_eq!(state.apply_shortlist_plan(empty),b"NOTHING TO ADD");
                    assert_eq!(state.undo_shortlist_change(),b"SHORTLIST RESTORED");
                    assert_eq!(*state.shortlist().0,before);
                    assert_eq!(state.shortlist().1,cursor);
                }
            }
        }
    }
}

#[test]
fn shortlist_pointer_focus_preserves_live_selection_and_recovery() {
    let mut b=Browser::new();
    b.refresh(b"f:alpha\nf:beta\nd:docs\n").unwrap();
    let plan=b.shortlist_plan();
    assert_eq!(b.apply_shortlist_plan(plan),b"VISIBLE ITEMS ADDED");
    let live=b.selected();
    assert!(b.focus_shortlist_row(2));
    assert_eq!(b.focused_shortlist_entry().unwrap().name.as_bytes(),b"docs");
    assert_eq!(b.selected(),live);
    assert!(b.can_undo_shortlist());
    assert!(!b.focus_shortlist_row(3));
    assert!(!b.focus_shortlist_row(usize::MAX));
    assert_eq!(b.shortlist().1,2);
    assert_eq!(b.undo_shortlist_change(),b"SHORTLIST RESTORED");
    assert!(!b.focus_shortlist_row(0));
    assert_eq!(b.selected(),live);
}

#[test]
fn shortlist_pointer_controls_fit_exact_lanes_and_help_preserves_commands() {
    use files_browser_view::{shortlist_fields,shortlist_help_fields};
    let mut b=Browser::new();
    let ready=ListingStatus::refresh(&mut b,b"f:a\nf:b\n");
    let lines=shortlist_fields(&b,ready,b"");
    let footer=lines[6].bytes();
    assert_eq!(&footer[..7],b"A ADD  ");
    assert_eq!(&footer[7..15],b"ENTER GO");
    assert_eq!(&footer[16..],b"BACK");
    let help=shortlist_help_fields();
    assert_eq!(help[0].bytes(),b"FILES SHORTLIST HELP");
    assert_eq!(help[2].bytes(),b"ENTER GO F SHOW");
    assert_eq!(help[3].bytes(),b"P FIRST U REMOVE");
    assert_eq!(help[4].bytes(),b"I RULES Z UNDO");
    assert_eq!(help[5].bytes(),b"G FIRST E LAST R LIST");
    let unavailable=shortlist_fields(&b,ListingStatus::Unavailable,b"");
    assert_eq!(&unavailable[6].bytes()[..7],b"R RETRY");
    assert_eq!(&unavailable[6].bytes()[16..],b"BACK");
}

#[test]
fn bookmark_and_rule_pointer_lanes_admit_only_valid_reviewed_targets() {
    use files_browser_view::{bookmark_fields,entry_rule_fields};
    let mut b=Browser::new();
    let ready=ListingStatus::refresh(&mut b,b"f:readme\nd:docs\n");
    assert_eq!(bookmark_fields(&b,ready,b"")[6].bytes(),b"R LIST          BACK");
    assert!(b.remember());
    assert_eq!(bookmark_fields(&b,ready,b"")[6].bytes(),b"GO ENT F SHOW   BACK");
    b.toggle_shortlist();
    b.set_scope(Scope::Folders);
    let rule=entry_rule_fields(&b,ready,true,b"");
    assert_eq!(rule[2].bytes(),b"SCOPE BLOCKS");
    assert_eq!(rule[5].bytes(),b"P MINIMAL REVEAL");
    assert_eq!(rule[6].bytes(),b"P SHOW R LIST   BACK");
    assert_eq!(entry_rule_fields(&b,ready,false,b"")[6].bytes(),b"P SHOW R LIST   BACK");
    b.refresh(b"d:docs\n").unwrap();
    assert_eq!(bookmark_fields(&b,ready,b"")[6].bytes(),b"R LIST          BACK");
    assert_eq!(entry_rule_fields(&b,ready,true,b"")[6].bytes(),b"R LIST          BACK");
    assert_eq!(entry_rule_fields(&b,ListingStatus::Unavailable,true,b"")[6].bytes(),b"R RETRY         BACK");
}

#[test]
fn shortlist_priority_review_matches_stable_move_for_every_source_and_destination() {
    let mut b=Browser::new();
    b.refresh(b"f:a\nf:b\nd:docs\n").unwrap();
    let append=b.shortlist_plan();
    b.apply_shortlist_plan(append);
    let entries=*b.shortlist().0;
    for from in 0..3{
        for to in 0..3{
            let mut state=b.clone();
            assert!(state.focus_shortlist_row(from));
            let plan=state.order_shortlist_plan().unwrap().with_destination(to);
            let mut expected=entries.to_vec();
            let item=expected.remove(from);
            expected.insert(to,item);
            assert_eq!(plan.proposed().as_slice(),expected);
            assert_eq!(*state.shortlist().0,entries);
            let live=state.selected();
            if from==to {
                assert_eq!(state.apply_shortlist_order(plan),b"NO ORDER CHANGE");
                assert!(state.can_undo_shortlist());
            }else{
                assert_eq!(state.apply_shortlist_order(plan),b"SHORTLIST REORDERED");
                assert_eq!(state.shortlist().0.as_slice(),expected);
                assert_eq!(state.shortlist().1,to);
                assert_eq!(state.undo_shortlist_change(),b"SHORTLIST RESTORED");
                assert_eq!(*state.shortlist().0,entries);
                assert_eq!(state.shortlist().1,from);
            }
            assert_eq!(state.selected(),live);
        }
    }
    let plan=b.order_shortlist_plan().unwrap();
    assert_eq!(plan.step(true).positions(),(0,1));
    assert_eq!(plan.step(false).positions(),(0,2));
    assert_eq!(plan.with_destination(9),plan);
    assert!(b.focus_shortlist_row(1));
    assert_eq!(b.apply_shortlist_order(plan.step(true)),b"REVIEW CHANGED");
    assert_eq!(*b.shortlist().0,entries);
    let stale=b.order_shortlist_plan().unwrap().step(true);
    b.refresh(b"f:a\nf:b\nf:docs\n").unwrap();
    assert_eq!(b.apply_shortlist_order(stale),b"REVIEW CHANGED");
}

#[test]
fn shortlist_order_review_displays_the_complete_proposed_order_before_apply() {
    use files_browser_view::shortlist_order_fields;
    let mut b=Browser::new();
    b.refresh(b"f:123456789012345\nf:b\nd:docs\n").unwrap();
    assert!(b.order_shortlist_plan().is_none());
    b.apply_shortlist_plan(b.shortlist_plan());
    let initial=b.order_shortlist_plan().unwrap();
    assert_eq!(shortlist_order_fields(initial)[6].bytes(),b"       N NEXT   BACK");
    let proposed=initial.with_destination(2);
    let fields=shortlist_order_fields(proposed);
    assert_eq!(fields[0].bytes(),b"SHORTLIST ORDER?");
    assert_eq!(fields[1].bytes(),b"MOVE 1 TO 3");
    assert_eq!(fields[2].bytes(),b"  FILE b");
    assert_eq!(fields[3].bytes(),b"  DIR docs");
    assert_eq!(fields[4].bytes(),b"> FILE 123456789012345");
    assert_eq!(fields[6].bytes(),b"APPLY  N NEXT   BACK");
    assert_eq!(b.shortlist().0[0].unwrap().name.as_bytes(),b"123456789012345");
}

#[test]
fn saved_view_pointer_review_controls_never_claim_empty_or_unavailable_apply() {
    use files_browser_view::{saved_view_fields,saved_view_preview_fields};
    let mut b=Browser::new();
    b.refresh(b"f:a\nf:b\n").unwrap();
    let ready=ListingStatus::Ready;
    assert_eq!(saved_view_fields(&b,ready,b"")[6].bytes(),b"NEXT   P VIEW   BACK");
    assert_eq!(saved_view_preview_fields(&b,ready)[6].bytes(),b"                BACK");
    assert_eq!(b.save_view(),b"VIEW SAVED");
    b.move_view_slot(1);
    assert_eq!(b.views().1,1);
    assert_eq!(saved_view_preview_fields(&b,ready)[2].bytes(),b"EMPTY VIEW SLOT");
    b.move_view_slot(-1);
    assert_eq!(saved_view_preview_fields(&b,ready)[6].bytes(),b"APPLY  I COMP   BACK");
    assert_eq!(saved_view_preview_fields(&b,ListingStatus::Unavailable)[6].bytes(),b"                BACK");
    assert_eq!(b.current_view().query(),b"");
}

#[test]
fn saved_view_pointer_impact_inspection_never_applies_or_opens_rows() {
    use files_browser_view::{saved_view_impact_fields,saved_view_entry_fields};
    let mut b=Browser::new();
    b.refresh(b"f:a\nf:b\nf:bee\n").unwrap();
    b.filter_key(b'a');
    b.save_view();
    b.filter_key(0);
    b.filter_key(b'b');
    let before=b.current_view();
    let ready=ListingStatus::Ready;
    let impact=saved_view_impact_fields(&b,ready);
    assert_eq!(impact[6].bytes(),b"S SHOW H HIDE   BACK");
    let shown=saved_view_entry_fields(&b,ready,true,0);
    assert_eq!(shown[2].bytes(),b"a");
    assert_eq!(shown[6].bytes(),b"PREV   NEXT     BACK");
    let hidden=saved_view_entry_fields(&b,ready,false,1);
    assert_eq!(hidden[2].bytes(),b"bee");
    assert_eq!(saved_view_entry_fields(&b,ListingStatus::Unavailable,true,0)[6].bytes(),b"                BACK");
    assert_eq!(b.current_view().query(),before.query());
    assert_eq!(b.current_view().scope,before.scope);
}

#[test]
fn extension_and_listing_change_pointer_controls_reflect_actual_targets() {
    use files_browser_view::{extension_group_fields,listing_change_fields,listing_change_summary_fields};
    let mut b=Browser::new();
    let ready=ListingStatus::refresh(&mut b,b"f:a.txt\nf:b.log\n");
    assert_eq!(extension_group_fields(&b,ready,0)[6].bytes(),b"SELECT NEXT     BACK");
    assert!(b.filter_extension_group(0));
    assert_eq!(extension_group_fields(&b,ready,1)[6].bytes(),b"FILTER NEXT     BACK");
    assert_eq!(extension_group_fields(&b,ListingStatus::Unavailable,0)[6].bytes(),b"R LIST          BACK");
    assert_eq!(listing_change_fields(&b,ready,0)[6].bytes(),b"R LIST I INFO   BACK");
    b.capture_listing_baseline();
    b.refresh(b"f:a.txt\nf:new.log\n").unwrap();
    assert_eq!(listing_change_fields(&b,ready,0)[6].bytes(),b"PREV   NEXT     BACK");
    assert_eq!(listing_change_summary_fields(&b,ready)[6].bytes(),b"                BACK");
    assert_eq!(listing_change_fields(&b,ready,1)[4].bytes(),b"REMOVED NO TARGET");
}

#[test]
fn reader_history_pointer_focus_does_not_travel_until_explicit_go() {
    use files_browser::reader::{Reader,JumpUnit};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"abcdefghijklmnopqrstuvwxyz",false);
    for digit in [b'2',b'4',b'6',b'8']{
        r.choose_jump(JumpUnit::Byte);r.digit(digit);assert!(r.submit_jump());
    }
    let location=r.location();
    let current=r.tools.visit_position();
    assert_eq!(r.tools.visible_visit(0,2),Some(2));
    assert_eq!(r.tools.visible_visit(3,1),Some(4));
    assert_eq!(r.tools.visible_visit(3,2),None);
    assert_eq!(r.tools.visible_visit(999,0),None);
    assert_eq!(r.location(),location);
    assert_eq!(r.tools.visit_position(),current);
    let view=reader_fields(&r,Page::ReaderTrail(2),None,b" ");
    assert_eq!(view[6].bytes(),b"GO ENT N PAGE   BACK");
    assert!(r.select_visit(2));
    assert_eq!(r.location(),4);
}

#[test]
fn compare_and_inspector_pointer_focus_are_scoped_to_visible_captured_rows() {
    use files_browser::reader::{Reader,compare::Filter};
    let mut r=Reader::new();r.load(b"abc",false);
    r.with_comparison(|model,bytes,clipped|assert!(model.capture(bytes,clipped,false)));
    r.load(b"aXcd",true);
    r.with_comparison(|model,bytes,_|{
        model.set_filter(Filter::Differences,bytes);
        assert!(model.focus_visible_row(bytes,1));
        assert_eq!(model.selected,3);
        assert!(!model.focus_visible_row(bytes,2));
        assert_eq!(model.selected,3);
    });
    let location=r.location();
    let visits=r.tools.visit_position();
    r.with_inspector(|model,bytes|{
        let expected=model.page(bytes).0[1].unwrap().value;
        assert!(model.focus_visible_row(bytes,1));
        assert_eq!(model.selected,expected);
        assert!(!model.focus_visible_row(bytes,3));
    });
    assert_eq!(r.location(),location);
    assert_eq!(r.tools.visit_position(),visits);
    assert_eq!(r.bytes(),b"aXcd");
}

#[test]
fn inspector_pointer_lanes_show_exact_span_and_read_only_mark_confirmation() {
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"aa b",false);
    r.with_inspector(|m,b|m.reconcile(b));
    let ready=reader_fields(&r,Page::ReaderInspect,None,b" ");
    assert_eq!(ready[6].bytes(),b"I INFO C TOTAL  BACK");
    let detail=reader_fields(&r,Page::ReaderInspectDetail,None,b" ");
    assert_eq!(detail[5].bytes(),b"SPAN 0 TO 3");
    assert_eq!(detail[6].bytes(),b"O ALL  N NEAR   BACK");
    let before=r.location();
    assert_eq!(reader_fields(&r,Page::ReaderInspectOccurrences,None,b" ")[6].bytes(),b"GO ENT M MARK   BACK");
    assert_eq!(reader_fields(&r,Page::ReaderInspectMark,None,b" ")[6].bytes(),b"MARK   R RUN    BACK");
    assert_eq!(r.location(),before);assert!(r.selected_range().is_empty());
    assert!(r.mark_current_occurrence());
    assert_eq!(r.selected_range(),b"a");
}

#[test]
fn inspector_class_menu_maps_every_visible_pointer_row_to_exact_class() {
    use files_browser::reader::{Reader,inspect::Class};
    use files_browser_view::{byte_class_choices,reader_fields,Page};
    let mut r=Reader::new();r.load(b"a1 !\0",false);
    let mut applied=Vec::new();
    for (second,page) in [(false,Page::ReaderInspectFilter),(true,Page::ReaderInspectFilterMore)] {
        let choices=byte_class_choices(second);
        for (slot,(_,class,label)) in choices.into_iter().enumerate(){
            r.with_inspector(|m,b|{m.class=class;m.reconcile(b);});
            let rows=reader_fields(&r,page,None,b" ");
            assert!(rows[slot+2].bytes().starts_with(b"> "));
            assert_eq!(&rows[slot+2].bytes()[2..],label);
            assert_eq!(rows[6].bytes(),b"NEXT            BACK");
            applied.push(class);
        }
    }
    assert_eq!(applied,[Class::All,Class::Letter,Class::Digit,Class::Whitespace,Class::Punctuation,Class::Binary]);
    assert_eq!(r.bytes(),b"a1 !\0");
    assert_eq!(r.location(),0);
}

#[test]
fn direct_reader_search_rule_choices_preserve_query_scope_and_existing_match_on_noop(){
    use files_browser::reader::{Reader,MatchRule};
    use files_browser_view::{reader_fields,Page,search_choices,SearchChoice};
    let mut r=Reader::new();r.load(b"alpha Alpha alphabet alpha",false);
    r.begin_query();for &k in b"alpha"{r.query_key(k);}r.finish_query();
    assert!(r.seek_match(false));
    let hit=r.hit();
    r.choose_case(false);
    assert_eq!(r.hit(),hit);
    for (second,page) in [(0,Page::ReaderSearchRules(0)),(1,Page::ReaderSearchRules(1)),(2,Page::ReaderSearchRules(2))]{
        for (slot,(choice,label)) in search_choices(second).into_iter().enumerate(){
            match choice{SearchChoice::Rule(rule)=>r.change_rule(rule),SearchChoice::Case(exact)=>r.choose_case(exact)}
            let rows=reader_fields(&r,page,None,b" ");
            assert_eq!(&rows[slot+2].bytes()[2..],label);
            assert!(rows[slot+2].bytes().starts_with(b"> "));
            assert_eq!(r.query(),b"alpha");
        }
    }
    assert!(r.tools.rule==MatchRule::LineEnd);
    assert!(r.tools.exact_case);
    assert_eq!(r.bytes(),b"alpha Alpha alphabet alpha");
}

#[test]
fn captured_crc32_matches_reference_vectors_and_reversed_ranges_without_reads(){
    use files_browser::reader::{Reader,JumpUnit};
    let mut r=Reader::new();
    assert_eq!(r.capture_checksum(false).unwrap().crc32,0);
    r.load(b"123456789",false);
    assert_eq!(r.capture_checksum(false).unwrap().crc32,0xcbf4_3926);
    assert!(r.capture_checksum(true).is_none());
    r.load(b"abcdefghijklmnopqrstuvwxyz",false);
    assert_eq!(r.capture_checksum(false).unwrap().crc32,0x4c27_50bd);
    r.choose_jump(JumpUnit::Byte);r.digit(b'2');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'1');assert!(r.submit_jump());assert!(r.mark_range(true));
    let before=(r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end);
    let range=r.capture_checksum(true).unwrap();
    assert_eq!((range.start,range.len,range.crc32,range.clipped),(1,2,0xc2a9_2b38,false));
    assert_eq!((r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end),before);
    let bytes:Vec<_>=(0..128u8).collect();
    r.load(&bytes,false);
    assert_eq!(r.capture_checksum(false).unwrap().crc32,0x2465_0d57);
    r.load(&[b'a';129],false);
    let clipped=r.capture_checksum(false).unwrap();
    assert_eq!((clipped.len,clipped.crc32,clipped.clipped),(128,0xf12b_368c,true));
    assert!(r.capture_checksum(true).is_none());
}

#[test]
fn crc32_native_view_labels_bounds_clipping_and_unavailable_ranges_truthfully(){
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(&[b'a';129],false);
    let view=reader_fields(&r,Page::ReaderChecksum{range:false,from_range:false},None,b" ");
    assert_eq!(view[0].bytes(),b"CAPTURE CRC32");
    assert_eq!(view[1].bytes(),b"CAPTURE 128 BYTES");
    assert_eq!(view[2].bytes(),b"CRC32 F12B368C");
    assert_eq!(view[3].bytes(),b"SPAN 0 TO 127");
    assert_eq!(view[4].bytes(),b"FIRST 128 ONLY");
    assert_eq!(view[5].bytes(),b"NOT CRYPTOGRAPHIC");
    let range=reader_fields(&r,Page::ReaderChecksum{range:true,from_range:true},None,b" ");
    assert_eq!(range[1].bytes(),b"SET BOTH RANGE ENDS");
    assert_eq!(range[2].bytes(),b" ");
    assert_eq!(range[5].bytes(),b"NO CRC UNTIL MARKED");
}

#[test]
fn exact_range_pages_cover_every_selected_byte_once_without_moving_reader(){
    use files_browser::reader::{Reader,RangeEncoding,RangeSource,JumpUnit};
    let bytes:Vec<_>=(0..128u8).collect();
    let mut r=Reader::new();r.load(&bytes,false);
    assert!(r.range_window(RangeEncoding::Hex,0).is_none());
    for (start,end) in [(0,0),(1,22),(127,127),(0,127),(97,13)]{
        for (offset,mark_end) in [(start,false),(end,true)]{
            r.choose_jump(JumpUnit::Byte);
            for digit in offset.to_string().bytes(){r.digit(digit);}
            assert!(r.submit_jump());assert!(r.mark_range(mark_end));
        }
        let before=(r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end);
        let expected=&bytes[start.min(end)..=start.max(end)];
        for encoding in [RangeEncoding::Hex,RangeEncoding::Decimal]{
            let pages=r.range_window(encoding,0).unwrap().pages;
            let mut actual=Vec::new();
            for page in 0..pages{
                let window=r.range_window(encoding,page).unwrap();
                assert_eq!(window.page,page);
                for span in window.rows.into_iter().flatten(){
                    assert!(span.range().len()<=encoding.row_bytes());
                    actual.extend_from_slice(&r.bytes()[span.range()]);
                }
            }
            assert_eq!(actual,expected);
            assert_eq!(r.range_window(encoding,usize::MAX).unwrap().page,pages-1);
        }
        assert_eq!((r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end),before);
    }
}

#[test]
fn native_range_view_shows_exact_absolute_offsets_in_hex_and_decimal(){
    use files_browser::reader::{Reader,RangeEncoding,RangeSource,JumpUnit};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"abcdefghijklmnopqrstuvwxyz",false);
    let empty=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Marked),None,b" ");
    assert_eq!(empty[1].bytes(),b"SET BOTH RANGE ENDS");
    assert_eq!(empty[6].bytes(),b"                BACK");
    r.choose_jump(JumpUnit::Byte);r.digit(b'1');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'2');r.digit(b'2');assert!(r.submit_jump());assert!(r.mark_range(true));
    let hex=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Marked),None,b" ");
    assert_eq!(hex[1].bytes(),b"PAGE 1/2");
    assert_eq!(hex[2].bytes(),b"1: 62 63 64 65 66 67");
    let last=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,1,RangeSource::Marked),None,b" ");
    assert_eq!(last[2].bytes(),b"19: 74 75 76 77");
    assert_eq!(last[3].bytes(),b" ");
    let decimal=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Decimal,0,RangeSource::Marked),None,b" ");
    assert_eq!(decimal[2].bytes(),b"1: 98 99 100 101");
    assert_eq!(decimal[6].bytes(),b"X MODE N NEXT   BACK");
    assert_eq!(r.location(),22);
}

#[test]
fn comparison_crc_retains_baseline_extent_and_exact_bytes_through_replace_undo(){
    use files_browser::reader::Reader;
    let mut r=Reader::new();r.load(&[b'a';129],false);
    assert!(r.comparison.baseline_checksum().is_none());
    r.with_comparison(|m,b,c|assert!(m.capture(b,c,false)));
    let old=r.comparison.baseline_checksum().unwrap();
    assert_eq!((old.len,old.crc32,old.clipped),(128,0xf12b_368c,true));
    r.load(b"123456789",true);
    let current=r.capture_checksum(false).unwrap();
    assert_eq!((current.len,current.crc32,current.clipped),(9,0xcbf4_3926,false));
    assert_eq!(r.comparison.baseline_checksum(),Some(old));
    r.with_comparison(|m,b,c|assert!(m.capture(b,c,true)));
    assert_eq!(r.comparison.baseline_checksum(),Some(current));
    assert!(r.comparison.can_restore());
    r.with_comparison(|m,b,_|assert!(m.restore(b)));
    assert_eq!(r.comparison.baseline_checksum(),Some(old));
    assert_eq!(r.capture_checksum(false),Some(current));
    assert!(!r.comparison.can_restore());
}

#[test]
fn comparison_crc_native_view_names_old_and_new_limits_without_claiming_equality(){
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(&[b'a';129],false);
    let empty=reader_fields(&r,Page::ReaderCompareChecksum,None,b" ");
    assert_eq!(empty[2].bytes(),b"OLD CRC NONE");
    assert_eq!(empty[3].bytes(),b"NEW CRC F12B368C");
    assert_eq!(empty[4].bytes(),b"NEW FIRST 128 ONLY");
    r.with_comparison(|m,b,c|assert!(m.capture(b,c,false)));
    r.load(b"123456789",true);
    let view=reader_fields(&r,Page::ReaderCompareChecksum,None,b" ");
    assert_eq!(view[1].bytes(),b"OLD 128 NEW 9");
    assert_eq!(view[2].bytes(),b"OLD CRC F12B368C");
    assert_eq!(view[3].bytes(),b"NEW CRC CBF43926");
    assert_eq!(view[4].bytes(),b"OLD FIRST 128 ONLY");
    assert_eq!(view[5].bytes(),b"NOT PROOF OF EQUALITY");
}

#[test]
fn native_logical_line_views_distinguish_wrapping_endings_and_exact_jumps(){
    use files_browser::reader::{Reader,Mode};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();
    let bytes=b"abcdefghijklmnopqrstuvwxyz\r\n\nlast\tline";
    r.load(bytes,false);
    r.move_by(1);assert_eq!(r.location(),20);
    let before=(r.location(),r.tools.visit_position(),r.mode());
    let summary=reader_fields(&r,Page::ReaderLines,None,b" ");
    assert_eq!(summary.map(|f|f.bytes().to_vec()),[
        b"READER TEXT LINES".to_vec(),b"LINES 3 ROWS 4".to_vec(),b"LF 1 CRLF 1".to_vec(),
        b"EMPTY 1 TABS 1".to_vec(),b"LONGEST 26B F FILTER".to_vec(),b"CAPTURE COMPLETE".to_vec(),
        b"L LIST G LONG   BACK".to_vec(),
    ]);
    assert_eq!(r.logical_line_at_location(),0);
    let list=reader_fields(&r,Page::ReaderLineList(2,files_browser::reader::lines::LineFilter::All),None,b" ");
    assert_eq!(list[1].bytes(),b"LINE 3/3 BYTE/LEN");assert_eq!(list[2].bytes(),b"  1:0/26 CRLF");
    assert_eq!(list[3].bytes(),b"  2:28/0 LF");assert_eq!(list[4].bytes(),b"> 3:29/9 EOF");
    assert_eq!((r.location(),r.tools.visit_position(),r.mode()),before);
    assert!(!r.jump_logical_line(3));assert_eq!((r.location(),r.tools.visit_position(),r.mode()),before);
    assert!(r.jump_logical_line(2));assert_eq!(r.location(),29);assert_eq!(r.mode(),Mode::Text);
    assert_eq!(r.tools.visit_position(),(2,2));assert!(r.travel(false));assert_eq!(r.location(),20);
    assert!(r.toggle_mode());assert_eq!(r.mode(),Mode::Hex);assert_eq!(r.logical_line_at_location(),0);
    assert_eq!(reader_fields(&r,Page::ReaderLines,None,b" ").map(|f|f.bytes().to_vec()),summary.map(|f|f.bytes().to_vec()));
    assert!(r.jump_logical_line(1));assert_eq!(r.location(),28);assert_eq!(r.mode(),Mode::Hex);
    assert_eq!(r.bytes(),bytes);
}

#[test]
fn logical_line_views_are_bounded_read_only_on_empty_binary_and_clipped_snapshots(){
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(&[b'x';129],false);
    let view=reader_fields(&r,Page::ReaderLines,None,b" ");
    assert_eq!(view[1].bytes(),b"LINES 1 ROWS 7");assert_eq!(view[4].bytes(),b"LONGEST 128B F FILTER");
    assert_eq!(view[5].bytes(),b"CLIPPED TAIL PARTIAL");
    let list=reader_fields(&r,Page::ReaderLineList(0,files_browser::reader::lines::LineFilter::All),None,b" ");assert_eq!(list[2].bytes(),b"> 1:0/128 TAIL");
    r.load(&[b'\n';129],false);
    let view=reader_fields(&r,Page::ReaderLines,None,b" ");assert_eq!(view[1].bytes(),b"LINES 128 ROWS 128");assert_eq!(view[5].bytes(),b"CAPTURE CLIPPED");
    let last=reader_fields(&r,Page::ReaderLineList(127,files_browser::reader::lines::LineFilter::All),None,b" ");assert_eq!(last[1].bytes(),b"LINE 128/128 BYTE/LEN");assert_eq!(last[3].bytes(),b"> 128:127/0 LF");
    let mut partial=[b'x';129];partial[127]=b'\r';partial[128]=b'\n';r.load(&partial,false);
    let view=reader_fields(&r,Page::ReaderLines,None,b" ");assert_eq!(view[2].bytes(),b"LF 0 CRLF 0");assert_eq!(view[4].bytes(),b"LONGEST 127B F FILTER");assert_eq!(view[5].bytes(),b"CLIPPED TAIL PARTIAL");
    for bytes in [b"".as_slice(),b"\x00\x01"]{
        r.load(bytes,false);let view=reader_fields(&r,Page::ReaderLines,None,b" ");
        assert_eq!(view[6].bytes(),b"                BACK");
        let list=reader_fields(&r,Page::ReaderLineList(0,files_browser::reader::lines::LineFilter::All),None,b" ");assert_eq!(list[2].bytes(),b"NO LINE SELECTED");
        assert!(!r.jump_logical_line(0));
    }
}

#[test]
fn line_content_range_review_marks_only_exact_valid_bytes_and_preserves_old_selection(){
    use files_browser::reader::{Reader,JumpUnit};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();let bytes=b"first\r\n\nsecond\nthird";
    r.load(bytes,false);
    r.choose_jump(JumpUnit::Byte);r.digit(b'1');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'2');assert!(r.submit_jump());assert!(r.mark_range(true));
    let before=(r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end);
    let review=reader_fields(&r,Page::ReaderLineRange(2,files_browser::reader::lines::LineFilter::All),None,b" ");
    assert_eq!(review[0].bytes(),b"MARK LINE CONTENT");
    assert_eq!(review[2].bytes(),b"OLD START 1");assert_eq!(review[3].bytes(),b"OLD END 2");
    assert_eq!(review[4].bytes(),b"NEW 8 TO 13");assert_eq!(review[5].bytes(),b"LINE CONTENT ONLY");
    assert_eq!((r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end),before);
    let empty=reader_fields(&r,Page::ReaderLineRange(1,files_browser::reader::lines::LineFilter::All),None,b" ");
    assert_eq!(empty[1].bytes(),b"NO CONTENT TO MARK");assert_eq!(empty[6].bytes(),b"                CANCEL");
    assert!(!r.mark_logical_line(1));assert!(!r.mark_logical_line(4));
    assert_eq!((r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end),before);
    assert!(r.mark_logical_line(2));assert_eq!(r.selected_range(),b"second");assert_eq!(r.location(),8);
    assert_eq!(r.bytes(),bytes);assert!(r.travel(false));assert_eq!(r.location(),2);
    assert!(r.mark_logical_line(0));assert_eq!(r.selected_range(),b"first");
    let mut clipped=[b'x';129];clipped[127]=b'\r';clipped[128]=b'\n';
    r.load(&clipped,false);
    let view=reader_fields(&r,Page::ReaderLineRange(0,files_browser::reader::lines::LineFilter::All),None,b" ");
    assert_eq!(view[4].bytes(),b"NEW 0 TO 126");assert_eq!(view[5].bytes(),b"CAPTURED PREFIX ONLY");
    assert!(r.mark_logical_line(0));assert_eq!(r.selected_range(),&[b'x';127]);
    assert_eq!(r.bytes().len(),128);
}

#[test]
fn reader_go_to_logical_line_is_distinct_from_wrapped_rows_and_rejects_truncated_digits(){
    use files_browser::reader::{Reader,JumpUnit,Mode};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"abcdefghijklmnopqrstuvwxyz\r\n\nlast",false);
    r.choose_jump(JumpUnit::Row);r.digit(b'2');assert_eq!(r.jump_target(),Some(20));
    r.choose_jump(JumpUnit::Line);for key in b"0020"{r.digit(*key);}
    let before=(r.location(),r.tools.visit_position());
    assert!(r.tools.jump_invalid);assert_eq!(r.jump_target(),None);assert!(!r.submit_jump());
    assert_eq!(reader_fields(&r,Page::ReaderJump,None,b"TARGET OUT OF RANGE")[5].bytes(),b"3 DIGITS MAX BS FIX");
    r.digit(b'1');assert_eq!(&r.tools.jump[..r.tools.jump_len],b"002");
    r.digit(8);assert_eq!(r.jump_target(),Some(28));assert_eq!(reader_fields(&r,Page::ReaderJump,None,b" ")[1].bytes(),b"LINE > 002");
    assert_eq!((r.location(),r.tools.visit_position()),before);
    assert!(r.submit_jump());assert_eq!(r.location(),28);
    assert!(r.toggle_mode());assert_eq!(r.mode(),Mode::Hex);
    r.choose_jump(JumpUnit::Line);r.digit(b'3');assert_eq!(r.jump_target(),Some(29));assert!(r.submit_jump());assert_eq!(r.location(),29);
    for unit in [JumpUnit::Byte,JumpUnit::Row,JumpUnit::Percent,JumpUnit::Line]{
        r.choose_jump(unit);for key in b"0010"{r.digit(*key);}assert!(!r.submit_jump());assert_eq!(r.location(),29);
        r.digit(127);assert!(r.jump_target().is_some());
        r.choose_jump(unit);assert!(!r.tools.jump_invalid);assert_eq!(r.jump_target(),None);
    }
    r.load(&[b'\n';129],false);r.choose_jump(JumpUnit::Line);for key in b"128"{r.digit(*key);}
    assert_eq!(r.jump_target(),Some(127));assert!(r.submit_jump());
    r.choose_jump(JumpUnit::Line);r.digit(b'0');assert!(!r.submit_jump());
    r.load(b"\0abc",false);r.choose_jump(JumpUnit::Line);r.digit(b'1');
    assert!(!r.submit_jump());assert_eq!(r.location(),0);
}

#[test]
fn longest_line_preview_selects_first_tie_and_nearest_uses_real_read_location(){
    use files_browser::reader::{Reader,JumpUnit};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"aa\nlongest\r\nlongest\nlast",false);
    let summary=r.line_summary().unwrap();assert_eq!(summary.longest,7);assert_eq!(summary.longest_index,Some(1));
    r.choose_jump(JumpUnit::Byte);for key in b"20"{r.digit(*key);}assert!(r.submit_jump());
    let before=(r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end);
    assert_eq!(r.logical_line_at_location(),3);
    let longest=reader_fields(&r,Page::ReaderLineList(summary.longest_index.unwrap(),files_browser::reader::lines::LineFilter::All),None,b" ");
    assert_eq!(longest[1].bytes(),b"LINE 2/4 BYTE/LEN");assert_eq!(longest[3].bytes(),b"> 2:3/7 CRLF");
    let nearest=reader_fields(&r,Page::ReaderLineList(r.logical_line_at_location(),files_browser::reader::lines::LineFilter::All),None,b" ");
    assert_eq!(nearest[1].bytes(),b"LINE 4/4 BYTE/LEN");
    assert_eq!((r.location(),r.tools.visit_position(),r.tools.anchor,r.tools.end),before);
    r.load(b"\n\r\n",false);assert_eq!(r.line_summary().unwrap().longest_index,Some(0));
    r.load(b"",false);assert_eq!(r.line_summary().unwrap().longest_index,None);
    r.load(b"\0",false);assert!(r.line_summary().is_none());
}

#[test]
fn streamed_reader_navigation_matches_independent_full_row_table_at_every_offset(){
    use files_browser::reader::{Reader,Mode,JumpUnit,Span};
    fn legacy(bytes:&[u8],hex:bool)->Vec<Span>{
        if hex{return (0..bytes.len()).step_by(4).map(|start|Span{start:start as u8,end:(start+4).min(bytes.len())as u8}).collect();}
        let mut out=Vec::new();let mut line=0;
        while line<bytes.len(){
            let end=bytes[line..].iter().position(|&b|b==b'\n').map_or(bytes.len(),|n|line+n);
            let content_end=if end>line&&bytes[end-1]==b'\r'{end-1}else{end};
            if line==content_end{out.push(Span{start:line as u8,end:line as u8});}
            else{for start in (line..content_end).step_by(20){out.push(Span{start:start as u8,end:(start+20).min(content_end)as u8});}}
            line=end+1;
        }
        out
    }
    for size in 0..=129{
        for kind in 0..4{
            let bytes:Vec<_>=(0..size).map(|i|match kind{
                0=>b'x',1=>b'\n',2=>if i%2==0{b'\r'}else{b'\n'},_=>if i%21==20{b'\n'}else{b'\t'},
            }).collect();
            let mut r=Reader::new();r.load(&bytes,false);
            for hex in [false,true]{
                if !hex&&!r.text_available(){continue;}
                if (r.mode()==Mode::Hex)!=hex{assert!(r.toggle_mode());}
                let expected=legacy(r.bytes(),hex);let (rows,count)=r.spans();
                assert_eq!(&rows[..count],expected);
                r.jump_edge(true);assert_eq!(r.selected(),expected.len().saturating_sub(1));
                for offset in 0..r.bytes().len(){
                    r.choose_jump(JumpUnit::Byte);for k in offset.to_string().bytes(){r.digit(k);}assert!(r.submit_jump());
                    let rank=expected.iter().rposition(|s|s.start()<=offset).unwrap_or(0);
                    assert_eq!(r.selected(),rank);assert_eq!(r.selected_offset(),expected[rank].start());assert_eq!(r.location(),offset);
                    r.set_page_scope(true);let start=rank/3*3;let end=(start+3).min(expected.len())-1;let (visible,total)=r.visible_rows();
                    assert_eq!(total,expected.len());
                    assert_eq!(&visible[..end-start+1],&expected[start..=end]);
                    assert!(visible[end-start+1..].iter().all(|span|*span==Span::default()));
                    assert_eq!(r.tools.page_scope,Some(Span{start:expected[start].start,end:expected[end].end}));
                }
                for (rank,row) in expected.iter().enumerate(){
                    r.choose_jump(JumpUnit::Row);for k in (rank+1).to_string().bytes(){r.digit(k);}
                    assert_eq!(r.jump_target(),Some(row.start()));
                }
            }
        }
    }
}

#[test]
fn reader_query_overflow_never_applies_a_truncated_prefix_and_up_restores_exact_prior_search(){
    use files_browser::reader::Reader;
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"abc abc abcdefghijkl",false);
    r.begin_query();for key in b"abc"{r.query_key(*key);}assert!(r.finish_query());
    assert!(r.seek_match(false));let old=(r.query().to_vec(),r.hit(),r.location(),r.tools.visit_position());
    r.begin_query();for key in b"defghijklX"{r.query_key(*key);}
    assert_eq!(r.query(),b"abcdefghijkl");assert!(r.query_invalid());assert_eq!(r.matches(),0);assert_eq!(r.scope_match_counts(),(0,0));
    assert!(!r.finish_query());assert!(r.editing());
    let view=reader_fields(&r,Page::Reader,None,b" ");assert_eq!(view[0].bytes(),b"READER TEXT     BS FIX");
    assert_eq!(view[6].bytes(),b"MAX 12 BS FIX UP BACK");
    r.query_key(b'Y');assert_eq!(r.query(),b"abcdefghijkl");
    r.cancel_query();assert!(!r.editing());assert!(!r.query_invalid());
    assert_eq!((r.query().to_vec(),r.hit(),r.location(),r.tools.visit_position()),old);
    r.begin_query();for key in b"defghijklX"{r.query_key(*key);}
    r.query_key(8);assert_eq!(r.query(),b"abcdefghijkl");assert!(!r.query_invalid());
    assert!(r.finish_query());assert_eq!(r.matches(),1);
    r.begin_query();r.query_key(8);r.cancel_query();assert_eq!(r.query(),b"abcdefghijkl");
    r.begin_query();r.query_key(b'X');assert!(r.query_invalid());
    r.load(b"new",true);assert!(!r.editing());assert!(!r.query_invalid());assert_eq!(r.query(),b"abcdefghijkl");
}

#[test]
fn logical_line_search_modes_match_complete_separators_and_never_claim_clipped_line_ends(){
    use files_browser::reader::{Reader,MatchRule};
    let mut r=Reader::new();r.load(b"cat\r\ncatfish\nfishcat\nCAT\ncat",false);
    r.begin_query();for k in b"cat"{r.query_key(*k);}r.finish_query();
    for (rule,offsets) in [(MatchRule::WholeLine,vec![0,21,25]),(MatchRule::LineStart,vec![0,5,21,25]),(MatchRule::LineEnd,vec![0,17,21,25])]{
        r.change_rule(rule);assert_eq!((0..r.matches()).map(|rank|r.match_offset(rank).unwrap()).collect::<Vec<_>>(),offsets);
    }
    r.choose_case(true);r.change_rule(MatchRule::WholeLine);assert_eq!(r.matches(),2);
    let mut clipped=[b'x';129];clipped[124]=b'\n';clipped[125]=b'c';clipped[126]=b'a';clipped[127]=b't';
    r.load(&clipped,true);assert_eq!(r.matches(),0);
    r.change_rule(MatchRule::LineStart);assert_eq!(r.match_offset(0),Some(125));
    r.change_rule(MatchRule::LineEnd);assert_eq!(r.matches(),0);
    let mut split=[b'x';129];split[123]=b'\n';split[124]=b'c';split[125]=b'a';split[126]=b't';split[127]=b'\r';split[128]=b'\n';
    r.load(&split,true);r.change_rule(MatchRule::WholeLine);assert_eq!(r.matches(),0);
    r.load(b"cat\0cat",true);r.change_rule(MatchRule::LineStart);assert_eq!(r.matches(),0);
}

#[test]
fn scoped_byte_runs_match_independent_groups_and_preserve_read_only_state() {
    use files_browser::reader::{Reader, JumpUnit, inspect::{Inspector, Class, Scope}};
    // Independent grouping oracle across every occurrence and every subspan,
    // including both boundaries cut through a repeated captured byte run.
    for pattern in [b"aaabaaa".as_slice(), b"\0\0a\0\0\0b", b"abcdefg", b"aaaaaaa"] {
        for first in 0..pattern.len() {
            for end in first+1..=pattern.len() {
                let span=&pattern[first..end];
                for value in [b'a',b'b',0,b'z'] {
                    let mut i=Inspector::new();i.selected=value;
                    let groups:Vec<(usize,usize)>=span.chunk_by(|a,b|a==b).scan(0,|start,group|{
                        let left=*start;*start+=group.len();
                        Some((group[0],left,*start-1))
                    }).filter_map(|(b,left,right)|(b==value).then_some((left,right))).collect();
                    let expected:Vec<_>=groups.iter().flat_map(|&(l,r)|(l..=r).map(move |_|(l,r))).collect();
                    if expected.is_empty(){assert_eq!(i.current_run(span),None);}
                    for (rank,run) in expected.into_iter().enumerate(){
                        assert_eq!(i.current_run(span),Some(run),"{:?}",(first,end,rank,value));
                        i.step_occurrence(span,1);
                    }
                }
            }
        }
    }
    let mut r=Reader::new();r.load(b"xaaabaaay",true);
    // Mark an initial range whose boundaries split both runs.
    r.choose_jump(JumpUnit::Byte);r.digit(b'2');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'6');assert!(r.submit_jump());assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));r.inspector.selected=b'a';r.inspector.begin_occurrences();
    let location=r.location();let travel=r.tools.visit_position();
    let bytes=r.bytes().to_vec();let range=r.selected_range().to_vec();
    assert_eq!(r.current_occurrence_run(),Some((2,3)));
    r.with_inspector(|i,b|i.step_occurrence(b,3));
    assert_eq!(r.current_occurrence_run(),Some((5,6)));
    assert_eq!(r.location(),location);assert_eq!(r.tools.visit_position(),travel);
    assert_eq!(r.selected_range(),range);assert_eq!(r.bytes(),bytes);
    use files_browser_view::{reader_fields,Page};
    let run=reader_fields(&r,Page::ReaderInspectRun,None,b" ");
    for (row,expected) in [(0,b"MARK RANGE EDGE RUN".as_slice()),(1,b"BYTE 61 AT 6"),(2,b"OLD START 2"),(3,b"OLD END 6"),(4,b"NEW 5 TO 6"),(5,b"2B UP/DN NO WRITE"),(6,b"MARK   B BYTE   BACK")] {
        assert_eq!(run[row].bytes(),expected);
    }
    let single=reader_fields(&r,Page::ReaderInspectMark,None,b" ");
    assert_eq!(single[4].bytes(),b"NEW 6 TO 6");assert_eq!(single[6].bytes(),b"MARK   R RUN    BACK");
    assert_eq!(r.location(),location);assert_eq!(r.tools.visit_position(),travel);
    assert_eq!(r.selected_range(),range);
    assert!(r.mark_current_occurrence_run());assert_eq!(r.location(),5);
    assert_eq!((r.tools.anchor,r.tools.end),(Some(5),Some(6)));assert_eq!(r.selected_range(),b"aa");
    r.inspector.class=Class::Digit;let old=r.tools.visit_position();
    assert_eq!(r.current_occurrence_run(),None);assert!(!r.mark_current_occurrence_run());
    assert_eq!(r.selected_range(),b"aa");assert_eq!(r.tools.visit_position(),old);assert_eq!(r.bytes(),bytes);
}

#[test]
fn byte_run_preview_skips_duplicate_occurrences_and_clamps_at_scope_edges() {
    use files_browser::reader::{Reader,inspect::{Inspector,Class,Scope},JumpUnit};
    let span=b"aaabaacaa";
    let mut i=Inspector::new();i.selected=b'a';i.step_occurrence(span,1);
    assert_eq!(i.current_run(span),Some((0,2)));
    assert!(!i.step_run(span,false));assert_eq!(i.current_occurrence(span),Some((2,7,1)));
    assert!(i.step_run(span,true));assert_eq!(i.current_run(span),Some((4,5)));
    assert_eq!(i.current_occurrence(span),Some((4,7,4)));
    assert!(i.step_run(span,true));assert_eq!(i.current_run(span),Some((7,8)));
    assert!(!i.step_run(span,true));assert_eq!(i.current_occurrence(span),Some((6,7,7)));
    assert!(i.step_run(span,false));assert_eq!(i.current_occurrence(span),Some((4,7,4)));
    assert!(i.step_run(span,false));assert_eq!(i.current_occurrence(span),Some((1,7,0)));
    assert!(!i.step_run(span,false));i.class=Class::Digit;assert!(!i.step_run(span,true));
    let mut r=Reader::new();r.load(span,false);
    r.choose_jump(JumpUnit::Byte);r.digit(b'1');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'7');assert!(r.submit_jump());assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));r.inspector.selected=b'a';r.inspector.begin_occurrences();
    let range=r.selected_range().to_vec();let location=r.location();let history=r.tools.visit_position();
    assert_eq!(r.current_occurrence_run(),Some((1,2)));
    assert!(r.with_inspector(|m,b|m.step_run(b,true)));assert_eq!(r.current_occurrence_run(),Some((4,5)));
    assert!(r.with_inspector(|m,b|m.step_run(b,true)));assert_eq!(r.current_occurrence_run(),Some((7,7)));
    assert!(!r.with_inspector(|m,b|m.step_run(b,true)));
    assert_eq!(r.selected_range(),range);assert_eq!(r.location(),location);assert_eq!(r.tools.visit_position(),history);
    assert!(r.with_inspector(|m,b|m.step_run(b,false)));assert_eq!(r.current_occurrence_run(),Some((4,5)));
    assert!(r.mark_current_occurrence_run());assert_eq!(r.selected_range(),b"aa");assert_eq!(r.location(),4);
}

#[test]
fn byte_run_heading_distinguishes_scope_boundary_and_unknown_capture_tail() {
    use files_browser::reader::{Reader,JumpUnit,inspect::Scope};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(&[b'a';129],false);
    r.inspector.selected=b'a';r.inspector.begin_occurrences();
    assert_eq!(r.current_occurrence_run(),Some((0,127)));
    assert_eq!(r.occurrence_run_boundary(0,127),(false,true));
    assert_eq!(reader_fields(&r,Page::ReaderInspectRun,None,b" ")[0].bytes(),b"MARK CAP LIMIT RUN");
    assert!(r.set_inspection_scope(Scope::Page));let (first,last)=r.current_occurrence_run().unwrap();
    assert_eq!(r.occurrence_run_boundary(first,last),(true,false));
    assert_eq!(reader_fields(&r,Page::ReaderInspectRun,None,b" ")[0].bytes(),b"MARK PAGE EDGE RUN");
    r.choose_jump(JumpUnit::Byte);r.digit(b'1');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);for &key in b"127"{r.digit(key);}assert!(r.submit_jump());assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));r.inspector.begin_occurrences();
    assert_eq!(r.current_occurrence_run(),Some((1,127)));
    assert_eq!(r.occurrence_run_boundary(1,127),(true,true));
    assert_eq!(reader_fields(&r,Page::ReaderInspectRun,None,b" ")[0].bytes(),b"MARK EDGE+CAP RUN");
    r.load(b"xaaabay",false);r.choose_jump(JumpUnit::Byte);r.digit(b'2');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'5');assert!(r.submit_jump());assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));r.inspector.selected=b'a';r.inspector.begin_occurrences();
    assert_eq!(r.current_occurrence_run(),Some((2,3)));
    assert_eq!(r.occurrence_run_boundary(2,3),(true,false));
    assert_eq!(reader_fields(&r,Page::ReaderInspectRun,None,b" ")[0].bytes(),b"MARK RANGE EDGE RUN");
    assert!(r.with_inspector(|i,b|i.step_run(b,true)));assert_eq!(r.current_occurrence_run(),Some((5,5)));
    assert_eq!(r.occurrence_run_boundary(5,5),(false,false));
    assert_eq!(reader_fields(&r,Page::ReaderInspectRun,None,b" ")[0].bytes(),b"MARK RANGE RUN");
}

#[test]
fn logical_line_filters_match_independent_absolute_rank_oracle_in_every_capture() {
    use files_browser::reader::{Reader,lines::{Ending,LineFilter}};
    use LineFilter::*;
    for len in 0..=128 {
        for pattern in 0..5 {
            let mut bytes:Vec<u8>=(0..len).map(|i|match pattern{
                0=>b'x',1=>b'\n',2=>if i%3==0{b'\r'}else if i%3==1{b'\n'}else{b'z'},
                3=>if i%4==0{b'\n'}else{b' '},
                _=>if i%2==0{b'\n'}else{b'a'},
            }).collect();
            for clipped in [false,true] {
                if !clipped&&bytes.last()==Some(&b'\r'){continue;}
                // For a clipped final CR, the Reader must see the LF sentinel.
                let has_cr=clipped&&bytes.last()==Some(&b'\r');
                if has_cr{bytes.push(b'\n');}
                let mut r=Reader::new();r.load(&bytes,clipped);
                if has_cr{bytes.pop();}
                if r.line_summary().is_none(){continue;}
                let mut expected=Vec::new();let mut first=0;
                for (at,&byte) in r.bytes().iter().enumerate(){
                    if byte!=b'\n'{continue;}
                    let cr=at>first&&r.bytes()[at-1]==b'\r';
                    expected.push((first,at-usize::from(cr),if cr{Ending::CrLf}else{Ending::Lf}));first=at+1;
                }
                if first<r.bytes().len(){
                    let end=r.bytes().len()-usize::from(r.bytes().last()==Some(&b'\r'));
                    expected.push((first,end,if r.clipped(){Ending::Clipped}else{Ending::Final}));
                }
                for filter in [All,Content,Empty,Lf,CrLf,NoBreak]{
                    let matched:Vec<_>=expected.iter().enumerate().filter(|(_, &(start,end,ending))|match filter{
                        All=>true,Content=>end>start,Empty=>end==start&&ending!=Ending::Clipped,
                        Lf=>ending==Ending::Lf,CrLf=>ending==Ending::CrLf,NoBreak=>matches!(ending,Ending::Final|Ending::Clipped),
                    }).collect();
                    assert_eq!(r.filtered_line_count(filter),matched.len());
                    for (rank,&(absolute,&(start,end,ending))) in matched.iter().enumerate(){
                        let (index,line)=r.filtered_line(filter,rank).unwrap();
                        assert_eq!((index,line.content.range(),line.ending),(absolute,start..end,ending));
                    }
                    assert!(r.filtered_line(filter,matched.len()).is_none());
                    // A few current positions including every edge, and ties.
                    for target in [0,expected.len()/2,expected.len(),127]{
                        let rank=matched.iter().enumerate().min_by_key(|(_, (i,_))|i.abs_diff(target)).map_or(0,|(rank,_)|rank);
                        assert_eq!(r.filtered_line_near(filter,target),rank);
                    }
                }
            }
        }
    }
    let mut r=Reader::new();r.load(b"x\0y",false);
    for filter in [All,Content,Empty,Lf,CrLf,NoBreak]{
        assert_eq!(r.filtered_line_count(filter),0);assert!(r.filtered_line(filter,0).is_none());
    }
}

#[test]
fn logical_line_filter_fields_preserve_absolute_numbers_and_nonmutating_preview() {
    use files_browser::reader::{Reader,JumpUnit,lines::LineFilter};
    use files_browser_view::{reader_fields,line_filter_choices,Page};
    use LineFilter::*;
    let mut r=Reader::new();r.load(b"abc\r\n\nxy\nlast",false);
    r.choose_jump(JumpUnit::Byte);r.digit(b'0');assert!(r.submit_jump());assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);r.digit(b'2');assert!(r.submit_jump());assert!(r.mark_range(true));
    let location=r.location();let history=r.tools.visit_position();let old=r.selected_range().to_vec();
    let first=reader_fields(&r,Page::ReaderLineFilter(0,None),None,b" ");
    for (row,expected) in [(0,b"LINE FILTER 1/2".as_slice()),(1,b"SELECT CAPTURED LINES"),
                           (2,b"A ALL 4"),(3,b"C CONTENT 3"),(4,b"E EMPTY 1"),(5,b"PREVIEW ONLY"),(6,b"N NEXT          BACK")] {
        assert_eq!(first[row].bytes(),expected);
    }
    let second=reader_fields(&r,Page::ReaderLineFilter(1,None),None,b" ");
    assert_eq!(second[0].bytes(),b"LINE FILTER 2/2");
    assert_eq!(second[2].bytes(),b"L LF 2");assert_eq!(second[3].bytes(),b"R CRLF 1");assert_eq!(second[4].bytes(),b"T NO BREAK 1");
    assert_eq!(line_filter_choices(0).map(|(f,k,_)|(f,k)),[(All,b'a'),(Content,b'c'),(Empty,b'e')]);
    assert_eq!(line_filter_choices(1).map(|(f,k,_)|(f,k)),[(Lf,b'l'),(CrLf,b'r'),(NoBreak,b't')]);
    let only_lf=reader_fields(&r,Page::ReaderLineList(0,Lf),None,b" ");
    assert_eq!(only_lf[0].bytes(),b"LF LINES");assert_eq!(only_lf[1].bytes(),b"MATCH 1/2 BYTE/LEN");
    assert_eq!(only_lf[2].bytes(),b"> 2:5/0 LF");assert_eq!(only_lf[3].bytes(),b"  3:6/2 LF");
    assert_eq!(only_lf[5].bytes(),b"EMPTY LINE NO RANGE");
    assert_eq!(only_lf[6].bytes(),b"GO ENT N PAGE   BACK");
    let nearest=r.filtered_line_near(Lf,r.logical_line_at_location());assert_eq!(nearest,0);
    let (absolute,_)=r.filtered_line(Lf,1).unwrap();assert_eq!(absolute,2);
    let mark=reader_fields(&r,Page::ReaderLineRange(absolute,Lf),None,b" ");
    assert_eq!(mark[1].bytes(),b"LINE 3");assert_eq!(mark[4].bytes(),b"NEW 6 TO 7");
    assert_eq!(r.selected_range(),old);assert_eq!(r.location(),location);assert_eq!(r.tools.visit_position(),history);
    assert!(r.mark_logical_line(absolute));assert_eq!(r.selected_range(),b"xy");assert_eq!(r.location(),6);
    assert_eq!(r.filtered_line_near(Lf,absolute),1);
    let final_line=reader_fields(&r,Page::ReaderLineList(0,NoBreak),None,b" ");
    assert_eq!(final_line[2].bytes(),b"> 4:9/4 EOF");
    r.load(b"single",false);
    let none=reader_fields(&r,Page::ReaderLineList(0,Empty),None,b" ");
    assert_eq!(none[1].bytes(),b"MATCH 0/0 BYTE/LEN");
    assert_eq!(none[2].bytes(),b"NO LINE SELECTED");
    assert_eq!(none[6].bytes(),b"F FILTER        BACK");
    assert_eq!(r.current_occurrence_offset(),None);
}

#[test]
fn logical_line_content_windows_exclude_endings_and_preserve_marked_capture() {
    use files_browser::reader::{Reader,JumpUnit,RangeEncoding};
    let mut r=Reader::new();
    for clipped in [false,true] {
        for len in 1..=120 {
            let mut bytes=b"abc\r\n\n".to_vec();
            bytes.extend((0..len).map(|i|b'A'+(i%26) as u8));
            r.load(&bytes,clipped);
            r.choose_jump(JumpUnit::Byte);r.digit(b'0');assert!(r.submit_jump());assert!(r.mark_range(false));
            r.choose_jump(JumpUnit::Byte);r.digit(b'2');assert!(r.submit_jump());assert!(r.mark_range(true));
            let old=(r.location(),r.tools.visit_position(),r.selected_range().to_vec());
            for encoding in [RangeEncoding::Hex,RangeEncoding::Decimal] {
                for (index,first,last) in [(0,0,3),(2,6,6+len)] {
                    let mut seen=Vec::new();
                    let pages=r.line_window(index,encoding,0).unwrap().pages;
                    for page in 0..pages {
                        let window=r.line_window(index,encoding,page).unwrap();
                        assert_eq!((window.page,window.pages),(page,pages));
                        for span in window.rows.into_iter().flatten() {
                            assert_eq!(span.start(),first+seen.len());
                            seen.extend_from_slice(&r.bytes()[span.range()]);
                        }
                    }
                    assert_eq!(seen,&bytes[first..last]);
                    assert_eq!(r.line_window(index,encoding,usize::MAX).unwrap().page,pages-1);
                }
                for index in [1,3,usize::MAX] {assert!(r.line_window(index,encoding,0).is_none());}
            }
            assert_eq!((r.location(),r.tools.visit_position(),r.selected_range().to_vec()),old);
        }
    }
}

#[test]
fn native_line_content_preview_has_absolute_bytes_and_a_distinct_read_only_title(){
    use files_browser::reader::{Reader,RangeEncoding,RangeSource,lines::LineFilter};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"old\nabcdefghi\r\n\nlast",false);
    assert!(r.mark_range(false));assert!(r.mark_range(true));
    let before=(r.location(),r.tools.visit_position(),r.selected_range().to_vec());
    let source=RangeSource::Line(1,LineFilter::CrLf);
    let review=reader_fields(&r,Page::ReaderLineRange(1,LineFilter::CrLf),None,b" ");
    assert_eq!(review[6].bytes(),b"MARK    I VIEW  CANCEL");
    let hex=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,0,source),None,b" ");
    assert_eq!(hex[0].bytes(),b"LINE HEX PREVIEW");assert_eq!(hex[1].bytes(),b"L2 PAGE 1/1");
    assert_eq!(hex[2].bytes(),b"4: 61 62 63 64 65 66");assert_eq!(hex[3].bytes(),b"10: 67 68 69");
    let dec=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Decimal,0,source),None,b" ");
    assert_eq!(dec[0].bytes(),b"LINE DECIMAL VIEW");assert_eq!(dec[2].bytes(),b"4: 97 98 99 100");
    assert_eq!(dec[4].bytes(),b"12: 105");
    assert_eq!((r.location(),r.tools.visit_position(),r.selected_range().to_vec()),before);
    let empty=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Line(2,LineFilter::Empty)),None,b" ");
    assert_eq!(empty[1].bytes(),b"NO LINE CONTENT");assert_eq!(empty[6].bytes(),b"                BACK");
    r.load(&[b'x';129],false);
    let clipped=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,99,RangeSource::Line(0,LineFilter::NoBreak)),None,b" ");
    assert_eq!(clipped[1].bytes(),b"L1 PAGE 8/8 CLIPPED");
    assert_eq!(clipped[2].bytes(),b"126: 78 78");
}

#[test]
fn filtered_line_chooser_names_the_pending_absolute_source_without_moving_reader(){
    use files_browser::reader::{Reader,lines::LineFilter};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"first\n\nsecond\r\nlast",false);
    let old=(r.location(),r.tools.visit_position());
    for group in 0..2 {
        let origin=reader_fields(&r,Page::ReaderLineFilter(group,Some((1,LineFilter::Content))),None,b" ");
        assert_eq!(origin[1].bytes(),b"FROM LINE 3");assert_eq!(origin[5].bytes(),b"ACTIVE CONTENT");
        let missing=reader_fields(&r,Page::ReaderLineFilter(group,Some((0,LineFilter::NoBreak))),None,b" ");
        assert_eq!(missing[1].bytes(),b"FROM LINE 4");assert_eq!(missing[5].bytes(),b"ACTIVE NO BREAK");
        let empty=reader_fields(&r,Page::ReaderLineFilter(group,Some((9,LineFilter::Empty))),None,b" ");
        assert_eq!(empty[1].bytes(),b"FROM NO LINE");assert_eq!(empty[5].bytes(),b"ACTIVE EMPTY");
    }
    assert_eq!((r.location(),r.tools.visit_position()),old);
}

#[test]
fn selected_match_byte_window_preserves_original_case_and_old_range(){
    use files_browser::reader::{Reader,RangeEncoding,MatchRule};
    let mut r=Reader::new();
    r.load(b"alpha Alpha ALPHA alphabet",false);
    r.begin_query();for &b in b"alpha"{r.query_key(b);}assert!(r.finish_query());
    r.change_rule(MatchRule::Word);
    assert!(r.seek_match(false));
    assert!(r.mark_range(false));assert!(r.mark_range(true));
    let old=(r.location(),r.hit(),r.tools.visit_position(),r.selected_range().to_vec());
    r.begin_match_list();r.move_match_cursor(1);
    let mut seen=Vec::new();
    for encoding in [RangeEncoding::Hex,RangeEncoding::Decimal] {
        seen.clear();
        let window=r.match_window(encoding,0).unwrap();
        for span in window.rows.into_iter().flatten(){
            assert_eq!(span.start(),6+seen.len());
            seen.extend_from_slice(&r.bytes()[span.range()]);
        }
        assert_eq!(seen,b"Alpha");
    }
    assert_eq!(r.query(),b"alpha");
    assert_eq!((r.location(),r.hit(),r.tools.visit_position(),r.selected_range().to_vec()),old);
    r.clear_query();
    assert!(r.match_window(RangeEncoding::Hex,0).is_none());
    assert_eq!(r.selected_range(),old.3);
}

#[test]
fn match_byte_preview_labels_source_and_exact_case_without_enlarging_range(){
    use files_browser::reader::{Reader,RangeEncoding,RangeSource};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"aBc AbC",false);
    r.begin_query();for &k in b"abc"{r.query_key(k);}assert!(r.finish_query());
    assert!(r.mark_range(false));assert!(r.mark_range(true));
    let old=(r.location(),r.hit(),r.tools.visit_position(),r.selected_range().to_vec());
    r.begin_match_list();r.move_match_cursor(1);
    let hex=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Match),None,b" ");
    assert_eq!(hex[0].bytes(),b"MATCH HEX PREVIEW");assert_eq!(hex[1].bytes(),b"M2 PAGE 1/1");
    assert_eq!(hex[2].bytes(),b"4: 41 62 43");
    let dec=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Decimal,0,RangeSource::Match),None,b" ");
    assert_eq!(dec[0].bytes(),b"MATCH DECIMAL VIEW");assert_eq!(dec[2].bytes(),b"4: 65 98 67");
    assert_eq!((r.location(),r.hit(),r.tools.visit_position(),r.selected_range().to_vec()),old);
    r.clear_query();
    let stale=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Match),None,b" ");
    assert_eq!(stale[1].bytes(),b"NO MATCH TO SELECT");assert_eq!(stale[6].bytes(),b"                BACK");
    assert_eq!(r.selected_range(),old.3);
}

#[test]
fn reviewed_line_and_match_crc_use_exact_sources_without_changing_existing_mark(){
    use files_browser::reader::{Reader,RangeSource,lines::LineFilter,MatchRule};
    // Independent, table-free reference using the reflected IEEE polynomial.
    fn reference(bytes:&[u8])->u32{
        let mut x=!0u32;
        for &b in bytes{
            x^=u32::from(b);
            for _ in 0..8{x=if x&1!=0{(x>>1)^0xedb88320}else{x>>1};}
        }
        !x
    }
    let mut r=Reader::new();r.load(b"123456789\r\n\nAbC alpha",false);
    assert!(r.mark_range(false));assert!(r.mark_range(true));
    let old=(r.location(),r.hit(),r.tools.visit_position(),r.selected_range().to_vec());
    let line=r.preview_checksum(RangeSource::Line(0,LineFilter::CrLf)).unwrap();
    assert_eq!((line.start,line.len,line.crc32,line.clipped),(0,9,0xcbf4_3926,false));
    assert!(r.preview_checksum(RangeSource::Line(1,LineFilter::Empty)).is_none());
    assert!(r.preview_checksum(RangeSource::Line(999,LineFilter::All)).is_none());
    assert!(r.preview_checksum(RangeSource::Match).is_none());
    r.begin_query();for &k in b"abc"{r.query_key(k);}assert!(r.finish_query());
    r.change_rule(MatchRule::Word);r.begin_match_list();
    let matched=r.preview_checksum(RangeSource::Match).unwrap();
    assert_eq!((matched.start,matched.len,matched.crc32),(12,3,reference(b"AbC")));
    assert_eq!((r.location(),r.hit(),r.tools.visit_position(),r.selected_range().to_vec()),old);
    assert_eq!(r.preview_checksum(RangeSource::Marked),r.capture_checksum(true));
    r.load(&[b'a';129],false);
    let tail=r.preview_checksum(RangeSource::Line(0,LineFilter::NoBreak)).unwrap();
    assert_eq!((tail.start,tail.len,tail.crc32,tail.clipped),(0,128,reference(&[b'a';128]),true));
}

#[test]
fn exact_review_crc_has_own_scope_title_and_one_page_pointer_action(){
    use files_browser::reader::{Reader,RangeEncoding,RangeSource,lines::LineFilter};
    use files_browser_view::{reader_fields,Page};
    let mut r=Reader::new();r.load(b"123456789\r\n\nAbC",false);
    assert!(r.mark_range(false));assert!(r.mark_range(true));
    let original=r.selected_range().to_vec();
    let source=RangeSource::Line(0,LineFilter::CrLf);
    let view=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,0,source),None,b" ");
    assert_eq!(view[6].bytes(),b"X MODE I CRC    BACK");
    let crc=reader_fields(&r,Page::ReaderPreviewChecksum(RangeEncoding::Hex,0,source),None,b" ");
    assert_eq!(crc[0].bytes(),b"LINE CRC32");assert_eq!(crc[1].bytes(),b"LINE 9 BYTES");
    assert_eq!(crc[2].bytes(),b"CRC32 CBF43926");
    assert_eq!(crc[5].bytes(),b"NOT CRYPTOGRAPHIC");assert_eq!(crc[6].bytes(),b"                BACK");
    r.begin_query();for &k in b"abc"{r.query_key(k);}assert!(r.finish_query());r.begin_match_list();
    let crc=reader_fields(&r,Page::ReaderPreviewChecksum(RangeEncoding::Decimal,0,RangeSource::Match),None,b" ");
    assert_eq!(crc[0].bytes(),b"MATCH CRC32");assert_eq!(crc[1].bytes(),b"MATCH 3 BYTES");
    assert_eq!(r.selected_range(),original);
    r.clear_query();let absent=reader_fields(&r,Page::ReaderPreviewChecksum(RangeEncoding::Decimal,0,RangeSource::Match),None,b" ");
    assert_eq!(absent[1].bytes(),b"NO SOURCE TO VIEW");
    assert_eq!(absent[6].bytes(),b"                BACK");
    r.load(&[b'x';129],false);
    let tail=RangeSource::Line(0,LineFilter::NoBreak);
    let multi=reader_fields(&r,Page::ReaderRangePreview(RangeEncoding::Hex,4,tail),None,b" ");
    assert_eq!(multi[6].bytes(),b"X MODE N NEXT   BACK");assert_eq!(multi[5].bytes(),b"P PREV G/E I CRC");
    let crc=reader_fields(&r,Page::ReaderPreviewChecksum(RangeEncoding::Hex,4,tail),None,b" ");
    assert_eq!(crc[1].bytes(),b"LINE 128 BYTES");assert_eq!(crc[4].bytes(),b"CAPTURE CLIPPED");
}

#[test]
fn native_files_filter_overflow_never_accepts_valid_prefix_or_opens_a_row(){
 use files_browser::{FilterDraft,FilterEdit};
 use files_browser_view::rejected_filter_fields;
 let mut browser=Browser::new();
 browser.refresh(b"f:abcdefghijklmno\nf:other\n").unwrap();browser.at_edge(true);
 let original=browser.selected();
 let mut draft=FilterDraft::begin(&browser);
 for &key in b"abcdefghijklmno"{assert!(draft.edit(&mut browser,key)==FilterEdit::Continue);}
 assert_eq!(browser.query(),b"abcdefghijklmno");assert!(!draft.rejected());
 assert!(draft.edit(&mut browser,b'p')==FilterEdit::Continue);assert!(draft.rejected());
 for key in [b'Q',b'\n',b'\t',b'Z']{assert!(draft.edit(&mut browser,key)==FilterEdit::Continue);}
 let rows=rejected_filter_fields(&browser);
 assert_eq!(rows[0].bytes(),b"FIND REJECTED");
 assert_eq!(rows[1].bytes(),b"FIND abcdefghijklmno");
 assert_eq!(rows[2].bytes(),b"MAX 15 CHARACTERS");assert_eq!(rows[3].bytes(),b"NO RESULTS ACCEPTED");
 assert_eq!(rows[4].bytes(),b" ");assert_eq!(rows[5].bytes(),b"DN CLEAR DRAFT");
 assert_eq!(rows[6].bytes(),b"BS RECOVER UP CANCEL");
 assert!(draft.edit(&mut browser,8)==FilterEdit::Continue);assert!(!draft.rejected());
 assert_eq!(browser.query(),b"abcdefghijklmno");
 assert!(draft.edit(&mut browser,b'\n')==FilterEdit::Accepted);
 assert_eq!(browser.selected().unwrap().name.as_bytes(),b"abcdefghijklmno");
 let mut cancel=FilterDraft::begin(&browser);cancel.edit(&mut browser,b'z');
 assert!(cancel.rejected());assert!(cancel.edit(&mut browser,0x10)==FilterEdit::Canceled);
 assert_eq!(browser.query(),b"abcdefghijklmno");
 browser.reset_filter();browser.at_edge(true);assert_eq!(browser.selected(),original);
 let mut second=FilterDraft::begin(&browser);for &key in b"abcdefghijklmnop"{second.edit(&mut browser,key);}
 assert!(second.edit(&mut browser,0x10)==FilterEdit::Canceled);
 assert_eq!(browser.query(),b"");assert_eq!(browser.selected(),original);
}

#[test]
fn numeric_jump_overflow_rejects_even_valid_two_digit_prefix_and_keeps_exact_selection(){
 use files_browser_view::jump_result_fields;
 let mut b=Browser::new();b.refresh(b"f:a\nf:b\nf:c\n").unwrap();
 let original=b.selected();for key in b"029"{assert!(b.edit_result_jump(*key));}
 assert!(b.result_jump_rejected());assert!(!b.edit_result_jump(b'7'));
 let fields=jump_result_fields(&b,ListingStatus::Ready,b"");
 assert_eq!(fields[2].bytes(),b"ROW 02");
 assert_eq!(fields[3].bytes(),b"MAX 2 USE BACKSPACE");
 assert_eq!(fields[6].bytes(),b"BS RECOVER TAB BACK");
 assert_eq!(b.select_result_jump(),Err(b"MAX TWO DIGITS".as_slice()));
 assert_eq!(b.selected(),original);assert!(b.edit_result_jump(127));
 assert!(!b.result_jump_rejected());assert_eq!(b.result_jump_input(),b"02");
 assert_eq!(b.select_result_jump(),Ok(()));assert_eq!(b.selected().unwrap().name.as_bytes(),b"b");
 b.edit_result_jump(b'3');assert!(b.result_jump_rejected());b.clear_result_jump();
 assert!(!b.result_jump_rejected());assert!(b.result_jump_input().is_empty());
}

#[test]
fn valid_filename_search_discloses_exact_live_count_and_cancel_without_changing_selection(){
 let mut b=Browser::new();b.refresh(b"f:alpha\nf:alpine\nf:beta\nd:also\n").unwrap();
 b.set_scope(Scope::Files);let mut d=files_browser::FilterDraft::begin(&b);
 assert_eq!(fields(&b,ListingStatus::Ready,true,b"")[5].bytes(),b"MATCHES 3 UP CANCEL");
 d.edit(&mut b,b'a');d.edit(&mut b,b'l');
 assert_eq!(fields(&b,ListingStatus::Ready,true,b"")[5].bytes(),b"MATCHES 2 UP CANCEL");
 assert_eq!(b.selected().unwrap().name.as_bytes(),b"alpha");
 d.edit(&mut b,b'z');
 assert_eq!(fields(&b,ListingStatus::Ready,true,b"")[5].bytes(),b"MATCHES 0 UP CANCEL");
 assert!(d.edit(&mut b,0x10)==files_browser::FilterEdit::Canceled);
 assert_eq!(b.query(),b"");assert_eq!(b.stats().1,3);
 let unavailable=fields(&b,ListingStatus::Unavailable,true,b"LIST UNAVAILABLE");
 assert_eq!(unavailable[5].bytes(),b"LIST UNAVAILABLE");
}

#[test]
fn result_jump_preview_and_selection_share_fresh_entry_identity_after_refresh(){
 use files_browser_view::jump_result_fields;
 let mut b=Browser::new();b.refresh(b"f:alpha\nd:docs\nf:readme\n").unwrap();b.at_edge(false);
 let prior=b.selected();
 assert_eq!(jump_result_fields(&b,ListingStatus::Ready,b"")[4].bytes(),b"NO TARGET");
 b.edit_result_jump(b'2');
 assert_eq!(jump_result_fields(&b,ListingStatus::Ready,b"")[4].bytes(),b"DIR docs");
 assert_eq!(b.selected(),prior);
 b.refresh(b"f:alpha\nf:replacement\nf:readme\n").unwrap();
 assert_eq!(jump_result_fields(&b,ListingStatus::Ready,b"")[4].bytes(),b"FILE replacement");
 assert_eq!(b.selected(),prior);
 let proposed=b.result_jump_target().unwrap();assert_eq!(b.select_result_jump(),Ok(()));assert_eq!(b.selected(),Some(proposed));
 b.clear_result_jump();for key in b"029"{b.edit_result_jump(*key);}
 assert_eq!(jump_result_fields(&b,ListingStatus::Ready,b"")[4].bytes(),b"NO TARGET");
 assert_eq!(b.selected(),Some(proposed));assert!(b.result_jump_target().is_err());
 assert_eq!(jump_result_fields(&b,ListingStatus::Unavailable,b"")[4].bytes(),b" ");
}

#[test]
fn clearing_files_search_draft_is_reversible_and_never_accepts_a_truncated_filter(){
 use files_browser::{FilterDraft,FilterEdit};
 let mut b=Browser::new();b.refresh(b"f:readme\nf:report\nf:alpha\n").unwrap();
 for ch in b"re"{b.filter_key(*ch);}
 b.at_edge(true);let original=b.selected();
 let mut d=FilterDraft::begin(&b);
 assert!(d.edit(&mut b,0x0e)==FilterEdit::Continue);
 assert_eq!(b.query(),b"");assert_eq!(b.stats().1,3);
 assert!(d.edit(&mut b,0x10)==FilterEdit::Canceled);
 assert_eq!(b.query(),b"re");assert_eq!(b.selected(),original);
 let mut d=FilterDraft::begin(&b);
 for ch in b"abcdefghijklmnop"{d.edit(&mut b,*ch);}
 assert!(d.rejected());
 assert!(d.edit(&mut b,0x0e)==FilterEdit::Continue);assert!(!d.rejected());
 assert_eq!(b.query(),b"");assert_eq!(b.stats().1,3);
 assert!(d.edit(&mut b,b'\t')==FilterEdit::Accepted);
 assert_eq!(b.query(),b"");assert_eq!(b.stats().1,3);
}

#[test]
fn first_last_result_preview_uses_current_scope_and_never_moves_selection_before_enter(){
 use files_browser_view::jump_result_fields;
 let mut b=Browser::new();b.refresh(b"f:c\nd:docs\nf:b\nf:a\n").unwrap();b.set_scope(Scope::Files);
 b.cycle_order();let original=b.selected();
 assert!(b.preview_result_edge(true));assert_eq!(b.result_jump_input(),b"3");
 assert_eq!(b.result_jump_target().unwrap().name.as_bytes(),b"c");assert_eq!(b.selected(),original);
 let rows=jump_result_fields(&b,ListingStatus::Ready,b" ");
 assert_eq!(rows[4].bytes(),b"FILE c");assert_eq!(rows[5].bytes(),b"H FIRST E LAST");
 b.clear_result_jump();for key in b"029"{b.edit_result_jump(*key);}
 assert!(b.result_jump_rejected());assert!(b.preview_result_edge(false));
 assert!(!b.result_jump_rejected());assert_eq!(b.result_jump_input(),b"1");
 assert_eq!(b.result_jump_target().unwrap().name.as_bytes(),b"a");assert_eq!(b.selected(),original);
 assert_eq!(b.select_result_jump(),Ok(()));assert_eq!(b.selected().unwrap().name.as_bytes(),b"a");
 b.set_scope(Scope::Folders);b.filter_key(b'z');
 assert!(!b.preview_result_edge(true));assert!(b.result_jump_target().is_err());assert!(b.selected().is_none());
}
