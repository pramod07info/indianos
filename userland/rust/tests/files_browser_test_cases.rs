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

#[test]
fn reader_derives_safe_text_rows_and_hex_offsets_from_bounded_bytes() {
    use crate::files_browser::reader::{Mode, Reader};
    let mut r = Reader::new();
    r.load(b"0123456789012345678901\r\n\nfoo\tbar\n", false);
    assert_eq!(r.mode(), Mode::Text);
    let (rows, count) = r.spans();
    assert_eq!(count, 4);
    assert_eq!(&r.bytes()[rows[0].range()], b"01234567890123456789");
    assert_eq!(&r.bytes()[rows[1].range()], b"01");
    assert!(rows[2].range().is_empty());
    assert_eq!(&r.bytes()[rows[3].range()], b"foo\tbar");
    r.jump_edge(true);
    let offset = r.selected_offset();
    assert!(r.toggle_mode());
    assert_eq!(r.mode(), Mode::Hex);
    assert!(r.spans().0[r.selected()].range().contains(&offset));
    assert!(r.toggle_mode());
    assert_eq!(r.selected_offset(), offset);
    r.load(&[0xFE; 129], false);
    assert_eq!(r.bytes().len(), 128);
    assert!(r.clipped());
    assert_eq!(r.mode(), Mode::Hex);
    assert!(!r.toggle_mode());
    assert_eq!(r.spans().1, 32);
    r.load(&[b'\n'; 128], false);
    assert_eq!(r.spans().1, 128);
    r.jump_edge(true);
    r.move_by(12);
    assert_eq!(r.selected_offset(), 127);
    r.load(b"", false);
    assert!(!r.set_bookmark());
    assert_eq!(r.spans().1, 0);
}

#[test]
fn reader_search_wrap_and_bookmark_are_offset_based_and_session_local() {
    use crate::files_browser::reader::Reader;
    let mut r = Reader::new();
    r.load(b"first needle\nplain\nlast NEEDLE", false);
    r.begin_query();
    for &b in b"Needle" { r.query_key(b); }
    r.finish_query();
    assert_eq!(r.matches(), 2);
    assert!(r.seek_match(false));
    assert_eq!(r.hit(), Some(6));
    assert!(r.set_bookmark());
    assert!(r.seek_match(false));
    assert_eq!(r.hit(), Some(24));
    assert!(r.seek_match(false));
    assert_eq!(r.hit(), Some(6));
    assert!(r.seek_match(true));
    assert_eq!(r.hit(), Some(24));
    assert!(r.select_bookmark());
    assert_eq!(r.selected(), 0);
    assert!(r.clear_bookmark());
    assert!(!r.select_bookmark());
    r.load(b"changed", true);
    assert_eq!(r.query(), b"Needle");
    assert_eq!(r.matches(), 0);
    r.clear_query();
    assert!(!r.seek_match(false));
}

#[test]
fn reader_descriptor_chunks_respect_the_72_byte_abi_and_drop_partial_errors() {
    use crate::files_browser::reader::collect_snapshot;
    let mut out = [0; 129];
    let mut position = 0;
    let mut sizes = [0; 2];
    let mut reads = 0;
    let source = [b'x'; 200];
    assert_eq!(collect_snapshot(&mut out, |chunk, want| {
        sizes[reads] = want;
        reads += 1;
        chunk[..want].copy_from_slice(&source[position..position + want]);
        position += want;
        Some(want)
    }), Some(129));
    assert_eq!(sizes, [72, 57]);
    assert_eq!(out, [b'x'; 129]);

    position = 0;
    assert_eq!(collect_snapshot(&mut out, |chunk, want| {
        position += 1;
        if position == 2 { return None; }
        chunk[..want].fill(b'z');
        Some(want)
    }), None);
    assert_eq!(out, [0; 129]);

    position = 0;
    assert_eq!(collect_snapshot(&mut out, |chunk, want| {
        position += 1;
        assert_eq!(want, 72);
        chunk[..10].fill(b'y');
        Some(10)
    }), Some(10));
    assert_eq!(position, 1);
    assert_eq!(&out[..10], b"yyyyyyyyyy");
}

