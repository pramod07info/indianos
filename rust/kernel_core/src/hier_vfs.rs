//! R031.3 bounded hierarchical VFS over R027's durable COW metadata.
//! No on-disk format changes, allocation or recursive symlink traversal.
//! Symlink metadata entries are durable, but are NEVER followed implicitly.
//! Existing root /app and /note remain separate from reserved /~[dfl]* keys.
//! 8 total storage objects (directories count); max 21 bytes of logical path.
use crate::block::{BlockDevice,BlockWindow};
use crate::durablefs::{DurableFs,FsError,VolumeHealth,MIN_SECTORS,MAX_FILE_BYTES};
use crate::vfs_path::normalize_absolute;
use crate::ata_pio::AtaPio;
use crate::fs_permissions::{Credentials,Permissions,READ,WRITE,SEARCH};
pub const MAX_TRANSFER:usize=256;
const DIR_MARKER:&[u8;8]=b"INDDIR31";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Kind{Directory,File,Symlink}
#[derive(Clone,Copy)]
struct Path{
 canonical:[u8;64],canon_len:usize,
 key:[u8;24],key_len:usize,
}
impl Path{
 fn name(&self)->&str{core::str::from_utf8(&self.key[..self.key_len]).unwrap()}
 fn path(&self)->&str{core::str::from_utf8(&self.canonical[..self.canon_len]).unwrap()}
 fn stem(&self)->&str{&self.name()[3..]}
}
fn checked(input:&str,kind:Kind)->Result<Path,FsError>{
 let mut canonical=[0u8;64];
 let count=normalize_absolute(input,&mut canonical)
     .map_err(|_|FsError::InvalidName)?;
 if count<2 {return Err(FsError::InvalidName);}
 // UTF-8 and arbitrary colons/tilde are unsupported until full VFS
 // catalog storage. This mapping is unambiguous and collision free.
 for &byte in &canonical[1..count]{
  if !(byte.is_ascii_alphanumeric() || matches!(byte,b'/'|b'.'|b'_'|b'-')){
   return Err(FsError::InvalidName);
  }
 }
 let mut key=[0u8;24];
 key[..3].copy_from_slice(match kind{
  Kind::Directory=>b"/~d",Kind::File=>b"/~f",Kind::Symlink=>b"/~l"
 });
 let key_len=count+2;
 if key_len>24{return Err(FsError::InvalidName);}
 for (index,&byte) in canonical[1..count].iter().enumerate(){
  key[index+3]=if byte==b'/'{b'~'}else{byte};
 }
 Ok(Path{canonical,canon_len:count,key,key_len})
}
pub struct HierVfs<D:BlockDevice>{fs:DurableFs<D>}
impl<D:BlockDevice> HierVfs<D>{
 /// Pure read-only preflight for Files/Terminal before a selected volume
 /// is mounted. Returns verified redundancy without attempting any repair.
 pub fn probe_device(disk:&mut D)->Result<VolumeHealth,FsError>{
  DurableFs::inspect_health(disk)
 }
 pub fn mount(disk:D)->Result<Self,FsError>{
  Ok(Self{fs:DurableFs::mount(disk)?})
 }
 /// Explicit recovery-only mount for an interrupted metadata transaction.
 /// A valid COW checksum alone is insufficient for a hierarchical
 /// namespace: every stored directory marker and file must have its
 /// canonical parent chain, and contradictory file/dir aliases are denied.
 /// No repair or write occurs; caller must explicitly select the volume.
 pub fn mount_consistent_recovery(disk:D)->Result<Self,FsError>{
  let mut volume=Self::mount(disk)?;
  volume.listing_integrity()?;
  Ok(volume)
 }
 /// Strict Desktop/installer mount: refuse volume media with only a single
 /// surviving verified metadata head or an inconsistent hierarchical namespace.
 /// COW checksums authenticate bytes, not directory/alias/link relationships.
 /// All admission checks are read-only; recovery never happens implicitly.
 pub fn mount_healthy(disk:D)->Result<Self,FsError>{
  let mut volume=Self{fs:DurableFs::mount_healthy(disk)?};
  volume.listing_integrity()?;
  Ok(volume)
 }
 /// Re-read the mounted device and validate all file checksums plus both
 /// metadata copies without causing a write or automatic repair.
 pub fn mounted_health(&mut self)->Result<VolumeHealth,FsError>{
  let health=self.fs.mounted_health()?;
  self.listing_integrity()?;
  Ok(health)
 }
 /// Explicit recovery only after the whole hierarchical namespace passes
 /// integrity checks; otherwise a CRC-valid corrupted graph could be copied
 /// into both COW metadata heads and become unrecoverable.
 pub fn repair_redundancy(&mut self)->Result<bool,FsError>{
  self.listing_integrity()?;
  self.fs.repair_redundancy()
 }
 pub fn format_blank(disk:D)->Result<Self,FsError>{
  Ok(Self{fs:DurableFs::format_blank(disk)?})
 }
 /// Kernel-internal post-mount identity validation; inspection only.
 /// A caller must discard this mount if its validator returns an error.
 pub(crate) fn validate_device<E>(&mut self,
  validate:impl FnOnce(&mut D)->Result<(),E>)->Result<(),E>{
  self.fs.validate_device(validate)
 }
 pub fn into_device(self)->D{self.fs.into_device()}
 pub fn generation(&self)->u64{self.fs.generation()}
 /// An actual persistence barrier, forwarded to the selected block device.
 /// Unsupported storage MUST return an error instead of false success.
 pub fn sync(&mut self)->Result<(),FsError>{
  self.listing_integrity()?;
  self.fs.sync()
 }
 /// Metadata-only authorization for a kernel-issued process credential.
 /// Every directory in the path must be searchable. Symlinks are not followed.
 pub fn authorize_access(&mut self,credentials:Credentials,path:&str,access:u16)
  ->Result<(),FsError>{
  if access&!7!=0{return Err(FsError::InvalidName);}
  if path=="/"{
   return if (Permissions{owner:0,group:0,mode:0o755}).allows(credentials,access){Ok(())}
       else{Err(FsError::InvalidName)};
  }
  let p=checked(path,Kind::File)?;let name=p.path();
  for (offset,&byte) in name.as_bytes().iter().enumerate().skip(1){
   if byte!=b'/'{continue;}
   let ancestor=checked(&name[..offset],Kind::Directory)?;
   if !self.fs.access_path(ancestor.name(),credentials,SEARCH)?{return Err(FsError::InvalidName);}
   self.directory(ancestor.path())?;
  }
  self.access_object(credentials,p.path(),access)
 }
 fn access_object(&mut self,credentials:Credentials,path:&str,access:u16)
  ->Result<(),FsError>{
  let mut found=None;
  for kind in [Kind::File,Kind::Directory,Kind::Symlink]{
   let key=checked(path,kind)?;
   match self.fs.access_path(key.name(),credentials,access){
    Ok(allowed)=>{
     if found.is_some(){return Err(FsError::InvalidVolume);}
     found=Some(allowed);
    },Err(FsError::NotFound)=>{},Err(error)=>return Err(error),
   }
  }
  let allowed=found.ok_or(FsError::NotFound)?;
  if allowed{Ok(())}else{Err(FsError::InvalidName)}
 }
 /// Creating, removing and renaming names requires parent write+search,
 /// independently of permission on the existing file's data.
 pub fn authorize_parent(&mut self,credentials:Credentials,path:&str)
  ->Result<(),FsError>{
  let p=checked(path,Kind::File)?;
  let end=p.path().rfind('/').ok_or(FsError::InvalidName)?;
  if end==0{return self.authorize_access(credentials,"/",WRITE|SEARCH);}
  let parent=&p.path()[..end];
  self.authorize_access(credentials,parent,WRITE|SEARCH)?;
  self.directory(parent)
 }
 pub fn permissions(&mut self,path:&str)->Result<Permissions,FsError>{
  for kind in [Kind::File,Kind::Directory,Kind::Symlink]{
   let p=checked(path,kind)?;
   match self.fs.permissions_path(p.name()){
    Ok(permission)=>return Ok(permission),
    Err(FsError::NotFound)=>{},Err(error)=>return Err(error),
   }
  }
  Err(FsError::NotFound)
 }
 pub fn chmod_as(&mut self,credentials:Credentials,path:&str,mode:u16)
  ->Result<(),FsError>{
  self.update_permissions_as(credentials,path,|fs,key|fs.chmod_path(key,credentials,mode))
 }
 /// Trusted credential entrypoints. Symlink metadata is changed without
 /// following its target; ancestors still require SEARCH, including for no-ops.
 pub fn chown_as(&mut self,credentials:Credentials,path:&str,owner:u16)
  ->Result<(),FsError>{
  self.update_permissions_as(credentials,path,|fs,key|fs.chown_path(key,credentials,owner))
 }
 pub fn chgrp_as(&mut self,credentials:Credentials,path:&str,group:u16)
  ->Result<(),FsError>{
  self.update_permissions_as(credentials,path,|fs,key|fs.chgrp_path(key,credentials,group))
 }
 /// Bounded named-user permissions; mode group bits are the grant mask.
 /// No symlink traversal or caller-selected credential identity is introduced.
 pub fn set_named_user_as(&mut self,credentials:Credentials,path:&str,uid:u16,rights:Option<u16>)
  ->Result<(),FsError>{
  self.update_permissions_as(credentials,path,|fs,key|fs.set_named_user_path(key,credentials,uid,rights))
 }
 /// Volume-wide limits require a trusted root credential. Usage is derived
 /// from committed owned objects, including directory/symlink payloads.
 pub fn user_quota_view_as(&mut self,credentials:Credentials,uid:u16)
  ->Result<(u64,u64,Option<(u16,u32)>),FsError>{self.fs.user_quota_view(credentials,uid)}
 pub fn set_user_quota_as(&mut self,credentials:Credentials,uid:u16,limit:Option<(u16,u32)>)
  ->Result<(),FsError>{self.fs.set_user_quota(credentials,uid,limit)}
 fn update_permissions_as(&mut self,credentials:Credentials,path:&str,
  update:impl FnOnce(&mut DurableFs<D>,&str)->Result<(),FsError>)->Result<(),FsError>{
  self.authorize_access(credentials,path,0)?;
  for kind in [Kind::File,Kind::Directory,Kind::Symlink]{
   let p=checked(path,kind)?;
   match self.fs.permissions_path(p.name()){
    Ok(_)=>return update(&mut self.fs,p.name()),
    Err(FsError::NotFound)=>{},Err(error)=>return Err(error),
   }
  }
  Err(FsError::NotFound)
 }
 /// Check an explicitly named delegation on an existing regular file,
 /// including ancestor traversal and the effective mode mask.
 pub(crate) fn authorize_delegated_file(&mut self,owner:Credentials,path:&str)
  ->Result<(),FsError>{
  self.authorize_access(owner,path,READ|WRITE)?;
  let file=checked(path,Kind::File)?;
  if !self.fs.explicitly_granted_path(file.name(),owner,READ|WRITE)?{
   return Err(FsError::InvalidName);
  }
  Ok(())
 }
 pub fn create_as(&mut self,credentials:Credentials,path:&str,data:&[u8],mode:u16)
  ->Result<(),FsError>{
  self.create_as_with_limit(credentials,path,data,mode,MAX_FILE_BYTES)
 }
 /// Enforce a kernel-issued logical file cap before any filesystem mutation.
 /// This is a per-file ceiling, not yet a persisted per-user volume quota.
 pub fn create_as_with_limit(&mut self,credentials:Credentials,path:&str,
  data:&[u8],mode:u16,limit:usize)->Result<(),FsError>{
  if limit==0||limit>MAX_FILE_BYTES||data.len()>limit{
   return Err(FsError::Full);
  }
  self.authorize_parent(credentials,path)?;
  let p=checked(path,Kind::File)?;self.parents(&p)?;
  if self.conflicting(p.path(),Kind::File)?{return Err(FsError::Exists);}
  self.fs.create_owned_path(p.name(),data,credentials,mode)
 }
 pub fn mkdir_as(&mut self,credentials:Credentials,path:&str,mode:u16)
  ->Result<(),FsError>{
  self.authorize_parent(credentials,path)?;
  let p=checked(path,Kind::Directory)?;self.parents(&p)?;
  if self.conflicting(p.path(),Kind::Directory)?{return Err(FsError::Exists);}
  self.fs.create_owned_path(p.name(),DIR_MARKER,credentials,mode)
 }
 pub fn read_as(&mut self,credentials:Credentials,path:&str,out:&mut[u8])
  ->Result<usize,FsError>{self.authorize_access(credentials,path,READ)?;self.read(path,out)}
 /// Listing a directory requires read+search at the selected directory
 /// and search on all ancestors. Caller credentials come from the kernel.
 pub fn list_dir_as(&mut self,credentials:Credentials,path:&str,out:&mut[u8])
  ->Result<usize,FsError>{
  self.authorize_access(credentials,path,READ|SEARCH)?;
  self.list_dir(path,out)
 }
 /// Read an authenticated symlink's text without resolving the target.
 pub fn readlink_as(&mut self,credentials:Credentials,path:&str,out:&mut[u8])
  ->Result<usize,FsError>{
  self.authorize_access(credentials,path,READ)?;
  self.readlink(path,out)
 }
 pub fn write_at_as(&mut self,credentials:Credentials,path:&str,offset:u64,data:&[u8])
  ->Result<usize,FsError>{
  self.write_at_as_with_limit(credentials,path,offset,data,MAX_FILE_BYTES)
 }
 /// Authenticated, quota-capped write. Preflight existing CRC-verified
 /// length, prevent sparse holes/overflow and refuse expansion past limit
 /// BEFORE the durable COW write. Mount/volume-wide quotas remain pending.
 pub fn write_at_as_with_limit(&mut self,credentials:Credentials,path:&str,
  offset:u64,data:&[u8],limit:usize)->Result<usize,FsError>{
  if limit==0||limit>MAX_FILE_BYTES{return Err(FsError::Full);}
  self.authorize_access(credentials,path,WRITE)?;
  let current=self.file_len(path)?;
  let start=usize::try_from(offset).map_err(|_|FsError::TooLarge)?;
  if start>current{return Err(FsError::TooLarge);}
  let end=start.checked_add(data.len()).ok_or(FsError::TooLarge)?;
  if current.max(end)>limit{return Err(FsError::Full);}
  self.write_at(path,offset,data)
 }
 pub fn unlink_as(&mut self,credentials:Credentials,path:&str)->Result<(),FsError>{
  self.authorize_parent(credentials,path)?;self.authorize_access(credentials,path,0)?;self.unlink(path)
 }
 pub fn rename_file_as(&mut self,credentials:Credentials,source:&str,target:&str)
  ->Result<(),FsError>{
  self.authorize_parent(credentials,source)?;self.authorize_parent(credentials,target)?;
  self.authorize_access(credentials,source,0)?;self.rename_file(source,target)
 }
 /// Authenticated directory rename. Both source and destination parent
 /// directories must be writable/searchable, including their ancestors.
 /// Existing no-follow directory and subtree-cycle checks remain mandatory.
 pub fn rename_dir_as(&mut self,credentials:Credentials,source:&str,target:&str)
  ->Result<(),FsError>{
  // Refuse a self-descendant or namespace-root rename *before* disk I/O,
  // preserving the authenticated no-follow checks and durable transaction.
  if !crate::vfs_path::rename_stays_within_tree(source,target,"/")
    .map_err(|_|FsError::InvalidName)? {return Err(FsError::InvalidName);}
  self.authorize_parent(credentials,source)?;
  self.authorize_parent(credentials,target)?;
  self.authorize_access(credentials,source,0)?;
  self.rename_dir(source,target)
 }
 /// Refuse directory removal unless the caller controls its parent.
 pub fn rmdir_as(&mut self,credentials:Credentials,path:&str)
  ->Result<(),FsError>{
  self.authorize_parent(credentials,path)?;
  self.authorize_access(credentials,path,0)?;
  self.rmdir(path)
 }
 /// Publish a symlink with the creator's trusted credential in the same
 /// COW checkpoint as its payload, never via an unrestricted legacy entry.
 /// Symlinks are never resolved automatically during authorization.
 pub fn symlink_as(&mut self,credentials:Credentials,path:&str,target:&str)
  ->Result<(),FsError>{
  self.authorize_parent(credentials,path)?;
  let link=checked(path,Kind::Symlink)?;
  self.parents(&link)?;
  if self.conflicting(link.path(),Kind::Symlink)?{return Err(FsError::Exists);}
  let mut canonical=[0u8;MAX_TRANSFER];
  let n=normalize_absolute(target,&mut canonical).map_err(|_|FsError::InvalidName)?;
  if canonical[..n]!=target.as_bytes()[..]||link.path()==target{
   return Err(FsError::InvalidName);
  }
  self.fs.create_owned_path(link.name(),&canonical[..n],credentials,0o777)
 }
 /// Removing a symlink checks its own directory permissions. The linked
 /// target is never followed, inspected or modified by this operation.
 pub fn unlink_symlink_as(&mut self,credentials:Credentials,path:&str)
  ->Result<(),FsError>{
  self.authorize_parent(credentials,path)?;
  self.authorize_access(credentials,path,0)?;
  self.unlink_symlink(path)
 }
 fn contradictory_alias(&self,p:&Path)->bool{
  let mut own=false;let mut other=false;
  for ty in [b'd',b'f',b'l'] {
   let mut key=p.key;key[2]=ty;
   self.fs.visit_names(|n|{
    if n.as_bytes()==&key[1..p.key_len] {
     if ty==p.key[2]{own=true;}else{other=true;}
    }
   });
  }
  own && other
 }
 // Validate the entire chain iteratively; a leaf marker alone is insufficient.
 fn directory(&mut self,p:&str)->Result<(),FsError>{
  let k=checked(p,Kind::Directory)?;let name=k.path();
  for end in 1..=name.len(){
   if end!=name.len() && name.as_bytes()[end]!=b'/'{continue;}
   let prefix=checked(&name[..end],Kind::Directory)?;
   if self.contradictory_alias(&prefix){return Err(FsError::InvalidVolume);}
   let mut buf=[0u8;8];
   match self.fs.read_path(prefix.name(),&mut buf){
    Ok(8) if &buf==DIR_MARKER=>{},
    Ok(_)|Err(FsError::TooLarge)=>return Err(FsError::InvalidVolume),
    Err(e)=>return Err(e),
   }
  }
  Ok(())
 }
 // Metadata is bounded by the durable format, so snapshot names without heap
 // allocation before reading directory payloads through the mutable device.
 fn listing_integrity(&mut self)->Result<(),FsError>{
  let mut keys=[[0u8;24];crate::durablefs::MAX_FILES];
  let mut lengths=[0usize;crate::durablefs::MAX_FILES];let mut count=0;
  self.fs.visit_names(|name|{
   // Only ~d/~f are reserved by this VFS. Other flat legacy keys belong
   // to separate callers and must not be diagnosed as a corrupt namespace.
   if name.starts_with("~d") || name.starts_with("~f") ||
      name.starts_with("~l"){
    keys[count][..name.len()].copy_from_slice(name.as_bytes());
    lengths[count]=name.len();count+=1;
   }
  });
  for i in 0..count{
   let key=&keys[i][..lengths[i]];
   if key.len()<3 || !matches!(key[1],b'd'|b'f'|b'l'){return Err(FsError::InvalidVolume);}
   let mut logical=[0u8;24];logical[0]=b'/';
   for (j,&byte) in key[2..].iter().enumerate(){
    logical[j+1]=if byte==b'~'{b'/'}else{byte};
   }
   let kind=match key[1]{b'd'=>Kind::Directory,b'f'=>Kind::File,
     b'l'=>Kind::Symlink,_=>return Err(FsError::InvalidVolume)};
   let raw=core::str::from_utf8(&logical[..key.len()-1]).map_err(|_|FsError::InvalidVolume)?;
   let path=checked(raw,kind).map_err(|_|FsError::InvalidVolume)?;
   if &path.key[1..path.key_len]!=key || self.contradictory_alias(&path){return Err(FsError::InvalidVolume);}
   let result=if kind==Kind::Directory{self.directory(path.path())}else{self.parents(&path)};
   match result{Err(FsError::NotFound)=>return Err(FsError::InvalidVolume),other=>other?}
   if kind==Kind::Symlink{
    let mut payload=[0u8;MAX_TRANSFER];
    let n=self.fs.read_path(path.name(),&mut payload)?;
    let target=core::str::from_utf8(&payload[..n]).map_err(|_|FsError::InvalidVolume)?;
    let mut canonical=[0u8;MAX_TRANSFER];
    let len=normalize_absolute(target,&mut canonical).map_err(|_|FsError::InvalidVolume)?;
    if n!=len||canonical[..len]!=payload[..n]{return Err(FsError::InvalidVolume);}
   }
  }
  Ok(())
 }
 fn parents(&mut self,path:&Path)->Result<(),FsError>{
  // Canonical '/' is implicit; every intermediate component must exist.
  let name=path.path();
  for (offset,&byte) in name.as_bytes().iter().enumerate().skip(1){
   if byte==b'/'{self.directory(&name[..offset])?;}
  }
  Ok(())
 }
 fn conflicting(&mut self,p:&str,kind:Kind)->Result<bool,FsError>{
  for other in [Kind::Directory,Kind::File,Kind::Symlink]{
   if other==kind{continue;}
   let key=checked(p,other)?;
   let mut bytes=[0u8;MAX_TRANSFER];
   match self.fs.read_path(key.name(),&mut bytes){
    Ok(_)=>return Ok(true),
    Err(FsError::NotFound)=>{},
    Err(e)=>return Err(e),
   }
  }
  Ok(false)
 }
 /// Durable no-follow symlink: the link target is data, never an authority.
 /// No implicit user, VFS, or privileged kernel caller may resolve this link.
 pub fn symlink(&mut self,path:&str,target:&str)->Result<(),FsError>{
  let link=checked(path,Kind::Symlink)?;
  self.parents(&link)?;
  if self.conflicting(link.path(),Kind::Symlink)?{return Err(FsError::Exists);}
  let mut canonical=[0u8;MAX_TRANSFER];
  let len=normalize_absolute(target,&mut canonical).map_err(|_|FsError::InvalidName)?;
  if &canonical[..len]!=target.as_bytes()||link.path()==target{
   return Err(FsError::InvalidName);
  }
  self.fs.create_path(link.name(),&canonical[..len])
 }
 pub fn readlink(&mut self,path:&str,out:&mut[u8])->Result<usize,FsError>{
  let link=checked(path,Kind::Symlink)?;
  self.parents(&link)?;
  if self.contradictory_alias(&link){return Err(FsError::InvalidVolume);}
  let mut target=[0u8;MAX_TRANSFER];
  let n=self.fs.read_path(link.name(),&mut target)?;
  let text=core::str::from_utf8(&target[..n]).map_err(|_|FsError::InvalidVolume)?;
  let mut canonical=[0u8;MAX_TRANSFER];
  let len=normalize_absolute(text,&mut canonical).map_err(|_|FsError::InvalidVolume)?;
  if len!=n||canonical[..len]!=target[..n]{return Err(FsError::InvalidVolume);}
  if n>out.len(){return Err(FsError::TooLarge);}
  out[..n].copy_from_slice(&target[..n]);Ok(n)
 }
 pub fn unlink_symlink(&mut self,path:&str)->Result<(),FsError>{
  let link=checked(path,Kind::Symlink)?;
  self.parents(&link)?;
  if self.contradictory_alias(&link){return Err(FsError::InvalidVolume);}
  self.fs.delete_path(link.name())
 }
 pub fn mkdir(&mut self,path:&str)->Result<(),FsError>{
  let p=checked(path,Kind::Directory)?;
  self.parents(&p)?;
  if self.conflicting(p.path(),Kind::Directory)?{return Err(FsError::Exists);}
  self.fs.create_path(p.name(),DIR_MARKER)
 }
 pub fn rmdir(&mut self,path:&str)->Result<(),FsError>{
  let p=checked(path,Kind::Directory)?;
  self.directory(p.path())?;
  let mut prefix=[0u8;24];
  let stem=p.stem().as_bytes();
  if stem.len()+1>prefix.len(){return Err(FsError::InvalidName);}
  prefix[..stem.len()].copy_from_slice(stem);
  prefix[stem.len()]=b'~';
  let pref=&prefix[..stem.len()+1];
  let mut has_child=false;
  self.fs.visit_names(|name|{
   if name.len()>=3 && name.as_bytes()[0]==b'~' &&
      matches!(name.as_bytes()[1],b'f'|b'd'|b'l') &&
      name.as_bytes()[2..].starts_with(pref){has_child=true;}
  });
  if has_child{return Err(FsError::Full);}
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  self.fs.delete_path(p.name())
 }
 pub fn create(&mut self,path:&str,data:&[u8])->Result<(),FsError>{
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.conflicting(p.path(),Kind::File)?{return Err(FsError::Exists);}
  self.fs.create_path(p.name(),data)
 }
 pub fn read(&mut self,path:&str,out:&mut [u8])->Result<usize,FsError>{
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  self.fs.read_path(p.name(),out)
 }
 pub fn overwrite(&mut self,path:&str,data:&[u8])->Result<(),FsError>{
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  self.fs.overwrite_path(p.name(),data)
 }
 /// Offset-based read of existing files. A large on-disk file can be read
 /// through many small ring3 transfers without weakening CRC verification.
 pub fn read_at(&mut self,path:&str,offset:u64,
                out:&mut [u8])->Result<usize,FsError>{
  if out.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  self.fs.read_range_path(p.name(),offset,out)
 }
 /// Offset-based append or in-place overwrite. Do not allow sparse holes.
 pub fn write_at(&mut self,path:&str,offset:u64,
                 data:&[u8])->Result<usize,FsError>{
  self.write_at_with_publication(path,offset,data,false)
 }
 pub fn write_at_durable(&mut self,path:&str,offset:u64,
                         data:&[u8])->Result<usize,FsError>{
  self.write_at_with_publication(path,offset,data,true)
 }
 fn write_at_with_publication(&mut self,path:&str,offset:u64,data:&[u8],
                              durable:bool)->Result<usize,FsError>{
  if data.is_empty()||data.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  if durable{self.fs.write_range_durable_path(p.name(),offset,data)}
  else{self.fs.write_range_path(p.name(),offset,data)}
 }
 /// Return the length only after verifying the complete file payload.
 pub fn file_len(&mut self,path:&str)->Result<usize,FsError>{
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  self.fs.read_path(p.name(),&mut [0u8;MAX_FILE_BYTES])
 }
 /// Atomically resize an existing file, preserving its prefix. Extension
 /// materializes zero bytes; stale bytes from an older COW bank never leak.
 /// An unchanged length validates the payload but does not publish metadata.
 pub fn truncate(&mut self,path:&str,length:u64)->Result<(),FsError>{
  if length>MAX_FILE_BYTES as u64{return Err(FsError::TooLarge);}
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  let mut snapshot=[0u8;MAX_FILE_BYTES];
  let old=self.fs.read_path(p.name(),&mut snapshot)?;
  let length=length as usize;
  if length==old{return Ok(());}
  self.fs.overwrite_path(p.name(),&snapshot[..length])
 }
 /// Durable destination creation from a complete, CRC-verified source.
 /// The current R027 on-disk bank still limits file size; unlike small
 /// Terminal copy buffers this never silently truncates the source.
 /// Both paths are validated before any destination metadata publication.
 pub fn copy_file(&mut self,source:&str,target:&str)->Result<(),FsError>{
  let from=checked(source,Kind::File)?;
  let to=checked(target,Kind::File)?;
  if from.path()==to.path(){return Err(FsError::Exists);}
  self.parents(&from)?;self.parents(&to)?;
  if self.contradictory_alias(&from){return Err(FsError::InvalidVolume);}
  if self.conflicting(to.path(),Kind::File)?{return Err(FsError::Exists);}
  let mut data=[0u8;MAX_FILE_BYTES];
  let count=self.fs.read_path(from.name(),&mut data)?;
  self.fs.create_path(to.name(),&data[..count])
 }
 /// Update an existing destination atomically with the verified full
 /// source file, preserving the previous destination metadata on torn writes.
 /// Cannot cross the current fixed-bank volume's per-file size limit.
 pub fn copy_replace(&mut self,source:&str,destination:&str)->Result<(),FsError>{
  let from=checked(source,Kind::File)?;
  let to=checked(destination,Kind::File)?;
  if from.path()==to.path(){return Err(FsError::Exists);}
  self.parents(&from)?;self.parents(&to)?;
  if self.contradictory_alias(&from){return Err(FsError::InvalidVolume);}
  if self.conflicting(to.path(),Kind::File)?{return Err(FsError::Exists);}
  // Validate both existing files completely before any write transaction.
  let mut buffer=[0u8;MAX_FILE_BYTES];
  let count=self.fs.read_path(from.name(),&mut buffer)?;
  let mut prior=[0u8;MAX_FILE_BYTES];
  self.fs.read_path(to.name(),&mut prior)?;
  self.fs.overwrite_path(to.name(),&buffer[..count])
 }
 pub fn unlink(&mut self,path:&str)->Result<(),FsError>{
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  self.fs.delete_path(p.name())
 }
 pub fn rename_file(&mut self,source:&str,target:&str)->Result<(),FsError>{
  let from=checked(source,Kind::File)?;
  let to=checked(target,Kind::File)?;
  self.parents(&from)?;self.parents(&to)?;
  if self.contradictory_alias(&from){return Err(FsError::InvalidVolume);}
  if self.conflicting(to.path(),Kind::File)?{return Err(FsError::Exists);}
  self.fs.rename_path(from.name(),to.name())
 }
 pub fn rename_dir(&mut self,source:&str,target:&str)->Result<(),FsError>{
  let from=checked(source,Kind::Directory)?;
  let to=checked(target,Kind::Directory)?;
  if from.path()==to.path(){return Err(FsError::Exists);}
  // Refuse self-parenting and moves under any current descendant.
  if let Some(rest)=to.path().strip_prefix(from.path()){
   if rest.starts_with('/'){return Err(FsError::InvalidName);}
  }
  self.directory(from.path())?;
  self.parents(&to)?;
  if self.conflicting(to.path(),Kind::Directory)?{return Err(FsError::Exists);}
  let mut marker=[0u8;8];
  match self.fs.read_path(to.name(),&mut marker){
   Ok(_)=>Err(FsError::Exists),
   Err(FsError::NotFound)=>self.fs.rename_directory_tree(from.name(),to.name()),
   Err(e)=>Err(e),
  }
 }
 pub fn list_dir(&mut self,path:&str,out:&mut [u8])->Result<usize,FsError>{
  let mut canonical=[0u8;64];
  let len=normalize_absolute(path,&mut canonical).map_err(|_|FsError::InvalidName)?;
  let path=core::str::from_utf8(&canonical[..len]).map_err(|_|FsError::InvalidName)?;
  if path!="/"{self.directory(path)?;}
  self.listing_integrity()?;
  let stem=if path=="/"{None}else{Some(checked(path,Kind::Directory)?)};
  let prefix=stem.as_ref().map(|p|p.stem().as_bytes());
  let mut scratch=[0u8;MAX_TRANSFER];let mut used=0usize;
  self.fs.visit_names(|name|{
   let bytes=name.as_bytes();
   if bytes.len()<3||bytes[0]!=b'~'||!matches!(bytes[1],b'd'|b'f'|b'l'){
    return;
   }
   let base=&bytes[2..];
   let child=if let Some(pref)=prefix{
    if !base.starts_with(pref)||base.get(pref.len())!=Some(&b'~'){return;}
    &base[pref.len()+1..]
   }else{base};
   if child.is_empty()||child.contains(&b'~'){return;}
   let size=2+child.len()+1;  // d:name\n or f:name\n
   if used==usize::MAX{return;}
   if used+size>scratch.len(){used=usize::MAX;return;}
   scratch[used]=bytes[1];
   scratch[used+1]=b':';
   scratch[used+2..used+2+child.len()].copy_from_slice(child);
   scratch[used+2+child.len()]=b'\n';
   used+=size;
  });
  if used==usize::MAX{return Err(FsError::TooLarge);}
  if out.len()<used{return Err(FsError::TooLarge);}
  out[..used].copy_from_slice(&scratch[..used]);Ok(used)
 }
 pub fn dispatch(&mut self,action:u64,path:&str,second:&str,
                 data:&mut [u8],used:usize)->Result<usize,FsError>{
  if data.len()>MAX_TRANSFER||used>data.len(){return Err(FsError::TooLarge);}
  match action{
   1=>{self.mkdir(path)?;Ok(0)},
   2=>{self.rmdir(path)?;Ok(0)},
   3=>{self.create(path,&data[..used])?;Ok(0)},
   4=>self.read(path,data),
   5=>{self.overwrite(path,&data[..used])?;Ok(0)},
   6=>{self.unlink(path)?;Ok(0)},
   7=>{self.rename_file(path,second)?;Ok(0)},
   8=>self.list_dir(path,data),
   9=>{self.rename_dir(path,second)?;Ok(0)},
   // R009 privileged VFS batch: durable, full-file CRC-verified copy APIs.
   // The caller retains responsibility for syscall capability admission.
   10=>{self.copy_file(path,second)?;Ok(0)},
   11=>{self.copy_replace(path,second)?;Ok(0)},
   _=>Err(FsError::InvalidName)
  }
 }
}
pub fn operation(action:u64,path:&str,second:&str,
                 data:&mut [u8],used:usize)->Result<usize,FsError>{
 let mut disk=unsafe{AtaPio::probe()}.map_err(|_|FsError::Io)?;
 if disk.sector_count()!=128||crate::r030_ondevice::COUNT<MIN_SECTORS{
  return Err(FsError::InvalidVolume);
 }
 let window=BlockWindow::new(&mut disk,crate::r030_ondevice::START,
                           crate::r030_ondevice::COUNT)?;
 let mut vfs=HierVfs::mount(window)?;
 vfs.dispatch(action,path,second,data,used)
}
/// Separate read/write operation for range I/O while preserving the existing
/// pathname ABI for R031.3 and R031.4. Caller authorizes PID1 and copies buffers.
pub fn range_operation(action:u64,path:&str,offset:u64,
                       data:&mut [u8],used:usize)->Result<usize,FsError>{
 if data.len()>MAX_TRANSFER||used>data.len()||offset>MAX_FILE_BYTES as u64{
  return Err(FsError::TooLarge);
 }
 let mut disk=unsafe{AtaPio::probe()}.map_err(|_|FsError::Io)?;
 if disk.sector_count()!=128||crate::r030_ondevice::COUNT<MIN_SECTORS{
  return Err(FsError::InvalidVolume);
 }
 let window=BlockWindow::new(&mut disk,crate::r030_ondevice::START,
                            crate::r030_ondevice::COUNT)?;
 let mut vfs=HierVfs::mount(window)?;
 match action{
  10=>vfs.read_at(path,offset,data),
  11=>vfs.write_at(path,offset,&data[..used]),
  _=>Err(FsError::InvalidName)
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 use crate::block::{BlockError,SECTOR_BYTES};
 const COUNT:usize=100;
 #[derive(Clone)]
 struct Disk{blocks:[[u8;SECTOR_BYTES];COUNT],writes:usize,tear:Option<usize>}
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{COUNT as u64}
  fn read_sector(&mut self,lba:u64,out:&mut [u8;SECTOR_BYTES])->Result<(),BlockError>{
   *out=*self.blocks.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,lba:u64,from:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
   let to=self.blocks.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?;
   if self.tear==Some(self.writes){
    to[0]^=0xf0;return Err(BlockError::Io);
   }
   *to=*from;self.writes+=1;Ok(())
  }
 }
 fn fresh()->HierVfs<Disk>{
  HierVfs::format_blank(Disk{blocks:[[0;SECTOR_BYTES];COUNT],writes:0,tear:None}).unwrap()
 }
 #[test]fn persistent_owner_quota_rejects_growth_before_data_writes_and_reclaims_on_delete(){
  let root=Credentials::kernel(0,0);let owner=Credentials::kernel(1000,1000);
  let mut fs=fresh();fs.mkdir_as(root,"/shared",0o777).unwrap();
  fs.set_user_quota_as(root,1000,Some((1,5))).unwrap();
  fs.create_as(owner,"/shared/n",b"saved",0o600).unwrap();
  let before=fs.generation();
  assert_eq!(fs.create_as(owner,"/shared/x",b"x",0o600),Err(FsError::Full));
  assert_eq!(fs.write_at_as(owner,"/shared/n",5,b"x"),Err(FsError::Full));
  assert_eq!(fs.set_user_quota_as(owner,1000,None),Err(FsError::InvalidName));
  assert_eq!(fs.set_user_quota_as(root,1000,Some((1,4))),Err(FsError::Full));
  assert_eq!(fs.generation(),before);
  fs.rename_file_as(owner,"/shared/n","/shared/m").unwrap();
  let mut fs=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(fs.write_at_as(owner,"/shared/m",5,b"x"),Err(FsError::Full));
  let mut out=[0;5];assert_eq!(fs.read_as(owner,"/shared/m",&mut out),Ok(5));assert_eq!(&out,b"saved");
  fs.unlink_as(owner,"/shared/m").unwrap();fs.create_as(owner,"/shared/x",b"again",0o600).unwrap();
  fs.set_user_quota_as(root,2000,Some((0,0))).unwrap();let before=fs.generation();
  assert_eq!(fs.chown_as(root,"/shared/x",2000),Err(FsError::Full));assert_eq!(fs.generation(),before);
  fs.set_user_quota_as(root,1000,None).unwrap();
  fs.create_as(owner,"/shared/y",b"allowed",0o600).unwrap();
 }
 #[test]fn torn_quota_removal_cannot_acknowledge_a_limit_reset(){
  let root=Credentials::kernel(0,0);let owner=Credentials::kernel(1000,1000);
  let mut fs=fresh();fs.create_as(root,"/n",b"saved",0o600).unwrap();
  fs.chown_as(root,"/n",1000).unwrap();fs.set_user_quota_as(root,1000,Some((1,5))).unwrap();
  let mut disk=fs.into_device();disk.tear=Some(disk.writes);let data=disk.blocks;
  let mut fs=HierVfs::mount(disk).unwrap();assert_eq!(fs.set_user_quota_as(root,1000,None),Err(FsError::Io));
  let mut disk=fs.into_device();disk.tear=None;assert_eq!(disk.blocks[2..],data[2..]);
  let mut fs=HierVfs::mount_consistent_recovery(disk).unwrap();
  assert_eq!(fs.write_at_as(owner,"/n",5,b"x"),Err(FsError::Full));
  let mut out=[0;5];assert_eq!(fs.read_as(owner,"/n",&mut out),Ok(5));assert_eq!(&out,b"saved");
 }
 #[test]fn named_user_directory_search_leaf_mask_and_revocation_survive_remount(){
  let root=Credentials::kernel(0,0);let owner=Credentials::kernel(100,7);
  let guest=Credentials::kernel(200,9);let outsider=Credentials::kernel(300,9);
  let mut fs=fresh();fs.mkdir_as(root,"/private",0o710).unwrap();
  fs.chown_as(root,"/private",owner.uid()).unwrap();
  fs.create_as(owner,"/private/n",b"saved",0o640).unwrap();
  fs.set_named_user_as(owner,"/private/n",guest.uid(),Some(4)).unwrap();
  let mut out=[0xa5;5];
  assert_eq!(fs.read_as(guest,"/private/n",&mut out),Err(FsError::InvalidName));
  assert_eq!(out,[0xa5;5]);fs.set_named_user_as(owner,"/private",guest.uid(),Some(1)).unwrap();

  // The owner's data and metadata updates must preserve isolation and ACLs.
  assert_eq!(fs.write_at_as(owner,"/private/n",0,b"edited"),Ok(6));
  fs.rename_file_as(owner,"/private/n","/private/m").unwrap();
  let mut fs=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(fs.permissions("/private/m"),Permissions::new(100,7,0o640).ok_or(FsError::InvalidName));
  let mut out=[0xa5;6];
  assert_eq!(fs.read_as(owner,"/private/n",&mut out),Err(FsError::NotFound));
  assert_eq!(fs.read_as(outsider,"/private/m",&mut out),Err(FsError::InvalidName));
  assert_eq!(out,[0xa5;6]);
  assert_eq!(fs.read_as(owner,"/private/m",&mut out),Ok(6));assert_eq!(&out,b"edited");
  assert_eq!(fs.read_as(guest,"/private/m",&mut out),Ok(6));assert_eq!(&out,b"edited");
  let generation=fs.generation();
  assert_eq!(fs.write_at_as(guest,"/private/m",0,b"x"),Err(FsError::InvalidName));
  assert_eq!(fs.rename_file_as(guest,"/private/m","/private/y"),Err(FsError::InvalidName));
  assert_eq!(fs.set_named_user_as(guest,"/private/m",201,Some(4)),Err(FsError::InvalidName));
  assert_eq!(fs.generation(),generation);

  fs.set_named_user_as(owner,"/private/m",guest.uid(),Some(0)).unwrap();
  // Explicit deny must not fall back to group/other permissions.
  fs.chmod_as(owner,"/private/m",0o644).unwrap();
  let mut fs=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  out.fill(0xa5);
  assert_eq!(fs.read_as(guest,"/private/m",&mut out),Err(FsError::InvalidName));
  assert_eq!(out,[0xa5;6]);
  fs.set_named_user_as(owner,"/private/m",guest.uid(),None).unwrap();
  assert_eq!(fs.read_as(guest,"/private/m",&mut out),Ok(6));assert_eq!(&out,b"edited");
 }
 #[test]fn torn_named_user_publication_recovers_old_access_without_data_rewrite(){
  let root=Credentials::kernel(0,0);let guest=Credentials::kernel(200,9);
  let mut fs=fresh();fs.create_as(root,"/note",b"saved",0o640).unwrap();
  let mut device=fs.into_device();let data=device.blocks;device.tear=Some(device.writes);
  let mut fs=HierVfs::mount(device).unwrap();
  assert_eq!(fs.set_named_user_as(root,"/note",200,Some(4)),Err(FsError::Io));
  let mut device=fs.into_device();device.tear=None;
  assert_eq!(device.blocks[2..],data[2..]);
  let mut fs=HierVfs::mount_consistent_recovery(device).unwrap();let mut out=[0xa5;5];
  assert_eq!(fs.read_as(guest,"/note",&mut out),Err(FsError::InvalidName));
  assert_eq!(out,[0xa5;5]);assert_eq!(fs.read_as(root,"/note",&mut out),Ok(5));
 }
 #[test]fn ownership_changes_persist_and_revoke_old_owner_access(){
  let root=Credentials::kernel(0,0);let alice=Credentials::kernel(100,7);
  let bob=Credentials::kernel(200,8);let mut fs=fresh();
  fs.create_as(root,"/note",b"saved",0o600).unwrap();
  let before=fs.generation();fs.chown_as(root,"/note",100).unwrap();
  assert_eq!(fs.generation(),before+1);
  fs.chgrp_as(alice,"/note",7).unwrap();
  let before=fs.generation();fs.chgrp_as(alice,"/note",7).unwrap();
  assert_eq!(fs.generation(),before);
  assert_eq!(fs.chown_as(alice,"/note",200),Err(FsError::InvalidName));
  assert_eq!(fs.chgrp_as(alice,"/note",8),Err(FsError::InvalidName));
  assert_eq!(fs.chgrp_as(bob,"/note",8),Err(FsError::InvalidName));
  assert_eq!(fs.generation(),before);
  fs.chown_as(root,"/note",200).unwrap();
  let mut fs=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(fs.permissions("/note"),Ok(Permissions::new(200,7,0o600).unwrap()));
  let mut out=[0xa5;5];
  assert_eq!(fs.read_as(alice,"/note",&mut out),Err(FsError::InvalidName));
  assert_eq!(out,[0xa5;5]);assert_eq!(fs.read_as(bob,"/note",&mut out),Ok(5));
  assert_eq!(&out,b"saved");
 }
 #[test]fn ownership_updates_require_search_and_never_follow_symlinks(){
  let root=Credentials::kernel(0,0);let alice=Credentials::kernel(100,7);
  let mut fs=fresh();fs.mkdir_as(root,"/private",0o700).unwrap();
  fs.create_as(root,"/private/n",b"secret",0o600).unwrap();
  fs.symlink_as(root,"/link","/private/n").unwrap();
  fs.chown_as(root,"/link",100).unwrap();fs.chgrp_as(alice,"/link",7).unwrap();
  let before=fs.generation();
  assert_eq!(fs.chgrp_as(alice,"/private/n",7),Err(FsError::InvalidName));
  assert_eq!(fs.chown_as(root,"/absent",100),Err(FsError::NotFound));
  assert_eq!(fs.generation(),before);
  fs.chown_as(root,"/private",100).unwrap();
  let mut fs=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(fs.permissions("/link").unwrap().owner,100);
  assert_eq!(fs.permissions("/link").unwrap().group,7);
  assert_eq!(fs.permissions("/private").unwrap().owner,100);
  assert_eq!(fs.permissions("/private/n").unwrap().owner,0);
  let mut out=[0;16];let n=fs.readlink_as(alice,"/link",&mut out).unwrap();
  assert_eq!(&out[..n],b"/private/n");
 }
 #[test]fn torn_ownership_checkpoint_recovers_previous_permissions_and_data(){
  let root=Credentials::kernel(0,0);let mut fs=fresh();
  fs.create_as(root,"/note",b"saved",0o600).unwrap();let disk=fs.into_device();
  for group in [false,true]{
   let mut device=disk.clone();device.tear=Some(device.writes);
   let mut fs=HierVfs::mount(device).unwrap();
   let result=if group{fs.chgrp_as(root,"/note",7)}else{fs.chown_as(root,"/note",100)};
   assert_eq!(result,Err(FsError::Io));
   let mut device=fs.into_device();device.tear=None;
   let mut fs=HierVfs::mount_consistent_recovery(device).unwrap();
   assert_eq!(fs.permissions("/note").unwrap(),Permissions::new(0,0,0o600).unwrap());
   let mut out=[0;5];assert_eq!(fs.read_as(root,"/note",&mut out),Ok(5));assert_eq!(&out,b"saved");
  }
 }
 #[test]fn m1_gate20_w3_next_quota_enforced_before_metadata_mutation(){
  let root=Credentials::kernel(0,0);
  let mut fs=fresh();
  fs.create_as_with_limit(root,"/test",b"abc",0o600,4).unwrap();
  assert_eq!(fs.write_at_as_with_limit(root,"/test",3,b"x",4),Ok(1));
  let before=fs.generation();
  assert_eq!(fs.write_at_as_with_limit(root,"/test",4,b"y",4),Err(FsError::Full));
  assert_eq!(fs.create_as_with_limit(root,"/other",b"abcde",0o600,4),Err(FsError::Full));
  assert_eq!(fs.generation(),before);
  let mut out=[0u8;4];
  let mut remounted=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(remounted.read_as(root,"/test",&mut out),Ok(4));
  assert_eq!(&out,b"abcx");
 }
 #[test]
 fn m1_gate12_authenticated_listing_and_readlink_isolate_owner_and_remount(){
  let root=Credentials::kernel(0,0);
  let alice=Credentials::kernel(100,7);
  let bob=Credentials::kernel(200,8);
  let mut fs=fresh();
  fs.mkdir_as(root,"/home",0o777).unwrap();
  fs.mkdir_as(alice,"/home/alice",0o700).unwrap();
  fs.create_as(alice,"/home/alice/n",b"payload",0o600).unwrap();
  fs.symlink_as(alice,"/home/alice/link","/private").unwrap();
  let original_generation=fs.generation();
  let mut out=[0x5au8;MAX_TRANSFER];
  assert!(fs.list_dir_as(bob,"/home/alice",&mut out).is_err());
  assert_eq!(out,[0x5a;MAX_TRANSFER]);
  assert!(fs.readlink_as(bob,"/home/alice/link",&mut out).is_err());
  assert_eq!(out,[0x5a;MAX_TRANSFER]);
  let n=fs.list_dir_as(alice,"/home/alice",&mut out).unwrap();
  assert_eq!(n,11);
  assert!(out[..n].windows(4).any(|line|line==b"f:n\n"));
  assert!(out[..n].windows(7).any(|line|line==b"l:link\n"));
  let n=fs.readlink_as(alice,"/home/alice/link",&mut out).unwrap();
  assert_eq!(&out[..n],b"/private");
  assert_eq!(fs.generation(),original_generation);
  let mut reboot=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(reboot.readlink_as(alice,"/home/alice/link",&mut out),Ok(8));
  assert_eq!(&out[..8],b"/private");
  assert!(reboot.list_dir_as(bob,"/home/alice",&mut out).is_err());
 }
 #[test]
 fn m1_gate11_authenticated_directory_move_persists_and_blocks_cross_owner(){
  let root=Credentials::kernel(0,0);
  let alice=Credentials::kernel(100,7);
  let bob=Credentials::kernel(200,8);
  let mut fs=fresh();
  fs.mkdir_as(root,"/home",0o777).unwrap();
  fs.mkdir_as(root,"/private",0o700).unwrap();
  fs.mkdir_as(alice,"/home/work",0o700).unwrap();
  fs.mkdir_as(alice,"/home/work/docs",0o700).unwrap();
  fs.create_as(alice,"/home/work/docs/a",b"saved",0o600).unwrap();
  let generation=fs.generation();
  assert!(fs.rename_dir_as(bob,"/home/work/docs","/private/docs").is_err());
  assert!(fs.rename_dir_as(alice,"/home/work/docs","/private/docs").is_err());
  assert!(fs.rename_dir_as(alice,"/home/work","/home/work/loop").is_err());
  assert_eq!(fs.generation(),generation);
  fs.rename_dir_as(alice,"/home/work/docs","/home/work/new").unwrap();
  let mut out=[0u8;16];
  assert_eq!(fs.read_as(alice,"/home/work/new/a",&mut out),Ok(5));
  assert_eq!(&out[..5],b"saved");
  assert_eq!(fs.read_as(alice,"/home/work/docs/a",&mut out),Err(FsError::NotFound));
  let mut reboot=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(reboot.read_as(alice,"/home/work/new/a",&mut out),Ok(5));
  assert_eq!(&out[..5],b"saved");
  assert_eq!(reboot.rmdir_as(alice,"/home/work/new"),Err(FsError::Full));
  assert_eq!(reboot.unlink_as(alice,"/home/work/new/a"),Ok(()));
  assert_eq!(reboot.rmdir_as(alice,"/home/work/new"),Ok(()));
 }
 #[test]
 fn m1_gate11_owned_symlink_never_traverses_target_and_denies_cross_owner(){
  let root=Credentials::kernel(0,0);
  let alice=Credentials::kernel(100,7);
  let bob=Credentials::kernel(200,8);
  let mut fs=fresh();
  fs.mkdir_as(root,"/home",0o777).unwrap();
  fs.mkdir_as(root,"/private",0o700).unwrap();
  fs.mkdir_as(alice,"/home/work",0o700).unwrap();
  let generation=fs.generation();
  assert!(fs.symlink_as(bob,"/home/work/link","/private").is_err());
  assert_eq!(fs.symlink_as(alice,"/home/work/link","/private/../keys"),
   Err(FsError::InvalidName));
  assert_eq!(fs.generation(),generation);
  fs.symlink_as(alice,"/home/work/link","/private").unwrap();
  let permission=fs.permissions("/home/work/link").unwrap();
  assert_eq!((permission.owner,permission.group),(100,7));
  assert_eq!(fs.read_as(alice,"/home/work/link",&mut [0u8;16]),
   Err(FsError::NotFound));
  assert!(fs.unlink_symlink_as(bob,"/home/work/link").is_err());
  assert_eq!(fs.unlink_symlink_as(alice,"/home/work/link"),Ok(()));
  let mut reboot=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(reboot.readlink("/home/work/link",&mut [0u8;16]),
   Err(FsError::NotFound));
  assert_eq!(reboot.permissions("/private").unwrap().owner,0);
 }
 #[test]fn healthy_admission_rejects_checksummed_inconsistent_namespaces_without_writes(){
  struct Inspect<'a>(&'a mut Disk);
  impl BlockDevice for Inspect<'_>{
   fn sector_count(&self)->u64{self.0.sector_count()}
   fn read_sector(&mut self,l:u64,b:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{self.0.read_sector(l,b)}
   fn write_sector(&mut self,_:u64,_:&[u8;SECTOR_BYTES])->Result<(),BlockError>{panic!("mount attempted repair")}
  }
  for case in 0..7{
   let mut fs=fresh();
   match case{
    0=>{fs.fs.create_path("/~dmissing~child",DIR_MARKER).unwrap();},
    1=>{fs.fs.create_path("/~dbad",b"BAD DIR!").unwrap();},
    2=>{fs.mkdir("/same").unwrap();fs.fs.create_path("/~fsame",b"alias").unwrap();},
    3=>{fs.fs.create_path("/~fmissing~leaf",b"orphan").unwrap();},
    4=>{fs.fs.create_path("/~da~~b",DIR_MARKER).unwrap();},
    5=>{fs.fs.create_path("/~llink",b"relative").unwrap();},
    _=>{fs.fs.create_path("/~llink",b"/a//b").unwrap();},
   }
   let mut disk=fs.into_device();
   assert_eq!(DurableFs::inspect_health(&mut disk).unwrap().redundancy,
       crate::durablefs::Redundancy::Healthy);
   let before=disk.blocks;let writes=disk.writes;
   assert!(matches!(HierVfs::mount_healthy(Inspect(&mut disk)),Err(FsError::InvalidVolume)),"case {case}");
   assert_eq!(disk.blocks,before);assert_eq!(disk.writes,writes);
  }
 }
 #[test]fn healthy_admission_preserves_valid_nested_links_legacy_keys_and_generation(){
  let mut fs=fresh();fs.mkdir("/a").unwrap();fs.mkdir("/a/b").unwrap();
  fs.create("/a/b/n",b"saved").unwrap();fs.symlink("/a/link","/a/b/n").unwrap();
  fs.fs.create_path("/~x-legacy",b"opaque").unwrap();
  let generation=fs.generation();let disk=fs.into_device();
  let before=disk.blocks;let writes=disk.writes;
  let mut mounted=HierVfs::mount_healthy(disk).unwrap();
  assert_eq!(mounted.generation(),generation);
  let mut bytes=[0;16];assert_eq!(mounted.read("/a/b/n",&mut bytes),Ok(5));
  assert_eq!(&bytes[..5],b"saved");
  assert_eq!(mounted.readlink("/a/link",&mut bytes),Ok(6));
  assert_eq!(&bytes[..6],b"/a/b/n");
  let disk=mounted.into_device();assert_eq!(disk.blocks,before);assert_eq!(disk.writes,writes);
 }
 #[test]fn healthy_admission_propagates_namespace_read_failure_after_cow_health_verification(){
  struct Reads<'a>{disk:&'a mut Disk,count:usize,fail:Option<usize>}
  impl BlockDevice for Reads<'_>{
   fn sector_count(&self)->u64{self.disk.sector_count()}
   fn read_sector(&mut self,l:u64,b:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
    let current=self.count;self.count+=1;
    if self.fail==Some(current){return Err(BlockError::Io);}
    self.disk.read_sector(l,b)
   }
   fn write_sector(&mut self,_:u64,_:&[u8;SECTOR_BYTES])->Result<(),BlockError>{panic!("mount wrote")}
  }
  let mut fs=fresh();fs.mkdir("/a").unwrap();fs.create("/a/n",b"saved").unwrap();
  let mut disk=fs.into_device();let reads=Reads{disk:&mut disk,count:0,fail:None};
  let mut reads=DurableFs::mount_healthy(reads).unwrap().into_device();
  let health_reads=reads.count;reads.count=0;reads.fail=Some(health_reads);
  assert!(matches!(HierVfs::mount_healthy(reads),Err(FsError::Io)));
 }
 #[test]fn r114_durable_links_never_follow_across_vfs_or_mounts(){
  let mut fs=fresh();
  fs.create("/note",b"secret").unwrap();
  fs.mkdir("/dir").unwrap();
  fs.symlink("/dir/link","/note").unwrap();
  let mut buf=[0xabu8;32];
  assert_eq!(fs.readlink("/dir/link",&mut buf),Ok(5));
  assert_eq!(&buf[..5],b"/note");
  assert_eq!(fs.read("/dir/link",&mut buf),Err(FsError::NotFound));
  assert_eq!(fs.read_at("/dir/link",0,&mut buf),Err(FsError::NotFound));
  assert_eq!(fs.mkdir("/dir/link"),Err(FsError::Exists));
  assert_eq!(fs.create("/dir/link",b"overwrite"),Err(FsError::Exists));
  assert_eq!(fs.create("/dir/link/escape",b"oops"),Err(FsError::NotFound));
  assert_eq!(fs.list_dir("/dir",&mut buf),Ok(7));
  assert_eq!(&buf[..7],b"l:link\n");
  assert_eq!(fs.rmdir("/dir"),Err(FsError::Full));
  let mut fs=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  assert_eq!(fs.rename_dir("/dir","/other"),Ok(()));
  assert_eq!(fs.readlink("/other/link",&mut buf),Ok(5));
  assert_eq!(fs.read("/other/link",&mut buf),Err(FsError::NotFound));
  fs.unlink_symlink("/other/link").unwrap();
  assert_eq!(fs.read("/note",&mut buf),Ok(6));
  assert_eq!(&buf[..6],b"secret");
 }
 #[test]fn r114_symlink_invalid_or_malformed_payload_is_fail_closed(){
  let mut fs=fresh();
  fs.mkdir("/safe").unwrap();
  for bad in ["note","/safe/../note","/safe//note","/safe/./note"]{
   assert_eq!(fs.symlink("/safe/link",bad),Err(FsError::InvalidName));
  }
  assert_eq!(fs.symlink("/safe/self","/safe/self"),Err(FsError::InvalidName));
  assert_eq!(fs.symlink("/safe/link","/protected"),Ok(()));
  let generation=fs.generation();
  let mut too_short=[0x9cu8;2];
  assert_eq!(fs.readlink("/safe/link",&mut too_short),Err(FsError::TooLarge));
  assert_eq!(too_short,[0x9c;2]);
  assert_eq!(fs.generation(),generation);
  fs.fs.overwrite_path("/~lsafe~link",b"/safe/../escape").unwrap();
  let disk=fs.into_device();
  let writes=disk.writes;
  assert!(matches!(HierVfs::mount_consistent_recovery(disk.clone()),
      Err(FsError::InvalidVolume)));
  let mut fs=HierVfs::mount(disk).unwrap();
  assert_eq!(fs.readlink("/safe/link",&mut [0u8;32]),
      Err(FsError::InvalidVolume));
  assert_eq!(fs.into_device().writes,writes);
 }

 #[test]fn r108_recovery_mount_returns_last_whole_directory_tree_after_torn_head(){
  let mut fs=fresh();
  fs.mkdir("/a").unwrap();
  fs.mkdir("/a/b").unwrap();
  fs.create("/a/b/item",b"not-committed").unwrap();
  let before=fs.into_device();
  let mut disk=before.clone();
  // Creation is generation 4 (head 1). Corrupt only that last
  // checkpoint; generation 3's complete /a and /a/b tree stays valid.
  disk.blocks[1][0]^=0x31;
  let writes=disk.writes;
  let mut recovered=HierVfs::mount_consistent_recovery(disk).unwrap();
  let mut out=[0x7b;MAX_TRANSFER];
  assert_eq!(recovered.read("/a/b/item",&mut out),Err(FsError::NotFound));
  assert_eq!(recovered.list_dir("/a/b",&mut out),Ok(0));
  assert_eq!(recovered.list_dir("/a",&mut out),Ok(4));
  assert_eq!(&out[..4],b"d:b\n");
  let disk=recovered.into_device();
  assert_eq!(disk.writes,writes);
 }
 #[test]fn r108_recovery_mount_refuses_orphaned_file_even_if_cow_crc_is_valid(){
  let disk=Disk{blocks:[[0;SECTOR_BYTES];COUNT],writes:0,tear:None};
  let mut raw=DurableFs::format_blank(disk).unwrap();
  // The underlying flat COW metadata is individually checksummed and
  // valid, but this entry names a file under a missing parent directory.
  raw.create_path("/~fa~b~item",b"unowned").unwrap();
  let disk=raw.into_device();
  let original_writes=disk.writes;
  assert!(matches!(HierVfs::mount_consistent_recovery(disk.clone()),
                  Err(FsError::InvalidVolume)));
  assert_eq!(disk.writes,original_writes);
  let mut legacy=DurableFs::mount(disk).unwrap();
  let mut data=[0u8;16];
  assert_eq!(legacy.read_path("/~fa~b~item",&mut data),Ok(7));
  assert_eq!(&data[..7],b"unowned");
 }
 #[test]fn m1_truncate_preserves_prefix_zero_fills_and_survives_remount(){
  let mut v=fresh();v.mkdir("/shared").unwrap();
  v.create("/shared/note",b"secret trailing bytes").unwrap();
  v.truncate("/shared/note",3).unwrap();
  v.truncate("/shared/note",700).unwrap();
  assert_eq!(v.file_len("/shared/note"),Ok(700));
  let mut v=HierVfs::mount(v.into_device()).unwrap();
  let mut bytes=[0xff;MAX_FILE_BYTES];
  assert_eq!(v.read("/shared/note",&mut bytes),Ok(700));
  assert_eq!(&bytes[..3],b"sec");assert!(bytes[3..700].iter().all(|&b|b==0));
  v.truncate("/shared/note",0).unwrap();
  let mut v=HierVfs::mount(v.into_device()).unwrap();
  assert_eq!(v.file_len("/shared/note"),Ok(0));
 }
 // Serialized test borrows let two independent mount snapshots observe
 // one device. This models ordered competing commits, not simultaneous I/O.
 struct SharedDisk(std::rc::Rc<std::cell::RefCell<Disk>>);
 impl BlockDevice for SharedDisk{
  fn sector_count(&self)->u64{self.0.borrow().sector_count()}
  fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{self.0.borrow_mut().read_sector(lba,out)}
  fn write_sector(&mut self,lba:u64,input:&[u8;SECTOR_BYTES])->Result<(),BlockError>{self.0.borrow_mut().write_sector(lba,input)}
 }

 #[test]fn g6_scoped_distinct_credential_writers_reopen_after_conflicting_checkpoint(){
  let root=Credentials::kernel(0,0);
  let alice=Credentials::kernel(100,77);
  let bob=Credentials::kernel(200,88);
  let same_group=Credentials::kernel(300,77);
  let denied_member=Credentials::kernel(400,77);
  let unrelated=Credentials::kernel(500,88);
  let actors=[alice,bob];
  let patches=[*b"AA",*b"BB"];
  let offsets=[1,2];
  let old="/mix/item";let new="/mix/final";
  for first in [0,1]{
   let mut fs=fresh();fs.mkdir_as(root,"/mix",0o777).unwrap();
   fs.create_as(alice,old,b"abcdef",0o660).unwrap();
   fs.set_named_user_as(alice,old,bob.uid(),Some(6)).unwrap();
   fs.set_named_user_as(alice,old,denied_member.uid(),Some(0)).unwrap();
   let generation=fs.generation();
   let shared=std::rc::Rc::new(std::cell::RefCell::new(fs.into_device()));
   let mut winner=HierVfs::mount(SharedDisk(shared.clone())).unwrap();
   let mut contender=HierVfs::mount(SharedDisk(shared.clone())).unwrap();
   let second=1-first;
   for (mount,who) in [(&mut winner,actors[first]),(&mut contender,actors[second])]{
    assert_eq!(mount.generation(),generation);
    let mut out=[0;6];
    assert_eq!(mount.read_as(who,old,&mut out),Ok(6));assert_eq!(&out,b"abcdef");
   }
   assert_eq!(winner.write_at_as(actors[first],old,offsets[first],&patches[first]),Ok(2));
   let writes=shared.borrow().writes;
   assert_eq!(contender.write_at_as(actors[second],old,offsets[second],&patches[second]),
    Err(FsError::InvalidVolume));
   assert_eq!(shared.borrow().writes,writes);
   let mut out=[0;6];
   assert_eq!(winner.read_as(actors[first],old,&mut out),Ok(6));
   assert_eq!(&out,if first==0{b"aAAdef"}else{b"abBBef"});

   let mut retry=HierVfs::mount_consistent_recovery(SharedDisk(shared.clone())).unwrap();
   assert_eq!(retry.write_at_as(actors[second],old,offsets[second],&patches[second]),Ok(2));
   assert_eq!(retry.generation(),generation+2);
   retry.rename_file_as(alice,old,new).unwrap();
   let mut cold=HierVfs::mount_consistent_recovery(SharedDisk(shared.clone())).unwrap();
   assert_eq!(cold.generation(),generation+3);
   assert_eq!(cold.permissions(new),Ok(Permissions{owner:100,group:77,mode:0o660}));
   assert_eq!(cold.read_as(alice,old,&mut out),Err(FsError::NotFound));
   for reader in [alice,bob,same_group]{
    assert_eq!(cold.authorize_access(reader,new,READ|WRITE),Ok(()));
    assert_eq!(cold.read_as(reader,new,&mut out),Ok(6));
    assert_eq!(&out,if first==0{b"aABBef"}else{b"aAABef"});
   }
   let writes=shared.borrow().writes;
   for reader in [denied_member,unrelated]{
    out.fill(0xa5);
    assert_eq!(cold.read_as(reader,new,&mut out),Err(FsError::InvalidName));
    assert_eq!(out,[0xa5;6]);
    assert_eq!(cold.write_at_as(reader,new,0,b"x"),Err(FsError::InvalidName));
   }
   assert_eq!(shared.borrow().writes,writes);
  }
 }
 #[test]fn m1_truncate_corrupt_payload_rejects_stat_and_same_length_without_writes(){
  let mut v=fresh();v.create("/note",b"verified").unwrap();
  let disk=v.into_device();
  // Locate the payload in the scratch image, without depending on a COW bank.
  let payload=disk.blocks.iter().position(|b|&b[..8]==b"verified").unwrap();
  let mut v=HierVfs::mount(disk.clone()).unwrap();
  assert_eq!(v.file_len("/note"),Ok(8));
  let shared=std::rc::Rc::new(std::cell::RefCell::new(v.into_device()));
  let mut v=HierVfs::mount(SharedDisk(shared.clone())).unwrap();
  shared.borrow_mut().blocks[payload][0]^=1;
  let before=shared.borrow().writes;
  assert_eq!(v.file_len("/note"),Err(FsError::InvalidVolume));
  assert_eq!(v.truncate("/note",8),Err(FsError::InvalidVolume));
  assert_eq!(shared.borrow().writes,before);
 }
 #[test]fn m1_truncate_bounds_missing_directory_and_noop_are_atomic(){
  let mut v=fresh();v.mkdir("/dir").unwrap();v.create("/note",b"safe").unwrap();
  let generation=v.generation();
  assert_eq!(v.truncate("/note",MAX_FILE_BYTES as u64+1),Err(FsError::TooLarge));
  assert_eq!(v.truncate("/absent",0),Err(FsError::NotFound));
  assert_eq!(v.truncate("/dir",0),Err(FsError::NotFound));
  assert_eq!(v.truncate("/dir/../note",0),Err(FsError::InvalidName));
  assert_eq!(v.truncate("/note",4),Ok(()));assert_eq!(v.generation(),generation);
  let device=v.into_device();let writes=device.writes;let blocks=device.blocks;
  let mut v=HierVfs::mount(device).unwrap();v.truncate("/note",4).unwrap();
  let device=v.into_device();assert_eq!(device.writes,writes);assert_eq!(device.blocks,blocks);
 }
 #[test]fn m1_truncate_torn_cow_keeps_original_until_metadata_publication(){
  let mut v=fresh();v.create("/note",b"original").unwrap();
  let disk=v.into_device();
  for cut in 0..5{
   let mut device=disk.clone();device.tear=Some(device.writes+cut);
   let mut v=HierVfs::mount(device).unwrap();
   assert_eq!(v.truncate("/note",MAX_FILE_BYTES as u64),Err(FsError::Io));
   let mut device=v.into_device();device.tear=None;
   let mut v=HierVfs::mount(device).unwrap();let mut bytes=[0;MAX_FILE_BYTES];
   assert_eq!(v.read("/note",&mut bytes),Ok(8));assert_eq!(&bytes[..8],b"original");
  }
 }
 #[test]fn valid_wrong_type_lookup_is_not_namespace_corruption(){
  let mut v=fresh();v.mkdir("/dir").unwrap();v.create("/file",b"ok").unwrap();
  let before=v.generation();let mut out=[0xcc;32];
  assert_eq!(v.read("/dir",&mut out),Err(FsError::NotFound));
  assert_eq!(v.read_at("/dir",0,&mut out),Err(FsError::NotFound));
  assert_eq!(v.list_dir("/file",&mut out),Err(FsError::NotFound));
  assert_eq!(v.mkdir("/file/child"),Err(FsError::NotFound));
  assert_eq!(out,[0xcc;32]);assert_eq!(v.generation(),before);
 }
 #[test]fn contradictory_file_alias_cannot_read_or_mutate(){
  let mut v=fresh();v.create("/a",b"original").unwrap();v.create("/target",b"safe").unwrap();
  v.fs.create_path("/~da",DIR_MARKER).unwrap();
  let disk=v.into_device();let before=disk.blocks;let writes=disk.writes;
  let mut v=HierVfs::mount(disk).unwrap();let generation=v.generation();
  let mut out=[0xcc;32];
  assert_eq!(v.read("/a",&mut out),Err(FsError::InvalidVolume));
  assert_eq!(v.read_at("/a",0,&mut out),Err(FsError::InvalidVolume));
  assert_eq!(v.overwrite("/a",b"bad"),Err(FsError::InvalidVolume));
  assert_eq!(v.write_at("/a",0,b"bad"),Err(FsError::InvalidVolume));
  assert_eq!(v.unlink("/a"),Err(FsError::InvalidVolume));
  assert_eq!(v.rename_file("/a","/new"),Err(FsError::InvalidVolume));
  assert_eq!(v.copy_file("/a","/new"),Err(FsError::InvalidVolume));
  assert_eq!(v.copy_replace("/a","/target"),Err(FsError::InvalidVolume));
  assert_eq!(v.create("/a",b"collision"),Err(FsError::Exists));
  assert_eq!(v.copy_file("/target","/a"),Err(FsError::Exists));
  assert_eq!(out,[0xcc;32]);assert_eq!(v.generation(),generation);
  let disk=v.into_device();assert_eq!(disk.blocks,before);assert_eq!(disk.writes,writes);
 }
 #[test]fn canonical_listing_aliases_survive_remount(){
  let mut v=fresh();v.mkdir("//a/./").unwrap();v.create("/a/f",b"ok").unwrap();
  let mut v=HierVfs::mount(v.into_device()).unwrap();
  for path in ["/","////","/././","//.///"]{
   let mut out=[0xcc;32];let n=v.list_dir(path,&mut out).unwrap();
   assert_eq!(&out[..n],b"d:a\n");
  }
  let mut out=[0;32];let n=v.list_dir("//a/./",&mut out).unwrap();
  assert_eq!(&out[..n],b"f:f\n");
 }
 #[test]fn legacy_keys_outside_reserved_namespace_remain_opaque(){
  let mut v=fresh();v.fs.create_path("/~x-old",b"opaque").unwrap();
  v.mkdir("/a").unwrap();v.create("/a/f",b"ok").unwrap();
  let mut v=HierVfs::mount(v.into_device()).unwrap();let generation=v.generation();
  let mut out=[0xcc;32];let n=v.list_dir("/",&mut out).unwrap();
  assert_eq!(&out[..n],b"d:a\n");assert_eq!(v.generation(),generation);
  let mut raw=crate::durablefs::DurableFs::mount(v.into_device()).unwrap();
  assert_eq!(raw.read_path("/~x-old",&mut out),Ok(6));
  assert_eq!(&out[..6],b"opaque");
 }
 #[test]fn orphan_bad_marker_and_alias_fail_without_output_or_writes(){
  for case in 0..5{
   let mut v=fresh();
   match case{
    0=>{v.fs.create_path("/~da~b",DIR_MARKER).unwrap();},
    1=>{v.fs.create_path("/~da",b"bad").unwrap();},
    2=>{v.mkdir("/a").unwrap();v.fs.create_path("/~fa",b"alias").unwrap();},
    3=>{v.fs.create_path("/~fa~leaf",b"orphan").unwrap();},
    _=>{v.fs.create_path("/~da~~b",DIR_MARKER).unwrap();},
   }
   let disk=v.into_device();let before=disk.blocks;let writes=disk.writes;
   let mut v=HierVfs::mount(disk).unwrap();let generation=v.generation();
   let mut out=[0xcc;MAX_TRANSFER];
   assert_eq!(v.list_dir("/",&mut out),Err(FsError::InvalidVolume));
   assert_eq!(out,[0xcc;MAX_TRANSFER]);assert_eq!(v.generation(),generation);
   if case==0{
    assert_eq!(v.list_dir("/a/b",&mut out),Err(FsError::NotFound));
    assert_eq!(v.mkdir("/a/b/c"),Err(FsError::NotFound));
    assert_eq!(v.read("/a/b/f",&mut out),Err(FsError::NotFound));
   }
   if case==2{
    assert_eq!(v.mkdir("/a/b"),Err(FsError::InvalidVolume));
    assert_eq!(v.read("/a",&mut out),Err(FsError::InvalidVolume));
   }
   assert_eq!(out,[0xcc;MAX_TRANSFER]);
   let disk=v.into_device();assert_eq!(disk.blocks,before);assert_eq!(disk.writes,writes);
  }
 }
 #[test]fn directory_payload_read_fault_keeps_listing_and_media_unchanged(){
  struct Fault<'a>{disk:Disk,fail:&'a core::cell::Cell<bool>}
  impl BlockDevice for Fault<'_>{
   fn sector_count(&self)->u64{self.disk.sector_count()}
   fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
    if self.fail.get() && lba>=2{return Err(BlockError::Io);}
    self.disk.read_sector(lba,out)
   }
   fn write_sector(&mut self,lba:u64,data:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
    self.disk.write_sector(lba,data)
   }
  }
  let mut v=fresh();v.mkdir("/a").unwrap();v.mkdir("/a/b").unwrap();
  let disk=v.into_device();let before=disk.blocks;let writes=disk.writes;
  let fail=core::cell::Cell::new(false);
  let mut v=HierVfs::mount(Fault{disk,fail:&fail}).unwrap();fail.set(true);
  let mut out=[0xcc;MAX_TRANSFER];
  assert_eq!(v.list_dir("/",&mut out),Err(FsError::Io));
  assert_eq!(v.list_dir("/a/b",&mut out),Err(FsError::Io));
  assert_eq!(v.mkdir("/a/b/c"),Err(FsError::Io));
  assert_eq!(out,[0xcc;MAX_TRANSFER]);
  let disk=v.into_device().disk;assert_eq!(disk.blocks,before);assert_eq!(disk.writes,writes);
 }
 #[test]fn hierarchy_reboot_listing_parent_and_conflicts(){
  let mut v=fresh();
  assert_eq!(v.create("/home/a",b"bad"),Err(FsError::NotFound));
  v.mkdir("/home").unwrap();v.mkdir("/home/docs").unwrap();v.mkdir("/etc").unwrap();
  v.create("/etc/config",b"alpha").unwrap();
  v.create("/home/docs/note",b"hello").unwrap();
  assert_eq!(v.rmdir("/home"),Err(FsError::Full));
  assert_eq!(v.rmdir("/home/docs"),Err(FsError::Full));
  assert_eq!(v.mkdir("/home/docs"),Err(FsError::Exists));
  assert_eq!(v.create("/etc",b"bad"),Err(FsError::Exists));
  let mut v=HierVfs::mount(v.into_device()).unwrap();
  let mut output=[0xaa;MAX_TRANSFER];
  assert_eq!(v.read("/etc/config",&mut output),Ok(5));
  assert_eq!(&output[..5],b"alpha");
  assert_eq!(v.list_dir("/",&mut output),Ok(13));
  assert_eq!(&output[..13],b"d:home\nd:etc\n");
  let n=v.list_dir("/home",&mut output).unwrap();
  assert_eq!(&output[..n],b"d:docs\n");
  let n=v.list_dir("/home/docs",&mut output).unwrap();
  assert_eq!(&output[..n],b"f:note\n");
  v.rename_file("/home/docs/note","/etc/renamed").unwrap();
  assert_eq!(v.read("/home/docs/note",&mut output),Err(FsError::NotFound));
  assert_eq!(v.read("/etc/renamed",&mut output),Ok(5));
  v.unlink("/etc/renamed").unwrap();v.rmdir("/home/docs").unwrap();
  let mut v=HierVfs::mount(v.into_device()).unwrap();
  assert_eq!(v.list_dir("/home",&mut output),Ok(0));
  assert_eq!(v.read("/etc/config",&mut output),Ok(5));
 }
 #[test]fn directory_names_cannot_escape_or_alias_reserved_keys(){
  let mut v=fresh();
  for p in ["/","a","/etc/../secret","/../../boot","/~fhome",
             "/ok~bad","/a:b","/£","/01234567890123456789012345"]{
   assert_eq!(v.mkdir(p),Err(FsError::InvalidName));
  }
  v.mkdir("/etc").unwrap();
  assert_eq!(v.create("/etc/../../../root",b"bad"),Err(FsError::InvalidName));
  let mut tiny=[0xcc;1];
  assert_eq!(v.list_dir("/",&mut tiny),Err(FsError::TooLarge));
  assert_eq!(tiny,[0xcc]);
 }
 #[test]fn atomic_rename_rolls_back_after_torn_metadata(){
  let mut v=fresh();
  v.mkdir("/home").unwrap();v.create("/home/note",b"persist").unwrap();
  let mut disk=v.into_device();
  disk.writes=0;disk.tear=Some(0);
  let mut mounted=HierVfs::mount(disk).unwrap();
  assert_eq!(mounted.rename_file("/home/note","/home/after"),Err(FsError::Io));
  let mut disk=mounted.into_device();disk.tear=None;
  let mut recovered=HierVfs::mount(disk).unwrap();
  let mut data=[0;MAX_TRANSFER];
  assert_eq!(recovered.read("/home/note",&mut data),Ok(7));
  assert_eq!(&data[..7],b"persist");
  assert_eq!(recovered.read("/home/after",&mut data),Err(FsError::NotFound));
 }
 #[test]fn rename_directory_moves_nested_tree_and_survives_remount(){
  let mut v=fresh();
  v.mkdir("/a").unwrap();v.mkdir("/a/b").unwrap();v.mkdir("/dst").unwrap();
  v.create("/a/b/note",b"nested").unwrap();
  v.create("/a/leaf",b"direct").unwrap();
  let before=v.generation();
  v.rename_dir("/a","/dst/z").unwrap();
  assert_eq!(v.generation(),before+1);
  let mut output=[0u8;MAX_TRANSFER];
  assert_eq!(v.list_dir("/a",&mut output),Err(FsError::NotFound));
  assert_eq!(v.read("/dst/z/b/note",&mut output),Ok(6));
  assert_eq!(&output[..6],b"nested");
  assert_eq!(v.read("/dst/z/leaf",&mut output),Ok(6));
  assert_eq!(&output[..6],b"direct");
  let mut v=HierVfs::mount(v.into_device()).unwrap();
  let n=v.list_dir("/dst/z",&mut output).unwrap();
  assert_eq!(&output[..n],b"d:b\nf:leaf\n");
  let n=v.list_dir("/dst/z/b",&mut output).unwrap();
  assert_eq!(&output[..n],b"f:note\n");
 }
 #[test]fn rename_directory_rejects_cycles_collisions_and_long_descendants(){
  let mut v=fresh();
  v.mkdir("/a").unwrap();v.mkdir("/a/b").unwrap();
  v.mkdir("/dst").unwrap();v.mkdir("/dst/used").unwrap();
  v.create("/a/b/c",b"stay").unwrap();
  v.create("/dst/file",b"safe").unwrap();
  let before=v.generation();
  assert_eq!(v.rename_dir("/a","/a/b/c"),Err(FsError::InvalidName));
  assert_eq!(v.rename_dir("/a","/a"),Err(FsError::Exists));
  assert_eq!(v.rename_dir("/a","/dst/used"),Err(FsError::Exists));
  assert_eq!(v.rename_dir("/a","/dst/file"),Err(FsError::Exists));
  assert_eq!(v.rename_dir("/a","/missing/new"),Err(FsError::NotFound));
  assert_eq!(v.rename_dir("/a","/dst/longlonglonglong"),Err(FsError::InvalidName));
  assert_eq!(v.generation(),before);
  let mut output=[0u8;MAX_TRANSFER];
  assert_eq!(v.read("/a/b/c",&mut output),Ok(4));
  assert_eq!(&output[..4],b"stay");
  // Even an orphaned backing entry cannot be overwritten by tree rename.
  v.fs.create_path("/~fdst~z~b~c",b"orphan").unwrap();
  let before=v.generation();
  assert_eq!(v.rename_dir("/a","/dst/z"),Err(FsError::Exists));
  assert_eq!(v.generation(),before);
 }
 #[test]fn torn_rename_metadata_recovers_entire_original_directory_tree(){
  let mut v=fresh();
  v.mkdir("/a").unwrap();v.mkdir("/a/b").unwrap();
  v.create("/a/b/note",b"persistent").unwrap();
  let mut disk=v.into_device();disk.writes=0;disk.tear=Some(0);
  let mut v=HierVfs::mount(disk).unwrap();
  assert_eq!(v.rename_dir("/a","/moved"),Err(FsError::Io));
  let mut disk=v.into_device();disk.tear=None;
  let mut v=HierVfs::mount(disk).unwrap();
  let mut output=[0u8;MAX_TRANSFER];
  assert_eq!(v.read("/a/b/note",&mut output),Ok(10));
  assert_eq!(&output[..10],b"persistent");
  assert_eq!(v.list_dir("/moved",&mut output),Err(FsError::NotFound));
 }
 #[test]fn range_io_two_kib_multisector_reboot_and_legacy_bounds(){
  let mut v=fresh();
  v.mkdir("/etc").unwrap();v.create("/etc/big",b"x").unwrap();
  for chunk in 0..32usize{
   let mut bytes=[0u8;64];
   for (j,b) in bytes.iter_mut().enumerate(){
    *b=((chunk*64+j) as u8).wrapping_mul(17).wrapping_add(3);
   }
   assert_eq!(v.write_at("/etc/big",(chunk*64) as u64,&bytes),Ok(64));
  }
  let mut output=[0xabu8;256];
  assert_eq!(v.read("/etc/big",&mut output),Err(FsError::TooLarge));
  assert_eq!(v.read_at("/etc/big",500,&mut output[..64]),Ok(64));
  for i in 0..64{assert_eq!(output[i],((500+i) as u8).wrapping_mul(17).wrapping_add(3));}
  assert_eq!(v.read_at("/etc/big",2048,&mut output[..64]),Ok(0));
  assert_eq!(v.write_at("/etc/big",512,b"PCH!"),Ok(4));
  let mut v=HierVfs::mount(v.into_device()).unwrap();
  assert_eq!(v.read_at("/etc/big",510,&mut output[..10]),Ok(10));
  assert_eq!(&output[2..6],b"PCH!");
  assert_eq!(v.read_at("/etc/big",1984,&mut output[..64]),Ok(64));
  for i in 0..64{assert_eq!(output[i],((1984+i) as u8).wrapping_mul(17).wrapping_add(3));}
  assert_eq!(v.read_at("/etc/big",2049,&mut output[..4]),Err(FsError::TooLarge));
 }
 #[test]fn range_io_rejects_holes_overflow_and_keeps_original_file(){
  let mut v=fresh();
  v.mkdir("/etc").unwrap();v.create("/etc/note",b"abc").unwrap();
  let before=v.generation();
  assert_eq!(v.write_at("/etc/note",4,b"X"),Err(FsError::TooLarge));
  assert_eq!(v.write_at("/etc/note",2048,b"X"),Err(FsError::TooLarge));
  assert_eq!(v.write_at("/etc/note",u64::MAX,b"X"),Err(FsError::TooLarge));
  assert_eq!(v.write_at("/etc/note",0,b""),Err(FsError::TooLarge));
  assert_eq!(v.read_at("/etc/note",u64::MAX,&mut [0u8;8]),Err(FsError::TooLarge));
  assert_eq!(v.write_at("/etc/missing",0,b"X"),Err(FsError::NotFound));
  assert_eq!(v.generation(),before);
  let mut out=[0u8;8];
  assert_eq!(v.read_at("/etc/note",0,&mut out),Ok(3));
  assert_eq!(&out[..3],b"abc");
  assert_eq!(v.write_at("/etc/note",3,b"def"),Ok(3));
  assert_eq!(v.read_at("/etc/note",1,&mut out),Ok(5));
  assert_eq!(&out[..5],b"bcdef");
 }
 #[test]fn failed_range_write_recovers_whole_old_content_after_reboot(){
  let mut v=fresh();
  v.mkdir("/etc").unwrap();v.create("/etc/note",b"original").unwrap();
  let mut disk=v.into_device();disk.writes=0;disk.tear=Some(2);
  let mut v=HierVfs::mount(disk).unwrap();
  assert_eq!(v.write_at("/etc/note",2,b"damaged"),Err(FsError::Io));
  let mut disk=v.into_device();disk.tear=None;
  let mut v=HierVfs::mount(disk).unwrap();
  let mut out=[0u8;32];
  assert_eq!(v.read_at("/etc/note",0,&mut out),Ok(8));
  assert_eq!(&out[..8],b"original");
 }
 #[test]fn latest_metadata_corruption_falls_back_to_previous_cow_copy(){
  let mut v=fresh();v.mkdir("/etc").unwrap();
  v.create("/etc/config",b"safe").unwrap();
  v.overwrite("/etc/config",b"safe").unwrap();
  let mut disk=v.into_device();
  let a=u64::from_le_bytes(disk.blocks[0][16..24].try_into().unwrap());
  let b=u64::from_le_bytes(disk.blocks[1][16..24].try_into().unwrap());
  let active=if a>=b{0}else{1};
  disk.blocks[active][24]^=0xff;
  let mut mounted=HierVfs::mount(disk).unwrap();
  let mut data=[0;MAX_TRANSFER];
  assert_eq!(mounted.read("/etc/config",&mut data),Ok(4));
  assert_eq!(&data[..4],b"safe");
 }

 #[test]fn complete_multi_chunk_file_copy_survives_device_remount(){
  let mut fs=fresh();fs.mkdir("/home").unwrap();
  let mut content=[0u8;700];
  for (i,b) in content.iter_mut().enumerate(){*b=(i%251) as u8;}
  fs.create("/home/source",&content).unwrap();
  fs.copy_file("/home/source","/home/copy").unwrap();
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  let mut read=[0u8;700];
  assert_eq!(fs.read("/home/copy",&mut read),Ok(700));
  assert_eq!(read,content);
  assert_eq!(fs.copy_file("/home/source","/home/copy"),Err(FsError::Exists));
  fs.overwrite("/home/copy",b"independent").unwrap();
  assert_eq!(fs.read("/home/source",&mut read),Ok(700));
  assert_eq!(read,content);
 }
 #[test]fn missing_source_and_missing_parent_do_not_publish_copy_metadata(){
  let mut fs=fresh();
  fs.create("/original",b"stable").unwrap();
  let old=fs.generation();
  assert_eq!(fs.copy_file("/absent","/copy"),Err(FsError::NotFound));
  assert_eq!(fs.copy_file("/original","/absent/copy"),Err(FsError::NotFound));
  assert_eq!(fs.copy_file("/original","/original"),Err(FsError::Exists));
  assert_eq!(fs.generation(),old);
  let mut output=[0u8;16];
  assert_eq!(fs.read("/original",&mut output),Ok(6));
  assert_eq!(&output[..6],b"stable");
 }


 #[test]fn full_file_replace_survives_reboot_without_truncating_source(){
  let mut fs=fresh();fs.create("/dst",b"old").unwrap();
  let mut payload=[0u8;600];
  for (i,p) in payload.iter_mut().enumerate(){*p=(i%200) as u8;}
  fs.create("/src",&payload).unwrap();
  fs.copy_replace("/src","/dst").unwrap();
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  let mut output=[0u8;600];
  assert_eq!(fs.read("/dst",&mut output),Ok(600));
  assert_eq!(output,payload);
  assert_eq!(fs.read("/src",&mut output),Ok(600));
  assert_eq!(output,payload);
 }
 #[test]fn absent_copy_replacement_does_not_create_file_or_mutate_generation(){
  let mut fs=fresh();fs.create("/src",b"data").unwrap();
  let before=fs.generation();
  assert_eq!(fs.copy_replace("/src","/missing"),Err(FsError::NotFound));
  assert_eq!(fs.copy_replace("/src","/src"),Err(FsError::Exists));
  assert_eq!(fs.generation(),before);
 }

 #[test]fn r009_copy_dispatch_persists_and_replaces_complete_files(){
  let mut v=fresh();
  v.mkdir("/home").unwrap();
  v.create("/home/src",b"hello-data").unwrap();
  let mut output=[0u8;MAX_TRANSFER];
  assert_eq!(v.dispatch(10,"/home/src","/home/copy",&mut output,0),Ok(0));
  assert_eq!(v.read("/home/copy",&mut output),Ok(10));
  assert_eq!(&output[..10],b"hello-data");
  v.overwrite("/home/src",b"upgraded").unwrap();
  assert_eq!(v.dispatch(11,"/home/src","/home/copy",&mut output,0),Ok(0));
  let mut v=HierVfs::mount(v.into_device()).unwrap();
  assert_eq!(v.read("/home/copy",&mut output),Ok(8));
  assert_eq!(&output[..8],b"upgraded");
 }
 #[test]fn r009_exact_read_never_exposes_a_partial_result(){
  let mut v=fresh();v.mkdir("/home").unwrap();
  v.create("/home/note",b"abc").unwrap();
  let mut out=[0xaa;5];
  assert_eq!(v.read_exact_range("/home/note",0,&mut out),Err(FsError::TooLarge));
  assert_eq!(out,[0xaa;5]);
  assert_eq!(v.read_exact_range("/home/note",0,&mut out[..3]),Ok(()));
  assert_eq!(&out[..3],b"abc");
 }
 #[test]fn r009_generation_guard_blocks_stale_writer(){
  let mut v=fresh();v.mkdir("/home").unwrap();
  v.create("/home/note",b"hello").unwrap();
  let before=v.generation();
  assert_eq!(v.overwrite_chunk("/home/note",0,before-1,b"bad"),
    Err(FsError::InvalidVolume));
  assert_eq!(v.overwrite_chunk("/home/note",0,before,b"ok").unwrap().0,2);
  let mut out=[0u8;8];
  assert_eq!(v.read("/home/note",&mut out),Ok(5));
  assert_eq!(&out[..5],b"okllo");
 }
 #[test]fn r010_snapshot_restore_survives_remount(){
  let mut fs=fresh();fs.mkdir("/home").unwrap();
  fs.create("/home/data",b"before").unwrap();
  let first=fs.generation();
  let backup_gen=fs.snapshot_checked("/home/data","/home/backup",first).unwrap();
  assert!(backup_gen>first);
  fs.overwrite("/home/data",b"after").unwrap();
  let now=fs.generation();
  let restored=fs.restore_snapshot("/home/backup","/home/data",now).unwrap();
  assert!(restored>now);
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  let mut output=[0u8;32];
  assert_eq!(fs.read("/home/data",&mut output),Ok(6));
  assert_eq!(&output[..6],b"before");
 }
 #[test]fn r010_stale_restore_fails_without_mutation(){
  let mut fs=fresh();fs.mkdir("/home").unwrap();
  fs.create("/home/data",b"original").unwrap();
  let before=fs.generation();
  assert_eq!(fs.snapshot_checked("/home/data","/home/old",before-1),
    Err(FsError::InvalidVolume));
  assert_eq!(fs.generation(),before);
  let mut output=[0u8;16];
  assert_eq!(fs.read("/home/old",&mut output),Err(FsError::NotFound));
 }
 #[test]fn r010_verified_copy_checks_complete_payload(){
  let mut fs=fresh();
  let mut data=[0u8;700];for (i,b) in data.iter_mut().enumerate(){*b=(i%251) as u8;}
  fs.create("/src",&data).unwrap();
  let next=fs.copy_verified("/src","/dst",fs.generation()).unwrap();
  assert_eq!(next,fs.generation());
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  let mut output=[0u8;700];
  assert_eq!(fs.read("/dst",&mut output),Ok(700));
  assert_eq!(output,data);
 }

}

