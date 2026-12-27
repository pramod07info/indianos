//! Session-only, bounded native calculator. No input is dispatched to an app.
#[path="../shared/integer_calculator.rs"]
mod arithmetic;
use arithmetic::{Operator,ArithmeticError,calculate,decimal};
use super::{LauncherAction,LauncherChoice,SceneRow,SettingsPage};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Key{Digit(u8),Op(Operator),Sign,Delete,Clear,Equal}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Calculator {
 entry:i32,typed:bool,negative:bool,result:bool,invalid_entry:bool,
 first:Option<(i32,Operator)>,status:&'static [u8],
}
impl Calculator{
 pub(super) const fn new()->Self{Self{entry:0,typed:false,negative:false,result:false,invalid_entry:false,first:None,status:b"ENTER A NUMBER"}}
 fn reset_entry(&mut self){self.entry=0;self.typed=false;self.negative=false;self.result=false;self.invalid_entry=false;}
 pub(super) fn apply(&mut self,key:Key){
  // Reject the whole pending entry after an unrepresentable digit or sign;
  // never compute from an unnoticed truncated number.
  if self.invalid_entry&&!matches!(key,Key::Clear|Key::Delete){
   self.status=ArithmeticError::Overflow.label();return;
  }
  match key{
   Key::Clear=>*self=Self::new(),
   Key::Digit(d) if d<=9=>{
    if self.result{self.reset_entry();}
    let next=self.entry.checked_mul(10).and_then(|v|if self.negative{v.checked_sub(i32::from(d))}else{v.checked_add(i32::from(d))});
    if let Some(n)=next{self.entry=n;self.typed=true;self.status=if self.first.is_some(){b"PRESS EQUAL"}else{b"CHOOSE AN OPERATOR"};}
    else{self.invalid_entry=true;self.status=ArithmeticError::Overflow.label();}
   },
   Key::Digit(_)=>{},
   Key::Sign=>{
    if let Some(n)=self.entry.checked_neg(){self.entry=n;self.negative=!self.negative;self.result=false;self.status=if self.typed{if self.first.is_some(){b"PRESS EQUAL"}else{b"CHOOSE AN OPERATOR"}}else if self.first.is_some(){b"ENTER SECOND NUMBER"}else{b"ENTER A NUMBER"};}
    else{self.invalid_entry=true;self.status=ArithmeticError::Overflow.label();}
   },
   Key::Delete=>{
    if self.invalid_entry{
     // First Delete acknowledges the rejected character; the accepted prefix remains intact.
     self.invalid_entry=false;self.result=false;
     self.status=if self.first.is_some(){b"PRESS EQUAL"}else{b"CHOOSE AN OPERATOR"};
    }else if self.typed{self.entry/=10;self.result=false;self.status=if self.first.is_some(){b"PRESS EQUAL"}else{b"CHOOSE AN OPERATOR"};}
   },
   Key::Op(op)=>{
    if let Some((a,_))=self.first{
     if self.typed{self.status=b"PRESS EQUAL FIRST";}
     else{self.first=Some((a,op));self.status=b"ENTER SECOND NUMBER";}
    }else if self.typed{
     self.first=Some((self.entry,op));self.reset_entry();self.status=b"ENTER SECOND NUMBER";
    }else{self.status=b"ENTER A NUMBER";}
   },
   Key::Equal=>{
    match (self.first,self.typed){
     (Some((a,op)),true)=>match calculate(a,op,self.entry){
      Ok(n)=>{self.first=None;self.entry=n;self.typed=true;self.negative=n<0;self.result=true;self.status=b"RESULT";},
      Err(error)=>self.status=error.label(),
     },
     (Some(_),false)=>self.status=b"ENTER SECOND NUMBER",
     (None,_)=>self.status=b"CHOOSE AN OPERATOR",
    }
   },
  }
 }
 pub(super) fn draw(self,row:&mut SceneRow<'_>,h:i32,ink:u32){
  row.text(200,h-281,b"TAB ENTER",ink);
  row.text(42,h-254,b"FIRST",ink);
  if let Some((a,op))=self.first{
   let (number,n)=decimal(a);row.text(114,h-254,&number[..n],ink);
   row.text(260,h-254,op.label(),ink);
  }else{row.text(114,h-254,b"NONE",ink);}
  row.text(42,h-236,b"VALUE",ink);
  if self.typed{
   let (number,n)=decimal(self.entry);
   row.text(114,h-236,if self.entry==0&&self.negative{b"-0"}else{&number[..n]},ink);
  }else if self.negative{row.text(114,h-236,b"-0",ink);}
  else{row.text(114,h-236,b"0",ink);}
  row.text(42,h-218,self.status,ink);
 }
}
const fn key(x:i32,bottom:i32,action:Key,label:&'static [u8])->LauncherChoice{
 ((x,bottom,76,28),LauncherAction::Calculator(action),label,b"")
}
pub(super) const CHOICES:[LauncherChoice;20]=[
 key(32,200,Key::Digit(7),b"7"),key(112,200,Key::Digit(8),b"8"),key(192,200,Key::Digit(9),b"9"),key(272,200,Key::Op(Operator::Div),b"DIV"),
 key(32,169,Key::Digit(4),b"4"),key(112,169,Key::Digit(5),b"5"),key(192,169,Key::Digit(6),b"6"),key(272,169,Key::Op(Operator::Mul),b"MUL"),
 key(32,138,Key::Digit(1),b"1"),key(112,138,Key::Digit(2),b"2"),key(192,138,Key::Digit(3),b"3"),key(272,138,Key::Op(Operator::Sub),b"SUB"),
 key(32,107,Key::Digit(0),b"0"),key(112,107,Key::Sign,b"SIGN"),key(192,107,Key::Delete,b"DEL"),key(272,107,Key::Op(Operator::Add),b"ADD"),
 key(32,76,Key::Clear,b"CLR"),key(112,76,Key::Op(Operator::Rem),b"REM"),key(192,76,Key::Equal,b"EQ"),
 ((272,76,76,28),LauncherAction::Settings(SettingsPage::Home),b"BACK",b""),
];