#[test]
fn reader_jump_units_range_and_bounded_location_history() {
    use crate::files_browser::reader::{JumpUnit, Reader};
    let mut r = Reader::new();
    r.load(b"abcde\nFG\nlast", false);
    r.digit(b'1');
    r.digit(b'2');
    r.digit(8);
    assert!(r.submit_jump());
    assert_eq!(r.location(), 1);
    assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Row);
    r.digit(b'2');
    assert!(r.submit_jump());
    assert_eq!(r.location(), 6);
    assert!(r.mark_range(true));
    assert_eq!(r.selected_range(), b"bcde\nF");
    assert!(r.swap_range());
    assert_eq!(r.tools.anchor, Some(6));
    assert!(r.jump_range(true));
    assert_eq!(r.location(), 1);
    assert!(r.travel(false));
    assert_eq!(r.location(), 6);
    assert!(r.travel(true));
    assert_eq!(r.location(), 1);
    r.choose_jump(JumpUnit::Percent);
    for &b in b"100" { r.digit(b); }
    assert!(r.submit_jump());
    assert_eq!(r.location(), r.bytes().len() - 1);
    r.choose_jump(JumpUnit::Byte);
    for &b in b"999" { r.digit(b); }
    assert!(!r.submit_jump());
    assert_eq!(r.location(), r.bytes().len() - 1);
    r.clear_range();
    r.clear_travel();
    assert_eq!(r.selected_range(), b"");
    assert!(!r.travel(false));
}

#[test]
fn reader_search_policy_filters_by_boundary_case_and_actual_page_bytes() {
    use crate::files_browser::reader::{MatchRule, Reader};
    let mut r = Reader::new();
    r.load(b"cat catalog bobcat CAT\nshelf\ncat\nlast", false);
    r.begin_query();
    for &b in b"cat" { r.query_key(b); }
    r.finish_query();
    assert_eq!(r.matches(), 5);
    r.toggle_case();
    assert_eq!(r.matches(), 4);
    r.toggle_case();
    for (rule, count) in [(MatchRule::Word, 3), (MatchRule::Prefix, 4), (MatchRule::Suffix, 4)] {
        r.change_rule(rule);
        assert_eq!(r.matches(), count);
    }
    r.change_rule(MatchRule::Word);
    r.set_page_scope(true);
    assert_eq!(r.matches(), 2);
    assert!(r.seek_match(false));
    assert_eq!(r.hit(), Some(0));
    assert!(r.seek_match(false));
    assert_eq!(r.hit(), Some(19));
    assert!(r.seek_match(false));
    assert_eq!(r.hit(), Some(0));
    r.set_page_scope(false);
    assert_eq!(r.matches(), 3);
}

#[test]
fn reader_comparison_groups_real_changes_and_reports_each_kind() {
    use crate::files_browser::reader::compare::{Compare, Filter, Format, Kind, Totals};
    let mut c = Compare::new();
    assert!(c.capture(b"abcdefghi", false, false));
    assert!(!c.capture(b"wrong", false, false));
    let current = b"aXcdYZghI!";
    assert_eq!(c.totals(current), Totals { changed: 4, added: 1, removed: 0, equal: 5 });
    c.set_filter(Filter::Differences, current);
    assert_eq!(c.selected_offset(current), Some(1));
    assert!(c.region(current, false));
    assert_eq!(c.selected_offset(current), Some(4));
    assert!(c.region(current, false));
    assert_eq!(c.selected_offset(current), Some(8));
    assert!(!c.region(current, false));
    assert!(c.region(current, true));
    assert_eq!(c.selected_offset(current), Some(4));
    c.set_filter(Filter::Added, current);
    let added = c.page(current).0[0].unwrap();
    assert_eq!((added.offset, added.kind, added.before, added.after), (9, Kind::Added, None, Some(b'!')));
    c.set_filter(Filter::Removed, b"abcd");
    assert_eq!(c.page(b"abcd").2, 5);
    c.edge(b"abcd", false);
    assert_eq!(c.selected_offset(b"abcd"), Some(4));
    c.move_by(b"abcd", 3);
    assert_eq!(c.selected_offset(b"abcd"), Some(7));
    c.advance_format();
    assert_eq!(c.format, Format::Before);
    c.set_filter(Filter::Equal, b"abcd");
    c.edge(b"abcd", true);
    assert_eq!(c.selected_offset(b"abcd"), Some(3));
    assert!(!c.region(b"abcd", true));
    assert!(c.capture(b"wxyz", true, true));
    assert!(c.baseline_clipped());
    assert!(c.clear());
    assert_eq!(c.baseline_len(), None);
    assert_eq!(c.selected_offset(b"abcd"), None);
}