/// R009: bounded seek/read/persist abstraction for authenticated file
/// services. Exposes existing atomic COW range operations while ensuring
/// no successful prefix is falsely reported on a short verified read.
impl<D:BlockDevice> HierVfs<D>{
 pub fn read_exact_range(&mut self,path:&str,offset:u64,
   output:&mut[u8])->Result<(),FsError>{
  if output.is_empty()||output.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
  let mut staged=[0u8;MAX_TRANSFER];
  let size=self.read_at(path,offset,&mut staged[..output.len()])?;
  if size!=output.len(){return Err(FsError::TooLarge);}
  output.copy_from_slice(&staged[..size]);Ok(())
 }
 pub fn overwrite_chunk(&mut self,path:&str,offset:u64,
   expected_generation:u64,chunk:&[u8])->Result<(usize,u64),FsError>{
  if self.generation()!=expected_generation{return Err(FsError::InvalidVolume);}
  let n=self.write_at(path,offset,chunk)?;
  Ok((n,self.generation()))
 }

}

 
/// R010 immutable-consumer snapshot and crash-safe restore primitives.
/// Snapshot allocation and restore both use the existing CRC-verified
/// alternate-bank filesystem commit, not partial block writes.
impl<D:BlockDevice> HierVfs<D>{
 pub fn snapshot_checked(&mut self,source:&str,backup:&str,
  generation:u64)->Result<u64,FsError>{
  if self.generation()!=generation{return Err(FsError::InvalidVolume);}
  self.copy_file(source,backup)?;
  Ok(self.generation())
 }
 pub fn restore_snapshot(&mut self,backup:&str,destination:&str,
  generation:u64)->Result<u64,FsError>{
  if self.generation()!=generation{return Err(FsError::InvalidVolume);}
  self.copy_replace(backup,destination)?;
  Ok(self.generation())
 }
 pub fn copy_verified(&mut self,source:&str,target:&str,
  generation:u64)->Result<u64,FsError>{
  if self.generation()!=generation{return Err(FsError::InvalidVolume);}
  // Verify the source's CRC and complete length before reserving
  // destination metadata. The full-file API never truncates silently.
  let mut original=[0u8;MAX_FILE_BYTES];
  let n=self.read(source,&mut original)?;
  self.copy_file(source,target)?;
  let mut verify=[0u8;MAX_FILE_BYTES];
  let stored=self.read(target,&mut verify)?;
  if stored!=n||verify[..stored]!=original[..n]{
   return Err(FsError::InvalidVolume);
  }
  Ok(self.generation())
 }
}

 
/// R011 full-file bounded COW transaction: validate every chunk first,
/// publish exactly one durable bank after all staged mutations succeed.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct RangeChange<'a>{pub offset:u64,pub bytes:&'a[u8]}
impl<D:BlockDevice> HierVfs<D>{
 pub fn write_transaction(&mut self,path:&str,expected_generation:u64,
  changes:&[RangeChange<'_>])->Result<u64,FsError>{
  if changes.is_empty()||self.generation()!=expected_generation{
   return Err(FsError::InvalidVolume);
  }
  let mut staged=[0u8;MAX_FILE_BYTES];
  let existing=self.read(path,&mut staged)?;
  let mut size=existing;
  for change in changes{
   if change.bytes.is_empty()||change.bytes.len()>MAX_TRANSFER||
      change.offset>size as u64{return Err(FsError::TooLarge);}
   let from=usize::try_from(change.offset).map_err(|_|FsError::TooLarge)?;
   let end=from.checked_add(change.bytes.len()).ok_or(FsError::TooLarge)?;
   if end>MAX_FILE_BYTES{return Err(FsError::TooLarge);}
   staged[from..end].copy_from_slice(change.bytes);
   size=size.max(end);
  }
  // One COW metadata publication for the entire requested batch.
  self.overwrite(path,&staged[..size])?;
  Ok(self.generation())
 }
 pub fn append_transaction(&mut self,path:&str,expected_generation:u64,
  chunks:&[&[u8]])->Result<u64,FsError>{
  if chunks.is_empty()||self.generation()!=expected_generation{
   return Err(FsError::InvalidVolume);
  }
  let mut staged=[0u8;MAX_FILE_BYTES];
  let mut size=self.read(path,&mut staged)?;
  for &chunk in chunks{
   if chunk.is_empty()||chunk.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
   let end=size.checked_add(chunk.len()).ok_or(FsError::TooLarge)?;
   if end>MAX_FILE_BYTES{return Err(FsError::TooLarge);}
   staged[size..end].copy_from_slice(chunk);size=end;
  }
  self.overwrite(path,&staged[..size])?;
  Ok(self.generation())
 }
}
#[cfg(test)]
mod r011_transaction_tests{
 use super::*;
 use crate::block::{BlockDevice,BlockError,SECTOR_BYTES};
 const COUNT:usize=100;
 #[derive(Clone)]
 struct Disk{sectors:[[u8;SECTOR_BYTES];COUNT]}
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{COUNT as u64}
  fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *out=*self.sectors.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,lba:u64,data:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *self.sectors.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?=*data;Ok(())
  }
 }
 fn ready()->HierVfs<Disk>{
  let mut fs=HierVfs::format_blank(Disk{sectors:[[0;SECTOR_BYTES];COUNT]}).unwrap();
  fs.create("/app",b"12345").unwrap();fs
 }
 #[test]fn two_updates_commit_once_and_survive_remount(){
  let mut fs=ready();let before=fs.generation();
  let after=fs.write_transaction("/app",before,&[
   RangeChange{offset:1,bytes:b"ab"},RangeChange{offset:5,bytes:b"Z"}]).unwrap();
  assert_eq!(after,before+1);
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  let mut out=[0u8;16];assert_eq!(fs.read("/app",&mut out),Ok(6));
  assert_eq!(&out[..6],b"1ab45Z");
 }
 #[test]fn invalid_second_chunk_never_publishes_first_chunk(){
  let mut fs=ready();let before=fs.generation();
  assert_eq!(fs.write_transaction("/app",before,&[
    RangeChange{offset:0,bytes:b"AAA"},
    RangeChange{offset:99,bytes:b"bad"}]),Err(FsError::TooLarge));
  assert_eq!(fs.generation(),before);
  let mut out=[0u8;10];assert_eq!(fs.read("/app",&mut out),Ok(5));
  assert_eq!(&out[..5],b"12345");
 }
 #[test]fn atomic_append_maintains_generation_and_rejects_stale_writer(){
  let mut fs=ready();let before=fs.generation();
  fs.append_transaction("/app",before,&[b"678",b"9"]).unwrap();
  assert_eq!(fs.append_transaction("/app",before,&[b"0"]),Err(FsError::InvalidVolume));
  let mut out=[0u8;16];assert_eq!(fs.read("/app",&mut out),Ok(9));
  assert_eq!(&out[..9],b"123456789");
 }
}


