//! Bounded stop-and-wait transport for the existing authenticated 64-byte IPC.
//! A transport acknowledgement is not a commit result or a storage grant.
use super::{fragmented::MAX_PACKETS,WIRE_BYTES};
pub const ACK_BYTES:usize=16;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Family{Mutation,Receipt,Read}
impl Family{
    fn wire(self)->[u8;2]{match self{Self::Mutation=>*b"N3",Self::Receipt=>*b"S3",Self::Read=>*b"D3"}}
    fn code(self)->u8{match self{Self::Mutation=>1,Self::Receipt=>2,Self::Read=>3}}
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Ack{family:Family,id:u64,index:u8,kind:u8}
impl Ack{
    pub fn for_frame(family:Family,index:usize,frame:&[u8])->Option<Self>{
        if index>=MAX_PACKETS||frame.len()!=WIRE_BYTES||frame[..2]!=family.wire(){return None;}
        let id=u64::from_le_bytes(frame[8..16].try_into().ok()?);
        let kind=frame[2];
        if id==0||kind==0{return None;}
        Some(Self{family,id,index:index as u8,kind})
    }
    pub fn encode(self)->[u8;ACK_BYTES]{
        let mut out=[0;ACK_BYTES];out[..2].copy_from_slice(b"A3");
        out[2]=self.family.code();out[3]=self.index;out[4]=self.kind;
        out[8..].copy_from_slice(&self.id.to_le_bytes());out
    }
    pub fn matches(self,reply:&[u8])->bool{reply==self.encode()}
}

/// Send exactly one frame at a time and require the corresponding
/// acknowledgement before obtaining the next one. A failed or stale ACK
/// never permits a later Commit frame to be emitted.
pub fn send_acked(
    family:Family,frames:impl IntoIterator<Item=[u8;WIRE_BYTES]>,
    mut exchange:impl FnMut(&[u8;WIRE_BYTES],Ack)->bool,
)->bool{
    let mut count=0;
    for (index,frame) in frames.into_iter().enumerate(){
        let Some(ack)=Ack::for_frame(family,index,&frame)else{return false;};
        if !exchange(&frame,ack){return false;}
        count+=1;
    }
    count>=2
}

/// Receive a bounded stream, accepting the next packet only after the
/// application validator accepts its semantics. The final frame has to
/// complete that validator; a maximum packet count is not completion.
pub fn receive_acked(
    family:Family,
    receive:impl FnMut()->Option<[u8;WIRE_BYTES]>,
    accept:impl FnMut(&[u8;WIRE_BYTES])->Option<bool>,
    send_ack:impl FnMut(&[u8;ACK_BYTES]),
)->bool{
    receive_acked_from(family,0,receive,accept,send_ack)
}
/// Used only when the existing broker has already admitted and validated
/// a first Begin frame within the same physical Enter exchange.
pub(super) fn receive_acked_from(
    family:Family,start:usize,
    mut receive:impl FnMut()->Option<[u8;WIRE_BYTES]>,
    mut accept:impl FnMut(&[u8;WIRE_BYTES])->Option<bool>,
    mut send_ack:impl FnMut(&[u8;ACK_BYTES]),
)->bool{
    if start>1{return false;}
    for index in start..MAX_PACKETS{
        let Some(frame)=receive()else{return false;};
        let Some(ack)=Ack::for_frame(family,index,&frame)else{return false;};
        let Some(done)=accept(&frame)else{return false;};
        if done&&(index==0){return false;}
        send_ack(&ack.encode());
        if done{return true;}
    }
    false
}

#[cfg(test)]
mod tests{
    extern crate std;
    use super::*;
    use super::super::{Name,fragmented::{Mode,Packets},fragmented_receipt::ReceiptPackets,fragmented_read::{Query,ReplyPackets},snapshot::{Snapshot,Text}};
    #[test]
    fn real_read_and_mutation_receivers_ack_only_valid_complete_streams(){
        use super::super::{fragmented_receipt::{Receipt,Outcome},fragmented_read::ReadReceipt};
        let name=Name::parse(b"draft").unwrap();let body=[b'X';256];
        let query=Query::new(name,7).unwrap();
        let snapshot=Snapshot::Text(Text::new(&body).unwrap());
        for reply_failure in [false,true]{
            let mut packets:std::vec::Vec<_>=ReplyPackets::new(query,&snapshot).collect();
            if reply_failure{packets.pop();}
            let mut packets=packets.into_iter();
            let mut receiver=ReadReceipt::new(query);let mut n=0;
            let result=receive_acked(Family::Read,||packets.next(),
                |f|receiver.observe(f).then(||receiver.is_complete()),|_|n+=1);
            assert_eq!(result,!reply_failure);
            assert_eq!(n,MAX_PACKETS-usize::from(reply_failure));
            assert_eq!(receiver.finish(),if reply_failure{Snapshot::Unavailable}else{snapshot});
        }
        for success in [false,true]{
            for partial in [false,true]{
                let mut frames:std::vec::Vec<_>=ReceiptPackets::new(Mode::Replace,name,7,&body,success).unwrap().collect();
                if partial{frames.pop();}
                let mut frames=frames.into_iter();
                let mut receiver=Receipt::new(Mode::Replace,name,7,&body).unwrap();
                let result=receive_acked(Family::Receipt,||frames.next(),
                    |f|receiver.observe(f).then(||receiver.is_complete()),|_|{});
                assert_eq!(result,!partial);
                assert_eq!(receiver.finish(),if partial{Outcome::Uncertain}else if success{Outcome::Committed}else{Outcome::Rejected});
            }
        }
    }
    #[test]
    fn receiver_never_acknowledges_invalid_or_missing_data_and_requires_commit(){
        use super::super::fragmented::{Stage,Event};
        let name=Name::parse(b"draft").unwrap();let body=[b'!';256];
        let frames:std::vec::Vec<_>=Packets::new(Mode::Create,name,5,&body).unwrap().collect();
        for end in 0..=MAX_PACKETS{
            for corrupted in [false,true]{
                let mut stage=Stage::new();let mut received=0;let mut acked=0;
                let success=receive_acked(Family::Mutation,||{
                    if received==end{return None;}
                    let mut f=frames[received];received+=1;
                    if corrupted&&received==end{f[8]^=1;}
                    Some(f)
                },|f|match stage.observe(f){Event::Staged{..}=>Some(false),Event::Ready=>Some(true),Event::Rejected=>None},|_|acked+=1);
                // A changed Begin is canonical by itself. Only its exact
                // subsequent identity can complete it; here no such data follows.
                let expected=if corrupted&&end>1{end-1}else{end};
                assert_eq!(acked,expected);
                assert_eq!(success,end==MAX_PACKETS&&!corrupted);
                assert_eq!(stage.take_ready().is_some(),success);
            }
        }
        let mut acked=0;
        assert!(!receive_acked(Family::Mutation,||Some(frames[0]),|_|Some(true),|_|acked+=1));
        assert_eq!(acked,0);
    }
    #[test]
    fn failed_ack_prevents_all_later_frames_including_commit(){
        let name=Name::parse(b"draft").unwrap();let body=[b'!';256];
        for fail in 0..MAX_PACKETS{
            let mut sent=0;
            let result=send_acked(Family::Mutation,Packets::new(Mode::Replace,name,5,&body).unwrap(),|_,ack|{
                let index=sent;sent+=1;
                if index==fail{return ack.matches(b"E");}
                ack.matches(&ack.encode())
            });
            assert!(!result);assert_eq!(sent,fail+1);
        }
        let mut sent=0;
        assert!(send_acked(Family::Mutation,Packets::new(Mode::Create,name,6,&body).unwrap(),|_,a|{
            sent+=1;a.matches(&a.encode())
        }));
        assert_eq!(sent,MAX_PACKETS);
        assert!(!send_acked(Family::Read,core::iter::empty(),|_,_|panic!("empty stream")));
    }
    #[test]
    fn every_fragment_requires_its_exact_family_id_kind_and_ordinal_ack(){
        let name=Name::parse(b"draft").unwrap();let b=[b'x';256];
        let snapshot=Snapshot::Text(Text::new(&b).unwrap());
        let mut count=0;
        for family in [Family::Mutation,Family::Receipt,Family::Read]{
            let frames:std::vec::Vec<_>=match family{
                Family::Mutation=>Packets::new(Mode::Create,name,1,&b).unwrap().collect(),
                Family::Receipt=>ReceiptPackets::new(Mode::Create,name,1,&b,true).unwrap().collect(),
                Family::Read=>ReplyPackets::new(Query::new(name,1).unwrap(),&snapshot).collect(),
            };
            for (i,f) in frames.iter().enumerate(){
                let ack=Ack::for_frame(family,i,f).unwrap();let encoded=ack.encode();
                assert!(ack.matches(&encoded));assert!(!ack.matches(b"A"));assert!(!ack.matches(b"E"));
                for bit in 0..ACK_BYTES{
                    let mut corrupted=encoded;corrupted[bit]^=1;assert!(!ack.matches(&corrupted));
                }
                if i>0{assert!(!ack.matches(&Ack::for_frame(family,i-1,&frames[i-1]).unwrap().encode()));}
                assert!(Ack::for_frame(family,MAX_PACKETS,f).is_none());
                count+=1;
            }
        }
        assert_eq!(count,MAX_PACKETS*3);
    }
}
