//! Isolated layout of a bounded document in native 20-cell text lanes.
//! No renderer, storage access, or kernel authority.
use super::{BODY_LIMIT,body_bytes_valid};
pub const ROW_WIDTH:usize=20;
pub const PAGE_ROWS:usize=2;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum End{Soft,Hard,Document}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Row{pub start:u8,pub end:u8,pub kind:End}
const EMPTY:Row=Row{start:0,end:0,kind:End::Document};
#[derive(Clone,Copy)]
pub struct Layout{rows:[Row;BODY_LIMIT+1],count:usize,length:usize}
impl Layout{
    pub fn new(bytes:&[u8])->Option<Self>{
        if !body_bytes_valid(bytes){return None;}
        let mut out=Self{rows:[EMPTY;BODY_LIMIT+1],count:0,length:bytes.len()};
        let mut start=0usize;
        loop{
            let logical_end=bytes[start..].iter().position(|&b|b==b'\n')
                .map_or(bytes.len(),|offset|start+offset);
            let end=(start+ROW_WIDTH).min(logical_end);
            let kind=if end<logical_end{End::Soft}
                else if logical_end<bytes.len(){End::Hard}
                else{End::Document};
            out.rows[out.count]=Row{start:start as u8,end:end as u8,kind};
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
}