#[test]
fn comparison_baseline_is_retained_only_on_reload_and_only_current_bytes_are_jumpable() {
    use crate::files_browser::reader::{compare::Filter, Reader};
    let mut r = Reader::new();
    r.load(b"abc", false);
    assert!(r.with_comparison(|c, current, clipped| c.capture(current, clipped, false)));
    r.load(b"aZ", true);
    assert_eq!(r.comparison.baseline_len(), Some(3));
    assert_eq!(r.comparison.totals(r.bytes()).changed, 1);
    assert_eq!(r.comparison.totals(r.bytes()).removed, 1);
    r.with_comparison(|c, current, _| c.set_filter(Filter::Removed, current));
    assert!(!r.comparison_jump());
    r.with_comparison(|c, current, _| c.set_filter(Filter::Changed, current));
    assert!(r.comparison_jump());
    assert_eq!(r.location(), 1);
    r.load(b"different file", false);
    assert_eq!(r.comparison.baseline_len(), None);
}

#[test]
fn byte_inspector_reports_frequency_class_order_and_first_last_offsets() {
    use crate::files_browser::reader::inspect::{classify, Class, Inspector, Order};
    let bytes = b"quiet note";
    let mut i = Inspector::new();
    i.reconcile(bytes);
    assert_eq!(i.page(bytes).2, 8);
    let top = i.most_frequent(bytes).unwrap();
    assert_eq!((top.value, top.count), (b'e', 2));
    assert_eq!(i.occurrence(bytes, false), Some(3));
    assert_eq!(i.occurrence(bytes, true), Some(9));
    i.advance_order();
    assert_eq!(i.order, Order::Ascending);
    i.edge(bytes, false);
    assert_eq!(i.selected, b' ');
    i.advance_order();
    i.edge(bytes, false);
    assert_eq!(i.selected, b'u');
    i.class = Class::Digit;
    i.reconcile(bytes);
    assert_eq!(i.page(bytes).2, 0);
    assert_eq!(classify(b'2'), Class::Digit);
    assert_eq!(classify(b'Z'), Class::Letter);
    assert_eq!(classify(b'!'), Class::Punctuation);
    assert_eq!(classify(0x01), Class::Binary);
    assert_eq!(classify(b'\n'), Class::Whitespace);
}