#[cfg(test)]
mod tests{
 use super::*;
 fn digits(c:&mut Calculator,s:&[u8]){for &d in s{c.apply(Key::Digit(d-b'0'));}}
 #[test]fn explicit_equal_checks_arithmetic_and_preserves_recoverable_operands(){
  let mut c=Calculator::new();
  digits(&mut c,b"128");c.apply(Key::Op(Operator::Div));
  c.apply(Key::Digit(0));c.apply(Key::Equal);
  assert_eq!(c.status,b"DIVIDE BY ZERO");
  assert_eq!(c.first,Some((128,Operator::Div)));assert_eq!(c.entry,0);
  c.apply(Key::Delete);c.apply(Key::Digit(8));c.apply(Key::Equal);
  assert_eq!((c.entry,c.status,c.first),(16,b"RESULT".as_slice(),None));
  c.apply(Key::Op(Operator::Add));c.apply(Key::Digit(4));c.apply(Key::Equal);
  assert_eq!(c.entry,20);
  c.apply(Key::Digit(7));assert_eq!(c.entry,7);
  c.apply(Key::Op(Operator::Mul));digits(&mut c,b"8");c.apply(Key::Op(Operator::Sub));
  assert_eq!(c.status,b"PRESS EQUAL FIRST");assert_eq!(c.first,Some((7,Operator::Mul)));
  c.apply(Key::Equal);assert_eq!(c.entry,56);
 }
 #[test]fn sign_bounds_backspace_and_clear_never_wrap(){
  let mut c=Calculator::new();
  c.apply(Key::Sign);digits(&mut c,b"2147483648");assert_eq!(c.entry,i32::MIN);
  c.apply(Key::Sign);assert_eq!(c.status,b"NUMBER OUT OF RANGE");assert_eq!(c.entry,i32::MIN);
  c.apply(Key::Digit(9));assert_eq!(c.entry,i32::MIN);
  c.apply(Key::Op(Operator::Add));assert!(c.first.is_none());assert!(c.invalid_entry);
  c.apply(Key::Delete);assert_eq!(c.entry,i32::MIN);assert!(!c.invalid_entry);
  c.apply(Key::Delete);assert_eq!(c.entry,-214748364);
  c.apply(Key::Clear);assert_eq!(c,Calculator::new());
  digits(&mut c,b"2147483647");c.apply(Key::Op(Operator::Add));c.apply(Key::Digit(1));c.apply(Key::Equal);
  assert_eq!(c.status,b"NUMBER OUT OF RANGE");assert_eq!(c.first,Some((i32::MAX,Operator::Add)));
  c.apply(Key::Clear);c.apply(Key::Digit(5));c.apply(Key::Op(Operator::Sub));digits(&mut c,b"21474836479");
  let pending=c;assert!(pending.invalid_entry);
  c.apply(Key::Equal);assert_eq!(c,pending); // Never calculate a truncated second operand.
  c.apply(Key::Clear);c.apply(Key::Digit(5));c.apply(Key::Op(Operator::Sub));c.apply(Key::Digit(9));c.apply(Key::Equal);
  assert_eq!(c.entry,-4);
 }
}

