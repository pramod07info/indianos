//! Exact, bounded three-place unit conversions for native Ring 3 utilities.
//! Constants are integer ratios, not binary floats. No timers or storage.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum UnitPair{Temperature,MetresFeet,KilometresMiles,KilogramsPounds}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum UnitError{Negative,AbsoluteZero,Range}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Conversion{pub(super) units:i64,pub(super) truncated:bool}
const LIMIT:i64=999_999_999; // scaled thousandths; ±999999.999.

impl UnitPair{
 pub(crate) const ALL:[Self;4]=[Self::Temperature,Self::MetresFeet,Self::KilometresMiles,Self::KilogramsPounds];
 pub(super) const fn labels(self,reverse:bool)->(&'static[u8],&'static[u8]){
  let (first,second)=match self{
   Self::Temperature=>(b"CELSIUS".as_slice(),b"FAHRENHEIT".as_slice()),
   Self::MetresFeet=>(b"METRES".as_slice(),b"FEET".as_slice()),
   Self::KilometresMiles=>(b"KILOMETRES".as_slice(),b"MILES".as_slice()),
   Self::KilogramsPounds=>(b"KILOGRAMS".as_slice(),b"POUNDS".as_slice()),
  };
  if reverse{(second,first)}else{(first,second)}
 }
 pub(super) fn convert(self,input:i64,reverse:bool)->Result<Conversion,UnitError>{
  if input.unsigned_abs()>LIMIT as u64{return Err(UnitError::Range);}
  let (numerator,denominator)=if self==Self::Temperature{
   if reverse{
    if input< -459_670{return Err(UnitError::AbsoluteZero);}
    ((input-32_000)*5,9)
   }else{
    if input< -273_150{return Err(UnitError::AbsoluteZero);}
    (input*9+160_000,5)
   }
  }else{
   if input<0{return Err(UnitError::Negative);}
   // International foot, statute mile and avoirdupois pound; exact definitions.
   let (numerator,denominator)=match self{
    Self::MetresFeet=>(1250,381), // 1 foot = 0.3048 m
    Self::KilometresMiles=>(15625,25146), // 1 mile = 1.609344 km
    Self::KilogramsPounds=>(100_000_000,45_359_237), // 1 pound = 0.45359237 kg
    _=>unreachable!(),
   };
   if reverse{(input*denominator,numerator)}else{(input*numerator,denominator)}
  };
  // Products are within i64 for the admitted range, including kg/lb.
  let units=numerator/denominator;
  if units.unsigned_abs()>LIMIT as u64{return Err(UnitError::Range);}
  Ok(Conversion{units,truncated:numerator%denominator!=0})
 }
}
impl UnitError{
 pub(super) const fn label(self)->&'static[u8]{match self{
  Self::Negative=>b"NONNEGATIVE REQUIRED",Self::AbsoluteZero=>b"BELOW ABSOLUTE ZERO",Self::Range=>b"NUMBER OUT OF RANGE",
 }}
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn exact_definitions_and_signed_temperature(){
  use UnitPair::*;
  for (p,input,reverse,result,trunc) in [
   (Temperature,0,false,32000,false),(Temperature,100000,false,212000,false),
   (Temperature,-40000,false,-40000,false),(Temperature,-40000,true,-40000,false),
   (Temperature,33000,true,555,true),(Temperature,31000,true,-555,true),
   (Temperature,-273150,false,-459670,false),(Temperature,-459670,true,-273150,false),
   (MetresFeet,381,false,1250,false),(MetresFeet,1250,true,381,false),
   (KilometresMiles,25146,false,15625,false),(KilometresMiles,15625,true,25146,false),
   (KilogramsPounds,1000,false,2204,true),(KilogramsPounds,1000,true,453,true),
  ]{assert_eq!(p.convert(input,reverse),Ok(Conversion{units:result,truncated:trunc}));}
 }
 #[test]fn unit_scaled_results_agree_with_independent_wide_reference_at_extreme_and_fractional_values(){
  let inputs=[-999_999_999,-459_671,-459_670,-273_151,-273_150,-40_000,-1,0,1,381,999,1000,15625,25146,123456789,999999999];
  for pair in UnitPair::ALL{for input in inputs{for reverse in [false,true]{
   let value=i128::from(input);
   let expected=match (pair,reverse){
    (UnitPair::Temperature,false) if input>= -273150=>Ok((value*18+320000,10)),
    (UnitPair::Temperature,true) if input>= -459670=>Ok(((value-32000)*100,180)),
    (UnitPair::Temperature,_)=>Err(UnitError::AbsoluteZero),
    (_,_) if input<0=>Err(UnitError::Negative),
    (UnitPair::MetresFeet,false)=>Ok((value*10000,3048)),
    (UnitPair::MetresFeet,true)=>Ok((value*3048,10000)),
    (UnitPair::KilometresMiles,false)=>Ok((value*1000000,1609344)),
    (UnitPair::KilometresMiles,true)=>Ok((value*1609344,1000000)),
    (UnitPair::KilogramsPounds,false)=>Ok((value*100000000,45359237)),
    (UnitPair::KilogramsPounds,true)=>Ok((value*45359237,100000000)),
   }.and_then(|(n,d)|if (n/d).abs()>i128::from(LIMIT){Err(UnitError::Range)}
   else{Ok(Conversion{units:(n/d)as i64,truncated:n%d!=0})});
   assert_eq!(pair.convert(input,reverse),expected,"{pair:?}, {input}, {reverse}");
  }}}
 }
 #[test]fn bounds_and_invalid_physical_values_are_explicit(){
  use UnitPair::*;
  for p in UnitPair::ALL{
   for dir in [false,true]{
    assert_eq!(p.convert(i64::MIN,dir),Err(UnitError::Range));
    assert_eq!(p.convert(LIMIT+1,dir),Err(UnitError::Range));
    if p!=Temperature{assert_eq!(p.convert(-1,dir),Err(UnitError::Negative));}
   }
  }
  assert_eq!(Temperature.convert(-273151,false),Err(UnitError::AbsoluteZero));
  assert_eq!(Temperature.convert(-459671,true),Err(UnitError::AbsoluteZero));
  assert_eq!(MetresFeet.convert(LIMIT,false),Err(UnitError::Range));
  assert_eq!(KilogramsPounds.convert(LIMIT,false),Err(UnitError::Range));
  assert_eq!(Temperature.convert(LIMIT,false),Err(UnitError::Range));
 }
}
