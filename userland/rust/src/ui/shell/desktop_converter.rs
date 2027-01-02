//! Native bounded, session-only number converter. No clock or storage access.
#[path="../shared/numeric_converter.rs"]
mod numeric;
#[path="desktop_bit_range.rs"]
mod bit_range;
#[path="desktop_duration_math.rs"]
mod duration_math;
use duration_math::{DurationOperation,DurationError};
use super::{LauncherAction,LauncherChoice,SceneRow,SettingsPage};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Mode{Decimal,Hex,Time,Binary,Octal}
impl Mode{
 const fn base(self)->u32{match self{Self::Hex=>16,Self::Binary=>2,Self::Octal=>8,_=>10}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum BitOperation{Set,Clear,Flip}
impl BitOperation{
 fn apply(self,value:u32,index:u8)->u32{
  let mask=1u32<<index;
  match self{Self::Set=>value|mask,Self::Clear=>value&!mask,Self::Flip=>value^mask}
 }
 fn label(self)->&'static [u8]{match self{Self::Set=>b"SET BIT",Self::Clear=>b"CLEAR BIT",Self::Flip=>b"FLIP BIT"}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct BitChange{before:u32,after:u32,index:u8,undone:bool,extracted:bool}
impl BitChange{
 fn target(self,current:u32)->Option<u32>{
  let (source,target)=if self.undone{(self.before,self.after)}else{(self.after,self.before)};
  (current==source).then_some(target)
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum BitEdit{Choose,Preview(BitOperation),Recover}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum DurationMath{Choose,Edit(DurationOperation),Review(DurationOperation)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Key{Digit(u8),Mode(Mode),Delete,Clear,BitReview,TimeReview,RadixReview,BackReview,ByteReview,BackBytes,WordReview,WordBack,WordSigned,SwapReview,SwapBack,BitInspect,BitStep(bool),BitEdge(bool),BitBack,BitOps,BitOpsBack,BitEdit,BitEditBack,BitChoose(BitOperation),BitRecover,BitApply,BitCancel,BitRange,RangeBack,RangeEndpoint(bool),RangeMove(bool,bool),RangeExtract,RangeCancel,RangeApply,ToCalculator,ComposeDuration,DurationPart(u8),DurationApply,DurationCancel,DurationZero,DurationRestore,DurationUndo,DurationRedo,MathOpen,MathClose,MathChoose(DurationOperation),MathToggle,MathReview,MathBack,MathEditCancel,MathApply}
impl Key{
 pub(super) fn physical(byte:u8)->Option<Self>{Some(match byte{
  b'0'..=b'9'=>Self::Digit(byte-b'0'),
  b'A'..=b'F'=>Self::Digit(byte-b'A'+10),
  b'b'..=b'f'=>Self::Digit(byte-b'a'+10),
  b'n'=>Self::Mode(Mode::Decimal),b'h'=>Self::Mode(Mode::Hex),
  b't'=>Self::Mode(Mode::Time),b'i'=>Self::Mode(Mode::Binary),b'x'=>Self::Clear,8|127=>Self::Delete,
  _=>return None,
 })}
}

/// A reverse duration conversion is a private candidate until Apply.
/// It never changes the current converter input on typing or Cancel.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct DurationDraft{parts:[u32;4],field:u8,rejected:bool}
impl DurationDraft{
 fn from_seconds(value:u32)->Self{
  Self{parts:[value/86400,value/3600%24,value/60%60,value%60],field:0,rejected:false}
 }
 fn total(self)->Option<u32>{
  self.parts[0].checked_mul(86400)?.checked_add(self.parts[1]*3600)?
   .checked_add(self.parts[2]*60)?.checked_add(self.parts[3])
 }
 fn valid_part(field:u8,value:u32)->bool{value<=match field{0=>u32::MAX/86400,1=>23,2|3=>59,_=>return false}}
 fn enabled(self,key:Key)->bool{match key{
  Key::Digit(d)=>!self.rejected&&d<10,
  Key::DurationPart(i)=>!self.rejected&&i<4,
  Key::Delete|Key::Clear=>self.rejected||self.parts[usize::from(self.field)]!=0,
  Key::DurationApply=>!self.rejected&&self.total().is_some(),
  Key::DurationCancel=>true,
  _=>false,
 }}
 fn apply(&mut self,key:Key){
  if !self.enabled(key){return;}
  let field=usize::from(self.field);
  match key{
   Key::Digit(d)=>match numeric::append(self.parts[field],10,d).filter(|&v|Self::valid_part(self.field,v)){
    Some(value)=>self.parts[field]=value,None=>self.rejected=true,
   },
   Key::DurationPart(i)=>self.field=i,
   Key::Delete=>if self.rejected{self.rejected=false;}else{self.parts[field]/=10;},
   Key::Clear=>{self.parts[field]=0;self.rejected=false;},
   _=>{},
  }
 }
 fn draw(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  if !(h-254..h-if large{187}else{204}).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let mut digits=[0;10];let middle=if large{231}else{236};let bottom=if large{208}else{218};
  for (x,y,label,part,width) in [(42,254,b"D".as_slice(),0,108),(174,254,b"H",1,144),(42,middle,b"M",2,108),(174,middle,b"S",3,144)]{
   fitted_label(row,x,h-y,24,label,large,ink);
   let n=numeric::put_decimal(&mut digits,self.parts[part]);fitted_label(row,x+24,h-y,width,&digits[..n],large,ink);
  }
  if self.rejected{fitted_label(row,42,h-bottom,306,b"FIX FIELD DEL OR CLR",large,ink);}
  else if let Some(total)=self.total(){
   fitted_label(row,42,h-bottom,96,b"TOTAL S",large,ink);
   let n=numeric::put_decimal(&mut digits,total);fitted_label(row,138,h-bottom,204,&digits[..n],large,ink);
  }else{fitted_label(row,42,h-bottom,306,b"TOTAL OUT OF RANGE",large,ink);}
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Converter{mode:Mode,value:u32,entered:bool,invalid:bool,review:bool,bytes:bool,words:bool,signed_words:bool,swapped:bool,bit:Option<u8>,bit_ops:bool,locked_word:bool,bit_edit:Option<BitEdit>,bit_change:Option<BitChange>,range:Option<bit_range::BitRange>,range_review:bool,draft:Option<DurationDraft>,math:Option<DurationMath>,duration_undo:Option<(u32,bool)>,duration_redo:Option<(u32,bool)>}
impl Converter{
 pub(super) const fn new()->Self{Self{mode:Mode::Decimal,value:0,entered:false,invalid:false,review:false,bytes:false,words:false,signed_words:false,swapped:false,bit:None,bit_ops:false,locked_word:false,bit_edit:None,bit_change:None,range:None,range_review:false,draft:None,math:None,duration_undo:None,duration_redo:None}}
 pub(super) const fn seeded(value:u32)->Self{Self{mode:Mode::Decimal,value,entered:true,invalid:false,review:false,bytes:false,words:false,signed_words:false,swapped:false,bit:None,bit_ops:false,locked_word:false,bit_edit:None,bit_change:None,range:None,range_review:false,draft:None,math:None,duration_undo:None,duration_redo:None}}
 pub(super) const fn seeded_bit_review(value:u32)->Self{Self{mode:Mode::Binary,value,entered:true,invalid:false,review:true,bytes:false,words:false,signed_words:false,swapped:false,bit:None,bit_ops:false,locked_word:true,bit_edit:None,bit_change:None,range:None,range_review:false,draft:None,math:None,duration_undo:None,duration_redo:None}}
 pub(super) fn mode(self)->Mode{self.mode}
 pub(super) fn transfer_value(self)->Option<u32>{
  (self.review&&!self.bytes&&self.math.is_none()&&!self.locked_word&&self.entered&&!self.invalid&&self.value<=i32::MAX as u32).then_some(self.value)
 }
 fn transfer_status(self,available:bool)->&'static [u8]{
  if !self.entered{b"ENTER VALUE FIRST"}
  else if self.value>i32::MAX as u32{b"VALUE TOO LARGE"}
  else if !available{b"CALCULATOR BUSY"}
  else{b"TRANSFER READY"}
 }
 pub(super) fn review_entry(self)->usize{if self.mode==Mode::Hex{HEX_REVIEW_ENTRY}else{REVIEW_ENTRY}}
 pub(super) fn duration_field(self)->Option<u8>{self.draft.map(|d|d.field)}
 pub(super) fn range_high(self)->Option<bool>{self.range.map(|r|r.high_active())}
 pub(super) fn range_entry(self)->usize{if self.locked_word{1}else{2}}
 fn bit_candidate(self)->Option<(u8,u32,&'static [u8])>{
  if self.locked_word||self.invalid||!self.entered{return None;}
  match self.bit_edit?{
   BitEdit::Preview(operation)=>{let index=self.bit?;Some((index,operation.apply(self.value,index),operation.label()))},
   BitEdit::Recover=>{let change=self.bit_change?;Some((change.index,change.target(self.value)?,if change.extracted{if change.undone{b"REDO EXTRACT"}else{b"UNDO EXTRACT"}}else if change.undone{b"REDO BIT EDIT"}else{b"UNDO BIT EDIT"}))},
   BitEdit::Choose=>None,
  }
 }
 fn math_result(self,operation:DurationOperation)->Option<Result<u32,DurationError>>{
  let draft=self.draft?;if draft.rejected{return None;}
  Some(operation.checked(self.value,draft.total()?))
 }
 pub(super) fn choices(self,large:bool)->&'static [LauncherChoice]{
  if let Some(math)=self.math{return match math{
   DurationMath::Choose=>if large{&MATH_CHOOSE_LARGE}else{&MATH_CHOOSE},
   DurationMath::Edit(_)=>if large{&MATH_EDIT_LARGE}else{&MATH_EDIT},
   DurationMath::Review(_)=>if large{&MATH_CONFIRM_LARGE}else{&MATH_CONFIRM},
  };}
  if self.draft.is_some(){if large{&DURATION_LARGE_CHOICES}else{&DURATION_CHOICES}}
  else if self.range.is_some(){
   if self.range_review{if large{&RANGE_CONFIRM_LARGE}else{&RANGE_CONFIRM_CHOICES}}
   else if self.locked_word{if large{&BIT_RANGE_LARGE}else{&BIT_RANGE_CHOICES}}
   else if large{&RANGE_EDIT_LARGE}else{&RANGE_EDIT_CHOICES}
  }
  else if let Some(edit)=self.bit_edit{if edit==BitEdit::Choose{if large{&BIT_EDIT_LARGE}else{&BIT_EDIT_CHOICES}}else if large{&BIT_CONFIRM_LARGE}else{&BIT_CONFIRM_CHOICES}}
  else if self.bit_ops{if self.locked_word{if large{&BIT_OPS_LARGE}else{&BIT_OPS_CHOICES}}else if large{&BIT_EDIT_ENTRY_LARGE}else{&BIT_EDIT_ENTRY}}
  else if self.bit.is_some(){if large{&BIT_INSPECT_LARGE}else{&BIT_INSPECT_CHOICES}}
  else if self.swapped{if large{&SWAP_LARGE}else{&SWAP_CHOICES}}
  else if self.words{match (large,self.signed_words){(true,true)=>&WORDS_SIGNED_LARGE,(true,false)=>&WORDS_LARGE_CHOICES,(false,true)=>&WORDS_SIGNED,(false,false)=>&WORDS_CHOICES}}
  else if self.bytes{if large{&BYTES_LARGE_CHOICES}else{&BYTES_CHOICES}}
  else if self.review&&self.mode!=Mode::Time{if large{&NUMERIC_REVIEW_LARGE_CHOICES}else{&NUMERIC_REVIEW_CHOICES}}
  else if self.review{if large{&TIME_REVIEW_LARGE}else{&TIME_REVIEW}}
  else if self.mode==Mode::Binary{if large{&BINARY_PRIMARY_LARGE}else{&BINARY_CHOICES}}
  else if self.mode==Mode::Time&&self.duration_undo.is_none()&&self.duration_redo.is_some(){if large{&TIME_REDO_PRIMARY_LARGE}else{&TIME_REDO_CHOICES}}
  else if self.mode==Mode::Time{if large{&TIME_PRIMARY_LARGE}else{&TIME_CHOICES}}
  else if matches!(self.mode,Mode::Decimal|Mode::Octal){if large{&DECIMAL_PRIMARY_LARGE}else{&DECIMAL_CHOICES}}
  else if !self.invalid{if large{&HEX_PRIMARY_LARGE}else{&HEX_CHOICES}}
  else{if large{&REJECTED_HEX_PRIMARY_LARGE}else{&CHOICES}}
 }
 pub(super) fn enabled(self,key:Key)->bool{
  if let Some(math)=self.math{return match math{
   DurationMath::Choose=>matches!(key,Key::MathClose|Key::MathChoose(_)),
   DurationMath::Edit(_)=>if let Some(draft)=self.draft{
    match key{
     Key::MathEditCancel=>true,Key::MathToggle=>!draft.rejected,
     Key::MathReview=>!draft.rejected&&draft.total().is_some(),
     Key::DurationZero=>draft.parts!=[0;4]||draft.rejected,
     Key::DurationApply|Key::DurationCancel|Key::DurationRestore=>false,
     _=>draft.enabled(key),
    }
   }else{false},
   DurationMath::Review(op)=>key==Key::MathBack||key==Key::MathApply&&self.math_result(op).is_some_and(|r|r.is_ok_and(|value|value!=self.value)),
  };}
  if let Some(draft)=self.draft{return match key{
   Key::DurationZero=>draft.parts!=[0;4]||draft.rejected,
   Key::DurationRestore=>draft.parts!=DurationDraft::from_seconds(self.value).parts||draft.rejected,
   _=>draft.enabled(key),
  };}
  if let Some(range)=self.range{
   let extract=!self.locked_word&&self.entered&&!self.invalid&&range.inspect(self.value).unsigned!=self.value;
   return if self.range_review{key==Key::RangeCancel||key==Key::RangeApply&&extract}
    else{match key{Key::RangeBack|Key::RangeEndpoint(_)=>true,Key::RangeMove(up,_)=>range.can_move(up),Key::RangeExtract=>extract,_=>false}};
  }
  if let Some(edit)=self.bit_edit{
   return if edit==BitEdit::Choose{match key{
    Key::BitEditBack=>true,Key::BitChoose(op)=>self.bit.is_some_and(|index|op.apply(self.value,index)!=self.value),
    Key::BitRecover=>self.bit_change.is_some_and(|change|change.target(self.value).is_some()),_=>false,
   }}else{key==Key::BitCancel||key==Key::BitApply&&self.bit_candidate().is_some_and(|(_,value,_)|value!=self.value)};
  }
  if self.bit_ops{return matches!(key,Key::BitOpsBack|Key::BitRange)||key==Key::BitEdit&&!self.locked_word;}
  if let Some(index)=self.bit{return match key{Key::BitBack|Key::BitOps=>true,Key::BitStep(true)|Key::BitEdge(false)=>index>0,Key::BitStep(false)|Key::BitEdge(true)=>index<31,_=>false};}
  if self.swapped{return key==Key::SwapBack;}
  if self.words{return matches!(key,Key::WordBack|Key::WordSigned);}
  if self.bytes{return matches!(key,Key::BackBytes|Key::BitInspect|Key::WordReview|Key::SwapReview);}
  if self.review{return key==Key::BackReview||key==Key::ToCalculator&&self.transfer_value().is_some()
    ||key==Key::MathOpen&&self.mode==Mode::Time&&self.entered&&!self.invalid&&!self.locked_word
    ||key==Key::ByteReview&&self.mode!=Mode::Time&&self.entered&&!self.invalid;}
  if self.locked_word{return false;}
  match key{
   Key::Digit(d)=>!self.invalid&&u32::from(d)<self.mode.base(),
   Key::Mode(_)=>!self.invalid,
   Key::Delete=>self.entered||self.invalid,
   Key::Clear=>self.entered||self.invalid,
   Key::BitReview=>self.mode==Mode::Binary&&!self.invalid,
   Key::TimeReview=>self.mode==Mode::Time&&!self.invalid,
   Key::RadixReview=>matches!(self.mode,Mode::Decimal|Mode::Hex|Mode::Octal)&&!self.invalid,
   Key::ComposeDuration=>self.mode==Mode::Time&&!self.invalid,
   Key::DurationUndo=>self.mode==Mode::Time&&!self.invalid&&self.duration_undo.is_some(),
   Key::DurationRedo=>self.mode==Mode::Time&&!self.invalid&&self.duration_redo.is_some(),
   Key::BackReview|Key::ByteReview|Key::BackBytes|Key::WordReview|Key::WordBack|Key::WordSigned|Key::SwapReview|Key::SwapBack|Key::BitInspect|Key::BitStep(_)|Key::BitEdge(_)|Key::BitBack|Key::BitOps|Key::BitOpsBack|Key::BitEdit|Key::BitEditBack|Key::BitChoose(_)|Key::BitRecover|Key::BitApply|Key::BitCancel|Key::BitRange|Key::RangeBack|Key::RangeEndpoint(_)|Key::RangeMove(..)|Key::RangeExtract|Key::RangeCancel|Key::RangeApply|Key::ToCalculator|Key::DurationPart(_)|Key::DurationApply|Key::DurationCancel|Key::DurationZero|Key::DurationRestore|Key::MathOpen|Key::MathClose|Key::MathChoose(_)|Key::MathToggle|Key::MathReview|Key::MathBack|Key::MathEditCancel|Key::MathApply=>false,
  }
 }
 pub(super) fn apply(&mut self,key:Key){
  if !self.enabled(key){return;}
  if let Some(math)=self.math{
   match (math,key){
    (DurationMath::Choose,Key::MathClose)=>self.math=None,
    (DurationMath::Choose,Key::MathChoose(op))=>{self.math=Some(DurationMath::Edit(op));self.draft=Some(DurationDraft::from_seconds(0));},
    (DurationMath::Edit(_),Key::MathEditCancel)=>{self.math=None;self.draft=None;},
    (DurationMath::Edit(op),Key::MathToggle)=>self.math=Some(DurationMath::Edit(match op{DurationOperation::Add=>DurationOperation::Subtract,DurationOperation::Subtract=>DurationOperation::Add})),
    (DurationMath::Edit(op),Key::MathReview)=>self.math=Some(DurationMath::Review(op)),
    (DurationMath::Edit(_),Key::DurationZero)=>if let Some(draft)=self.draft.as_mut(){draft.parts=[0;4];draft.rejected=false;},
    (DurationMath::Edit(_),key)=>if let Some(draft)=self.draft.as_mut(){draft.apply(key);},
    (DurationMath::Review(op),Key::MathBack)=>self.math=Some(DurationMath::Edit(op)),
    (DurationMath::Review(op),Key::MathApply)=>if let Some(Ok(value))=self.math_result(op){
     self.duration_undo=Some((self.value,self.entered));self.duration_redo=None;self.bit_change=None;
     self.value=value;self.entered=true;self.math=None;self.draft=None;self.review=false;
    },
    _=>{}
   }
   return;
  }
  if let Some(mut draft)=self.draft{
   match key{
    Key::DurationApply=>{if let Some(total)=draft.total(){
     if (total,true)!=(self.value,self.entered){self.duration_undo=Some((self.value,self.entered));self.duration_redo=None;self.bit_change=None;}
     self.value=total;self.entered=true;self.draft=None;
    }},
    Key::DurationCancel=>self.draft=None,
    Key::DurationZero=>{draft.parts=[0;4];draft.rejected=false;self.draft=Some(draft);},
    Key::DurationRestore=>{draft.parts=DurationDraft::from_seconds(self.value).parts;draft.rejected=false;self.draft=Some(draft);},
    _=>{draft.apply(key);self.draft=Some(draft);}
   }
   return;
  }
  match key{
   Key::Digit(d)=>{self.duration_undo=None;self.duration_redo=None;self.bit_change=None;
    if let Some(value)=numeric::append(self.value,self.mode.base(),d){self.value=value;self.entered=true;}
    else{self.invalid=true;}
   },
   Key::Mode(mode)=>self.mode=mode, // Preserve the same exact numeric value.
   Key::Delete=>{self.duration_undo=None;self.duration_redo=None;self.bit_change=None;if self.invalid{self.invalid=false;}else{self.value/=self.mode.base();}},
   Key::Clear=>{self.duration_undo=None;self.duration_redo=None;self.bit_change=None;self.value=0;self.entered=false;self.invalid=false;},
   Key::BitReview|Key::TimeReview|Key::RadixReview=>self.review=true,
   Key::BackReview=>self.review=false,
   Key::ByteReview=>self.bytes=true,
   Key::BackBytes=>self.bytes=false,
   Key::WordReview=>self.words=true,
   Key::WordBack=>{self.words=false;self.signed_words=false;},
   Key::WordSigned=>self.signed_words=!self.signed_words,
   Key::SwapReview=>self.swapped=true,
   Key::SwapBack=>self.swapped=false,
   Key::BitInspect=>self.bit=Some(0),
   Key::BitStep(back)=>if let Some(index)=self.bit{self.bit=Some(if back{index-1}else{index+1});},
   Key::BitEdge(high)=>self.bit=Some(if high{31}else{0}),
   Key::BitBack=>self.bit=None,
   Key::BitOps=>self.bit_ops=true,
   Key::BitOpsBack=>self.bit_ops=false,
   Key::BitRange=>self.range=self.bit.and_then(bit_range::BitRange::at),
   Key::RangeBack=>{self.range=None;self.range_review=false;},
   Key::RangeExtract=>self.range_review=true,
   Key::RangeCancel=>self.range_review=false,
   Key::RangeApply=>if let Some(range)=self.range{
    let index=self.bit.unwrap_or(range.endpoints().0);let value=range.inspect(self.value).unsigned;
    self.bit_change=Some(BitChange{before:self.value,after:value,index,undone:false,extracted:true});
    self.value=value;self.bit=Some(index);self.range=None;self.range_review=false;self.bit_edit=Some(BitEdit::Choose);
    self.duration_undo=None;self.duration_redo=None;
   },
   Key::RangeEndpoint(high)=>if let Some(range)=self.range.as_mut(){range.choose(high);},
   Key::RangeMove(up,edge)=>if let Some(range)=self.range.as_mut(){range.move_by(up,edge);},
   Key::BitEdit=>self.bit_edit=Some(BitEdit::Choose),
   Key::BitEditBack=>self.bit_edit=None,
   Key::BitChoose(op)=>self.bit_edit=Some(BitEdit::Preview(op)),
   Key::BitRecover=>self.bit_edit=Some(BitEdit::Recover),
   Key::BitCancel=>self.bit_edit=Some(BitEdit::Choose),
   Key::BitApply=>if let Some((index,value,_))=self.bit_candidate(){
    if self.bit_edit==Some(BitEdit::Recover){
     if let Some(change)=self.bit_change.as_mut(){change.undone=!change.undone;}
    }else{self.bit_change=Some(BitChange{before:self.value,after:value,index,undone:false,extracted:false});}
    self.value=value;self.bit=Some(index);self.duration_undo=None;self.duration_redo=None;
    self.bit_edit=Some(BitEdit::Choose);
   },
   Key::ToCalculator=>{}, // Manager owns explicit, checked handoff.
   Key::ComposeDuration=>self.draft=Some(DurationDraft::from_seconds(self.value)),
   Key::MathOpen=>self.math=Some(DurationMath::Choose),
   Key::DurationUndo=>if let Some((previous,entered))=self.duration_undo.take(){self.duration_redo=Some((self.value,self.entered));self.value=previous;self.entered=entered;self.bit_change=None;},
   Key::DurationRedo=>if let Some((next,entered))=self.duration_redo.take(){self.duration_undo=Some((self.value,self.entered));self.value=next;self.entered=entered;self.bit_change=None;},
   Key::DurationPart(_)|Key::DurationApply|Key::DurationCancel|Key::DurationZero|Key::DurationRestore|Key::MathClose|Key::MathChoose(_)|Key::MathToggle|Key::MathReview|Key::MathBack|Key::MathEditCancel|Key::MathApply=>{},
  }
 }
 fn draw_math(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool,math:DurationMath){
  use super::dock_quick::fitted_label;
  if let DurationMath::Edit(op)=math{
   row.text(162,h-281,match op{DurationOperation::Add=>b"ADD",DurationOperation::Subtract=>b"SUB"},ink);
   if let Some(draft)=self.draft{draft.draw(row,h,ink,large);}
   return;
  }
  if !(h-254..h-118).contains(&row.y){return;}
  let mut show=|x,off,width,text:&[u8]|fitted_label(row,x,h-off,width,text,large,ink);
  let mut digits=[0;10];
  match math{
   DurationMath::Choose=>{
    show(42,254,300,b"DURATION MATH");show(42,231,300,b"BASE SECONDS");
    let n=numeric::put_decimal(&mut digits,self.value);show(42,208,300,&digits[..n]);
    show(42,185,300,b"ADD OR SUBTRACT");show(42,162,300,b"NO CLOCK READ");
   }
   DurationMath::Review(op)=>{
    show(42,254,300,match op{DurationOperation::Add=>b"REVIEW ADD",DurationOperation::Subtract=>b"REVIEW SUB"});
    let result=self.math_result(op);
    for (off,label,value) in [(231,b"BASE S".as_slice(),Some(self.value)),(208,b"OFFSET S",self.draft.and_then(DurationDraft::total)),
                             (185,b"PROPOSED S",result.and_then(Result::ok))]{
     show(42,off,132,label);
     if let Some(value)=value{let n=numeric::put_decimal(&mut digits,value);show(174,off,168,&digits[..n]);}
     else{show(174,off,168,b"NONE");}
    }
    show(42,162,300,match result{
     Some(Ok(value)) if value==self.value=>b"NO CHANGE",
     Some(Ok(_))=>b"READY TO APPLY",Some(Err(DurationError::Overflow))=>b"TOTAL OUT OF RANGE",
     Some(Err(DurationError::BelowZero))=>b"NEGATIVE RESULT",None=>b"FIX OFFSET"
    });
    show(42,139,300,b"NO CLOCK READ");
   }
   DurationMath::Edit(_)=>{}
  }
 }
 pub(super) fn draw(self,row:&mut SceneRow<'_>,h:i32,ink:u32,history_copy:bool,large:bool,calculator_available:bool){
  if let Some(math)=self.math{self.draw_math(row,h,ink,large,math);return;}
  if let Some(draft)=self.draft{draft.draw(row,h,ink,large);return;}
  if let Some(range)=self.range{
   if !(h-254..h-141).contains(&row.y){return;}
   use super::dock_quick::fitted_label;
   let mut show=|x,off,width,text:&[u8]|fitted_label(row,x,h-off,width,text,large,ink);
   let (low,high)=range.endpoints();let field=range.inspect(self.value);
   if self.range_review{
    show(42,254,306,b"REVIEW EXTRACT");
    show(42,231,306,b"CURRENT HEX");
    let (current,n)=numeric::hexadecimal(self.value);show(42,208,306,&current[..n]);
    show(42,185,306,b"PROPOSED HEX");
    let (proposed,n)=numeric::hexadecimal(field.unsigned);show(42,162,306,&proposed[..n]);
    return;
   }
   show(42,254,306,b"BIT RANGE REVIEW");
   let mut endpoints=*b"LOW 00 HIGH 00 WIDTH 00";
   for (at,value) in [(4,low),(12,high),(21,field.width)]{
    endpoints[at]=b'0'+value/10;endpoints[at+1]=b'0'+value%10;
   }
   show(42,231,306,&endpoints);
   for (off,label) in [(208,b"MASK HEX".as_slice()),(185,b"U DEC"),(162,b"S DEC")]{show(42,off,96,label);}
   let (hex,n)=numeric::hexadecimal(field.mask);show(138,208,204,&hex[..n]);
   let mut digits=[0;11];let n=numeric::put_decimal(&mut digits,field.unsigned);show(138,185,204,&digits[..n]);
   let start=usize::from(field.signed<0);if start!=0{digits[0]=b'-';}
   let n=start+numeric::put_decimal(&mut digits[start..],field.signed.unsigned_abs());show(138,162,204,&digits[..n]);
   return;
  }
  if let Some(edit)=self.bit_edit{
   use super::dock_quick::fitted_label;
   let mut show=|off,text:&[u8]|fitted_label(row,42,h-off,306,text,large,ink);
   let (current,n)=numeric::hexadecimal(self.value);
   if edit==BitEdit::Choose{
    show(254,b"EDIT LOCAL BIT");
    let mut title=*b"BIT POSITION 00";let index=self.bit.unwrap_or(0);
    title[13]=b'0'+index/10;title[14]=b'0'+index%10;show(231,&title);
    show(208,b"CURRENT HEX");show(185,&current[..n]);
   }else if let Some((index,value,label))=self.bit_candidate(){
    show(254,b"REVIEW BIT EDIT");show(231,label);
    let mut bit=*b"BIT 00 CURRENT HEX";bit[4]=b'0'+index/10;bit[5]=b'0'+index%10;
    if edit==BitEdit::Recover&&self.bit_change.is_some_and(|change|change.extracted){show(208,b"FIELD CURRENT HEX");}else{show(208,&bit);}
    show(185,&current[..n]);show(162,b"PROPOSED HEX");
    let (hex,n)=numeric::hexadecimal(value);show(139,&hex[..n]);
   }
   return;
  }
  if let Some(index)=self.bit{
   use super::dock_quick::fitted_label;
   let mask=1u32<<index;
   if self.bit_ops{
    for (offset,label,value) in [(254,b"SET BIT HEX".as_slice(),self.value|mask),
       (202,b"CLEAR BIT HEX",self.value&!mask),(150,b"FLIP BIT HEX",self.value^mask)]{
     let (hex,n)=numeric::hexadecimal(value);
     fitted_label(row,42,h-offset,306,label,large,ink);
     fitted_label(row,42,h-offset+23,306,&hex[..n],large,ink);
    }
    return;
   }
   let mut digits=[0;10];let n=numeric::put_decimal(&mut digits,u32::from(index));
   let (hex,hex_n)=numeric::hexadecimal(mask);
   for (offset,label,value) in [(254,b"BIT POSITION".as_slice(),&digits[..n]),
      (202,b"BIT VALUE",if self.value&mask==0{b"0".as_slice()}else{b"1"}),
      (150,b"MASK HEX",&hex[..hex_n])]{
    fitted_label(row,42,h-offset,306,label,large,ink);
    fitted_label(row,42,h-offset+23,306,value,large,ink);
   }
   return;
  }
  if self.swapped{
   use super::dock_quick::fitted_label;
   fitted_label(row,42,h-254,306,b"SWAP PREVIEW ONLY",large,ink);
   for (offset,label,value) in [(230,b"REVERSE BYTES".as_slice(),self.value.swap_bytes()),(158,b"EXCHANGE WORDS",self.value.rotate_left(16))]{
    fitted_label(row,42,h-offset,306,label,large,ink);
    let mut digits=[0;10];let n=numeric::put_decimal(&mut digits,value);
    fitted_label(row,42,h-offset+24,96,b"DEC",large,ink);
    fitted_label(row,138,h-offset+24,204,&digits[..n],large,ink);
    let (hex,n)=numeric::hexadecimal(value);
    fitted_label(row,42,h-offset+48,96,b"HEX",large,ink);
    fitted_label(row,138,h-offset+48,204,&hex[..n],large,ink);
   }
   return;
  }
  if self.words{
   use super::dock_quick::fitted_label;
   let mut digits=[0;10];
   fitted_label(row,42,h-254,306,if self.signed_words{b"SIGNED WORD HALVES"}else{b"16 BIT WORD HALVES"},large,ink);
   for (offset,label,value) in [(230,b"HIGH WORD".as_slice(),self.value>>16),(158,b"LOW WORD",self.value&0xffff)]{
    fitted_label(row,42,h-offset,306,label,large,ink);
    let signed=value as u16 as i16;
    let start=usize::from(self.signed_words&&signed<0);
    if start!=0{digits[0]=b'-';}
    let magnitude=if self.signed_words{u32::from(signed.unsigned_abs())}else{value};
    let n=start+numeric::put_decimal(&mut digits[start..],magnitude);
    fitted_label(row,42,h-offset+24,96,if self.signed_words{b"S DEC"}else{b"DEC"},large,ink);
    fitted_label(row,138,h-offset+24,204,&digits[..n],large,ink);
    let (hex,n)=numeric::hexadecimal(value);
    fitted_label(row,42,h-offset+48,96,b"HEX",large,ink);
    fitted_label(row,138,h-offset+48,204,&hex[..n],large,ink);
   }
   return;
  }
  if self.bytes{
   use super::dock_quick::fitted_label;
   let be=byte_labels(self.value.to_be_bytes());
   let le=byte_labels(self.value.to_le_bytes());
   for (offset,label) in [(254,b"BYTE ORDER VIEW".as_slice()),(230,b"BIG ENDIAN"),(202,&be),
       (174,b"LITTLE ENDIAN"),(146,&le),(118,b"NO MEMORY READ")]{
    fitted_label(row,42,h-offset,306,label,large,ink);
   }
   return;
  }
  if self.review{
   if !(h-254..h-if large{73}else{77}).contains(&row.y){return;}
   // Keep the same exact value and all five fields; large mode only
   // expands the rendered labels and moves the two explicit actions.
   use super::dock_quick::fitted_label;
   let offsets=if large{[230,202,174,146,118]}else{[226,198,170,142,114]};
   let mut show=|x,off,width,text:&[u8]|fitted_label(row,x,h-off,width,text,large,ink);
   show(42,if large{94}else{91},300,self.transfer_status(calculator_available));
   if matches!(self.mode,Mode::Decimal|Mode::Hex|Mode::Octal){
    show(42,254,300,b"ALL RADICES");
    let mut digits=[0;10];let n=numeric::put_decimal(&mut digits,self.value);
    let (hex,hex_n)=numeric::hexadecimal(self.value);
    let (oct,oct_n)=numeric::octal(self.value);
    let bits=numeric::binary(self.value);
    for (offset,(label,value)) in offsets.into_iter().zip([
     (b"DEC".as_slice(),&digits[..n]),(b"HEX",&hex[..hex_n]),
     (b"OCT",&oct[..oct_n]),(b"BIN HI",&bits[..16]),(b"BIN LO",&bits[16..]),
    ]){
     show(42,offset,96,label);show(138,offset,204,value);
    }
   }else if self.mode==Mode::Time{
    show(42,254,300,b"DURATION REVIEW");
    let days=self.value/86400;let rest=self.value%86400;
    for (offset,(label,value)) in offsets.into_iter().zip([
     (b"TOTAL S".as_slice(),self.value),(b"DAYS",days),(b"HOURS",rest/3600),
     (b"MINUTES",rest/60%60),(b"SECONDS",rest%60),
    ]){
     show(42,offset,108,label);
     let mut digits=[0;10];let n=numeric::put_decimal(&mut digits,value);
     show(150,offset,192,&digits[..n]);
    }
   }else{
    show(42,254,300,b"32 BIT READ ONLY");
    for (offset,label) in offsets.into_iter().zip([b"UNSIGNED".as_slice(),b"SIGNED",b"HEX",b"ONES",b"ZEROS"]){
     show(42,offset,108,label);
    }
    let mut digits=[0;11];
    let n=numeric::put_decimal(&mut digits,self.value);show(150,offsets[0],192,&digits[..n]);
    let signed=self.value as i32;let start=usize::from(signed<0);
    if start!=0{digits[0]=b'-';}
    let n=start+numeric::put_decimal(&mut digits[start..],signed.unsigned_abs());
    show(150,offsets[1],192,&digits[..n]);
    let (hex,n)=numeric::hexadecimal(self.value);show(150,offsets[2],192,&hex[..n]);
    let n=numeric::put_decimal(&mut digits,self.value.count_ones());show(150,offsets[3],192,&digits[..n]);
    let n=numeric::put_decimal(&mut digits,self.value.count_zeros());show(150,offsets[4],192,&digits[..n]);
   }
   return;
  }
  // Keep the same arithmetic and keypad center points in both label sizes.
  // The enlarged view reserves three rows below the title controls, so full binary halves and
  // the longest decimal duration remain unobstructed.
  use super::dock_quick::fitted_label;
  let [top,middle,bottom]=if large{[258,236,214]}else{[254,236,218]};
  if !(h-top..h-bottom+if large{21}else{14}).contains(&row.y){return;}
  let mut show=|x,off,width,text:&[u8]|if large{
   fitted_label(row,x,h-off,width,text,true,ink);
  }else{row.text(x,h-off,text,ink);};
  if self.mode==Mode::Binary{
   let bits=numeric::binary(self.value);
   show(42,top,48,b"HI");show(90,top,252,&bits[..16]);
   show(42,middle,48,b"LO");show(90,middle,252,&bits[16..]);
   if self.invalid{show(42,bottom,300,b"OUT OF RANGE DEL OR CLR");}
   else{
    show(42,bottom,48,b"DEC");
    let mut dec=[0;10];let n=numeric::put_decimal(&mut dec,self.value);
    show(90,bottom,192,&dec[..n]);
    if history_copy{show(282,bottom,60,b"COPY");}
   }
   return;
  }
  show(42,top,132,match self.mode{Mode::Decimal=>b"DEC INPUT",Mode::Hex=>b"HEX INPUT",Mode::Octal=>b"OCT INPUT",Mode::Time=>b"SECONDS",Mode::Binary=>unreachable!()});
  if self.mode==Mode::Hex{
   let (hex,n)=numeric::hexadecimal(self.value);show(174,top,168,&hex[..n]);
  }else if self.mode==Mode::Octal{
   let (oct,n)=numeric::octal(self.value);show(174,top,168,&oct[..n]);
  }else{
   let mut dec=[0;10];let n=numeric::put_decimal(&mut dec,self.value);show(174,top,168,&dec[..n]);
  }
  let kind:&[u8]=match self.mode{Mode::Decimal=>b"HEX",Mode::Hex|Mode::Octal=>b"DEC",Mode::Time=>b"TIME",Mode::Binary=>unreachable!()};
  show(42,middle,72,kind);
  if self.invalid{show(114,middle,228,b"NONE");}
  else{
   match self.mode{
    Mode::Decimal=>{let (hex,n)=numeric::hexadecimal(self.value);show(114,middle,228,&hex[..n]);},
    Mode::Hex|Mode::Octal=>{let mut dec=[0;10];let n=numeric::put_decimal(&mut dec,self.value);show(114,middle,228,&dec[..n]);},
    Mode::Time=>{let (time,n)=numeric::duration(self.value);show(114,middle,228,&time[..n]);},
    Mode::Binary=>unreachable!(),
   }
  }
  // Hex's optional Bases control begins at x272; rejected input hides it.
  let status_width=if self.mode==Mode::Hex&&!self.invalid{230}else{300};
  if self.mode==Mode::Time&&!self.invalid{
   if let Some((previous,entered))=self.duration_undo.or(self.duration_redo){
    let redo=self.duration_undo.is_none();
    if entered{
     let mut text=[0;18];text[..8].copy_from_slice(if redo{b"REDO TO "}else{b"UNDO TO "});
     let n=numeric::put_decimal(&mut text[8..],previous);show(42,bottom,status_width,&text[..8+n]);
    }else{show(42,bottom,status_width,if redo{b"REDO TO EMPTY"}else{b"UNDO TO EMPTY"});}
    return;
   }
  }
  show(42,bottom,status_width,if self.invalid{b"OUT OF RANGE DEL OR CLR"}else if history_copy{b"HISTORY COPY"}else if self.entered{b"LIVE U32 CONVERSION"}else{b"ENTER U32 VALUE"});
 }
}
const fn key(x:i16,bottom:i16,rows:i16,action:Key,label:&'static [u8])->LauncherChoice{
 ((x,bottom,76,rows),LauncherAction::Converter(action),label,label)
}
pub(super) const CHOICES:[LauncherChoice;23]=[
 key(32,200,28,Key::Digit(7),b"7"),key(112,200,28,Key::Digit(8),b"8"),key(192,200,28,Key::Digit(9),b"9"),key(272,200,28,Key::Digit(10),b"A"),
 key(32,169,28,Key::Digit(4),b"4"),key(112,169,28,Key::Digit(5),b"5"),key(192,169,28,Key::Digit(6),b"6"),key(272,169,28,Key::Digit(11),b"B"),
 key(32,138,28,Key::Digit(1),b"1"),key(112,138,28,Key::Digit(2),b"2"),key(192,138,28,Key::Digit(3),b"3"),key(272,138,28,Key::Digit(12),b"C"),
 key(32,107,28,Key::Digit(0),b"0"),key(112,107,28,Key::Digit(13),b"D"),key(192,107,28,Key::Digit(14),b"E"),key(272,107,28,Key::Digit(15),b"F"),
 key(32,76,28,Key::Mode(Mode::Decimal),b"DEC"),key(112,76,28,Key::Mode(Mode::Hex),b"HEX"),key(192,76,28,Key::Mode(Mode::Time),b"TIME"),
 ((272,76,76,28),LauncherAction::Settings(SettingsPage::Home),b"BACK",b""),
 ((200,289,70,30),LauncherAction::Converter(Key::Delete),b"DEL",b""),
 ((278,289,70,30),LauncherAction::Converter(Key::Clear),b"CLR",b""),
 ((144,289,56,30),LauncherAction::Converter(Key::Mode(Mode::Binary)),b"BIN",b"BIN"),
];

fn byte_labels(bytes:[u8;4])->[u8;11]{
 let mut result=[b' ';11];
 let digits=b"0123456789ABCDEF";
 for (i,b) in bytes.into_iter().enumerate(){result[i*3]=digits[usize::from(b>>4)];result[i*3+1]=digits[usize::from(b&15)];}
 result
}
pub(super) const REVIEW_ENTRY:usize=3;
const HEX_REVIEW_ENTRY:usize=23;
// Keep every hexadecimal digit and original mode hit target. Only valid
// Hex input has room for the separate review button beside the status.
const HEX_CHOICES:[LauncherChoice;24]={
 let mut choices=[CHOICES[0];24];let mut i=0;
 while i<CHOICES.len(){choices[i]=CHOICES[i];i+=1;}
 choices[HEX_REVIEW_ENTRY]=((272,222,76,22),LauncherAction::Converter(Key::RadixReview),b"BASES",b"");
 choices
};
const OCTAL_ENTRY:usize=13;
const DECIMAL_CHOICES:[LauncherChoice;23]={
 let mut choices=CHOICES;
 choices[OCTAL_ENTRY]=key(112,107,28,Key::Mode(Mode::Octal),b"OCT");
 choices[REVIEW_ENTRY]=key(272,200,28,Key::RadixReview,b"BASES");
 choices
};
const BINARY_CHOICES:[LauncherChoice;23]={
 let mut choices=CHOICES;
 choices[OCTAL_ENTRY]=key(112,107,28,Key::Mode(Mode::Octal),b"OCT");
 choices[REVIEW_ENTRY]=key(272,200,28,Key::BitReview,b"BITS");
 choices
};
pub(super) const DURATION_ENTRY:usize=11;
pub(super) const DURATION_UNDO_ENTRY:usize=14;
const TIME_CHOICES:[LauncherChoice;23]={
 let mut choices=CHOICES;
 choices[OCTAL_ENTRY]=key(112,107,28,Key::Mode(Mode::Octal),b"OCT");
 choices[REVIEW_ENTRY]=key(272,200,28,Key::TimeReview,b"DAYS");
 choices[DURATION_ENTRY]=key(272,138,28,Key::ComposeDuration,b"BUILD");
 choices[DURATION_UNDO_ENTRY]=key(192,107,28,Key::DurationUndo,b"UNDO");
 choices
};
const TIME_REDO_CHOICES:[LauncherChoice;23]={
 let mut choices=TIME_CHOICES;
 choices[DURATION_UNDO_ENTRY]=key(192,107,28,Key::DurationRedo,b"REDO");
 choices
};
// The title-band DEL/CLR/BIN buttons retain their original rectangles.
// Compress and stagger only the four enlarged keypad rows enough to
// reserve all 63 reading scanlines; their existing center hit points still
// select exactly the same keys. No change to ordinary geometry.
const fn large_primary_choices<const N:usize>(mut choices:[LauncherChoice;N])->[LauncherChoice;N]{
 let mut i=0;
 while i<N{
  let (x,b,w,r)=choices[i].0;
  choices[i].0=match b{200=>(x,193,w,24),169=>(x,167,w,24),138=>(x,141,w,24),
   107=>(x,115,w,24),222=>(x,215,w,22),_=>(x,b,w,r)};
  i+=1;
 }
 choices
}
const DECIMAL_PRIMARY_LARGE:[LauncherChoice;23]=large_primary_choices(DECIMAL_CHOICES);
const BINARY_PRIMARY_LARGE:[LauncherChoice;23]=large_primary_choices(BINARY_CHOICES);
const TIME_PRIMARY_LARGE:[LauncherChoice;23]=large_primary_choices(TIME_CHOICES);
const TIME_REDO_PRIMARY_LARGE:[LauncherChoice;23]=large_primary_choices(TIME_REDO_CHOICES);
const HEX_PRIMARY_LARGE:[LauncherChoice;24]=large_primary_choices(HEX_CHOICES);
const REJECTED_HEX_PRIMARY_LARGE:[LauncherChoice;23]=large_primary_choices(CHOICES);
const DURATION_CHOICES:[LauncherChoice;20]=[
 key(32,200,28,Key::Digit(7),b"7"),key(112,200,28,Key::Digit(8),b"8"),key(192,200,28,Key::Digit(9),b"9"),key(272,200,28,Key::DurationPart(0),b"DAYS"),
 key(32,169,28,Key::Digit(4),b"4"),key(112,169,28,Key::Digit(5),b"5"),key(192,169,28,Key::Digit(6),b"6"),key(272,169,28,Key::DurationPart(1),b"HRS"),
 key(32,138,28,Key::Digit(1),b"1"),key(112,138,28,Key::Digit(2),b"2"),key(192,138,28,Key::Digit(3),b"3"),key(272,138,28,Key::DurationPart(2),b"MINS"),
 key(32,107,28,Key::Digit(0),b"0"),key(112,107,28,Key::DurationZero,b"ZERO"),key(192,107,28,Key::DurationRestore,b"RESET"),key(272,107,28,Key::DurationPart(3),b"SECS"),
 ((32,76,153,28),LauncherAction::Converter(Key::DurationCancel),b"CANCEL",b""),
 ((195,76,153,28),LauncherAction::Converter(Key::DurationApply),b"APPLY",b""),
 ((200,289,70,30),LauncherAction::Converter(Key::Delete),b"DEL",b""),
 ((278,289,70,30),LauncherAction::Converter(Key::Clear),b"CLR",b""),
];
// The three enlarged text bands end before the first keypad row. Only
// the duration draft changes geometry; existing converter modes stay fixed.
const DURATION_LARGE_CHOICES:[LauncherChoice;20]={
 let mut choices=DURATION_CHOICES;let mut i=0;
 while i<choices.len(){
  let (x,b,w,r)=choices[i].0;
  choices[i].0=match b{
   200=>(x,182,w,24),169=>(x,156,w,24),138=>(x,130,w,24),107=>(x,104,w,24),_=>(x,b,w,r),
  };i+=1;
 }
 choices
};
const REVIEW_CHOICES:[LauncherChoice;2]=[
 ((272,76,76,28),LauncherAction::Converter(Key::BackReview),b"BACK",b""),
 ((32,76,232,28),LauncherAction::Converter(Key::ToCalculator),b"TO CALCULATOR",b""),
];
const REVIEW_LARGE_CHOICES:[LauncherChoice;2]=[
 ((272,68,76,24),LauncherAction::Converter(Key::BackReview),b"BACK",b""),
 ((32,68,232,24),LauncherAction::Converter(Key::ToCalculator),b"TO CALCULATOR",b""),
];

const TIME_REVIEW:[LauncherChoice;3]=[
 REVIEW_CHOICES[0],((32,76,153,28),LauncherAction::Converter(Key::ToCalculator),b"TO CALC",b""),
 ((190,76,74,28),LauncherAction::Converter(Key::MathOpen),b"MATH",b"")
];
const TIME_REVIEW_LARGE:[LauncherChoice;3]=[
 REVIEW_LARGE_CHOICES[0],((32,68,153,24),LauncherAction::Converter(Key::ToCalculator),b"TO CALC",b""),
 ((190,68,74,24),LauncherAction::Converter(Key::MathOpen),b"MATH",b"")
];
const fn math_choose(large:bool)->[LauncherChoice;3]{
 let (bottom,height)=if large{(68,24)}else{(76,28)};
 [((272,bottom,76,height),LauncherAction::Converter(Key::MathClose),b"BACK",b""),
 ((32,bottom,112,height),LauncherAction::Converter(Key::MathChoose(DurationOperation::Add)),b"ADD",b""),
 ((150,bottom,114,height),LauncherAction::Converter(Key::MathChoose(DurationOperation::Subtract)),b"SUB",b"")]
}
const MATH_CHOOSE:[LauncherChoice;3]=math_choose(false);
const MATH_CHOOSE_LARGE:[LauncherChoice;3]=math_choose(true);
const fn math_edit(large:bool)->[LauncherChoice;20]{
 let mut choices=if large{DURATION_LARGE_CHOICES}else{DURATION_CHOICES};
 choices[14]=(choices[14].0,LauncherAction::Converter(Key::MathToggle),b"OP",b"");
 choices[16]=(choices[16].0,LauncherAction::Converter(Key::MathEditCancel),b"CANCEL",b"");
 choices[17]=(choices[17].0,LauncherAction::Converter(Key::MathReview),b"REVIEW",b"");
 choices
}
const MATH_EDIT:[LauncherChoice;20]=math_edit(false);
const MATH_EDIT_LARGE:[LauncherChoice;20]=math_edit(true);
const fn math_confirm(large:bool)->[LauncherChoice;2]{
 let (bottom,height)=if large{(68,24)}else{(76,28)};
 [((195,bottom,153,height),LauncherAction::Converter(Key::MathBack),b"BACK",b""),
 ((32,bottom,153,height),LauncherAction::Converter(Key::MathApply),b"APPLY",b"")]
}
const MATH_CONFIRM:[LauncherChoice;2]=math_confirm(false);
const MATH_CONFIRM_LARGE:[LauncherChoice;2]=math_confirm(true);
const NUMERIC_REVIEW_CHOICES:[LauncherChoice;3]=[
 REVIEW_CHOICES[0],((32,76,153,28),LauncherAction::Converter(Key::ToCalculator),b"TO CALC",b""),
 ((190,76,74,28),LauncherAction::Converter(Key::ByteReview),b"BYTES",b""),
];
const NUMERIC_REVIEW_LARGE_CHOICES:[LauncherChoice;3]=[
 REVIEW_LARGE_CHOICES[0],((32,68,153,24),LauncherAction::Converter(Key::ToCalculator),b"TO CALC",b""),
 ((190,68,74,24),LauncherAction::Converter(Key::ByteReview),b"BYTES",b""),
];
const BYTES_CHOICES:[LauncherChoice;4]=[
 ((272,76,76,28),LauncherAction::Converter(Key::BackBytes),b"BACK",b""),
 ((32,76,153,28),LauncherAction::Converter(Key::BitInspect),b"BIT POS",b""),
 ((190,76,74,28),LauncherAction::Converter(Key::WordReview),b"WORD",b""),
 ((288,285,60,22),LauncherAction::Converter(Key::SwapReview),b"SWP",b""),
];
const BYTES_LARGE_CHOICES:[LauncherChoice;4]=[
 ((272,68,76,24),LauncherAction::Converter(Key::BackBytes),b"BACK",b""),
 ((32,68,153,24),LauncherAction::Converter(Key::BitInspect),b"BIT POS",b""),
 ((190,68,74,24),LauncherAction::Converter(Key::WordReview),b"WORD",b""),
 ((288,285,60,22),LauncherAction::Converter(Key::SwapReview),b"SWP",b""),
];
const SWAP_CHOICES:[LauncherChoice;1]=[
 ((272,76,76,28),LauncherAction::Converter(Key::SwapBack),b"BACK",b""),
];
const SWAP_LARGE:[LauncherChoice;1]=[
 ((272,68,76,24),LauncherAction::Converter(Key::SwapBack),b"BACK",b""),
];
const fn word_choices(large:bool,signed:bool)->[LauncherChoice;2]{
 let (bottom,rows)=if large{(68,24)}else{(76,28)};
 [((272,bottom,76,rows),LauncherAction::Converter(Key::WordBack),b"BACK",b""),
  ((32,bottom,232,rows),LauncherAction::Converter(Key::WordSigned),if signed{b"UNSIGNED DEC"}else{b"SIGNED DEC"},b"")]
}
const WORDS_CHOICES:[LauncherChoice;2]=word_choices(false,false);
const WORDS_LARGE_CHOICES:[LauncherChoice;2]=word_choices(true,false);
const WORDS_SIGNED:[LauncherChoice;2]=word_choices(false,true);
const WORDS_SIGNED_LARGE:[LauncherChoice;2]=word_choices(true,true);
const BIT_INSPECT_CHOICES:[LauncherChoice;6]=[
 ((272,76,76,28),LauncherAction::Converter(Key::BitBack),b"BACK",b""),
 ((32,76,112,28),LauncherAction::Converter(Key::BitStep(true)),b"PREV",b""),
 ((150,76,114,28),LauncherAction::Converter(Key::BitStep(false)),b"NEXT",b""),
 ((32,108,153,28),LauncherAction::Converter(Key::BitEdge(false)),b"LOW BIT",b""),
 ((195,108,153,28),LauncherAction::Converter(Key::BitEdge(true)),b"HIGH BIT",b""),
 ((278,289,70,30),LauncherAction::Converter(Key::BitOps),b"OPS",b""),
];
const BIT_INSPECT_LARGE:[LauncherChoice;6]=[
 ((272,68,76,24),LauncherAction::Converter(Key::BitBack),b"BACK",b""),
 ((32,68,112,24),LauncherAction::Converter(Key::BitStep(true)),b"PREV",b""),
 ((150,68,114,24),LauncherAction::Converter(Key::BitStep(false)),b"NEXT",b""),
 ((32,104,153,24),LauncherAction::Converter(Key::BitEdge(false)),b"LOW BIT",b""),
 ((195,104,153,24),LauncherAction::Converter(Key::BitEdge(true)),b"HIGH BIT",b""),
 ((278,289,70,30),LauncherAction::Converter(Key::BitOps),b"OPS",b""),
];

const BIT_OPS_CHOICES:[LauncherChoice;2]=[
 ((272,76,76,28),LauncherAction::Converter(Key::BitOpsBack),b"BACK",b""),
 ((32,76,232,28),LauncherAction::Converter(Key::BitRange),b"BIT RANGE",b""),
];
const BIT_OPS_LARGE:[LauncherChoice;2]=[
 ((272,68,76,24),LauncherAction::Converter(Key::BitOpsBack),b"BACK",b""),
 ((32,68,232,24),LauncherAction::Converter(Key::BitRange),b"BIT RANGE",b""),
];
const BIT_EDIT_ENTRY:[LauncherChoice;3]=[
 BIT_OPS_CHOICES[0],((32,76,153,28),LauncherAction::Converter(Key::BitEdit),b"EDIT BIT",b""),
 ((190,76,74,28),LauncherAction::Converter(Key::BitRange),b"RANGE",b""),
];
const BIT_EDIT_ENTRY_LARGE:[LauncherChoice;3]=[
 BIT_OPS_LARGE[0],((32,68,153,24),LauncherAction::Converter(Key::BitEdit),b"EDIT BIT",b""),
 ((190,68,74,24),LauncherAction::Converter(Key::BitRange),b"RANGE",b""),
];
const fn bit_range_choices(large:bool)->[LauncherChoice;7]{
 let (bottom,rows)=if large{(68,24)}else{(76,28)};
 [((272,bottom,76,rows),LauncherAction::Converter(Key::RangeBack),b"BACK",b""),
  ((32,bottom,112,rows),LauncherAction::Converter(Key::RangeMove(false,false)),b"PREV",b""),
  ((150,bottom,114,rows),LauncherAction::Converter(Key::RangeMove(true,false)),b"NEXT",b""),
  ((32,108,153,24),LauncherAction::Converter(Key::RangeMove(false,true)),b"MIN",b""),
  ((195,108,153,24),LauncherAction::Converter(Key::RangeMove(true,true)),b"MAX",b""),
  ((32,137,153,26),LauncherAction::Converter(Key::RangeEndpoint(false)),b"LOW END",b""),
  ((195,137,153,26),LauncherAction::Converter(Key::RangeEndpoint(true)),b"HIGH END",b"")]
}
const BIT_RANGE_CHOICES:[LauncherChoice;7]=bit_range_choices(false);
const BIT_RANGE_LARGE:[LauncherChoice;7]=bit_range_choices(true);
const fn range_edit_choices(large:bool)->[LauncherChoice;8]{
 let base=bit_range_choices(large);
 [base[0],base[1],base[2],
  ((32,108,100,24),LauncherAction::Converter(Key::RangeMove(false,true)),b"MIN",b""),
  ((140,108,100,24),LauncherAction::Converter(Key::RangeMove(true,true)),b"MAX",b""),
  base[5],base[6],((248,108,100,24),LauncherAction::Converter(Key::RangeExtract),b"EXTRACT",b"")]
}
const RANGE_EDIT_CHOICES:[LauncherChoice;8]=range_edit_choices(false);
const RANGE_EDIT_LARGE:[LauncherChoice;8]=range_edit_choices(true);
const fn range_confirm_choices(large:bool)->[LauncherChoice;2]{
 let (bottom,rows)=if large{(68,24)}else{(76,28)};
 [((195,bottom,153,rows),LauncherAction::Converter(Key::RangeCancel),b"CANCEL",b""),
  ((32,bottom,153,rows),LauncherAction::Converter(Key::RangeApply),b"APPLY",b"")]
}
const RANGE_CONFIRM_CHOICES:[LauncherChoice;2]=range_confirm_choices(false);
const RANGE_CONFIRM_LARGE:[LauncherChoice;2]=range_confirm_choices(true);
const fn bit_edit_choices(large:bool)->[LauncherChoice;5]{
 let (bottom,rows)=if large{(68,24)}else{(76,28)};
 [((272,bottom,76,rows),LauncherAction::Converter(Key::BitEditBack),b"BACK",b""),
  ((32,158,100,28),LauncherAction::Converter(Key::BitChoose(BitOperation::Set)),b"SET",b""),
  ((140,158,100,28),LauncherAction::Converter(Key::BitChoose(BitOperation::Clear)),b"CLEAR",b""),
  ((248,158,100,28),LauncherAction::Converter(Key::BitChoose(BitOperation::Flip)),b"FLIP",b""),
  ((32,118,153,28),LauncherAction::Converter(Key::BitRecover),b"RECOVER",b"")]
}
const BIT_EDIT_CHOICES:[LauncherChoice;5]=bit_edit_choices(false);
const BIT_EDIT_LARGE:[LauncherChoice;5]=bit_edit_choices(true);
const fn bit_confirm_choices(large:bool)->[LauncherChoice;2]{
 let (bottom,rows)=if large{(68,24)}else{(76,28)};
 [((195,bottom,153,rows),LauncherAction::Converter(Key::BitCancel),b"CANCEL",b""),
  ((32,bottom,153,rows),LauncherAction::Converter(Key::BitApply),b"APPLY",b"")]
}
const BIT_CONFIRM_CHOICES:[LauncherChoice;2]=bit_confirm_choices(false);
const BIT_CONFIRM_LARGE:[LauncherChoice;2]=bit_confirm_choices(true);


#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn converts_same_value_between_modes_and_refuses_invalid_input(){
  let mut c=Converter::new();
  for d in [2,5,5]{c.apply(Key::Digit(d));}
  assert_eq!(c.value,255);
  c.apply(Key::Mode(Mode::Hex));assert_eq!(c.value,255);
  c.apply(Key::Digit(15));assert_eq!(c.value,4095);
  c.apply(Key::Mode(Mode::Time));assert_eq!(c.value,4095);
  let old=c;c.apply(Key::Digit(15));assert_eq!(c,old);
  c.apply(Key::Clear);assert_eq!(c.mode,Mode::Time);assert_eq!(c.value,0);assert!(!c.entered);
 }
 #[test]fn octal_input_exact_u32_bound_and_recovery(){
  let mut c=Converter::new();c.apply(Key::Digit(8));c.apply(Key::Mode(Mode::Octal));
  assert_eq!(c.value,8);
  let original=c;for digit in 8..=15{c.apply(Key::Digit(digit));assert_eq!(c,original);}
  c.apply(Key::Clear);
  for digit in b"37777777777"{c.apply(Key::Digit(digit-b'0'));}
  assert_eq!(c.value,u32::MAX);assert!(!c.invalid);
  c.apply(Key::Digit(7));assert!(c.invalid);
  c.apply(Key::Mode(Mode::Hex));assert_eq!(c.mode,Mode::Octal);
  c.apply(Key::Delete);assert!(!c.invalid);assert_eq!(c.value,u32::MAX);
  c.apply(Key::RadixReview);assert!(c.review);
  c.apply(Key::Digit(7));assert_eq!(c.value,u32::MAX);
  c.apply(Key::BackReview);c.apply(Key::Delete);assert_eq!(c.value,u32::MAX/8);
  c.apply(Key::Mode(Mode::Hex));assert_eq!(c.value,u32::MAX/8);
 }
 #[test]fn duration_math_uses_private_operand_and_exact_whole_word_recovery(){
  let mut c=Converter::seeded(3600);c.apply(Key::Mode(Mode::Time));c.apply(Key::TimeReview);
  let before=c;c.apply(Key::MathOpen);assert_eq!(c.math,Some(DurationMath::Choose));
  c.apply(Key::MathClose);assert_eq!(c,before);
  c.apply(Key::MathOpen);c.apply(Key::MathChoose(DurationOperation::Add));
  c.apply(Key::DurationPart(2));c.apply(Key::Digit(1));
  assert_eq!(c.draft.unwrap().total(),Some(60));assert_eq!(c.value,3600);
  let edit=c;c.apply(Key::MathReview);assert_eq!(c.math_result(DurationOperation::Add),Some(Ok(3660)));
  for key in [Key::Digit(9),Key::Clear,Key::DurationApply,Key::DurationUndo,Key::ToCalculator]{
   let previous=c;c.apply(key);assert_eq!(c,previous);
  }
  c.apply(Key::MathBack);assert_eq!(c,edit);
  c.apply(Key::MathToggle);c.apply(Key::MathReview);
  assert_eq!(c.math_result(DurationOperation::Subtract),Some(Ok(3540)));
  c.apply(Key::MathApply);assert_eq!(c.value,3540);assert!(c.math.is_none()&&c.draft.is_none()&&!c.review);
  assert_eq!(c.duration_undo,Some((3600,true)));
  c.apply(Key::DurationUndo);assert_eq!(c.value,3600);
  c.apply(Key::DurationRedo);assert_eq!(c.value,3540);
 }
 #[test]fn duration_math_rejects_unsafe_or_unchanged_result_and_preserves_cancel_exactly(){
  for (base,op,error) in [(u32::MAX,DurationOperation::Add,DurationError::Overflow),(0,DurationOperation::Subtract,DurationError::BelowZero)]{
   let mut c=Converter::seeded(base);c.apply(Key::Mode(Mode::Time));c.apply(Key::TimeReview);let original=c;
   c.apply(Key::MathOpen);c.apply(Key::MathChoose(op));c.apply(Key::MathReview);
   assert!(!c.enabled(Key::MathApply));assert_eq!(c.math_result(op),Some(Ok(base)));c.apply(Key::MathBack);
   c.apply(Key::DurationPart(3));c.apply(Key::Digit(6));c.apply(Key::Digit(0));
   assert!(c.draft.unwrap().rejected);assert!(!c.enabled(Key::MathReview));assert!(!c.enabled(Key::MathToggle));
   c.apply(Key::Delete);assert!(!c.draft.unwrap().rejected);c.apply(Key::Clear);c.apply(Key::Digit(1));
   c.apply(Key::MathReview);assert_eq!(c.math_result(op),Some(Err(error)));assert!(!c.enabled(Key::MathApply));
   let invalid=c;c.apply(Key::MathApply);assert_eq!(c,invalid);
   c.apply(Key::MathBack);c.apply(Key::MathEditCancel);assert_eq!(c,original);
  }
  let mut empty=Converter::new();empty.apply(Key::Mode(Mode::Time));empty.apply(Key::TimeReview);
  assert!(!empty.enabled(Key::MathOpen));
  let mut locked=Converter::seeded_bit_review(u32::MAX);let before=locked;
  locked.apply(Key::MathOpen);assert_eq!(locked,before);
 }
 #[test]fn successful_duration_add_applies_both_parts_once_and_invalidates_old_recovery_only_on_edit(){
  let mut c=Converter::seeded(3661);c.apply(Key::Mode(Mode::Time));c.apply(Key::TimeReview);
  c.apply(Key::MathOpen);c.apply(Key::MathChoose(DurationOperation::Add));
  c.apply(Key::DurationPart(2));c.apply(Key::Digit(1));c.apply(Key::DurationPart(3));c.apply(Key::Digit(5));
  assert_eq!(c.draft.unwrap().total(),Some(65));assert_eq!(c.value,3661);
  c.apply(Key::MathReview);assert_eq!(c.math_result(DurationOperation::Add),Some(Ok(3726)));
  c.apply(Key::MathApply);assert_eq!(c.value,3726);assert_eq!(c.duration_undo,Some((3661,true)));
  c.apply(Key::MathApply);assert_eq!(c.value,3726);
  c.apply(Key::DurationUndo);assert_eq!(c.value,3661);assert_eq!(c.duration_redo,Some((3726,true)));
  c.apply(Key::TimeReview);c.apply(Key::MathOpen);c.apply(Key::MathChoose(DurationOperation::Subtract));c.apply(Key::MathEditCancel);
  c.apply(Key::BackReview);assert!(c.enabled(Key::DurationRedo));c.apply(Key::DurationRedo);assert_eq!(c.value,3726);
  c.apply(Key::Digit(0));assert_eq!(c.value,37260);assert!(c.duration_undo.is_none()&&c.duration_redo.is_none());
 }
 #[test]fn reverse_duration_candidate_is_checked_and_only_apply_replaces_value(){
  let mut c=Converter::seeded(4095);c.apply(Key::Mode(Mode::Time));let original=c;
  c.apply(Key::ComposeDuration);assert_eq!(c.draft.unwrap().parts,[0,1,8,15]);
  c.apply(Key::DurationPart(2));c.apply(Key::Clear);c.apply(Key::Digit(2));c.apply(Key::Digit(0));
  assert_eq!(c.draft.unwrap().total(),Some(4815));assert_eq!(c.value,4095);
  c.apply(Key::DurationCancel);assert_eq!(c,original);
  c.apply(Key::ComposeDuration);c.apply(Key::DurationPart(1));c.apply(Key::Clear);
  c.apply(Key::Digit(2));c.apply(Key::Digit(4));assert!(c.draft.unwrap().rejected);
  c.apply(Key::DurationApply);assert_eq!(c.value,4095);assert!(c.draft.is_some());
  c.apply(Key::Delete);assert_eq!(c.draft.unwrap().parts[1],2);
  c.apply(Key::Digit(3));assert_eq!(c.draft.unwrap().parts[1],23);
  c.apply(Key::DurationApply);assert_eq!(c.value,23*3600+8*60+15);assert!(c.draft.is_none());
  let mut c=Converter::seeded(u32::MAX);c.apply(Key::Mode(Mode::Time));c.apply(Key::ComposeDuration);
  assert_eq!(c.draft.unwrap().total(),Some(u32::MAX));
  c.apply(Key::DurationPart(1));c.apply(Key::Clear);c.apply(Key::Digit(2));c.apply(Key::Digit(3));
  assert!(c.draft.unwrap().total().is_none());assert!(!c.enabled(Key::DurationApply));
  c.apply(Key::DurationCancel);assert_eq!(c.value,u32::MAX);
 }
 #[test]fn duration_undo_is_one_shot_preserves_cancel_and_invalidates_on_edit(){
  let mut c=Converter::seeded(4095);c.apply(Key::Mode(Mode::Time));let original=c;
  c.apply(Key::ComposeDuration);c.apply(Key::DurationZero);c.apply(Key::DurationApply);
  assert_eq!(c.value,0);assert_eq!(c.duration_undo,Some((4095,true)));
  c.apply(Key::ComposeDuration);c.apply(Key::DurationApply); // identical Apply keeps previous recovery
  c.apply(Key::ComposeDuration);c.apply(Key::DurationZero);c.apply(Key::DurationCancel);
  assert!(c.enabled(Key::DurationUndo));c.apply(Key::Mode(Mode::Decimal));assert!(!c.enabled(Key::DurationUndo));
  c.apply(Key::Mode(Mode::Time));c.apply(Key::DurationUndo);
  let mut restored=original;restored.duration_redo=Some((0,true));assert_eq!(c,restored);
  c.apply(Key::DurationUndo);assert_eq!(c,restored);
  c.apply(Key::ComposeDuration);c.apply(Key::DurationZero);c.apply(Key::DurationApply);
  c.apply(Key::Digit(1));assert_eq!(c.value,1);assert!(!c.enabled(Key::DurationUndo));
  c.apply(Key::Clear);c.apply(Key::ComposeDuration);c.apply(Key::DurationApply);
  assert!(c.entered);assert_eq!(c.duration_undo,Some((0,false)));
  c.apply(Key::DurationUndo);assert!(!c.entered);assert_eq!(c.value,0);
  c.apply(Key::ComposeDuration);c.apply(Key::DurationApply);
  c.apply(Key::Delete);assert!(!c.enabled(Key::DurationUndo));
 }
 #[test]fn duration_redo_preserves_exact_presence_cancel_and_mode_and_rejects_stale_edits(){
  let mut c=Converter::new();c.apply(Key::Mode(Mode::Time));
  c.apply(Key::ComposeDuration);c.apply(Key::DurationApply);
  c.apply(Key::DurationUndo);assert!(!c.entered);assert_eq!(c.duration_redo,Some((0,true)));
  c.apply(Key::ComposeDuration);c.apply(Key::DurationCancel);
  c.apply(Key::Mode(Mode::Decimal));assert!(!c.enabled(Key::DurationRedo));
  c.apply(Key::Mode(Mode::Time));c.apply(Key::DurationRedo);assert!(c.entered);assert_eq!(c.value,0);
  assert_eq!(c.duration_undo,Some((0,false)));assert!(!c.enabled(Key::DurationRedo));
  c.apply(Key::ComposeDuration);c.apply(Key::DurationPart(3));c.apply(Key::Digit(8));c.apply(Key::DurationApply);
  c.apply(Key::DurationUndo);assert_eq!(c.duration_redo,Some((8,true)));
  c.apply(Key::ComposeDuration);c.apply(Key::DurationApply);assert!(c.enabled(Key::DurationRedo));
  c.apply(Key::DurationRedo);assert_eq!(c.value,8);
  c.apply(Key::DurationUndo);c.apply(Key::Digit(1));assert!(!c.enabled(Key::DurationRedo));assert_eq!(c.value,1);
 }
 #[test]fn overflow_hides_conversion_until_explicit_delete_or_clear(){
  let mut c=Converter::new();c.apply(Key::Mode(Mode::Hex));
  for _ in 0..8{c.apply(Key::Digit(15));}
  assert_eq!(c.value,u32::MAX);
  c.apply(Key::Digit(1));assert!(c.invalid);
  let old=c;c.apply(Key::Mode(Mode::Decimal));assert_eq!(c,old);c.apply(Key::Digit(0));assert_eq!(c,old);
  c.apply(Key::Delete);assert!(!c.invalid);assert_eq!(c.value,u32::MAX);
  c.apply(Key::Delete);assert_eq!(c.value,0x0fff_ffff);
  c.apply(Key::Clear);assert_eq!(c.value,0);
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
  let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,u8::from(down)]).unwrap();
 }
 fn click(m:&mut Manager,x:u16,y:u16){pointer(m,x,y,true);pointer(m,x,y,false);}
 fn route(m:&mut Manager){route_for(m,b"radix");}
 fn route_for(m:&mut Manager,query:&[u8]){
  m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
  for &key in b"commands"{m.control(&[b'Q',key]).unwrap();}m.control(b"K\n").unwrap();
  for &key in query{m.control(&[b'Q',key]).unwrap();}
  assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::Converter);
  m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Converter));
 }
 #[test]fn converter_physical_modes_keyboard_and_quarantine_preserve_desktop(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;route(&mut m);
   for (x,y) in [(150,124),(150,155),(150,155)]{click(&mut m,x,h-y);}
   assert_eq!(m.converter.value,255);
   click(&mut m,150,h-62);assert_eq!((m.converter.mode,m.converter.value),(Mode::Hex,255));
   click(&mut m,310,h-93);assert_eq!(m.converter.value,4095);
   click(&mut m,230,h-62);assert_eq!(m.converter.mode,Mode::Time);
   click(&mut m,310,h-274);assert_eq!(m.converter.value,0);
   for (x,y) in [(230,124),(230,155),(230,155)]{click(&mut m,x,h-y);}
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(8));m.control(b"K\n").unwrap();
   assert_eq!(m.converter.value,3661);
   click(&mut m,310,h-274);click(&mut m,150,h-62);for _ in 0..8{click(&mut m,310,h-93);}
   assert_eq!(m.converter.value,u32::MAX);click(&mut m,310,h-93);assert!(m.converter.invalid);
   click(&mut m,230,h-274);assert!(!m.converter.invalid);assert_eq!(m.converter.value,u32::MAX);
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);assert!(!m.open_notes);
   click(&mut m,310,h-62);assert!(m.settings==Some(SettingsPage::Home));assert_eq!(m.converter,Converter::new());
   m.control(b"Ka").unwrap();route(&mut m);click(&mut m,70,h-124);m.quarantine_pointer();assert_eq!(m.converter,Converter::new());
  }
 }
 #[test]fn enlarged_primary_converter_preserves_exact_digits_and_original_key_centers(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;route_for(&mut m,b"converter");
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   pointer(&mut m,w-8,100,false);
   let verify=|m:&mut Manager,fields:&[(usize,u16,usize,&[u8])]|{
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for &(x,off,span,text) in fields{
      let scale=if text.len()*18<=span{3}else{2};
      let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
      assert!((text.len()-1)*pitch+5*scale<=span);
      for dy in 0..21{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..span{
        let (i,local)=(dx/pitch,dx%pitch);
        let lit=i<text.len()&&local<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-local/scale))!=0;
        assert_eq!(pixels[x+dx]==ink,lit,"{w} {text:?} {dx},{dy}");
       }
      }
     }
    }
   };
   for &key in b"4294967295"{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.converter.value,u32::MAX);
   verify(&mut m,&[(42,258,132,b"DEC INPUT"),(174,258,168,b"4294967295"),
    (42,236,72,b"HEX"),(114,236,228,b"FFFFFFFF"),(42,214,300,b"LIVE U32 CONVERSION")]);
   m.control(b"Ui").unwrap();
   verify(&mut m,&[(42,258,48,b"HI"),(90,258,252,b"1111111111111111"),
    (42,236,48,b"LO"),(90,236,252,b"1111111111111111"),(42,214,48,b"DEC"),(90,214,192,b"4294967295")]);
   m.control(b"Uh").unwrap();click(&mut m,310,h-93); // Original F key center.
   assert!(m.converter.invalid);
   pointer(&mut m,w-8,100,false);
   verify(&mut m,&[(42,258,132,b"HEX INPUT"),(174,258,168,b"FFFFFFFF"),
    (42,236,72,b"DEC"),(114,236,228,b"NONE"),(42,214,300,b"OUT OF RANGE DEL OR CLR")]);
   m.control(b"U\x08").unwrap();m.control(b"Ut").unwrap();
   verify(&mut m,&[(42,258,132,b"SECONDS"),(174,258,168,b"4294967295"),
    (42,236,72,b"TIME"),(114,236,228,b"1193046H 28M 15S")]);
   click(&mut m,150,h-93); // Original OCT key center.
   assert_eq!(m.converter.mode,Mode::Octal);assert_eq!(m.converter.value,u32::MAX);
   pointer(&mut m,w-8,100,false);
   verify(&mut m,&[(42,258,132,b"OCT INPUT"),(174,258,168,b"37777777777"),(114,236,228,b"4294967295")]);
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  }
 }
 #[test]fn hexadecimal_review_keeps_all_sixteen_digits_and_restores_focus(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route_for(&mut m,b"hex");
   for &byte in b"hff"{m.control(&[b'U',byte]).unwrap();}
   let original=m.converter;
   assert_eq!(original.mode,Mode::Hex);assert_eq!(original.value,255);
   for digit in 0..16{assert!(m.launcher_choices().iter().any(|(_,action,_,_)|
      matches!(action,LauncherAction::Converter(Key::Digit(d)) if *d==digit)));}
   click(&mut m,310,h-213);assert!(m.converter.review);
   for &byte in b"1xhnt"{m.control(&[b'U',byte]).unwrap();}
   assert_eq!((m.converter.value,m.converter.mode),(255,Mode::Hex));assert!(m.converter.review);
   m.control(b"K\n").unwrap();assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(HEX_REVIEW_ENTRY));
   click(&mut m,310,h-186);assert_eq!(m.converter.value,0xffa);
   for _ in 0..6{m.control(b"Uf").unwrap();}
   assert!(m.converter.invalid);
   assert!(!m.launcher_choices().iter().any(|(_,action,_,_)|matches!(action,LauncherAction::Converter(Key::RadixReview))));
   click(&mut m,310,h-213);assert!(!m.converter.review);
   m.control(b"U\x08").unwrap();assert!(!m.converter.invalid);
   assert!(m.launcher_choices().iter().any(|(_,action,_,_)|matches!(action,LauncherAction::Converter(Key::RadixReview))));
  }
 }
 #[test]fn octal_mode_visible_routing_and_exact_pixels(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;route_for(&mut m,b"octal");
   for &byte in b"255"{m.control(&[b'U',byte]).unwrap();}
   for _ in 0..DECIMAL_CHOICES.len(){
    if m.launcher_focus==Some(OCTAL_ENTRY){break;}
    m.control(b"K\t").unwrap();
   }
   assert_eq!(m.launcher_focus,Some(OCTAL_ENTRY));m.control(b"K\n").unwrap();
   assert_eq!((m.converter.mode,m.converter.value),(Mode::Octal,255));
   for &byte in b"89Af"{m.control(&[b'U',byte]).unwrap();}
   assert_eq!(m.converter.value,255);m.control(b"U7").unwrap();assert_eq!(m.converter.value,2047);
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,label,span) in [(42,254,b"OCT INPUT".as_slice(),108),(174,254,b"3777",168),(42,236,b"DEC",60),(114,236,b"2047",180)]{
     for dy in 0..14{
      let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{
       let i=dx/12;let bit=dx%12;
       let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
       assert_eq!(pixels[x+dx]==ink,expected,"{w} {label:?} {dy} {dx}");
      }
     }
    }
   }
   m.control(b"U\x08").unwrap();assert_eq!(m.converter.value,255);
   m.control(b"Uh").unwrap();assert_eq!(m.converter.mode,Mode::Hex);
   m.control(b"Ud").unwrap();assert_eq!(m.converter.value,4093);
   m.control(b"Un").unwrap();click(&mut m,150,h-93);assert_eq!(m.converter.mode,Mode::Octal);
   assert_eq!(m.converter.value,4093);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  }
 }
 #[test]fn native_duration_math_focus_and_exact_error_and_result_pixels_at_both_sizes(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut m=fixture(w,h);route_for(&mut m,b"duration");let windows=m.frame.windows;
    m.converter=Converter::seeded(u32::MAX);m.converter.apply(Key::Mode(Mode::Time));m.converter.apply(Key::TimeReview);
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let footer=h-if large{56}else{62};let field=h-if large{92}else{93};
    let verify=|m:&mut super::super::Manager,fields:&[(usize,u16,usize,&[u8])]|{
     pointer(m,w-8,h/2,false);
     for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
      m.access=access;
      for &(x,off,width,label) in fields{
       let sx=if large&&label.len()*18<=width{3}else{2};let sy=if large{3}else{2};
       let pitch=if label.len()*6*sx<=width{6*sx}else{5*sx+1};
       for dy in 0..7*sy{
        let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
        for dx in 0..width{let i=dx/pitch;let bit=dx%pitch;
         let expected=i<label.len()&&bit<5*sx&&font::glyph(label[i])[dy/sy]&(1<<(4-bit/sx))!=0;
         assert_eq!(pixels[x+dx]==ink,expected,"duration math {label:?} {w} {dy} {dx}");
        }
       }
      }
     }
    };
    click(&mut m,227,footer);assert_eq!(m.launcher_focus,Some(0));
    click(&mut m,88,footer);click(&mut m,310,field);
    m.control(b"U1").unwrap();click(&mut m,270,footer);
    assert_eq!(m.launcher_focus,Some(0));assert!(!m.converter.enabled(Key::MathApply));
    verify(&mut m,&[(42,254,300,b"REVIEW ADD"),(174,231,168,b"4294967295"),(174,208,168,b"1"),(174,185,168,b"NONE"),(42,162,300,b"TOTAL OUT OF RANGE")]);
    m.control(b"K\n").unwrap();assert_eq!(m.launcher_focus,Some(17));
    click(&mut m,230,field);click(&mut m,270,footer);
    verify(&mut m,&[(42,254,300,b"REVIEW SUB"),(174,185,168,b"4294967294"),(42,162,300,b"READY TO APPLY")]);
    click(&mut m,100,footer);assert_eq!(m.converter.value,u32::MAX-1);assert_eq!(m.launcher_focus,Some(DURATION_UNDO_ENTRY));
    let undo=h-if large{103}else{93};
    click(&mut m,230,undo);assert_eq!(m.converter.value,u32::MAX);
    click(&mut m,230,undo);assert_eq!(m.converter.value,u32::MAX-1);
    click(&mut m,230,undo);assert_eq!(m.converter.value,u32::MAX);
    assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
    m.converter=Converter::seeded(0);m.converter.apply(Key::Mode(Mode::Time));m.converter.apply(Key::TimeReview);let prior=m.converter;
    click(&mut m,227,footer);click(&mut m,207,footer);click(&mut m,310,field);
    m.control(b"U1").unwrap();click(&mut m,270,footer);
    assert!(!m.converter.enabled(Key::MathApply));
    verify(&mut m,&[(42,254,300,b"REVIEW SUB"),(174,231,168,b"0"),(174,208,168,b"1"),(174,185,168,b"NONE"),(42,162,300,b"NEGATIVE RESULT")]);
    m.control(b"K\n").unwrap();click(&mut m,100,footer);assert_eq!(m.converter,prior);assert_eq!(m.launcher_focus,Some(2));
   }
  }
 }
 #[test]fn reverse_duration_pointer_keyboard_preserves_desktop_and_exact_total(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;route(&mut m);
   for &byte in b"4095t"{m.control(&[b'U',byte]).unwrap();}
   let before=m.converter;click(&mut m,310,h-124);assert!(m.converter.draft.is_some());
   click(&mut m,310,h-124);m.control(b"Ux").unwrap();m.control(b"U2").unwrap();m.control(b"U0").unwrap();
   for &byte in b"nhiF"{m.control(&[b'U',byte]).unwrap();}
   assert_eq!(m.converter.value,4095);assert_eq!(m.converter.draft.unwrap().total(),Some(4815));
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,label,span) in [(42,254,b"D 0".as_slice(),72),(174,254,b"H 1",72),(42,236,b"M 20",72),(174,236,b"S 15",72),(42,218,b"TOTAL S",84),(138,218,b"4815",120)]{
     for dy in 0..14{
      let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{let i=dx/12;let bit=dx%12;let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
       assert_eq!(pixels[x+dx]==ink,expected,"{w} {label:?} {dy} {dx}");}
     }
    }
   }
   click(&mut m,100,h-62);assert_eq!(m.converter,before);assert_eq!(m.launcher_focus,Some(DURATION_ENTRY));
   click(&mut m,310,h-124);click(&mut m,310,h-124);m.control(b"Ux").unwrap();m.control(b"U2").unwrap();m.control(b"U0").unwrap();
   click(&mut m,270,h-62);assert_eq!(m.converter.value,4815);assert!(m.converter.draft.is_none());
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for dy in 0..14{
     let mut pixels=vec![0;usize::from(w)];m.render_row(h-218+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let label=b"UNDO TO 4095";
     for dx in 0..300{let i=dx/12;let bit=dx%12;let lit=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
      assert_eq!(pixels[42+dx]==ink,lit);}
    }
   }
   for _ in 0..3{m.control(b"K\t").unwrap();}
   assert_eq!(m.launcher_focus,Some(DURATION_UNDO_ENTRY));
   m.control(b"K\n").unwrap();let mut restored=before;restored.duration_redo=Some((4815,true));
   assert_eq!(m.converter,restored);assert_eq!(m.launcher_focus,Some(DURATION_ENTRY));
   click(&mut m,230,h-93);assert_eq!(m.converter.value,4815);
   assert_eq!(m.converter.duration_undo,Some((4095,true)));
   click(&mut m,230,h-93);assert_eq!(m.converter,restored);
   click(&mut m,310,h-124);click(&mut m,310,h-124);m.control(b"Ux").unwrap();m.control(b"U2").unwrap();m.control(b"U0").unwrap();
   click(&mut m,270,h-62);click(&mut m,230,h-93);assert_eq!(m.converter,restored);
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  }
 }
 #[test]fn duration_large_controls_reset_only_candidate_and_render_exact_total(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &byte in b"4095t"{m.control(&[b'U',byte]).unwrap();}
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,310,h-124);assert!(m.converter.draft.is_some());
   // These positions are in the lower part of the relocated large keypad.
   click(&mut m,310,h-110);assert_eq!(m.converter.duration_field(),Some(2));
   m.control(b"Ux").unwrap();m.control(b"U2").unwrap();m.control(b"U0").unwrap();
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,text,span) in [(42,254,b"D".as_slice(),24),(66,254,b"0",108),(174,254,b"H",24),(198,254,b"1",144),
     (42,231,b"M",24),(66,231,b"20",108),(174,231,b"S",24),(198,231,b"15",144),
     (42,208,b"TOTAL S",96),(138,208,b"4815",204)]{
     let scale=if text.len()*18<=span{3}else{2};let pitch=scale*6;
     for dy in 0..21{
      let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let expected=i<text.len()&&bit<scale*5&&font::glyph(text[i])[dy/3]&(1<<(4-bit/scale))!=0;
       assert_eq!(pixels[x+dx]==ink,expected,"{w} {text:?} {dy} {dx}");}
     }
    }
   }
   click(&mut m,150,h-92);assert_eq!(m.converter.draft.unwrap().total(),Some(0));assert_eq!(m.converter.value,4095);
   click(&mut m,230,h-92);assert_eq!(m.converter.draft.unwrap().total(),Some(4095));
   assert_eq!(m.converter.duration_field(),Some(2));
   click(&mut m,100,h-62);assert_eq!(m.converter.value,4095);assert!(m.converter.draft.is_none());
   m.control(b"Ux").unwrap();for &byte in b"4294967295"{m.control(&[b'U',byte]).unwrap();}
   click(&mut m,310,h-124);click(&mut m,150,h-92);click(&mut m,270,h-62);
   assert_eq!(m.converter.value,0);assert_eq!(m.converter.duration_undo,Some((u32::MAX,true)));
   pointer(&mut m,w-8,h/2,false);
   let label=b"UNDO TO 4294967295";
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for dy in 0..21{
     let mut pixels=vec![0;usize::from(w)];m.render_row(h-214+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..300{let i=dx/12;let bit=dx%12;let lit=i<label.len()&&bit<10&&font::glyph(label[i])[dy/3]&(1<<(4-bit/2))!=0;
      assert_eq!(pixels[42+dx]==ink,lit,"full unsigned undo preview");}
    }
   }
   click(&mut m,230,h-104);assert_eq!(m.converter.value,u32::MAX);assert!(m.converter.duration_undo.is_none());
  }
 }
 #[test]fn direct_hex_and_numeric_keys_keep_modes_and_recovery_scoped(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let original=m.frame.windows;
   route(&mut m);assert_eq!(m.acknowledgement_mode(),super::super::desktop_launch::UTILITY_INPUT);
   m.control(b"UF").unwrap();assert_eq!(m.converter,Converter::new());
   for &key in b"255hAf"{m.control(&[b'U',key]).unwrap();}
   assert_eq!((m.converter.mode,m.converter.value),(Mode::Hex,65455));
   m.control(b"Ux").unwrap();
   for &key in b"Af"{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.converter.value,175);
   m.control(b"Ua").unwrap();assert_eq!(m.converter.value,175); // Only uppercase A is input.
   m.control(b"Un").unwrap();assert_eq!((m.converter.mode,m.converter.value),(Mode::Decimal,175));
   m.control(b"Ut").unwrap();assert_eq!((m.converter.mode,m.converter.value),(Mode::Time,175));
   m.control(&[b'U',8]).unwrap();assert_eq!(m.converter.value,17);
   for &key in b"xhFFFFFFFFF"{m.control(&[b'U',key]).unwrap();}
   assert!(m.converter.invalid);assert_eq!(m.converter.value,u32::MAX);
   m.control(b"Un").unwrap();assert_eq!(m.converter.mode,Mode::Hex);
   m.control(&[b'U',8]).unwrap();assert!(!m.converter.invalid);assert_eq!(m.converter.value,u32::MAX);
   m.control(b"U\0").unwrap();assert_eq!(m.converter,Converter::new());
   assert_eq!(m.frame.windows,original);assert_eq!(m.front(),1);
   m.control(b"Ka").unwrap();m.control(b"UF").unwrap();
   assert_eq!(m.acknowledgement_mode(),0);assert_eq!(m.frame.windows,original);
  }
 }
 #[test]fn binary_mode_keeps_exact_value_and_rejects_nonbits_and_overflow(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;route_for(&mut m,b"binary");
   for &key in b"65535"{m.control(&[b'U',key]).unwrap();}
   click(&mut m,172,h-274);assert_eq!((m.converter.mode,m.converter.value),(Mode::Binary,65535));
   assert_eq!(m.launcher_focus,Some(22));
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,count,label) in [(42,254,48,b"HI".as_slice()),(90,254,192,b"0000000000000000"),(42,236,48,b"LO"),(90,236,192,b"1111111111111111"),(42,218,48,b"DEC"),(90,218,120,b"65535")]{
     for dy in 0..14{
      let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..count{let i=dx/12;let bit=dx%12;let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
       assert_eq!(pixels[x+dx]==ink,expected,"binary label {label:?} {w} {dy} {dx}");}
     }
    }
   }
   let old=m.converter;m.control(b"U2").unwrap();m.control(b"UF").unwrap();assert_eq!(m.converter,old);
   m.control(b"Ux").unwrap();for _ in 0..32{m.control(b"U1").unwrap();}
   assert_eq!(m.converter.value,u32::MAX);m.control(b"U1").unwrap();assert!(m.converter.invalid);
   m.control(b"Un").unwrap();assert_eq!(m.converter.mode,Mode::Binary);
   m.control(b"U\x08").unwrap();assert!(!m.converter.invalid);assert_eq!(m.converter.value,u32::MAX);
   m.control(b"U\x08").unwrap();assert_eq!(m.converter.value,u32::MAX/2);
   m.control(b"Un").unwrap();assert_eq!(m.converter.mode,Mode::Decimal);
   m.control(b"Ui").unwrap();assert_eq!(m.converter.mode,Mode::Binary);m.control(b"U\0").unwrap();
   assert_eq!(m.converter,Converter::new());assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
  }
 }
 #[test]fn bit_position_inspection_checks_every_position_and_preserves_original(){
  for value in [0,1,0x80000001,0x55aa55aa,u32::MAX]{
   let mut c=Converter::seeded_bit_review(value);c.apply(Key::ByteReview);let original=c;
   c.apply(Key::BitInspect);assert_eq!(c.bit,Some(0));assert!(!c.enabled(Key::BitStep(true)));
   for index in 0..32u8{
    assert_eq!(c.bit,Some(index));assert_eq!((c.value>>(index as u32))&1,(value>>(index as u32))&1);
    c.apply(Key::Digit(0));c.apply(Key::Clear);assert_eq!(c.value,value);
    assert!(c.transfer_value().is_none());c.apply(Key::BitStep(false));
   }
   assert_eq!(c.bit,Some(31));assert!(!c.enabled(Key::BitStep(false)));
   for _ in 0..32{c.apply(Key::BitStep(true));}
   assert_eq!(c.bit,Some(0));c.apply(Key::BitBack);assert_eq!(c,original);
  }
 }
 #[test]fn bit_operation_preview_never_changes_word_and_rejects_other_input(){
  for value in [0,1,0x80000001,u32::MAX]{
   let mut c=Converter::seeded_bit_review(value);c.apply(Key::ByteReview);c.apply(Key::BitInspect);
   for index in 0..32u8{
    let before=c;c.apply(Key::BitOps);assert!(c.bit_ops);assert_eq!(c.bit,Some(index));
    for key in [Key::Clear,Key::Digit(1),Key::BitStep(false),Key::BitBack,Key::ToCalculator]{c.apply(key);}
    assert_eq!(c.value,value);assert_eq!(c.bit,Some(index));assert!(c.transfer_value().is_none());
    c.apply(Key::BitOpsBack);assert_eq!(c,before);c.apply(Key::BitStep(false));
   }
  }
 }
 #[test]fn editable_bit_operations_require_review_and_single_recovery_preserves_exact_word(){
  for value in [0,1,0x80000001,0x55aa55aa,u32::MAX]{
   for index in 0..32u8{
    for op in [BitOperation::Set,BitOperation::Clear,BitOperation::Flip]{
     let mut c=Converter::seeded(value);c.apply(Key::RadixReview);c.apply(Key::ByteReview);c.apply(Key::BitInspect);
     for _ in 0..index{c.apply(Key::BitStep(false));}
     c.apply(Key::BitOps);c.apply(Key::BitEdit);
     let initial=c;let mask=1u32<<index;
     let expected=match op{BitOperation::Set=>value|mask,BitOperation::Clear=>value&!mask,BitOperation::Flip=>value^mask};
     assert_eq!(c.enabled(Key::BitChoose(op)),expected!=value);
     c.apply(Key::BitApply);assert_eq!(c,initial);
     c.apply(Key::BitChoose(op));
     if expected==value{assert_eq!(c,initial);continue;}
     assert_eq!(c.bit_candidate(),Some((index,expected,op.label())));
     assert_eq!(c.value,value);
     for key in [Key::Digit(1),Key::Clear,Key::BitStep(false),Key::ToCalculator,Key::BitEditBack]{c.apply(key);}
     assert_eq!(c.value,value);assert!(c.transfer_value().is_none());
     c.apply(Key::BitCancel);assert_eq!(c,initial);
     c.apply(Key::BitChoose(op));c.apply(Key::BitApply);
     assert_eq!(c.value,expected);assert_eq!(c.bit,Some(index));assert_eq!(c.mode,Mode::Decimal);
     assert!(c.enabled(Key::BitRecover));c.apply(Key::BitRecover);
     assert_eq!(c.bit_candidate(),Some((index,value,b"UNDO BIT EDIT".as_slice())));assert_eq!(c.value,expected);
     c.apply(Key::BitCancel);assert_eq!(c.value,expected);
     c.apply(Key::BitRecover);c.apply(Key::BitApply);assert_eq!(c.value,value);
     c.apply(Key::BitRecover);assert_eq!(c.bit_candidate(),Some((index,expected,b"REDO BIT EDIT".as_slice())));
     c.apply(Key::BitApply);assert_eq!(c.value,expected);
     // An actual input edit clears the sole local bit recovery.
     for key in [Key::BitEditBack,Key::BitOpsBack,Key::BitBack,Key::BackBytes,Key::BackReview,Key::Clear]{c.apply(key);}
     assert!(c.bit_change.is_none());assert_eq!(c.value,0);
    }
   }
  }
  // Negative Calculator history is an inspection, never an editable word.
  for value in [0x80000000,u32::MAX]{
   let mut c=Converter::seeded_bit_review(value);c.apply(Key::ByteReview);c.apply(Key::BitInspect);c.apply(Key::BitOps);
   let before=c;
   for key in [Key::BitEdit,Key::BitChoose(BitOperation::Flip),Key::BitApply,Key::BitRecover,Key::Clear]{c.apply(key);}
   assert_eq!(c,before);assert_eq!(c.choices(false).len(),2);assert!(!c.enabled(Key::BitEdit));
   for key in [Key::BitOpsBack,Key::BitBack,Key::BackBytes,Key::BackReview,Key::Clear]{c.apply(key);}
   assert_eq!(c.value,value);assert!(c.transfer_value().is_none());
  }
 }
 #[test]fn native_bit_edit_confirmation_is_cancel_focused_and_exact_at_both_sizes(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut m=fixture(w,h);route_for(&mut m,b"binary");let windows=m.frame.windows;
    m.converter=Converter::seeded(0x80000001);m.converter.apply(Key::RadixReview);
    m.converter.apply(Key::ByteReview);m.converter.apply(Key::BitInspect);m.converter.apply(Key::BitEdge(true));
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let footer=h-if large{56}else{62};
    click(&mut m,310,h-274);click(&mut m,100,footer);
    assert_eq!(m.converter.bit_edit,Some(BitEdit::Choose));assert_eq!(m.launcher_focus,Some(0));
    click(&mut m,190,h-144);assert_eq!(m.launcher_focus,Some(0));
    assert_eq!(m.converter.bit_candidate(),Some((31,1,b"CLEAR BIT".as_slice())));
    pointer(&mut m,w-8,h/2,false);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (off,label) in [(254,b"REVIEW BIT EDIT".as_slice()),(231,b"CLEAR BIT"),(208,b"BIT 31 CURRENT HEX"),
                          (185,b"80000001"),(162,b"PROPOSED HEX"),(139,b"1")]{
      let sx=if large&&label.len()*18<=306{3}else{2};let sy=if large{3}else{2};
      for dy in 0..7*sy{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..306{
        let i=dx/(6*sx);let bit=dx%(6*sx);
        let expected=i<label.len()&&bit<5*sx&&font::glyph(label[i])[dy/sy]&(1<<(4-bit/sx))!=0;
        assert_eq!(pixels[42+dx]==ink,expected,"bit edit {label:?} {w} {dy} {dx}");
       }
      }
     }
    }
    m.control(b"U9").unwrap();m.control(b"K\n").unwrap();
    assert_eq!(m.converter.value,0x80000001);assert_eq!(m.converter.bit_edit,Some(BitEdit::Choose));
    click(&mut m,190,h-144);click(&mut m,100,footer);assert_eq!(m.converter.value,1);
    click(&mut m,100,h-104);assert_eq!(m.converter.bit_candidate(),Some((31,0x80000001,b"UNDO BIT EDIT".as_slice())));
    click(&mut m,100,footer);assert_eq!(m.converter.value,0x80000001);
    click(&mut m,100,h-104);click(&mut m,100,footer);assert_eq!(m.converter.value,1);
    assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
    m.control(b"U\0").unwrap();assert_eq!(m.converter,Converter::new());
   }
  }
 }
 #[test]fn bit_position_inspection_keyboard_pointer_and_exact_pixels(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut m=fixture(w,h);route_for(&mut m,b"binary");
    for &byte in b"2147483649i"{m.control(&[b'U',byte]).unwrap();}
    click(&mut m,310,h-186);let original=m.converter;
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let y=h-if large{56}else{62};
    click(&mut m,227,y);
    m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(1));
    m.control(b"K\n").unwrap();assert_eq!(m.converter.bit,Some(0));
    for _ in 0..31{click(&mut m,205,y);}
    assert_eq!(m.converter.bit,Some(31));
    let edge_y=h-if large{92}else{94};
    assert!(!m.converter.enabled(Key::BitEdge(true)));
    click(&mut m,100,edge_y);assert_eq!(m.converter.bit,Some(0));
    assert!(!m.converter.enabled(Key::BitEdge(false)));
    click(&mut m,270,edge_y);assert_eq!(m.converter.bit,Some(31));
    pointer(&mut m,w-8,h/2,false);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (offset,label) in [(231,b"31".as_slice()),(179,b"1"),(127,b"80000000")]{
      let scale=if large{3}else{2};
      for dy in 0..7*scale{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..306{
        let i=dx/(6*scale);let bit=dx%(6*scale);
        let expected=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/scale]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[42+dx]==ink,expected,"bit position {label:?} {w} {dy} {dx}");
       }
      }
     }
    }
    let before=m.converter;click(&mut m,310,h-274);assert!(m.converter.bit_ops);
    for &byte in b"9xni"{m.control(&[b'U',byte]).unwrap();}assert_eq!(m.converter.value,before.value);
    pointer(&mut m,w-8,h/2,false);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (offset,label) in [(254,b"SET BIT HEX".as_slice()),(231,b"80000001"),(202,b"CLEAR BIT HEX"),(179,b"1"),(150,b"FLIP BIT HEX"),(127,b"1")]{
      let scale=if large{3}else{2};
      for dy in 0..7*scale{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..306{let i=dx/(6*scale);let bit=dx%(6*scale);
        let expected=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/scale]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[42+dx]==ink,expected,"bit operation {label:?} {w} {dy} {dx}");
       }
      }
     }
    }
    click(&mut m,310,y);assert_eq!(m.converter,before);assert_eq!(m.launcher_focus,Some(5));
    click(&mut m,310,y);assert_eq!(m.launcher_focus,Some(1));assert!(m.converter.bytes);
    click(&mut m,310,y);assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(2));
   }
  }
 }
 #[test]fn extracted_unsigned_field_requires_explicit_review_and_reuses_exact_word_recovery(){
  for word in [0,1,0x80000001,0x12345678,u32::MAX]{
   for index in [0,8,16,31]{
    let mut c=Converter::seeded(word);
    for key in [Key::RadixReview,Key::ByteReview,Key::BitInspect,Key::BitOps]{c.apply(key);}
    c.bit=Some(index);c.apply(Key::BitRange);
    let expected=(word>>index)&1;
    let origin=c;
    assert_eq!(c.enabled(Key::RangeExtract),expected!=word);
    c.apply(Key::RangeApply);assert_eq!(c,origin);
    c.apply(Key::RangeExtract);
    if expected==word{assert_eq!(c,origin);continue;}
    assert!(c.range_review);
    for key in [Key::Clear,Key::Digit(9),Key::RangeMove(true,true),Key::RangeBack,Key::BitApply,Key::ToCalculator]{
     let before=c;c.apply(key);assert_eq!(c,before);
    }
    c.apply(Key::RangeCancel);assert_eq!(c,origin);
    c.apply(Key::RangeExtract);c.apply(Key::RangeApply);
    assert_eq!(c.value,expected);assert_eq!(c.bit_edit,Some(BitEdit::Choose));assert!(c.range.is_none());
    c.apply(Key::BitRecover);assert_eq!(c.bit_candidate(),Some((index,word,b"UNDO EXTRACT".as_slice())));
    c.apply(Key::BitCancel);assert_eq!(c.value,expected);
    c.apply(Key::BitRecover);c.apply(Key::BitApply);assert_eq!(c.value,word);
    c.apply(Key::BitRecover);assert_eq!(c.bit_candidate(),Some((index,expected,b"REDO EXTRACT".as_slice())));
    c.apply(Key::BitApply);assert_eq!(c.value,expected);
   }
  }
  let mut locked=Converter::seeded_bit_review(u32::MAX);
  for key in [Key::ByteReview,Key::BitInspect,Key::BitOps,Key::BitRange]{locked.apply(key);}
  let before=locked;assert!(!locked.enabled(Key::RangeExtract));assert_eq!(locked.choices(false).len(),7);
  for key in [Key::RangeExtract,Key::RangeApply,Key::BitRecover]{locked.apply(key);}
  assert_eq!(locked,before);
 }
 #[test]fn native_field_extraction_keeps_original_bit_focus_and_exact_cancel_and_recovery_pixels(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut m=fixture(w,h);route_for(&mut m,b"binary");let windows=m.frame.windows;
    m.converter=Converter::seeded(0x80000001);m.converter.apply(Key::RadixReview);
    for key in [Key::ByteReview,Key::BitInspect,Key::BitEdge(true),Key::BitOps]{m.converter.apply(key);}
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let footer=h-if large{56}else{62};
    click(&mut m,227,footer);
    click(&mut m,100,h-124);click(&mut m,100,h-96);
    click(&mut m,270,h-124);click(&mut m,100,footer);
    assert_eq!(m.converter.range.unwrap().endpoints(),(0,30));
    let exact=m.converter;
    click(&mut m,298,h-96);
    assert!(m.converter.range_review);assert_eq!(m.launcher_focus,Some(0));
    pointer(&mut m,w-8,h/2,false);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (off,label) in [(254,b"REVIEW EXTRACT".as_slice()),(231,b"CURRENT HEX"),(208,b"80000001"),(185,b"PROPOSED HEX"),(162,b"1")]{
      let width=306;let x=42;let sx=if large&&label.len()*18<=width{3}else{2};let sy=if large{3}else{2};
      for dy in 0..7*sy{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..width{let i=dx/(6*sx);let bit=dx%(6*sx);
        let expected=i<label.len()&&bit<5*sx&&font::glyph(label[i])[dy/sy]&(1<<(4-bit/sx))!=0;
        assert_eq!(pixels[x+dx]==ink,expected,"extract {label:?} {w} {dy} {dx}");
       }
      }
     }
    }
    m.control(b"K\n").unwrap();assert_eq!(m.converter,exact);assert_eq!(m.launcher_focus,Some(7));
    click(&mut m,298,h-96);click(&mut m,100,footer);
    assert_eq!(m.converter.value,1);assert_eq!(m.converter.bit,Some(31));
    assert!(m.converter.range.is_none());
    for desired in [0x80000001,1,0x80000001]{
     click(&mut m,100,h-104);assert_eq!(m.converter.bit_edit,Some(BitEdit::Recover));
     click(&mut m,100,footer);assert_eq!(m.converter.value,desired);assert_eq!(m.converter.bit,Some(31));
    }
    click(&mut m,310,footer);assert!(m.converter.bit_ops);assert_eq!(m.converter.bit,Some(31));
    assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
   }
  }
 }
 #[test]fn bit_range_review_supports_real_keyboard_pointer_and_preserves_full_word(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut m=fixture(w,h);route_for(&mut m,b"binary");let windows=m.frame.windows;
    m.converter=Converter::seeded(0x80000001);m.converter.apply(Key::RadixReview);
    for key in [Key::ByteReview,Key::BitInspect,Key::BitEdge(true),Key::BitOps]{m.converter.apply(key);}
    let original=m.converter;
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let footer=h-if large{56}else{62};
    click(&mut m,227,footer);assert_eq!(m.launcher_focus,Some(0));
    assert_eq!(m.converter.range.unwrap().endpoints(),(31,31));
    assert_eq!(m.converter.range.unwrap().inspect(original.value).signed,-1);
    click(&mut m,100,h-124);click(&mut m,100,h-96);
    assert_eq!(m.converter.range.unwrap().endpoints(),(0,31));
    assert_eq!(m.converter.range_high(),Some(false));
    pointer(&mut m,w-8,h/2,false);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (x,off,width,label) in [(42,254,306,b"BIT RANGE REVIEW".as_slice()),
       (42,231,306,b"LOW 00 HIGH 31 WIDTH 32"),(42,208,96,b"MASK HEX"),(138,208,204,b"FFFFFFFF"),
       (42,185,96,b"U DEC"),(138,185,204,b"2147483649"),(42,162,96,b"S DEC"),(138,162,204,b"-2147483647")]{
      let sx=if large&&label.len()*18<=width{3}else{2};let sy=if large{3}else{2};
      for dy in 0..7*sy{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..width{let i=dx/(6*sx);let bit=dx%(6*sx);
        let expected=i<label.len()&&bit<5*sx&&font::glyph(label[i])[dy/sy]&(1<<(4-bit/sx))!=0;
        assert_eq!(pixels[x+dx]==ink,expected,"range {label:?} {w} {dy} {dx}");
       }
      }
     }
    }
    click(&mut m,270,h-124);click(&mut m,100,footer);
    assert_eq!(m.converter.range.unwrap().endpoints(),(0,30));
    m.control(b"K\n").unwrap();assert_eq!(m.converter.range.unwrap().endpoints(),(0,29));
    m.control(b"U9").unwrap();m.control(b"Ux").unwrap();
    assert_eq!(m.converter.value,original.value);assert!(m.converter.transfer_value().is_none());
    click(&mut m,310,footer);assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(2));
    assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
   }
  }
  let mut signed=Converter::seeded_bit_review(0x80000001);
  for key in [Key::ByteReview,Key::BitInspect,Key::BitOps]{signed.apply(key);}
  let before=signed;signed.apply(Key::BitRange);
  assert!(signed.range.is_some());assert!(!signed.enabled(Key::BitEdit));
  signed.apply(Key::RangeEndpoint(true));signed.apply(Key::RangeMove(true,true));
  assert_eq!(signed.range.unwrap().inspect(signed.value).signed,-2147483647);
  signed.apply(Key::BitApply);assert_eq!(signed.value,before.value);
  signed.apply(Key::RangeBack);assert_eq!(signed,before);
 }
 #[test]fn swap_preview_preserves_typed_word_across_two_exact_orders(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);route_for(&mut m,b"binary");
   m.converter=Converter::seeded_bit_review(0x0102abff);m.converter.apply(Key::ByteReview);
   let original=m.converter;let windows=m.frame.windows;
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    click(&mut m,318,h-274);assert!(m.converter.swapped);assert_eq!(m.launcher_focus,Some(0));
    for key in [Key::Clear,Key::Digit(9),Key::BackBytes,Key::WordReview,Key::ToCalculator]{m.converter.apply(key);}
    assert_eq!(m.converter.value,original.value);assert!(m.converter.transfer_value().is_none());
    pointer(&mut m,w-8,h/2,false);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     let byte_total=0xffab0201u32;let word_total=0xabff0102u32;
     for (offset,value,hex) in [(206,byte_total,b"FFAB0201".as_slice()),(134,word_total,b"ABFF0102")]{
      let mut digits=[0;10];let n=numeric::put_decimal(&mut digits,value);
      for (off,label) in [(offset,&digits[..n]),(offset-24,hex)]{
       let scale=if large&&label.len()*18<=204{3}else{2};
       for dy in 0..if large{21}else{14}{
        let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
        for dx in 0..204{let i=dx/(6*scale);let bit=dx%(6*scale);let expected=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
         assert_eq!(pixels[138+dx]==ink,expected,"swap preview {label:?} {w} {dy} {dx}");}
       }
      }
     }
    }
    m.control(b"K\n").unwrap();assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(3));
   }
   assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]fn word_half_review_keeps_exact_source_and_returns_to_byte_view(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);route_for(&mut m,b"binary");
   m.converter=Converter::seeded_bit_review(0x80000001);m.converter.apply(Key::ByteReview);
   let original=m.converter;let windows=m.frame.windows;
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    click(&mut m,227,h-60);assert!(m.converter.words);assert_eq!(m.launcher_focus,Some(0));
    for key in [Key::Digit(9),Key::Clear,Key::BackBytes,Key::BitInspect,Key::ToCalculator]{m.converter.apply(key);}
    assert_eq!(m.converter.value,0x80000001);assert!(m.converter.transfer_value().is_none());
    pointer(&mut m,w-8,h/2,false);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (x,offset,width,label) in [(42,254,306,b"16 BIT WORD HALVES".as_slice()),(42,230,306,b"HIGH WORD"),(138,206,204,b"32768"),(138,182,204,b"8000"),(42,158,306,b"LOW WORD"),(138,134,204,b"1"),(138,110,204,b"1")]{
      let scale=if large&&label.len()*18<=width{3}else{2};
      for dy in 0..if large{21}else{14}{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..width{let i=dx/(6*scale);let bit=dx%(6*scale);let expected=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[x+dx]==ink,expected,"word half {label:?} {w} {dy} {dx}");}
      }
     }
    }
    click(&mut m,145,h-60);assert!(m.converter.signed_words);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     pointer(&mut m,w-8,h/2,false);
     for (x,offset,width,label) in [(42,254,306,b"SIGNED WORD HALVES".as_slice()),(138,206,204,b"-32768"),(138,182,204,b"8000"),(138,134,204,b"1"),(138,110,204,b"1")]{
      let scale=if large&&label.len()*18<=width{3}else{2};
      for dy in 0..if large{21}else{14}{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..width{let i=dx/(6*scale);let bit=dx%(6*scale);let expected=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[x+dx]==ink,expected,"signed word half {label:?} {w} {dy} {dx}");}
      }
     }
    }
    // Explicit Back restores the exact byte view even when signed mode remains selected.
    click(&mut m,310,h-60);assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(2));
   }
   assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]fn byte_order_review_preserves_unsigned_value_and_returns_to_exact_review(){
  assert_eq!(byte_labels(0x0102ABFFu32.to_be_bytes()),*b"01 02 AB FF");
  assert_eq!(byte_labels(0x0102ABFFu32.to_le_bytes()),*b"FF AB 02 01");
  assert_eq!(byte_labels(0u32.to_be_bytes()),*b"00 00 00 00");
  assert_eq!(byte_labels(u32::MAX.to_be_bytes()),*b"FF FF FF FF");
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);route_for(&mut m,b"binary");let windows=m.frame.windows;
   for &byte in b"2147483649i"{m.control(&[b'U',byte]).unwrap();}
   click(&mut m,310,h-186);let original=m.converter;assert!(original.review);
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    click(&mut m,227,h-60);assert!(m.converter.bytes);
    for &byte in b"1xnhitF"{m.control(&[b'U',byte]).unwrap();}
    assert_eq!(m.converter.value,original.value);assert_eq!(m.converter.mode,original.mode);
    assert!(m.converter.transfer_value().is_none());
    pointer(&mut m,w-8,h/2,false);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (offset,label) in [(254,b"BYTE ORDER VIEW".as_slice()),(230,b"BIG ENDIAN"),(202,b"80 00 00 01"),(174,b"LITTLE ENDIAN"),(146,b"01 00 00 80"),(118,b"NO MEMORY READ")]{
      let scale=if large&&label.len()*18<=306{3}else{2};
      for dy in 0..if large{21}else{14}{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..306{let i=dx/(6*scale);let bit=dx%(6*scale);let expected=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[42+dx]==ink,expected,"byte order {label:?} {w} {dy} {dx}");}
      }
     }
    }
    m.control(b"K\n").unwrap();assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(2));
   }
   assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
  }
 }
 #[test]fn binary_review_is_read_only_and_returns_exact_input_and_focus(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route_for(&mut m,b"binary");
   for &byte in b"2147483649i"{m.control(&[b'U',byte]).unwrap();}
   let original=m.converter;
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(REVIEW_ENTRY));
   m.control(b"K\n").unwrap();assert!(m.converter.review);assert_eq!(m.launcher_focus,Some(0));
   for &byte in b"10nhxtF"{m.control(&[b'U',byte]).unwrap();}
   assert_eq!(m.converter.value,original.value);assert_eq!(m.converter.mode,Mode::Binary);
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (offset,label) in [(226,b"2147483649".as_slice()),(198,b"-2147483647"),(170,b"80000001"),(142,b"2"),(114,b"30")]{
     for dy in 0..14{
      let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..144{let i=dx/12;let bit=dx%12;let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
       assert_eq!(pixels[150+dx]==ink,expected,"bit review {label:?} {w} {dy} {dx}");}
     }
    }
   }
   m.control(b"K\n").unwrap();assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(REVIEW_ENTRY));
   click(&mut m,310,h-186);assert!(m.converter.review);
   click(&mut m,310,h-62);assert_eq!(m.converter,original);
   m.control(b"Ux").unwrap();for _ in 0..33{m.control(b"U1").unwrap();}
   assert!(m.converter.invalid);click(&mut m,310,h-186);assert!(!m.converter.review);
   m.control(b"U\x08").unwrap();assert_eq!(m.converter.value,u32::MAX);
   click(&mut m,310,h-186);assert!(m.converter.review);
   m.control(b"U\0").unwrap();assert_eq!(m.converter,Converter::new());
  }
 }
 #[test]fn all_radices_review_exact_unsigned_and_octals_preserves_input(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;route_for(&mut m,b"octal");
   for &byte in b"4294967295"{m.control(&[b'U',byte]).unwrap();}
   let original=m.converter;
   for _ in 0..DECIMAL_CHOICES.len(){
    if m.launcher_focus==Some(REVIEW_ENTRY){break;}
    m.control(b"K\t").unwrap();
   }
   assert_eq!(m.launcher_focus,Some(REVIEW_ENTRY));
   m.control(b"K\n").unwrap();assert!(m.converter.review);assert_eq!(m.launcher_focus,Some(0));
   for &byte in b"0xnhitF"{m.control(&[b'U',byte]).unwrap();}
   assert_eq!(m.converter.value,original.value);assert_eq!(m.converter.mode,Mode::Decimal);
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (offset,label) in [(226,b"4294967295".as_slice()),(198,b"FFFFFFFF"),(170,b"37777777777"),(142,b"1111111111111111"),(114,b"1111111111111111")]{
     for dy in 0..14{
      let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..192{let i=dx/12;let bit=dx%12;let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
       assert_eq!(pixels[138+dx]==ink,expected,"radices review {label:?} {w} {dy} {dx}");}
     }
    }
   }
   m.control(b"K\n").unwrap();assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(REVIEW_ENTRY));
   m.control(b"U1").unwrap();assert!(m.converter.invalid);
   click(&mut m,310,h-186);assert!(!m.converter.review);
   m.control(b"U\x08").unwrap();assert_eq!(m.converter,original);
   click(&mut m,310,h-186);assert!(m.converter.review);click(&mut m,310,h-62);
   assert_eq!(m.converter,original);assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
  }
 }
 #[test]fn time_review_exact_days_read_only_and_recovery(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route_for(&mut m,b"duration");
   for &byte in b"4294967295t"{m.control(&[b'U',byte]).unwrap();}
   let original=m.converter;
   for _ in 0..CHOICES.len(){if m.launcher_focus==Some(REVIEW_ENTRY){break;}m.control(b"K\t").unwrap();}
   assert_eq!(m.launcher_focus,Some(REVIEW_ENTRY));
   m.control(b"K\n").unwrap();assert!(m.converter.review);
   for &byte in b"10nhxFi"{m.control(&[b'U',byte]).unwrap();}
   assert_eq!(m.converter.value,original.value);assert_eq!(m.converter.mode,Mode::Time);
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (offset,label) in [(226,b"4294967295".as_slice()),(198,b"49710"),(170,b"6"),(142,b"28"),(114,b"15")]{
     for dy in 0..14{
      let mut pixels=vec![0;usize::from(w)];m.render_row(h-offset+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..144{let i=dx/12;let bit=dx%12;let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
       assert_eq!(pixels[150+dx]==ink,expected,"duration review {label:?} {w} {dy} {dx}");}
     }
    }
   }
   m.control(b"K\n").unwrap();assert_eq!(m.converter,original);assert_eq!(m.launcher_focus,Some(REVIEW_ENTRY));
   m.control(b"U1").unwrap();assert!(m.converter.invalid);
   click(&mut m,310,h-186);assert!(!m.converter.review);
   m.control(b"U\x08").unwrap();click(&mut m,310,h-186);assert!(m.converter.review);
   click(&mut m,310,h-62);assert_eq!(m.converter,original);
   m.control(b"Ux").unwrap();click(&mut m,310,h-186);assert!(m.converter.review);
   assert_eq!(m.converter.value,0);m.control(b"U\0").unwrap();assert_eq!(m.converter,Converter::new());
  }
 }
 #[test]fn converter_exact_pixels_at_both_sizes_and_masks(){
  for (w,h,mask,contrast) in [(640,480,[0xff0000,0xff00,0xff],false),(1280,800,[0xff,0xff00,0xff0000],true)]{
   let mut m=fixture(w,h);route(&mut m);m.access=if contrast{HIGH_CONTRAST|STRONG_FOCUS}else{0};
   for (x,y) in [(150,124),(150,155),(150,155)]{click(&mut m,x,h-y);}
   pointer(&mut m,w-8,h/2,false);
   let ink=if contrast{0xffffff}else{(mask[0]/255)*38|(mask[1]/255)*53|(mask[2]/255)*80};
   for (x,y,count,label) in [(42,h-254,132,b"DEC INPUT".as_slice()),(174,h-254,132,b"255"),(42,h-236,72,b"HEX"),(114,h-236,228,b"FF"),(42,h-218,300,b"LIVE U32 CONVERSION")]{
    for dy in 0..14{
     let mut pixels=vec![0;usize::from(w)];m.render_row(y+dy as u16,&mut pixels,mask,|_,_,_|Some(())).unwrap();
     for dx in 0..count{let i=dx/12;let bit=dx%12;
      let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
      assert_eq!(pixels[x+dx]==ink,expected,"{w} {x} {dy} {dx}");
     }
    }
   }
  }
 }
}
