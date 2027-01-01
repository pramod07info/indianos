//! Native fixed-point percentage calculations. Base is a saved calculator
//! memory value; input is the live standalone amount or rate.
use super::{ArithmeticError, units::Conversion, bounded, SCALE};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum PercentMode{Of,Share,Change,Add,Subtract}

impl PercentMode{
 pub(crate) const ALL:[Self;5]=[Self::Of,Self::Share,Self::Change,Self::Add,Self::Subtract];
 pub(super) const fn title(self)->&'static[u8]{match self{
  Self::Of=>b"PERCENT OF",Self::Share=>b"PERCENT SHARE",Self::Change=>b"PERCENT CHANGE",
  Self::Add=>b"PERCENT ADD",Self::Subtract=>b"PERCENT SUBTRACT",
 }}
 pub(super) const fn input_label(self)->&'static[u8]{match self{
  Self::Of|Self::Add|Self::Subtract=>b"RATE PCT",
  Self::Share|Self::Change=>b"AMOUNT",
 }}
 pub(super) const fn result_label(self)->&'static[u8]{match self{
  Self::Share|Self::Change=>b"RESULT PCT",_=>b"RESULT",
 }}
 pub(super) const fn formula(self)->&'static[u8]{match self{
  Self::Of=>b"BASE X RATE / 100",
  Self::Share=>b"AMOUNT X 100 / BASE",
  Self::Change=>b"[AMOUNT-BASE] X 100 / BASE",
  Self::Add=>b"BASE X [100 ADD RATE]/100",
  Self::Subtract=>b"BASE X [100-RATE] / 100",
 }}
 pub(super) fn evaluate(self,base:i64,input:i64)->Result<Conversion,ArithmeticError>{
  use ArithmeticError::*;
  if !bounded(base)||!bounded(input){return Err(Overflow);}
  let hundred=100*SCALE;
  // Both operands fit signed 30 bits; even the affine numerator fits i64.
  // Do not truncate an intermediate percentage before adding/subtracting.
  let (n,d)=match self{
   Self::Of=>(base*input,hundred),
   Self::Add=>(base*(hundred+input),hundred),
   Self::Subtract=>(base*(hundred-input),hundred),
   Self::Share|Self::Change=>{
    if base==0{return Err(DivideByZero);}
    let amount=if self==Self::Change{input-base}else{input};
    (amount*hundred,base)
   },
  };
  let value=n/d;
  if !bounded(value){return Err(Overflow);}
  Ok(Conversion{units:value,truncated:n%d!=0})
 }
}

#[cfg(test)]
mod tests{
 use super::*;
 use PercentMode::*;
 #[test]
 fn percentage_operations_have_exact_signed_units_and_single_final_truncation(){
  for (mode,base,input,units,truncated) in [
   (Of,200000,15000,30000,false),(Share,200000,30000,15000,false),
   (Change,200000,230000,15000,false),(Add,200000,15000,230000,false),
   (Subtract,200000,15000,170000,false),(Subtract,1,50000,0,true),
   (Add,-1001,50000,-1501,true),(Share,-1000,500,-50000,false),
   (Change,-1000,-500,-50000,false),(Of,0,999999999,0,false),
   (Of,1,-1,0,true),(Subtract,1234,100000,0,false),
  ]{assert_eq!(mode.evaluate(base,input),Ok(Conversion{units,truncated}));}
  assert_eq!(Share.evaluate(0,1),Err(ArithmeticError::DivideByZero));
  assert_eq!(Change.evaluate(0,0),Err(ArithmeticError::DivideByZero));
  assert_eq!(Add.evaluate(999999999,1000),Err(ArithmeticError::Overflow));
 }
 #[test]
 fn percentage_matches_independent_wide_integer_reference_at_all_signed_boundaries(){
  let values=[i64::MIN,-1_000_000_000,-999_999_999,-1234567,-100000,-1001,-1000,-1,0,1,999,1000,1001,100000,1234567,999999999,1000000000,i64::MAX];
  for mode in PercentMode::ALL{for base in values{for input in values{
   use ArithmeticError::*;
   let expected=if base.unsigned_abs()>999999999||input.unsigned_abs()>999999999{Err(Overflow)}
   else if base==0&&matches!(mode,Share|Change){Err(DivideByZero)}
   else{
    let (b,i)=(i128::from(base),i128::from(input));
    let (n,d)=match mode{
     Of=>(b*i,100000),Share=>(i*100000,b),Change=>(i*100000-b*100000,b),
     Add=>(b*100000+b*i,100000),Subtract=>(b*100000-b*i,100000),
    };
    if (n/d).abs()>999999999{Err(Overflow)}else{Ok(Conversion{units:(n/d)as i64,truncated:n%d!=0})}
   };
   assert_eq!(mode.evaluate(base,input),expected,"{mode:?} {base} {input}");
  }}}
 }
}
