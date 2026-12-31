//! Isolated link-only check: no filesystem, window, input or privilege grants.
#![cfg_attr(target_os="none",no_std)]
#![cfg_attr(target_os="none",no_main)]

use core::hint::black_box;
use indianos_longer_notes_probe::{decode,encode,ReadReply,Request,Name,draft::Draft};

fn check()->u64{
    let name=Name::parse(black_box(b"doc")).unwrap();
    let seed=black_box(b"abcdefghijklmnopqrst\nsecond line here  ");
    let mut d=Draft::open(seed).unwrap();
    if !d.place(d.bytes().len())||!d.insert(b' ')||d.bytes().len()!=40{return 1;}
    let save=d.save_body().unwrap();
    let request=Request::Create(name,save);
    let packet=black_box(encode(request).unwrap());
    if decode(&packet)!=Some(request){return 2;}
    let reply=black_box(ReadReply::from_read(save.as_bytes(),40).encode());
    if ReadReply::decode(&reply)!=Some(ReadReply::Text(save)){return 3;}
    if !d.undo()||d.bytes()!=seed||!d.redo()||d.bytes()!=save.as_bytes(){return 4;}
    if d.layout().rows().len()!=2{return 5;}
    0
}
#[cfg(not(target_os="none"))]
fn main(){
    assert_eq!(check(),0);
    println!("Live host draft/codec/layout roundtrip passed; no guest execution.");
}

#[cfg(target_os="none")]
mod target{
    use core::arch::asm;
    fn exit(status:u64)->!{
        let _returned:u64;
        // Use only the existing native process exit ABI, not a VFS or IPC call.
        unsafe{asm!("int 0x80",inlateout("rax") 2u64=>_returned,in("rdi")status,in("rsi")0u64,options(nostack));}
        loop{core::hint::spin_loop();}
    }
    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo<'_>)->!{exit(125)}
    #[no_mangle]
    pub extern "C" fn _start()->!{
        exit(super::check())
    }
}
