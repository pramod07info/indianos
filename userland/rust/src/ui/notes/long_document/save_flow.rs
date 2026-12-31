//! Local candidate save transaction. A preview is not a request, and only
//! physical Enter can confirm the immutable preview. The native IPC
//! admission layer must still authenticate the sender and bound one request.
use super::{draft::Draft,receipt::MutationReceipt,note_name,Name,Request,ReadReply};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Phase{Editing,Preview,Waiting,Uncertain,Verifying,Saved}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum State<R>{
    Editing,Preview(R),Waiting(R),Uncertain(R),Verifying(R),Saved,
}
impl<R:Copy> State<R>{
    pub(super) fn phase(self)->Phase{
        match self{
            Self::Editing=>Phase::Editing,Self::Preview(_)=>Phase::Preview,
            Self::Waiting(_)=>Phase::Waiting,Self::Uncertain(_)=>Phase::Uncertain,
            Self::Verifying(_)=>Phase::Verifying,Self::Saved=>Phase::Saved,
        }
    }
    pub(super) fn begin_edit(&mut self)->bool{
        if !matches!(self,Self::Editing|Self::Saved){return false;}
        *self=Self::Editing;true
    }
    pub(super) fn cancel_preview(&mut self)->bool{
        if !matches!(self,Self::Preview(_)){return false;}
        *self=Self::Editing;true
    }
    pub(super) fn confirm(&mut self,key:u8)->Option<R>{
        if !matches!(key,b'\r'|b'\n'){return None;}
        let Self::Preview(request)=*self else{return None;};
        *self=Self::Waiting(request);Some(request)
    }
    pub(super) fn begin_verify(&mut self,key:u8)->Option<R>{
        if !matches!(key,b'\r'|b'\n'){return None;}
        let Self::Uncertain(expected)=*self else{return None;};
        *self=Self::Verifying(expected);Some(expected)
    }
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum ResultState{Ignored,Failed,Committed,Uncertain,VerifiedExact}
pub struct SaveFlow{
    name:Name,new:bool,draft:Draft,state:State<Request>,
}
impl SaveFlow{
    pub fn open(name:Name,new:bool,bytes:&[u8])->Option<Self>{
        let name=note_name(name.as_bytes())?;
        Some(Self{name,new,draft:Draft::open(bytes)?,state:State::Editing})
    }
    pub fn name(&self)->Name{self.name}
    pub fn draft(&self)->&Draft{&self.draft}
    pub fn phase(&self)->Phase{
        self.state.phase()
    }
    /// No caller can edit an immutable preview, an in-flight save or a
    /// transaction with an unknown result. A saved note can be edited again.
    pub fn edit(&mut self)->Option<&mut Draft>{
        if !self.state.begin_edit(){return None;}
        Some(&mut self.draft)
    }
    pub fn preview(&mut self)->bool{
        if self.state!=State::Editing||(!self.new&&!self.draft.dirty()){return false;}
        let Some(body)=self.draft.save_body()else{return false;};
        let request=if self.new{Request::Create(self.name,body)}else{Request::Replace(self.name,body)};
        self.state=State::Preview(request);
        true
    }
    pub fn cancel_preview(&mut self)->bool{
        self.state.cancel_preview()
    }
    pub fn confirm(&mut self,key:u8)->Option<Request>{
        self.state.confirm(key)
    }
    fn finish_saved(&mut self){
        self.new=false;
        self.draft.mark_saved();
        self.state=State::Saved;
    }
    pub fn receipt(&mut self,wire:&[u8])->ResultState{
        let State::Waiting(expected)=self.state else{return ResultState::Ignored;};
        if let Some(receipt)=MutationReceipt::decode(wire){
            if receipt.request()==expected{
                if receipt.success(){
                    self.finish_saved();return ResultState::Committed;
                }
                self.state=State::Editing;return ResultState::Failed;
            }
        }
        // A lost/malformed/stale reply does not prove failure. No automatic
        // repeat, no discard and no editing until explicit verification.
        self.state=State::Uncertain(expected);
        ResultState::Uncertain
    }
    pub fn begin_verify(&mut self,key:u8)->Option<Request>{
        self.state.begin_verify(key)?;Some(Request::Read(self.name))
    }
    pub fn verified(&mut self,wire:&[u8])->ResultState{
        let State::Verifying(expected)=self.state else{return ResultState::Ignored;};
        let body=match expected{Request::Create(_,body)|Request::Replace(_,body)=>body,
            Request::Read(_)=>unreachable!("save invariant")};
        if ReadReply::decode(wire)==Some(ReadReply::Text(body)){
            // Exact authorized readback proves current bytes, not which
            // operation produced them. Keep this outcome distinct.
            self.finish_saved();ResultState::VerifiedExact
        }else{
            self.state=State::Uncertain(expected);ResultState::Uncertain
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{Body,encode};
    fn name()->Name{Name::parse(b"draft").unwrap()}
    fn full()->&'static [u8]{b"abcdefghijklmnopqrst\nsecond line here   "}
    #[test]
    fn immutable_preview_cancel_and_explicit_save_preserve_exact_text(){
        let mut f=SaveFlow::open(name(),true,b"").unwrap();
        assert!(!f.preview());
        for &b in full(){assert!(f.edit().unwrap().insert(b));}
        assert!(f.preview());assert_eq!(f.phase(),Phase::Preview);
        assert!(f.edit().is_none());
        assert_eq!(f.confirm(b'x'),None);
        assert!(f.cancel_preview());assert_eq!(f.draft().bytes(),full());
        assert!(f.preview());let r=f.confirm(b'\n').unwrap();
        assert_eq!(r,Request::Create(name(),Body::parse(full()).unwrap()));
        assert_eq!(f.confirm(b'\n'),None);assert!(f.edit().is_none());
        assert_eq!(f.receipt(&MutationReceipt::new(r,true).unwrap().encode()),ResultState::Committed);
        assert_eq!(f.phase(),Phase::Saved);assert!(!f.draft().dirty());
        assert_eq!(f.receipt(&MutationReceipt::new(r,true).unwrap().encode()),ResultState::Ignored);
        assert!(f.edit().unwrap().erase(true));
        assert!(f.preview());
        assert!(matches!(f.confirm(b'\r'),Some(Request::Replace(_, _))));
    }
    #[test]
    fn exact_failure_preserves_draft_but_ambiguous_reply_requires_explicit_readback(){
        let mut f=SaveFlow::open(name(),false,b"a").unwrap();
        assert!(!f.preview());f.edit().unwrap().place(1);f.edit().unwrap().insert(b'!');
        assert!(f.preview());let r=f.confirm(b'\n').unwrap();
        assert_eq!(f.receipt(&MutationReceipt::new(r,false).unwrap().encode()),ResultState::Failed);
        assert_eq!(f.draft().bytes(),b"a!");assert!(f.draft().dirty());
        assert!(f.preview());let r=f.confirm(b'\n').unwrap();
        assert_eq!(f.receipt(&encode(r).unwrap()),ResultState::Uncertain);
        assert!(f.edit().is_none());assert!(!f.preview());assert_eq!(f.confirm(b'\n'),None);
        assert_eq!(f.begin_verify(b'x'),None);
        assert_eq!(f.begin_verify(b'\n'),Some(Request::Read(name())));
        assert_eq!(f.begin_verify(b'\n'),None);
        assert_eq!(f.verified(&ReadReply::Text(Body::parse(b"a").unwrap()).encode()),ResultState::Uncertain);
        assert_eq!(f.phase(),Phase::Uncertain);assert_eq!(f.draft().bytes(),b"a!");
        assert_eq!(f.begin_verify(b'\n'),Some(Request::Read(name())));
        assert_eq!(f.verified(&ReadReply::Text(Body::parse(b"a!").unwrap()).encode()),ResultState::VerifiedExact);
        assert!(!f.draft().dirty());assert_eq!(f.phase(),Phase::Saved);
    }
    #[test]
    fn another_name_body_or_operation_cannot_acknowledge_the_pending_save(){
        let a=Body::parse(b"original\nbody ").unwrap();
        for wrong in [
            Request::Create(Name::parse(b"other").unwrap(),a),
            Request::Create(name(),Body::parse(b"original\nbody").unwrap()),
            Request::Replace(name(),a),
        ]{
            let mut f=SaveFlow::open(name(),true,a.as_bytes()).unwrap();
            assert!(f.preview());assert_eq!(f.confirm(b'\n'),Some(Request::Create(name(),a)));
            assert_eq!(f.receipt(&MutationReceipt::new(wrong,true).unwrap().encode()),ResultState::Uncertain);
            assert_eq!(f.draft().bytes(),a.as_bytes());
            assert!(f.edit().is_none());
        }
    }
}