/// R012: durable checkpoint/restore for the current single-bank-sized file.
/// The existing COW filesystem persists the snapshot and target separately;
/// this is not yet an atomic multi-file transaction on disk.
impl<D:BlockDevice> HierVfs<D>{
 pub fn checkpoint(&mut self,path:&str,backup:&str,
   expected:u64)->Result<u64,FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  self.copy_file(path,backup)?;
  Ok(self.generation())
 }
 pub fn recover_checkpoint(&mut self,path:&str,backup:&str,
   expected:u64)->Result<u64,FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  let mut verified=[0u8;MAX_FILE_BYTES];
  let count=self.read(backup,&mut verified)?;
  // Re-read the checkpoint and verify its exact CRC-covered byte extent
  // before replacing the destination with one COW metadata publication.
  let mut repeated=[0u8;MAX_FILE_BYTES];
  if self.read(backup,&mut repeated)?!=count||
     verified[..count]!=repeated[..count]{
   return Err(FsError::InvalidVolume);
  }
  self.copy_replace(backup,path)?;
  Ok(self.generation())
 }
 pub fn read_generation_checked(&mut self,path:&str,expected:u64,
  output:&mut[u8])->Result<usize,FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  let n=self.read(path,output)?;
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  Ok(n)
 }
}
#[cfg(test)]
mod r012_checkpoint_tests{
 use super::*;use crate::block::{BlockDevice,BlockError,SECTOR_BYTES};
 const COUNT:usize=100;
 #[derive(Clone)]
 struct Disk{sectors:[[u8;SECTOR_BYTES];COUNT]}
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{COUNT as u64}
  fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *out=*self.sectors.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,lba:u64,data:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *self.sectors.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?=*data;Ok(())
  }
 }
 fn disk()->HierVfs<Disk>{
  let mut fs=HierVfs::format_blank(Disk{sectors:[[0;SECTOR_BYTES];COUNT]}).unwrap();
  fs.create("/app",b"before").unwrap();fs
 }
 #[test]fn checkpoint_restores_persisted_file_after_reboot(){
  let mut fs=disk();let gen=fs.generation();
  fs.checkpoint("/app","/backup",gen).unwrap();
  fs.overwrite("/app",b"changed").unwrap();
  let gen=fs.generation();
  fs.recover_checkpoint("/app","/backup",gen).unwrap();
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  let mut out=[0u8;16];assert_eq!(fs.read("/app",&mut out),Ok(6));
  assert_eq!(&out[..6],b"before");
 }
 #[test]fn stale_generation_never_overwrites_valid_volume(){
  let mut fs=disk();let gen=fs.generation();let mut out=[0xee;8];
  assert_eq!(fs.checkpoint("/app","/backup",gen-1),Err(FsError::InvalidVolume));
  assert_eq!(fs.read_generation_checked("/app",gen-1,&mut out),
    Err(FsError::InvalidVolume));
  assert_eq!(out,[0xee;8]);
  assert_eq!(fs.generation(),gen);
 }
}

