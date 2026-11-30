//! Opt-in native file and lock acceptance; absent from product images.
use super::{call,exit,write};
fn send(pid:u32,payload:&[u8]){
 let mut packet=[0u8;68];packet[..4].copy_from_slice(&pid.to_le_bytes());
 packet[4..4+payload.len()].copy_from_slice(payload);
 if call(8,packet.as_ptr() as u64,(4+payload.len()) as u64)!=0{exit(122);}
}
fn wait_from(sender:u32)->([u8;72],usize){
 let mut packet=[0u8;72];
 for _ in 0..16{
  let n=call(35,packet.as_mut_ptr() as u64,32);if n==0{continue;}
  if !(8..=72).contains(&n)||packet[..4]!=sender.to_le_bytes()||
     packet[4..8]!=((n as u32)-8).to_le_bytes(){exit(122);}
  return (packet,n as usize);
 }
 exit(122);
}
fn receive(sender:u32,expected:&[u8]){
 let (packet,n)=wait_from(sender);
 if &packet[8..n]!=expected{exit(122);}
}
#[cfg(any(feature="test-blocking-lock",feature="desktop-init",feature="desktop-files"))]
fn handle(operation:u64,path:&[u8],token:u64,argument:u64)->u64{
 let mut descriptor=[0u8;64];descriptor[..path.len()].copy_from_slice(path);
 descriptor[24..32].copy_from_slice(&token.to_le_bytes());descriptor[32..40].copy_from_slice(&argument.to_le_bytes());
 call(33,operation,descriptor.as_ptr() as u64)
}
#[cfg(feature="test-blocking-lock")]
fn lock(operation:u64,token:u64,rounds:u64)->u64{
 let mut descriptor=[0u8;64];descriptor[..4].copy_from_slice(&[1,0,64,0]);
 descriptor[8..16].copy_from_slice(&token.to_le_bytes());descriptor[24..32].copy_from_slice(&rounds.to_le_bytes());
 call(41,operation,descriptor.as_ptr() as u64)
}
#[cfg(all(feature="test-blocking-lock",any(feature="desktop-init",feature="desktop-files")))]
fn owner_probe(pid:u64){
 // The explicitly generated GPT fixture starts with legacy root:root/0777.
 // No other process may retain a descriptor while PID1 changes metadata.
 fn open()->u64{
  let token=handle(1,b"/shared/readme",0,1);
  if token==0||token==u64::MAX{exit(123);}token
 }
 fn change(operation:u64,value:u64){
  let token=open();
  if handle(operation,b"",token,value)!=0||handle(5,b"",token,0)!=u64::MAX{exit(123);}
 }
 fn reader(allowed:bool){
  let token=handle(1,b"/shared/readme",0,1);
  if !allowed{if token!=u64::MAX{exit(123);}return;}
  if token==0||token==u64::MAX{exit(123);}
  let mut bytes=[0u8;256];
  if super::file_handle_call(2,b"",token,0,&mut bytes,14)!=14||
     &bytes[..14]!=b"HELLO INDIANOS"||handle(5,b"",token,0)!=0{exit(123);}
 }
 if pid==1{
  if handle(37,b"",0,0)>>32&3840!=3840{exit(123);}
  change(38,0o600);send(2,b"OWNERDENY");receive(2,b"OWNERDENIED");
  change(39,1000);send(2,b"OWNERALLOW");receive(2,b"OWNERREAD");
  change(39,0);send(2,b"OWNERREVOKE");receive(2,b"OWNERREVOKED");
  change(40,1000);change(38,0o640);
  send(2,b"GROUPALLOW");receive(2,b"GROUPREAD");
  change(38,0o600);send(2,b"GROUPREVOKE");receive(2,b"GROUPREVOKED");
  change(40,0);change(38,0o640);
  change(41,1000|(4<<16));send(2,b"ACLALLOW");receive(2,b"ACLREAD");
  change(41,1000);send(2,b"ACLDENY");receive(2,b"ACLDENIED");
  change(42,1000);send(2,b"ACLREMOVE");receive(2,b"ACLREMOVED");
  change(38,0o777);
  change(43,1000);
  let token=open();
  if handle(45,b"",token,1000)!=0||handle(46,b"",token,1000)!=(1u64<<63){exit(123);}
  if handle(39,b"",token,1000)!=u64::MAX||handle(5,b"",token,0)!=0{exit(123);}
  change(44,1000);
  let token=open();
  if handle(45,b"",token,1000)!=0||handle(46,b"",token,1000)!=0||handle(5,b"",token,0)!=0{exit(123);}
  write(b"desktop ownership probe quota views matched persisted limits and kept handle live");
  write(b"desktop ownership probe zero user quota refused ownership transfer; limits removed");
  write(b"desktop ownership probe original owner group mode restored; stale tokens rejected");
 }else if pid==2{
  receive(1,b"OWNERDENY");reader(false);
  write(b"desktop ownership probe root-owned private file denied");send(1,b"OWNERDENIED");
  receive(1,b"OWNERALLOW");reader(true);
  write(b"desktop ownership probe new owner read exact committed bytes");send(1,b"OWNERREAD");
  receive(1,b"OWNERREVOKE");reader(false);
  write(b"desktop ownership probe retired owner denied");send(1,b"OWNERREVOKED");
  receive(1,b"GROUPALLOW");reader(true);
  write(b"desktop ownership probe new group read exact committed bytes");send(1,b"GROUPREAD");
  receive(1,b"GROUPREVOKE");reader(false);
  write(b"desktop ownership probe revoked group denied");send(1,b"GROUPREVOKED");
  receive(1,b"ACLALLOW");reader(true);
  write(b"desktop ownership probe named user read exact committed bytes");send(1,b"ACLREAD");
  receive(1,b"ACLDENY");reader(false);
  write(b"desktop ownership probe explicit named user deny enforced");send(1,b"ACLDENIED");
  receive(1,b"ACLREMOVE");reader(false);
  write(b"desktop ownership probe removed named user grant denied");send(1,b"ACLREMOVED");
 }
}
#[cfg(feature="test-blocking-lock")]
pub(super) fn verify(){
 let pid=call(4,0,0);
 #[cfg(any(feature="desktop-init",feature="desktop-files"))]
 owner_probe(pid);
 match pid{
  1=>{
   if handle(37,b"",0,0)>>32&128==0{exit(122);}
   let writer=handle(1,b"/shared/readme",0,3);if writer==0||writer==u64::MAX{exit(122);}
   send(2,b"LOCKSTART");receive(2,b"LOCKHELD");
   if lock(35,writer,1)!=1{exit(122);}
   write(b"desktop lock probe writer timed out without replacing peer lock");
   send(2,b"LOCKRELEASE");
   if lock(35,writer,32)!=0{exit(122);}
   receive(2,b"LOCKRELEASED");
   if handle(36,b"",writer,0)!=0||handle(5,b"",writer,0)!=0{exit(122);}
   write(b"desktop lock probe writer resumed after peer unlock");
   for pid in [2,3,4]{send(pid,b"LOCKNORMAL");}
  },
  2=>{
   receive(1,b"LOCKSTART");
   let reader=handle(1,b"/shared/readme",0,1);if reader==0||reader==u64::MAX{exit(122);}
   if lock(34,reader,1)!=0||lock(35,reader,1)!=u64::MAX{exit(122);}
   send(1,b"LOCKHELD");receive(1,b"LOCKRELEASE");
   if handle(34,b"",reader,0)!=1||lock(34,reader,1)!=1{exit(122);}
   write(b"desktop lock probe younger reader timed out behind older writer; nonblocking barging denied");
   if handle(36,b"",reader,0)!=0||handle(5,b"",reader,0)!=0{exit(122);}
   write(b"desktop lock probe reader released original lock");
   send(1,b"LOCKRELEASED");receive(1,b"LOCKNORMAL");
  },
  3|4=>receive(1,b"LOCKNORMAL"),_=>exit(122),
 }
}

