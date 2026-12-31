//! Candidate mutation receipt for an authenticated one-request exchange.
//! A successful response is bound to the exact operation, name and bytes.
//! No authority, I/O or mutation retry is provided by this module.
use super::{decode,encode,Request,WIRE_BYTES};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct MutationReceipt{request:Request,success:bool}
impl MutationReceipt{
    pub fn new(request:Request,success:bool)->Option<Self>{
        if matches!(request,Request::Read(_)){return None;}
        encode(request)?;
        Some(Self{request,success})
    }
    pub fn request(&self)->Request{self.request}
    pub fn success(&self)->bool{self.success}
    /// Reuse canonical N2 fields; distinct S2 family and one explicit
    /// outcome byte in formerly reserved position. Padding stays canonical.
    pub fn encode(self)->[u8;WIRE_BYTES]{
        let mut wire=encode(self.request).expect("receipt invariant");
        wire[..2].copy_from_slice(b"S2");
        wire[5]=if self.success{1}else{2};
        wire
    }
    pub fn decode(wire:&[u8])->Option<Self>{
        let mut packet:[u8;WIRE_BYTES]=wire.try_into().ok()?;
        if &packet[..2]!=b"S2"{return None;}
        let success=match packet[5]{1=>true,2=>false,_=>return None};
        packet[..2].copy_from_slice(b"N2");
        packet[5]=0;
        Self::new(decode(&packet)?,success)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{Body,Name,ReadReply};
    #[test]
    fn receipt_matches_exact_mutation_and_all_trailing_bytes(){
        let name=Name::parse(b"note").unwrap();
        let body=Body::parse(b"first\nsecond  ").unwrap();
        for r in [Request::Create(name,body),Request::Replace(name,body)]{
            for success in [false,true]{
                let receipt=MutationReceipt::new(r,success).unwrap();
                let wire=receipt.encode();
                assert_eq!(MutationReceipt::decode(&wire),Some(receipt));
                assert_eq!(receipt.request(),r);assert_eq!(receipt.success(),success);
                assert_eq!(decode(&wire),None);
                assert_eq!(ReadReply::decode(&wire),None);
                assert_eq!(MutationReceipt::decode(&encode(r).unwrap()),None);
            }
        }
        assert!(MutationReceipt::new(Request::Read(name),true).is_none());
        assert_eq!(MutationReceipt::decode(b"O"),None);
    }
    #[test]
    fn noncanonical_receipts_cannot_acknowledge_a_document(){
        let request=Request::Create(Name::parse(b"a").unwrap(),Body::parse(b"x").unwrap());
        let wire=MutationReceipt::new(request,true).unwrap().encode();
        for index in [6,7,9,23,25,63]{
            let mut bad=wire;bad[index]=1;
            assert_eq!(MutationReceipt::decode(&bad),None);
        }
        for code in 0..=255u8{
            let mut bad=wire;bad[5]=code;
            if !matches!(code,1|2){assert_eq!(MutationReceipt::decode(&bad),None);}
        }
        let mut bad=wire;bad[2]=1;
        assert_eq!(MutationReceipt::decode(&bad),None);
        assert_eq!(MutationReceipt::decode(&wire[..63]),None);
    }
}
