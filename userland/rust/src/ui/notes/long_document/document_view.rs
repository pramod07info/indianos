//! Isolated layout of a bounded document in native 20-cell text lanes.
//! No renderer, storage access, or kernel authority.
use super::{BODY_LIMIT,supported_text_bytes,fragmented::MAX_DOCUMENT};
pub const ROW_WIDTH:usize=20;
pub const PAGE_ROWS:usize=2;

/// Locate one insertion offset directly in the already validated draft.
/// This bounded prefix scan needs no materialized 257-row layout on the
/// stack; for a shared soft-wrap boundary, the next visible row owns it.
pub(super) fn locate_direct(bytes:&[u8],offset:usize)->Option<(usize,usize)>{
    if offset>bytes.len(){return None;}
    let mut row=0usize;let mut start=0usize;
    for i in 0..offset{
        if bytes[i]==b'\n'||(i+1-start==ROW_WIDTH&&i+1<bytes.len()&&bytes[i+1]!=b'\n'){
            row+=1;start=i+1;
        }
    }
    Some((row,offset-start))
}


#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum End{Soft,Hard,Document}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Row{pub start:u16,pub end:u16,pub kind:End}
const EMPTY:Row=Row{start:0,end:0,kind:End::Document};

/// Iterate bounded, already validated document rows without allocating a
/// table for every possible LF. A real newline at cell 20 is Hard, not
/// a soft wrap followed by an extra empty row.
pub(super) struct RowStream<'a>{bytes:&'a [u8],next:Option<usize>}
impl<'a> RowStream<'a>{
    pub(super) fn new(bytes:&'a [u8])->Self{Self{bytes,next:Some(0)}}
}
impl Iterator for RowStream<'_>{
    type Item=Row;
    fn next(&mut self)->Option<Row>{
        let start=self.next?;
        let tail=&self.bytes[start..];
        let scan=&tail[..tail.len().min(ROW_WIDTH+1)];
        let (end,kind)=if let Some(lf)=scan.iter().position(|&b|b==b'\n'){
            (start+lf,End::Hard)
        }else if tail.len()>ROW_WIDTH{(start+ROW_WIDTH,End::Soft)}
        else{(self.bytes.len(),End::Document)};
        self.next=match kind{End::Soft=>Some(end),End::Hard=>Some(end+1),End::Document=>None};
        Some(Row{start:start as u16,end:end as u16,kind})
    }
}