// Use the same native syscall ABI as G7, but run on a separate opt-in image
// so a G6 diagnostic failure cannot affect the existing G7 receipt.
#[cfg(all(feature="test-g6-writer",any(feature="desktop-init",feature="desktop-files")))]
fn writer_overlap()->bool{
 const PATH:&[u8]=b"/shared/g6-overlap";
 const INITIAL:&[u8]=b"abcdef";
 const FINAL:&[u8]=b"aZZWef";
 const BAD:u64=u64::MAX;
 fn demand(ok:bool){if !ok{exit(125);}}
 fn open(mode:u64)->u64{
  let fd=handle(1,PATH,0,mode);demand(fd!=0&&fd!=BAD);fd
 }
 fn read(fd:u64,out:&mut[u8;256]){
  demand(super::file_handle_call(25,b"",fd,0,out,64)==INITIAL.len() as u64);
 }
 fn exact(bytes:&[u8]){
  let fd=open(1);
  let mut data=[0;256];
  read(fd,&mut data);
  demand(&data[..INITIAL.len()]==bytes&&handle(5,b"",fd,0)==0);
 }
 #[cfg(feature="desktop-init")]
 {
  fn write_at(fd:u64,offset:u64,patch:&[u8;2])->u64{
   let mut data=[0;256];data[..2].copy_from_slice(patch);
   super::file_handle_call(26,b"",fd,offset,&mut data,2)
  }
  let mut data=[0;256];
  let cold=super::vfs_call(4,PATH,b"",&mut data,0)!=BAD;
  if !cold{
   data[..INITIAL.len()].copy_from_slice(INITIAL);
   demand(super::vfs_call(3,PATH,b"",&mut data,INITIAL.len())==0);
   for round in 0..2{
    let fds=[open(3),open(3)];
    demand(fds[0]!=fds[1]);
    let offsets=[1,2];
    let (patches,winner_bytes,round_bytes):([&[u8;2];2],&[u8],&[u8])=
     if round==0{([b"XX",b"YY"],b"aXXdef",b"aXYYef")}else{([b"ZZ",b"WW"],b"aXWWef",FINAL)};
    let stale=1-round;
    if round==0{
     send(2,b"G6 read");receive(2,b"G6 held");
     demand(write_at(fds[round],offsets[round],patches[round])==BAD);
     write(b"G6 PID1 write refused while PID2 held exact read lease");
     send(2,b"G6 release");receive(2,b"G6 released");
    }
    demand(write_at(fds[round],offsets[round],patches[round])==2);
    demand(write_at(fds[stale],offsets[stale],patches[stale])==BAD);
    exact(winner_bytes);
    demand(handle(5,b"",fds[stale],0)==0&&handle(5,b"",fds[round],0)==0);
    let retry=open(3);
    demand(write_at(retry,offsets[stale],patches[stale])==2);
    demand(handle(27,b"",retry,0)!=BAD&&handle(5,b"",retry,0)==0);
    exact(round_bytes);
    if round==0{write(b"G6 PID1 earlier handle won; stale rejected; reopened write synced");}
    else{write(b"G6 PID1 later handle won; stale rejected; reopened write synced");}
   }
   send(2,b"G6 final");receive(2,b"G6 verified");
  }else{
   exact(FINAL);
   write(b"G6 PID1 cold exact overlap bytes");
   send(2,b"G6 read");receive(2,b"G6 verified");
  }
  cold
 }
 #[cfg(feature="desktop-files")]
 {
  receive(1,b"G6 read");
  demand(handle(1,PATH,0,3)==BAD);
  let fd=open(1);
  let mut data=[0;256];read(fd,&mut data);
  let cold=&data[..INITIAL.len()]!=INITIAL;
  if !cold{
   send(1,b"G6 held");receive(1,b"G6 release");
   read(fd,&mut data);demand(&data[..INITIAL.len()]==INITIAL);
   demand(handle(5,b"",fd,0)==0);
   write(b"G6 PID2 leased bytes intact; writable open denied");
   send(1,b"G6 released");receive(1,b"G6 final");
   exact(FINAL);
   write(b"G6 PID2 independent exact overlap bytes");
  }else{
   demand(&data[..INITIAL.len()]==FINAL&&handle(5,b"",fd,0)==0);
   write(b"G6 PID2 cold exact overlap bytes; writable open denied");
  }
  send(1,b"G6 verified");
  cold
 }
}

