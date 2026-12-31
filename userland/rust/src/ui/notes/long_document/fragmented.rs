//! Candidate N3 in-memory fragmented document transaction. This prototype
//! is NOT admitted by the native broker. It assembles one complete bounded
//! write before any future storage action; fragments never mutate media.
//! Existing N2/short Notes and authenticated Enter exchange are unchanged.

use super::{note_name,supported_text_bytes,Name,WIRE_BYTES};

pub const MAX_DOCUMENT:usize=256; // existing selected-path MAX_TRANSFER
pub const CHUNK_BYTES:usize=48;
const DATA_AT:usize=16;
const _:()=assert!(DATA_AT+CHUNK_BYTES==WIRE_BYTES);
pub const MAX_PACKETS:usize=MAX_DOCUMENT.div_ceil(CHUNK_BYTES)+2;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Mode{Create,Replace}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Header{mode:Mode,name:Name,id:u64,length:u16}
impl Header{
    pub fn new(mode:Mode,name:Name,id:u64,length:usize)->Option<Self>{
        if id==0||length==0||length>MAX_DOCUMENT{return None;}
        Some(Self{mode,name:note_name(name.as_bytes())?,id,length:length as u16})
    }
    pub fn mode(self)->Mode{self.mode}
    pub fn name(self)->Name{self.name}
    pub fn id(self)->u64{self.id}
    pub fn length(self)->usize{usize::from(self.length)}
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Chunk{id:u64,offset:u16,length:u8,data:[u8;CHUNK_BYTES]}
impl Chunk{
    pub fn new(id:u64,offset:usize,bytes:&[u8])->Option<Self>{
        if id==0||bytes.is_empty()||bytes.len()>CHUNK_BYTES||
            offset.checked_add(bytes.len())?>MAX_DOCUMENT||!supported_text_bytes(bytes){return None;}
        let mut data=[0;CHUNK_BYTES];data[..bytes.len()].copy_from_slice(bytes);
        Some(Self{id,offset:offset as u16,length:bytes.len() as u8,data})
    }
    pub fn id(self)->u64{self.id}
    pub fn offset(self)->usize{usize::from(self.offset)}
    pub fn bytes(&self)->&[u8]{&self.data[..usize::from(self.length)]}
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Frame{Begin(Header),Data(Chunk),Commit(u64)}
impl Frame{
    pub fn encode(self)->Option<[u8;WIRE_BYTES]>{
        let mut wire=[0u8;WIRE_BYTES];wire[..2].copy_from_slice(b"N3");
        let id=match self{
            Self::Begin(h)=>{
                wire[2]=if h.mode==Mode::Create{1}else{2};
                let name=h.name.as_bytes();wire[3]=name.len() as u8;
                wire[4..6].copy_from_slice(&h.length.to_le_bytes());
                wire[DATA_AT..DATA_AT+name.len()].copy_from_slice(name);
                h.id
            },
            Self::Data(c)=>{
                wire[2]=3;wire[3]=c.length;
                wire[4..6].copy_from_slice(&c.offset.to_le_bytes());
                wire[DATA_AT..].copy_from_slice(&c.data);c.id
            },
            Self::Commit(id)=>{wire[2]=4;id},
        };
        if id==0{return None;}
        wire[8..16].copy_from_slice(&id.to_le_bytes());Some(wire)
    }
    pub fn decode(wire:&[u8])->Option<Self>{
        if wire.len()!=WIRE_BYTES||&wire[..2]!=b"N3"||wire[6..8]!=[0,0]{return None;}
        let id=u64::from_le_bytes(wire[8..16].try_into().ok()?);
        if id==0{return None;}
        let length=usize::from(wire[3]);
        let word=usize::from(u16::from_le_bytes(wire[4..6].try_into().ok()?));
        match wire[2]{
            1|2=>{
                if length==0||length>super::NAME_LIMIT||
                    wire[DATA_AT+length..].iter().any(|&b|b!=0){return None;}
                let mode=if wire[2]==1{Mode::Create}else{Mode::Replace};
                let name=note_name(&wire[DATA_AT..DATA_AT+length])?;
                Some(Self::Begin(Header::new(mode,name,id,word)?))
            },
            3=>{
                if length==0||length>CHUNK_BYTES||
                    wire[DATA_AT+length..].iter().any(|&b|b!=0){return None;}
                Some(Self::Data(Chunk::new(id,word,&wire[DATA_AT..DATA_AT+length])?))
            },
            4 if length==0&&word==0&&wire[DATA_AT..].iter().all(|&b|b==0)=>Some(Self::Commit(id)),
            _=>None,
        }
    }
}

/// Sender and receiver use the same canonical packet codec; no allocations
/// or caller-specified path, permission, pointer or buffer sizes.
pub struct Packets<'a>{header:Header,body:&'a[u8],offset:usize,started:bool,done:bool}
impl<'a> Packets<'a>{
    pub fn new(mode:Mode,name:Name,id:u64,body:&'a[u8])->Option<Self>{
        if !supported_text_bytes(body){return None;}
        Some(Self{header:Header::new(mode,name,id,body.len())?,body,offset:0,started:false,done:false})
    }
}
impl Iterator for Packets<'_>{
    type Item=[u8;WIRE_BYTES];
    fn next(&mut self)->Option<Self::Item>{
        if self.done{return None;}
        if !self.started{
            self.started=true;return Frame::Begin(self.header).encode();
        }
        if self.offset<self.body.len(){
            let end=(self.offset+CHUNK_BYTES).min(self.body.len());
            let chunk=Chunk::new(self.header.id,self.offset,&self.body[self.offset..end])?;
            self.offset=end;return Frame::Data(chunk).encode();
        }
        self.done=true;Frame::Commit(self.header.id).encode()
    }
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum State{Empty,Collecting,Ready,Consumed,Rejected}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Event{Staged{next_offset:usize},Ready,Rejected}
pub struct ReadyDocument{header:Header,body:[u8;MAX_DOCUMENT]}
impl ReadyDocument{
    pub fn header(&self)->Header{self.header}
    pub fn bytes(&self)->&[u8]{&self.body[..self.header.length()]}
}

/// One transient stage for a single authenticated Enter exchange. A bad
/// frame permanently poisons this instance and wipes the staged bytes.
/// No path or data can be handed to a future VFS call before complete
/// contiguous assembly and the matching final marker.
pub struct Stage{
    state:State,header:Option<Header>,next:usize,body:[u8;MAX_DOCUMENT],
}
impl Stage{
    pub const fn new()->Self{Self{state:State::Empty,header:None,next:0,body:[0;MAX_DOCUMENT]}}
    fn reject(&mut self)->Event{
        self.state=State::Rejected;self.header=None;self.next=0;self.body.fill(0);
        Event::Rejected
    }
    pub fn cancel(&mut self){self.reject();}
    pub fn observe(&mut self,wire:&[u8])->Event{
        let Some(frame)=Frame::decode(wire)else{return self.reject();};
        match (self.state,frame){
            (State::Empty,Frame::Begin(header))=>{
                self.header=Some(header);self.state=State::Collecting;
                Event::Staged{next_offset:0}
            },
            (State::Collecting,Frame::Data(chunk))=>{
                let header=self.header.expect("stage invariant");
                let remaining=header.length()-self.next;
                if remaining==0||chunk.id()!=header.id()||chunk.offset()!=self.next||
                    chunk.bytes().len()!=remaining.min(CHUNK_BYTES){return self.reject();}
                let end=self.next+chunk.bytes().len();
                self.body[self.next..end].copy_from_slice(chunk.bytes());
                self.next=end;
                Event::Staged{next_offset:end}
            },
            (State::Collecting,Frame::Commit(id))=>{
                let header=self.header.expect("stage invariant");
                if id!=header.id()||self.next!=header.length(){return self.reject();}
                self.state=State::Ready;Event::Ready
            },
            _=>self.reject(),
        }
    }
    pub fn take_ready(&mut self)->Option<ReadyDocument>{
        if self.state!=State::Ready{return None;}
        let header=self.header.take().expect("stage invariant");
        let body=self.body;
        self.body.fill(0);self.next=0;self.state=State::Consumed;
        Some(ReadyDocument{header,body})
    }
}

#[cfg(test)]
mod tests{
    extern crate std;
    use std::{vec,vec::Vec};
    use super::*;
    fn name()->Name{Name::parse(b"longdoc").unwrap()}
    fn sample()->[u8;MAX_DOCUMENT]{
        let mut body=[0;MAX_DOCUMENT];
        for (i,byte) in body.iter_mut().enumerate(){*byte=if i%23==22{b'\n'}else{32+(i%95) as u8};}
        body[253..].copy_from_slice(b"   ");body
    }
    #[test]
    fn all_atomic_lengths_roundtrip_exactly_and_ready_body_can_be_taken_once(){
        let body=sample();
        for length in 1..=MAX_DOCUMENT{
            for mode in [Mode::Create,Mode::Replace]{
                let packets:Vec<_>=Packets::new(mode,name(),8,&body[..length]).unwrap().collect();
                assert_eq!(packets.len(),length.div_ceil(CHUNK_BYTES)+2);
                assert!(packets.len()<=MAX_PACKETS);
                let mut stage=Stage::new();
                for (index,wire) in packets.iter().enumerate(){
                    assert_eq!(Frame::decode(wire).unwrap().encode(),Some(*wire));
                    assert_eq!(super::super::decode(wire),None); // N2 rejects N3
                    assert_eq!(crate::terminal_fs::decode(wire),None); // legacy F also rejects N3
                    let outcome=stage.observe(wire);
                    if index+1==packets.len(){assert_eq!(outcome,Event::Ready);}
                    else{
                        assert!(matches!(outcome,Event::Staged{..}));
                        assert!(stage.take_ready().is_none());
                    }
                }
                let ready=stage.take_ready().unwrap();
                assert_eq!(ready.header(),Header::new(mode,name(),8,length).unwrap());
                assert_eq!(ready.bytes(),&body[..length]);
                assert!(stage.take_ready().is_none());
                assert_eq!(stage.observe(packets.last().unwrap()),Event::Rejected);
            }
        }
    }
    #[test]
    fn duplicates_gaps_early_finish_wrong_id_and_extra_frames_poison_entire_stage(){
        let body=sample();
        let packets:Vec<_>=Packets::new(Mode::Replace,name(),17,&body).unwrap().collect();
        for bad in [
            vec![packets[1]], // no begin
            vec![packets[0],packets[0]], // duplicate begin
            vec![packets[0],packets[2]], // skipped chunk
            vec![packets[0],packets[1],packets[1]], // replay
            vec![packets[0],*packets.last().unwrap()], // early commit
            vec![packets[0],Frame::Data(Chunk::new(18,0,&body[..48]).unwrap()).encode().unwrap()],
            vec![packets[0],Frame::Data(Chunk::new(17,0,b"short").unwrap()).encode().unwrap()],
            packets.clone().into_iter().chain([packets[0]]).collect(),
        ]{
            let mut stage=Stage::new();
            for packet in &bad{stage.observe(packet);}
            assert!(stage.take_ready().is_none());
            assert_eq!(stage.observe(&packets[0]),Event::Rejected);
            assert_eq!(stage.body,[0;MAX_DOCUMENT]);
        }
        let mut stage=Stage::new();
        assert!(matches!(stage.observe(&packets[0]),Event::Staged{..}));
        stage.cancel();assert!(stage.take_ready().is_none());
        assert_eq!(stage.observe(&packets[1]),Event::Rejected);
    }
    #[test]
    fn malformed_lengths_padding_and_text_reject_without_truncation(){
        let name=name();
        assert!(Packets::new(Mode::Create,name,0,b"a").is_none());
        assert!(Packets::new(Mode::Create,name,1,b"").is_none());
        assert!(Packets::new(Mode::Create,name,1,&[b'a';257]).is_none());
        assert!(Packets::new(Mode::Create,name,1,b"a\x00").is_none());
        assert!(Packets::new(Mode::Create,Name::parse(b"abcdefghijklmn").unwrap(),1,b"a").is_none());
        let begin=Frame::Begin(Header::new(Mode::Create,name,1,1).unwrap()).encode().unwrap();
        for i in [6,7,23,63]{let mut bad=begin;bad[i]=1;assert_eq!(Frame::decode(&bad),None);}
        let chunk=Frame::Data(Chunk::new(1,0,b"x").unwrap()).encode().unwrap();
        for i in [6,7,17,63]{let mut bad=chunk;bad[i]=1;assert_eq!(Frame::decode(&bad),None);}
        for byte in 0..=255u8{
            if !matches!(byte,b'\n'|0x20..=0x7e){
                let mut bad=chunk;bad[16]=byte;assert_eq!(Frame::decode(&bad),None);
            }
        }
        assert!(Frame::decode(&chunk[..63]).is_none());
    }
}
