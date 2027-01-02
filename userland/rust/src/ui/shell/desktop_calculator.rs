//! Session-only, bounded native calculator. No input is dispatched to an app.
#[path="../shared/integer_calculator.rs"]
mod arithmetic;
pub(super) use arithmetic::{Operator,ArithmeticError};
use arithmetic::{calculate,decimal};
use super::{LauncherAction,LauncherChoice,SceneRow,SettingsPage};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Key{Digit(u8),Op(Operator),Sign,Delete,Clear,ClearEntry,CancelOp,Equal}
impl Key{
 pub(super) fn physical(byte:u8)->Option<Self>{Some(match byte{
  b'0'..=b'9'=>Self::Digit(byte-b'0'),
  b'+'=>Self::Op(Operator::Add),b'-'=>Self::Op(Operator::Sub),
  b'*'=>Self::Op(Operator::Mul),b'/'=>Self::Op(Operator::Div),
  b'%'=>Self::Op(Operator::Rem),b'='=>Self::Equal,
  b's'=>Self::Sign,b'x'=>Self::Clear,b'e'=>Self::ClearEntry,b'c'=>Self::CancelOp,8|127=>Self::Delete,
  _=>return None,
 })}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum HistoryPage{List,Summary,Stats,Detail(u8),Division(u8),Remainder(u8),ConfirmRemove(u8),ConfirmClear,Memory,MemoryHistory,MemoryConfirm(u8)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum HistoryAction{Open,Select(u8),Back,Use,Replay,Convert,ViewBits,ToCapacity,Clear,CancelClear,ConfirmClear,Remove,CancelRemove,ConfirmRemove,UndoRemove,MemoryOpen,MemoryStore,MemoryRecall,MemoryAdd,MemorySub,MemoryClear,MemoryUndo,MemoryRedo,MemoryHistory,MemoryHistoryBack,MemoryConfirm,MemoryCancel,MemoryHistoryAdd,MemoryHistorySub,Summary,SummaryBack,Stats,StatsBack,Division,DivisionBack}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Record{a:i32,op:Operator,b:i32,result:i32}
impl Record{
 fn division_identity(self)->Option<(i32,i32)>{
  let quotient=self.a.checked_div(self.b)?;
  let remainder=self.a.checked_rem(self.b)?;
  let expected=match self.op{Operator::Div=>quotient,Operator::Rem=>remainder,_=>return None};
  (expected==self.result).then_some((quotient,remainder))
 }
}
/// Exact interpretation of a committed integer division. The signed
/// quotient/remainder retain the calculator's existing truncation rule;
/// the reduced rational and bounded decimal are read-only explanations.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct DivisionReview{
 quotient:i32,remainder:i32,numerator:i64,denominator:u64,
 decimal:[u8;24],len:usize,exact:bool,
}
impl DivisionReview{
 fn from_record(record:Record)->Option<Self>{
  let (quotient,remainder)=record.division_identity()?;
  let (a,b)=(u64::from(record.a.unsigned_abs()),u64::from(record.b.unsigned_abs()));
  let negative=record.a!=0&&((record.a<0)!=(record.b<0));
  let (numerator,denominator)=reduced_ratio(i64::from(record.a),i64::from(record.b))?;
  // u64 holds the unsigned magnitudes, including abs(i32::MIN).
  // The remainder is strictly smaller than b, so multiplying by 10
  // cannot overflow; do not round or claim a truncated decimal is exact.
  let (whole,n)=super::desktop_capacity::decimal(a/b);
  let mut decimal=[0;24];let mut len=usize::from(negative);
  if negative{decimal[0]=b'-';}
  decimal[len..len+n].copy_from_slice(&whole[..n]);len+=n;
  let mut rem=a%b;
  if rem!=0{
   decimal[len]=b'.';len+=1;
   for _ in 0..8{
    rem*=10;decimal[len]=b'0'+(rem/b) as u8;len+=1;rem%=b;
    if rem==0{break;}
   }
  }
  Some(Self{quotient,remainder,numerator,denominator,decimal,len,exact:rem==0})
 }
 fn decimal(&self)->&[u8]{&self.decimal[..self.len]}
}
const HISTORY:usize=4;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Calculator {
 entry:i32,typed:bool,negative:bool,result:bool,invalid_entry:bool,
 first:Option<(i32,Operator)>,repeat:Option<(Operator,i32)>,status:&'static [u8],
 history:[Option<Record>;HISTORY],
 removed:Option<(u8,Record)>,
 memory:Option<i32>,memory_undo:Option<Option<i32>>,memory_redo:Option<Option<i32>>,memory_status:&'static [u8],
}
impl Calculator{
 pub(super) const fn new()->Self{Self{entry:0,typed:false,negative:false,result:false,invalid_entry:false,first:None,repeat:None,status:b"ENTER A NUMBER",history:[None;HISTORY],removed:None,memory:None,memory_undo:None,memory_redo:None,memory_status:b"SESSION ONLY"}}
 fn reset_entry(&mut self){self.entry=0;self.typed=false;self.negative=false;self.result=false;self.invalid_entry=false;self.repeat=None;}
 pub(super) fn apply(&mut self,key:Key){
  // Reject the whole pending entry after an unrepresentable digit or sign;
  // never compute from an unnoticed truncated number.
  if self.invalid_entry&&!matches!(key,Key::Clear|Key::ClearEntry|Key::Delete){
   self.status=ArithmeticError::Overflow.label();return;
  }
  match key{
   Key::Clear=>{self.reset_entry();self.first=None;self.status=b"ENTER A NUMBER";},
   Key::ClearEntry=>{
    // Keep the staged left operand, history and memory. A rejected right
    // operand must be discarded in full, not silently truncated.
    self.reset_entry();
    self.status=if self.first.is_some(){b"ENTER SECOND NUMBER"}else{b"ENTER A NUMBER"};
   },
   Key::CancelOp=>{
    // Only an empty, valid right-side register can cancel the operator.
    // An unfinished right operand must be explicitly cleared first.
    if self.can_cancel_op(){
     let (left,_)=self.first.take().unwrap();
     self.reset_entry();self.entry=left;self.typed=true;self.negative=left<0;
     self.status=b"OPERATOR CANCELED";
    }
   },
   Key::Digit(d) if d<=9=>{
    if self.result{self.reset_entry();}
    let next=self.entry.checked_mul(10).and_then(|v|if self.negative{v.checked_sub(i32::from(d))}else{v.checked_add(i32::from(d))});
    if let Some(n)=next{self.entry=n;self.typed=true;self.status=if self.first.is_some(){b"PRESS EQUAL"}else{b"CHOOSE AN OPERATOR"};}
    else{self.invalid_entry=true;self.status=ArithmeticError::Overflow.label();}
   },
   Key::Digit(_)=>{},
   Key::Sign=>{
    self.repeat=None;
    if let Some(n)=self.entry.checked_neg(){self.entry=n;self.negative=!self.negative;self.result=false;self.status=if self.typed{if self.first.is_some(){b"PRESS EQUAL"}else{b"CHOOSE AN OPERATOR"}}else if self.first.is_some(){b"ENTER SECOND NUMBER"}else{b"ENTER A NUMBER"};}
    else{self.invalid_entry=true;self.status=ArithmeticError::Overflow.label();}
   },
   Key::Delete=>{
    self.repeat=None;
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
     (Some((a,op)),true)=>self.finish(a,op,self.entry,false),
     (Some(_),false)=>self.status=b"ENTER SECOND NUMBER",
     (None,true) if self.result&&self.repeat.is_some()=>{
      let (op,b)=self.repeat.unwrap();
      self.finish(self.entry,op,b,true);
     },
     (None,_)=>self.status=b"CHOOSE AN OPERATOR",
    }
   },
  }
 }
 pub(super) fn can_cancel_op(self)->bool{
  self.first.is_some()&&!self.typed&&!self.negative&&!self.invalid_entry
 }
 pub(super) fn choices(self)->&'static [LauncherChoice]{
  if self.can_cancel_op(){&CANCEL_OP_CHOICES}else{&CHOICES}
 }
 fn finish(&mut self,a:i32,op:Operator,b:i32,repeated:bool){
  match calculate(a,op,b){
   Ok(n)=>{
    self.removed=None;self.history.copy_within(..HISTORY-1,1);
    self.history[0]=Some(Record{a,op,b,result:n});
    self.first=None;self.repeat=Some((op,b));self.entry=n;self.typed=true;
    self.negative=n<0;self.result=true;
    self.status=if repeated{b"REPEAT RESULT"}else{b"RESULT"};
   },
   Err(error)=>self.status=error.label(),
  }
 }
 pub(super) fn has_record(self,slot:u8)->bool{
  self.history.get(usize::from(slot)).is_some_and(Option::is_some)
 }
 fn division_record(self,slot:u8)->Option<Record>{
  let record=self.history.get(usize::from(slot)).copied().flatten()?;
  // Test validity without constructing the decimal in per-scanline menus.
  record.division_identity().is_some().then_some(record)
 }
 fn can_review_division(self,slot:u8)->bool{self.division_record(slot).is_some()}
 pub(super) fn review_remainder(self,slot:u8)->bool{
  self.division_record(slot).is_some_and(|record|record.op==Operator::Rem)
 }
 fn division_review(self,slot:u8)->Option<DivisionReview>{
  DivisionReview::from_record(self.division_record(slot)?)
 }
 pub(super) fn has_history(self)->bool{self.history[0].is_some()}
 /// Summary of retained results only. Four i32 results fit into i64,
 /// so even extreme values never overflow or modify the calculator.
 fn history_summary(self)->Option<(u8,i32,i32,i64)>{
  let summary=summarize_history(&self.history,|record|i64::from(record.result))?;
  Some((summary.count as u8,summary.min as i32,summary.max as i32,summary.total))
 }
 // Each result is i32; signed quotient/remainder fit i32.
 fn history_stats(self)->Option<[i32;6]>{
  Some(history_statistics(&self.history,|record|i64::from(record.result))?.map(|value|value as i32))
 }
 pub(super) fn can_use(self,slot:u8)->bool{
  self.has_record(slot)&&self.import_available()
 }
 pub(super) fn use_record(&mut self,slot:u8)->bool{
  if !self.can_use(slot){return false;}
  let Some(record)=self.history[usize::from(slot)]else{return false;};
  self.entry=record.result;self.typed=true;self.negative=record.result<0;
  self.result=true;self.repeat=None;self.status=b"RESULT LOADED";true
 }
 // Re-stage a completed expression only when the current input is
 // available. A separate Equal is required to append any new record.
 pub(super) fn replay_record(&mut self,slot:u8)->bool{
  if !self.can_use(slot){return false;}
  let Some(record)=self.history[usize::from(slot)]else{return false;};
  self.first=Some((record.a,record.op));self.entry=record.b;
  self.typed=true;self.negative=record.b<0;self.result=false;
  self.invalid_entry=false;self.repeat=None;self.status=b"PRESS EQUAL";
  true
 }
 /// The utility handoff never displaces an unfinished expression,
 /// rejected input, or exclusively typed number. The source is unsigned,
 /// so it must fit the calculator's actual signed width without wrapping.
 pub(super) fn import_available(self)->bool{
  self.first.is_none()&&!self.invalid_entry&&(self.result||(!self.typed&&!self.negative))
 }
 pub(super) fn can_import_unsigned(self,value:u64)->bool{self.import_available()&&i32::try_from(value).is_ok()}
 pub(super) fn import_unsigned(&mut self,value:u64)->bool{
  if !self.can_import_unsigned(value){return false;}
  self.entry=value as i32;self.typed=true;self.negative=false;self.result=true;self.repeat=None;
  self.status=b"CONVERSION LOADED";true
 }
 pub(super) fn converted_value(self,slot:u8)->Option<u32>{
  u32::try_from(self.history.get(usize::from(slot)).copied().flatten()?.result).ok()
 }
 // A signed negative result is not an unsigned magnitude. Only the
 // explicit bit-pattern review action can copy its two's-complement bits.
 pub(super) fn negative_bits(self,slot:u8)->Option<u32>{
  let result=self.history.get(usize::from(slot)).copied().flatten()?.result;
  (result<0).then_some(result as u32)
 }
 pub(super) fn clear_history(&mut self){self.history=[None;HISTORY];self.removed=None;self.repeat=None;}
 pub(super) fn can_undo_remove(self)->bool{self.removed.is_some()}
 pub(super) fn remove_record(&mut self,slot:u8)->bool{remove_history_record(&mut self.history,&mut self.removed,slot)}
 pub(super) fn undo_remove(&mut self)->Option<u8>{restore_history_record(&mut self.history,&mut self.removed)}
 pub(super) fn history_label(self,slot:u8)->Option<([u8;20],usize)>{
  let record=self.history.get(usize::from(slot)).copied().flatten()?;
  let mut out=[0;20];out[..9].copy_from_slice(b"1 RESULT ");out[0]+=slot;
  let (number,n)=decimal(record.result);out[9..9+n].copy_from_slice(&number[..n]);
  Some((out,9+n))
 }
 fn memory_record_preview(self,slot:u8,action:HistoryAction)->Option<i32>{
  let value=self.history.get(usize::from(slot)).copied().flatten()?.result;
  let base=self.memory.unwrap_or(0);
  match action{HistoryAction::MemoryHistoryAdd=>base.checked_add(value),
   HistoryAction::MemoryHistorySub=>base.checked_sub(value),_=>None}
 }
 pub(super) fn memory_update_record(&mut self,slot:u8,action:HistoryAction)->bool{
  let Some(value)=self.memory_record_preview(slot,action)else{return false;};
  self.change_memory(Some(value));self.memory_status=b"MEMORY UPDATED";true
 }
 pub(super) fn memory_store_record(&mut self,slot:u8)->bool{
  let Some(record)=self.history.get(usize::from(slot)).copied().flatten()else{return false;};
  self.change_memory(Some(record.result));self.memory_status=b"MEMORY STORED";true
 }
 pub(super) fn memory_open(&mut self){self.memory_status=b"SESSION ONLY";}
 fn memory_input(self)->Option<i32>{(self.typed&&!self.invalid_entry).then_some(self.entry)}
 fn can_recall(self)->bool{
  self.memory.is_some()&&!self.invalid_entry&&(self.result||(!self.typed&&!self.negative))
 }
 // A previous empty register is distinct from no recovery point.
 fn change_memory(&mut self,next:Option<i32>){
  if self.memory!=next{self.memory_undo=Some(self.memory);self.memory_redo=None;self.memory=next;}
 }
 // Use the identical checked calculation for the read-only focus preview
 // and explicit memory mutation. Empty memory has the existing zero base.
 fn memory_arithmetic(self,action:HistoryAction)->Option<i32>{
  let value=self.memory_input()?;let base=self.memory.unwrap_or(0);
  match action{HistoryAction::MemoryAdd=>base.checked_add(value),
   HistoryAction::MemorySub=>base.checked_sub(value),_=>None}
 }
 pub(super) fn memory_action(&mut self,action:HistoryAction)->bool{
  use HistoryAction as A;
  match action{
   A::MemoryStore=>{
    let Some(value)=self.memory_input()else{return false;};
    self.change_memory(Some(value));self.memory_status=b"MEMORY STORED";true
   },
   A::MemoryAdd|A::MemorySub=>{
    if self.memory_input().is_none(){return false;}
    let next=self.memory_arithmetic(action);
    if let Some(n)=next{self.change_memory(Some(n));self.memory_status=b"MEMORY UPDATED";true}
    else{self.memory_status=b"MEMORY OUT OF RANGE";false}
   },
   A::MemoryRecall=>{
    if !self.can_recall(){return false;}
    let value=self.memory.unwrap();
    self.entry=value;self.typed=true;self.negative=value<0;self.result=self.first.is_none();self.repeat=None;
    self.status=if self.first.is_some(){b"PRESS EQUAL"}else{b"MEMORY LOADED"};
    true
   },
   A::MemoryClear=>{
    if self.memory.is_none(){return false;}
    self.change_memory(None);
    self.memory_status=b"MEMORY CLEARED";true
   },
   A::MemoryUndo=>{
    let Some(previous)=self.memory_undo.take()else{return false;};
    self.memory_redo=Some(self.memory);self.memory=previous;self.memory_status=b"MEMORY RESTORED";true
   },
   A::MemoryRedo=>{
    let Some(next)=self.memory_redo.take()else{return false;};
    self.memory_undo=Some(self.memory);self.memory=next;self.memory_status=b"MEMORY REDONE";true
   },
   _=>false,
  }
 }
 pub(super) fn history_enabled(self,page:HistoryPage,action:HistoryAction)->bool{
  match (page,action){
   (HistoryPage::List|HistoryPage::MemoryHistory,HistoryAction::Select(slot))=>self.has_record(slot),
   (HistoryPage::MemoryConfirm(slot),HistoryAction::MemoryConfirm)=>self.has_record(slot),
   (HistoryPage::MemoryConfirm(slot),action @ (HistoryAction::MemoryHistoryAdd|HistoryAction::MemoryHistorySub))=>self.memory_record_preview(slot,action).is_some(),
   (HistoryPage::Memory,HistoryAction::MemoryHistory)=>self.has_history(),
   (HistoryPage::List,HistoryAction::Clear)|(HistoryPage::ConfirmClear,HistoryAction::ConfirmClear)=>self.has_history(),
   (HistoryPage::Detail(slot),HistoryAction::Use|HistoryAction::Replay)=>self.can_use(slot),
   (HistoryPage::Detail(slot),HistoryAction::Remove)|(HistoryPage::ConfirmRemove(slot),HistoryAction::ConfirmRemove)=>self.has_record(slot),
   (HistoryPage::List,HistoryAction::UndoRemove)=>self.can_undo_remove(),
   (HistoryPage::Detail(slot),HistoryAction::Convert|HistoryAction::ToCapacity)=>self.converted_value(slot).is_some(),
   (HistoryPage::Detail(slot),HistoryAction::ViewBits)=>self.negative_bits(slot).is_some(),
   (HistoryPage::Detail(slot),HistoryAction::Division)=>self.can_review_division(slot),
   (_,HistoryAction::Division)=>false,
   (HistoryPage::Memory,HistoryAction::MemoryStore|HistoryAction::MemoryAdd|HistoryAction::MemorySub)=>self.memory_input().is_some(),
   (HistoryPage::Memory,HistoryAction::MemoryRecall)=>self.can_recall(),
   (HistoryPage::Memory,HistoryAction::MemoryClear)=>self.memory.is_some(),
   (HistoryPage::Memory,HistoryAction::MemoryUndo)=>self.memory_undo.is_some(),
   (HistoryPage::Memory,HistoryAction::MemoryRedo)=>self.memory_redo.is_some(),
   _=>true,
  }
 }
 pub(super) fn draw_history(self,row:&mut SceneRow<'_>,h:i32,ink:u32,page:HistoryPage,focused:Option<HistoryAction>,large:bool){
  // These are the painted content bounds, not input hitboxes. Skip
  // formatting and raster dispatch on rows owned only by the keypad.
  let visible=match page{
   HistoryPage::Summary=>(h-249..h-136).contains(&row.y),
   HistoryPage::Stats|HistoryPage::Division(_)|HistoryPage::Remainder(_)=>(h-249..h-113).contains(&row.y),
   HistoryPage::List|HistoryPage::MemoryHistory=>(h-247..h-if large{226}else{233}).contains(&row.y)||(h-67..h-if large{46}else{53}).contains(&row.y),
   HistoryPage::Detail(_)=>(h-250..h-if large{105}else{109}).contains(&row.y),
   HistoryPage::Memory|HistoryPage::MemoryConfirm(_)=>(h-249..h-if large{160}else{167}).contains(&row.y),
   HistoryPage::ConfirmRemove(_)|HistoryPage::ConfirmClear=>(h-249..h-if large{159}else{166}).contains(&row.y)||(h-67..h-if large{46}else{53}).contains(&row.y),
  };
  if !visible{return;}
  let mut field=|x,offset,span,text:&[u8]|if large{
   super::dock_quick::fitted_label(row,x,h-offset,span,text,true,ink);
  }else{row.text(x,h-offset,text,ink);};
  match page{
   HistoryPage::List=>{
    if !self.has_history(){field(42,247,306,b"NO CALCULATIONS");}
    if !self.can_undo_remove(){field(42,67,133,b"SESSION ONLY");}
   },
   HistoryPage::Summary=>{
    if let Some((count,min,max,total))=self.history_summary(){
     for (offset,label,value) in [(249,b"RESULTS".as_slice(),i32::from(count)),(226,b"MINIMUM",min),(203,b"MAXIMUM",max)]{
      let (digits,n)=decimal(value);field(42,offset,124,label);field(174,offset,174,&digits[..n]);
     }
     field(42,180,124,b"TOTAL");
     let (number,n)=super::desktop_capacity::decimal(total.unsigned_abs());
     let mut signed=[0;21];let start=usize::from(total<0);if start!=0{signed[0]=b'-';}
     signed[start..start+n].copy_from_slice(&number[..n]);field(174,180,174,&signed[..start+n]);
     field(42,157,306,b"LAST 4 RESULTS ONLY");
    }else{field(42,249,306,b"NO CALCULATIONS");}
   },
   HistoryPage::Stats=>{
    if let Some(values)=self.history_stats(){
     for (i,(label,value)) in [b"MEAN INT".as_slice(),b"MEAN REM",b"MEAN DEN",b"MED INT",b"MED REM",b"MED DEN"].into_iter().zip(values).enumerate(){
      let y=249-i as i32*23;let (digits,n)=decimal(value);
      field(42,y,124,label);field(174,y,174,&digits[..n]);
     }
    }else{field(42,249,306,b"NO CALCULATIONS");}
   },
   HistoryPage::MemoryHistory=>{
    if !self.has_history(){field(42,247,306,b"NO CALCULATIONS");}
    field(42,67,306,b"SELECT RESULT TO REVIEW");
   },
   HistoryPage::MemoryConfirm(slot)=>{
    field(42,249,124,b"REGISTER");
    if let Some(value)=self.memory{let (n,len)=decimal(value);field(174,249,174,&n[..len]);}
    else{field(174,249,174,b"EMPTY");}
    field(42,226,124,b"RESULT");
    if let Some(record)=self.history.get(usize::from(slot)).copied().flatten(){
     let (n,len)=decimal(record.result);field(174,226,174,&n[..len]);
    }else{field(174,226,174,b"UNAVAILABLE");}
    if let Some(action @ (HistoryAction::MemoryHistoryAdd|HistoryAction::MemoryHistorySub))=focused{
     if let Some(value)=self.memory_record_preview(slot,action){
      field(42,203,124,if action==HistoryAction::MemoryHistoryAdd{b"ADD TO".as_slice()}else{b"SUB TO"});
      let (n,len)=decimal(value);field(174,203,174,&n[..len]);
     }else{field(42,203,306,b"MEMORY OUT OF RANGE");}
    }else{field(42,203,306,b"STORE REPLACES MEMORY");}
    field(42,181,306,b"CURRENT INPUT KEPT");
   },
   HistoryPage::Detail(slot)=>{
    if let Some(record)=self.history.get(usize::from(slot)).copied().flatten(){
     for (y,label,value) in [(250,b"FIRST".as_slice(),record.a),(202,b"SECOND",record.b),(178,b"RESULT",record.result)]{
      let (number,n)=decimal(value);field(42,y,124,label);field(174,y,174,&number[..n]);
     }
     field(42,226,124,b"OPERATOR");field(174,226,174,record.op.label());
     // The Copy/negative explanation stays left of the separate Convert
     // hit rectangle. The enlarged action explanation ends above it.
     field(42,if large{150}else{143},306,if self.can_use(slot){b"USE RESULT TO START"}else{b"CLEAR CURRENT FIRST"});
     if !self.can_review_division(slot){
      field(42,if large{126}else{123},145,if self.converted_value(slot).is_some(){b"COPY ONLY"}else{b"NEGATIVE"});
     }
    }else{field(42,250,306,b"NO SUCH CALCULATION");}
   },
   HistoryPage::Division(slot)|HistoryPage::Remainder(slot)=>{
    if let Some(review)=self.division_review(slot){
     for (y,label,value) in [(249,b"QUOTIENT".as_slice(),review.quotient),(226,b"REMAINDER",review.remainder)]{
      let (n,len)=decimal(value);field(42,y,124,label);field(174,y,174,&n[..len]);
     }
     let (num,n)=super::desktop_capacity::decimal(review.numerator.unsigned_abs());
     let mut signed=[0;21];let start=usize::from(review.numerator<0);
     if start!=0{signed[0]=b'-';}signed[start..start+n].copy_from_slice(&num[..n]);
     field(42,203,124,b"NUMERATOR");field(174,203,174,&signed[..start+n]);
     let (den,n)=super::desktop_capacity::decimal(review.denominator);
     field(42,180,124,b"DENOM");field(174,180,174,&den[..n]);
     field(42,157,306,if review.exact{b"DECIMAL EXACT"}else{b"DECIMAL TRUNCATED"});
     field(42,134,306,review.decimal());
    }else{field(42,249,306,b"NO DIVISION RECORD");}
   },
   HistoryPage::Memory=>{
    field(42,249,124,b"REGISTER");
    if let Some(value)=self.memory{let (n,len)=decimal(value);field(174,249,174,&n[..len]);}
    else{field(174,249,174,b"EMPTY");}
    field(42,226,124,b"CURRENT");
    if let Some(value)=self.memory_input(){let (n,len)=decimal(value);field(174,226,174,&n[..len]);}
    else{field(174,226,174,b"NONE");}
    // Focus is a read-only inspection of the exact previous register.
    // Never replace the current entry or consume the one-shot undo here.
    if let Some(previous)=self.memory_undo.filter(|_|focused==Some(HistoryAction::MemoryUndo)){
     field(42,203,124,b"UNDO TO");
     if let Some(value)=previous{let (n,len)=decimal(value);field(174,203,174,&n[..len]);}
     else{field(174,203,174,b"EMPTY");}
    }else if let Some(next)=self.memory_redo.filter(|_|focused==Some(HistoryAction::MemoryRedo)){
     field(42,203,124,b"REDO TO");
     if let Some(value)=next{let (n,len)=decimal(value);field(174,203,174,&n[..len]);}
     else{field(174,203,174,b"EMPTY");}
    }else if let Some(action @ (HistoryAction::MemoryAdd|HistoryAction::MemorySub))=focused{
     if let Some(value)=self.memory_arithmetic(action){
      field(42,203,124,if action==HistoryAction::MemoryAdd{b"ADD TO".as_slice()}else{b"SUB TO"});
      let (n,len)=decimal(value);field(174,203,174,&n[..len]);
     }else{field(42,203,306,b"MEMORY OUT OF RANGE");}
    }else{field(42,203,306,self.memory_status);}
    field(42,181,306,if self.invalid_entry{b"FIX INVALID ENTRY"}else if self.can_recall(){b"RECALL READY"}else if self.memory.is_some(){b"CURRENT ENTRY KEPT"}else{b"STORE A VALUE"});
   },
   HistoryPage::ConfirmRemove(slot)=>{
    field(42,249,306,b"REMOVE ONLY THIS ITEM");
    if let Some((label,n))=self.history_label(slot){field(42,226,306,&label[..n]);}
    else{field(42,226,306,b"NO SUCH CALCULATION");}
    field(42,203,306,b"CURRENT VALUE KEPT");
    field(42,180,306,b"MEMORY KEPT");
    field(42,67,306,b"CONFIRM OR CANCEL");
   },
   HistoryPage::ConfirmClear=>{
    field(42,249,306,b"FORGET CALCULATIONS");
    field(42,226,306,b"CURRENT VALUE KEPT");
    field(42,67,306,b"CONFIRM OR CANCEL");
   },
  }
 }
 pub(super) fn draw(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  if large{
   if !(h-266..h-202).contains(&row.y){return;}
   use super::dock_quick::fitted_label;
   // Three full-height reading lanes between the normal title and keypad.
   // The first operand ends before HIST; the operator sits in the second
   // lane so it cannot overlap that title-band control.
   let pending=self.repeat.filter(|_|self.first.is_none()&&self.result);
   let operand=pending.map(|(op,b)|(b,op)).or(self.first);
   fitted_label(row,42,h-266,76,if pending.is_some(){b"REPEAT"}else{b"FIRST"},true,ink);
   if let Some((value,op))=operand{
    let (digits,n)=decimal(value);
    fitted_label(row,124,h-266,146,&digits[..n],true,ink);
    fitted_label(row,268,h-244,80,op.label(),true,ink);
   }else{fitted_label(row,124,h-266,146,b"NONE",true,ink);}
   fitted_label(row,42,h-244,76,b"VALUE",true,ink);
   let (digits,n)=decimal(self.entry);
   let value=if self.entry==0&&self.negative{b"-0".as_slice()}else{&digits[..n]};
   fitted_label(row,124,h-244,136,value,true,ink);
   fitted_label(row,42,h-223,232,self.status,true,ink);
   return;
  }
  if !(h-254..h-204).contains(&row.y){return;}
  if let Some((op,b))=self.repeat.filter(|_|self.first.is_none()&&self.result){
   row.text(42,h-254,b"REPEAT",ink);
   let (number,n)=decimal(b);row.text(114,h-254,&number[..n],ink);
   row.text(260,h-254,op.label(),ink);
  }else{
   row.text(42,h-254,b"FIRST",ink);
   if let Some((a,op))=self.first{
    let (number,n)=decimal(a);row.text(114,h-254,&number[..n],ink);
    row.text(260,h-254,op.label(),ink);
   }else{row.text(114,h-254,b"NONE",ink);}
  }
  row.text(42,h-236,b"VALUE",ink);
  if self.typed{
   let (number,n)=decimal(self.entry);
   row.text(114,h-236,if self.entry==0&&self.negative{b"-0"}else{&number[..n]},ink);
  }else if self.negative{row.text(114,h-236,b"-0",ink);}
  else{row.text(114,h-236,b"0",ink);}
  row.text(42,h-218,self.status,ink);
 }
}
const fn key(x:i16,bottom:i16,action:Key,label:&'static [u8])->LauncherChoice{
 ((x,bottom,76,28),LauncherAction::Calculator(action),label,b"")
}
pub(super) const CHOICES:[LauncherChoice;23]=[
 key(32,200,Key::Digit(7),b"7"),key(112,200,Key::Digit(8),b"8"),key(192,200,Key::Digit(9),b"9"),key(272,200,Key::Op(Operator::Div),b"DIV"),
 key(32,169,Key::Digit(4),b"4"),key(112,169,Key::Digit(5),b"5"),key(192,169,Key::Digit(6),b"6"),key(272,169,Key::Op(Operator::Mul),b"MUL"),
 key(32,138,Key::Digit(1),b"1"),key(112,138,Key::Digit(2),b"2"),key(192,138,Key::Digit(3),b"3"),key(272,138,Key::Op(Operator::Sub),b"SUB"),
 key(32,107,Key::Digit(0),b"0"),key(112,107,Key::Sign,b"SIGN"),key(192,107,Key::Delete,b"DEL"),key(272,107,Key::Op(Operator::Add),b"ADD"),
 key(32,76,Key::Clear,b"CLR"),key(112,76,Key::Op(Operator::Rem),b"REM"),key(192,76,Key::Equal,b"EQ"),
 ((272,76,76,28),LauncherAction::Settings(SettingsPage::Home),b"BACK",b""),
 ((278,289,70,30),LauncherAction::CalculatorHistory(HistoryAction::Open),b"HIST",b""),
 ((278,222,70,22),LauncherAction::Calculator(Key::ClearEntry),b"CE",b""),
 ((158,289,116,22),LauncherAction::DecimalMode(true),b"DECIMAL",b""),
];
const CANCEL_OP_CHOICES:[LauncherChoice;23]={
 let mut choices=CHOICES;
 choices[21]=((278,222,70,22),LauncherAction::Calculator(Key::CancelOp),b"UNDO",b"");
 choices
};
/// Reduce a signed ratio with a positive denominator. No multiplication,
/// floating point, or unchecked abs of the signed minimum is necessary.
pub(super) fn reduced_ratio(first:i64,second:i64)->Option<(i64,u64)>{
 if second==0{return None;}
 let (a,b)=(first.unsigned_abs(),second.unsigned_abs());let (mut x,mut y)=(a,b);
 while y!=0{let rem=x%y;x=y;y=rem;}
 let magnitude=a/x;let negative=first!=0&&((first<0)!=(second<0));
 let numerator=if negative&&magnitude==(1u64<<63){i64::MIN}
  else{let v=i64::try_from(magnitude).ok()?;if negative{-v}else{v}};
 Some((numerator,b/x))
}
/// Shared exact summary of the retained native result list. Values use
/// caller units (whole integers or decimal thousandths), never binary float.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct HistorySummary{pub count:usize,pub min:i64,pub max:i64,pub total:i64}
pub(super) fn summarize_history<T,const N:usize>(history:&[Option<T>;N],value:impl Fn(&T)->i64)->Option<HistorySummary>{
 let mut records=history.iter().flatten();let first=value(records.next()?);
 let mut summary=HistorySummary{count:1,min:first,max:first,total:first};
 for record in records{let v=value(record);summary.count+=1;summary.min=summary.min.min(v);summary.max=summary.max.max(v);summary.total=summary.total.checked_add(v)?;}
 Some(summary)
}
pub(super) fn history_statistics<T,const N:usize>(history:&[Option<T>;N],value:impl Fn(&T)->i64)->Option<[i64;6]>{
 let summary=summarize_history(history,&value)?;let n=summary.count;
 let mut values=[0i64;N];
 for (slot,record) in values.iter_mut().zip(history.iter().flatten()){*slot=value(record);}
 values[..n].sort_unstable();
 let (median,denom)=if n%2==0{(values[n/2-1].checked_add(values[n/2])?,2)}else{(values[n/2],1)};
 let divisor=n as i64;
 Some([summary.total/divisor,summary.total%divisor,divisor,median/denom,median%denom,denom])
}
/// Shared bounded result-history mutation used by both native calculators.
/// No entry, memory or repeat state is passed to these operations.
pub(super) fn remove_history_record<T:Copy,const N:usize>(history:&mut [Option<T>;N],removed:&mut Option<(u8,T)>,slot:u8)->bool{
 let i=usize::from(slot);let Some(record)=history.get(i).copied().flatten()else{return false;};
 history.copy_within(i+1..N,i);history[N-1]=None;*removed=Some((slot,record));true
}
pub(super) fn restore_history_record<T:Copy,const N:usize>(history:&mut [Option<T>;N],removed:&mut Option<(u8,T)>)->Option<u8>{
 let (slot,record)=removed.take()?;let i=usize::from(slot);
 if i>=N||history[N-1].is_some(){return None;}
 history.copy_within(i..N-1,i+1);history[i]=Some(record);Some(slot)
}
pub(super) const HISTORY_ENTRY:usize=20;
pub(super) const DECIMAL_ENTRY:usize=22;
const fn history_choice(x:i16,bottom:i16,width:i16,action:HistoryAction,label:&'static [u8])->LauncherChoice{
 ((x,bottom,width,28),LauncherAction::CalculatorHistory(action),label,b"")
}
const HISTORY_LIST:[LauncherChoice;9]=[
 history_choice(32,250,316,HistoryAction::Select(0),b""),
 history_choice(32,216,316,HistoryAction::Select(1),b""),
 history_choice(32,182,316,HistoryAction::Select(2),b""),
 history_choice(32,148,316,HistoryAction::Select(3),b""),
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::Clear,b"CLEAR LIST"),
 ((195,70,153,24),LauncherAction::CalculatorHistory(HistoryAction::MemoryOpen),b"MEMORY",b""),
 ((32,70,153,24),LauncherAction::CalculatorHistory(HistoryAction::UndoRemove),b"UNDO REMOVE",b""),
 ((288,285,60,22),LauncherAction::CalculatorHistory(HistoryAction::Summary),b"SUM",b""),
];
const HISTORY_SUMMARY:[LauncherChoice;2]=[
 history_choice(32,104,153,HistoryAction::SummaryBack,b"BACK"),
 history_choice(195,104,153,HistoryAction::Stats,b"EXACT STATS"),
];
const HISTORY_STATS:[LauncherChoice;1]=[history_choice(32,104,316,HistoryAction::StatsBack,b"BACK TO SUMMARY")];
pub(super) const MEMORY_ENTRY:usize=6;
pub(super) const CAPACITY_ENTRY:usize=2;
pub(super) const CONVERT_ENTRY:usize=5;
pub(super) const EQUAL_ENTRY:usize=18;
pub(super) const REMOVE_ENTRY:usize=3;
const HISTORY_DETAIL:[LauncherChoice;6]=[
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::Use,b"USE RESULT"),
 ((195,70,153,24),LauncherAction::CalculatorHistory(HistoryAction::ToCapacity),b"DATA SIZE",b""),
 ((32,70,153,24),LauncherAction::CalculatorHistory(HistoryAction::Remove),b"REMOVE",b""),
 ((248,289,100,28),LauncherAction::CalculatorHistory(HistoryAction::Replay),b"REPLAY",b""),
 ((195,127,153,22),LauncherAction::CalculatorHistory(HistoryAction::Convert),b"CONVERT",b""),
];
const HISTORY_DETAIL_NEGATIVE:[LauncherChoice;6]={
 let mut choices=HISTORY_DETAIL;
 choices[CONVERT_ENTRY]=((195,127,153,22),LauncherAction::CalculatorHistory(HistoryAction::ViewBits),b"VIEW BITS",b"");
 choices
};
pub(super) const DIVISION_ENTRY:usize=6;
const DIVISION_CHOICE:LauncherChoice=((32,127,153,22),LauncherAction::CalculatorHistory(HistoryAction::Division),b"EXACT DIV",b"");
const HISTORY_DETAIL_DIVISION:[LauncherChoice;7]=[
 HISTORY_DETAIL[0],HISTORY_DETAIL[1],HISTORY_DETAIL[2],HISTORY_DETAIL[3],HISTORY_DETAIL[4],HISTORY_DETAIL[5],DIVISION_CHOICE,
];
const HISTORY_DETAIL_NEGATIVE_DIVISION:[LauncherChoice;7]=[
 HISTORY_DETAIL[0],HISTORY_DETAIL[1],HISTORY_DETAIL[2],HISTORY_DETAIL[3],HISTORY_DETAIL[4],HISTORY_DETAIL_NEGATIVE[5],DIVISION_CHOICE,
];
const HISTORY_DIVISION:[LauncherChoice;1]=[history_choice(32,104,316,HistoryAction::DivisionBack,b"BACK TO ITEM")];
const HISTORY_REMOVE:[LauncherChoice;2]=[
 history_choice(32,104,153,HistoryAction::CancelRemove,b"CANCEL"),
 history_choice(195,104,153,HistoryAction::ConfirmRemove,b"REMOVE"),
];
const HISTORY_CLEAR:[LauncherChoice;2]=[
 history_choice(32,104,153,HistoryAction::CancelClear,b"CANCEL"),
 history_choice(195,104,153,HistoryAction::ConfirmClear,b"CLEAR LIST"),
];
const MEMORY_CHOICES:[LauncherChoice;8]=[
 history_choice(32,153,153,HistoryAction::MemoryStore,b"STORE"),
 history_choice(195,153,153,HistoryAction::MemoryRecall,b"RECALL"),
 history_choice(32,118,153,HistoryAction::MemoryAdd,b"ADD TO MEM"),
 history_choice(195,118,153,HistoryAction::MemorySub,b"SUB FROM MEM"),
 history_choice(32,83,153,HistoryAction::Back,b"BACK"),
 history_choice(195,83,153,HistoryAction::MemoryClear,b"CLEAR MEM"),
 ((278,289,70,30),LauncherAction::CalculatorHistory(HistoryAction::MemoryUndo),b"UNDO",b""),
 ((200,289,70,30),LauncherAction::CalculatorHistory(HistoryAction::MemoryHistory),b"HIST",b""),
];
const MEMORY_REDO_CHOICES:[LauncherChoice;8]=[
 MEMORY_CHOICES[0],MEMORY_CHOICES[1],MEMORY_CHOICES[2],MEMORY_CHOICES[3],MEMORY_CHOICES[4],MEMORY_CHOICES[5],
 ((278,289,70,30),LauncherAction::CalculatorHistory(HistoryAction::MemoryRedo),b"REDO",b""),MEMORY_CHOICES[7],
];
const MEMORY_HISTORY_CHOICES:[LauncherChoice;5]=[
 HISTORY_LIST[0],HISTORY_LIST[1],HISTORY_LIST[2],HISTORY_LIST[3],
 history_choice(32,104,316,HistoryAction::MemoryHistoryBack,b"BACK TO MEMORY"),
];
const MEMORY_CONFIRM_CHOICES:[LauncherChoice;4]=[
 history_choice(32,104,153,HistoryAction::MemoryCancel,b"CANCEL"),
 history_choice(195,104,153,HistoryAction::MemoryConfirm,b"STORE"),
 ((32,70,153,24),LauncherAction::CalculatorHistory(HistoryAction::MemoryHistoryAdd),b"ADD TO MEM",b""),
 ((195,70,153,24),LauncherAction::CalculatorHistory(HistoryAction::MemoryHistorySub),b"SUB FROM MEM",b""),
];
pub(super) fn history_choices(page:HistoryPage,calculator:Calculator)->&'static [LauncherChoice]{
 match page{HistoryPage::List=>&HISTORY_LIST,HistoryPage::Summary=>&HISTORY_SUMMARY,HistoryPage::Stats=>&HISTORY_STATS,HistoryPage::Division(_)|HistoryPage::Remainder(_)=>&HISTORY_DIVISION,HistoryPage::Detail(slot) if calculator.can_review_division(slot)&&calculator.negative_bits(slot).is_some()=>&HISTORY_DETAIL_NEGATIVE_DIVISION,HistoryPage::Detail(slot) if calculator.can_review_division(slot)=>&HISTORY_DETAIL_DIVISION,HistoryPage::Detail(slot) if calculator.negative_bits(slot).is_some()=>&HISTORY_DETAIL_NEGATIVE,HistoryPage::Detail(_)=>&HISTORY_DETAIL,HistoryPage::ConfirmRemove(_)=>&HISTORY_REMOVE,HistoryPage::ConfirmClear=>&HISTORY_CLEAR,HistoryPage::Memory if calculator.memory_undo.is_none()&&calculator.memory_redo.is_some()=>&MEMORY_REDO_CHOICES,HistoryPage::Memory=>&MEMORY_CHOICES,HistoryPage::MemoryHistory=>&MEMORY_HISTORY_CHOICES,HistoryPage::MemoryConfirm(_)=>&MEMORY_CONFIRM_CHOICES}
}
pub(super) fn history_heading(page:HistoryPage)->&'static [u8]{
 match page{HistoryPage::List=>b"CALC HISTORY",HistoryPage::Summary=>b"CALC SUMMARY",HistoryPage::Stats=>b"CALC STATISTICS",HistoryPage::Detail(_)=>b"CALC HISTORY ITEM",HistoryPage::Division(_)=>b"EXACT DIVISION",HistoryPage::Remainder(_)=>b"EXACT REMAINDER",HistoryPage::ConfirmRemove(_)=>b"REMOVE CALC ITEM",HistoryPage::ConfirmClear=>b"CLEAR CALC HISTORY",HistoryPage::Memory=>b"CALC MEMORY",HistoryPage::MemoryHistory=>b"MEMORY HISTORY",HistoryPage::MemoryConfirm(_)=>b"STORE RESULT?"}
}