// An ACL grant and an explicitly denied UID must beat opposite mode-bit
// decisions; the separate Files process never gains any write authority.
#[cfg(all(feature="test-g6-writer",any(feature="desktop-init",feature="desktop-files")))]
fn acl_persistence(cold:bool){
 const GRANT_SOURCE:&[u8]=b"/shared/acl-g-old";
 const DENY_SOURCE:&[u8]=b"/shared/acl-d-old";
 const GRANT:&[u8]=b"/shared/acl-grant";
 const DENY:&[u8]=b"/shared/acl-deny";
 const INITIAL:&[u8]=b"acl-old";
 const FINAL:&[u8]=b"acl-new";
 const SECRET:&[u8]=b"acl-deny-data";
 const BAD:u64=u64::MAX;
 fn demand(ok:bool){if !ok{exit(126);}}
 fn exact(path:&[u8],expected:&[u8]){
  let fd=handle(1,path,0,1);demand(fd!=0&&fd!=BAD);
  let mut out=[0;256];
  demand(super::file_handle_call(2,b"",fd,0,&mut out,64)==expected.len() as u64);
  demand(&out[..expected.len()]==expected&&handle(5,b"",fd,0)==0);
 }
 #[cfg(feature="desktop-init")]
 {
  fn change(path:&[u8],op:u64,arg:u64){
   let fd=handle(1,path,0,1);demand(fd!=0&&fd!=BAD);
   demand(handle(op,b"",fd,arg)==0&&handle(5,b"",fd,0)==BAD);
  }
  let mut data=[0;256];
  if !cold{
   for (path,contents,mode) in [(GRANT_SOURCE,INITIAL,0o640),(DENY_SOURCE,SECRET,0o644)]{
    data[..contents.len()].copy_from_slice(contents);
    demand(super::vfs_call(3,path,b"",&mut data,contents.len())==0);
    change(path,38,mode);
   }
   send(2,b"G6 ACL controls");receive(2,b"G6 ACL modes");
   change(GRANT_SOURCE,41,1000|(4<<16));change(DENY_SOURCE,41,1000);
   let fd=handle(1,GRANT_SOURCE,0,3);demand(fd!=0&&fd!=BAD);
   data[..FINAL.len()].copy_from_slice(FINAL);
   demand(super::file_handle_call(26,b"",fd,0,&mut data,FINAL.len())==FINAL.len() as u64);
   demand(handle(27,b"",fd,0)!=BAD&&handle(5,b"",fd,0)==0);
   demand(super::vfs_call(7,GRANT_SOURCE,GRANT,&mut data,0)==0);
   demand(super::vfs_call(7,DENY_SOURCE,DENY,&mut data,0)==0);
  }
  exact(GRANT,FINAL);exact(DENY,SECRET);
  for path in [GRANT_SOURCE,DENY_SOURCE]{
   demand(super::vfs_call(4,path,b"",&mut data,0)==BAD);
  }
  if cold{write(b"G6 ACL PID1 cold exact payloads and old paths absent");}
  else{write(b"G6 ACL PID1 edited and renamed exact payloads; old paths absent");}
  send(2,b"G6 ACL verify");receive(2,b"G6 ACL checked");
  if !cold{
   demand(super::vfs_call(12,b"/",b"",&mut data,0)==0);
   write(b"G6 ACL PID1 volume sync");
  }
 }
 #[cfg(feature="desktop-files")]
 {
  if !cold{
   receive(1,b"G6 ACL controls");
   demand(handle(1,GRANT_SOURCE,0,1)==BAD);
   exact(DENY_SOURCE,SECRET);
   write(b"G6 ACL PID2 mode-only negative and positive controls");
   send(1,b"G6 ACL modes");
  }
  receive(1,b"G6 ACL verify");
  exact(GRANT,FINAL);
  demand(handle(1,DENY,0,1)==BAD);
  for path in [GRANT_SOURCE,DENY_SOURCE]{demand(handle(1,path,0,1)==BAD);}
  if cold{write(b"G6 ACL PID2 cold named read, explicit deny and old paths absent");}
  else{write(b"G6 ACL PID2 named read, explicit deny and old paths absent");}
  send(1,b"G6 ACL checked");
 }
}