/// R013 checkpoint lifecycle: refresh an existing backup through the
/// CRC-verified COW writer. Each file is individually crash-safe; a full
/// multi-file metadata journal is a separate kernel milestone.
impl<D:BlockDevice> HierVfs<D>{
 pub fn refresh_checkpoint(&mut self,source:&str,backup:&str,
  expected:u64)->Result<u64,FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  if source==backup{return Err(FsError::Exists);}
  let mut buf=[0u8;MAX_FILE_BYTES];
  self.read(source,&mut buf)?;
  match self.read(backup,&mut buf){
   Ok(_)=>self.copy_replace(source,backup)?,
   Err(FsError::NotFound)=>self.copy_file(source,backup)?,
   Err(err)=>return Err(err),
  }
  Ok(self.generation())
 }
 pub fn drop_checkpoint(&mut self,path:&str,expected:u64)
   ->Result<u64,FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  self.unlink(path)?;
  Ok(self.generation())
 }
 pub fn recover_if_changed(&mut self,source:&str,backup:&str,
   expected:u64)->Result<(u64,bool),FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  let mut existing=[0u8;MAX_FILE_BYTES];
  let n=self.read(source,&mut existing)?;
  let mut saved=[0u8;MAX_FILE_BYTES];
  let m=self.read(backup,&mut saved)?;
  if n==m&&existing[..n]==saved[..m]{return Ok((expected,false));}
  self.copy_replace(backup,source)?;
  Ok((self.generation(),true))
 }
}
#[cfg(test)]
mod r013_checkpoint_lifecycle_tests{
 use super::*;use crate::block::{BlockDevice,BlockError,SECTOR_BYTES};
 const COUNT:usize=100;
 #[derive(Clone)]struct Disk{blocks:[[u8;SECTOR_BYTES];COUNT]}
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{COUNT as u64}
  fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])
    ->Result<(),BlockError>{
   *out=*self.blocks.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,lba:u64,data:&[u8;SECTOR_BYTES])
    ->Result<(),BlockError>{
   *self.blocks.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?=*data;Ok(())
  }
 }
 fn disk()->HierVfs<Disk>{
  let mut fs=HierVfs::format_blank(Disk{blocks:[[0u8;SECTOR_BYTES];COUNT]}).unwrap();
  fs.create("/a",b"one").unwrap();fs
 }
 #[test]fn refreshed_checkpoint_recovers_after_disk_remount(){
  let mut fs=disk();let g=fs.generation();
  fs.refresh_checkpoint("/a","/bak",g).unwrap();
  fs.overwrite("/a",b"two").unwrap();
  let g=fs.generation();fs.refresh_checkpoint("/a","/bak",g).unwrap();
  fs.overwrite("/a",b"bad").unwrap();
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  let g=fs.generation();
  assert_eq!(fs.recover_if_changed("/a","/bak",g).unwrap().1,true);
  let mut out=[0;8];assert_eq!(fs.read("/a",&mut out),Ok(3));
  assert_eq!(&out[..3],b"two");
 }
 #[test]fn equal_snapshot_skips_write_and_preserves_generation(){
  let mut fs=disk();let g=fs.generation();
  fs.refresh_checkpoint("/a","/bak",g).unwrap();
  let now=fs.generation();
  assert_eq!(fs.recover_if_changed("/a","/bak",now),Ok((now,false)));
  assert_eq!(fs.generation(),now);
 }
 #[test]fn stale_generation_cannot_discard_snapshot(){
  let mut fs=disk();let before=fs.generation();
  fs.refresh_checkpoint("/a","/bak",before).unwrap();
  assert_eq!(fs.drop_checkpoint("/bak",before),Err(FsError::InvalidVolume));
  let g=fs.generation();fs.drop_checkpoint("/bak",g).unwrap();
  assert_eq!(fs.read("/bak",&mut[0;4]),Err(FsError::NotFound));
 }
}

