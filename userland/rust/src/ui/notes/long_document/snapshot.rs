//! Candidate bounded document read collector. It expects an authenticated
//! existing descriptor and sequential calls with a held lease; no kernel
//! authority or storage call is provided here. A successful close is
//! required before complete bytes become available to the caller.
use super::{fragmented::MAX_DOCUMENT,supported_text_bytes};

pub const READ_CHUNK_MAX:usize=72; // existing syscall32/33 copy-out bound
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Text{bytes:[u8;MAX_DOCUMENT],length:u16}
impl Text{
    pub fn new(bytes:&[u8])->Option<Self>{
        if bytes.is_empty()||bytes.len()>MAX_DOCUMENT||!supported_text_bytes(bytes){return None;}
        let mut result=Self{bytes:[0;MAX_DOCUMENT],length:bytes.len() as u16};
        result.bytes[..bytes.len()].copy_from_slice(bytes);
        Some(result)
    }
    pub fn as_bytes(&self)->&[u8]{&self.bytes[..usize::from(self.length)]}
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Snapshot{Text(Text),Empty,TooLong,Unsupported,Unavailable}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum State{Reading,Eof,TooLong,Failed}

pub struct Probe{
    bytes:[u8;MAX_DOCUMENT],used:usize,state:State,unsupported:bool,
}
impl Probe{
    pub const fn new()->Self{Self{bytes:[0;MAX_DOCUMENT],used:0,state:State::Reading,unsupported:false}}
    /// Always ask for one more byte than remaining capacity when nearing
    /// the boundary. Exact 256 bytes need a real zero-byte EOF response.
    pub fn next_capacity(&self)->Option<usize>{
        if self.state!=State::Reading{return None;}
        Some(READ_CHUNK_MAX.min(MAX_DOCUMENT-self.used+1))
    }
    /// Supply the actual syscall return length and its authorized copy-out
    /// bytes, including a genuine zero-byte return for EOF. A short read
    /// is not treated as EOF; an impossible count cannot expose a prefix.
    pub fn observe(&mut self,reported:u64,buffer:&[u8])->bool{
        let Some(capacity)=self.next_capacity()else{self.state=State::Failed;return false;};
        if reported>capacity as u64||reported>buffer.len() as u64{
            self.state=State::Failed;return false;
        }
        let n=reported as usize;
        if n==0{self.state=State::Eof;return true;}
        if self.used+n>MAX_DOCUMENT{
            self.state=State::TooLong;return true;
        }
        self.unsupported|=!supported_text_bytes(&buffer[..n]);
        self.bytes[self.used..self.used+n].copy_from_slice(&buffer[..n]);
        self.used+=n;
        true
    }
    /// Consume the stage only after the caller releases the actual handle.
    /// Neither an incomplete read, a failed read nor a failed close is an
    /// empty or truncated editable document.
    pub fn finish(self,closed:bool)->Snapshot{
        if !closed{return Snapshot::Unavailable;}
        match self.state{
            State::TooLong=>Snapshot::TooLong,
            State::Eof if self.unsupported=>Snapshot::Unsupported,
            State::Eof if self.used==0=>Snapshot::Empty,
            State::Eof=>Text::new(&self.bytes[..self.used]).map_or(Snapshot::Unavailable,Snapshot::Text),
            State::Reading|State::Failed=>Snapshot::Unavailable,
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_all_lengths_and_whitespace_require_explicit_eof_and_successful_close(){
        let mut contents=[b'a';MAX_DOCUMENT];
        for i in 0..contents.len(){contents[i]=if i%21==20{b'\n'}else{32+(i%95) as u8};}
        contents[255]=b' ';
        for length in 0..=MAX_DOCUMENT{
            let mut read=Probe::new();
            let mut offset=0;
            while offset<length{
                let amount=read.next_capacity().unwrap().min(length-offset);
                assert!(read.observe(amount as u64,&contents[offset..offset+amount]));
                offset+=amount;
            }
            assert!(read.next_capacity().is_some()); // no fabricated EOF
            assert!(read.observe(0,&[]));
            assert_eq!(read.next_capacity(),None);
            assert_eq!(read.finish(true),if length==0{Snapshot::Empty}
                      else{Snapshot::Text(Text::new(&contents[..length]).unwrap())});
        }
        let mut read=Probe::new();
        assert!(read.observe(2,b"ab"));
        assert_eq!(read.finish(true),Snapshot::Unavailable); // no EOF
        let mut read=Probe::new();
        assert!(read.observe(2,b"ab"));assert!(read.observe(0,&[]));
        assert_eq!(read.finish(false),Snapshot::Unavailable); // no close
    }
    #[test]
    fn detect_one_extra_byte_after_capacity_without_exposing_prefix(){
        let mut read=Probe::new();
        for amount in [72,72,72,40]{
            assert!(read.observe(amount,&[b'x';72]));
        }
        assert_eq!(read.next_capacity(),Some(1));
        assert!(read.observe(1,b"y"));
        assert_eq!(read.next_capacity(),None);
        assert_eq!(read.finish(true),Snapshot::TooLong);
    }
    #[test]
    fn unsupported_bytes_and_malformed_reads_never_form_a_draft(){
        let mut probe=Probe::new();assert!(probe.observe(1,b"\xff"));
        assert!(probe.observe(0,&[]));assert_eq!(probe.finish(true),Snapshot::Unsupported);
        let mut read=Probe::new();assert!(!read.observe(u64::MAX,b""));
        assert_eq!(read.finish(true),Snapshot::Unavailable);
        let mut read=Probe::new();assert!(!read.observe(73,&[b'x';73]));
        assert_eq!(read.finish(true),Snapshot::Unavailable);
        let mut read=Probe::new();assert!(!read.observe(3,b"ab"));
        assert_eq!(read.finish(true),Snapshot::Unavailable);
        let mut read=Probe::new();assert!(read.observe(0,&[]));assert!(!read.observe(1,b"x"));
        assert_eq!(read.finish(true),Snapshot::Unavailable);
    }
}