#[cfg(feature="test-g7-native-files")]
pub(super) fn verify_native_files(){
 #[cfg(all(feature="test-g6-writer",any(feature="desktop-init",feature="desktop-files")))]
 acl_persistence(writer_overlap());
 // IPC only orders the independently authenticated syscall steps. No
 // path request, data, or handle crosses IPC to a more privileged actor.
 #[cfg(any(feature="desktop-init",feature="desktop-files"))]
 {
  const SOURCE:&[u8]=b"/shared/g7-source";
  const TARGET:&[u8]=b"/shared/g7-target";
  const PRIVATE:&[u8]=b"/shared/g7-private";
  const FORBIDDEN:&[u8]=b"/shared/g7-forbidden";
  const FIRST:&[u8]=b"g7-before-edit";
  const FINAL:&[u8]=b"g7-final-bytes";
  const SECRET:&[u8]=b"g7-private-bytes";
  const BAD:u64=u64::MAX;

  fn demand(ok:bool){if !ok{exit(124);}}
  fn exact(path:&[u8],expected:&[u8]){
   let mut data=[0u8;256];
   let token=handle(1,path,0,1);
   demand(token!=0&&token!=BAD);
   let n=super::file_handle_call(2,b"",token,0,&mut data,64);
   demand(n==expected.len() as u64&&&data[..expected.len()]==expected);
   demand(handle(5,b"",token,0)==0);
  }

  #[cfg(feature="desktop-init")]
  {
   let mut data=[0u8;256];
   let n=super::vfs_call(4,TARGET,b"",&mut data,0);
   demand(super::vfs_call(4,SOURCE,b"",&mut data,0)==BAD);
   if n==BAD{
    demand(super::vfs_call(4,PRIVATE,b"",&mut data,0)==BAD);
    data[..FIRST.len()].copy_from_slice(FIRST);
    demand(super::vfs_call(3,SOURCE,b"",&mut data,FIRST.len())==0);
    write(b"G7 PID1 direct create");
    send(2,b"G7 CREATED");receive(2,b"G7 INITIAL READ");

    let token=handle(1,SOURCE,0,3);
    demand(token!=0&&token!=BAD);
    data[..FINAL.len()].copy_from_slice(FINAL);
    demand(super::file_handle_call(26,b"",token,0,&mut data,FINAL.len())==FINAL.len() as u64);
    demand(handle(27,b"",token,0)!=BAD&&handle(5,b"",token,0)==0);
    exact(SOURCE,FINAL);
    write(b"G7 PID1 direct edit and descriptor fsync");

    demand(super::vfs_call(7,SOURCE,TARGET,&mut data,0)==0);
    demand(super::vfs_call(4,SOURCE,b"",&mut data,0)==BAD);
    exact(TARGET,FINAL);
    write(b"G7 PID1 direct rename and exact target read");

    data[..SECRET.len()].copy_from_slice(SECRET);
    demand(super::vfs_call(3,PRIVATE,b"",&mut data,SECRET.len())==0);
    let token=handle(1,PRIVATE,0,1);
    demand(token!=0&&token!=BAD);
    demand(handle(38,b"",token,0o600)==0);
    // Changing ownership metadata revokes cached descriptors.
    demand(handle(5,b"",token,0)==BAD);
    exact(PRIVATE,SECRET);

    send(2,b"G7 RENAMED");receive(2,b"G7 DENIALS OK");
    demand(super::vfs_call(4,FORBIDDEN,b"",&mut data,0)==BAD);
    demand(super::vfs_call(12,b"/",b"",&mut data,0)==0);
    write(b"G7 PID1 final volume sync");
   }else{
    // Fresh process after a new QEMU invocation: the only state carried
    // across boots is the selected raw disk.
    exact(TARGET,FINAL);exact(PRIVATE,SECRET);
    demand(super::vfs_call(4,FORBIDDEN,b"",&mut data,0)==BAD);
    write(b"G7 PID1 cold exact read and source absent");
    send(2,b"G7 COLD");receive(2,b"G7 DENIALS OK");
   }
   for pid in [2,3,4]{send(pid,b"G7 READY");}
  }
  #[cfg(feature="desktop-files")]
  {
   let cold=handle(1,TARGET,0,1);
   if cold==BAD{
    receive(1,b"G7 CREATED");
    exact(SOURCE,FIRST);
    write(b"G7 PID2 independent read after create");
    send(1,b"G7 INITIAL READ");receive(1,b"G7 RENAMED");
    exact(TARGET,FINAL);
    write(b"G7 PID2 independent read after rename");
   }else{
    demand(handle(5,b"",cold,0)==0);
    receive(1,b"G7 COLD");
    exact(TARGET,FINAL);
    write(b"G7 PID2 cold independent exact read");
   }
   // Valid read-only descriptor rejects write; a writable open, direct
   // create/rename, and open of an existing private file also reject.
   demand(handle(1,SOURCE,0,1)==BAD&&handle(1,PRIVATE,0,1)==BAD);
   demand(handle(1,TARGET,0,3)==BAD);
   let token=handle(1,TARGET,0,1);
   demand(token!=0&&token!=BAD);
   let mut denied=[0xa5;256];
   demand(super::file_handle_call(3,b"",token,0,&mut denied,1)==BAD);
   demand(handle(5,b"",token,0)==0);
   demand(super::vfs_call(3,FORBIDDEN,b"",&mut denied,1)==BAD);
   demand(super::vfs_call(7,TARGET,FORBIDDEN,&mut denied,0)==BAD);
   exact(TARGET,FINAL);
   write(b"G7 PID2 write/create/rename/private-read denied; exact bytes intact");
   send(1,b"G7 DENIALS OK");receive(1,b"G7 READY");
  }
 }
 #[cfg(any(feature="desktop-terminal",feature="desktop-compositor"))]
 receive(1,b"G7 READY");
}


