//! Native bounded fixed-point arithmetic, separate from retained integer
//! calculator input and history. No floating-point, storage or app dispatch.
use super::desktop_calculator::{Key,Operator,ArithmeticError};
const SCALE:i64=1000;
const LIMIT:i64=999_999_999; // 999999.999; two scaled operands multiply in i64.
const PLACES:u8=3;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum DecimalKey{Key(Key),Point}
impl DecimalKey{
 pub(super) fn physical(key:u8)->Option<Self>{
  if key==b'.'{Some(Self::Point)}
  else{match Key::physical(key)?{Key::Op(Operator::Rem)=>None,key=>Some(Self::Key(key))}}
 }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct DecimalCalculator{
 units:i64,typed:bool,negative:bool,places:Option<u8>,invalid:bool,result:bool,
 first:Option<(i64,Operator)>,repeat:Option<(Operator,i64)>,status:&'static[u8],
}
fn bounded(value:i64)->bool{value.unsigned_abs()<=LIMIT as u64}
fn place(n:u8)->i64{match n{0=>1000,1=>100,2=>10,_=>1}}
fn used_places(units:i64)->Option<u8>{
 let r=units.unsigned_abs()%SCALE as u64;
 if r==0{None}else if r%100==0{Some(1)}else if r%10==0{Some(2)}else{Some(3)}
}
fn evaluate(a:i64,op:Operator,b:i64)->Result<(i64,bool),ArithmeticError>{
 use ArithmeticError::*;
 if !bounded(a)||!bounded(b){return Err(Overflow);}
 let (value,truncated)=match op{
  Operator::Add=>(a.checked_add(b).ok_or(Overflow)?,false),
  Operator::Sub=>(a.checked_sub(b).ok_or(Overflow)?,false),
  Operator::Mul=>{
   let product=a.checked_mul(b).ok_or(Overflow)?;
   (product/SCALE,product%SCALE!=0)
  },
  Operator::Div=>{
   if b==0{return Err(DivideByZero);}
   let scaled=a.checked_mul(SCALE).ok_or(Overflow)?;
   (scaled.checked_div(b).ok_or(Overflow)?,scaled.checked_rem(b).ok_or(Overflow)?!=0)
  },
  Operator::Rem=>return Err(Overflow),
 };
 if !bounded(value){return Err(Overflow);}
 Ok((value,truncated))
}
fn format_value(units:i64,negative:bool,places:Option<u8>)->([u8;12],usize){
 let mut out=[0;12];
 let abs=units.unsigned_abs();
 let (whole,n)=super::desktop_capacity::decimal(abs/SCALE as u64);
 let mut len=usize::from(negative);
 if negative{out[0]=b'-';}
 out[len..len+n].copy_from_slice(&whole[..n]);len+=n;
 if let Some(n)=places{
  out[len]=b'.';len+=1;
  for index in 1..=n.min(PLACES){
   out[len]=b'0'+((abs/place(index) as u64)%10) as u8;len+=1;
  }
 }
 (out,len)
}
impl DecimalCalculator{
 pub(super) const fn new()->Self{Self{units:0,typed:false,negative:false,places:None,invalid:false,result:false,first:None,repeat:None,status:b"ENTER A NUMBER"}}
 fn prompt(self)->&'static[u8]{if !self.typed{if self.first.is_some(){b"ENTER SECOND NUMBER"}else{b"ENTER A NUMBER"}}
  else if self.first.is_some(){b"PRESS EQUAL"}else{b"CHOOSE AN OPERATOR"}}
 fn clear_entry(&mut self){
  self.units=0;self.typed=false;self.negative=false;self.places=None;self.invalid=false;self.result=false;self.repeat=None;
 }
 pub(super) fn can_cancel_op(self)->bool{self.first.is_some()&&!self.typed&&!self.negative&&!self.invalid}
 fn error(&mut self,error:ArithmeticError){self.status=error.label();}
 fn finish(&mut self,a:i64,op:Operator,b:i64,repeated:bool){
  match evaluate(a,op,b){
   Ok((value,truncated))=>{
    self.first=None;self.units=value;self.negative=value<0;self.typed=true;
    self.places=used_places(value);self.result=true;self.repeat=Some((op,b));
    self.status=if truncated{b"RESULT TRUNCATED"}else if repeated{b"REPEAT RESULT"}else{b"RESULT"};
   },
   Err(error)=>self.error(error),
  }
 }
 pub(super) fn apply(&mut self,key:DecimalKey){
  use DecimalKey::*;
  if self.invalid&&!matches!(key,Key(super::desktop_calculator::Key::Clear|super::desktop_calculator::Key::ClearEntry|super::desktop_calculator::Key::Delete)){
   // Preserve the original rejected-input explanation; never compute on a prefix.
   return;
  }
  match key{
   Point=>{
    if self.result{self.clear_entry();}
    if self.places.is_none(){self.places=Some(0);self.typed=true;self.status=self.prompt();}
   },
   Key(key)=>self.apply_key(key),
  }
 }
 fn apply_key(&mut self,key:Key){
  match key{
   Key::Clear=>*self=Self::new(),
   Key::ClearEntry=>{self.clear_entry();self.status=self.prompt();},
   Key::CancelOp=>{
    if self.can_cancel_op(){
     let (value,_)=self.first.take().unwrap();self.clear_entry();
     self.units=value;self.typed=true;self.negative=value<0;self.places=used_places(value);
     self.status=b"OPERATOR CANCELED";
    }
   },
   Key::Digit(d) if d<=9=>{
    if self.result{self.clear_entry();}
    let d=if self.negative{-i64::from(d)}else{i64::from(d)};
    let next=match self.places{
     Some(n) if n<PLACES=>self.units.checked_add(d*place(n+1)),
     Some(_)=>{self.invalid=true;self.status=b"THREE PLACES MAX";return;},
     None=>self.units.checked_mul(10).and_then(|x|x.checked_add(d*SCALE)),
    };
    if let Some(units)=next.filter(|&x|bounded(x)){
     self.units=units;self.typed=true;if let Some(n)=self.places{self.places=Some(n+1);}
     self.status=self.prompt();
    }else{self.invalid=true;self.error(ArithmeticError::Overflow);}
   },
   Key::Digit(_)=>{},
   Key::Sign=>{self.units=-self.units;self.negative=!self.negative;self.result=false;self.repeat=None;self.status=self.prompt();},
   Key::Delete=>{
    self.repeat=None;self.result=false;
    if self.invalid{self.invalid=false;}
    else if let Some(n)=self.places{
     if n==0{self.places=None;}else{
      self.units=self.units/place(n-1)*place(n-1);self.places=Some(n-1);
     }
    }else if self.typed{self.units=self.units/SCALE/10*SCALE;}
    self.status=self.prompt();
   },
   Key::Op(Operator::Rem)=>{},
   Key::Op(op)=>{
    if let Some((a,_))=self.first{
     if self.typed{self.status=b"PRESS EQUAL FIRST";}else{self.first=Some((a,op));self.status=self.prompt();}
    }else if self.typed{self.first=Some((self.units,op));self.clear_entry();self.status=self.prompt();}
    else{self.status=b"ENTER A NUMBER";}
   },
   Key::Equal=>match (self.first,self.typed){
    (Some((a,op)),true)=>self.finish(a,op,self.units,false),
    (Some(_),false)=>self.status=b"ENTER SECOND NUMBER",
    (None,true) if self.result&&self.repeat.is_some()=>{let (op,b)=self.repeat.unwrap();self.finish(self.units,op,b,true);}
    _=>self.status=b"CHOOSE AN OPERATOR",
   },
  }
 }
 pub(super) fn value(self)->([u8;12],usize){format_value(self.units,self.negative,self.places)}
}