/// R014 avoid generating unnecessary durable bank writes for unchanged
/// application state; use one generation-fenced COW commit for real changes.
impl<D:BlockDevice> HierVfs<D>{
 pub fn overwrite_if_changed(&mut self,path:&str,expected:u64,
   content:&[u8])->Result<(u64,bool),FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  if content.len()>MAX_FILE_BYTES{return Err(FsError::TooLarge);}
  let mut existing=[0u8;MAX_FILE_BYTES];
  let n=self.read(path,&mut existing)?;
  if n==content.len()&&existing[..n]==*content{return Ok((expected,false));}
  self.overwrite(path,content)?;
  Ok((self.generation(),true))
 }
 /// Verify a named recovery copy before changing any destination metadata.
 pub fn restore_verified_if_different(&mut self,destination:&str,
   backup:&str,expected:u64)->Result<(u64,bool),FsError>{
  if self.generation()!=expected||destination==backup{
   return Err(FsError::InvalidVolume);
  }
  let mut saved=[0u8;MAX_FILE_BYTES];
  let n=self.read(backup,&mut saved)?;
  let (gen,changed)=self.overwrite_if_changed(destination,expected,&saved[..n])?;
  Ok((gen,changed))
 }
 pub fn read_two_checked(&mut self,first:&str,second:&str,expected:u64,
   a:&mut[u8],b:&mut[u8])->Result<(usize,usize),FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  let n=self.read(first,a)?;
  let m=self.read(second,b)?;
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  Ok((n,m))
 }
}
#[cfg(test)]
mod r014_durable_idempotency_tests{
 use super::*;use crate::block::{BlockDevice,BlockError,SECTOR_BYTES};
 const COUNT:usize=100;
 #[derive(Clone)]struct Device{sectors:[[u8;SECTOR_BYTES];COUNT]}
 impl BlockDevice for Device{
  fn sector_count(&self)->u64{COUNT as u64}
  fn read_sector(&mut self,n:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *out=*self.sectors.get(n as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,n:u64,buffer:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *self.sectors.get_mut(n as usize).ok_or(BlockError::OutOfRange)?=*buffer;Ok(())
  }
 }
 fn fresh()->HierVfs<Device>{
  let mut fs=HierVfs::format_blank(Device{sectors:[[0;SECTOR_BYTES];COUNT]}).unwrap();
  fs.create("/data",b"hello").unwrap();fs
 }
 #[test]fn repeated_identical_write_skips_flash_wear_and_generation(){
  let mut fs=fresh();let g=fs.generation();
  assert_eq!(fs.overwrite_if_changed("/data",g,b"hello"),Ok((g,false)));
  assert_eq!(fs.generation(),g);
  let (next,changed)=fs.overwrite_if_changed("/data",g,b"world").unwrap();
  assert!(changed);assert_eq!(next,g+1);
 }
 #[test]fn cold_remount_restores_backup_and_skips_second_restore(){
  let mut fs=fresh();fs.checkpoint("/data","/backup",fs.generation()).unwrap();
  fs.overwrite("/data",b"bad").unwrap();
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  let g=fs.generation();
  assert_eq!(fs.restore_verified_if_different("/data","/backup",g),
    Ok((g+1,true)));
  let g=fs.generation();assert_eq!(fs.restore_verified_if_different(
    "/data","/backup",g),Ok((g,false)));
 }
 #[test]fn stale_writer_cannot_overwrite_or_read_as_current_generation(){
  let mut fs=fresh();let stale=fs.generation();
  fs.overwrite("/data",b"new").unwrap();
  assert_eq!(fs.overwrite_if_changed("/data",stale,b"old"),
    Err(FsError::InvalidVolume));
  let mut a=[0;8];let mut b=[0;8];
  assert_eq!(fs.read_two_checked("/data","/data",stale,&mut a,&mut b),
    Err(FsError::InvalidVolume));
 }
}


