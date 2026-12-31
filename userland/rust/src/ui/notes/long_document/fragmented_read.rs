//! Candidate Q3/D3 complete bounded document read exchange. A classified
//! snapshot is assembled in the broker only after authorized held-handle
//! reads and close. The client cannot edit a prefix from an incomplete,
//! mismatched or malformed reply. No production dispatch is introduced.

use super::{fragmented::{Frame,Header,Mode,Packets,Stage,Event},note_name,
    snapshot::{Snapshot,Text},Name,WIRE_BYTES,NAME_LIMIT};

const DATA_AT:usize=16;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Query{name:Name,id:u64}
impl Query{
    pub fn new(name:Name,id:u64)->Option<Self>{
        if id==0{return None;}
        Some(Self{name:note_name(name.as_bytes())?,id})
    }
    pub fn name(self)->Name{self.name}
    pub fn id(self)->u64{self.id}
    pub fn encode(self)->[u8;WIRE_BYTES]{
        let mut wire=[0;WIRE_BYTES];wire[..2].copy_from_slice(b"Q3");
        let name=self.name.as_bytes();wire[2]=1;wire[3]=name.len() as u8;
        wire[8..16].copy_from_slice(&self.id.to_le_bytes());
        wire[DATA_AT..DATA_AT+name.len()].copy_from_slice(name);
        wire
    }
    pub fn decode(wire:&[u8])->Option<Self>{
        if wire.len()!=WIRE_BYTES||&wire[..2]!=b"Q3"||wire[2]!=1||
            wire[4..8]!=[0;4]{return None;}
        let len=usize::from(wire[3]);
        if len==0||len>NAME_LIMIT||wire[DATA_AT+len..].iter().any(|&b|b!=0){return None;}
        let id=u64::from_le_bytes(wire[8..16].try_into().ok()?);
        Self::new(note_name(&wire[DATA_AT..DATA_AT+len])?,id)
    }
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum Status{Text,Empty,TooLong,Unsupported,Unavailable}
impl Status{
    fn code(self)->u8{
        match self{Self::Text=>0x11,Self::Empty=>0x12,Self::TooLong=>0x13,
            Self::Unsupported=>0x14,Self::Unavailable=>0x15}
    }
    fn decode(code:u8)->Option<Self>{
        match code{0x11=>Some(Self::Text),0x12=>Some(Self::Empty),0x13=>Some(Self::TooLong),
            0x14=>Some(Self::Unsupported),0x15=>Some(Self::Unavailable),_=>None}
    }
    fn of(snapshot:&Snapshot)->Self{
        match snapshot{Snapshot::Text(_)=>Self::Text,Snapshot::Empty=>Self::Empty,
            Snapshot::TooLong=>Self::TooLong,Snapshot::Unsupported=>Self::Unsupported,
            Snapshot::Unavailable=>Self::Unavailable}
    }
    fn nontext(self)->Option<Snapshot>{
        match self{Self::Text=>None,Self::Empty=>Some(Snapshot::Empty),
            Self::TooLong=>Some(Snapshot::TooLong),Self::Unsupported=>Some(Snapshot::Unsupported),
            Self::Unavailable=>Some(Snapshot::Unavailable)}
    }
}

/// Reuse the canonical staging packet layout only for exact text bytes.
/// D3 is a reply-only family, distinct from both N3 mutations and Q3 reads.
pub struct ReplyPackets<'a>{query:Query,status:Status,text:Option<Packets<'a>>,first:bool,done:bool}
impl<'a> ReplyPackets<'a>{
    pub fn new(query:Query,snapshot:&'a Snapshot)->Self{
        let text=if let Snapshot::Text(text)=snapshot{
            // Mode is an internal assembly marker, never a write request.
            Some(Packets::new(Mode::Create,query.name,query.id,text.as_bytes()).expect("snapshot invariant"))
        }else{None};
        Self{query,status:Status::of(snapshot),text,first:true,done:false}
    }
}
impl Iterator for ReplyPackets<'_>{
    type Item=[u8;WIRE_BYTES];
    fn next(&mut self)->Option<Self::Item>{
        if self.done{return None;}
        let mut packet=if let Some(packets)=&mut self.text{
            packets.next()?
        }else if self.first{
            self.query.encode()
        }else{self.done=true;Frame::Commit(self.query.id).encode()?};
        packet[..2].copy_from_slice(b"D3");
        if self.first{packet[2]=self.status.code();self.first=false;}
        Some(packet)
    }
}

