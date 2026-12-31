//! Larger documents use the same immutable-preview and physical-Enter lifecycle
//! as short Notes. A transport error is uncertain, not permission to retry.
use super::{Name,note_name,draft::LargerDraft,fragmented::Mode,fragmented_read::Query,
    fragmented_receipt::Outcome,large_request::{Mutation,Request,Reply},snapshot::Snapshot,
    save_flow::{Phase,State,ResultState}};

pub struct Save{
    name:Name,new:bool,draft:LargerDraft,state:State<Mutation>,verify:Option<Query>,
}
impl Save{
    pub fn open(name:Name,new:bool,bytes:&[u8])->Option<Self>{
        Some(Self{name:note_name(name.as_bytes())?,new,draft:LargerDraft::open(bytes)?,
            state:State::Editing,verify:None})
    }
    pub fn name(&self)->Name{self.name}
    pub fn draft(&self)->&LargerDraft{&self.draft}
    pub fn phase(&self)->Phase{self.state.phase()}
    pub fn edit(&mut self)->Option<&mut LargerDraft>{
        if !self.state.begin_edit(){return None;}Some(&mut self.draft)
    }
    pub fn preview(&mut self,id:u64)->bool{
        if self.state!=State::Editing||(!self.new&&!self.draft.dirty()){return false;}
        let mode=if self.new{Mode::Create}else{Mode::Replace};
        let Some(request)=Mutation::new(mode,self.name,id,self.draft.bytes())else{return false;};
        self.state=State::Preview(request);true
    }
    pub fn cancel_preview(&mut self)->bool{self.state.cancel_preview()}
    pub fn confirm(&mut self,key:u8)->Option<Request>{self.state.confirm(key).map(Request::Write)}
    fn finish_saved(&mut self){
        self.new=false;self.draft.mark_saved();self.state=State::Saved;self.verify=None;
    }
    pub fn receipt(&mut self,reply:Reply)->ResultState{
        let State::Waiting(expected)=self.state else{return ResultState::Ignored;};
        if let Reply::Write(actual,result)=reply{
            if actual==expected{
                match result{
                    Outcome::Committed=>{self.finish_saved();return ResultState::Committed;},
                    Outcome::Rejected=>{self.state=State::Editing;return ResultState::Failed;},
                    Outcome::Uncertain=>{},
                }
            }
        }
        self.state=State::Uncertain(expected);ResultState::Uncertain
    }
    pub fn begin_verify(&mut self,key:u8,id:u64)->Option<Request>{
        let query=Query::new(self.name,id)?;
        self.state.begin_verify(key)?;self.verify=Some(query);Some(Request::Read(query))
    }
    pub fn verified(&mut self,reply:Reply)->ResultState{
        let State::Verifying(expected)=self.state else{return ResultState::Ignored;};
        if let Reply::Read(query,Snapshot::Text(text))=reply{
            if self.verify==Some(query)&&text.as_bytes()==expected.bytes(){
                self.finish_saved();return ResultState::VerifiedExact;
            }
        }
        self.verify=None;self.state=State::Uncertain(expected);ResultState::Uncertain
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::snapshot::Text;
    fn name()->Name{Name::parse(b"draft").unwrap()}
    #[test]
    fn full_document_preview_cancel_and_immutable_confirm_reuse_the_existing_gate(){
        let mut b=[b'Q';256];b[48]=b'\n';b[255]=b' ';
        let mut f=Save::open(name(),true,&b).unwrap();
        assert!(f.preview(1));assert!(f.edit().is_none());assert_eq!(f.confirm(b'x'),None);
        assert!(f.cancel_preview());assert_eq!(f.draft().bytes(),&b);
        assert!(f.preview(2));let Request::Write(m)=f.confirm(b'\n').unwrap()else{panic!()};
        assert_eq!(m.header().mode(),Mode::Create);assert_eq!(m.bytes(),&b);
        assert_eq!(f.confirm(b'\n'),None);
        assert_eq!(f.receipt(Reply::Write(m,Outcome::Committed)),ResultState::Committed);
        assert_eq!(f.phase(),Phase::Saved);assert!(!f.draft().dirty());
        assert!(f.edit().unwrap().erase(false));assert!(f.preview(3));
        let Request::Write(m)=f.confirm(b'\r').unwrap()else{panic!()};
        assert_eq!(m.header().mode(),Mode::Replace);
    }
    #[test]
    fn mismatched_or_uncertain_save_stays_locked_until_new_exact_readback(){
        let mut b=[b'a';256];b[255]=b' ';
        let mut f=Save::open(name(),false,&b).unwrap();f.edit().unwrap().erase(false);
        assert!(f.preview(1));let Request::Write(m)=f.confirm(b'\n').unwrap()else{panic!()};
        let other=Mutation::new(Mode::Replace,name(),2,m.bytes()).unwrap();
        assert_eq!(f.receipt(Reply::Write(other,Outcome::Committed)),ResultState::Uncertain);
        assert!(f.edit().is_none());assert!(!f.preview(3));assert_eq!(f.begin_verify(b'x',4),None);
        let Request::Read(q)=f.begin_verify(b'\n',4).unwrap()else{panic!()};
        assert_eq!(f.verified(Reply::Read(Query::new(name(),5).unwrap(),Snapshot::Text(Text::new(m.bytes()).unwrap()))),ResultState::Uncertain);
        let Request::Read(next)=f.begin_verify(b'\n',6).unwrap()else{panic!()};
        assert_eq!(f.verified(Reply::Read(next,Snapshot::Text(Text::new(m.bytes()).unwrap()))),ResultState::VerifiedExact);
        assert_ne!(q,next);assert!(!f.draft().dirty());
    }
    #[test]
    fn known_rejection_retains_the_exact_draft_for_an_explicit_new_attempt(){
        let mut f=Save::open(name(),true,b"keep all of this").unwrap();
        assert!(f.preview(4));let Request::Write(m)=f.confirm(b'\n').unwrap()else{panic!()};
        assert_eq!(f.receipt(Reply::Write(m,Outcome::Rejected)),ResultState::Failed);
        assert_eq!(f.draft().bytes(),b"keep all of this");assert_eq!(f.phase(),Phase::Editing);
        assert!(f.preview(5));assert_eq!(f.phase(),Phase::Preview);
    }
}