#[test]
fn byte_inspector_scopes_to_real_page_and_range_with_absolute_occurrence_jumps() {
    use crate::files_browser::reader::{inspect::{Class, Scope}, JumpUnit, Reader};
    let mut r = Reader::new();
    r.load(b"aa \x01!\n2Z", false);
    assert!(!r.set_inspection_scope(Scope::Range));
    assert!(r.set_inspection_scope(Scope::Page));
    assert_eq!(r.inspection(), (b"aa \x01!\n2Z".as_slice(), 0));
    r.choose_jump(JumpUnit::Byte);
    r.digit(b'2');
    assert!(r.submit_jump());
    assert!(r.mark_range(false));
    r.choose_jump(JumpUnit::Byte);
    r.digit(b'6');
    assert!(r.submit_jump());
    assert!(r.mark_range(true));
    assert!(r.set_inspection_scope(Scope::Range));
    assert_eq!(r.inspection(), (b" \x01!\n2".as_slice(), 2));
    r.with_inspector(|i, bytes| { i.class = Class::Whitespace; i.reconcile(bytes); });
    assert!(r.jump_occurrence(false));
    assert_eq!(r.location(), 5); // newline is the first value in the tie.
    r.with_inspector(|i, bytes| i.move_by(bytes, 1));
    assert!(r.jump_occurrence(true));
    assert_eq!(r.location(), 2);
    assert!(r.set_inspection_scope(Scope::Snapshot));
    assert_eq!(r.inspection().1, 0);
}


fn shortlist_fixture() -> Browser {
    let mut b = Browser::new();
    b.refresh(b"f:alpha\nd:beta\nf:gamma\nf:omega\n").unwrap();
    b
}

#[test]
fn shortlist_adds_in_order_and_wont_evict_when_full() {
    let mut b = shortlist_fixture();
    b.move_by(1); assert_eq!(b.toggle_shortlist(), b"SHORTLIST ADDED");
    b.move_by(-1); assert_eq!(b.toggle_shortlist(), b"SHORTLIST ADDED");
    b.move_by(2); assert_eq!(b.toggle_shortlist(), b"SHORTLIST ADDED");
    b.move_by(1); assert_eq!(b.toggle_shortlist(), b"SHORTLIST FULL");
    let names: Vec<_> = b.shortlist().0.iter().flatten().map(|e| e.name.as_bytes()).collect();
    assert_eq!(names, [b"beta".as_slice(), b"alpha".as_slice(), b"gamma".as_slice()]);
}

#[test]
fn shortlist_preserves_filters_and_the_existing_bookmark() {
    use crate::files_browser::Scope;
    let mut b = shortlist_fixture();
    assert!(b.remember()); b.move_by(1); b.toggle_shortlist(); b.open_shortlist();
    assert_eq!(b.select_shortlist(), Ok(()));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"beta");
    b.set_scope(Scope::Files);
    let selected = b.selected();
    assert_eq!(b.select_shortlist(), Err(b"SHORTLIST FILTERED".as_slice()));
    assert_eq!(b.selected(), selected);
    assert_eq!(b.scope(), Scope::Files);
    assert_eq!(b.jump_mark(), b"BOOKMARK SELECTED");
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"alpha");
}

#[test]
fn shortlist_refresh_prunes_stale_or_retyped_entries() {
    let mut b = shortlist_fixture();
    b.toggle_shortlist(); b.move_by(1); b.toggle_shortlist();
    b.move_by(1); b.toggle_shortlist(); b.open_shortlist();
    assert_eq!(b.shortlist().1, 2);
    b.refresh(b"f:beta\nf:gamma\n").unwrap();
    assert_eq!(b.shortlist().1, 0);
    assert_eq!(b.shortlist().2, 1);
    assert_eq!(b.shortlist().0[0].unwrap().name.as_bytes(), b"gamma");
}

#[test]
fn shortlist_selection_is_bounded_and_removal_preserves_other_items(){
    let mut b = shortlist_fixture();
    b.toggle_shortlist(); b.move_by(1); b.toggle_shortlist(); b.open_shortlist();
    b.move_shortlist(-50); assert_eq!(b.shortlist().1,0);
    b.move_shortlist(50); assert_eq!(b.shortlist().1,1);
    b.move_by(-1);
    assert_eq!(b.toggle_shortlist(), b"SHORTLIST REMOVED");
    assert_eq!(b.shortlist().1, 0);
    assert_eq!(b.select_shortlist(), Ok(()));
    assert_eq!(b.selected().unwrap().name.as_bytes(), b"beta");
    assert_eq!(b.remove_shortlist_selected(), b"SHORTLIST REMOVED");
    assert_eq!(b.select_shortlist(), Err(b"SHORTLIST EMPTY".as_slice()));
}