/// R016: pair reads must be atomic to the caller even if the second
/// path is absent, the generation is stale, or the output is too short.
impl<D:BlockDevice> HierVfs<D>{
 pub fn read_pair_atomic(&mut self,first:&str,second:&str,expected:u64,
  a_out:&mut[u8],b_out:&mut[u8])->Result<(usize,usize),FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  let mut a=[0u8;MAX_FILE_BYTES];let mut b=[0u8;MAX_FILE_BYTES];
  let n=self.read(first,&mut a)?;let m=self.read(second,&mut b)?;
  if self.generation()!=expected||n>a_out.len()||m>b_out.len(){
   return Err(FsError::InvalidVolume);
  }
  a_out[..n].copy_from_slice(&a[..n]);
  b_out[..m].copy_from_slice(&b[..m]);Ok((n,m))
 }
 pub fn verify_recovery_copy(&mut self,source:&str,backup:&str,
  expected:u64)->Result<bool,FsError>{
  if source==backup||self.generation()!=expected{
   return Err(FsError::InvalidVolume);
  }
  let mut a=[0;MAX_FILE_BYTES];let mut b=[0;MAX_FILE_BYTES];
  let (n,m)=self.read_pair_atomic(source,backup,expected,&mut a,&mut b)?;
  Ok(n==m&&a[..n]==b[..m])
 }
}
#[cfg(test)]mod r016_vfs_atomic_pair_tests{
 use super::*;use crate::block::{BlockDevice,BlockError,SECTOR_BYTES};
 #[derive(Clone)]struct Disk([[u8;SECTOR_BYTES];100]);
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{100}
  fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])
  ->Result<(),BlockError>{
   *out=*self.0.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,lba:u64,data:&[u8;SECTOR_BYTES])
  ->Result<(),BlockError>{
   *self.0.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?=*data;Ok(())
  }
 }
 fn setup()->HierVfs<Disk>{
  let mut f=HierVfs::format_blank(Disk([[0;SECTOR_BYTES];100])).unwrap();
  f.create("/a",b"alpha").unwrap();f.create("/b",b"beta").unwrap();f
 }
 #[test]fn valid_pair_returns_both_files(){
  let mut f=setup();let g=f.generation();let mut a=[0;8];let mut b=[0;8];
  assert_eq!(f.read_pair_atomic("/a","/b",g,
    &mut a,&mut b),Ok((5,4)));
  assert_eq!(&a[..5],b"alpha");assert_eq!(&b[..4],b"beta");
 }
 #[test]fn failed_second_read_does_not_expose_first(){
  let mut f=setup();let g=f.generation();let mut a=[9;8];let mut b=[8;8];
  assert!(f.read_pair_atomic("/a","/missing",g,
    &mut a,&mut b).is_err());
  assert_eq!(a,[9;8]);assert_eq!(b,[8;8]);
 }
 #[test]fn stale_and_short_output_fail_before_copy(){
  let mut f=setup();let g=f.generation();let mut short=[7u8;1];let mut b=[8;8];
  assert!(f.read_pair_atomic("/a","/b",g,
    &mut short,&mut b).is_err());
  assert_eq!(short,[7]);assert_eq!(b,[8;8]);
  assert!(f.read_pair_atomic("/a","/b",g+1,
    &mut short,&mut b).is_err());
 }
}


