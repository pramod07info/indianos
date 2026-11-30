//! Desktop firmware inventory and bounded QEMU ACPI lifecycle descriptors.
//! Nothing in the mapper activates a device or retains a firmware pointer.
use crate::batch3_acpi::{parse_root_addresses, parse_rsdp, parse_sdt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Firmware {
    pub(crate) reset: Option<(u16, u8)>,
    pub(crate) pm1: Option<u16>,
}

pub(crate) fn discover<'a>(
    rsdp_pa: u64,
    mut map: impl FnMut(u64, usize) -> Option<&'a [u8]>,
) -> Option<Firmware> {
    fn u32_at(s: &[u8], i: usize) -> Option<u32> {
        Some(u32::from_le_bytes(s.get(i..i+4)?.try_into().ok()?))
    }
    fn sdt<'a>(p: u64, map: &mut impl FnMut(u64, usize) -> Option<&'a [u8]>) -> Option<&'a [u8]> {
        let header = map(p, 36)?;
        let n = u32_at(header, 4)? as usize;
        if !(36..=1024*1024).contains(&n) { return None; }
        let all = map(p, n)?;
        if all.len() != n { return None; }
        parse_sdt(all).ok()?;
        Some(all)
    }
    let initial = map(rsdp_pa, 20)?;
    let len = if *initial.get(15)? >= 2 {
        let n = u32_at(map(rsdp_pa, 36)?, 20)? as usize;
        if !(36..=4096).contains(&n) { return None; }
        n
    } else { 20 };
    let rsdp = parse_rsdp(map(rsdp_pa, len)?).ok()?;
    let root = sdt(rsdp.root_address, &mut map)?;
    if &root[..4] != if rsdp.xsdt { b"XSDT" } else { b"RSDT" } { return None; }
    let mut slots = [0u64; 256];
    let count = parse_root_addresses(root, &mut slots).ok()?;
    let mut fadt = None;
    for &p in &slots[..count] {
        // Each child must live entirely in firmware memory. A corrupt or
        // ambiguous tree disables power control without blocking desktop boot.
        let table = sdt(p, &mut map)?;
        if &table[..4] == b"FACP" && fadt.replace(table).is_some() { return None; }
    }
    let fadt = fadt?;
    let reset = crate::batch3_acpi::fadt_reset_io(fadt).ok()
        .and_then(|(port, val)| (port == 0xcf9 && matches!(val, 6 | 15)).then_some((port as u16, val)));
    let legacy_dsdt = u64::from(u32_at(fadt, 40)?);
    let extended_dsdt = fadt.get(140..148)
        .and_then(|s| s.try_into().ok()).map(u64::from_le_bytes).unwrap_or(0);
    let dsdt = sdt(if extended_dsdt != 0 { extended_dsdt } else { legacy_dsdt }, &mut map)?;
    if &dsdt[..4] != b"DSDT" { return None; }
    // Verify the bounded static QEMU root scope; never interpret AML methods.
    let fixed_s5 = qemu_s5_scope(&dsdt[36..]);
    let pm1 = (fadt.get(10..24) == Some(b"BOCHS BXPC    ") &&
        dsdt.get(10..24) == Some(b"BOCHS BXPC    ") &&
        fadt.get(89) == Some(&2) && u32_at(fadt, 68) == Some(0) &&
        u32_at(fadt, 112).is_some_and(|flags| flags & (1<<20) == 0) && fixed_s5)
        .then(|| u32_at(fadt, 64)).flatten()
        .filter(|port| *port == 0xb004).map(|port| port as u16);
    Some(Firmware { reset, pm1 })
}

