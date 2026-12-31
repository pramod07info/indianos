#![no_std]
//! Isolated candidate for longer native Notes documents. This codec is not
//! imported by PID1 or PID3 and cannot dispatch a filesystem request.
#[path="../../../userland/rust/src/ui/terminal/terminal_fs.rs"]
mod terminal_fs;
pub use terminal_fs::Name;
pub const WIRE_BYTES:usize=64;  // existing IPC payload, never enlarged
pub const NAME_LIMIT:usize=13;  // existing Notes/VFS shared leaf limit
pub const BODY_LIMIT:usize=40;  // two 20-cell rows; includes explicit LF
const NAME_AT:usize=8;
const BODY_AT:usize=24;
const _:()=assert!(BODY_AT+BODY_LIMIT==WIRE_BYTES);

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Body{bytes:[u8;BODY_LIMIT],len:u8}
impl Body{
    pub fn parse(text:&[u8])->Option<Self>{
        if text.is_empty()||text.len()>BODY_LIMIT||
            text.iter().any(|b| !matches!(b, b'\n'|0x20..=0x7e)){return None;}
        let mut body=Self{bytes:[0;BODY_LIMIT],len:text.len() as u8};
        body.bytes[..text.len()].copy_from_slice(text);
        Some(body)
    }
    pub fn as_bytes(&self)->&[u8]{&self.bytes[..self.len as usize]}
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Request {
    Read(Name),
    Create(Name,Body),
    Replace(Name,Body),
}
fn note_name(bytes:&[u8])->Option<Name>{
    if bytes.len()>NAME_LIMIT{return None;}
    Name::parse(bytes)
}

/// N2 is deliberately not the existing F opcode family. A mixed old/new
/// runtime rejects it, rather than interpreting a longer body as a shorter
/// write. A read request has no payload, just one validated shared leaf.
pub fn encode(request:Request)->Option<[u8;WIRE_BYTES]>{
    let (op,name,body)=match request{
        Request::Read(name)=>(1,name,None),
        Request::Create(name,body)=>(2,name,Some(body)),
        Request::Replace(name,body)=>(3,name,Some(body)),
    };
    let name=note_name(name.as_bytes())?;
    let mut wire=[0;WIRE_BYTES];wire[..2].copy_from_slice(b"N2");wire[2]=op;
    let name=name.as_bytes();wire[3]=name.len() as u8;
    wire[NAME_AT..NAME_AT+name.len()].copy_from_slice(name);
    if let Some(body)=body{
        let body=body.as_bytes();wire[4]=body.len() as u8;
        wire[BODY_AT..BODY_AT+body.len()].copy_from_slice(body);
    }
    Some(wire)
}
pub fn decode(wire:&[u8])->Option<Request>{
    if wire.len()!=WIRE_BYTES||&wire[..2]!=b"N2"||
        wire[5..NAME_AT].iter().any(|&b|b!=0){return None;}
    let name_len=wire[3] as usize;let body_len=wire[4] as usize;
    if name_len==0||name_len>NAME_LIMIT||body_len>BODY_LIMIT||
        wire[NAME_AT+name_len..BODY_AT].iter().any(|&b|b!=0)||
        wire[BODY_AT+body_len..].iter().any(|&b|b!=0){return None;}
    let name=note_name(&wire[NAME_AT..NAME_AT+name_len])?;
    match wire[2]{
        1 if body_len==0=>Some(Request::Read(name)),
        2|3=>{
            let body=Body::parse(&wire[BODY_AT..BODY_AT+body_len])?;
            Some(if wire[2]==2{Request::Create(name,body)}else{Request::Replace(name,body)})
        },
        _=>None
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    const FULL:&[u8;40]=b"abcdefghijklmnopqrst\nsecond line here   ";
    #[test]
    fn two_rows_exact_newline_spaces_and_existing_path_authority(){
        let name=Name::parse(b"example.txt").unwrap();
        let full=Body::parse(FULL).unwrap();
        for r in [Request::Read(name),Request::Create(name,full),Request::Replace(name,full)]{
            let wire=encode(r).unwrap();assert_eq!(wire.len(),64);assert_eq!(decode(&wire),Some(r));
            assert!(terminal_fs::decode(&wire).is_none());
        }
        let mut path=[0u8;24];let n=name.path(&mut path);
        assert_eq!(&path[..n],b"/shared/example.txt");
        assert_eq!(full.as_bytes(),FULL);
        assert!(Body::parse(&[b'a';41]).is_none());
    }
    #[test]
    fn old_wire_and_all_forged_lengths_padding_and_controls_fail_closed(){
        let old=terminal_fs::Command::Read(Name::parse(b"a").unwrap());
        let mut legacy=[0;64];terminal_fs::encode(old,&mut legacy).unwrap();
        assert_eq!(decode(&legacy),None);
        let name=Name::parse(b"a").unwrap();
        let wire=encode(Request::Create(name,Body::parse(b"test").unwrap())).unwrap();
        for len in 0..=255u8{
            let mut invalid=wire;invalid[3]=len;
            if len!=1{assert!(decode(&invalid).is_none());}
            let mut invalid=wire;invalid[4]=len;
            if len!=4{assert!(decode(&invalid).is_none());}
        }
        for index in [5,6,7,9,23,28,63]{
            let mut invalid=wire;invalid[index]=1;
            assert_eq!(decode(&invalid),None);
        }
        for byte in 0..=255u8{
            if !matches!(byte,b'\n'|0x20..=0x7e){
                let mut invalid=wire;invalid[24]=byte;
                assert_eq!(decode(&invalid),None);
                assert!(Body::parse(&[byte]).is_none());
            }
        }
        for path in [b".".as_slice(),b"..",b"../x",b"x/y",b"x y"]{
            assert!(Name::parse(path).is_none());
        }
        let too_long=Name::parse(b"abcdefghijklmn").unwrap();
        assert!(encode(Request::Read(too_long)).is_none());
        for index in [0,1,2]{
            let mut invalid=wire;invalid[index]=0xff;assert_eq!(decode(&invalid),None);
        }
        assert_eq!(decode(&wire[..63]),None);
    }
}