/// R017 bounded project-file content verification. The caller can compare
/// two durable files without exposing either into a partially filled result.
impl<D:BlockDevice> HierVfs<D>{
 pub fn checksum_file_at(&mut self,path:&str,expected:u64)
  ->Result<(usize,u32),FsError>{
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  let mut data=[0u8;MAX_FILE_BYTES];
  let len=self.read(path,&mut data)?;
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  let mut h=0x811c9dc5u32;
  for &byte in &data[..len]{h=(h^(byte as u32)).wrapping_mul(0x01000193);}
  Ok((len,h))
 }
 pub fn project_files_equal(&mut self,a:&str,b:&str,expected:u64)
  ->Result<bool,FsError>{
  if a==b{return Err(FsError::InvalidVolume);}
  let mut left=[0u8;MAX_FILE_BYTES];let mut right=[0u8;MAX_FILE_BYTES];
  let (an,bn)=self.read_pair_atomic(a,b,expected,&mut left,&mut right)?;
  Ok(an==bn&&left[..an]==right[..bn])
 }
}
#[cfg(test)]mod r017_project_verification_tests{
 use super::*;use crate::block::{BlockDevice,BlockError,SECTOR_BYTES};
 struct Disk([[u8;SECTOR_BYTES];100]);
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{100}
  fn read_sector(&mut self,l:u64,b:&mut[u8;SECTOR_BYTES])
   ->Result<(),BlockError>{*b=*self.0.get(l as usize).ok_or(BlockError::OutOfRange)?;Ok(())}
  fn write_sector(&mut self,l:u64,b:&[u8;SECTOR_BYTES])
   ->Result<(),BlockError>{*self.0.get_mut(l as usize).ok_or(BlockError::OutOfRange)?=*b;Ok(())}
 }
 fn fs()->HierVfs<Disk>{
  let mut f=HierVfs::format_blank(Disk([[0;SECTOR_BYTES];100])).unwrap();
  f.create("/one",b"code").unwrap();f.create("/two",b"code").unwrap();f
 }
 #[test]fn checksums_and_equal_copies_are_consistent(){
  let mut f=fs();let g=f.generation();
  assert_eq!(f.project_files_equal("/one","/two",g),Ok(true));
  assert_eq!(f.checksum_file_at("/one",g).unwrap().0,4);
 }
 #[test]fn differing_files_do_not_compare_equal(){
  let mut f=fs();f.overwrite("/two",b"new").unwrap();
  let g=f.generation();
  assert_eq!(f.project_files_equal("/one","/two",g),Ok(false));
 }
 #[test]fn revision_mismatch_refuses_snapshot(){
  let mut f=fs();
  let g=f.generation();
  assert!(f.checksum_file_at("/one",g+1).is_err());
  assert!(f.project_files_equal("/one","/one",g).is_err());
 }
}

#[cfg(test)]
mod m1_r046_vfs_redundancy_integration_tests{
 use super::*;
 use crate::block::{BlockError,SECTOR_BYTES};
 #[derive(Clone)]
 struct Disk{data:[[u8;SECTOR_BYTES];100],writes:usize}
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{100}
  fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])
   ->Result<(),BlockError>{
   *out=*self.data.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,lba:u64,from:&[u8;SECTOR_BYTES])
   ->Result<(),BlockError>{
   *self.data.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?=*from;
   self.writes+=1;Ok(())
  }
 }
 fn fresh()->Disk{Disk{data:[[0u8;SECTOR_BYTES];100],writes:0}}
 fn committed()->Disk{
  let mut fs=HierVfs::format_blank(fresh()).unwrap();
  fs.mkdir("/home").unwrap();
  fs.create("/home/note",b"verified").unwrap();
  fs.into_device()
 }
 #[test]fn m1_r046_vfs_strict_boot_refuses_degraded_but_mount_can_inspect(){
  let mut disk=committed();
  disk.data[1][24]^=1;
  let before=disk.writes;
  assert_eq!(HierVfs::<Disk>::probe_device(&mut disk).unwrap().valid_copies,1);
  assert!(matches!(HierVfs::mount_healthy(disk.clone()),Err(FsError::InvalidVolume)));
  let mut fs=HierVfs::mount(disk).unwrap();
  let mut out=[0u8;32];
  assert_eq!(fs.read("/home/note",&mut out),Ok(8));
  assert_eq!(&out[..8],b"verified");
  assert_eq!(fs.mounted_health().unwrap().valid_copies,1);
  assert_eq!(fs.into_device().writes,before);
 }
 #[test]fn m1_r046_vfs_repair_restores_user_directory_after_remount(){
  let mut disk=committed();
  disk.data[1][24]^=1;
  let previous=disk.data;
  let mut fs=HierVfs::mount(disk).unwrap();
  assert_eq!(fs.repair_redundancy(),Ok(true));
  let disk=fs.into_device();
  assert_eq!(&disk.data[2..],&previous[2..]);
  let mut fs=HierVfs::mount_healthy(disk).unwrap();
  let mut names=[0u8;256];
  let n=fs.list_dir("/home",&mut names).unwrap();
  assert_eq!(&names[..n],b"f:note\n");
  let mut out=[0u8;16];
  assert_eq!(fs.read("/home/note",&mut out),Ok(8));
  assert_eq!(&out[..8],b"verified");
 }
 #[test]fn m1_r046_vfs_repair_does_not_touch_healthy_generations(){
  let mut disk=committed();
  let before=disk.writes;
  let snapshot=disk.data;
  let mut fs=HierVfs::mount_healthy(disk).unwrap();
  assert_eq!(fs.repair_redundancy(),Ok(false));
  let disk=fs.into_device();
  assert_eq!(disk.writes,before);
  assert_eq!(disk.data,snapshot);
 }
 #[test]fn m1_r046_vfs_corrupt_both_metadata_heads_refuses_repair_or_mount(){
  let mut disk=committed();
  disk.data[0][24]^=1;
  disk.data[1][24]^=1;
  let before=disk.writes;
  assert_eq!(HierVfs::<Disk>::probe_device(&mut disk),
   Err(FsError::InvalidVolume));
  assert!(matches!(HierVfs::mount(disk.clone()),Err(FsError::InvalidVolume)));
  assert!(matches!(HierVfs::mount_healthy(disk.clone()),Err(FsError::InvalidVolume)));
  assert_eq!(disk.writes,before);
 }
}


 
/// R093: hierarchical path validation for transactional COW file operations.
/// Every entry point checks parents and contradictory file/dir aliases before
/// calling the underlying durable filesystem. No raw on-disk names escape.
impl<D:BlockDevice> HierVfs<D>{
 fn r093_checked_file(&mut self,path:&str)->Result<Path,FsError>{
  let p=checked(path,Kind::File)?;
  self.parents(&p)?;
  if self.contradictory_alias(&p){return Err(FsError::InvalidVolume);}
  Ok(p)
 }
 /// Hierarchical full-file append; limits one request to 256 input bytes.
 pub fn append_file(&mut self,path:&str,bytes:&[u8])->Result<usize,FsError>{
  if bytes.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
  let p=self.r093_checked_file(path)?;
  self.fs.append_path(p.name(),bytes)
 }
 /// Fill one byte-range without changing the stored file length.
 pub fn fill_file_range(&mut self,path:&str,offset:usize,
  count:usize,value:u8)->Result<usize,FsError>{
  if count>MAX_TRANSFER{return Err(FsError::TooLarge);}
  let p=self.r093_checked_file(path)?;
  self.fs.fill_range_path(p.name(),offset,count,value)
 }
 /// Insert bytes and atomically move the tail.
 pub fn insert_file_range(&mut self,path:&str,offset:usize,
  value:&[u8])->Result<usize,FsError>{
  if value.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
  let p=self.r093_checked_file(path)?;
  self.fs.insert_range_path(p.name(),offset,value)
 }
 /// Delete file bytes, compacting contents in one generation.
 pub fn remove_file_range(&mut self,path:&str,offset:usize,
  count:usize)->Result<usize,FsError>{
  if count>MAX_TRANSFER{return Err(FsError::TooLarge);}
  let p=self.r093_checked_file(path)?;
  self.fs.remove_range_path(p.name(),offset,count)
 }
 /// Atomically replace a byte interval, with optional length change.
 pub fn splice_file(&mut self,path:&str,offset:usize,delete:usize,
  inserted:&[u8])->Result<usize,FsError>{
  if inserted.len()>MAX_TRANSFER||delete>MAX_TRANSFER{
   return Err(FsError::TooLarge);
  }
  let p=self.r093_checked_file(path)?;
  self.fs.splice_path(p.name(),offset,delete,inserted)
 }
 /// Swap two *existing* files' names via one metadata commit.
 pub fn swap_file_names(&mut self,left:&str,right:&str)->Result<(),FsError>{
  let a=self.r093_checked_file(left)?;
  let b=self.r093_checked_file(right)?;
  self.fs.swap_paths(a.name(),b.name())
 }
 /// Move source into the name of an already existing target, atomically.
 pub fn rename_file_overwrite(&mut self,source:&str,target:&str)
  ->Result<(),FsError>{
  let a=self.r093_checked_file(source)?;
  let b=self.r093_checked_file(target)?;
  self.fs.rename_overwrite_path(a.name(),b.name())
 }
 /// Compare-and-replace contents of a verified file; mismatch writes nothing.
 pub fn compare_exchange_file(&mut self,path:&str,
  expected:&[u8],next:&[u8])->Result<bool,FsError>{
  if expected.len()>MAX_FILE_BYTES||next.len()>MAX_FILE_BYTES{
   return Err(FsError::TooLarge);
  }
  let p=self.r093_checked_file(path)?;
  self.fs.compare_exchange_path(p.name(),expected,next)
 }
 /// Conditional unlink with verified entire old contents.
 pub fn unlink_if_equal(&mut self,path:&str,expected:&[u8])->Result<bool,FsError>{
  if expected.len()>MAX_FILE_BYTES{return Err(FsError::TooLarge);}
  let p=self.r093_checked_file(path)?;
  self.fs.delete_if_equal_path(p.name(),expected)
 }
 /// Content-guarded rename. Parent existence and filename aliases are checked.
 pub fn rename_file_if_equal(&mut self,source:&str,target:&str,
  expected:&[u8])->Result<bool,FsError>{
  if expected.len()>MAX_FILE_BYTES{return Err(FsError::TooLarge);}
  let a=self.r093_checked_file(source)?;
  let b=self.r093_checked_file(target)?;
  self.fs.rename_if_equal_path(a.name(),b.name(),expected)
 }
 /// Bounded data copy from a verified source into an existing destination.
 pub fn copy_file_range(&mut self,source:&str,from:usize,count:usize,
  target:&str,to:usize)->Result<usize,FsError>{
  if count>MAX_TRANSFER{return Err(FsError::TooLarge);}
  let a=self.r093_checked_file(source)?;
  let b=self.r093_checked_file(target)?;
  self.fs.copy_range_into_path(a.name(),from,count,b.name(),to)
 }
 /// Full-file bounded literal replacement after both path and payload checks.
 pub fn replace_all_file(&mut self,path:&str,needle:&[u8],
  replacement:&[u8])->Result<usize,FsError>{
  if needle.len()>MAX_TRANSFER||replacement.len()>MAX_TRANSFER{
   return Err(FsError::TooLarge);
  }
  let p=self.r093_checked_file(path)?;
  self.fs.replace_all_path(p.name(),needle,replacement)
 }
 /// Kernel-indexed CRC32, not a proof from unverified metadata alone.
 pub fn crc32_file(&mut self,path:&str)->Result<u32,FsError>{
  let p=self.r093_checked_file(path)?;
  self.fs.verified_crc_path(p.name())
 }
 /// Full-file equality used for optimistic synchronization.
 pub fn file_equals_bytes(&mut self,path:&str,
  expected:&[u8])->Result<bool,FsError>{
  if expected.len()>MAX_FILE_BYTES{return Err(FsError::TooLarge);}
  let p=self.r093_checked_file(path)?;
  self.fs.equals_path(p.name(),expected)
 }
}