#[cfg(test)]
mod import_tests{
 use super::*;
 #[test]fn checked_unsigned_import_preserves_history_and_memory_and_rejects_busy_work(){
  let mut c=Calculator::new();
  for key in [Key::Digit(4),Key::Op(Operator::Add),Key::Digit(6),Key::Equal]{c.apply(key);}
  assert!(c.memory_action(HistoryAction::MemoryStore));
  let history=c.history;let memory=c.memory;
  assert!(c.import_unsigned(42));assert_eq!(c.entry,42);assert_eq!(c.history,history);assert_eq!(c.memory,memory);
  assert_eq!(c.repeat,None);c.apply(Key::Equal);assert_eq!(c.entry,42);assert_eq!(c.history,history);
  assert!(c.import_unsigned(i32::MAX as u64));assert_eq!(c.entry,i32::MAX);
  let before=c;assert!(!c.import_unsigned(i32::MAX as u64+1));assert!(c==before);
  c.apply(Key::Digit(7));let before=c;assert!(!c.import_unsigned(12));assert!(c==before);
  c.apply(Key::Op(Operator::Add));let before=c;assert!(!c.import_unsigned(12));assert!(c==before);
  c.apply(Key::Clear);assert!(c.import_unsigned(0));assert_eq!(c.entry,0);
 }
}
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
 #[test]fn repeat_equal_reuses_the_exact_operand_without_hidden_execution(){
  let mut c=Calculator::new();
  digits(&mut c,b"12");c.apply(Key::Op(Operator::Add));c.apply(Key::Digit(3));c.apply(Key::Equal);
  assert_eq!(c.entry,15);assert_eq!(c.repeat,Some((Operator::Add,3)));
  c.apply(Key::Equal);assert_eq!(c.entry,18);assert_eq!(c.status,b"REPEAT RESULT");
  c.apply(Key::Equal);assert_eq!(c.entry,21);
  assert_eq!(c.history[0],Some(Record{a:18,op:Operator::Add,b:3,result:21}));
  c.apply(Key::Digit(7));c.apply(Key::Equal);assert_eq!(c.entry,7);assert_eq!(c.repeat,None);
  c.apply(Key::Clear);digits(&mut c,b"2147483645");c.apply(Key::Op(Operator::Add));c.apply(Key::Digit(1));c.apply(Key::Equal);
  c.apply(Key::Equal);assert_eq!(c.entry,i32::MAX);let history=c.history;
  c.apply(Key::Equal);assert_eq!(c.entry,i32::MAX);assert_eq!(c.history,history);
  c.apply(Key::Clear);c.apply(Key::Digit(4));c.apply(Key::Op(Operator::Mul));c.apply(Key::Digit(2));c.apply(Key::Equal);
  c.clear_history();c.apply(Key::Equal);assert_eq!(c.entry,8);assert!(c.history.iter().all(Option::is_none));
  c.apply(Key::Op(Operator::Sub));c.apply(Key::Digit(3));c.apply(Key::Equal);
  assert_eq!(c.entry,5);c.apply(Key::Sign);c.apply(Key::Equal);assert_eq!(c.entry,-5);
 }
 #[test]fn history_is_bounded_and_only_records_explicit_successful_results(){
  let mut c=Calculator::new();
  for n in 1..=5{
   c.apply(Key::Clear);c.apply(Key::Digit(n));c.apply(Key::Op(Operator::Add));
   c.apply(Key::Digit(1));c.apply(Key::Equal);
  }
  assert_eq!(c.history.map(|r|r.unwrap().result),[6,5,4,3]);
  let prior=c.history;
  c.apply(Key::Clear);assert_eq!(c.history,prior);assert!(!c.typed);
  c.apply(Key::Digit(3));c.apply(Key::Op(Operator::Div));c.apply(Key::Digit(0));c.apply(Key::Equal);
  assert_eq!(c.history,prior);assert_eq!(c.status,b"DIVIDE BY ZERO");
  let pending=c;assert!(!c.use_record(1));assert_eq!(c,pending);
  c.apply(Key::Clear);assert!(c.use_record(1));assert_eq!(c.entry,5);
  assert_eq!(c.status,b"RESULT LOADED");assert_eq!(c.history,prior);
  c.apply(Key::Op(Operator::Mul));c.apply(Key::Digit(2));c.apply(Key::Equal);
  assert_eq!(c.history.map(|r|r.unwrap().result),[10,6,5,4]);
  let value=c.entry;let status=c.status;c.clear_history();
  assert_eq!(c.entry,value);assert_eq!(c.status,status);assert!(!c.has_history());assert!(!c.use_record(0));
 }
 #[test]fn memory_register_is_explicit_bounded_and_independent_of_history(){
  use HistoryAction as A;
  let mut c=Calculator::new();
  assert!(!c.memory_action(A::MemoryStore));assert!(!c.memory_action(A::MemoryRecall));
  digits(&mut c,b"2147483647");assert!(c.memory_action(A::MemoryStore));
  c.apply(Key::Clear);digits(&mut c,b"1");
  assert!(!c.memory_action(A::MemoryAdd));assert_eq!(c.memory,Some(i32::MAX));
  assert_eq!(c.memory_status,b"MEMORY OUT OF RANGE");assert_eq!(c.entry,1);
  let pending=c;assert!(!c.memory_action(A::MemoryRecall));assert_eq!(c,pending);
  assert!(c.memory_action(A::MemorySub));assert_eq!(c.memory,Some(i32::MAX-1));
  c.apply(Key::Clear);assert!(c.memory_action(A::MemoryRecall));assert_eq!(c.entry,i32::MAX-1);
  assert_eq!(c.status,b"MEMORY LOADED");assert!(!c.has_history());
  c.apply(Key::Op(Operator::Sub));assert!(c.memory_action(A::MemoryRecall));
  c.apply(Key::Equal);assert_eq!(c.entry,0);assert!(c.has_history());
  c.clear_history();assert_eq!(c.memory,Some(i32::MAX-1));
  c.apply(Key::Clear);c.apply(Key::Sign);digits(&mut c,b"2147483648");
  assert!(c.memory_action(A::MemoryStore));c.apply(Key::Clear);digits(&mut c,b"1");
  assert!(!c.memory_action(A::MemorySub));assert_eq!(c.memory,Some(i32::MIN));
  c.apply(Key::Clear);digits(&mut c,b"21474836489");
  let invalid=c;
  for action in [A::MemoryStore,A::MemoryAdd,A::MemorySub,A::MemoryRecall]{
   assert!(!c.memory_action(action));assert_eq!(c,invalid);
  }
  assert!(c.memory_action(A::MemoryClear));assert_eq!(c.memory,None);assert!(c.invalid_entry);
  assert!(!c.memory_action(A::MemoryClear));
 }
 #[test]fn history_memory_arithmetic_is_checked_and_never_replaces_pending_input(){
  use HistoryAction as A;
  let mut c=Calculator::new();digits(&mut c,b"9");c.apply(Key::Op(Operator::Sub));digits(&mut c,b"12");c.apply(Key::Equal);
  c.memory=Some(i32::MAX);c.apply(Key::Clear);digits(&mut c,b"8");
  let before=c;assert_eq!(c.memory_record_preview(0,A::MemoryHistorySub),None);
  assert!(!c.memory_update_record(0,A::MemoryHistorySub));assert_eq!(c,before);
  assert_eq!(c.memory_record_preview(0,A::MemoryHistoryAdd),Some(i32::MAX-3));
  assert_eq!(c,before);assert!(c.memory_update_record(0,A::MemoryHistoryAdd));
  assert_eq!((c.entry,c.first,c.history),(before.entry,before.first,before.history));
  assert_eq!(c.memory,Some(i32::MAX-3));assert!(c.memory_action(A::MemoryUndo));assert_eq!(c.memory,Some(i32::MAX));
  c.memory=None;assert!(c.memory_update_record(0,A::MemoryHistorySub));assert_eq!(c.memory,Some(3));
 }
 #[test]fn storing_historical_result_preserves_unfinished_expression_and_exact_undo(){
  use HistoryAction as A;
  let mut c=Calculator::new();digits(&mut c,b"9");c.apply(Key::Op(Operator::Sub));digits(&mut c,b"12");c.apply(Key::Equal);
  assert!(c.memory_action(A::MemoryStore));c.apply(Key::Clear);digits(&mut c,b"7");c.apply(Key::Op(Operator::Mul));digits(&mut c,b"8");
  let original=c;assert!(!c.memory_store_record(1));assert_eq!(c,original);
  assert!(c.memory_store_record(0));assert_eq!(c.memory,Some(-3));assert_eq!(c.memory_undo,original.memory_undo);
  c.memory_action(A::MemoryAdd);assert_eq!(c.memory,Some(5));
  let before=c;assert!(c.memory_store_record(0));assert_eq!(c.memory,Some(-3));
  assert_eq!((c.entry,c.first,c.status,c.history),(before.entry,before.first,before.status,before.history));
  assert!(c.memory_action(A::MemoryUndo));assert_eq!(c.memory,Some(5));
 }
 #[test]fn memory_undo_restores_empty_or_value_once_without_touching_calculation(){
  use HistoryAction as A;
  let mut c=Calculator::new();
  assert!(!c.memory_action(A::MemoryUndo));
  digits(&mut c,b"2147483647");assert!(c.memory_action(A::MemoryStore));
  assert!(c.memory_action(A::MemoryStore)); // no-op preserves prior empty
  c.apply(Key::Clear);digits(&mut c,b"1");assert!(!c.memory_action(A::MemoryAdd));
  assert_eq!(c.memory_undo,Some(None));
  assert!(c.memory_action(A::MemoryUndo));assert_eq!(c.memory,None);
  assert_eq!(c.entry,1);assert!(!c.memory_action(A::MemoryUndo));
  assert!(c.memory_action(A::MemoryStore));assert!(c.memory_action(A::MemoryAdd));
  assert_eq!(c.memory,Some(2));assert_eq!(c.memory_undo,Some(Some(1)));
  c.apply(Key::Clear);digits(&mut c,b"0");assert!(c.memory_action(A::MemorySub));
  assert_eq!(c.memory_undo,Some(Some(1))); // zero has no effect
  assert!(c.memory_action(A::MemoryUndo));assert_eq!(c.memory,Some(1));
  c.apply(Key::Op(Operator::Add));digits(&mut c,b"4");
  assert!(c.memory_action(A::MemoryClear));let before=c;
  assert!(c.memory_action(A::MemoryUndo));assert_eq!(c.memory,Some(1));
  assert_eq!((c.entry,c.first,c.status,c.history),(before.entry,before.first,before.status,before.history));
  assert!(!c.memory_action(A::MemoryUndo));
 }
 #[test]fn memory_redo_restores_exact_empty_or_signed_value_and_actual_edits_supersede(){
  use HistoryAction as A;
  let mut c=Calculator::new();digits(&mut c,b"7");c.apply(Key::Sign);
  assert!(c.memory_action(A::MemoryStore));assert!(c.memory_action(A::MemoryUndo));
  let before=c;assert!(c.memory_action(A::MemoryRedo));assert_eq!(c.memory,Some(-7));
  assert_eq!((c.entry,c.first,c.history),(before.entry,before.first,before.history));
  assert!(!c.memory_action(A::MemoryRedo));assert!(c.memory_action(A::MemoryClear));assert!(c.memory_action(A::MemoryUndo));
  assert_eq!(c.memory_redo,Some(None));assert!(c.memory_action(A::MemoryStore)); // no-op
  assert_eq!(c.memory_redo,Some(None));assert!(c.memory_action(A::MemoryRedo));assert_eq!(c.memory,None);
  assert!(c.memory_action(A::MemoryUndo));assert!(c.memory_action(A::MemoryAdd));
  assert_eq!(c.memory,Some(-14));assert!(!c.memory_action(A::MemoryRedo));
  assert!(c.memory_action(A::MemoryUndo));assert_eq!(c.memory,Some(-7));
 }
 #[test]fn shared_reduced_ratio_handles_all_signed_boundaries_without_wrap(){
  assert_eq!(reduced_ratio(6,9),Some((2,3)));assert_eq!(reduced_ratio(-7,-3),Some((7,3)));
  assert_eq!(reduced_ratio(7,-3),Some((-7,3)));assert_eq!(reduced_ratio(0,-5),Some((0,1)));
  assert_eq!(reduced_ratio(i64::MIN,1),Some((i64::MIN,1)));assert_eq!(reduced_ratio(i64::MIN,-1),None);
  assert_eq!(reduced_ratio(1,0),None);assert_eq!(reduced_ratio(i64::MIN,i64::MIN),Some((1,1)));
 }
 #[test]fn retained_mean_and_median_preserve_signed_remainders_and_extreme_values(){
  let mut c=Calculator::new();assert_eq!(c.history_stats(),None);
  for (slot,result) in [-5,-4].into_iter().enumerate(){c.history[slot]=Some(Record{a:result,op:Operator::Add,b:0,result});}
  assert_eq!(c.history_stats(),Some([-4,-1,2,-4,-1,2]));
  for (slot,result) in [i32::MAX,i32::MIN,8,4].into_iter().enumerate(){c.history[slot]=Some(Record{a:result,op:Operator::Add,b:0,result});}
  assert_eq!(c.history_stats(),Some([2,3,4,6,0,2]));
  c.history[3]=None;assert_eq!(c.history_stats(),Some([2,1,3,8,0,1]));
 }
 #[test]fn retained_summary_handles_empty_extreme_and_removed_results_exactly(){
  let mut c=Calculator::new();assert_eq!(c.history_summary(),None);
  for result in [i32::MIN,i32::MAX,i32::MAX,i32::MAX]{
   c.history.copy_within(..HISTORY-1,1);c.history[0]=Some(Record{a:result,op:Operator::Add,b:0,result});
  }
  assert_eq!(c.history_summary(),Some((4,i32::MIN,i32::MAX,4_294_967_293)));
  assert!(c.remove_record(0));assert_eq!(c.history_summary(),Some((3,i32::MIN,i32::MAX,2_147_483_646)));
  assert_eq!(c.undo_remove(),Some(0));assert_eq!(c.history_summary(),Some((4,i32::MIN,i32::MAX,4_294_967_293)));
  c.clear_history();assert_eq!(c.history_summary(),None);
 }
 #[test]fn cancel_operator_restores_exact_left_value_without_touching_history_or_memory(){
  let mut c=Calculator::new();digits(&mut c,b"8");c.apply(Key::Op(Operator::Sub));
  digits(&mut c,b"12");c.apply(Key::Equal);assert_eq!(c.entry,-4);
  assert!(c.memory_action(HistoryAction::MemoryStore));let history=c.history;
  c.apply(Key::Op(Operator::Mul));assert!(c.can_cancel_op());
  c.apply(Key::Sign);assert!(!c.can_cancel_op());let before=c;c.apply(Key::CancelOp);assert_eq!(c,before);
  c.apply(Key::ClearEntry);digits(&mut c,b"8");let before=c;c.apply(Key::CancelOp);assert_eq!(c,before);
  c.apply(Key::ClearEntry);c.apply(Key::CancelOp);
  assert_eq!((c.first,c.entry,c.typed,c.negative),(None,-4,true,true));
  assert_eq!(c.status,b"OPERATOR CANCELED");assert_eq!(c.memory,Some(-4));assert_eq!(c.history,history);
  c.apply(Key::Op(Operator::Add));digits(&mut c,b"7");c.apply(Key::Equal);assert_eq!(c.entry,3);
 }
 #[test]fn clear_entry_discards_the_entire_invalid_operand_without_erasing_first_or_memory(){
  let mut c=Calculator::new();
  digits(&mut c,b"8");c.apply(Key::Op(Operator::Add));digits(&mut c,b"4");c.apply(Key::Equal);
  assert!(c.memory_action(HistoryAction::MemoryStore));let history=c.history;
  c.apply(Key::Op(Operator::Mul));digits(&mut c,b"21474836489");assert!(c.invalid_entry);
  c.apply(Key::ClearEntry);assert_eq!(c.first,Some((12,Operator::Mul)));
  assert!(!c.typed&&!c.invalid_entry&&!c.negative);assert_eq!(c.status,b"ENTER SECOND NUMBER");
  assert_eq!(c.history,history);assert_eq!(c.memory,Some(12));
  c.apply(Key::Equal);assert_eq!(c.history,history);
  digits(&mut c,b"3");c.apply(Key::Equal);assert_eq!(c.entry,36);
  c.apply(Key::ClearEntry);assert_eq!(c.first,None);assert_eq!(c.repeat,None);
  assert_eq!(c.memory,Some(12));assert!(c.has_history());c.apply(Key::Equal);assert!(!c.typed);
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
   assert_eq!(m.launcher_focus,Some(21));
   m.control(b"K\n").unwrap();assert_eq!(m.calculator.first,Some((128,Operator::Div)));assert!(!m.calculator.typed);
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(DECIMAL_ENTRY));
   for _ in 0..2{m.control(b"K\t").unwrap();}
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
 #[test]fn calculator_summary_is_read_only_and_retains_pending_expression_and_focus(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);let windows=m.frame.windows;
   for &key in b"12+4=+7"{m.control(&[b'U',key]).unwrap();}
   let saved=m.calculator;
   click(&mut m,310,h-274);click(&mut m,318,h-274);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Summary)));
   assert_eq!(m.calculator.history_summary(),Some((1,16,16,16)));
   click(&mut m,270,h-90);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Stats)));
   assert_eq!(m.calculator.history_stats(),Some([16,0,1,16,0,1]));
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Summary)));
   assert_eq!(m.launcher_focus,Some(1));
   click(&mut m,100,h-90);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::List)));
   click(&mut m,318,h-274);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Summary)));
   for &key in b"9xc="{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator,saved);assert_eq!(m.frame.windows,windows);
   m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::List)));
   assert_eq!(m.launcher_focus,Some(8));assert_eq!(m.calculator,saved);
  }
 }
 #[test]fn cancel_operator_button_and_keyboard_preserve_left_operand_in_both_sizes(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);let windows=m.frame.windows;
   for &key in b"12+"{m.control(&[b'U',key]).unwrap();}
   assert!(m.calculator.can_cancel_op());
   click(&mut m,310,h-213);assert_eq!(m.calculator.entry,12);assert_eq!(m.calculator.first,None);
   for &key in b"*9c"{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator.first,Some((12,Operator::Mul)));assert_eq!(m.calculator.entry,9);
   for &key in b"ec"{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator.first,None);assert_eq!(m.calculator.entry,12);
   assert!(!m.calculator.has_history());assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]fn enlarged_calculator_operands_and_error_fit_high_contrast_without_changing_input(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &key in b"s2147483648/s1="{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator.first,Some((i32::MIN,Operator::Div)));
   assert_eq!(m.calculator.entry,-1);
   assert_eq!(m.calculator.status,b"NUMBER OUT OF RANGE");
   let model=m.calculator;
   m.access=HIGH_CONTRAST|STRONG_FOCUS;
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   pointer(&mut m,w-8,100,false);
   for (x,off,span,text) in [(42,266,76,b"FIRST".as_slice()),(124,266,146,b"-2147483648"),
     (42,244,76,b"VALUE"),(124,244,136,b"-1"),(268,244,80,b"DIV"),(42,223,232,b"NUMBER OUT OF RANGE")]{
    let scale=if text.len()*18<=span{3}else{2};
    let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=span);
    for dy in 0..21{
     let mut pixels=vec![0;usize::from(w)];
     m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{
      let (i,local)=(dx/pitch,dx%pitch);
      let lit=i<text.len()&&local<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-local/scale))!=0;
      assert_eq!(pixels[x+dx]==0xffffff,lit,"field {text:?}: {dx},{dy} on {w}x{h}");
     }
    }
   }
   assert_eq!(m.calculator,model);
   // Recover through the physical keypad, without losing the first operand.
   m.control(b"U\x08").unwrap();m.control(b"U2").unwrap();m.control(b"U=").unwrap();
   assert_eq!(m.calculator.entry,1073741824);
   assert_eq!(m.calculator.status,b"RESULT");
  }
 }
 #[test]fn enlarged_history_and_memory_keep_full_signed_values_and_read_only_undo_preview(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &key in b"s2147483648+0="{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator.entry,i32::MIN);
   m.access=HIGH_CONTRAST|STRONG_FOCUS;
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   let verify=|m:&Manager,fields:&[(usize,u16,usize,&[u8])]|{
    for &(x,off,span,text) in fields{
     let scale=if text.len()*18<=span{3}else{2};
     let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
     assert!((text.len()-1)*pitch+5*scale<=span);
     for dy in 0..21{
      let mut pixels=vec![0;usize::from(w)];
      m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{
       let (i,local)=(dx/pitch,dx%pitch);
       let lit=i<text.len()&&local<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-local/scale))!=0;
       assert_eq!(pixels[x+dx]==0xffffff,lit,"field {text:?} {dx},{dy} on {w}x{h}");
      }
     }
    }
   };
   let before=m.calculator;
   click(&mut m,310,h-274);click(&mut m,100,h-236);pointer(&mut m,w-8,100,false);
   verify(&m,&[(42,250,124,b"FIRST"),(174,250,174,b"-2147483648"),
    (174,226,174,b"ADD"),(174,202,174,b"0"),(174,178,174,b"-2147483648"),
    (42,150,306,b"USE RESULT TO START"),(42,126,145,b"NEGATIVE")]);
   assert_eq!(m.calculator,before);
   click(&mut m,100,h-90);click(&mut m,250,h-58);click(&mut m,100,h-140);click(&mut m,250,h-69);
   let cleared=m.calculator;
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(6));pointer(&mut m,w-8,100,false);
   verify(&m,&[(174,249,174,b"EMPTY"),(174,226,174,b"-2147483648"),
     (42,203,124,b"UNDO TO"),(174,203,174,b"-2147483648"),(42,181,306,b"STORE A VALUE")]);
   assert_eq!(m.calculator,cleared);
   m.control(b"K\n").unwrap();
   assert_eq!((m.calculator.memory,m.calculator.entry,m.calculator.history),
    (Some(i32::MIN),i32::MIN,before.history));
   verify(&m,&[(174,249,174,b"-2147483648"),(174,226,174,b"-2147483648"),
     (42,203,306,b"MEMORY RESTORED"),(42,181,306,b"RECALL READY")]);
  }
 }
 #[test]fn enlarged_calculation_confirmation_retains_exact_text_and_never_edits_until_confirmed(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &key in b"s2147483648+0="{m.control(&[b'U',key]).unwrap();}
   m.access=HIGH_CONTRAST|STRONG_FOCUS;
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,310,h-274);click(&mut m,100,h-236);click(&mut m,100,h-58);
   pointer(&mut m,w-8,100,false);
   let before=m.calculator;
   let verify=|m:&Manager,fields:&[(u16,usize,&[u8])]|{
    for &(off,span,text) in fields{
     let scale=if text.len()*18<=span{3}else{2};
     let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
     assert!((text.len()-1)*pitch+5*scale<=span);
     for dy in 0..21{
      let mut pixels=vec![0;usize::from(w)];
      m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{
       let (i,local)=(dx/pitch,dx%pitch);
       let lit=i<text.len()&&local<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-local/scale))!=0;
       assert_eq!(pixels[42+dx]==0xffffff,lit,"field {text:?} {dx},{dy} on {w}x{h}");
      }
     }
    }
   };
   assert!(matches!(m.settings,Some(SettingsPage::CalculatorHistory(HistoryPage::ConfirmRemove(0)))));
   verify(&m,&[(249,306,b"REMOVE ONLY THIS ITEM"),(226,306,b"1 RESULT -2147483648"),
    (203,306,b"CURRENT VALUE KEPT"),(180,306,b"MEMORY KEPT"),(67,306,b"CONFIRM OR CANCEL")]);
   assert_eq!(m.calculator,before);
   m.control(b"K\n").unwrap();assert_eq!(m.calculator,before);
   click(&mut m,100,h-90);click(&mut m,250,h-90);pointer(&mut m,w-8,100,false);
   assert!(matches!(m.settings,Some(SettingsPage::CalculatorHistory(HistoryPage::ConfirmClear))));
   verify(&m,&[(249,306,b"FORGET CALCULATIONS"),(226,306,b"CURRENT VALUE KEPT"),(67,306,b"CONFIRM OR CANCEL")]);
   assert_eq!(m.calculator,before);
   m.control(b"K\n").unwrap();assert_eq!(m.calculator,before);
  }
 }
 #[test]fn utility_labels_preserve_every_glyph_and_both_focus_edges(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for key in b"12+3="{m.control(&[b'U',*key]).unwrap();}
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   click(&mut m,100,h-140); // Explicitly store 15 before reviewing subtraction.
   for _ in 0..MEMORY_CHOICES.len(){if m.launcher_focus==Some(3){break;}m.control(b"K\t").unwrap();}
   assert_eq!(m.launcher_focus,Some(3));assert_eq!(m.calculator.memory,Some(15));
   pointer(&mut m,w-8,h/2,false);
   let model=m.calculator;
   let exact=|m:&Manager,x:i32,top:i32,text:&[u8],pitch:i32,v:i32,ink:u32,lane:i32|{
    for dy in 0..7*v{
     let mut pixels=vec![0;usize::from(w)];
     m.render_row((top+dy) as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..lane{
      let i=(dx/pitch) as usize;let bit=dx%pitch;
      let expected=i<text.len()&&bit<10&&font::glyph(text[i])[(dy/v) as usize]&(1<<(4-bit/2))!=0;
      assert_eq!(pixels[(x+dx) as usize]==ink,expected,"full label {text:?} on {w}x{h}, {dx},{dy}");
     }
    }
   };
   // The 12-character label needs condensed spacing at 133px. Focus is
   // independent; the full final M must be visible in both orientations.
   exact(&m,205,i32::from(h)-113,b"SUB FROM MEM",11,2,0x263550,133);
   m.access=HIGH_CONTRAST|STRONG_FOCUS;
   m.access_tools.apply(148,&mut m.launcher_focus);m.access_tools.apply(145,&mut m.launcher_focus);
   m.launcher_focus=Some(3);
   exact(&m,205,i32::from(h)-115,b"SUB FROM MEM",11,3,0xffffff,133);
   assert_eq!(m.calculator,model);
   m.control(b"K\n").unwrap();assert_eq!(m.calculator.memory,Some(0));
   // The short Convert control uses a full 14px label with space for both
   // outline edges instead of cutting the last scanlines off 21px letters.
   click(&mut m,100,h-69); // Back to history list.
   click(&mut m,100,h-236); // Open the first completed calculation.
   assert!(matches!(m.settings,Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0)))));
   for _ in 0..HISTORY_DETAIL.len(){if m.launcher_focus==Some(CONVERT_ENTRY){break;}m.control(b"K\t").unwrap();}
   assert_eq!(m.launcher_focus,Some(CONVERT_ENTRY));
   pointer(&mut m,w-8,h/2,false);
   let before=m.calculator;
   exact(&m,205,i32::from(h)-123,b"CONVERT",12,2,0xffffff,133);
   assert_eq!(m.calculator,before);
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Converter));assert_eq!(m.calculator,before);
  }
 }
 #[test]fn memory_undo_button_restores_register_and_returns_focus_without_recall(){
  use HistoryAction as A;
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for key in b"12+3="{m.control(&[b'U',*key]).unwrap();}
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   assert!(!m.calculator.history_enabled(HistoryPage::Memory,A::MemoryUndo));
   click(&mut m,100,h-140);assert_eq!(m.calculator.memory,Some(15));
   click(&mut m,250,h-69);assert_eq!(m.calculator.memory,None);
   let before=m.calculator;
   m.control(b"K\t").unwrap(); // Back was focused after Clear
   // The next enabled choice after Back is the title-band Undo.
   assert_eq!(m.launcher_focus,Some(6));
   m.control(b"K\n").unwrap();assert_eq!(m.calculator.memory,Some(15));assert_eq!(m.launcher_focus,Some(4));
   assert_eq!((m.calculator.entry,m.calculator.history),(before.entry,before.history));
   assert!(!m.calculator.history_enabled(HistoryPage::Memory,A::MemoryUndo));
   assert!(m.calculator.history_enabled(HistoryPage::Memory,A::MemoryRedo));
   m.control(b"K\t").unwrap();m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(6));assert_eq!(m.calculator.memory,Some(15));
   click(&mut m,310,h-274);assert_eq!(m.calculator.memory,None);
   assert_eq!((m.calculator.entry,m.calculator.history),(before.entry,before.history));
   click(&mut m,310,h-274);assert_eq!(m.calculator.memory,Some(15));
   click(&mut m,250,h-69);click(&mut m,310,h-274);assert_eq!(m.calculator.memory,Some(15));
   assert_eq!(m.calculator.memory_status,b"MEMORY RESTORED");
   m.control(b"U\0").unwrap();assert_eq!(m.calculator,Calculator::new());
  }
 }
 #[test]fn memory_arithmetic_focus_previews_checked_result_without_mutating_register(){
  use HistoryAction as A;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &k in b"2147483647"{m.control(&[b'U',k]).unwrap();}
   click(&mut m,310,h-274);click(&mut m,250,h-58);click(&mut m,100,h-140);
   click(&mut m,100,h-69);click(&mut m,100,h-90);
   m.control(b"Ux").unwrap();m.control(b"U1").unwrap();
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   let before=m.calculator;
   assert_eq!(before.memory_arithmetic(A::MemoryAdd),None);
   assert_eq!(before.memory_arithmetic(A::MemorySub),Some(i32::MAX-1));
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    // Advance via the existing keyboard dispatcher; disabled Recall is skipped.
    for (target,fields) in [(2,vec![(42,306,b"MEMORY OUT OF RANGE".as_slice())]),
        (3,vec![(42,124,b"SUB TO"),(174,174,b"2147483646")])]{
     for _ in 0..MEMORY_CHOICES.len(){if m.launcher_focus==Some(target){break;}m.control(b"K\t").unwrap();}
     assert_eq!(m.launcher_focus,Some(target));
     pointer(&mut m,w-8,100,false);
     for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
      m.access=access;
      for &(x,span,label) in &fields{
       let scale=if large&&label.len()*18<=span{3}else{2};
       let pitch=if label.len()*6*scale<=span{6*scale}else{5*scale+1};
       for dy in 0..if large{21}else{14}{
        let mut pixels=vec![0;usize::from(w)];m.render_row(h-203+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
        for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let expected=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
         assert_eq!(pixels[x+dx]==ink,expected,"{label:?} {w} {dy} {dx}");}
       }
      }
     }
     assert_eq!(m.calculator,before);
    }
   }
   m.control(b"K\n").unwrap();
   assert_eq!(m.calculator.memory,Some(i32::MAX-1));assert_eq!(m.calculator.entry,1);
   assert_eq!(m.calculator.memory_undo,Some(Some(i32::MAX)));
  }
 }
 #[test]fn memory_undo_focus_previews_exact_value_or_empty_without_mutating(){
  use HistoryAction as A;
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for key in b"s2147483648"{m.control(&[b'U',*key]).unwrap();}
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   click(&mut m,100,h-140); // store signed minimum
   assert_eq!(m.calculator.memory,Some(i32::MIN));
   // Store focuses Back; advance to Undo. First store previews an empty register.
   m.control(b"K\t").unwrap();
   for _ in 0..MEMORY_CHOICES.len(){if m.launcher_focus==Some(6){break;}m.control(b"K\t").unwrap();}
   assert_eq!(m.launcher_focus,Some(6));
   assert!(m.calculator.history_enabled(HistoryPage::Memory,A::MemoryUndo));
   for (previous,number) in [(None,b"EMPTY".as_slice()),(Some(i32::MIN),b"-2147483648")]{
    let before=m.calculator;
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (x,label,count) in [(42,b"UNDO TO".as_slice(),132usize),(174,number,132)]{
      let top=i32::from(h)-203;
      for y in top..top+14{
       let mut actual=vec![0;usize::from(w)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       let mut expected=vec![0;usize::from(w)];SceneRow{y,pixels:&mut expected}.text(x as i32,top,label,ink);
       assert!(actual[x..x+count].iter().zip(&expected[x..x+count]).all(|(&a,&e)|(a==ink)==(e==ink)));
      }
     }
    }
    assert_eq!(m.calculator,before);assert_eq!(m.calculator.memory_undo,Some(previous));
    m.access=0;m.control(b"K\t").unwrap();assert_eq!(m.calculator,before);
    if previous.is_none(){
     click(&mut m,250,h-69); // clear creates signed previous register
     m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(6));
    }
   }
   assert_eq!(m.calculator.memory,None);assert_eq!(m.calculator.entry,i32::MIN);
   assert!(m.calculator.history_enabled(HistoryPage::Memory,A::MemoryUndo));
  }
 }
 #[test]fn memory_history_picker_requires_explicit_store_and_keeps_current_input(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for key in b"12+3=x6+4=x7"{m.control(&[b'U',*key]).unwrap();}
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   let original=m.calculator;
   click(&mut m,235,h-274);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::MemoryHistory)));
   click(&mut m,110,h-202);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::MemoryConfirm(1))));
   assert_eq!(m.calculator,original);m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::MemoryHistory)));assert_eq!(m.calculator,original);
   click(&mut m,110,h-202);click(&mut m,270,h-90);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Memory)));assert_eq!(m.calculator.memory,Some(15));
   assert_eq!((m.calculator.entry,m.calculator.first,m.calculator.history),(original.entry,original.first,original.history));
   click(&mut m,310,h-274);assert_eq!(m.calculator.memory,None);
  }
 }
 #[test]fn memory_page_supports_pointer_keyboard_and_safe_recall_at_both_sizes(){
  use HistoryAction as A;
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let original=m.frame.windows;route(&mut m);
   for key in b"12+3="{m.control(&[b'U',*key]).unwrap();}
   let history=m.calculator.history;
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Memory)));
   assert_eq!(m.launcher_focus,Some(4));
   let before=m.calculator;m.control(b"U9").unwrap();assert_eq!(m.calculator,before);
   click(&mut m,100,h-140);assert_eq!(m.calculator.memory,Some(15));
   assert_eq!(m.calculator.history,history);assert_eq!(m.calculator.entry,15);
   // Compare actual register pixels with the existing independent font.
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,label,count) in [(36,281,b"CALC MEMORY".as_slice(),132usize),(174,249,b"15",132),(174,226,b"15",132),(42,203,b"MEMORY STORED",300),(42,181,b"RECALL READY",300)]{
     let top=i32::from(h)-offset;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(w)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(w)];SceneRow{y,pixels:&mut expected}.text(x as i32,top,label,ink);
      assert!(actual[x..x+count].iter().zip(expected[x..x+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
     }
    }
   }
   m.access=0;
   click(&mut m,100,h-69);assert_eq!(m.launcher_focus,Some(MEMORY_ENTRY));
   click(&mut m,100,h-90);m.control(b"U7").unwrap();
   assert_eq!(m.calculator.entry,7);
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   assert!(!m.calculator.history_enabled(HistoryPage::Memory,A::MemoryRecall));
   click(&mut m,250,h-140);assert_eq!(m.calculator.entry,7);
   click(&mut m,100,h-105);assert_eq!(m.calculator.memory,Some(22));
   click(&mut m,100,h-69);click(&mut m,100,h-90);m.control(b"Ux").unwrap();
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   // From Back, Up goes to disabled Sub, Add and then enabled Recall.
   m.control(&[b'K',0x10]).unwrap();assert_eq!(m.launcher_focus,Some(1));
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Calculator));
   assert_eq!(m.calculator.entry,22);assert_eq!(m.calculator.status,b"MEMORY LOADED");
   assert_eq!(m.calculator.history,history);assert_eq!(m.frame.windows,original);assert!(!m.open_notes);
   click(&mut m,310,h-274);click(&mut m,250,h-58);
   m.control(b"U\0").unwrap();assert_eq!(m.calculator,Calculator::new());
   assert!(m.settings==Some(SettingsPage::Calculator));
  }
 }
 #[test]fn direct_physical_number_keys_share_keypad_and_are_scoped_to_utility(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let original=m.frame.windows;
   m.control(b"U9").unwrap();assert_eq!(m.calculator,Calculator::new());
   route(&mut m);assert_eq!(m.acknowledgement_mode(),super::super::desktop_launch::UTILITY_INPUT);
   for &key in b"128/0="{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator.status,b"DIVIDE BY ZERO");
   m.control(&[b'U',8]).unwrap();m.control(b"U8").unwrap();m.control(b"U=").unwrap();
   assert_eq!(m.calculator.entry,16);assert_eq!(m.calculator.status,b"RESULT");
   assert_eq!(m.launcher_focus,Some(18));assert!(m.calculator.has_record(0));
   click(&mut m,310,h-274);
   let pending=m.calculator;let focused=m.launcher_focus;
   assert_eq!(m.acknowledgement_mode(),super::super::desktop_launch::UTILITY_INPUT);
   for key in [b'9',b'x',b'=',b'q',b'R',b'a']{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator,pending);assert_eq!(m.launcher_focus,focused);
   click(&mut m,90,h-90);
   for &key in b"x12+3="{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator.entry,15);assert_eq!(m.calculator.status,b"RESULT");
   for &key in b"xs9/2="{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator.entry,-4);
   for &key in b"x7*6="{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.calculator.entry,42);
   m.control(b"U%").unwrap();m.control(b"U5").unwrap();m.control(b"U=").unwrap();
   assert_eq!(m.calculator.entry,2);
   m.control(b"U\0").unwrap();assert_eq!(m.calculator,Calculator::new());assert_eq!(m.launcher_focus,None);
   assert_eq!(m.front(),1);assert_eq!(m.frame.windows,original);
   assert_eq!(m.acknowledgement_mode(),super::super::desktop_launch::UTILITY_INPUT);
   m.control(b"Ka").unwrap();m.control(b"U1").unwrap();
   assert_eq!(m.front(),1);assert_eq!(m.frame.windows,original);assert_eq!(m.acknowledgement_mode(),0);
   m.control(b"Ka").unwrap();m.control(b"Kg").unwrap();assert_eq!(m.acknowledgement_mode(),4);
   let before=m.wire();m.control(b"U1").unwrap();m.control(b"Uq").unwrap();m.control(b"U\0").unwrap();
   assert_eq!(m.wire(),before);assert_eq!(m.acknowledgement_mode(),4);

  }
 }
 #[test]fn history_review_and_confirmation_preserve_current_work_and_existing_focus(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let original=m.frame.windows;route(&mut m);
   for (x,y) in [(70,124),(150,124),(150,186),(310,186),(150,186),(230,62)]{click(&mut m,x,h-y);}
   assert_eq!(m.calculator.entry,16);assert!(m.calculator.has_record(0));
   click(&mut m,70,h-62); // Clear calculation, preserve history.
   click(&mut m,310,h-274);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::List)));
   let before=m.calculator;
   m.control(b"K\n").unwrap(); // Current first record, preview only.
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert_eq!(m.calculator,before);assert_eq!(m.launcher_focus,Some(0));
   m.control(b"K\n").unwrap(); // Back, not Use.
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::List)));
   assert_eq!(m.calculator,before);assert_eq!(m.launcher_focus,Some(0));
   m.control(b"K\n").unwrap();m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::Calculator));assert_eq!(m.calculator.entry,16);
   assert_eq!(m.calculator.status,b"RESULT LOADED");
   click(&mut m,70,h-186); // Start a new pending value, do not silently replace it.
   assert_eq!(m.calculator.entry,7);
   click(&mut m,310,h-274);click(&mut m,100,h-237);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert!(!m.calculator.can_use(0));
   let pending=m.calculator;
   click(&mut m,260,h-90);assert_eq!(m.calculator,pending);
   click(&mut m,100,h-90); // Back to list
   click(&mut m,260,h-90);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::ConfirmClear)));
   m.control(b"K\n").unwrap(); // Cancel is selected by default.
   assert_eq!(m.calculator,pending);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::List)));
   assert_eq!(m.launcher_focus,Some(5));m.control(b"K\n").unwrap();
   click(&mut m,260,h-90); // Explicit confirmation.
   assert!(!m.calculator.has_history());assert_eq!(m.calculator.entry,7);assert_eq!(m.calculator.first,pending.first);
   click(&mut m,100,h-237); // Empty row has no action.
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::List)));
   click(&mut m,100,h-90);assert!(m.settings==Some(SettingsPage::Calculator));assert_eq!(m.calculator.entry,7);
   assert_eq!(m.frame.windows,original);assert_eq!(m.front(),1);assert!(!m.open_notes);
   // A quarantined explicit history view cannot retain stale records or consent.
   click(&mut m,310,h-274);m.quarantine_pointer();
   assert!(m.settings==Some(SettingsPage::Calculator));assert_eq!(m.calculator,Calculator::new());
  }
 }
 #[test]fn converter_copy_of_completed_record_preserves_busy_calculator_and_navigation(){
  use super::super::desktop_converter::Converter;
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let original=m.frame.windows;
   // Start from Apps Tools, preserving its separate return route.
   m.control(b"Ka").unwrap();click(&mut m,305,h-57);click(&mut m,90,h-200);
   assert!(m.settings==Some(SettingsPage::Calculator));assert!(m.utility_origin==Some(super::super::UtilityOrigin::Apps));
   for (x,y) in [(70,124),(150,124),(150,186),(310,186),(150,186),(230,62)]{click(&mut m,x,h-y);}
   assert_eq!(m.calculator.entry,16);
   click(&mut m,70,h-186); // New unfinished 7, not the completed 16.
   click(&mut m,310,h-274);click(&mut m,100,h-237);
   let pending=m.calculator;assert_eq!(pending.entry,7);assert!(!pending.can_use(0));
   assert_eq!(m.launcher_focus,Some(0));
   m.control(&[b'K',0x10]).unwrap();assert_eq!(m.launcher_focus,Some(DIVISION_ENTRY));
   m.control(&[b'K',0x10]).unwrap();assert_eq!(m.launcher_focus,Some(CONVERT_ENTRY));
   m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::Converter));assert_eq!(m.utility_from_history,Some(0));
   assert_eq!(m.converter,Converter::seeded(16));assert_eq!(m.calculator,pending);
   click(&mut m,70,h-186);assert_eq!(m.converter,Converter::seeded(167));
   assert_eq!(m.calculator,pending);
   m.control(b"U9").unwrap();assert_eq!(m.converter,Converter::seeded(1679));
   assert_eq!(m.calculator,pending);
   click(&mut m,310,h-62);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert_eq!(m.launcher_focus,Some(CONVERT_ENTRY));assert_eq!(m.converter,Converter::new());
   assert_eq!(m.calculator,pending);assert!(m.utility_from_history.is_none());
   // Reopen via the restored focus; each copy starts again from the record.
   m.control(b"K\n").unwrap();assert_eq!(m.converter,Converter::seeded(16));
   click(&mut m,310,h-62);click(&mut m,100,h-90);click(&mut m,100,h-90);
   assert!(m.settings==Some(SettingsPage::Calculator));assert_eq!(m.calculator,pending);
   click(&mut m,310,h-62);assert!(m.settings==Some(SettingsPage::Utilities));assert_eq!(m.calculator,Calculator::new());
   assert_eq!(m.frame.windows,original);assert_eq!(m.front(),1);assert!(!m.open_notes);
  }
 }
 #[test]fn converter_copy_rejects_negative_and_missing_records_and_quarantines_history(){
  use super::super::desktop_converter::Converter;
  let mut m=fixture(800,600);route(&mut m);
  // Completed negative result is not reinterpreted as an unsigned integer.
  for key in [Key::Digit(1),Key::Op(Operator::Sub),Key::Digit(2),Key::Equal]{m.calculator.apply(key);}
  assert_eq!(m.calculator.entry,-1);assert_eq!(m.calculator.converted_value(0),None);
  assert_eq!(m.calculator.converted_value(1),None);assert_eq!(m.calculator.converted_value(255),None);
  click(&mut m,310,326);click(&mut m,100,363);
  assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
  let original=m.calculator;
  assert!(!m.launcher_choice_enabled(LauncherAction::CalculatorHistory(HistoryAction::Convert)));
  assert!(!m.launcher_choice_enabled(LauncherAction::CalculatorHistory(HistoryAction::ToCapacity)));
  assert_eq!(m.calculator.negative_bits(0),Some(u32::MAX));
  assert_eq!(m.calculator.negative_bits(1),None);assert_eq!(m.calculator.negative_bits(255),None);
  click(&mut m,260,484);assert_eq!(m.calculator,original);assert_eq!(m.utility_from_history,Some(0));
  assert_eq!(m.converter,Converter::seeded_bit_review(u32::MAX));
  assert!(m.converter.transfer_value().is_none()); // Never import a negative pattern as magnitude.
  click(&mut m,310,538); // Directly return to the exact original history item.
  assert_eq!(m.calculator,original);assert_eq!(m.converter,Converter::new());assert!(m.utility_from_history.is_none());
  click(&mut m,100,510);click(&mut m,100,510); // Back through list to calculator.
  m.calculator.apply(Key::Clear);
  for key in [Key::Digit(2),Key::Op(Operator::Sub),Key::Digit(2),Key::Equal]{m.calculator.apply(key);}
  assert_eq!(m.calculator.converted_value(0),Some(0));assert_eq!(m.calculator.converted_value(1),None);
  click(&mut m,310,326);click(&mut m,100,363);click(&mut m,260,484);
  assert_eq!(m.converter,Converter::seeded(0));
  m.quarantine_pointer();assert!(m.utility_from_history.is_none());assert_eq!(m.converter,Converter::new());
  assert_eq!(m.calculator,Calculator::new());assert!(m.settings==Some(SettingsPage::Calculator));
 }
 #[test]fn signed_minimum_bit_review_is_explicit_and_never_displaces_busy_calculator(){
  use super::super::desktop_converter::Converter;
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &byte in b"s2147483648+0="{m.control(&[b'U',byte]).unwrap();}
   assert_eq!(m.calculator.entry,i32::MIN);
   m.control(b"U7").unwrap();let busy=m.calculator;
   click(&mut m,310,h-274);click(&mut m,100,h-237);
   assert_eq!(m.calculator.converted_value(0),None);
   assert_eq!(m.calculator.negative_bits(0),Some(0x8000_0000));
   assert!(!m.launcher_choice_enabled(LauncherAction::CalculatorHistory(HistoryAction::ToCapacity)));
   pointer(&mut m,w-8,h/2,false);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    let label=b"VIEW BITS";
    for dy in 0..14{
     let mut pixels=vec![0;usize::from(w)];m.render_row(h-123+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..133{let i=dx/12;let bit=dx%12;let lit=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
      assert_eq!(pixels[205+dx]==ink,lit);}
    }
   }
   m.control(&[b'K',0x10]).unwrap();assert_eq!(m.launcher_focus,Some(CONVERT_ENTRY));
   m.control(b"K\n").unwrap();
   assert_eq!(m.converter,Converter::seeded_bit_review(0x8000_0000));
   assert_eq!(m.calculator,busy);assert!(m.converter.transfer_value().is_none());
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (off,label) in [(if large{230}else{226},b"2147483648".as_slice()),(if large{202}else{198},b"-2147483648") ]{
      let scale=if large&&label.len()*18<=192{3}else{2};let pitch=6*scale;
      for dy in 0..if large{21}else{14}{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..192{let i=dx/pitch;let bit=dx%pitch;let lit=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[150+dx]==ink,lit,"signed bit review full label");}
      }
     }
    }
   }
   m.control(b"U1").unwrap();assert_eq!(m.converter,Converter::seeded_bit_review(0x8000_0000));
   click(&mut m,310,h-62);
   assert!(matches!(m.settings,Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0)))));
   assert_eq!(m.launcher_focus,Some(CONVERT_ENTRY));assert_eq!(m.calculator,busy);
   assert_eq!(m.converter,Converter::new());assert!(m.utility_from_history.is_none());
   m.control(b"K\n").unwrap();assert_eq!(m.converter,Converter::seeded_bit_review(0x8000_0000));
   m.quarantine_pointer();assert_eq!(m.calculator,Calculator::new());assert_eq!(m.converter,Converter::new());
  }
 }
 #[test]fn capacity_copy_preserves_busy_calculator_and_both_directions(){
  use super::super::desktop_capacity::Capacity;
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,305,h-57);click(&mut m,90,h-200);
   for key in b"128/8="{m.control(&[b'U',*key]).unwrap();}
   assert_eq!(m.calculator.entry,16);m.control(b"U7").unwrap();
   click(&mut m,310,h-274);click(&mut m,100,h-237);
   let prior=m.calculator;assert!(!prior.can_use(0));
   // Focus can explicitly select Data Size without opening a copied value
   // via an unfocused Enter or overwriting the current unfinished input.
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(CAPACITY_ENTRY));
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Capacity));
   assert_eq!(m.capacity,Capacity::seeded(16));assert_eq!(m.utility_from_history,Some(0));
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;for y in i32::from(h)-281..i32::from(h)-267{
     let mut actual=vec![0;usize::from(w)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;usize::from(w)];SceneRow{y,pixels:&mut expected}.text(282,i32::from(h)-281,b"COPY",ink);
     assert!(actual[282..330].iter().zip(expected[282..330].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
    }
   }
   m.access=0;assert_eq!(m.calculator,prior);m.control(b"U7").unwrap();assert_eq!(m.capacity,Capacity::seeded(167));
   m.control(b"Us").unwrap();m.control(b"U2").unwrap();assert_eq!(m.calculator,prior);
   click(&mut m,310,h-62);assert_eq!(m.capacity,Capacity::new());
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert_eq!(m.launcher_focus,Some(CAPACITY_ENTRY));assert_eq!(m.calculator,prior);
   m.control(b"K\n").unwrap();assert_eq!(m.capacity,Capacity::seeded(16));
   assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
   m.quarantine_pointer();assert_eq!(m.capacity,Capacity::new());assert_eq!(m.calculator,Calculator::new());
   assert!(m.settings==Some(SettingsPage::Calculator));assert!(m.utility_from_history.is_none());
   // Recovery requires a fresh physical release before another click.
   pointer(&mut m,w-8,h/2,false);
   // Negative history records cannot be converted or copied into u64.
   for key in [Key::Digit(1),Key::Op(Operator::Sub),Key::Digit(2),Key::Equal]{m.calculator.apply(key);}
   click(&mut m,310,h-274);click(&mut m,100,h-237);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert!(!m.launcher_choice_enabled(LauncherAction::CalculatorHistory(HistoryAction::ToCapacity)));
   click(&mut m,260,h-58);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert_eq!(m.capacity,Capacity::new());
  }
 }
 #[test]fn history_exact_record_and_detail_glyphs_fit_native_viewports(){
  for (w,h,mask,contrast) in [(640,480,[0xff0000,0xff00,0xff],false),(1280,800,[0xff,0xff00,0xff0000],true)]{
   let mut m=fixture(w,h);route(&mut m);
   m.access=if contrast{HIGH_CONTRAST|STRONG_FOCUS}else{0};
   for (x,y) in [(70,124),(150,124),(150,186),(310,186),(150,186),(230,62)]{click(&mut m,x,h-y);}
   click(&mut m,310,h-274);pointer(&mut m,w-8,h/2,false);
   let ink=if contrast{0xffffff}else{(mask[0]/255)*38|(mask[1]/255)*53|(mask[2]/255)*80};
   let verify=|m:&Manager,x:usize,y:u16,count:usize,label:&[u8]|{
    for dy in 0..14{
     let mut pixels=vec![0;usize::from(w)];
     m.render_row(y+dy as u16,&mut pixels,mask,|_,_,_|Some(())).unwrap();
     for dx in 0..count{
      let i=dx/12;let bit=dx%12;
      let expected=i<label.len()&&bit<10&&font::glyph(label[i])[dy/2]&(1<<(4-bit/2))!=0;
      assert_eq!(pixels[x+dx]==ink,expected,"{w} {x} {dy} {dx}");
     }
    }
   };
   verify(&m,42,h-245,296,b"1 RESULT 16");
   m.control(b"K\n").unwrap();
   for (y,label) in [(250,b"128".as_slice()),(226,b"DIV"),(202,b"8"),(178,b"16")]{verify(&m,174,h-y,132,label);}
   verify(&m,42,h-143,300,b"USE RESULT TO START");
   verify(&m,42,h-123,132,b"EXACT DIV");
   verify(&m,205,h-123,84,b"CONVERT");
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
      (114,h-236,132,b"0"),(42,h-218,232,b"DIVIDE BY ZERO")];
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
    assert!(x>=32&&x+width<=348&&y<=289&&y-rows>=42&&label.len()*12<=(width-20) as usize);
   }
  }
 }
 #[test]fn exact_division_review_is_available_only_for_committed_division_and_never_replaces_busy_input(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;route(&mut m);
   for &key in b"s7/3=x2+3=x9+"{m.control(&[b'U',key]).unwrap();}
   let before=m.calculator;
   click(&mut m,310,h-274);click(&mut m,100,h-236);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert!(!m.calculator.history_enabled(HistoryPage::Detail(0),HistoryAction::Division));
   click(&mut m,100,h-116);assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   click(&mut m,100,h-90);click(&mut m,100,h-203);
   assert!(m.calculator.history_enabled(HistoryPage::Detail(1),HistoryAction::Division));
   assert_eq!(history_choices(HistoryPage::Detail(1),m.calculator).len(),7);
   click(&mut m,100,h-116);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Division(1))));
   assert_eq!(m.calculator,before);assert_eq!(m.frame.windows,windows);
   assert_eq!(m.calculator.division_review(1).unwrap().decimal(),b"-2.33333333");
   m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(1))));
   assert_eq!(m.launcher_focus,Some(DIVISION_ENTRY));assert_eq!(m.calculator,before);
  }
 }
 #[test]fn exact_remainder_review_reuses_native_identity_and_preserves_history_and_signed_register(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &key in b"s9%2="{m.control(&[b'U',key]).unwrap();}
   let before=m.calculator;assert_eq!(before.entry,-1);
   click(&mut m,310,h-274);click(&mut m,100,h-236);click(&mut m,100,h-116);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Remainder(0))));
   let review=m.calculator.division_review(0).unwrap();
   assert_eq!((review.quotient,review.remainder,review.numerator,review.denominator),(-4,-1,-9,2));
   assert_eq!(review.decimal(),b"-4.5");
   assert_eq!(m.calculator,before);m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert_eq!(m.launcher_focus,Some(DIVISION_ENTRY));assert_eq!(m.calculator,before);
  }
 }
 #[test]fn exact_division_glyphs_fit_extreme_signed_values_in_both_access_modes(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &key in b"s2147483648/3="{m.control(&[b'U',key]).unwrap();}
   let before=m.calculator;
   click(&mut m,310,h-274);click(&mut m,100,h-236);click(&mut m,100,h-116);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Division(0))));
   pointer(&mut m,w-8,100,false);
   let fields:[(usize,u16,usize,&[u8]);10]=[
    (42,249,124,b"QUOTIENT"),(174,249,174,b"-715827882"),
    (42,226,124,b"REMAINDER"),(174,226,174,b"-2"),
    (42,203,124,b"NUMERATOR"),(174,203,174,b"-2147483648"),
    (42,180,124,b"DENOM"),(174,180,174,b"3"),
    (42,157,306,b"DECIMAL TRUNCATED"),(42,134,306,b"-715827882.66666666"),
   ];
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;
     for &(x,off,span,text) in &fields{
      let scale=if large&&text.len()*18<=span{3}else{2};
      let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
      assert!((text.len()-1)*pitch+5*scale<=span);
      for dy in 0..if large{21}else{14}{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w} {dy} {dx}");}
      }
     }
    }
   }
   assert_eq!(m.calculator,before);
  }
 }
 #[test]fn history_replay_stages_exact_expression_requires_equal_and_preserves_busy_work(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);route(&mut m);
   for &key in b"s12+3="{m.control(&[b'U',key]).unwrap();}
   m.calculator.memory_action(HistoryAction::MemoryStore);
   let before=m.calculator;let windows=m.frame.windows;
   click(&mut m,310,h-274);click(&mut m,100,h-236);
   assert!(m.calculator.history_enabled(HistoryPage::Detail(0),HistoryAction::Replay));
   click(&mut m,290,h-274);
   assert!(m.settings==Some(SettingsPage::Calculator));assert_eq!(m.launcher_focus,Some(EQUAL_ENTRY));
   assert_eq!(m.calculator.first,Some((-12,Operator::Add)));
   assert_eq!(m.calculator.entry,3);assert_eq!(m.calculator.history,before.history);
   assert_eq!(m.calculator.memory,before.memory);assert!(!m.calculator.result);
   m.control(b"K\n").unwrap();assert_eq!(m.calculator.entry,-9);
   assert_eq!(m.calculator.history[1],before.history[0]);
   for &key in b"x7+"{m.control(&[b'U',key]).unwrap();}
   let busy=m.calculator;
   click(&mut m,310,h-274);click(&mut m,100,h-236);
   assert!(!m.calculator.history_enabled(HistoryPage::Detail(0),HistoryAction::Replay));
   click(&mut m,290,h-274);assert_eq!(m.calculator,busy);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(0))));
   assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]fn history_item_remove_cancel_and_undo_keep_busy_entry_and_memory(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;route(&mut m);
   for &key in b"2+3=x7*6=x4+8="{m.control(&[b'U',key]).unwrap();}
   m.calculator.memory_action(HistoryAction::MemoryStore);
   for &key in b"x9+"{m.control(&[b'U',key]).unwrap();}
   let original=m.calculator;
   click(&mut m,310,h-274);click(&mut m,100,h-203);
   assert_eq!(m.calculator,original);
   click(&mut m,100,h-58);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::ConfirmRemove(1))));
   assert_eq!(m.launcher_focus,Some(0));assert_eq!(m.calculator,original);
   m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(1))));
   assert_eq!(m.launcher_focus,Some(REMOVE_ENTRY));assert_eq!(m.calculator,original);
   m.control(b"K\n").unwrap();
   click(&mut m,260,h-90);
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::List)));
   assert_eq!(m.calculator.history,[original.history[0],original.history[2],None,None]);
   assert_eq!(m.calculator.first,original.first);assert_eq!(m.calculator.entry,original.entry);
   assert_eq!(m.calculator.memory,original.memory);assert_eq!(m.launcher_focus,Some(7));
   m.control(b"K\n").unwrap();assert_eq!(m.calculator,original);assert_eq!(m.launcher_focus,Some(1));
   m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::CalculatorHistory(HistoryPage::Detail(1))));
   assert_eq!(m.calculator,original);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
   click(&mut m,100,h-58);m.control(b"U\0").unwrap();
   assert_eq!(m.calculator,Calculator::new());
   assert!(m.settings==Some(SettingsPage::Calculator));
  }
 }

}

