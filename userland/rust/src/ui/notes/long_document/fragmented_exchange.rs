//! Candidate admission for one fragmented Notes mutation. The caller must
//! provide the existing authenticated physical-key exchange and first frame.
//! This module does not receive IPC, issue VFS calls or grant permissions.
use crate::terminal_broker::{Decision,Exchange};
use super::{fragmented::{Event,Frame,ReadyDocument,Stage},fragmented_transport::{Ack,Family,ACK_BYTES,receive_acked_from},WIRE_BYTES};

pub struct Collection<'turn>{
    _turn:&'turn mut Exchange,
    stage:Stage,
    begin_ack:Option<Ack>,
}
impl<'turn> Collection<'turn>{
    pub fn begin(turn:&'turn mut Exchange,first:&[u8])->Option<Self>{
        // Even a malformed first request consumes the existing single
        // request admission. No other request can retry it in this turn.
        if turn.observe(first)!=Ok(Decision::Dispatch){return None;}
        if !matches!(Frame::decode(first),Some(Frame::Begin(_))){return None;}
        let mut stage=Stage::new();
        if stage.observe(first)!= (Event::Staged{next_offset:0}){return None;}
        Some(Self{_turn:turn,stage,begin_ack:Some(Ack::for_frame(Family::Mutation,0,first)?)})
    }
    pub fn receive_remaining(&mut self,receive:impl FnMut()->Option<[u8;WIRE_BYTES]>,
        mut send_ack:impl FnMut(&[u8;ACK_BYTES]))->bool{
        let Some(first)=self.begin_ack.take()else{self.cancel();return false;};
        send_ack(&first.encode());
        let ok=receive_acked_from(Family::Mutation,1,receive,|packet|match self.stage.observe(packet){
            Event::Staged{..}=>Some(false),Event::Ready=>Some(true),Event::Rejected=>None
        },send_ack);
        if !ok{self.cancel();}
        ok
    }
    pub fn observe(&mut self,packet:&[u8])->Event{self.stage.observe(packet)}
    pub fn take_ready(&mut self)->Option<ReadyDocument>{self.stage.take_ready()}
    pub fn cancel(&mut self){self.stage.cancel();}
}
impl Drop for Collection<'_>{
    fn drop(&mut self){self.stage.cancel();}
}

#[cfg(test)]
mod tests{
    extern crate std;
    use std::vec::Vec;
    use super::*;
    use super::super::{Name,fragmented::{Mode,Packets,MAX_DOCUMENT}};
    fn packets()->Vec<[u8;64]>{
        Packets::new(Mode::Replace,Name::parse(b"document").unwrap(),42,&[b'Q';MAX_DOCUMENT]).unwrap().collect()
    }
    #[test]
    fn acknowledged_collection_preserves_one_enter_and_poison_on_interruption(){
        let frames=packets();
        for n in 1..=frames.len(){
            let mut turn=Exchange::new(b'\n',false);
            let mut c=Collection::begin(&mut turn,&frames[0]).unwrap();let mut i=1;
            let mut acks=0;
            let result=c.receive_remaining(||{
                if i==n{return None;}
                let packet=frames[i];i+=1;Some(packet)
            },|ack|{
                assert!(Ack::for_frame(Family::Mutation,acks,&frames[acks]).unwrap().matches(ack));
                acks+=1;
            });
            assert_eq!(result,n==frames.len());
            assert_eq!(acks,n);
            assert_eq!(c.take_ready().is_some(),result);
            assert!(!c.receive_remaining(||None,|_|panic!("no second begin ACK")));
        }
    }
    #[test]
    fn existing_exchange_admits_only_submitted_enter_and_only_one_mutation(){
        let frames=packets();
        for key in 0..=u8::MAX{
            for begin in [false,true]{
                let mut turn=Exchange::new(key,begin);
                let allowed=!begin&&matches!(key,b'\r'|b'\n');
                {
                    let collection=Collection::begin(&mut turn,&frames[0]);
                    assert_eq!(collection.is_some(),allowed);
                }
                assert_eq!(turn.observe(b"Fsecond"),Err(()));
                assert_eq!(turn.observe(b"A"),Ok(Decision::Complete(true)));
            }
        }
    }
    #[test]
    fn complete_document_is_single_use_and_incomplete_malformed_or_cancelled_is_not_ready(){
        let frames=packets();
        let mut turn=Exchange::new(b'\n',false);
        {
            let mut c=Collection::begin(&mut turn,&frames[0]).unwrap();
            for frame in &frames[1..frames.len()-1]{
                assert!(matches!(c.observe(frame),Event::Staged{..}));
                assert!(c.take_ready().is_none());
            }
            assert_eq!(c.observe(frames.last().unwrap()),Event::Ready);
            assert_eq!(c.take_ready().unwrap().bytes(),&[b'Q';MAX_DOCUMENT]);
            assert!(c.take_ready().is_none());
        }
        assert!(Collection::begin(&mut turn,&frames[0]).is_none());
        for bad in [b"A".as_slice(),b"C",b"Fother",&frames[0],frames.last().unwrap()]{
            let mut turn=Exchange::new(b'\n',false);
            let mut c=Collection::begin(&mut turn,&frames[0]).unwrap();
            assert_eq!(c.observe(bad),Event::Rejected);
            for frame in &frames[1..]{assert_eq!(c.observe(frame),Event::Rejected);}
            assert!(c.take_ready().is_none());
        }
        let mut turn=Exchange::new(b'\n',false);
        let mut c=Collection::begin(&mut turn,&frames[0]).unwrap();
        c.cancel();
        assert_eq!(c.observe(&frames[1]),Event::Rejected);
        assert!(c.take_ready().is_none());
    }
    #[test]
    fn malformed_first_or_data_first_burns_admission_and_cannot_restart(){
        let frames=packets();
        for first in [b"N3short".as_slice(),&frames[1],frames.last().unwrap()]{
            let mut turn=Exchange::new(b'\n',false);
            assert!(Collection::begin(&mut turn,first).is_none());
            assert!(Collection::begin(&mut turn,&frames[0]).is_none());
        }
    }
}