#[test]
fn shortlist_reveals_hidden_entry_and_recovers_exact_listing_without_overwriting_preset() {
    use crate::files_browser::{Match, Scope};
    let mut b=Browser::new();
    b.refresh(b"f:alpha.txt\nf:beta.log\nd:docs\n").unwrap();
    assert_eq!(b.toggle_shortlist(),b"SHORTLIST ADDED");
    b.open_shortlist();
    // Preserve an existing preset restoration point as an independent slot.
    b.save_view();
    b.clear_view();
    b.cycle_order();
    b.set_scope(Scope::Files);
    b.cycle_matching();
    for &key in b"beta" { b.filter_key(key); }
    let group=b.extension_group(0).1.unwrap();
    assert_eq!(crate::files_browser::filename_extension(&group.first),b"log");
    assert!(b.filter_extension_group(0));
    let order=b.order();let selected=b.selected();
    assert!(!b.shortlist_visible());
    assert_eq!(b.select_shortlist(),Err(b"SHORTLIST FILTERED".as_slice()));
    assert_eq!(b.reveal_shortlist(),Ok(true));
    assert_eq!(b.selected().unwrap().name.as_bytes(),b"alpha.txt");
    assert_eq!(b.order(),order);
    assert!(b.query().is_empty());
    assert_eq!(b.extension_filter(),None);
    assert_eq!(b.scope(),Scope::All);
    assert_eq!(b.reveal_shortlist(),Ok(false)); // Do not replace the saved view.
    assert_eq!(b.return_previous_listing(),Ok(()));
    assert_eq!(b.query(),b"beta");
    assert_eq!(b.extension_filter(),Some(b"log".as_slice()));
    assert_eq!(b.scope(),Scope::Files);
    assert_eq!(b.matching(),Match::Prefix);
    assert_eq!(b.selected(),selected);
    assert_eq!(b.order(),order);
    assert_eq!(b.return_previous_listing(),Err(b"NO PREVIOUS VIEW".as_slice()));
    assert_eq!(b.restore_previous_preset(),b"PRESET RESTORED");
}

#[test]
fn shortlist_priority_is_local_and_refresh_rejects_stale_identity() {
    let mut b=shortlist_fixture();
    for index in 0..3 {
        if index!=0 { b.move_by(1); }
        assert_eq!(b.toggle_shortlist(),b"SHORTLIST ADDED");
    }
    let selected=b.selected();b.open_shortlist();
    assert_eq!(b.prioritize_shortlist(),b"MOVED TO FIRST");
    assert_eq!(b.shortlist().1,0);
    assert_eq!(b.selected(),selected);
    let names:Vec<_>=b.shortlist().0.iter().flatten().map(|e|e.name.as_bytes()).collect();
    assert_eq!(names,[b"gamma".as_slice(),b"alpha".as_slice(),b"beta".as_slice()]);
    assert_eq!(b.prioritize_shortlist(),b"ALREADY FIRST");
    assert!(!b.can_return_listing());
    // All old identities removed or retyped; no stale reveal.
    b.refresh(b"d:gamma\nd:alpha\nf:beta\n").unwrap();
    assert_eq!(b.shortlist().2,0);
    assert_eq!(b.reveal_shortlist(),Err(b"SHORTLIST EMPTY".as_slice()));
    assert_eq!(b.prioritize_shortlist(),b"SHORTLIST EMPTY");
    assert!(!b.can_return_listing());
}

