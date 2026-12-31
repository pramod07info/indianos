//! Single typed request/response for the larger document workflow. It holds
//! exact text and selected shared name; a transport ACK is never a result.
use super::{Name,fragmented::{Mode,Header},fragmented_read::Query,fragmented_receipt::Outcome,snapshot::{Text,Snapshot}};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Mutation{header:Header,body:Text}
impl Mutation{
    pub fn new(mode:Mode,name:Name,id:u64,bytes:&[u8])->Option<Self>{
        let body=Text::new(bytes)?;
        Some(Self{header:Header::new(mode,name,id,bytes.len())?,body})
    }
    pub fn header(self)->Header{self.header}
    pub fn bytes(&self)->&[u8]{self.body.as_bytes()}
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Request{Read(Query),Write(Mutation)}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Reply{Read(Query,Snapshot),Write(Mutation,Outcome)}
impl Request{
    /// Compatibility adapter for the established 40-byte N2 path. It is
    /// deliberately lossless: a longer value cannot enter this broker.
    pub fn legacy(self)->Option<super::Request>{
        match self{
            Self::Read(query)=>Some(super::Request::Read(query.name())),
            Self::Write(m)=>{
                let body=super::Body::parse(m.bytes())?;let header=m.header();
                Some(match header.mode(){Mode::Create=>super::Request::Create(header.name(),body),
                    Mode::Replace=>super::Request::Replace(header.name(),body)})
            }
        }
    }
    pub fn legacy_reply(self,wire:&[u8])->Reply{
        use super::{ReadReply,receipt::MutationReceipt};
        match self{
            Self::Read(query)=>Reply::Read(query,match ReadReply::decode(wire){
                Some(ReadReply::Text(body))=>Snapshot::Text(Text::new(body.as_bytes()).expect("valid body")),
                Some(ReadReply::Empty)=>Snapshot::Empty,Some(ReadReply::TooLong)=>Snapshot::TooLong,
                Some(ReadReply::Unsupported)=>Snapshot::Unsupported,_=>Snapshot::Unavailable,
            }),
            Self::Write(m)=>{
                let outcome=match MutationReceipt::decode(wire){
                    Some(r) if Some(r.request())==self.legacy()=>if r.success(){Outcome::Committed}else{Outcome::Rejected},
                    _=>Outcome::Uncertain,
                };
                Reply::Write(m,outcome)
            },
        }
    }
}
/// The process owns its IDs and never wraps or repeats one while alive.
/// Exhausting IDs disables further requests instead of reusing an old ACK.
#[derive(Default)]
pub struct Ids{last:u64}
impl Ids{
    pub const fn new()->Self{Self{last:0}}
    pub fn next(&mut self)->Option<u64>{self.last=self.last.checked_add(1)?;Some(self.last)}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn immutable_mutation_and_nonwrapping_request_identity(){
        let name=Name::parse(b"draft").unwrap();let mut ids=Ids::new();
        let mut b=[b'A';256];b[255]=b' ';
        let a=Mutation::new(Mode::Create,name,ids.next().unwrap(),&b).unwrap();
        b[255]=b'B';let c=Mutation::new(Mode::Replace,name,ids.next().unwrap(),&b).unwrap();
        assert_eq!(a.bytes()[255],b' ');assert_eq!(c.bytes()[255],b'B');
        assert_ne!(a.header().id(),c.header().id());
        assert!(Mutation::new(Mode::Replace,name,0,&b).is_none());
        assert!(Mutation::new(Mode::Replace,name,9,&[b'x';257]).is_none());
        assert!(Mutation::new(Mode::Create,name,9,b"").is_none());
        ids.last=u64::MAX-1;assert_eq!(ids.next(),Some(u64::MAX));
        assert_eq!(ids.next(),None);assert_eq!(ids.next(),None);
    }
}