#[cfg(test)]
mod history_remove_tests{
 use super::*;
 #[test]fn selective_history_removal_preserves_order_and_recovery_is_invalidated_by_new_records(){
  let mut c=Calculator::new();
  for (a,b) in [(1,2),(2,3),(3,4),(4,5)]{
   c.apply(Key::Clear);c.apply(Key::Digit(a));c.apply(Key::Op(Operator::Add));c.apply(Key::Digit(b));c.apply(Key::Equal);
  }
  c.memory_action(HistoryAction::MemoryStore);c.apply(Key::Clear);c.apply(Key::Digit(8));
  let original=c;
  for slot in 0..4{
   assert!(c.remove_record(slot));assert!(c.can_undo_remove());
   let mut expected=original.history;expected.copy_within(usize::from(slot)+1..4,usize::from(slot));expected[3]=None;
   assert_eq!(c.history,expected);
   assert_eq!(c.entry,original.entry);assert_eq!(c.memory,original.memory);
   assert_eq!(c.undo_remove(),Some(slot));assert_eq!(c,original);assert_eq!(c.undo_remove(),None);
  }
  assert!(c.remove_record(2));assert!(!c.remove_record(3));assert!(c.can_undo_remove());
  c.apply(Key::Op(Operator::Div));c.apply(Key::Digit(0));c.apply(Key::Equal);assert!(c.can_undo_remove());
  c.apply(Key::Delete);c.apply(Key::Digit(2));c.apply(Key::Equal);assert!(!c.can_undo_remove());
  assert!(c.remove_record(0));c.clear_history();assert!(!c.can_undo_remove());
 }
 #[test]
 fn integer_division_review_preserves_signed_quotient_and_exact_rational(){
  for (a,b,q,r,num,den,decimal,exact) in [
   (7,3,2,1,7,3,b"2.33333333".as_slice(),false),
   (-7,3,-2,-1,-7,3,b"-2.33333333",false),
   (7,-3,-2,1,-7,3,b"-2.33333333",false),
   (-7,-3,2,-1,7,3,b"2.33333333",false),
   (1,8,0,1,1,8,b"0.125",true),
   (-1,8,0,-1,-1,8,b"-0.125",true),
   (0,-3,0,0,0,1,b"0",true),
   (i32::MIN,1,i32::MIN,0,i64::from(i32::MIN),1,b"-2147483648",true),
   (i32::MIN,-2,1073741824,0,1073741824,1,b"1073741824",true),
   (1,i32::MIN,0,1,-1,2147483648,b"-0.00000000",false),
  ]{
   let record=Record{a,op:Operator::Div,b,result:q};
   let view=DivisionReview::from_record(record).unwrap();
   assert_eq!((view.quotient,view.remainder,view.numerator,view.denominator),(q,r,num,den));
   assert_eq!(view.decimal(),decimal);assert_eq!(view.exact,exact);
   assert_eq!(i64::from(q)*i64::from(b)+i64::from(r),i64::from(a));
  }
  for record in [Record{a:1,op:Operator::Div,b:0,result:0},
   Record{a:i32::MIN,op:Operator::Div,b:-1,result:i32::MIN},
   Record{a:7,op:Operator::Div,b:3,result:3},Record{a:7,op:Operator::Rem,b:3,result:2}]{
   assert!(DivisionReview::from_record(record).is_none());
  }
  let mut c=Calculator::new();for key in [Key::Digit(7),Key::Op(Operator::Div),Key::Digit(3),Key::Equal]{c.apply(key);}
  let before=c;assert_eq!(c.division_review(0).unwrap().decimal(),b"2.33333333");assert_eq!(c,before);
  assert!(c.division_review(4).is_none());
 }

 #[test]
 fn division_identity_and_decimal_prefix_agree_with_independent_integer_arithmetic(){
  for a in -128i32..=128{
   for b in -64i32..=64{
    if b==0{continue;}
    let (q,r)=(a/b,a%b);
    for record in [Record{a,op:Operator::Div,b,result:q},Record{a,op:Operator::Rem,b,result:r}]{
     let view=DivisionReview::from_record(record).unwrap();
     assert_eq!((view.quotient,view.remainder),(q,r));
     assert_eq!(view.numerator*i64::from(b),i64::from(a)*view.denominator as i64);
     assert!(view.denominator>0);
     for divisor in 2..=view.denominator{assert!(view.denominator%divisor!=0||view.numerator.unsigned_abs()%divisor!=0);}
     let decimal=core::str::from_utf8(view.decimal()).unwrap();
     let (sign,body)=if let Some(rest)=decimal.strip_prefix('-'){(-1i128,rest)}else{(1,decimal)};
     let (whole,frac)=body.split_once('.').unwrap_or((body,""));
     assert!(frac.len()<=8);
     assert_eq!(sign<0,a!=0&&((a<0)!=(b<0)));
     let scale=10i128.pow(frac.len() as u32);
     let fraction=if frac.is_empty(){0}else{frac.parse::<i128>().unwrap()};
     let scaled=whole.parse::<i128>().unwrap()*scale+fraction;
     let actual=i128::from(a.unsigned_abs())*scale;
     assert_eq!(scaled,actual/i128::from(b.unsigned_abs()));
     assert_eq!(view.exact,actual%i128::from(b.unsigned_abs())==0);
     if !view.exact{assert_eq!(frac.len(),8);}
    }
   }
  }
 }

}