#[test]
fn bookmark_review_reveals_only_on_request_and_restores_prior_filters(){
    use crate::files_browser::{Match, Scope};
    let mut b=Browser::new();
    b.refresh(b"f:alpha.txt\nf:beta.log\nd:docs\n").unwrap();
    assert!(b.remember());
    b.set_scope(Scope::Files); b.cycle_matching(); b.cycle_order();
    for key in b"beta" {b.filter_key(*key);}
    let selection=b.selected(); let order=b.order();
    assert_eq!(b.jump_mark(),b"BOOKMARK FILTERED");
    assert!(b.mark_present()); assert!(!b.mark_visible());
    assert_eq!(b.selected(),selection);
    assert_eq!(b.reveal_mark(),Ok(true));
    assert_eq!(b.selected().unwrap().name.as_bytes(),b"alpha.txt");
    assert_eq!(b.reveal_mark(),Ok(false));
    assert_eq!(b.return_previous_listing(),Ok(()));
    assert_eq!(b.query(),b"beta"); assert_eq!(b.scope(),Scope::Files);
    assert_eq!(b.matching(),Match::Prefix); assert_eq!(b.order(),order);
    assert_eq!(b.selected(),selection);
    b.refresh(b"d:alpha.txt\nf:beta.log\n").unwrap();
    assert_eq!(b.reveal_mark(),Err(b"BOOKMARK NOT PRESENT".as_slice()));
    assert_eq!(b.selected(),selection);
    assert!(b.clear_mark()); assert_eq!(b.reveal_mark(),Err(b"NO BOOKMARK".as_slice()));
}

#[test]
fn shortlist_undo_preserves_priority_selection_and_filters_but_expires_safely(){
    let mut b=shortlist_fixture();
    for i in 0..3 {if i!=0{b.move_by(1);}b.toggle_shortlist();}
    let listing=b.selected();
    b.open_shortlist();b.move_shortlist(-1);
    assert_eq!(b.remove_shortlist_selected(),b"SHORTLIST REMOVED");
    assert!(b.can_undo_shortlist());
    assert_eq!(b.undo_shortlist_change(),b"SHORTLIST RESTORED");
    assert_eq!(b.shortlist().1,1); assert_eq!(b.shortlist().2,3);
    assert_eq!(b.shortlist().0[1].unwrap().name.as_bytes(),b"beta");
    assert_eq!(b.selected(),listing);
    assert_eq!(b.undo_shortlist_change(),b"NO SHORTLIST UNDO");
    b.remove_shortlist_selected();b.move_shortlist(1);b.prioritize_shortlist();
    assert_eq!(b.undo_shortlist_change(),b"ORDER RESTORED");
    assert_eq!(b.shortlist().2,2); // later priority superseded the removal
    assert_eq!(b.undo_shortlist_change(),b"NO SHORTLIST UNDO");
    b.remove_shortlist_selected();
    b.refresh(b"f:alpha\nd:gamma\n").unwrap();
    assert_eq!(b.undo_shortlist_change(),b"NO SHORTLIST UNDO");
}

#[test]
fn shortlist_priority_undo_restores_exact_order_and_never_revives_stale_entry(){
    let mut b=shortlist_fixture();
    for i in 0..3 {if i!=0 { b.move_by(1); } b.toggle_shortlist();}
    let before=*b.shortlist().0;let selected=b.selected();
    b.open_shortlist();assert_eq!(b.shortlist().1,2);
    assert_eq!(b.prioritize_shortlist(),b"MOVED TO FIRST");
    assert_eq!(b.shortlist().0[0],before[2]);
    assert_eq!(b.prioritize_shortlist(),b"ALREADY FIRST");
    assert_eq!(b.undo_shortlist_change(),b"ORDER RESTORED");
    assert_eq!(*b.shortlist().0,before);assert_eq!(b.shortlist().1,2);assert_eq!(b.selected(),selected);
    assert_eq!(b.undo_shortlist_change(),b"NO SHORTLIST UNDO");
    b.prioritize_shortlist();
    b.refresh(b"f:alpha\nf:gamma\n").unwrap(); // membership changed when beta disappeared
    assert_eq!(b.undo_shortlist_change(),b"NO SHORTLIST UNDO");
    assert_eq!(b.shortlist().2,2);
}