#[cfg(test)]
mod r093_hier_cow_tests {
 use super::*;
 use crate::block::{BlockDevice,BlockError,SECTOR_BYTES};
 struct Disk([[u8;SECTOR_BYTES];100]);
 impl BlockDevice for Disk {
  fn sector_count(&self)->u64{100}
  fn read_sector(&mut self,l:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *out=*self.0.get(l as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,l:u64,data:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *self.0.get_mut(l as usize).ok_or(BlockError::OutOfRange)?=*data;Ok(())
  }
 }
 fn volume()->HierVfs<Disk>{
  let mut fs=HierVfs::format_blank(Disk([[0;SECTOR_BYTES];100])).unwrap();
  fs.mkdir("/dir").unwrap();
  fs.create("/dir/a",b"abc").unwrap();
  fs.create("/dir/b",b"XY").unwrap();
  fs
 }
 fn get(fs:&mut HierVfs<Disk>,path:&str)->Vec<u8>{
  let mut b=[0;MAX_FILE_BYTES];let n=fs.read(path,&mut b).unwrap();b[..n].to_vec()
 }
 #[test]fn r093_append_and_fill_roundtrip(){
  let mut fs=volume();
  assert_eq!(fs.append_file("/dir/a",b"def"),Ok(3));
  assert_eq!(fs.fill_file_range("/dir/a",1,2,b'x'),Ok(2));
  let mut fs=HierVfs::mount(fs.into_device()).unwrap();
  assert_eq!(get(&mut fs,"/dir/a"),b"axxdef");
 }
 #[test]fn r093_insert_remove_and_splice(){
  let mut fs=volume();
  fs.insert_file_range("/dir/a",1,b"ZZ").unwrap();
  assert_eq!(get(&mut fs,"/dir/a"),b"aZZbc");
  fs.remove_file_range("/dir/a",2,1).unwrap();
  assert_eq!(get(&mut fs,"/dir/a"),b"aZbc");
  fs.splice_file("/dir/a",1,2,b"hi").unwrap();
  assert_eq!(get(&mut fs,"/dir/a"),b"ahic");
 }
 #[test]fn r093_swap_uses_one_metadata_generation(){
  let mut fs=volume();let g=fs.generation();
  fs.swap_file_names("/dir/a","/dir/b").unwrap();
  assert_eq!(fs.generation(),g+1);
  assert_eq!(get(&mut fs,"/dir/a"),b"XY");
  assert_eq!(get(&mut fs,"/dir/b"),b"abc");
 }
 #[test]fn r093_rename_overwrite_keeps_only_destination(){
  let mut fs=volume();
  fs.rename_file_overwrite("/dir/a","/dir/b").unwrap();
  assert_eq!(get(&mut fs,"/dir/b"),b"abc");
  assert_eq!(fs.read("/dir/a",&mut[0;10]),Err(FsError::NotFound));
 }
 #[test]fn r093_optimistic_file_update_and_unlink(){
  let mut fs=volume();
  let old=fs.generation();
  assert_eq!(fs.compare_exchange_file("/dir/a",b"wrong",b"X"),Ok(false));
  assert_eq!(fs.generation(),old);
  assert_eq!(fs.compare_exchange_file("/dir/a",b"abc",b"new"),Ok(true));
  assert_eq!(fs.unlink_if_equal("/dir/a",b"no"),Ok(false));
  assert_eq!(fs.unlink_if_equal("/dir/a",b"new"),Ok(true));
 }
 #[test]fn r093_conditional_rename_and_range_copy(){
  let mut fs=volume();
  assert_eq!(fs.rename_file_if_equal("/dir/a","/dir/c",b"no"),Ok(false));
  assert_eq!(fs.rename_file_if_equal("/dir/a","/dir/c",b"abc"),Ok(true));
  assert_eq!(fs.copy_file_range("/dir/c",0,2,"/dir/b",1),Ok(2));
  assert_eq!(get(&mut fs,"/dir/b"),b"Xab");
 }
 #[test]fn r093_replacement_and_checked_comparison(){
  let mut fs=volume();
  assert_eq!(fs.replace_all_file("/dir/a",b"a",b"ok"),Ok(1));
  assert_eq!(get(&mut fs,"/dir/a"),b"okbc");
  assert_eq!(fs.file_equals_bytes("/dir/a",b"okbc"),Ok(true));
  assert!(fs.crc32_file("/dir/a").unwrap()!=0);
 }
 #[test]fn r093_missing_parent_and_false_file_directory_alias_denied(){
  let mut fs=volume();let g=fs.generation();
  assert_eq!(fs.append_file("/absent/a",b"x"),Err(FsError::NotFound));
  assert!(fs.insert_file_range("/dir",0,b"x").is_err());
  assert!(fs.rename_file_overwrite("/dir/a","/dir").is_err());
  assert_eq!(fs.generation(),g);
 }
 #[test]fn r093_large_request_preflight_prevents_mutation(){
  let mut fs=volume();let g=fs.generation();
  assert_eq!(fs.append_file("/dir/a",&[5;MAX_TRANSFER+1]),Err(FsError::TooLarge));
  assert_eq!(fs.copy_file_range("/dir/a",0,MAX_TRANSFER+1,"/dir/b",0),Err(FsError::TooLarge));
  assert_eq!(fs.generation(),g);
 }
}


 
/// R098: checksum-verified user-namespace operations. None of these accepts
/// encoded on-disk COW keys, directory aliases or missing parent paths.
impl<D:BlockDevice> HierVfs<D>{
 /// R098-01: find_bytes_file
 pub fn find_bytes_file(&mut self,path:&str,needle:&[u8])->Result<Option<usize>,FsError>{
 if needle.is_empty()||needle.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.find_bytes_path(p.name(),needle)
}
 /// R098-02: rfind_bytes_file
 pub fn rfind_bytes_file(&mut self,path:&str,needle:&[u8])->Result<Option<usize>,FsError>{
 if needle.is_empty()||needle.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.rfind_bytes_path(p.name(),needle)
}
 /// R098-03: count_bytes_file
 pub fn count_bytes_file(&mut self,path:&str,needle:&[u8])->Result<usize,FsError>{
 if needle.is_empty()||needle.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.count_bytes_path(p.name(),needle)
}
 /// R098-04: has_prefix_file
 pub fn has_prefix_file(&mut self,path:&str,prefix:&[u8])->Result<bool,FsError>{
 if prefix.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.has_prefix_path(p.name(),prefix)
}
 /// R098-05: has_suffix_file
 pub fn has_suffix_file(&mut self,path:&str,suffix:&[u8])->Result<bool,FsError>{
 if suffix.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.has_suffix_path(p.name(),suffix)
}
 /// R098-06: read_head_file
 pub fn read_head_file(&mut self,path:&str,out:&mut[u8])->Result<usize,FsError>{
 if out.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.read_head_path(p.name(),out)
}
 /// R098-07: read_tail_file
 pub fn read_tail_file(&mut self,path:&str,out:&mut[u8])->Result<usize,FsError>{
 if out.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.read_tail_path(p.name(),out)
}
 /// R098-08: prepend_file
 pub fn prepend_file(&mut self,path:&str,bytes:&[u8])->Result<usize,FsError>{
 if bytes.is_empty()||bytes.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.prepend_path(p.name(),bytes)
}
 /// R098-09: reverse_file_range
 pub fn reverse_file_range(&mut self,path:&str,start:usize,count:usize)->Result<usize,FsError>{
 if count>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.reverse_range_path(p.name(),start,count)
}
 /// R098-10: append_if_generation_file
 pub fn append_if_generation_file(&mut self,path:&str,expected:u64,bytes:&[u8])->Result<usize,FsError>{
 if bytes.is_empty()||bytes.len()>MAX_TRANSFER{return Err(FsError::TooLarge);}
 let p=self.r093_checked_file(path)?;self.fs.append_if_generation_path(p.name(),expected,bytes)
}
}

#[cfg(test)]
mod r098_integrated_namespace_tests {
 use super::*;
 use crate::block::{BlockDevice,BlockError,SECTOR_BYTES};
 struct Disk([[u8;SECTOR_BYTES];100]);
 impl BlockDevice for Disk {
  fn sector_count(&self)->u64{100}
  fn read_sector(&mut self,l:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *out=*self.0.get(l as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,l:u64,data:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *self.0.get_mut(l as usize).ok_or(BlockError::OutOfRange)?=*data;Ok(())
  }
 }
 fn volume()->HierVfs<Disk>{
  let mut fs=HierVfs::format_blank(Disk([[0;SECTOR_BYTES];100])).unwrap();
  fs.mkdir("/dir").unwrap();fs.create("/dir/a",b"abc").unwrap();fs
 }
 fn get(fs:&mut HierVfs<Disk>,path:&str)->Vec<u8>{
  let mut buf=[0;MAX_FILE_BYTES];let n=fs.read(path,&mut buf).unwrap();buf[..n].to_vec()
 }
 #[test]fn r098_01_find_first(){let mut fs=volume();fs.overwrite("/dir/a",b"abc abc").unwrap();assert_eq!(fs.find_bytes_file("/dir/a",b"bc"),Ok(Some(1)));}
 #[test]fn r098_02_find_last(){let mut fs=volume();fs.overwrite("/dir/a",b"abc abc").unwrap();assert_eq!(fs.rfind_bytes_file("/dir/a",b"bc"),Ok(Some(5)));}
 #[test]fn r098_03_count_disjoint(){let mut fs=volume();fs.overwrite("/dir/a",b"aaaaa").unwrap();assert_eq!(fs.count_bytes_file("/dir/a",b"aa"),Ok(2));}
 #[test]fn r098_04_prefix_guard(){let mut fs=volume();assert_eq!(fs.has_prefix_file("/dir/a",b"ab"),Ok(true));assert_eq!(fs.has_prefix_file("/dir/a",b"bc"),Ok(false));}
 #[test]fn r098_05_suffix_guard(){let mut fs=volume();assert_eq!(fs.has_suffix_file("/dir/a",b"bc"),Ok(true));assert_eq!(fs.has_suffix_file("/dir/a",b"ab"),Ok(false));}
 #[test]fn r098_06_read_head(){let mut fs=volume();let mut out=[0xaa;2];assert_eq!(fs.read_head_file("/dir/a",&mut out),Ok(2));assert_eq!(&out,b"ab");}
 #[test]fn r098_07_read_tail(){let mut fs=volume();let mut out=[0xaa;2];assert_eq!(fs.read_tail_file("/dir/a",&mut out),Ok(2));assert_eq!(&out,b"bc");}
 #[test]fn r098_08_prepend_reboot(){let mut fs=volume();assert_eq!(fs.prepend_file("/dir/a",b"Z"),Ok(1));let mut fs=HierVfs::mount(fs.into_device()).unwrap();assert_eq!(get(&mut fs,"/dir/a"),b"Zabc");}
 #[test]fn r098_09_reverse_range(){let mut fs=volume();fs.overwrite("/dir/a",b"abcdef").unwrap();assert_eq!(fs.reverse_file_range("/dir/a",1,4),Ok(4));assert_eq!(get(&mut fs,"/dir/a"),b"aedcbf");}
 #[test]fn r098_10_optimistic_append(){let mut fs=volume();let g=fs.generation();assert_eq!(fs.append_if_generation_file("/dir/a",g+1,b"x"),Err(FsError::InvalidVolume));assert_eq!(fs.append_if_generation_file("/dir/a",g,b"x"),Ok(1));assert_eq!(get(&mut fs,"/dir/a"),b"abcx");}
 #[test]fn r098_11_disallow_missing_parents(){let mut fs=volume();let g=fs.generation();assert_eq!(fs.find_bytes_file("/missing/a",b"x"),Err(FsError::NotFound));assert!(fs.prepend_file("/dir",b"x").is_err());assert_eq!(fs.generation(),g);}
 #[test]fn r098_12_input_limit_guard(){let mut fs=volume();let g=fs.generation();assert_eq!(fs.find_bytes_file("/dir/a",&[1;MAX_TRANSFER+1]),Err(FsError::TooLarge));assert_eq!(fs.prepend_file("/dir/a",&[1;MAX_TRANSFER+1]),Err(FsError::TooLarge));assert_eq!(fs.generation(),g);}
}


// M1 batch 4: durable authenticated Files/Terminal/editor operations.
// These are actual persistent VFS methods; GUI and ring3 syscall wiring remain separate.
impl<D:BlockDevice> HierVfs<D>{
 /// Source and destination are authenticated independently. The newly
 /// committed destination receives the creator's persistent owner/ACL.
 pub fn copy_file_as_at_generation(&mut self,owner:Credentials,
  source:&str,destination:&str,mode:u16,expected:u64)->Result<(),FsError>{
  if self.generation()!=expected||source==destination{return Err(FsError::InvalidVolume);}
  self.authorize_access(owner,source,READ)?;
  self.authorize_parent(owner,destination)?;
  let mut bytes=[0u8;MAX_FILE_BYTES];
  let count=self.read(source,&mut bytes)?;
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  self.create_as(owner,destination,&bytes[..count],mode)
 }
 /// An editor may replace one existing file only while its exact COW
 /// generation remains current and both source read and target write hold.
 /// Existing target permissions/ownership remain unchanged.
 pub fn replace_file_as_at_generation(&mut self,owner:Credentials,
  source:&str,target:&str,expected:u64)->Result<(),FsError>{
  if self.generation()!=expected||source==target{return Err(FsError::InvalidVolume);}
  self.authorize_access(owner,source,READ)?;
  self.authorize_access(owner,target,WRITE)?;
  let mut content=[0u8;MAX_FILE_BYTES];
  let size=self.read(source,&mut content)?;
  if self.generation()!=expected{return Err(FsError::InvalidVolume);}
  self.overwrite(target,&content[..size])
 }
}
#[cfg(test)]
mod m1_batch04_w1_vfs_tests{
 use super::*;
 use crate::block::{BlockError,SECTOR_BYTES};
 const COUNT:usize=100;
 struct Disk([[u8;SECTOR_BYTES];COUNT]);
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{COUNT as u64}
  fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *out=*self.0.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,lba:u64,bytes:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *self.0.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?=*bytes;Ok(())
  }
 }
 #[test]fn authenticated_copy_and_replace_survive_cold_remount(){
  let root=Credentials::kernel(0,0);
  let alice=Credentials::kernel(100,7);
  let bob=Credentials::kernel(200,8);
  let mut fs=HierVfs::format_blank(Disk([[0;SECTOR_BYTES];COUNT])).unwrap();
  fs.mkdir_as(root,"/home",0o777).unwrap();
  fs.create_as(alice,"/home/in",b"alpha",0o600).unwrap();
  let generation=fs.generation();
  assert!(fs.copy_file_as_at_generation(bob,"/home/in","/home/bad",0o600,generation).is_err());
  assert_eq!(fs.generation(),generation);
  fs.copy_file_as_at_generation(alice,"/home/in","/home/out",0o600,generation).unwrap();
  let after=fs.generation();
  assert!(fs.replace_file_as_at_generation(bob,"/home/in","/home/out",after).is_err());
  assert_eq!(fs.generation(),after);
  assert!(fs.replace_file_as_at_generation(alice,"/home/in","/home/out",generation).is_err());
  fs.replace_file_as_at_generation(alice,"/home/in","/home/out",after).unwrap();
  let mut recovered=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  let mut output=[0u8;16];
  assert_eq!(recovered.read_as(alice,"/home/out",&mut output),Ok(5));
  assert_eq!(&output[..5],b"alpha");
  assert_eq!(recovered.permissions("/home/out").unwrap().owner,100);
  assert!(recovered.read_as(bob,"/home/out",&mut output).is_err());
 }
}


/// P0 W4: two independent authenticated durable reads from one exact
/// COW generation, with no partial output on a late bad path or disk error.
/// The real mount owner must serialize this operation against concurrent
/// writers/remounts; this is not a cross-BSP mount lock.
impl<D:BlockDevice> HierVfs<D>{
 pub fn read_pair_as_at_generation(&mut self,owner:Credentials,
  first:&str,second:&str,expected_generation:u64,
  out_first:&mut[u8],out_second:&mut[u8])->Result<(usize,usize),FsError>{
  if expected_generation==0||self.generation()!=expected_generation||
    first==second{return Err(FsError::InvalidName);}
  let mut a=[0u8;MAX_FILE_BYTES];
  let mut b=[0u8;MAX_FILE_BYTES];
  let na=self.read_as(owner,first,&mut a)?;
  let nb=self.read_as(owner,second,&mut b)?;
  if self.generation()!=expected_generation{return Err(FsError::InvalidVolume);}
  if out_first.len()<na||out_second.len()<nb{return Err(FsError::TooLarge);}
  out_first[..na].copy_from_slice(&a[..na]);
  out_second[..nb].copy_from_slice(&b[..nb]);
  Ok((na,nb))
 }
}
#[cfg(test)]
mod kernel_p0_w4_cow_snapshot_tests{
 use super::*;
 use crate::block::{BlockError,SECTOR_BYTES};
 const COUNT:usize=100;
 struct Disk([[u8;SECTOR_BYTES];COUNT]);
 impl BlockDevice for Disk{
  fn sector_count(&self)->u64{COUNT as u64}
  fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *out=*self.0.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
  }
  fn write_sector(&mut self,lba:u64,bytes:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
   *self.0.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?=*bytes;Ok(())
  }
 }
 #[test]fn two_files_read_after_cold_remount_without_partial_publication(){
  let root=Credentials::kernel(0,0);
  let alice=Credentials::kernel(17,7);
  let bob=Credentials::kernel(18,8);
  let mut fs=HierVfs::format_blank(Disk([[0u8;SECTOR_BYTES];COUNT])).unwrap();
  fs.mkdir_as(root,"/home",0o777).unwrap();
  fs.create_as(alice,"/home/one",b"123",0o600).unwrap();
  fs.create_as(alice,"/home/two",b"4567",0o600).unwrap();
  let mut fs=HierVfs::mount_consistent_recovery(fs.into_device()).unwrap();
  let generation=fs.generation();
  let mut first=[91u8;8];let mut second=[92u8;8];
  assert_eq!(fs.read_pair_as_at_generation(alice,"/home/one",
    "/home/missing",generation,&mut first,&mut second),Err(FsError::NotFound));
  assert_eq!(first,[91;8]);assert_eq!(second,[92;8]);
  assert!(fs.read_pair_as_at_generation(bob,"/home/one","/home/two",
    generation,&mut first,&mut second).is_err());
  assert_eq!(first,[91;8]);assert_eq!(second,[92;8]);
  assert!(fs.read_pair_as_at_generation(alice,"/home/one","/home/two",
    generation+1,&mut first,&mut second).is_err());
  assert_eq!(fs.read_pair_as_at_generation(alice,"/home/one","/home/two",
    generation,&mut first,&mut second),Ok((3,4)));
  assert_eq!(&first[..3],b"123");
  assert_eq!(&second[..4],b"4567");
 }
}
