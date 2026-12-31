//! Native bounded fixed-point arithmetic, separate from retained integer
//! calculator input and history. No floating-point, storage or app dispatch.
use super::desktop_calculator::{self,Key,Operator,ArithmeticError};
use super::{LauncherAction,LauncherChoice,SceneRow};
const SCALE:i64=1000;
const LIMIT:i64=999_999_999; // 999999.999; two scaled operands multiply in i64.
const PLACES:u8=3;
const HISTORY:usize=4;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum DecimalKey{Key(Key),Point}
impl DecimalKey{
 pub(super) fn physical(key:u8)->Option<Self>{
  if key==b'.'{Some(Self::Point)}
  else{match Key::physical(key)?{Key::Op(Operator::Rem)=>None,key=>Some(Self::Key(key))}}
 }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct DecimalRecord{first:i64,operator:Operator,second:i64,result:i64,truncated:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct DecimalCalculator{
 units:i64,typed:bool,negative:bool,places:Option<u8>,invalid:bool,result:bool,
 first:Option<(i64,Operator)>,repeat:Option<(Operator,i64)>,status:&'static[u8],
 history:[Option<DecimalRecord>;HISTORY],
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
 pub(super) const fn new()->Self{Self{units:0,typed:false,negative:false,places:None,invalid:false,result:false,first:None,repeat:None,status:b"ENTER A NUMBER",history:[None;HISTORY]}}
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
    self.history.copy_within(..HISTORY-1,1);
    self.history[0]=Some(DecimalRecord{first:a,operator:op,second:b,result:value,truncated});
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
   Key::Clear=>{self.clear_entry();self.first=None;self.status=self.prompt();},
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
 fn record(self,slot:u8)->Option<DecimalRecord>{self.history.get(usize::from(slot)).copied().flatten()}
 pub(super) fn has_record(self,slot:u8)->bool{self.record(slot).is_some()}
 pub(super) fn has_history(self)->bool{self.has_record(0)}
 pub(super) fn can_use(self,slot:u8)->bool{
  self.has_record(slot)&&self.first.is_none()&&!self.invalid&&(self.result||(!self.typed&&!self.negative))
 }
 pub(super) fn use_result(&mut self,slot:u8)->bool{
  if !self.can_use(slot){return false;}
  let record=self.record(slot).unwrap();
  self.clear_entry();self.units=record.result;self.negative=self.units<0;
  self.typed=true;self.places=used_places(self.units);self.result=true;
  self.status=if record.truncated{b"LOADED TRUNCATED"}else{b"RESULT LOADED"};
  true
 }
 pub(super) fn replay(&mut self,slot:u8)->bool{
  if !self.can_use(slot){return false;}
  let record=self.record(slot).unwrap();
  self.clear_entry();self.first=Some((record.first,record.operator));
  self.units=record.second;self.negative=self.units<0;self.typed=true;
  self.places=used_places(self.units);self.status=b"PRESS EQUAL";
  true
 }
 pub(super) fn clear_history(&mut self){self.history=[None;HISTORY];self.repeat=None;}
 pub(super) fn history_label(self,slot:u8)->Option<([u8;20],usize)>{
  let record=self.record(slot)?;
  let (digits,n)=format_value(record.result,record.result<0,used_places(record.result));
  let mut out=[0u8;20];out[..9].copy_from_slice(b"1 RESULT ");out[0]+=slot;
  out[9..9+n].copy_from_slice(&digits[..n]);Some((out,9+n))
 }
 pub(super) fn value(self)->([u8;12],usize){format_value(self.units,self.negative,self.places)}
 pub(super) fn choices(self)->&'static[LauncherChoice]{
  if self.can_cancel_op(){&CANCEL_CHOICES}else{&CHOICES}
 }
 pub(super) fn draw(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  let top=if large{266}else{254};let second=if large{244}else{236};let status=if large{223}else{218};
  if !(h-top..h-status+if large{21}else{14}).contains(&row.y){return;}
  let mut field=|x,y,span,text:&[u8]|super::dock_quick::fitted_label(row,x,h-y,span,text,large,ink);
  let repeat=self.repeat.filter(|_|self.result&&self.first.is_none());
  let operand=repeat.map(|(op,b)|(b,op)).or(self.first);
  field(42,top,76,if repeat.is_some(){b"REPEAT"}else{b"FIRST"});
  if let Some((value,op))=operand{
   let (digits,n)=format_value(value,value<0,used_places(value));
   field(124,top,136,&digits[..n]);field(268,if large{second}else{top},80,op.label());
  }else{field(124,top,136,b"NONE");}
  field(42,second,76,b"VALUE");
  let (digits,n)=self.value();field(124,second,136,&digits[..n]);
  field(42,status,232,self.status);
 }

}

// Reuse the existing native calculator keypad geometry. The integer
// remainder key becomes the decimal point; back returns to the same
// integer calculator session, and the current-entry clear is retained.
const fn page_choices()->[LauncherChoice;21]{
 let mut choices=[((0,0,0,0),LauncherAction::DecimalMode(false),b"" as &[u8],b"" as &[u8]);21];
 let mut i=0;
 while i<19{
  let (rect,action,label,selected)=desktop_calculator::CHOICES[i];
  if let LauncherAction::Calculator(key)=action{
   choices[i]=(rect,LauncherAction::DecimalCalculator(DecimalKey::Key(key)),label,selected);
  }
  i+=1;
 }
 choices[17]=(desktop_calculator::CHOICES[17].0,LauncherAction::DecimalCalculator(DecimalKey::Point),b".",b"");
 choices[19]=(desktop_calculator::CHOICES[19].0,LauncherAction::DecimalMode(false),b"INT",b"");
 choices[20]=(desktop_calculator::CHOICES[21].0,LauncherAction::DecimalCalculator(DecimalKey::Key(Key::ClearEntry)),b"CE",b"");
 choices
}
const CHOICES:[LauncherChoice;21]=page_choices();
const CANCEL_CHOICES:[LauncherChoice;21]={
 let mut choices=CHOICES;
 choices[20]=(desktop_calculator::CHOICES[21].0,LauncherAction::DecimalCalculator(DecimalKey::Key(Key::CancelOp)),b"UNDO",b"");
 choices
};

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
 fn native_fixture(w:u16,h:u16)->super::super::Manager{
  use super::super::Manager;
  let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
  wire[8..10].copy_from_slice(&w.to_le_bytes());wire[10..12].copy_from_slice(&h.to_le_bytes());wire[12]=1;
  for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
   for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}
   wire[at+8]=1;
  }
  let mut m=Manager::new(&wire).unwrap();
  m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
  for k in b"commands"{m.control(&[b'Q',*k]).unwrap();}m.control(b"K\n").unwrap();
  for k in b"math"{m.control(&[b'Q',*k]).unwrap();}m.control(b"K\n").unwrap();
  m
 }
 fn click_native(m:&mut super::super::Manager,x:u16,y:u16){
  let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
  m.control(&[b'M',a,b,c,d,1]).unwrap();m.control(&[b'M',a,b,c,d,0]).unwrap();
 }
 #[test]fn native_decimal_mode_is_an_explicit_modal_and_preserves_the_integer_session(){
  use super::super::{SettingsPage,desktop_launch};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let original=m.frame.windows;
   for k in b"7+"{m.control(&[b'U',*k]).unwrap();}
   let integer=m.calculator;
   click_native(&mut m,205,h-274);
   assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   assert_eq!(m.acknowledgement_mode(),desktop_launch::UTILITY_INPUT);
   for k in b"0.1+0.2="{m.control(&[b'U',*k]).unwrap();}
   assert_eq!(text(m.decimal_calculator),b"0.3");assert_eq!(m.calculator,integer);
   // Real point button begins a fresh fractional entry after the result.
   click_native(&mut m,150,h-62);click_native(&mut m,150,h-124);
   assert_eq!(text(m.decimal_calculator),b"0.2");
   let decimal=m.decimal_calculator;
   click_native(&mut m,310,h-62);assert!(m.settings==Some(SettingsPage::Calculator));
   assert_eq!(m.launcher_focus,Some(desktop_calculator::DECIMAL_ENTRY));assert_eq!(m.calculator,integer);
   m.control(b"K\n").unwrap();assert_eq!(m.decimal_calculator,decimal);
   // Authenticated input loss resets both registers, not focus/windows.
   m.control(b"U\0").unwrap();assert_eq!(m.decimal_calculator,DecimalCalculator::new());
   assert_eq!(m.calculator,desktop_calculator::Calculator::new());assert_eq!(m.frame.windows,original);
   assert_eq!(m.front(),1);assert!(!m.open_notes);
  }
 }

 #[test]fn fixed_point_checked_bounds_and_truncation_match_independent_wide_integer_reference(){
  let values=[i64::MIN,-LIMIT-1,-LIMIT,-123456789,-1001,-1000,-999,-1,0,1,997,1000,1001,123456789,LIMIT,LIMIT+1,i64::MAX];
  for a in values{for b in values{for op in [Operator::Add,Operator::Sub,Operator::Mul,Operator::Div]{
   use ArithmeticError::*;
   let expected=if a.unsigned_abs()>LIMIT as u64||b.unsigned_abs()>LIMIT as u64{Err(Overflow)}
   else if op==Operator::Div&&b==0{Err(DivideByZero)}
   else{
    let (a,b)=(i128::from(a),i128::from(b));
    let (n,d)=match op{Operator::Add=>(a+b,1),Operator::Sub=>(a-b,1),Operator::Mul=>(a*b,1000),Operator::Div=>(a*1000,b),_=>unreachable!()};
    let quotient=n/d;
    if quotient.abs()>i128::from(LIMIT){Err(Overflow)}else{Ok((quotient as i64,n%d!=0))}
   };
   assert_eq!(evaluate(a,op,b),expected,"{a} {op:?} {b}");
  }}}
 }
 #[test]fn formatted_decimal_values_roundtrip_every_representable_fraction_and_keep_typed_zeroes(){
  for whole in [0,1,42,999999]{for fractional in 0..1000i64{for negative in [false,true]{
   let magnitude=whole*SCALE+fractional;
   let units=if negative{-magnitude}else{magnitude};
   for places in [used_places(units),Some(3)]{
    let (bytes,n)=format_value(units,negative,places);
    let value=core::str::from_utf8(&bytes[..n]).unwrap();assert!(n<=11);
    let body=value.strip_prefix('-').unwrap_or(value);
    assert_eq!(value.starts_with('-'),negative);
    let (w,f)=body.split_once('.').unwrap_or((body,""));
    let abs=w.parse::<i64>().unwrap()*1000+if f.is_empty(){0}else{f.parse::<i64>().unwrap()*10i64.pow((3-f.len())as u32)};
    assert_eq!(abs,magnitude);
    assert_eq!(f.len(),usize::from(places.unwrap_or(0)));
   }
  }}}
  assert_eq!(format_value(0,true,Some(0)).0[..3],*b"-0.");
 }

 #[test]fn native_decimal_glyphs_fit_both_viewports_contrast_and_large_labels_without_clipping(){
  use super::super::{Manager,font,HIGH_CONTRAST,STRONG_FOCUS,SettingsPage};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   for k in b"s999999.999+0.001"{m.control(&[b'U',*k]).unwrap();}
   let before=m.decimal_calculator;
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();
   m.control(&[b'M',x1,x2,y1,y2,0]).unwrap();
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};
    let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=span);
    for dy in 0..if large{21}else{14}{
     let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");
     }
    }
   };
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for(access,ink)in[(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;
     let (top,second,status)=if large{(266,244,223)}else{(254,236,218)};
     check(&m,large,ink,42,top,76,b"FIRST");
     check(&m,large,ink,124,top,136,b"-999999.999");
     check(&m,large,ink,268,if large{second}else{top},80,b"ADD");
     check(&m,large,ink,124,second,136,b"0.001");
     check(&m,large,ink,42,status,232,b"PRESS EQUAL");
    }
   }
   assert_eq!(m.decimal_calculator,before);
   m.control(b"U=").unwrap();
   check(&m,true,0xffffff,124,244,136,b"-999999.998");
   check(&m,true,0xffffff,42,223,232,b"RESULT");
   click_native(&mut m,310,h-62);assert!(m.settings==Some(SettingsPage::Calculator));
   assert_eq!(text(m.decimal_calculator),b"-999999.998");
  }
 }

 #[test]fn decimal_history_records_only_success_and_preserves_unfinished_input_and_accuracy(){
  let mut c=DecimalCalculator::new();
  for keys in [b"1+2=".as_slice(),b"x7/3=",b"x0.1+0.2=",b"x2*3=",b"x5-1="]{type_keys(&mut c,keys);}
  assert_eq!(c.history.iter().flatten().count(),4);
  assert_eq!(c.record(0).unwrap().result,4000);
  assert!(c.record(3).unwrap().truncated);assert_eq!(c.record(3).unwrap().result,2333);
  let records=c.history;type_keys(&mut c,b"x9/0=");assert_eq!(c.history,records);
  assert!(!c.can_use(0));let busy=c;
  assert!(!c.use_result(0));assert!(!c.replay(0));assert_eq!(c,busy);
  type_keys(&mut c,b"x");assert_eq!(c.history,records);
  assert!(c.use_result(3));assert_eq!(text(c),b"2.333");assert_eq!(c.status,b"LOADED TRUNCATED");
  assert_eq!(c.history,records);
  assert!(c.replay(3));assert_eq!(c.first,Some((7000,Operator::Div)));assert_eq!(text(c),b"3");
  assert_eq!(c.history,records);type_keys(&mut c,b"=");assert!(c.record(0).unwrap().truncated);
  let mut same=c;same.history=[None;HISTORY];same.repeat=None;c.clear_history();assert_eq!(c,same);
  assert_eq!(text(c),b"2.333");assert!(!c.has_history());
 }

}