#[cfg(feature="test-g6-two-writers")]
const WRITER_PATH:&[u8]=b"/shared/terminal/n";
#[cfg(feature="test-g6-two-writers")]
const WRITER_NO_ACL:&[u8]=b"/shared/terminal/no";
#[cfg(feature="test-g6-two-writers")]
fn writer_demand(ok:bool){if !ok{exit(127);}}

#[cfg(all(feature="test-g6-two-writers",feature="desktop-init"))]
pub(super) fn prepare_independent_writers()->bool{
 use writer_demand as demand;
 const BAD:u64=u64::MAX;
 fn set(path:&[u8],op:u64,arg:u64){
  let fd=handle(1,path,0,1);demand(fd!=0&&fd!=BAD);
  demand(handle(op,b"",fd,arg)==0&&handle(5,b"",fd,0)==BAD);
 }
 let mut out=[0;256];
 let cold=super::vfs_call(4,WRITER_PATH,b"",&mut out,0)!=BAD;
 if !cold{
  demand(super::vfs_call(1,b"/shared/terminal",b"",&mut out,0)==0);
  for path in [WRITER_PATH,WRITER_NO_ACL]{
   out[..6].copy_from_slice(b"abcdef");
   demand(super::vfs_call(3,path,b"",&mut out,6)==0);
   set(path,38,0o666);
  }
  set(WRITER_PATH,41,1001|(6<<16));
 }
 demand(super::terminal_edit_call(WRITER_PATH,0,0,&[])==BAD);
 cold
}