/// QEMU encodes the static sleep objects together in one AML Scope(\).
/// Limit this to that shape and an exact four-zero S5 package, not a
/// string search for an arbitrary NameOp or a generic AML interpreter.
fn qemu_s5_scope(aml:&[u8])->bool {
    const S3:&[u8]=b"\x08_S3_\x12\x06\x04\x01\x01\0\0";
    const S5:&[u8]=b"\x08_S5_\x12\x06\x04\0\0\0\0";
    let mut seen=0;
    for (i,&tag) in aml.iter().enumerate(){
        if tag!=0x10{continue;}
        let Some(&len)=aml.get(i+1)else{continue;};
        if !(14..64).contains(&len){continue;}
        let Some(scope)=aml.get(i+2..i+1+usize::from(len))else{continue;};
        let Some(mut terms)=scope.strip_prefix(b"\x5c\0")else{continue;};
        if let Some(rest)=terms.strip_prefix(S3){terms=rest;}
        if let Some(rest)=terms.strip_prefix(b"\x08_S4_\x12\x08\x04\x0a"){
            // The two S4 byte constants must agree; S4 is not activated.
            if rest.len()<5 || rest[1]!=0x0a || rest[0]!=rest[2] || rest[3..5]!=[0,0]{continue;}
            terms=&rest[5..];
        }
        if terms==S5{
            seen+=1;
            if seen>1{return false;}
        }
    }
    seen==1
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PowerAction { SessionOnly, Restart, PowerOff }

impl PowerAction {
    pub(crate) fn from_selector(n:u64)->Option<Self>{
        match n { 0=>Some(Self::SessionOnly), 1=>Some(Self::Restart), 2=>Some(Self::PowerOff), _=>None }
    }
    fn bit(self)->u8 { match self { Self::SessionOnly=>0, Self::Restart=>1, Self::PowerOff=>2 } }
}

static POWER_AVAILABLE: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);

pub(crate) fn available(action:PowerAction)->bool{
    action==PowerAction::SessionOnly ||
        POWER_AVAILABLE.load(core::sync::atomic::Ordering::Relaxed)&action.bit()!=0
}

/// Only the selected QEMU TCG pc/i440FX/PIIX4 profile may activate the
/// implementation. A checked table alone does not authorize physical I/O.
#[cfg(all(target_arch="x86_64",target_os="none"))]
fn supported_emulator()->bool{
    use core::arch::x86_64::__cpuid;
    if __cpuid(1).ecx & (1<<31)==0 {return false;}
    let v=__cpuid(0x4000_0000);
    if (v.ebx,v.ecx,v.edx)!=(u32::from_le_bytes(*b"TCGT"),
        u32::from_le_bytes(*b"CGTC"),u32::from_le_bytes(*b"GTCG")){return false;}
    use crate::hardware_inventory::native::BootPci;
    unsafe{BootPci::read_config(0,0,0,0)==0x1237_8086 &&
           BootPci::read_config(0,1,3,0)==0x7113_8086}
}

#[cfg(all(target_arch="x86_64",target_os="none"))]
pub(crate) fn enable(firmware:Option<Firmware>)->Option<Firmware>{
    let f=firmware.filter(|f| f.pm1==Some(0xb004) && supported_emulator())?;
    POWER_AVAILABLE.store(3,core::sync::atomic::Ordering::Relaxed);
    Some(f)
}

