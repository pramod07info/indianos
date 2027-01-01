//! Exact logical lines over the already validated, bounded Files snapshot.
//! CRLF consumes both separator bytes; no extra empty line is invented at EOF.
use super::{Span,TEXT_WIDTH,HEX_WIDTH};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Ending{Lf,CrLf,Final,Clipped}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Line{pub content:Span,pub ending:Ending}
impl Line{
    pub fn bytes(self)->usize{self.content.range().len()}
    pub fn display_rows(self)->usize{self.bytes().div_ceil(TEXT_WIDTH).max(1)}
}
/// Logical line filters operate on recorded LF/CRLF boundaries, not the
/// wrapped display rows. A zero-byte clipped tail is never a complete blank.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum LineFilter { All, Content, Empty, Lf, CrLf, NoBreak }
impl LineFilter {
    pub fn accepts(self,line:Line)->bool {
        match self{
            Self::All=>true,
            Self::Content=>line.bytes()!=0,
            Self::Empty=>line.bytes()==0&&line.ending!=Ending::Clipped,
            Self::Lf=>line.ending==Ending::Lf,
            Self::CrLf=>line.ending==Ending::CrLf,
            Self::NoBreak=>matches!(line.ending,Ending::Final|Ending::Clipped),
        }
    }
}
pub struct Lines<'a>{bytes:&'a[u8],start:usize,clipped:bool}
impl<'a> Lines<'a>{
    pub fn new(bytes:&'a[u8],clipped:bool)->Self{Self{bytes,start:0,clipped}}
}
impl Iterator for Lines<'_>{
    type Item=Line;
    fn next(&mut self)->Option<Line>{
        let start=self.start;
        if start>=self.bytes.len(){return None;}
        let end=self.bytes[start..].iter().position(|&b|b==b'\n').map_or(self.bytes.len(),|n|start+n);
        let cr=end>start&&self.bytes[end-1]==b'\r';
        let content_end=end-usize::from(cr);
        let ending=if end<self.bytes.len(){if cr{Ending::CrLf}else{Ending::Lf}}
            else if self.clipped{Ending::Clipped}else{Ending::Final};
        self.start=end+1;
        Some(Line{content:Span{start:start as u8,end:content_end as u8},ending})
    }
}
/// The canonical visual row stream. Consumers that only need a rank,
/// count or three-row page never need the complete 128-span array.
pub(super) enum Rows<'a>{
    Hex{len:usize,start:usize},
    Text{lines:Lines<'a>,pending:Option<Span>},
}
impl<'a> Rows<'a>{
    pub(super) fn new(bytes:&'a[u8],clipped:bool,hex:bool)->Self{
        if hex{Self::Hex{len:bytes.len(),start:0}}
        else{Self::Text{lines:Lines::new(bytes,clipped),pending:None}}
    }
}
impl Iterator for Rows<'_>{
    type Item=Span;
    fn next(&mut self)->Option<Span>{
        match self{
            Self::Hex{len,start}=>{
                if *start>=*len{return None;}
                let end=(*start+HEX_WIDTH).min(*len);let row=Span{start:*start as u8,end:end as u8};
                *start=end;Some(row)
            }
            Self::Text{lines,pending}=>{
                let content=pending.take().or_else(||lines.next().map(|line|line.content))?;
                let end=(content.start()+TEXT_WIDTH).min(usize::from(content.end))as u8;
                if end<content.end{*pending=Some(Span{start:end,end:content.end});}
                Some(Span{start:content.start,end})
            }
        }
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct LineSummary{
    pub lines:usize,pub lf:usize,pub crlf:usize,pub empty:usize,pub tabs:usize,
    pub longest:usize,pub longest_index:Option<usize>,pub display_rows:usize,pub partial:bool,
}
pub fn summary(bytes:&[u8],clipped:bool)->LineSummary{
    let mut result=LineSummary::default();
    for line in Lines::new(bytes,clipped){
        if result.longest_index.is_none()||line.bytes()>result.longest{result.longest_index=Some(result.lines);result.longest=line.bytes();}
        result.lines+=1;
        match line.ending{
            Ending::Lf=>result.lf+=1,Ending::CrLf=>result.crlf+=1,
            Ending::Clipped=>result.partial=true,Ending::Final=>{},
        }
        if line.bytes()==0&&line.ending!=Ending::Clipped{result.empty+=1;}
        result.display_rows+=line.display_rows();
    }
    result.tabs=bytes.iter().filter(|&&b|b==b'\t').count();
    result
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn logical_lines_report_complete_and_partial_capture_without_inventing_empty_end(){
        assert_eq!(summary(b"",false),LineSummary::default());
        let bytes=b"abc\r\n\n\t012345678901234567890\nlast";
        let result=summary(bytes,false);
        assert_eq!(result,LineSummary{lines:4,lf:2,crlf:1,empty:1,tabs:1,longest:22,longest_index:Some(2),display_rows:5,partial:false});
        let lines:Vec<_>=Lines::new(bytes,false).collect();
        assert_eq!(lines.iter().map(|l|l.ending).collect::<Vec<_>>(),[Ending::CrLf,Ending::Lf,Ending::Lf,Ending::Final]);
        assert_eq!(&bytes[lines[3].content.range()],b"last");
        assert_eq!(summary(b"a\n",false).lines,1);
        assert_eq!(summary(b"\r\n",false).empty,1);
        assert_eq!(summary(b"a\n",true).partial,false); // clipped on a full separator
        assert_eq!(summary(b"a\n\r",true),LineSummary{lines:2,lf:1,crlf:0,empty:0,tabs:0,longest:1,longest_index:Some(0),display_rows:2,partial:true});
        assert_eq!(Lines::new(b"abc\r",true).next().unwrap().content.range(),0..3);
    }
    #[test]
    fn all_128_byte_line_metrics_match_independent_stream_oracle(){
        for len in 0..=128{
            for kind in 0..5{
                let data:Vec<_>=(0..len).map(|i|match kind{
                    0=>b'a',1=>b'\n',2=>if i%2==0{b'\r'}else{b'\n'},
                    3=>if i%21==20{b'\n'}else{b'x'},
                    _=>if i%7==0{b'\n'}else if i%3==0{b'\t'}else{b'z'},
                }).collect();
                for clipped in [false,true]{
                    // The reader only accepts a trailing CR when its next-byte
                    // sentinel verifies LF, so exclude complete lone CR tails.
                    if !clipped&&data.last()==Some(&b'\r'){continue;}
                    let mut expected=LineSummary::default();let mut start=0;
                    for (i,&b) in data.iter().enumerate(){
                        if b!=b'\n'{continue;}
                        let cr=i>start&&data[i-1]==b'\r';
                        let n=i-start-usize::from(cr);
                        if expected.longest_index.is_none()||n>expected.longest{expected.longest_index=Some(expected.lines);expected.longest=n;}
                        expected.lines+=1;expected.crlf+=usize::from(cr);expected.lf+=usize::from(!cr);
                        expected.empty+=usize::from(n==0);
                        expected.display_rows+=(n.max(1)+19)/20;start=i+1;
                    }
                    if start<data.len(){
                        let n=data.len()-start-usize::from(data.last()==Some(&b'\r'));
                        if expected.longest_index.is_none()||n>expected.longest{expected.longest_index=Some(expected.lines);expected.longest=n;}
                        expected.lines+=1;
                        expected.display_rows+=(n.max(1)+19)/20;expected.partial=clipped;
                    }
                    expected.tabs=data.iter().filter(|&&b|b==b'\t').count();
                    assert_eq!(summary(&data,clipped),expected,"{kind} {len} {clipped}");
                }
            }
        }
    }
}