#[cfg(all(feature="test-g6-two-writers",any(feature="desktop-init",feature="desktop-files",feature="desktop-terminal")))]
pub(super) fn verify_independent_writers(_cold:bool){
 use super::terminal_edit_call as edit;
 use writer_demand as demand;
 const PATH:&[u8]=WRITER_PATH;
 const NO_ACL:&[u8]=WRITER_NO_ACL;
 const BAD:u64=u64::MAX;
 fn snapshot()->u64{
  let ticket=edit(PATH,0,0,&[]);demand(ticket!=0&&ticket!=BAD);ticket
 }

 #[cfg(feature="desktop-init")]
 {
  fn exact(expected:&[u8]){
   let mut out=[0;256];
   demand(super::vfs_call(4,PATH,b"",&mut out,0)==expected.len() as u64&&
      &out[..expected.len()]==expected);
  }
  if !_cold{
   send(2,b"DUAL");
   send(2,b"WRITER DENY");receive(2,b"WRITER DENIED");
   send(3,b"DUAL");send(3,b"WRITER MUTATE");receive(3,b"WRITER SCOPE");
   let t=snapshot();
   send(3,b"WRITER SNAP");receive(3,b"WRITER TAKEN");
   demand(edit(PATH,t,1,b"XX")==0&&edit(PATH,t,1,b"RR")==BAD);
   exact(b"aXXdef");write(b"G6 dual PID1 first commit and replay denied");
   send(3,b"WRITER STALE");receive(3,b"WRITER RETRIED");
   exact(b"aXYYef");

   let t=snapshot();
   send(3,b"WRITER FIRST");receive(3,b"WRITER WON");
   demand(edit(PATH,t,1,b"RR")==BAD);exact(b"aXWWef");
   demand(edit(PATH,snapshot(),1,b"ZZ")==0);exact(b"aZZWef");
   write(b"G6 dual PID1 stale denied then fresh retry durable");
  }else{
   exact(b"qZZWef");
   write(b"G6 dual PID1 cold exact bytes after direct Terminal UI edit");
   send(3,b"DUAL");send(3,b"WRITER COLD");receive(3,b"WRITER COLD OK");
  }
 }
 #[cfg(feature="desktop-terminal")]
 {
  let (packet,n)=wait_from(1);
  match &packet[8..n]{
   b"WRITER MUTATE"=>{
    demand(edit(NO_ACL,0,0,&[])==BAD);
    demand(edit(b"/shared/readme",0,0,&[])==BAD);
    demand(edit(b"/shared/terminal/../n",0,0,&[])==BAD);
    demand(edit(PATH,snapshot(),6,b"x")==BAD);
    write(b"G6 dual PID3 named ACL scope and extent enforced");
    send(1,b"WRITER SCOPE");
    receive(1,b"WRITER SNAP");let t=snapshot();send(1,b"WRITER TAKEN");
    receive(1,b"WRITER STALE");
    demand(edit(PATH,t,2,b"RR")==BAD);
    demand(edit(PATH,snapshot(),2,b"YY")==0);
    write(b"G6 dual PID3 stale denied then fresh retry durable");
    send(1,b"WRITER RETRIED");
    receive(1,b"WRITER FIRST");
    demand(edit(PATH,snapshot(),2,b"WW")==0);
    write(b"G6 dual PID3 first commit durable");
    send(1,b"WRITER WON");
   },
   b"WRITER COLD"=>{
    demand(snapshot()!=BAD&&edit(NO_ACL,0,0,&[])==BAD);
    write(b"G6 dual PID3 retained named write authorization verified cold");
    send(1,b"WRITER COLD OK");
   },
   _=>exit(127),
  }
 }
 #[cfg(feature="desktop-files")]
 {
  let (packet,n)=wait_from(1);
  if &packet[8..n]==b"WRITER DENY"{
   demand(edit(PATH,0,0,&[])==BAD&&handle(1,PATH,0,3)==BAD);
   write(b"G6 dual PID2 remains read-only");
   send(1,b"WRITER DENIED");
  }else{exit(127);}
 }
}