/// Called only after a PID1 request survives durable sync, full service
/// retirement and resource reclamation. A returning device write is not
/// proof of transition; caller must enter read-only recovery if it returns.
#[cfg(all(target_arch="x86_64",target_os="none"))]
pub(crate) fn transition(firmware:Firmware,action:PowerAction){
    use core::arch::asm;
    if !available(action) {return;}
    match action{
        PowerAction::SessionOnly=>{},
        PowerAction::Restart=>{
            if let Some((port,value))=firmware.reset{
                unsafe{asm!("out dx, al",in("dx")port,in("al")value,options(nomem,nostack,preserves_flags));}
                return;
            }
            // QEMU's legacy PIIX4 FADT has no ACPI reset GAS. The admitted
            // pc profile has a PS/2 controller and supports its reset pulse.
            for _ in 0..4096{
                let status:u8;
                unsafe{asm!("in al, dx",in("dx")0x64u16,out("al")status,options(nomem,nostack,preserves_flags));}
                if status&2==0{
                    unsafe{asm!("out dx, al",in("dx")0x64u16,in("al")0xfeu8,options(nomem,nostack,preserves_flags));}
                    return;
                }
                core::hint::spin_loop();
            }
        },
        PowerAction::PowerOff=>{
            let Some(port)=firmware.pm1 else{return;};
            // Preserve unrelated PM1 control bits; replace SLP_TYP with the
            // admitted QEMU _S5 value (zero) and set SLP_EN.
            let current:u16;
            unsafe{
                asm!("in ax, dx",in("dx")port,out("ax")current,options(nomem,nostack,preserves_flags));
                if current==u16::MAX{return;}
                let value=(current&!(7<<10))|(1<<13);
                asm!("out dx, ax",in("dx")port,in("ax")value,options(nomem,nostack,preserves_flags));
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ROOT_S5: &[u8] = b"\x10\x0f\x5c\0\x08_S5_\x12\x06\x04\0\0\0\0";

    fn checksum(bytes:&mut [u8],index:usize) {
        bytes[index]=0;
        bytes[index]=0u8.wrapping_sub(bytes.iter().fold(0u8,|s,b|s.wrapping_add(*b)));
    }

    fn table(bytes:&mut [u8], signature:&[u8;4]){
        let length=bytes.len() as u32;
        bytes[..4].copy_from_slice(signature);
        bytes[4..8].copy_from_slice(&length.to_le_bytes());
        bytes[10..24].copy_from_slice(b"BOCHS BXPC    ");
        checksum(bytes,9);
    }

    #[test]
    fn only_bounded_static_s5_scope_is_admitted(){
        assert!(qemu_s5_scope(ROOT_S5));
        assert!(!qemu_s5_scope(&ROOT_S5[4..]));
        assert!(!qemu_s5_scope(&ROOT_S5[..ROOT_S5.len()-1]));
        let mut wrong=[0;16];
        wrong.copy_from_slice(ROOT_S5);
        wrong[15]=1;
        assert!(!qemu_s5_scope(&wrong));
        let mut repeated=[0;32];
        repeated[..16].copy_from_slice(ROOT_S5);
        repeated[16..].copy_from_slice(ROOT_S5);
        assert!(!qemu_s5_scope(&repeated));
    }

    #[test]
    fn walks_checked_rsdp_root_fadt_and_dsdt_without_using_partial_ranges() {
        let mut rsdp=[0u8;20];
        rsdp[..8].copy_from_slice(b"RSD PTR ");
        rsdp[16..20].copy_from_slice(&0x2000u32.to_le_bytes());
        checksum(&mut rsdp,8);
        let mut root=[0u8;40];
        root[36..40].copy_from_slice(&0x3000u32.to_le_bytes());
        table(&mut root,b"RSDT");
        let mut fadt=[0u8;116];
        fadt[40..44].copy_from_slice(&0x4000u32.to_le_bytes());
        fadt[64..68].copy_from_slice(&0xb004u32.to_le_bytes());
        fadt[89]=2;
        table(&mut fadt,b"FACP");
        let mut dsdt=[0u8;52];
        dsdt[36..].copy_from_slice(ROOT_S5);
        table(&mut dsdt,b"DSDT");
        let lookup=|p,n| -> Option<&[u8]> {
            let bytes:&[u8]=match p {0x1000=>&rsdp,0x2000=>&root,0x3000=>&fadt,0x4000=>&dsdt,_=>return None};
            bytes.get(..n)
        };
        assert_eq!(discover(0x1000,lookup),Some(Firmware{reset:None,pm1:Some(0xb004)}));
        assert_eq!(discover(0x9999,lookup),None);
        assert_eq!(discover(0x1000,|p,n|if p==0x4000&&n>36{None}else{lookup(p,n)}),None);
        let mut bad=dsdt;
        bad[51]^=1;
        assert_eq!(discover(0x1000,|p,n|if p==0x4000{bad.get(..n)}else{lookup(p,n)}),None);
    }
}