#[cfg(test)]
mod tests{
 use super::*;
 fn type_keys(c:&mut DecimalCalculator,keys:&[u8]){for &k in keys{c.apply(DecimalKey::physical(k).unwrap());}}
 fn text(c:DecimalCalculator)->Vec<u8>{let (v,n)=c.value();v[..n].to_vec()}
 #[test]fn exact_decimal_math_and_truncation_are_truthful_without_binary_float(){
  for (keys,expected,status) in [
   (b"0.1+0.2=".as_slice(),b"0.3".as_slice(),b"RESULT".as_slice()),
   (b"1.5*2=",b"3",b"RESULT"),(b"1.23-0.5=",b"0.73",b"RESULT"),
   (b"1/8=",b"0.125",b"RESULT"),(b"7/3=",b"2.333",b"RESULT TRUNCATED"),
   (b"s7/3=",b"-2.333",b"RESULT TRUNCATED"),(b"s0.001*0.1=",b"0",b"RESULT TRUNCATED"),
   (b"0.001+0.001==",b"0.003",b"REPEAT RESULT"),
  ]{
   let mut c=DecimalCalculator::new();type_keys(&mut c,keys);
   assert_eq!(text(c),expected);assert_eq!(c.status,status);
  }
 }
 #[test]fn rejected_fraction_and_overflow_never_compute_from_an_unnoticed_prefix(){
  let mut c=DecimalCalculator::new();type_keys(&mut c,b"12+1.2345");
  assert_eq!(text(c),b"1.234");assert_eq!(c.status,b"THREE PLACES MAX");
  let before=c;type_keys(&mut c,b"=");assert_eq!(c,before);
  c.apply(DecimalKey::Key(Key::Delete));type_keys(&mut c,b"=");
  assert_eq!(text(c),b"13.234");
  c=DecimalCalculator::new();type_keys(&mut c,b"999999.999+0.001=");
  assert_eq!(c.status,b"NUMBER OUT OF RANGE");assert_eq!(c.first,Some((LIMIT,Operator::Add)));
  type_keys(&mut c,b"e0=");assert_eq!(text(c),b"999999.999");
  c=DecimalCalculator::new();type_keys(&mut c,b"9999999");assert!(c.invalid);
  let before=c;type_keys(&mut c,b"+=1");assert_eq!(c,before);
  c.apply(DecimalKey::Key(Key::Delete));assert_eq!(text(c),b"999999");
 }
 #[test]fn entry_delete_sign_clear_and_repeat_preserve_explicit_intent(){
  let mut c=DecimalCalculator::new();type_keys(&mut c,b"s1.230");assert_eq!(text(c),b"-1.230");
  for expected in [b"-1.23".as_slice(),b"-1.2",b"-1.",b"-1",b"-0"]{
   c.apply(DecimalKey::Key(Key::Delete));assert_eq!(text(c),expected);
  }
  type_keys(&mut c,b"x2.5+");assert!(c.can_cancel_op());type_keys(&mut c,b"c");assert_eq!(text(c),b"2.5");
  type_keys(&mut c,b"/0=");assert_eq!(c.status,b"DIVIDE BY ZERO");assert_eq!(c.first,Some((2500,Operator::Div)));
  type_keys(&mut c,b"e2=");assert_eq!(text(c),b"1.25");
  type_keys(&mut c,b".5");assert_eq!(text(c),b"0.5");
 }
}
