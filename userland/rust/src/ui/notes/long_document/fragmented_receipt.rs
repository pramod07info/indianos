//! Candidate S3 receipt for an assembled N3 mutation. The authenticated
//! receiver must obtain every exact echoed frame before treating either
//! outcome as known. No hash collision, truncated echo or partial success
//! can acknowledge a different document. Not a production broker route.
use super::{fragmented::{Header,Mode,Packets,Frame,Stage,Event},Name,WIRE_BYTES,supported_text_bytes};

/// Echo the exact original operation and body with one outcome indicator.
/// Reuse N3's canonical framing; the distinct S3 magic is never a request.
pub struct ReceiptPackets<'a>{packets:Packets<'a>,success:bool,first:bool}
impl<'a> ReceiptPackets<'a>{
    pub fn new(mode:Mode,name:Name,id:u64,body:&'a[u8],success:bool)->Option<Self>{
        Some(Self{packets:Packets::new(mode,name,id,body)?,success,first:true})
    }
}
impl Iterator for ReceiptPackets<'_>{
    type Item=[u8;WIRE_BYTES];
    fn next(&mut self)->Option<Self::Item>{
        let mut wire=self.packets.next()?;
        wire[..2].copy_from_slice(b"S3");
        if self.first{
            wire[6]=if self.success{1}else{2};
            self.first=false;
        }
        Some(wire)
    }
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Outcome{Committed,Rejected,Uncertain}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum State{Fresh,Collecting,Complete(Outcome),Poisoned}

pub struct Receipt<'a>{
    expected:Header,body:&'a[u8],stage:Stage,state:State,success:bool,
}
impl<'a> Receipt<'a>{
    pub fn new(mode:Mode,name:Name,id:u64,body:&'a[u8])->Option<Self>{
        if !supported_text_bytes(body){return None;}
        Some(Self{expected:Header::new(mode,name,id,body.len())?,body,
            stage:Stage::new(),state:State::Fresh,success:false})
    }
    fn poison(&mut self)->bool{
        self.stage.cancel();self.state=State::Poisoned;false
    }
    /// Accept precisely one canonical ordered stream. An echoed false
    /// result is known only after the same complete exact identity/body
    /// proof as success. An incomplete receipt is always uncertain.
    pub fn observe(&mut self,wire:&[u8])->bool{
        if !matches!(self.state,State::Fresh|State::Collecting)||wire.len()!=WIRE_BYTES||
            &wire[..2]!=b"S3"{return self.poison();}
        let mut packet=[0u8;WIRE_BYTES];packet.copy_from_slice(wire);
        packet[..2].copy_from_slice(b"N3");
        if self.state==State::Fresh{
            self.success=match packet[6]{1=>true,2=>false,_=>return self.poison()};
            packet[6]=0;
            if Frame::decode(&packet)!=Some(Frame::Begin(self.expected)){return self.poison();}
            if self.stage.observe(&packet)!= (Event::Staged{next_offset:0}){return self.poison();}
            self.state=State::Collecting;return true;
        }
        if !matches!(Frame::decode(&packet),Some(Frame::Data(_)|Frame::Commit(_))){
            return self.poison();
        }
        match self.stage.observe(&packet){
            Event::Staged{..}=>true,
            Event::Ready=>{
                let Some(ready)=self.stage.take_ready()else{return self.poison();};
                if ready.header()!=self.expected||ready.bytes()!=self.body{return self.poison();}
                self.state=State::Complete(if self.success{Outcome::Committed}else{Outcome::Rejected});true
            },
            Event::Rejected=>self.poison(),
        }
    }
    pub fn is_complete(&self)->bool{matches!(self.state,State::Complete(_))}
    pub fn finish(self)->Outcome{
        match self.state{State::Complete(outcome)=>outcome,_=>Outcome::Uncertain}
    }
}

#[cfg(test)]
mod tests{
    extern crate std;
    use std::vec::Vec;
    use super::*;
    fn name()->Name{Name::parse(b"draft").unwrap()}
    #[test]
    fn complete_exact_echo_required_for_either_mutation_outcome(){
        let mut body=[b'x';256];body[48]=b'\n';body[255]=b' ';
        for length in 1..=256{
            for success in [true,false]{
                let expected=if success{Outcome::Committed}else{Outcome::Rejected};
                let frames:Vec<_>=ReceiptPackets::new(Mode::Replace,name(),3,&body[..length],success).unwrap().collect();
                let mut receiver=Receipt::new(Mode::Replace,name(),3,&body[..length]).unwrap();
                for frame in &frames{
                    assert_eq!(super::super::fragmented::Frame::decode(frame),None);
                    assert!(receiver.observe(frame));
                }
                assert_eq!(receiver.finish(),expected);
                let mut partial=Receipt::new(Mode::Replace,name(),3,&body[..length]).unwrap();
                for frame in &frames[..frames.len()-1]{assert!(partial.observe(frame));}
                assert_eq!(partial.finish(),Outcome::Uncertain);
            }
        }
    }
    #[test]
    fn another_id_name_mode_or_changed_body_never_acknowledges_save(){
        let mut body=[b'x';256];body[255]=b' ';
        let mut other=body;other[255]=b'x';
        for (mode,name_arg,id,bytes) in [
            (Mode::Replace,name(),8,&body),
            (Mode::Create,name(),4,&body),
            (Mode::Replace,Name::parse(b"other").unwrap(),4,&body),
            (Mode::Replace,name(),4,&other),
        ]{
            let mut receiver=Receipt::new(Mode::Replace,name(),4,&body).unwrap();
            let frames:Vec<_>=ReceiptPackets::new(mode,name_arg,id,bytes,true).unwrap().collect();
            for frame in &frames{receiver.observe(frame);}
            assert_eq!(receiver.finish(),Outcome::Uncertain);
        }
    }
    #[test]
    fn stale_and_extra_frames_invalid_outcome_and_reordering_remain_uncertain(){
        let body=[b'a';256];
        let frames:Vec<_>=ReceiptPackets::new(Mode::Create,name(),7,&body,true).unwrap().collect();
        let mut bad=frames[0];bad[6]=0;
        let mut r=Receipt::new(Mode::Create,name(),7,&body).unwrap();
        assert!(!r.observe(&bad));assert_eq!(r.finish(),Outcome::Uncertain);
        for index in [0,1,2]{
            let mut r=Receipt::new(Mode::Create,name(),7,&body).unwrap();
            assert!(r.observe(&frames[0]));
            if index>0{assert!(r.observe(&frames[1]));}
            let stale=if index==0{frames[0]}else if index==1{frames[1]}else{frames[3]};
            assert!(!r.observe(&stale));
            assert_eq!(r.finish(),Outcome::Uncertain);
        }
        let mut r=Receipt::new(Mode::Create,name(),7,&body).unwrap();
        for frame in &frames{assert!(r.observe(frame));}
        assert!(!r.observe(frames.last().unwrap()));
        assert_eq!(r.finish(),Outcome::Uncertain);
    }
}
