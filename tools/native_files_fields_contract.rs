//! Deterministic native PID2 field oracle for host profile comparison.
//! This exercises the production read-only model/field renderer, not QEMU.
#![allow(dead_code,unused_imports)]
#[path="../userland/rust/src/ui/files/files_browser.rs"]
mod files_browser;
#[path="../userland/rust/src/ui/files/files_browser_view.rs"]
mod files_browser_view;
#[path="../userland/rust/src/ui/terminal/terminal_fs.rs"]
mod terminal_fs;
use files_browser::{Browser,Scope,reader::{Reader,JumpUnit,RangeEncoding,RangeSource,MatchRule,compare::Filter}};
use files_browser_view::{Field,ListingStatus,Page,extra_fields};
use std::io::{self,Write};
fn emit(out:&mut impl Write, fields:[Field;files_browser_view::FIELD_ROWS.len()])->io::Result<()> {
 for field in fields {
  let b=field.bytes();
  out.write_all(&[b.len()as u8])?;
  out.write_all(b)?;
 }
 Ok(())
}
fn main()->io::Result<()> {
 let mut out=io::BufWriter::new(io::stdout().lock());
 let fixture=b"f:file2\nf:file10\nf:Alpha.TXT\nd:docs\nf:z\n";
 let mut count=0u32;
 for order in 0..9 { for scope in [Scope::All,Scope::Files,Scope::Folders] {
  for matching in 0..4 {for query in [b"".as_slice(),b"file",b"TXT",b"docs",b"missing"] {
   let mut b=Browser::new();let st=ListingStatus::refresh(&mut b,fixture);
   assert!(st==ListingStatus::Ready);
   b.remember();b.toggle_shortlist();b.save_view();
   for _ in 0..order {b.cycle_order();}
   for _ in 0..matching {b.cycle_matching();}
   b.set_scope(scope);
   for &key in query {b.filter_key(key);}
   for delta in [0,1,2,-1,-4]{
    b.move_by(delta);
    for edit in [false,true]{
     emit(&mut out,files_browser_view::fields(&b,st,edit,b" "))?;
     count+=1;
    }
    emit(&mut out,extra_fields::render(&b,Page::Details))?;count+=1;
    emit(&mut out,files_browser_view::overview_fields(&b,st))?;count+=1;
    for page in 0..3 {emit(&mut out,files_browser_view::sort_mode_fields(&b,st,page))?;count+=1;}
    emit(&mut out,files_browser_view::bookmark_fields(&b,st,b" "))?;count+=1;
    emit(&mut out,files_browser_view::shortlist_fields(&b,st,b" "))?;count+=1;
    emit(&mut out,files_browser_view::saved_view_fields(&b,st,b" "))?;count+=1;
    emit(&mut out,files_browser_view::saved_view_preview_fields(&b,st))?;count+=1;
    emit(&mut out,files_browser_view::saved_view_criteria_fields(&b))?;count+=1;
    emit(&mut out,files_browser_view::saved_view_impact_fields(&b,st))?;count+=1;
   }
   // Metadata-only reviews: the same exact rendered labels also drive
   // contextual pointer actions, including unavailable/empty states.
   for page in [false,true]{
    emit(&mut out,files_browser_view::entry_rule_fields(&b,st,page,b" "))?;count+=1;
   }
   emit(&mut out,files_browser_view::shortlist_batch_fields(b.shortlist_plan(),st))?;count+=1;
   emit(&mut out,files_browser_view::shortlist_help_fields())?;count+=1;
   for shown in [true,false]{
    emit(&mut out,files_browser_view::saved_view_entry_fields(&b,st,shown,0))?;count+=1;
   }
   for clear in [false,true]{for done in [false,true]{
    emit(&mut out,files_browser_view::saved_view_change_fields(&b,st,clear,done))?;count+=1;
   }}
   for cursor in 0..3{
    emit(&mut out,files_browser_view::extension_group_fields(&b,st,cursor))?;count+=1;
   }
   // Exact retained saved view, then potentially stale selections.
   let _=b.apply_view();
   emit(&mut out,files_browser_view::fields(&b,st,false,b" "))?;count+=1;
   let st=ListingStatus::refresh(&mut b,b"f:../bad\n");
   assert!(st==ListingStatus::Unavailable);
   emit(&mut out,files_browser_view::fields(&b,st,false,b" "))?;count+=1;
  }}
 }}
 // Native shortlist priority pages, including complete names.
 let mut b=Browser::new();let ready=ListingStatus::refresh(&mut b,b"f:123456789012345\nf:b\nd:docs\n");
 b.apply_shortlist_plan(b.shortlist_plan());
 for from in 0..3{b.focus_shortlist_row(from);
  for to in 0..3{emit(&mut out,files_browser_view::shortlist_order_fields(b.order_shortlist_plan().unwrap().with_destination(to)))?;count+=1;}
 }
 b.capture_listing_baseline();b.refresh(b"f:b\nf:docs\nf:new\n").unwrap();
 for i in [0,1,2,99]{emit(&mut out,files_browser_view::listing_change_fields(&b,ready,i))?;count+=1;}
 emit(&mut out,files_browser_view::listing_change_summary_fields(&b,ready))?;count+=1;
 // Reader routes use actual bounded snapshots; never a guest or disk claim.
 let binary:Vec<_>=(0..=128u8).collect();
 for bytes in [b"".as_slice(),b"alpha Alpha alphabet alpha\n",b"abcdefghijklmnopqrstuvwxyz",binary.as_slice()]{
  let mut r=Reader::new();r.load(bytes,false);
  let pages=[Page::Reader,Page::ReaderInfo,Page::ReaderLines,Page::ReaderLineList(0,files_browser::reader::lines::LineFilter::All),Page::ReaderLineRange(0,files_browser::reader::lines::LineFilter::All),Page::ReaderHelp,Page::ReaderMore,Page::ReaderJump,
      Page::ReaderTrail(0),Page::ReaderSearch,Page::ReaderSearchRules(0),Page::ReaderSearchRules(1),Page::ReaderSearchRules(2),
      Page::ReaderMatches,Page::ReaderMatchRange,Page::ReaderRange,Page::ReaderChecksum{range:false,from_range:false},
      Page::ReaderChecksum{range:true,from_range:true},Page::ReaderRangePreview(RangeEncoding::Hex,0,RangeSource::Marked),
      Page::ReaderRangePreview(RangeEncoding::Decimal,0,RangeSource::Marked),Page::ReaderCompare,Page::ReaderCompareInfo,Page::ReaderCompareChecksum,
      Page::ReaderCompareReplace,Page::ReaderCompareClear,Page::ReaderCompareRun,Page::ReaderCompareHelp,
      Page::ReaderCompareMore,Page::ReaderInspect,Page::ReaderInspectDetail,Page::ReaderInspectOccurrences,
      Page::ReaderInspectMark,Page::ReaderInspectRun,Page::ReaderInspectFilter,Page::ReaderInspectFilterMore,Page::ReaderInspectTotals,
      Page::ReaderInspectPercent,Page::ReaderInspectHelp];
  for page in pages{emit(&mut out,files_browser_view::reader_fields(&r,page,None,b" "))?;count+=1;}
  if !r.bytes().is_empty(){
   r.choose_jump(JumpUnit::Byte);r.digit(b'0');r.submit_jump();r.mark_range(false);
   let end=r.bytes().len()-1;
   r.choose_jump(JumpUnit::Byte);for k in end.to_string().bytes(){r.digit(k);}r.submit_jump();r.mark_range(true);
   r.begin_query();for key in b"alpha"{r.query_key(*key);}r.finish_query();r.begin_match_list();
   r.with_comparison(|m,b,c|{m.capture(b,c,false);m.set_filter(Filter::All,b)});
   r.with_inspector(|m,b|m.reconcile(b));
   for page in pages{emit(&mut out,files_browser_view::reader_fields(&r,page,None,b" "))?;count+=1;}
   for encoding in [RangeEncoding::Hex,RangeEncoding::Decimal]{
    for page in 0..r.range_window(encoding,0).unwrap().pages{
     emit(&mut out,files_browser_view::reader_fields(&r,Page::ReaderRangePreview(encoding,page,RangeSource::Marked),None,b" "))?;count+=1;
    }
   }
  }
 }
 // Complete logical-line previews for dense CRLF/LF, clipped tails,
 // blank and nontext snapshots. Every valid cursor plus one stale cursor.
 let mut split=[b'x';129];split[127]=b'\r';split[128]=b'\n';
 let mut crlf=[b'x';129];for pair in crlf[..128].chunks_exact_mut(2){pair.copy_from_slice(b"\r\n");}
 for bytes in [b"".as_slice(),b"\0",b"\n",b"abc\r\n\n\t012345678901234567890\nlast",
               &[b'\n';129],&[b'x';129],split.as_slice(),crlf.as_slice()]{
    let mut reader=Reader::new();reader.load(bytes,false);
    let total=reader.line_summary().map_or(0,|s|s.lines);
    emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderLines,None,b" "))?;count+=1;
    for index in 0..=total{
     emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderLineList(index,files_browser::reader::lines::LineFilter::All),None,b" "))?;count+=1;
     emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderLineRange(index,files_browser::reader::lines::LineFilter::All),None,b" "))?;count+=1;
     for encoding in [RangeEncoding::Hex,RangeEncoding::Decimal]{
        let pages=reader.line_window(index,encoding,0).map_or(0,|window|window.pages);
        for page in 0..=pages{
            let source=RangeSource::Line(index,files_browser::reader::lines::LineFilter::All);
            for view in [Page::ReaderRangePreview(encoding,page,source),Page::ReaderPreviewChecksum(encoding,page,source)]{
                emit(&mut out,files_browser_view::reader_fields(&reader,view,None,b" "))?;count+=1;
            }
        }
     }
    }
    use files_browser::reader::lines::LineFilter;
    for group in 0..2{
        emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderLineFilter(group,None),None,b" "))?;count+=1;
    }
    for filter in [LineFilter::Content,LineFilter::Empty,LineFilter::Lf,LineFilter::CrLf,LineFilter::NoBreak]{
        for rank in 0..=reader.filtered_line_count(filter){
            emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderLineList(rank,filter),None,b" "))?;count+=1;
            for group in 0..2{
                emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderLineFilter(group,Some((rank,filter))),None,b" "))?;count+=1;
            }
            if let Some((index,_))=reader.filtered_line(filter,rank){
                emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderLineRange(index,filter),None,b" "))?;count+=1;
            }
        }
    }
    for unit in [JumpUnit::Byte,JumpUnit::Row,JumpUnit::Percent,JumpUnit::Line]{
     for digits in [b"0".as_slice(),b"1",b"128",b"0010"]{
      reader.choose_jump(unit);for &key in digits{reader.digit(key);}
      emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderJump,None,b" "))?;count+=1;
     }
     reader.digit(8);emit(&mut out,files_browser_view::reader_fields(&reader,Page::ReaderJump,None,b" "))?;count+=1;
    }
 }
 // Query edits remain bounded and cancel restores the previous capture hit.
 for bytes in [b"alpha alpha".as_slice(),&[b'a';129],b"\0",b""]{
    let mut reader=Reader::new();reader.load(bytes,false);
    reader.begin_query();for &k in b"alpha"{reader.query_key(k);}reader.finish_query();reader.seek_match(false);
    reader.begin_query();
    emit(&mut out,files_browser_view::reader_fields(&reader,Page::Reader,None,b" "))?;count+=1;
    for &k in b"abcdefgh"{reader.query_key(k);}
    emit(&mut out,files_browser_view::reader_fields(&reader,Page::Reader,None,b" "))?;count+=1;
    assert!(!reader.finish_query());
    emit(&mut out,files_browser_view::reader_fields(&reader,Page::Reader,None,b" "))?;count+=1;
    reader.cancel_query();
    emit(&mut out,files_browser_view::reader_fields(&reader,Page::Reader,None,b" "))?;count+=1;
    reader.begin_query();for &k in b"abcdefgh"{reader.query_key(k);}reader.query_key(8);assert!(reader.finish_query());
    emit(&mut out,files_browser_view::reader_fields(&reader,Page::Reader,None,b" "))?;count+=1;
 }
 for bytes in [b"alpha\r\nalphabet\nbetaalpha\nALPHA".as_slice(),b"alpha",b"alpha\0alpha",&[b'a';129]]{
    let mut reader=Reader::new();reader.load(bytes,false);reader.begin_query();
    for &key in b"alpha"{reader.query_key(key);}reader.finish_query();
    for rule in [MatchRule::WholeLine,MatchRule::LineStart,MatchRule::LineEnd]{
       reader.change_rule(rule);
       for page in [Page::ReaderSearch,Page::ReaderSearchRules(2),Page::ReaderMatches]{
           emit(&mut out,files_browser_view::reader_fields(&reader,page,None,b" "))?;count+=1;
       }
    }
 }
 // Exact original-case byte views for matching, missing and clipped
 // captures, under both whole-snapshot and current-page search scopes.
 for bytes in [b"alpha Alpha ALPHA alphabet\n".as_slice(),b"alpha\0ALPHA",&[b'a';129],b""]{
    let mut reader=Reader::new();reader.load(bytes,false);
    for query in [b"a".as_slice(),b"alpha",b"missing"]{
        reader.clear_query();reader.begin_query();for &key in query{reader.query_key(key);}assert!(reader.finish_query());
        for case in [false,true]{
            reader.choose_case(case);
            for rule in [MatchRule::Anywhere,MatchRule::Word]{
                reader.change_rule(rule);
                for scoped in [false,true]{
                    reader.set_page_scope(scoped);reader.begin_match_list();reader.move_match_cursor(-999);
                    for _ in 0..reader.matches().max(1){
                        for encoding in [RangeEncoding::Hex,RangeEncoding::Decimal]{
                            let pages=reader.match_window(encoding,0).map_or(0,|window|window.pages);
                            for page in 0..=pages{
                                for view in [Page::ReaderRangePreview(encoding,page,RangeSource::Match),Page::ReaderPreviewChecksum(encoding,page,RangeSource::Match)]{
                                    emit(&mut out,files_browser_view::reader_fields(&reader,view,None,b" "))?;count+=1;
                                }
                            }
                        }
                        reader.move_match_cursor(1);
                    }
                }
            }
        }
    }
 }
 // Independently retain the exact run-preview fields for every edge
 // across whole-capture and deliberately clipped selected-range scopes.
 for bytes in [b"aaabaacaa".as_slice(),&[b'a';129],b"\0\0a\0\0",b""]{
    let mut reader=Reader::new();reader.load(bytes,false);
    for range in [false,true]{
      if range{
        if bytes.len()<3{continue;}
        reader.choose_jump(JumpUnit::Byte);reader.digit(b'1');reader.submit_jump();reader.mark_range(false);
        reader.choose_jump(JumpUnit::Byte);for key in (bytes.len()-2).to_string().bytes(){reader.digit(key);}
        reader.submit_jump();reader.mark_range(true);
        assert!(reader.set_inspection_scope(files_browser::reader::inspect::Scope::Range));
      }
      for value in [b'a',0,b'z']{
        reader.inspector.selected=value;reader.inspector.begin_occurrences();
        for forward in [true,false]{
          for _ in 0..4{
            for page in [Page::ReaderInspectOccurrences,Page::ReaderInspectMark,Page::ReaderInspectRun]{
              emit(&mut out,files_browser_view::reader_fields(&reader,page,None,b" "))?;count+=1;
            }
            reader.with_inspector(|m,b|m.step_run(b,forward));
          }
        }
      }
    }
 }
 // Retain exact new input-recovery and nonmutating result-preview
 // fields, including a real matching 15-byte prefix and refreshed type.
 {
  use files_browser::FilterDraft;
  let mut b=Browser::new();let st=ListingStatus::refresh(&mut b,b"f:abcdefghijklmno\nd:docs\nf:readme\n");
  assert!(st==ListingStatus::Ready);let mut draft=FilterDraft::begin(&b);
  for &key in b"abcdefghijklmnop"{draft.edit(&mut b,key);}
  assert!(draft.rejected());emit(&mut out,files_browser_view::rejected_filter_fields(&b))?;count+=1;
  draft.edit(&mut b,8);assert!(!draft.rejected());emit(&mut out,files_browser_view::fields(&b,st,true,b" "))?;count+=1;
  draft.edit(&mut b,0x0e);emit(&mut out,files_browser_view::fields(&b,st,true,b" "))?;count+=1;
  draft.edit(&mut b,0x10);
  emit(&mut out,files_browser_view::jump_result_fields(&b,st,b" "))?;count+=1;
  assert!(b.preview_result_edge(true));emit(&mut out,files_browser_view::jump_result_fields(&b,st,b" "))?;count+=1;
  assert!(b.preview_result_edge(false));emit(&mut out,files_browser_view::jump_result_fields(&b,st,b" "))?;count+=1;
  b.clear_result_jump();for &key in b"029"{b.edit_result_jump(key);}
  assert!(b.result_jump_rejected());emit(&mut out,files_browser_view::jump_result_fields(&b,st,b" "))?;count+=1;
  b.edit_result_jump(8);emit(&mut out,files_browser_view::jump_result_fields(&b,st,b" "))?;count+=1;
  b.refresh(b"f:abcdefghijklmno\nf:docs\nf:readme\n").unwrap();
  emit(&mut out,files_browser_view::jump_result_fields(&b,st,b" "))?;count+=1;
 }
 out.flush()?;
 eprintln!("{count} native Files field sets");
 Ok(())
}