/// Fixed two-row view and the exact document total. The old materialized
/// layout is retained as an independent reference in local tests.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) struct StreamPage{
    pub start:usize,pub rows:[Option<Row>;PAGE_ROWS],pub total:usize,
}
pub(super) fn stream_page(bytes:&[u8],start:usize)->StreamPage{
    let mut page=StreamPage{start,rows:[None;PAGE_ROWS],total:0};
    let mut last=EMPTY;
    for (index,row) in RowStream::new(bytes).enumerate(){
        if let Some(slot)=index.checked_sub(start).filter(|&i|i<PAGE_ROWS){
            page.rows[slot]=Some(row);
        }
        page.total=index+1;last=row;
    }
    if start>=page.total{
        page.start=page.total-1;page.rows=[Some(last),None];
    }
    page
}
#[inline(never)]
pub(super) fn stream_count(bytes:&[u8])->usize{RowStream::new(bytes).count()}
pub(super) fn stream_offset(bytes:&[u8],row:usize,column:usize)->Option<usize>{
    let span=RowStream::new(bytes).nth(row)?;
    if column>usize::from(span.end-span.start){return None;}
    Some(usize::from(span.start)+column)
}
#[derive(Clone,Copy)]
pub struct BoundedLayout<const ROWS:usize>{rows:[Row;ROWS],count:usize,length:usize}
/// Existing native editor keeps its 40-byte limit and exact two-row behavior.
pub type Layout=BoundedLayout<{BODY_LIMIT+1}>;
/// Larger candidate uses the same wrapping/caret algorithm, with u16 offsets
/// so byte 256 and the trailing empty row cannot wrap or disappear.
pub type LargerLayout=BoundedLayout<{MAX_DOCUMENT+1}>;
impl<const ROWS:usize> BoundedLayout<ROWS>{
    pub fn new(bytes:&[u8])->Option<Self>{
        if bytes.len()>=ROWS||bytes.len()>u16::MAX as usize||!supported_text_bytes(bytes){return None;}
        let mut out=Self{rows:[EMPTY;ROWS],count:0,length:bytes.len()};
        let mut start=0usize;
        loop{
            let logical_end=bytes[start..].iter().position(|&b|b==b'\n')
                .map_or(bytes.len(),|offset|start+offset);
            let end=(start+ROW_WIDTH).min(logical_end);
            let kind=if end<logical_end{End::Soft}
                else if logical_end<bytes.len(){End::Hard}
                else{End::Document};
            out.rows[out.count]=Row{start:start as u16,end:end as u16,kind};
            out.count+=1;
            if kind==End::Document{break;}
            start=end+usize::from(kind==End::Hard);
        }
        Some(out)
    }
    pub fn rows(&self)->&[Row]{&self.rows[..self.count]}
    /// At a shared soft-wrap boundary use the next visible row; a cursor
    /// before an actual LF stays at the previous row's end.
    pub fn locate(&self,offset:usize)->Option<(usize,usize)>{
        if offset>self.length{return None;}
        self.rows().iter().rposition(|r|usize::from(r.start)<=offset)
            .map(|row|(row,offset-usize::from(self.rows[row].start)))
    }
    pub fn offset(&self,row:usize,column:usize)->Option<usize>{
        let span=self.rows().get(row)?;
        let width=usize::from(span.end-span.start);
        if column>width{return None;}
        Some(usize::from(span.start)+column)
    }
    /// The two-row viewport containing the cursor. More hard line breaks
    /// do not delete text: the caller can navigate every page.
    pub fn page(&self,cursor:usize)->Option<(usize,&[Row])>{
        let (row,_)=self.locate(cursor)?;
        let start=(row/PAGE_ROWS)*PAGE_ROWS;
        Some((start,&self.rows()[start..(start+PAGE_ROWS).min(self.count)]))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn streamed_rows_match_independent_materialized_layout_at_every_single_break(){
        for n in 0..=256{
            for split in 0..=n{
                let mut bytes=[b'x';256];
                if split<n{bytes[split]=b'\n';}
                let text=&bytes[..n];let expected=LargerLayout::new(text).unwrap();
                assert_eq!(RowStream::new(text).collect::<Vec<_>>(),expected.rows());
            }
        }
        for text in [&[b'\n';256][..],b"abcdefghijklmnopqrstZ\n\nspaces  and hard rows\n",&[b'x';256][..]]{
            assert_eq!(RowStream::new(text).collect::<Vec<_>>(),LargerLayout::new(text).unwrap().rows());
        }
    }
    #[test]
    fn streamed_page_total_visible_rows_and_pointer_offsets_match_full_layout(){
        for text in [b"".as_slice(),b"one\n",b"abcdefghijklmnopqrst\nsecond line here   ",&[b'x';256],&[b'\n';256],b"abcdefghijklmnopqrstZ\n\nspaces  and hard rows\n"]{
            let complete=LargerLayout::new(text).unwrap();
            for requested in 0..=complete.rows().len()+3{
                let page=stream_page(text,requested);let start=requested.min(complete.rows().len()-1);
                assert_eq!(page.start,start);assert_eq!(page.total,complete.rows().len());
                for slot in 0..PAGE_ROWS{assert_eq!(page.rows[slot],complete.rows().get(start+slot).copied());}
            }
            for row in 0..=complete.rows().len(){for col in 0..=21{
                assert_eq!(stream_offset(text,row,col),complete.offset(row,col));
            }}
            assert_eq!(stream_offset(text,0,usize::MAX),None);
            assert_eq!(stream_offset(text,usize::MAX,0),None);
            let last=stream_page(text,usize::MAX);
            assert_eq!(last.rows,[complete.rows().last().copied(),None]);
        }
    }
    #[test]
    fn direct_navigation_matches_complete_layout_at_every_offset(){
        for text in [b"".as_slice(),b"abc",b"abcdefghijklmnopqrst\nsecond line here   ",&[b'x';256],&[b'\n';256],b"abcdefghijklmnopqrstZ\n\nspaces  and hard rows\n"]{
            let layout=LargerLayout::new(text).unwrap();
            for offset in 0..=text.len(){assert_eq!(locate_direct(text,offset),layout.locate(offset));}
            assert_eq!(locate_direct(text,text.len()+1),None);
        }
    }
    #[test]
    #[ignore = "explicit host-only timing; never used for guest acceptance"]
    fn compare_direct_navigation_work_against_materialized_layout(){
        use std::{hint::black_box,time::Instant};
        for (name,text) in [("soft",&[b'x';256][..]),("hard",&[b'\n';256][..])]{
            let loops=40_000usize;
            let start=Instant::now();let mut a=0usize;
            for i in 0..loops{
                let (row,col)=black_box(LargerLayout::new(black_box(text))).unwrap().locate(black_box(i%257)).unwrap();
                a=a.wrapping_add(row*301+col);
            }
            let layout=start.elapsed();
            let start=Instant::now();let mut b=0usize;
            for i in 0..loops{
                let (row,col)=locate_direct(black_box(text),black_box(i%257)).unwrap();
                b=b.wrapping_add(row*301+col);
            }
            let direct=start.elapsed();
            assert_eq!(a,b);
            println!("{name}: materialized={}us direct={}us checksum={a}",layout.as_micros(),direct.as_micros());
        }
    }
    #[test]
    fn hard_newlines_and_soft_boundary_choose_the_correct_caret_row(){
        let doc=b"abcdefghijklmnopqrst\nsecond line here   ";
        let l=Layout::new(doc).unwrap();
        assert_eq!(l.rows(),&[Row{start:0,end:20,kind:End::Hard},Row{start:21,end:40,kind:End::Document}]);
        assert_eq!(l.locate(20),Some((0,20)));
        assert_eq!(l.locate(21),Some((1,0)));
        assert_eq!(l.locate(40),Some((1,19)));
        let l=Layout::new(&[b'a';40]).unwrap();
        assert_eq!(l.rows()[0].kind,End::Soft);
        assert_eq!(l.locate(20),Some((1,0)));
        assert_eq!(l.locate(40),Some((1,20)));
        assert_eq!(l.offset(1,21),None);
        assert_eq!(l.locate(41),None);
    }
    #[test]
    fn reconstruct_every_one_break_placement_and_boundary_cursor_exactly(){
        for n in 0..=40usize{
            for split in 0..=n{
                let mut bytes=[b'x';40];
                if split<n{bytes[split]=b'\n';}
                let bytes=&bytes[..n];
                let l=Layout::new(bytes).unwrap();
                let mut reconstructed=[0u8;40];let mut count=0;
                for r in l.rows(){
                    let span=&bytes[usize::from(r.start)..usize::from(r.end)];
                    reconstructed[count..count+span.len()].copy_from_slice(span);
                    count+=span.len();
                    if r.kind==End::Hard{reconstructed[count]=b'\n';count+=1;}
                }
                assert_eq!(&reconstructed[..count],bytes);
                for i in 0..=n{
                    let (row,col)=l.locate(i).unwrap();
                    assert_eq!(l.offset(row,col),Some(i));
                    let (base,page)=l.page(i).unwrap();
                    assert!(page.len()<=2&&row>=base&&row<base+page.len());
                }
            }
        }
        let l=Layout::new(&[b'\n';40]).unwrap();
        assert_eq!(l.rows().len(),41);assert_eq!(l.locate(40),Some((40,0)));
        assert_eq!(l.page(40).unwrap().0,40);
        assert!(Layout::new(&[b'a';41]).is_none());
        assert!(Layout::new(b"invalid\0").is_none());
    }
    #[test]
    fn larger_layout_reuses_wrap_and_caret_contract_without_u8_truncation(){
        let mut bytes=[b'x';MAX_DOCUMENT];
        for (i,byte) in bytes.iter_mut().enumerate(){
            *byte=if i%19==18{b'\n'}else{32+(i%95) as u8};
        }
        bytes[255]=b' ';
        for length in 0..=MAX_DOCUMENT{
            let l=LargerLayout::new(&bytes[..length]).unwrap();
            let mut reconstructed=[0;MAX_DOCUMENT];let mut used=0;
            for r in l.rows(){
                let span=&bytes[usize::from(r.start)..usize::from(r.end)];
                reconstructed[used..used+span.len()].copy_from_slice(span);used+=span.len();
                if r.kind==End::Hard{reconstructed[used]=b'\n';used+=1;}
            }
            assert_eq!(&reconstructed[..used],&bytes[..length]);
            for offset in 0..=length{
                let (row,col)=l.locate(offset).unwrap();
                assert_eq!(l.offset(row,col),Some(offset));
                let (start,page)=l.page(offset).unwrap();
                assert!(row>=start&&row<start+page.len()&&page.len()<=2);
            }
        }
        let all=LargerLayout::new(&[b'\n';MAX_DOCUMENT]).unwrap();
        assert_eq!(all.rows().len(),257);
        assert_eq!(all.locate(256),Some((256,0)));
        assert_eq!(all.offset(256,0),Some(256));
        assert_eq!(all.page(256).unwrap().0,256);
        assert_eq!(all.rows()[256].end,256);
        let wrapped=LargerLayout::new(&[b'x';MAX_DOCUMENT]).unwrap();
        assert_eq!(wrapped.locate(256),Some((12,16)));
        assert!(LargerLayout::new(&[b'x';MAX_DOCUMENT+1]).is_none());
        assert!(LargerLayout::new(b"x\0").is_none());
        assert!(Layout::new(&[b'x';41]).is_none());
    }

}
