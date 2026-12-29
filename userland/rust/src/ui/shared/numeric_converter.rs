//! Pure bounded unsigned conversion shared by Terminal and the desktop view.
//! The only input is the submitted literal; no clock, device or file is read.
pub(crate) fn append(value:u32,base:u32,digit:u8)->Option<u32>{
 if !matches!(base,2|8|10|16)||u32::from(digit)>=base{return None;}
 value.checked_mul(base)?.checked_add(u32::from(digit))
}
pub(crate) fn parse(input:&[u8],base:u32)->Option<u32>{
 if input.is_empty()||!matches!(base,10|16){return None;}
 input.iter().try_fold(0u32,|value,&byte|{
  let digit=char::from(byte).to_digit(base)?;
  append(value,base,digit as u8)
 })
}
pub(crate) fn put_decimal(out:&mut[u8],mut value:u32)->usize{
 let mut digits=[0;10];let mut start=digits.len();
 loop{
  start-=1;digits[start]=b'0'+(value%10) as u8;value/=10;
  if value==0{break;}
 }
 let n=digits.len()-start;out[..n].copy_from_slice(&digits[start..]);n
}
pub(crate) fn hexadecimal(value:u32)->([u8;8],usize){
 const DIGITS:&[u8;16]=b"0123456789ABCDEF";
 let mut out=[0u8;8];let mut start=out.len();let mut rest=value;
 loop{start-=1;out[start]=DIGITS[(rest&15) as usize];rest>>=4;if rest==0{break;}}
 let n=out.len()-start;out.copy_within(start..,0);(out,n)
}
/// Minimal octal representation of the same bounded unsigned word.
pub(crate) fn octal(value:u32)->([u8;11],usize){
 let mut out=[0u8;11];let mut start=out.len();let mut rest=value;
 loop{start-=1;out[start]=b'0'+(rest&7) as u8;rest>>=3;if rest==0{break;}}
 let n=out.len()-start;out.copy_within(start..,0);(out,n)
}
/// Fixed-width binary halves preserve leading bits and fit narrow native views.
pub(crate) fn binary(value:u32)->[u8;32]{
 let mut out=[b'0';32];
 for (index,byte) in out.iter_mut().enumerate(){
  *byte=b'0'+((value>>(31-index))&1) as u8;
 }
 out
}
pub(crate) fn duration(seconds:u32)->([u8;22],usize){
 let mut out=[0;22];let mut n=put_decimal(&mut out,seconds/3600);
 for (unit,value) in [(b"H ",seconds/60%60),(b"M ",seconds%60)]{
  out[n..n+2].copy_from_slice(unit);n+=2;
  n+=put_decimal(&mut out[n..],value);
 }
 out[n]=b'S';(out,n+1)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn bounds_and_exact_unsigned_conversions(){
  assert_eq!(parse(b"4294967295",10),Some(u32::MAX));
  assert_eq!(parse(b"4294967296",10),None);
  assert_eq!(parse(b"fFfFfFfF",16),Some(u32::MAX));
  assert_eq!(parse(b"100000000",16),None);
  assert_eq!(parse(b"F",10),None);assert_eq!(parse(b"",16),None);
  assert_eq!(append(u32::MAX,10,1),None);assert_eq!(append(0,10,10),None);
  assert_eq!(append(u32::MAX,2,1),None);assert_eq!(append(0,2,2),None);
  assert_eq!(append(31,8,7),Some(255));assert_eq!(append(0,8,8),None);assert_eq!(append(u32::MAX,8,0),None);
  assert_eq!(binary(0),*b"00000000000000000000000000000000");
  assert_eq!(binary(0x8000_0001),*b"10000000000000000000000000000001");
  assert_eq!(binary(u32::MAX),*b"11111111111111111111111111111111");
  // Terminal parsing remains deliberately limited to its existing radices.
  assert_eq!(parse(b"101",2),None);
  let (hex,n)=hexadecimal(u32::MAX);assert_eq!(&hex[..n],b"FFFFFFFF");
  let (hex,n)=hexadecimal(0);assert_eq!(&hex[..n],b"0");
  for (value,expected) in [(0,b"0".as_slice()),(8,b"10"),(255,b"377"),(u32::MAX,b"37777777777")]{
   let (out,n)=octal(value);assert_eq!(&out[..n],expected);
  }
  // This formatter does not broaden the existing Terminal input parser.
  assert_eq!(parse(b"377",8),None);
  let (time,n)=duration(u32::MAX);assert_eq!(&time[..n],b"1193046H 28M 15S");
  let (time,n)=duration(3661);assert_eq!(&time[..n],b"1H 1M 1S");
 }
}
