//! Pure checked integer arithmetic shared by Terminal and the native desktop.
//! No file, device, process, clock or shell operation is reachable from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operator { Add, Sub, Mul, Div, Rem }

impl Operator {
 pub(crate) fn parse(bytes:&[u8])->Option<Self>{
  Some(match bytes{b"add"=>Self::Add,b"sub"=>Self::Sub,b"mul"=>Self::Mul,b"div"=>Self::Div,b"rem"=>Self::Rem,_=>return None})
 }
 pub(crate) fn label(self)->&'static [u8]{
  match self{Self::Add=>b"ADD",Self::Sub=>b"SUB",Self::Mul=>b"MUL",Self::Div=>b"DIV",Self::Rem=>b"REM"}
 }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArithmeticError{DivideByZero,Overflow}
impl ArithmeticError{
 pub(crate) fn label(self)->&'static [u8]{match self{Self::DivideByZero=>b"DIVIDE BY ZERO",Self::Overflow=>b"NUMBER OUT OF RANGE"}}
}
pub(crate) fn calculate(a:i32,op:Operator,b:i32)->Result<i32,ArithmeticError>{
 let value=match op{
  Operator::Add=>a.checked_add(b),Operator::Sub=>a.checked_sub(b),Operator::Mul=>a.checked_mul(b),
  Operator::Div|Operator::Rem if b==0=>return Err(ArithmeticError::DivideByZero),
  Operator::Div=>a.checked_div(b),Operator::Rem=>a.checked_rem(b),
 };
 value.ok_or(ArithmeticError::Overflow)
}
/// A signed decimal number occupies at most eleven ASCII bytes.
pub(crate) fn decimal(value:i32)->([u8;11],usize){
 let mut out=[0;11];let mut digits=[0;10];let mut start=digits.len();let mut magnitude=value.unsigned_abs();
 loop{
  start-=1;digits[start]=b'0'+(magnitude%10) as u8;magnitude/=10;
  if magnitude==0{break;}
 }
 let i=usize::from(value<0);if i!=0{out[0]=b'-';}
 let len=digits.len()-start;out[i..i+len].copy_from_slice(&digits[start..]);
 (out,i+len)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn checked_operations_and_signed_decimal_cover_full_i32_range(){
  for (op,a,b,expected) in [(Operator::Add,-20,3,Ok(-17)),(Operator::Sub,5,10,Ok(-5)),
    (Operator::Mul,7,8,Ok(56)),(Operator::Div,-17,3,Ok(-5)),(Operator::Rem,-17,3,Ok(-2)),
    (Operator::Div,1,0,Err(ArithmeticError::DivideByZero)),(Operator::Rem,1,0,Err(ArithmeticError::DivideByZero)),
    (Operator::Add,i32::MAX,1,Err(ArithmeticError::Overflow)),(Operator::Div,i32::MIN,-1,Err(ArithmeticError::Overflow)),
    (Operator::Rem,i32::MIN,-1,Err(ArithmeticError::Overflow)),(Operator::Mul,i32::MAX,2,Err(ArithmeticError::Overflow))]{
   assert_eq!(calculate(a,op,b),expected);
  }
  for (n,label) in [(0,b"0".as_slice()),(-1,b"-1"),(i32::MIN,b"-2147483648"),(i32::MAX,b"2147483647")]{
   let (bytes,len)=decimal(n);assert_eq!(&bytes[..len],label);
  }
 }
}