enum State{Fresh,Text,NonText(Status),Complete(Snapshot),Poisoned}
pub struct ReadReceipt{query:Query,state:State,stage:Stage}
impl ReadReceipt{
    pub fn new(query:Query)->Self{Self{query,state:State::Fresh,stage:Stage::new()}}
    fn poison(&mut self)->bool{
        self.state=State::Poisoned;self.stage.cancel();false
    }
    pub fn observe(&mut self,wire:&[u8])->bool{
        if wire.len()!=WIRE_BYTES||&wire[..2]!=b"D3"{return self.poison();}
        let mut packet=[0u8;WIRE_BYTES];packet.copy_from_slice(wire);
        match self.state{
            State::Fresh=>{
                let Some(status)=Status::decode(packet[2])else{return self.poison();};
                let length=usize::from(u16::from_le_bytes(packet[4..6].try_into().unwrap()));
                packet[..2].copy_from_slice(b"Q3");packet[2]=1;packet[4..6].fill(0);
                if Query::decode(&packet)!=Some(self.query){return self.poison();}
                if status==Status::Text{
                    let Some(header)=Header::new(Mode::Create,self.query.name,self.query.id,length)
                        else{return self.poison();};
                    let begin=Frame::Begin(header).encode().expect("header invariant");
                    if self.stage.observe(&begin)!=(Event::Staged{next_offset:0}){return self.poison();}
                    self.state=State::Text;
                }else{
                    if length!=0{return self.poison();}
                    self.state=State::NonText(status);
                }
                true
            },
            State::Text=>{
                packet[..2].copy_from_slice(b"N3");
                if !matches!(Frame::decode(&packet),Some(Frame::Data(_)|Frame::Commit(_))){
                    return self.poison();
                }
                match self.stage.observe(&packet){
                    Event::Staged{..}=>true,
                    Event::Ready=>{
                        let Some(ready)=self.stage.take_ready()else{return self.poison();};
                        let Some(text)=Text::new(ready.bytes())else{return self.poison();};
                        self.state=State::Complete(Snapshot::Text(text));true
                    },
                    Event::Rejected=>self.poison(),
                }
            },
            State::NonText(status)=>{
                packet[..2].copy_from_slice(b"N3");
                if Frame::decode(&packet)!=Some(Frame::Commit(self.query.id)){return self.poison();}
                self.state=State::Complete(status.nontext().expect("status invariant"));true
            },
            State::Complete(_)|State::Poisoned=>self.poison(),
        }
    }
    pub fn is_complete(&self)->bool{matches!(self.state,State::Complete(_))}
    pub fn finish(self)->Snapshot{
        match self.state{State::Complete(snapshot)=>snapshot,_=>Snapshot::Unavailable}
    }
}

#[cfg(test)]
mod tests{
    extern crate std;
    use std::vec::Vec;
    use super::*;
    fn query()->Query{Query::new(Name::parse(b"draft").unwrap(),7).unwrap()}
    #[test]
    fn exact_query_and_all_read_snapshot_lengths_and_statuses(){
        let q=query();
        assert_eq!(Query::decode(&q.encode()),Some(q));
        assert!(Query::new(q.name(),0).is_none());
        let mut body=[b'x';256];body[47]=b'\n';body[255]=b' ';
        let mut snapshots:Vec<_>=(1..=256).map(|n|Snapshot::Text(Text::new(&body[..n]).unwrap())).collect();
        snapshots.extend([Snapshot::Empty,Snapshot::TooLong,Snapshot::Unsupported,Snapshot::Unavailable]);
        for snapshot in snapshots{
            let frames:Vec<_>=ReplyPackets::new(q,&snapshot).collect();
            let count=if let Snapshot::Text(body)=snapshot{
                body.as_bytes().len().div_ceil(super::super::fragmented::CHUNK_BYTES)+2
            }else{2};
            assert_eq!(frames.len(),count);
            let mut read=ReadReceipt::new(q);
            for frame in &frames{assert!(read.observe(frame));assert_eq!(Frame::decode(frame),None);}
            assert_eq!(read.finish(),snapshot);
            let mut short=ReadReceipt::new(q);
            for frame in &frames[..frames.len()-1]{assert!(short.observe(frame));}
            assert_eq!(short.finish(),Snapshot::Unavailable);
        }
    }
    #[test]
    fn query_mutation_reply_mismatch_status_length_or_trailing_frames_are_never_editable(){
        let q=query();
        let snapshot=Snapshot::Text(Text::new(&[b'x';256]).unwrap());
        let frames:Vec<_>=ReplyPackets::new(q,&snapshot).collect();
        let mut wrong=ReadReceipt::new(Query::new(q.name(),8).unwrap());
        assert!(!wrong.observe(&frames[0]));assert_eq!(wrong.finish(),Snapshot::Unavailable);
        let mut wrong_name=ReadReceipt::new(Query::new(Name::parse(b"other").unwrap(),q.id()).unwrap());
        assert!(!wrong_name.observe(&frames[0]));assert_eq!(wrong_name.finish(),Snapshot::Unavailable);
        let mut bad=frames[0];bad[2]=0x12; // empty status with nonempty length
        let mut r=ReadReceipt::new(q);assert!(!r.observe(&bad));assert_eq!(r.finish(),Snapshot::Unavailable);
        let mut r=ReadReceipt::new(q);assert!(r.observe(&frames[0]));assert!(!r.observe(&frames[2]));
        assert_eq!(r.finish(),Snapshot::Unavailable);
        let mut r=ReadReceipt::new(q);for frame in &frames{assert!(r.observe(frame));}
        assert!(!r.observe(frames.last().unwrap()));assert_eq!(r.finish(),Snapshot::Unavailable);
        let empty:Vec<_>=ReplyPackets::new(q,&Snapshot::Empty).collect();
        let mut r=ReadReceipt::new(q);assert!(r.observe(&empty[0]));assert!(!r.observe(&frames[1]));
        assert_eq!(r.finish(),Snapshot::Unavailable);
    }
}
