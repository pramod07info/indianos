//! Explicit host-only provisioning of disposable QEMU GPT storage.
//! Uses the kernel's actual COW/VFS implementation, never a second encoder.
use indianos_kernel_core::{block::{BlockDevice,BlockError,BlockWindow,SECTOR_BYTES},
    durablefs::DurableFs,hier_vfs::HierVfs,
    m1_partition::{inspect_partition_receipt,mount_gpt_selected_healthy}};
use std::{fs::OpenOptions,io::Write,path::Path};

const SECTORS:usize=256;
const START:u64=40;
const COUNT:u64=100;
const DISK_GUID:[u8;16]=[0x49,0x4e,0x44,0x49,0x41,0x4e,0x4f,0x53,1,0,0,0,0,0,0,1];
const PARTITION_GUID:[u8;16]=[0x49,0x4e,0x44,0x49,0x41,0x4e,0x4f,0x53,2,0,0,0,0,0,0,1];
const NOTE:&[u8]=b"HELLO INDIANOS";

struct Image{sectors:Vec<[u8;SECTOR_BYTES]>}
impl BlockDevice for Image{
    fn sector_count(&self)->u64{self.sectors.len() as u64}
    fn read_sector(&mut self,lba:u64,out:&mut[u8;SECTOR_BYTES])->Result<(),BlockError>{
        *out=*self.sectors.get(lba as usize).ok_or(BlockError::OutOfRange)?;Ok(())
    }
    fn write_sector(&mut self,lba:u64,bytes:&[u8;SECTOR_BYTES])->Result<(),BlockError>{
        *self.sectors.get_mut(lba as usize).ok_or(BlockError::OutOfRange)?=*bytes;Ok(())
    }
    // The fixture serializes this complete construction to a new host file
    // only after all production consistency checks pass.
    fn sync(&mut self)->Result<(),BlockError>{Ok(())}
}
fn crc(bytes:&[u8])->u32{
    let mut value=!0u32;
    for byte in bytes{
        value^=*byte as u32;
        for _ in 0..8{value=(value>>1)^if value&1!=0{0xedb8_8320}else{0};}
    }
    !value
}
fn header(current:u64,alternate:u64,table:u64,checksum:u32)->[u8;SECTOR_BYTES]{
    let mut h=[0u8;SECTOR_BYTES];h[..8].copy_from_slice(b"EFI PART");
    h[8..12].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    h[12..16].copy_from_slice(&92u32.to_le_bytes());
    h[24..32].copy_from_slice(&current.to_le_bytes());
    h[32..40].copy_from_slice(&alternate.to_le_bytes());
    h[40..48].copy_from_slice(&34u64.to_le_bytes());
    h[48..56].copy_from_slice(&222u64.to_le_bytes());
    h[56..72].copy_from_slice(&DISK_GUID);
    h[72..80].copy_from_slice(&table.to_le_bytes());
    h[80..84].copy_from_slice(&4u32.to_le_bytes());
    h[84..88].copy_from_slice(&128u32.to_le_bytes());
    h[88..92].copy_from_slice(&checksum.to_le_bytes());
    let sum=crc(&h[..92]);h[16..20].copy_from_slice(&sum.to_le_bytes());h
}
fn image()->Result<Image,String>{
    let mut disk=Image{sectors:vec![[0u8;SECTOR_BYTES];SECTORS]};
    let mbr=&mut disk.sectors[0];mbr[450]=0xee;
    mbr[454..458].copy_from_slice(&1u32.to_le_bytes());
    mbr[458..462].copy_from_slice(&255u32.to_le_bytes());mbr[510]=0x55;mbr[511]=0xaa;
    let mut table=[0u8;SECTOR_BYTES];table[..16].copy_from_slice(b"IndianOS-COW-VFS");
    table[16..32].copy_from_slice(&PARTITION_GUID);
    table[32..40].copy_from_slice(&START.to_le_bytes());
    table[40..48].copy_from_slice(&(START+COUNT-1).to_le_bytes());
    disk.sectors[2]=table;disk.sectors[254]=table;
    disk.sectors[1]=header(1,255,2,crc(&table));
    disk.sectors[255]=header(255,1,254,crc(&table));
    let receipt=inspect_partition_receipt(&mut disk,0).map_err(|e|format!("GPT: {e:?}"))?;
    {
        let window=BlockWindow::new(&mut disk,START,COUNT).map_err(|e|format!("window: {e:?}"))?;
        let mut fs=HierVfs::format_blank(window).map_err(|e|format!("format: {e:?}"))?;
        fs.mkdir("/shared").map_err(|e|format!("mkdir: {e:?}"))?;
        fs.create("/shared/readme",NOTE).map_err(|e|format!("create: {e:?}"))?;
        fs.sync().map_err(|e|format!("sync: {e:?}"))?;
    }
    {
        let mut fs=mount_gpt_selected_healthy(&mut disk,receipt.gpt.ok_or("missing GPT identity")?)
            .map_err(|e|format!("remount: {e:?}"))?;
        let mut note=[0u8;32];let n=fs.read("/shared/readme",&mut note)
            .map_err(|e|format!("readback: {e:?}"))?;
        if &note[..n]!=NOTE{return Err("readback mismatch".into());}
    }
    Ok(disk)
}
// A separate disposable content fixture for the real Notes/Reader journey.
// It uses the identical selected GPT identity but never modifies the golden
// normal-desktop fixture, production storage, or any caller-provided image.
const CONTENT_CASES:[(&str,&[u8]);6]=[
    ("/shared/longnote",b"abcdefghijklmnopqrstuvwxyz"),
    ("/shared/binary",b"\x00\x01\x7f\xff"),
    ("/shared/file10",b"ten"),("/shared/file2",b"two"),
    ("/shared/file02",b"zero two"),("/shared/file1",b"one"),
];
fn notes_content_image()->Result<Image,String>{
    let mut disk=image()?;
    let receipt=inspect_partition_receipt(&mut disk,0).map_err(|e|format!("GPT: {e:?}"))?;
    let pin=receipt.gpt.ok_or("missing GPT identity")?;
    {
        let mut fs=mount_gpt_selected_healthy(&mut disk,pin).map_err(|e|format!("mount: {e:?}"))?;
        for (name,data) in CONTENT_CASES{
            fs.create(name,data).map_err(|e|format!("create {name}: {e:?}"))?;
        }
        fs.sync().map_err(|e|format!("sync: {e:?}"))?;
    }
    {
        let mut fs=mount_gpt_selected_healthy(&mut disk,pin).map_err(|e|format!("remount: {e:?}"))?;
        for (name,data) in CONTENT_CASES.into_iter().chain([("/shared/readme",NOTE)]){
            let mut buf=[0u8;72];let n=fs.read(name,&mut buf).map_err(|e|format!("read {name}: {e:?}"))?;
            if &buf[..n]!=data{return Err(format!("content fixture readback mismatch: {name}"));}
        }
    }
    Ok(disk)
}
// Read-only, host-side verification of the independent multiline Notes
// QEMU fixture. It uses the existing healthy GPT/COW mount implementation,
// compares the complete namespace and exact bytes, and never writes a file.
fn verify_long_note_image(disk:&mut Image,expected:Option<&[u8]>,copy:Option<&[u8]>)->Result<(),String>{
    let mut golden=image()?;
    if disk.sectors.len()!=SECTORS{return Err("wrong fixture geometry".into());}
    for lba in 0..SECTORS{
        if !(START as usize..(START+COUNT) as usize).contains(&lba)&&disk.sectors[lba]!=golden.sectors[lba]{
            return Err("changed sector outside selected volume".into());
        }
    }
    let pin=inspect_partition_receipt(&mut golden,0).map_err(|e|format!("expected GPT: {e:?}"))?
        .gpt.ok_or("missing expected GPT identity")?;
    let prior=disk.sectors.clone();
    {
        let mut fs=mount_gpt_selected_healthy(disk,pin).map_err(|e|format!("selected mount: {e:?}"))?;
        // The exact longer document bound is 256 bytes. The same
        // read-only verifier still requires every pre-existing namespace
        // entry and rejects any prefix, extra byte or changed whitespace.
        let mut data=[0u8;256];
        let n=fs.read("/shared/readme",&mut data).map_err(|e|format!("readme: {e:?}"))?;
        if &data[..n]!=NOTE{return Err("readme changed".into());}
        let n=fs.list_dir("/shared",&mut data).map_err(|e|format!("listing: {e:?}"))?;
        let mut names:Vec<&[u8]>=data[..n].split(|&b|b==b'\n').filter(|n|!n.is_empty()).collect();
        names.sort_unstable();
        let mut expected_names:Vec<&[u8]>=Vec::new();
        if copy.is_some(){expected_names.push(b"f:longcopy");}
        if expected.is_some(){expected_names.push(b"f:longdoc");}
        expected_names.push(b"f:readme");
        if names!=expected_names{return Err("long note fixture namespace differs".into());}
        for (path,expected) in [("/shared/longdoc",expected),("/shared/longcopy",copy)]{
            match expected{
                Some(bytes)=>{
                    let n=fs.read(path,&mut data).map_err(|e|format!("long note readback: {e:?}"))?;
                    if &data[..n]!=bytes{return Err(format!("long note exact bytes differ: {path}"));}
                },
                None=>if fs.read(path,&mut data)!=Err(indianos_kernel_core::durablefs::FsError::NotFound){
                    return Err(format!("unexpected long note: {path}"));
                },
            }
        }
    }
    if disk.sectors!=prior{return Err("verification changed in-memory fixture".into());}
    Ok(())
}
fn expected_long_note(raw:&str)->Result<Option<Vec<u8>>,String>{
    if raw=="absent"{return Ok(None);}
    let hex=raw.as_bytes();
    if hex.is_empty()||hex.len()>512||hex.len()%2!=0||!hex.iter().all(u8::is_ascii_hexdigit){
        return Err("expected one to 256 exact bytes as hex or absent".into());
    }
    let bytes:Vec<u8>=hex.chunks_exact(2).map(|pair|u8::from_str_radix(std::str::from_utf8(pair).unwrap(),16).unwrap()).collect();
    if !bytes.iter().all(|b|matches!(b,b'\n'|0x20..=0x7e)){
        return Err("expected supported multiline text bytes".into());
    }
    Ok(Some(bytes))
}
fn verify_long_note_file(path:&Path,raw:&str,copy:&str)->Result<(),String>{
    let expected=expected_long_note(raw)?;let copy=expected_long_note(copy)?;
    let file=OpenOptions::new().read(true).open(path).map_err(|e|e.to_string())?;
    let info=file.metadata().map_err(|e|e.to_string())?;
    if !info.is_file()||info.len()!=(SECTORS*SECTOR_BYTES) as u64{
        return Err("verification requires a regular 256-sector disposable image".into());
    }
    use std::io::Read;
    let mut bytes=Vec::new();
    file.take((SECTORS*SECTOR_BYTES+1) as u64).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()!=SECTORS*SECTOR_BYTES{return Err("fixture length changed".into());}
    let sectors=bytes.chunks_exact(SECTOR_BYTES).map(|chunk|chunk.try_into().unwrap()).collect();
    verify_long_note_image(&mut Image{sectors},expected.as_deref(),copy.as_deref())?;
    println!("Exact longer-note namespace and payload verified read-only.");
    Ok(())
}
fn provision(path:&Path)->Result<(),String>{
    write_image(path,image()?)
}
fn write_image(path:&Path,disk:Image)->Result<(),String>{
    if path.extension().and_then(|s|s.to_str())!=Some("raw"){
        return Err("fixture output must be a new .raw file".into());
    }
    // create_new refuses existing regular files, symlinks and block devices.
    let mut file=OpenOptions::new().write(true).create_new(true).open(path)
        .map_err(|e|format!("refusing existing/unwritable fixture destination: {e}"))?;
    for sector in &disk.sectors{file.write_all(sector).map_err(|e|e.to_string())?;}
    file.sync_all().map_err(|e|e.to_string())?;
    println!("Created disposable GPT fixture: 256 sectors, entry=0 start=40 count=100, /shared/readme");
    Ok(())
}
// Deliberately malformed namespace with valid GPT and COW checksums. This is
// host-only disposable fault media, never a guest provisioning/repair path.
fn namespace_fault(kind:&str)->Result<Image,String>{
    let (path,payload):(&str,&[u8])=match kind{
        "orphan"=>("/~fmissing~leaf",b"orphan"),
        "alias"=>("/~dshared~readme",b"INDDIR31"),
        "marker"=>("/~dbad",b"BAD DIR!"),
        "link"=>("/~lshared~link",b"../readme"),
        _=>return Err("unknown namespace fault (orphan, alias, marker, link)".into()),
    };
    let mut disk=image()?;
    {
        let window=BlockWindow::new(&mut disk,START,COUNT).map_err(|e|format!("window: {e:?}"))?;
        let mut flat=DurableFs::mount(window).map_err(|e|format!("raw mount: {e:?}"))?;
        flat.create_path(path,payload).map_err(|e|format!("fault entry: {e:?}"))?;
        if flat.mounted_health().map_err(|e|format!("COW health: {e:?}"))?.redundancy
            !=indianos_kernel_core::durablefs::Redundancy::Healthy{
            return Err("fault fixture lost COW redundancy".into());
        }
    }
    Ok(disk)
}
fn refresh_partition_table(disk:&mut Image){
    let table=disk.sectors[2];
    disk.sectors[254]=table;
    disk.sectors[1]=header(1,255,2,crc(&table));
    disk.sectors[255]=header(255,1,254,crc(&table));
}
// Each case preserves the selected partition's filesystem and valid GPT
// header/array checksums. The rejection must come from the named layout fault.
fn recalc_header_crc(h:&mut[u8;SECTOR_BYTES]){
    h[16..20].fill(0);
    let sum=crc(&h[..92]);
    h[16..20].copy_from_slice(&sum.to_le_bytes());
}
fn partition_fault(kind:&str)->Result<Image,String>{
    if !matches!(kind,"overlap"|"duplicate-id"|"protective-overflow"|
        "nil-disk-guid"|"backup-disk-guid"|"backup-table-mismatch"){
        return Err("unknown partition fault (overlap, duplicate-id, protective-overflow, nil-disk-guid, backup-disk-guid, backup-table-mismatch)".into());
    }
    let mut disk=image()?;
    if kind=="protective-overflow"{
        disk.sectors[0][458..462].copy_from_slice(&(SECTORS as u32).to_le_bytes());
    }else if kind=="nil-disk-guid"{
        // Both GPT headers remain individually CRC valid, but disk GUID is nil.
        for lba in [1usize,255]{
            disk.sectors[lba][56..72].fill(0);
            recalc_header_crc(&mut disk.sectors[lba]);
        }
    }else if kind=="backup-disk-guid"{
        // Individually checksummed mirror advertises a different disk GUID.
        disk.sectors[255][56..72].fill(0x53);
        recalc_header_crc(&mut disk.sectors[255]);
    }else if kind=="backup-table-mismatch"{
        // Distinct, individually CRC-valid GPT entry epochs with same GUID/bounds.
        disk.sectors[254][48]^=0x40; // backup-only GPT entry attributes
        let sum=crc(&disk.sectors[254]);
        disk.sectors[255][88..92].copy_from_slice(&sum.to_le_bytes());
        recalc_header_crc(&mut disk.sectors[255]);
    }else{
        let entry=&mut disk.sectors[2][128..256];
        entry[..16].copy_from_slice(b"IndianOS-COW-VFS");
        entry[16..32].copy_from_slice(if kind=="duplicate-id"{&PARTITION_GUID}else{&[0x7d;16]});
        let (begin,end)=if kind=="overlap"{(START+10,START+20)}else{(150,199)};
        entry[32..40].copy_from_slice(&begin.to_le_bytes());
        entry[40..48].copy_from_slice(&end.to_le_bytes());
        refresh_partition_table(&mut disk);
    }
    Ok(disk)
}
fn selection()->[u8;64]{
    let mut bytes=[0u8;64];bytes[..8].copy_from_slice(b"INDVOL01");
    bytes[16..32].copy_from_slice(&DISK_GUID);
    bytes[32..48].copy_from_slice(&PARTITION_GUID);
    bytes[48..56].copy_from_slice(&START.to_le_bytes());
    bytes[56..64].copy_from_slice(&COUNT.to_le_bytes());bytes
}
fn provision_selected(path:&Path,config:&Path)->Result<(),String>{
    let mut output=OpenOptions::new().write(true).create_new(true).open(config)
        .map_err(|e|format!("refusing existing/unwritable selection destination: {e}"))?;
    if let Err(error)=provision(path){let _=std::fs::remove_file(config);return Err(error);}
    output.write_all(&selection()).and_then(|_|output.sync_all()).map_err(|e|e.to_string())
}
fn main(){
    let args:Vec<_>=std::env::args_os().collect();
    let result=if args.len()==5&&args[1]=="--output"&&args[3]=="--selection-output"{
        provision_selected(Path::new(&args[2]),Path::new(&args[4]))
    }else if matches!(args.len(),4|5)&&args[1]=="--verify-long-note"{
        args[3].to_str().ok_or_else(||"invalid expected hex".to_string())
            .and_then(|text|{
                let copy=args.get(4).map_or(Some("absent"),|arg|arg.to_str()).ok_or("invalid copy hex")?;
                verify_long_note_file(Path::new(&args[2]),text,copy)
            })
    }else if args.len()==4&&args[1]=="--notes-content"&&args[2]=="--output"{
        notes_content_image().and_then(|disk|write_image(Path::new(&args[3]),disk))
    }else if args.len()==5&&args[1]=="--namespace-fault"&&args[3]=="--output"{
        args[2].to_str().ok_or_else(||"invalid fault name".to_string())
            .and_then(namespace_fault).and_then(|disk|write_image(Path::new(&args[4]),disk))
    }else if args.len()==5&&args[1]=="--partition-fault"&&args[3]=="--output"{
        args[2].to_str().ok_or_else(||"invalid fault name".to_string())
            .and_then(partition_fault).and_then(|disk|write_image(Path::new(&args[4]),disk))
    }else{Err("usage: indianos-desktop-fixture --output NEW.raw --selection-output NEW.bin; or --namespace-fault KIND --output NEW.raw; or --partition-fault KIND --output NEW.raw; or --notes-content --output NEW.raw; or --verify-long-note IMAGE.raw HEX|absent [COPY_HEX|absent]".into())};
    if let Err(error)=result{eprintln!("desktop fixture: {error}");std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn long_document_verifier_checks_exact_namespace_and_payload_without_mutating_media(){
        let mut disk=image().unwrap();
        assert!(verify_long_note_image(&mut disk,None,None).is_ok());
        let body=b"abcdefghijklmnopqrst\nsecond line here   ";
        let pin=inspect_partition_receipt(&mut disk,0).unwrap().gpt.unwrap();
        {
            let mut fs=mount_gpt_selected_healthy(&mut disk,pin).unwrap();
            fs.create("/shared/longdoc",body).unwrap();
            fs.sync().unwrap();
        }
        let original=disk.sectors.clone();
        assert!(verify_long_note_image(&mut disk,Some(body),None).is_ok());
        assert!(verify_long_note_image(&mut disk,None,None).is_err());
        assert!(verify_long_note_image(&mut disk,Some(&body[..39]),None).is_err());
        let mut changed=*body;changed[20]=b' ';
        assert!(verify_long_note_image(&mut disk,Some(&changed),None).is_err());
        assert_eq!(disk.sectors,original);
        let mut copy=*body;copy[0]=b'z';
        {
            let mut fs=mount_gpt_selected_healthy(&mut disk,pin).unwrap();
            fs.create("/shared/longcopy",&copy).unwrap();fs.sync().unwrap();
        }
        let original=disk.sectors.clone();
        assert!(verify_long_note_image(&mut disk,Some(body),Some(&copy)).is_ok());
        assert!(verify_long_note_image(&mut disk,Some(body),Some(body)).is_err());
        assert!(verify_long_note_image(&mut disk,Some(&copy),Some(&copy)).is_err());
        assert_eq!(disk.sectors,original);
        assert_eq!(expected_long_note("610a6220").unwrap(),Some(b"a\nb ".to_vec()));
        for invalid in ["", "a", "ff", "0d", "hello"]{assert!(expected_long_note(invalid).is_err());}
    }
    #[test]fn maximum_document_fixture_distinguishes_full_body_and_truncated_prefix(){
        let mut disk=image().unwrap();let pin=inspect_partition_receipt(&mut disk,0).unwrap().gpt.unwrap();
        let mut body=[b'Q';256];body[20]=b'\n';body[255]=b' ';
        {
            let mut fs=mount_gpt_selected_healthy(&mut disk,pin).unwrap();
            fs.create("/shared/longdoc",&body).unwrap();fs.sync().unwrap();
        }
        let before=disk.sectors.clone();
        assert!(verify_long_note_image(&mut disk,Some(&body),None).is_ok());
        assert!(verify_long_note_image(&mut disk,Some(&body[..255]),None).is_err());
        let mut wrong=body;wrong[255]=b'Z';
        assert!(verify_long_note_image(&mut disk,Some(&wrong),None).is_err());
        assert_eq!(disk.sectors,before);
        let encoded=body.iter().map(|b|format!("{b:02x}")).collect::<String>();
        assert_eq!(expected_long_note(&encoded).unwrap(),Some(body.to_vec()));
        assert!(expected_long_note(&(encoded+"20")).is_err());
    }
    #[test]fn notes_content_fixture_preserves_pin_and_every_sector_outside_selected_volume(){
        let golden=image().unwrap();let mut disk=notes_content_image().unwrap();
        for lba in 0..SECTORS{
            if !(START as usize..(START+COUNT) as usize).contains(&lba){
                assert_eq!(golden.sectors[lba],disk.sectors[lba]);
            }
        }
        let prior=disk.sectors.clone();
        let pin=inspect_partition_receipt(&mut disk,0).unwrap().gpt.unwrap();
        let mut fs=mount_gpt_selected_healthy(&mut disk,pin).unwrap();
        for (name,data) in CONTENT_CASES.into_iter().chain([("/shared/readme",NOTE)]){
            let mut buf=[0u8;72];let n=fs.read(name,&mut buf).unwrap();
            assert_eq!(&buf[..n],data);
        }
        // Use the narrower Notes catalog budget as well as Files' 72-byte
        // ABI. Real source order must be deliberately different from numeric
        // order, and every expected entry must fit without truncation.
        let mut listing=[0u8;63];
        let n=fs.list_dir("/shared",&mut listing).unwrap();
        assert_eq!(&listing[..n],b"f:readme\nf:longnote\nf:binary\nf:file10\nf:file2\nf:file02\nf:file1\n");
        drop(fs);assert_eq!(disk.sectors,prior);
    }
    #[test]fn partition_faults_are_crc_valid_isolated_and_rejected_for_the_named_reason(){
        use indianos_kernel_core::m1_partition::{discover,Error};
        let original=image().unwrap();
        for (kind,error) in [("overlap",Error::Overlap),("duplicate-id",Error::Invalid),
            ("protective-overflow",Error::Invalid)]{
            let mut disk=partition_fault(kind).unwrap();
            for lba in 0..SECTORS{
                if ![0,1,2,254,255].contains(&lba){assert_eq!(disk.sectors[lba],original.sectors[lba]);}
            }
            assert_eq!(disk.sectors[2],disk.sectors[254]);
            let table_crc=crc(&disk.sectors[2]);
            for lba in [1,255]{
                let mut h=disk.sectors[lba];
                let header_crc=u32::from_le_bytes(h[16..20].try_into().unwrap());
                h[16..20].fill(0);assert_eq!(crc(&h[..92]),header_crc);
                assert_eq!(u32::from_le_bytes(h[88..92].try_into().unwrap()),table_crc);
            }
            let mut bounded=BlockWindow::new(&mut disk,START,COUNT).unwrap();
            assert_eq!(DurableFs::inspect_health(&mut bounded).unwrap().redundancy,
                indianos_kernel_core::durablefs::Redundancy::Healthy);
            drop(bounded);
            let before=disk.sectors.clone();
            assert_eq!(discover(&mut disk),Err(error),"{kind}");
            assert_eq!(disk.sectors,before);
            // Repair only this fixture's named fault as a positive control.
            match kind{
                "overlap"=>{
                    disk.sectors[2][160..168].copy_from_slice(&150u64.to_le_bytes());
                    disk.sectors[2][168..176].copy_from_slice(&199u64.to_le_bytes());
                    refresh_partition_table(&mut disk);
                },
                "duplicate-id"=>{
                    disk.sectors[2][144..160].fill(0x7d);
                    refresh_partition_table(&mut disk);
                },
                _=>disk.sectors[0][458..462].copy_from_slice(&255u32.to_le_bytes()),
            }
            assert_eq!(discover(&mut disk).unwrap().len(),if kind=="protective-overflow"{1}else{2});
        }
        assert!(partition_fault("unknown").is_err());
    }
    #[test]fn g2_crc_valid_gpt_identity_and_mirror_faults_fail_without_writes(){
        use indianos_kernel_core::m1_partition::{discover,Error};
        let original=image().unwrap();
        for kind in ["nil-disk-guid","backup-disk-guid","backup-table-mismatch"]{
            let mut disk=partition_fault(kind).unwrap();
            for lba in 0..SECTORS{
                if ![0,1,2,254,255].contains(&lba){
                    assert_eq!(disk.sectors[lba],original.sectors[lba],"{kind}");
                }
            }
            for (head,table) in [(1usize,2usize),(255,254)]{
                let mut header=disk.sectors[head];
                let saved=u32::from_le_bytes(header[16..20].try_into().unwrap());
                header[16..20].fill(0);
                assert_eq!(crc(&header[..92]),saved,"{kind}: header {head}");
                let table_crc=u32::from_le_bytes(header[88..92].try_into().unwrap());
                assert_eq!(crc(&disk.sectors[table]),table_crc,"{kind}: table {table}");
            }
            let mut volume=BlockWindow::new(&mut disk,START,COUNT).unwrap();
            assert_eq!(DurableFs::inspect_health(&mut volume).unwrap().redundancy,
                indianos_kernel_core::durablefs::Redundancy::Healthy);
            drop(volume);
            let prior=disk.sectors.clone();
            assert_eq!(discover(&mut disk),Err(Error::Invalid),"{kind}");
            assert_eq!(disk.sectors,prior,"{kind}: read-only discovery changed media");
            // Repair only this named fault. All other data must already be healthy.
            match kind{
                "nil-disk-guid"=>{
                    for lba in [1usize,255]{
                        disk.sectors[lba][56..72].copy_from_slice(&DISK_GUID);
                        recalc_header_crc(&mut disk.sectors[lba]);
                    }
                },
                "backup-disk-guid"=>{
                    disk.sectors[255][56..72].copy_from_slice(&DISK_GUID);
                    recalc_header_crc(&mut disk.sectors[255]);
                },
                "backup-table-mismatch"=>{
                    disk.sectors[254]=disk.sectors[2];
                    let sum=crc(&disk.sectors[254]);
                    disk.sectors[255]=header(255,1,254,sum);
                },
                _=>unreachable!(),
            }
            assert_eq!(discover(&mut disk).unwrap().len(),1,"{kind} fixed");
        }
    }
    #[test]fn namespace_faults_keep_partition_and_cow_health_but_fail_strict_admission(){
        let original=image().unwrap();
        for kind in ["orphan","alias","marker","link"]{
            let mut disk=namespace_fault(kind).unwrap();
            assert_eq!(&disk.sectors[..START as usize],&original.sectors[..START as usize]);
            assert_eq!(&disk.sectors[(START+COUNT) as usize..],&original.sectors[(START+COUNT) as usize..]);
            let receipt=inspect_partition_receipt(&mut disk,0).unwrap();
            let mut window=BlockWindow::new(&mut disk,START,COUNT).unwrap();
            assert_eq!(DurableFs::inspect_health(&mut window).unwrap().redundancy,
                indianos_kernel_core::durablefs::Redundancy::Healthy);
            drop(window);
            assert!(matches!(mount_gpt_selected_healthy(&mut disk,receipt.gpt.unwrap()),
                Err(indianos_kernel_core::m1_partition::MountError::Filesystem(
                    indianos_kernel_core::durablefs::FsError::InvalidVolume))),"{kind}");
        }
        assert!(namespace_fault("unknown").is_err());
    }
    #[test]fn actual_gpt_vfs_roundtrip_preserves_all_guard_sectors(){
        let disk=image().unwrap();
        for lba in (3..START as usize).chain((START+COUNT) as usize..254){
            assert_eq!(disk.sectors[lba],[0;SECTOR_BYTES]);
        }
        assert_eq!(disk.sectors[2],disk.sectors[254]);
        assert_eq!(&disk.sectors[START as usize][..8],b"INDR027!");
    }
    #[test]fn existing_destination_and_device_like_names_are_never_overwritten(){
        let path=std::env::temp_dir().join(format!("indianos-fixture-{}.raw",std::process::id()));
        let _=std::fs::remove_file(&path);
        std::fs::write(&path,b"sentinel").unwrap();
        assert!(provision(&path).is_err());assert_eq!(std::fs::read(&path).unwrap(),b"sentinel");
        assert!(provision(Path::new("/dev/sda")).is_err());
        std::fs::remove_file(path).unwrap();
    }
    #[test]fn boot_selection_binds_exact_fixture_guids_and_geometry(){
        let bytes=selection();assert_eq!(&bytes[..8],b"INDVOL01");
        assert_eq!(&bytes[8..16],&[0;8]);
        assert_eq!(&bytes[16..32],&DISK_GUID);assert_eq!(&bytes[32..48],&PARTITION_GUID);
        assert_eq!(u64::from_le_bytes(bytes[48..56].try_into().unwrap()),START);
        assert_eq!(u64::from_le_bytes(bytes[56..64].try_into().unwrap()),COUNT);
    }
}
