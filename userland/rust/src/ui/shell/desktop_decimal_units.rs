//! Exact, bounded three-place unit conversions for native Ring 3 utilities.
//! Constants are integer ratios, not binary floats. No timers or storage.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum UnitPair{Temperature,MetresFeet,KilometresMiles,KilogramsPounds,CentimetresInches,LitresUsGallons,Speed,Area,GramsOunces,MillilitresUsOunces,KilopascalsBar,WattHoursKilojoules}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum UnitError{Negative,AbsoluteZero,Range}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Conversion{pub(super) units:i64,pub(super) truncated:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Formula{pub(super) before:i64,pub(super) numerator:i64,pub(super) denominator:i64,pub(super) after:i64}
const LIMIT:i64=999_999_999; // scaled thousandths; ±999999.999.

impl UnitPair{
 pub(crate) const ALL:[Self;12]=[Self::Temperature,Self::MetresFeet,Self::KilometresMiles,Self::KilogramsPounds,
  Self::CentimetresInches,Self::LitresUsGallons,Self::Speed,Self::Area,
  Self::GramsOunces,Self::MillilitresUsOunces,Self::KilopascalsBar,Self::WattHoursKilojoules];
 pub(super) const fn labels(self,reverse:bool)->(&'static[u8],&'static[u8]){
  let (first,second)=match self{
   Self::Temperature=>(b"CELSIUS".as_slice(),b"FAHRENHEIT".as_slice()),
   Self::MetresFeet=>(b"METRES".as_slice(),b"FEET".as_slice()),
   Self::KilometresMiles=>(b"KILOMETRES".as_slice(),b"MILES".as_slice()),
   Self::KilogramsPounds=>(b"KILOGRAMS".as_slice(),b"POUNDS".as_slice()),
   Self::CentimetresInches=>(b"CENTIMETRES".as_slice(),b"INCHES".as_slice()),
   Self::LitresUsGallons=>(b"LITRES".as_slice(),b"US GALLONS".as_slice()),
   Self::Speed=>(b"KM PER HOUR".as_slice(),b"MILES PER HOUR".as_slice()),
   Self::Area=>(b"SQUARE METRES".as_slice(),b"SQUARE FEET".as_slice()),
   Self::GramsOunces=>(b"GRAMS".as_slice(),b"OUNCES".as_slice()),
   Self::MillilitresUsOunces=>(b"MILLILITRES".as_slice(),b"US FL OUNCES".as_slice()),
   Self::KilopascalsBar=>(b"KILOPASCALS".as_slice(),b"BAR".as_slice()),
   Self::WattHoursKilojoules=>(b"WATT HOURS".as_slice(),b"KILOJOULES".as_slice()),
  };
  if reverse{(second,first)}else{(first,second)}
 }
 pub(super) fn formula(self,reverse:bool)->Formula{
  if self==Self::Temperature{
   return if reverse{Formula{before:-32000,numerator:5,denominator:9,after:0}}
    else{Formula{before:0,numerator:9,denominator:5,after:32000}};
  }
  let (n,d)=match self{
   Self::MetresFeet=>(1250,381), // 1 foot = 0.3048 m
   Self::KilometresMiles|Self::Speed=>(15625,25146), // 1 mile = 1.609344 km
   Self::KilogramsPounds=>(100_000_000,45_359_237), // 1 lb = 0.45359237 kg
   Self::CentimetresInches=>(50,127), // 1 inch = 2.54 cm
   Self::LitresUsGallons=>(125_000_000,473_176_473), // 1 US gal = 3.785411784 L
   Self::Area=>(1_562_500,145_161), // 1 square foot = 0.09290304 m²
   Self::GramsOunces=>(1_600_000,45_359_237), // 1 avoirdupois oz = 28.349523125 g
   Self::MillilitresUsOunces=>(16_000_000,473_176_473), // 1 US fl oz = 29.5735295625 mL
   Self::KilopascalsBar=>(1,100), // 1 bar = 100 kPa
   Self::WattHoursKilojoules=>(18,5), // 1 Wh = 3.6 kJ
   _=>unreachable!(),
  };
  let (numerator,denominator)=if reverse{(d,n)}else{(n,d)};
  Formula{before:0,numerator,denominator,after:0}
 }
 pub(super) fn convert(self,input:i64,reverse:bool)->Result<Conversion,UnitError>{
  if input.unsigned_abs()>LIMIT as u64{return Err(UnitError::Range);}
  if self==Self::Temperature{
   if (reverse&&input< -459_670)||(!reverse&&input< -273_150){return Err(UnitError::AbsoluteZero);}
  }else if input<0{return Err(UnitError::Negative);}
  let f=self.formula(reverse);
  // Keep the entire affine numerator until the final division, including
  // the temperature offset. Truncating the product first would corrupt
  // exact negative fractions crossing zero after adding 32.
  let numerator=(input+f.before)*f.numerator+f.after*f.denominator;
  let units=numerator/f.denominator;
  if units.unsigned_abs()>LIMIT as u64{return Err(UnitError::Range);}
  Ok(Conversion{units,truncated:numerator%f.denominator!=0})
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
   (CentimetresInches,2540,false,1000,false),(CentimetresInches,1000,true,2540,false),
   (LitresUsGallons,1000,false,264,true),(LitresUsGallons,1000,true,3785,true),
   (Speed,100000,false,62137,true),(Speed,1000,true,1609,true),
   (Area,1000,false,10763,true),(Area,1000,true,92,true),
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
    (UnitPair::KilometresMiles|UnitPair::Speed,false)=>Ok((value*1000000,1609344)),
    (UnitPair::KilometresMiles|UnitPair::Speed,true)=>Ok((value*1609344,1000000)),
    (UnitPair::KilogramsPounds,false)=>Ok((value*100000000,45359237)),
    (UnitPair::KilogramsPounds,true)=>Ok((value*45359237,100000000)),
    (UnitPair::CentimetresInches,false)=>Ok((value*100,254)),
    (UnitPair::CentimetresInches,true)=>Ok((value*254,100)),
    (UnitPair::LitresUsGallons,false)=>Ok((value*1000000000,3785411784)),
    (UnitPair::LitresUsGallons,true)=>Ok((value*3785411784,1000000000)),
    (UnitPair::Area,false)=>Ok((value*100000000,9290304)),
    (UnitPair::Area,true)=>Ok((value*9290304,100000000)),
    (UnitPair::GramsOunces,false)=>Ok((value*8000000000,226796185000)),
    (UnitPair::GramsOunces,true)=>Ok((value*226796185000,8000000000)),
    (UnitPair::MillilitresUsOunces,false)=>Ok((value*10000000000,295735295625)),
    (UnitPair::MillilitresUsOunces,true)=>Ok((value*295735295625,10000000000)),
    (UnitPair::KilopascalsBar,false)=>Ok((value,100)),
    (UnitPair::KilopascalsBar,true)=>Ok((value*100,1)),
    (UnitPair::WattHoursKilojoules,false)=>Ok((value*3600,1000)),
    (UnitPair::WattHoursKilojoules,true)=>Ok((value*1000,3600)),
   }.and_then(|(n,d)|if (n/d).abs()>i128::from(LIMIT){Err(UnitError::Range)}
   else{Ok(Conversion{units:(n/d)as i64,truncated:n%d!=0})});
   assert_eq!(pair.convert(input,reverse),expected,"{pair:?}, {input}, {reverse}");
  }}}
 }
 #[test]fn additional_units_cover_exact_and_truncated_results_both_directions(){
  for (p,input,reverse,units,truncated) in [
   (UnitPair::GramsOunces,1000,false,35,true),(UnitPair::GramsOunces,1000,true,28349,true),
   (UnitPair::MillilitresUsOunces,1000,false,33,true),(UnitPair::MillilitresUsOunces,1000,true,29573,true),
   (UnitPair::KilopascalsBar,1000,false,10,false),(UnitPair::KilopascalsBar,1000,true,100000,false),
   (UnitPair::WattHoursKilojoules,1000,false,3600,false),(UnitPair::WattHoursKilojoules,1000,true,277,true),
   (UnitPair::GramsOunces,45359237,false,1600000,false),
   (UnitPair::MillilitresUsOunces,473176473,false,16000000,false),
  ]{assert_eq!(p.convert(input,reverse),Ok(Conversion{units,truncated}));}
  for pair in UnitPair::ALL[8..].iter().copied(){
   for reverse in [false,true]{
    assert_eq!(pair.convert(-1,reverse),Err(UnitError::Negative));
    assert_eq!(pair.convert(0,reverse),Ok(Conversion{units:0,truncated:false}));
   }
  }
 }
 #[test]fn formula_is_the_single_source_of_truth_and_truncates_only_after_affine_offset(){
  use UnitPair::*;
  assert_eq!(Temperature.convert(-1,false),Ok(Conversion{units:31998,truncated:true}));
  assert_eq!(Temperature.convert(1,false),Ok(Conversion{units:32001,truncated:true}));
  assert_eq!(Temperature.formula(false),Formula{before:0,numerator:9,denominator:5,after:32000});
  assert_eq!(Temperature.formula(true),Formula{before:-32000,numerator:5,denominator:9,after:0});
  for p in UnitPair::ALL.into_iter().filter(|p|*p!=Temperature){
   let f=p.formula(false);let r=p.formula(true);
   assert_eq!((f.before,f.after,r.before,r.after),(0,0,0,0));
   assert_eq!((f.numerator,f.denominator),(r.denominator,r.numerator));
   assert!(f.numerator>0&&f.denominator>0);
  }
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