#[cfg(test)]
mod routing_tests{
 use super::*;
 use super::super::{Manager,CommandTarget,font,HIGH_CONTRAST,STRONG_FOCUS};
 fn fixture(w:u16,h:u16)->Manager{
  let mut b=[0;64];b[..4].copy_from_slice(b"IWM1");b[4..8].copy_from_slice(&1u32.to_le_bytes());
  b[8..10].copy_from_slice(&w.to_le_bytes());b[10..12].copy_from_slice(&h.to_le_bytes());b[12]=1;
  for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
   for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{b[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}
   b[at+8]=1;
  }
  b[48..50].copy_from_slice(&(w-8).to_le_bytes());b[50..52].copy_from_slice(&(h/2).to_le_bytes());
  Manager::new(&b).unwrap()
 }
 fn pointer(m:&mut Manager,x:u16,y:u16,down:bool){
  let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
  m.control(&[b'M',a,b,c,d,u8::from(down)]).unwrap();
 }
 fn click(m:&mut Manager,x:u16,y:u16){pointer(m,x,y,true);pointer(m,x,y,false);}
 fn route(m:&mut Manager){
  m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
  for &key in b"commands"{m.control(&[b'Q',key]).unwrap();}
  m.control(b"K\n").unwrap();
  for &key in b"math"{m.control(&[b'Q',key]).unwrap();}
  assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::Calculator);
  m.control(b"K\n").unwrap();
  assert!(m.settings==Some(SettingsPage::Calculator));
 }
 #[test]fn calculator_route_and_physical_keypad_preserve_apps_and_reset_on_exit(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);
   let original=m.frame.windows;
   route(&mut m);
   for (x,y) in [(70,124),(150,124),(150,186),(310,186),(70,93),(230,62)]{click(&mut m,x,h-y);}
   assert_eq!(m.calculator.first,Some((128,Operator::Div)));
   assert_eq!(m.calculator.status,b"DIVIDE BY ZERO");
   for _ in 0..3{m.control(b"K\t").unwrap();}
   assert_eq!(m.launcher_focus,Some(1));
   m.control(b"K\n").unwrap();
   click(&mut m,230,h-62);
   assert_eq!(m.calculator.entry,16);assert_eq!(m.calculator.status,b"RESULT");
   assert_eq!(m.frame.windows,original);assert_eq!(m.front(),1);assert!(!m.open_notes);
   click(&mut m,310,h-62);
   assert!(m.settings==Some(SettingsPage::Home));
   assert_eq!(m.calculator,Calculator::new());
   m.control(b"Ka").unwrap();route(&mut m);
   assert_eq!(m.calculator,Calculator::new());
   click(&mut m,70,h-124);
   m.quarantine_pointer();assert_eq!(m.calculator,Calculator::new());
   m.control(b"Ka").unwrap();assert_eq!(m.frame.windows,original);
  }
 }
 #[test]fn calculator_exact_readouts_and_key_lane_fit_both_masks_and_contrast(){
  for (w,h,mask,contrast) in [(640,480,[0xff0000,0xff00,0xff],false),(1280,800,[0xff,0xff00,0xff0000],true)]{
   let mut m=fixture(w,h);route(&mut m);
   m.access=if contrast{HIGH_CONTRAST|STRONG_FOCUS}else{0};
   for (x,y) in [(70,124),(150,124),(150,186),(310,186),(70,93),(230,62)]{click(&mut m,x,h-y);}
   pointer(&mut m,w-8,h/2,false);
   let ink=if contrast{0xffffff}else{(mask[0]/255)*38|(mask[1]/255)*53|(mask[2]/255)*80};
   let fields:[(usize,u16,usize,&[u8]);4]=[(114,h-254,132,b"128"),(260,h-254,84,b"DIV"),
      (114,h-236,132,b"0"),(42,h-218,300,b"DIVIDE BY ZERO")];
   for (x,y,count,label) in fields{
    for dy in 0..14{
     let mut pixels=vec![0;usize::from(w)];
     m.render_row(y+dy as u16,&mut pixels,mask,|_,_,_|Some(())).unwrap();
     for dx in 0..count{
      let i=dx/12;let bit=dx%12;
      let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
      assert_eq!(pixels[x+dx]==ink,expected,"{w} {x} {dy} {dx}");
     }
    }
   }
   for &((x,y,width,rows),_,label,_) in &CHOICES{
    assert!(x>=32&&x+width<=348&&y<=200&&y-rows>=42&&label.len()*12<=(width-20) as usize);
   }
  }
 }
}
