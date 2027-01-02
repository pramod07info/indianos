//! Native bounded fixed-point arithmetic, separate from retained integer
//! calculator input and history. No floating-point, storage or app dispatch.
use super::desktop_calculator::{self,Key,Operator,ArithmeticError};
use super::{LauncherAction,LauncherChoice,SceneRow};
#[path="desktop_decimal_units.rs"]
mod units;
pub(super) use units::UnitPair;
#[path="desktop_decimal_percent.rs"]
mod percent;
pub(super) use percent::PercentMode;
const SCALE:i64=1000;
const LIMIT:i64=999_999_999; // 999999.999; two scaled operands multiply in i64.
const PLACES:u8=3;
const HISTORY:usize=4;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum DecimalKey{Key(Key),Point}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum HistoryPage{List,Detail(u8),Clear,Memory,UnitMenu,UnitMore,UnitExtra,UnitDetail(UnitPair,bool),UnitFormula(UnitPair,bool),PercentMenu,PercentReview(PercentMode),PercentSummary,Transform,ConfirmRemove(u8),Removed,Summary,Stats,RecordMemory(u8),Ratio(u8)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum HistoryAction{Open,Select(u8),Back,Use,Replay,Clear,ConfirmClear,CancelClear,MemoryOpen,Memory(MemoryAction),UnitOpen,UnitEdit,UnitSelect(UnitPair),UnitSwitch,UnitUse,UnitNext,UnitPrevious,UnitFormula,PercentOpen,PercentSelect(PercentMode),PercentUse,PercentSummary,TransformOpen,TransformApply,Remove,CancelRemove,ConfirmRemove,RemovedOpen,RestoreRemoved,SummaryOpen,StatsOpen,RecordMemoryOpen,RatioOpen}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum MemoryAction{Store,Recall,Add,Sub,Clear,Undo,Redo}
impl DecimalKey{
 pub(super) fn physical(key:u8)->Option<Self>{
  if key==b'.'{Some(Self::Point)}
  else{match Key::physical(key)?{Key::Op(Operator::Rem)=>None,key=>Some(Self::Key(key))}}
 }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct DecimalRecord{first:i64,operator:Operator,second:i64,result:i64,truncated:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct DivisionRatio{numerator:i64,denominator:u64,remainder:i64,remainder_denominator:u64,value:i64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct EntryState{
 units:i64,typed:bool,negative:bool,places:Option<u8>,invalid:bool,result:bool,
 first:Option<(i64,Operator)>,repeat:Option<(Operator,i64)>,status:&'static[u8],
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct TransformRecovery{next:EntryState,redo:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct DecimalCalculator{
 units:i64,typed:bool,negative:bool,places:Option<u8>,invalid:bool,result:bool,
 first:Option<(i64,Operator)>,repeat:Option<(Operator,i64)>,status:&'static[u8],
 history:[Option<DecimalRecord>;HISTORY],removed:Option<(u8,DecimalRecord)>,
 transformation:Option<TransformRecovery>,
 memory:Option<i64>,memory_undo:Option<Option<i64>>,memory_redo:Option<Option<i64>>,memory_status:&'static[u8],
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
 pub(super) const fn new()->Self{Self{units:0,typed:false,negative:false,places:None,invalid:false,result:false,first:None,repeat:None,status:b"ENTER A NUMBER",history:[None;HISTORY],removed:None,transformation:None,memory:None,memory_undo:None,memory_redo:None,memory_status:b"SESSION ONLY"}}
 fn entry_state(self)->EntryState{EntryState{units:self.units,typed:self.typed,negative:self.negative,places:self.places,
  invalid:self.invalid,result:self.result,first:self.first,repeat:self.repeat,status:self.status}}
 fn restore_entry(&mut self,v:EntryState){
  self.units=v.units;self.typed=v.typed;self.negative=v.negative;self.places=v.places;self.invalid=v.invalid;
  self.result=v.result;self.first=v.first;self.repeat=v.repeat;self.status=v.status;
 }
 fn record_transform(&mut self,before:EntryState){
  if self.entry_state()!=before{self.transformation=Some(TransformRecovery{next:before,redo:false});}
 }
 fn transform_recovery(self)->Option<TransformRecovery>{
  self.transformation.filter(|_|self.first.is_none()&&!self.invalid)
 }
 pub(super) fn recover_transform(&mut self)->bool{
  let Some(point)=self.transform_recovery()else{return false;};
  let current=self.entry_state();self.restore_entry(point.next);
  self.transformation=Some(TransformRecovery{next:current,redo:!point.redo});true
 }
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
    self.history[0]=Some(DecimalRecord{first:a,operator:op,second:b,result:value,truncated});self.removed=None;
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
  let prior=self.entry_state();
  match key{
   Point=>{
    if self.result{self.clear_entry();}
    if self.places.is_none(){self.places=Some(0);self.typed=true;self.status=self.prompt();}
   },
   Key(key)=>self.apply_key(key),
  }
  if self.entry_state()!=prior{self.transformation=None;}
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
 fn memory_input(self)->Option<i64>{(self.typed&&!self.invalid).then_some(self.units)}
 fn can_recall(self)->bool{self.memory.is_some()&&self.first.is_none()&&!self.invalid&&(self.result||(!self.typed&&!self.negative))}
 fn memory_candidate_for(self,value:i64,action:MemoryAction)->Option<i64>{
  let base=self.memory.unwrap_or(0);
  match action{MemoryAction::Store=>Some(value),MemoryAction::Add=>base.checked_add(value),MemoryAction::Sub=>base.checked_sub(value),_=>None}.filter(|&v|bounded(v))
 }
 fn memory_candidate(self,action:MemoryAction)->Option<i64>{self.memory_candidate_for(self.memory_input()?,action)}
 fn record_memory_candidate(self,slot:u8,action:MemoryAction)->Option<i64>{self.memory_candidate_for(self.record(slot)?.result,action)}
 pub(super) fn update_record_memory(&mut self,slot:u8,action:MemoryAction)->bool{
  if !matches!(action,MemoryAction::Store|MemoryAction::Add|MemoryAction::Sub)||!self.has_record(slot){return false;}
  let Some(value)=self.record_memory_candidate(slot,action)else{self.memory_status=b"MEMORY OUT OF RANGE";return false;};
  self.change_memory(Some(value));self.memory_status=if action==MemoryAction::Store{b"MEMORY STORED"}else{b"MEMORY UPDATED"};true
 }
 fn change_memory(&mut self,next:Option<i64>){
  if self.memory!=next{self.memory_undo=Some(self.memory);self.memory_redo=None;self.memory=next;}
 }
 pub(super) fn memory_action(&mut self,action:MemoryAction)->bool{
  use MemoryAction::*;
  match action{
   Store|Add|Sub=>{
    if self.memory_input().is_none(){return false;}
    let Some(value)=self.memory_candidate(action)else{self.memory_status=b"MEMORY OUT OF RANGE";return false;};
    self.change_memory(Some(value));self.memory_status=if action==Store{b"MEMORY STORED"}else{b"MEMORY UPDATED"};true
   }
   Recall=>{
    if !self.can_recall(){return false;}
    let value=self.memory.unwrap();self.transformation=None;self.clear_entry();self.units=value;self.typed=true;self.negative=value<0;self.places=used_places(value);self.result=true;self.status=b"MEMORY RECALLED";self.memory_status=b"MEMORY RECALLED";true
   }
   Clear=>{if self.memory.is_none(){return false;}self.change_memory(None);self.memory_status=b"MEMORY CLEARED";true}
   Undo=>{let Some(previous)=self.memory_undo.take()else{return false;};self.memory_redo=Some(self.memory);self.memory=previous;self.memory_status=b"MEMORY RESTORED";true}
   Redo=>{let Some(next)=self.memory_redo.take()else{return false;};self.memory_undo=Some(self.memory);self.memory=next;self.memory_status=b"MEMORY REDONE";true}
  }
 }
 pub(super) fn can_use_conversion(self,pair:UnitPair,reverse:bool)->bool{
  self.first.is_none()&&self.memory_input().is_some_and(|input|pair.convert(input,reverse).is_ok())
 }
 pub(super) fn use_conversion(&mut self,pair:UnitPair,reverse:bool)->bool{
  if !self.can_use_conversion(pair,reverse){return false;}
  let before=self.entry_state();let value=pair.convert(self.units,reverse).unwrap();
  self.clear_entry();self.units=value.units;self.typed=true;self.places=used_places(self.units);
  self.negative=self.units<0;self.result=true;self.status=if value.truncated{b"CONVERTED TRUNCATED"}else{b"CONVERTED EXACT"};
  self.record_transform(before);true
 }
 fn percent_preview(self,mode:PercentMode)->Option<Result<units::Conversion,ArithmeticError>>{
  Some(mode.evaluate(self.memory?,self.memory_input()?))
 }
 fn can_use_percent(self,mode:PercentMode)->bool{
  self.first.is_none()&&self.percent_preview(mode).is_some_and(|r|r.is_ok())
 }
 pub(super) fn use_percent(&mut self,mode:PercentMode)->bool{
  if !self.can_use_percent(mode){return false;}
  let before=self.entry_state();let value=self.percent_preview(mode).unwrap().unwrap();
  self.clear_entry();self.units=value.units;self.typed=true;self.negative=self.units<0;
  self.places=used_places(self.units);self.result=true;
  self.status=if value.truncated{b"PERCENT TRUNCATED"}else{b"PERCENT EXACT"};
  self.record_transform(before);true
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
  self.transformation=None;self.clear_entry();self.units=record.result;self.negative=self.units<0;
  self.typed=true;self.places=used_places(self.units);self.result=true;
  self.status=if record.truncated{b"LOADED TRUNCATED"}else{b"RESULT LOADED"};
  true
 }
 pub(super) fn replay(&mut self,slot:u8)->bool{
  if !self.can_use(slot){return false;}
  let record=self.record(slot).unwrap();
  self.transformation=None;self.clear_entry();self.first=Some((record.first,record.operator));
  self.units=record.second;self.negative=self.units<0;self.typed=true;
  self.places=used_places(self.units);self.status=b"PRESS EQUAL";
  true
 }
 pub(super) fn clear_history(&mut self){self.history=[None;HISTORY];self.repeat=None;self.transformation=None;self.removed=None;}
 pub(super) fn remove_record(&mut self,slot:u8)->bool{desktop_calculator::remove_history_record(&mut self.history,&mut self.removed,slot)}
 pub(super) fn restore_removed(&mut self)->Option<u8>{desktop_calculator::restore_history_record(&mut self.history,&mut self.removed)}
 fn division_ratio(self,slot:u8)->Option<DivisionRatio>{
  let record=self.record(slot)?;
  if record.operator!=Operator::Div||evaluate(record.first,record.operator,record.second).ok()!=Some((record.result,record.truncated)){return None;}
  let (numerator,denominator)=desktop_calculator::reduced_ratio(record.first,record.second)?;
  // The scaled remainder is a fraction of one milliunit; reduce it
  // independently with the divisor sign included.
  let residual=record.first.checked_mul(SCALE)?.checked_rem(record.second)?;
  let (remainder,remainder_denominator)=desktop_calculator::reduced_ratio(residual,record.second)?;
  Some(DivisionRatio{numerator,denominator,remainder,remainder_denominator,value:record.result})
 }
 fn history_summary(self)->Option<desktop_calculator::HistorySummary>{
  desktop_calculator::summarize_history(&self.history,|record|record.result)
 }
 fn history_stats(self)->Option<[i64;6]>{
  desktop_calculator::history_statistics(&self.history,|record|record.result)
 }
 fn truncated_count(self)->usize{self.history.iter().flatten().filter(|record|record.truncated).count()}
 pub(super) fn history_label(self,slot:u8)->Option<([u8;20],usize)>{
  let record=self.record(slot)?;
  let (digits,n)=format_value(record.result,record.result<0,used_places(record.result));
  let prefix:&[u8]=if record.truncated{b"1 TRUNC "}else{b"1 RESULT "};
  let mut out=[0u8;20];out[..prefix.len()].copy_from_slice(prefix);out[0]+=slot;
  out[prefix.len()..prefix.len()+n].copy_from_slice(&digits[..n]);Some((out,prefix.len()+n))
 }
 pub(super) fn value(self)->([u8;12],usize){format_value(self.units,self.negative,self.places)}
 pub(super) fn choices(self)->&'static[LauncherChoice]{
  if self.can_cancel_op(){&CANCEL_CHOICES}else{&CHOICES}
 }
 pub(super) fn history_enabled(self,page:HistoryPage,action:HistoryAction)->bool{
  match (page,action){
   (HistoryPage::List,HistoryAction::Select(slot))=>self.has_record(slot),
   (HistoryPage::List,HistoryAction::MemoryOpen|HistoryAction::UnitOpen|HistoryAction::PercentOpen|HistoryAction::TransformOpen|HistoryAction::SummaryOpen)=>true,
   (HistoryPage::Summary,HistoryAction::StatsOpen)=>self.has_history(),
   (HistoryPage::Transform,HistoryAction::TransformApply)=>self.transform_recovery().is_some(),
   (HistoryPage::Transform,HistoryAction::RemovedOpen)=>true,
   (HistoryPage::Detail(slot),HistoryAction::Remove|HistoryAction::RecordMemoryOpen)|(HistoryPage::ConfirmRemove(slot),HistoryAction::ConfirmRemove)=>self.has_record(slot),
   (HistoryPage::RecordMemory(slot),HistoryAction::Memory(MemoryAction::Store|MemoryAction::Add|MemoryAction::Sub))=>self.has_record(slot),
   (HistoryPage::RecordMemory(slot),HistoryAction::Memory(MemoryAction::Undo))=>self.has_record(slot)&&self.memory_undo.is_some(),
   (HistoryPage::RecordMemory(slot),HistoryAction::Memory(MemoryAction::Redo))=>self.has_record(slot)&&self.memory_redo.is_some(),
   (HistoryPage::Removed,HistoryAction::RestoreRemoved)=>self.removed.is_some(),
   (HistoryPage::ConfirmRemove(_),HistoryAction::CancelRemove)=>true,
   (HistoryPage::PercentMenu,HistoryAction::PercentSelect(_)|HistoryAction::PercentSummary)=>true,
   (HistoryPage::PercentReview(mode),HistoryAction::PercentUse)=>self.can_use_percent(mode),
   (HistoryPage::UnitMenu|HistoryPage::UnitMore|HistoryPage::UnitExtra,HistoryAction::UnitEdit)=>true,
   (HistoryPage::UnitMenu,HistoryAction::UnitSelect(pair))=>UnitPair::ALL[..4].contains(&pair),
   (HistoryPage::UnitMore,HistoryAction::UnitSelect(pair))=>UnitPair::ALL[4..8].contains(&pair),
   (HistoryPage::UnitExtra,HistoryAction::UnitSelect(pair))=>UnitPair::ALL[8..].contains(&pair),
   (HistoryPage::UnitMenu|HistoryPage::UnitMore,HistoryAction::UnitNext)|(HistoryPage::UnitMore|HistoryPage::UnitExtra,HistoryAction::UnitPrevious)|(HistoryPage::UnitDetail(..),HistoryAction::UnitSwitch)=>true,
   (HistoryPage::UnitDetail(..),HistoryAction::UnitFormula)=>true,
   (HistoryPage::UnitDetail(pair,reverse),HistoryAction::UnitUse)=>self.can_use_conversion(pair,reverse),
   (HistoryPage::Memory,HistoryAction::Memory(action))=>match action{
    MemoryAction::Store|MemoryAction::Add|MemoryAction::Sub=>self.memory_input().is_some(),
    MemoryAction::Recall=>self.can_recall(),MemoryAction::Clear=>self.memory.is_some(),
    MemoryAction::Undo=>self.memory_undo.is_some(),MemoryAction::Redo=>self.memory_redo.is_some(),
   },
   (HistoryPage::List,HistoryAction::Clear)|(HistoryPage::Clear,HistoryAction::ConfirmClear)=>self.has_history(),
   (HistoryPage::Detail(slot),HistoryAction::Use|HistoryAction::Replay)=>self.can_use(slot),
   (HistoryPage::Detail(slot),HistoryAction::RatioOpen)=>self.division_ratio(slot).is_some(),
   (HistoryPage::List|HistoryPage::Detail(_)|HistoryPage::Memory|HistoryPage::UnitMenu|HistoryPage::UnitDetail(..)|HistoryPage::UnitFormula(..)|HistoryPage::PercentMenu|HistoryPage::PercentReview(_)|HistoryPage::PercentSummary|HistoryPage::Transform|HistoryPage::Removed|HistoryPage::Summary|HistoryPage::Stats|HistoryPage::RecordMemory(_)|HistoryPage::Ratio(_),HistoryAction::Back)|(HistoryPage::Clear,HistoryAction::CancelClear)=>true,
   _=>false,
  }
 }
 pub(super) fn draw_history(self,row:&mut SceneRow<'_>,h:i32,ink:u32,page:HistoryPage,focused:Option<HistoryAction>,large:bool){
  if !(h-249..if matches!(page,HistoryPage::PercentSummary|HistoryPage::Stats|HistoryPage::Ratio(_)){h-90}else if page==HistoryPage::Summary{h-113}else{h-136}).contains(&row.y){return;}
  let scan=row.y;
  let mut field=|x,y,span,text:&[u8]|super::dock_quick::fitted_label(row,x,h-y,span,text,large,ink);
  match page{
   HistoryPage::List=>if !self.has_history(){field(42,249,306,b"NO CALCULATIONS");},
   HistoryPage::Summary=>{
    if let Some(summary)=self.history_summary(){
     for (off,label,value) in [(249,b"RESULTS".as_slice(),summary.count as i64*SCALE),(226,b"MINIMUM",summary.min),(203,b"MAXIMUM",summary.max),(180,b"TOTAL",summary.total),(157,b"TRUNCATED",self.truncated_count() as i64*SCALE)]{
      let (digits,n)=format_value(value,value<0,used_places(value));field(42,off,124,label);field(174,off,174,&digits[..n]);
     }
     field(42,134,306,b"RECORDED VALUES ONLY");
    }else{field(42,249,306,b"NO CALCULATIONS");}
   },
   HistoryPage::Stats=>{
    if let Some(values)=self.history_stats(){
     for (index,(label,value)) in [b"MEAN".as_slice(),b"MEAN REM",b"MEAN DEN",b"MEDIAN",b"MED REM",b"MED DEN"].into_iter().zip(values).enumerate(){
      let off=249-index as i32*23;let amount=if index%3==0{value}else{value*SCALE};
      let (digits,n)=format_value(amount,amount<0,used_places(amount));field(42,off,124,label);field(174,off,174,&digits[..n]);
     }
     field(42,111,306,b"REM IN .001 UNITS");
    }else{field(42,249,306,b"NO CALCULATIONS");}
   },
   HistoryPage::Detail(_)|HistoryPage::ConfirmRemove(_)|HistoryPage::Removed=>{
    let record=match page{HistoryPage::Detail(slot)|HistoryPage::ConfirmRemove(slot)=>self.record(slot),HistoryPage::Removed=>self.removed.map(|(_,record)|record),_=>None};
    if let Some(record)=record{
     for (off,label,value) in [(249,b"FIRST".as_slice(),record.first),(203,b"SECOND",record.second),(180,b"RESULT",record.result)]{
      let (digits,n)=format_value(value,value<0,used_places(value));field(42,off,124,label);field(174,off,174,&digits[..n]);
     }
     field(42,226,124,b"OPERATOR");field(174,226,174,record.operator.label());
     field(42,157,306,if record.truncated{b"TRUNCATED 3 PLACES"}else{b"EXACT RESULT"});
    }else{field(42,249,306,if page==HistoryPage::Removed{b"NO REMOVED ITEM"}else{b"NO SUCH CALCULATION"});}
   },
   HistoryPage::Clear=>{field(42,249,306,b"FORGET CALCULATIONS");field(42,226,306,b"CURRENT VALUE KEPT");},
   HistoryPage::UnitMenu|HistoryPage::UnitMore|HistoryPage::UnitExtra|HistoryPage::PercentMenu=>{},
   HistoryPage::Transform=>{
    let (digits,n)=self.value();field(42,249,124,b"CURRENT");field(174,249,174,&digits[..n]);
    field(42,226,306,self.status);
    if let Some(point)=self.transform_recovery(){
     field(42,203,124,if point.redo{b"REDO TO"}else{b"UNDO TO"});
     let v=point.next;let (digits,n)=format_value(v.units,v.negative,v.places);field(174,203,174,&digits[..n]);
     field(42,180,306,v.status);field(42,157,306,b"MEMORY AND HISTORY KEPT");
    }else{field(42,203,306,b"NO VALUE RECOVERY");}
   },
   HistoryPage::PercentSummary=>{
    for (off,label,value) in [(249,b"MEM BASE".as_slice(),self.memory),(226,b"INPUT",self.memory_input())]{
     field(42,off,104,label);
     if let Some(value)=value{let (digits,n)=format_value(value,value<0,used_places(value));field(150,off,132,&digits[..n]);}
     else{field(150,off,132,b"EMPTY");}
    }
    for (index,mode) in PercentMode::ALL.iter().copied().enumerate(){
     let off=203-index as i32*23;
     if !(h-off..h-off+21).contains(&scan){continue;}
     let label=[b"OF BASE".as_slice(),b"SHARE PCT",b"CHG PCT",b"ADD PCT",b"LESS PCT"][index];
     field(42,off,104,label);
     match self.percent_preview(mode){
      Some(Ok(result))=>{
       let (digits,n)=format_value(result.units,result.units<0,used_places(result.units));field(150,off,132,&digits[..n]);
       field(286,off,62,if result.truncated{b"TRUNC"}else{b"EXACT"});
      },
      Some(Err(error))=>{field(150,off,132,if error==ArithmeticError::DivideByZero{b"DIV ZERO"}else{b"OUT RANGE"});field(286,off,62,b"ERR");},
      None=>field(150,off,132,b"NONE"),
     }
    }
   },
   HistoryPage::PercentReview(mode)=>{
    for (off,label,value) in [(249,b"MEM BASE".as_slice(),self.memory),(226,mode.input_label(),self.memory_input())]{
     field(42,off,124,label);
     if let Some(value)=value{let (digits,n)=format_value(value,value<0,used_places(value));field(174,off,174,&digits[..n]);}
     else{field(174,off,174,b"EMPTY");}
    }
    field(42,203,124,mode.result_label());
    match self.percent_preview(mode){
     Some(Ok(value))=>{
      let (digits,n)=format_value(value.units,value.units<0,used_places(value.units));field(174,203,174,&digits[..n]);
      field(42,180,306,if value.truncated{b"TRUNCATED 3 PLACES"}else{b"EXACT RESULT"});
     },
     Some(Err(error))=>{field(174,203,174,b"NONE");field(42,180,306,error.label());},
     None=>{field(174,203,174,b"NONE");field(42,180,306,if self.memory.is_none(){b"STORE BASE IN MEMORY"}else{b"ENTER VALID INPUT"});},
    }
    field(42,157,306,if self.first.is_some(){b"PENDING EXPRESSION KEPT"}else{mode.formula()});
   },
   HistoryPage::UnitFormula(pair,reverse)=>{
    let f=pair.formula(reverse);
    for (off,label,value) in [(249,b"ADD BEFORE".as_slice(),f.before),(180,b"ADD AFTER",f.after)]{
     let (digits,n)=format_value(value,value<0,used_places(value));field(42,off,124,label);field(174,off,174,&digits[..n]);
    }
    for (off,label,value) in [(226,b"MULTIPLY".as_slice(),f.numerator),(203,b"DIVIDE",f.denominator)]{
     let (digits,n)=super::desktop_capacity::decimal(value as u64);field(42,off,124,label);field(174,off,174,&digits[..n]);
    }
    field(42,157,306,b"TRUNCATE AT END");
   },
   HistoryPage::UnitDetail(pair,reverse)=>{
    let (source,dest)=pair.labels(reverse);
    field(42,249,306,source);field(42,203,306,dest);
    if let Some(input)=self.memory_input(){
     let (digits,n)=format_value(input,input<0,used_places(input));field(42,226,306,&digits[..n]);
     match pair.convert(input,reverse){
      Ok(value)=>{let (digits,n)=format_value(value.units,value.units<0,used_places(value.units));field(42,180,306,&digits[..n]);
       field(42,157,306,if value.truncated{b"TRUNCATED 3 PLACES"}else{b"EXACT CONVERSION"});},
      Err(error)=>field(42,180,306,error.label()),
     }
    }else{field(42,226,306,b"ENTER VALUE FIRST");}
   },
   HistoryPage::Ratio(slot)=>{
    if let Some(ratio)=self.division_ratio(slot){
     for (off,label,amount) in [(249,b"RESULT".as_slice(),ratio.value),(226,b"RATIO NUM",ratio.numerator*SCALE),
      (203,b"RATIO DEN",ratio.denominator as i64*SCALE),(180,b"MILLI REM",ratio.remainder*SCALE),
      (157,b"MILLI DEN",ratio.remainder_denominator as i64*SCALE)]{
      let (digits,n)=format_value(amount,amount<0,used_places(amount));field(42,off,124,label);field(174,off,174,&digits[..n]);
     }
     field(42,134,306,if ratio.remainder==0{b"EXACT RECORDED RESULT"}else{b"TRUNCATED 3 PLACES"});
     field(42,111,306,b"REM IN .001 UNITS");
    }else{field(42,249,306,b"NO DIVISION RECORD");}
   },
   HistoryPage::RecordMemory(slot)=>{
    if let Some(record)=self.record(slot){
     for (off,label,value) in [(249,b"MEMORY".as_slice(),self.memory),(226,b"RECORD",Some(record.result))]{
      field(42,off,124,label);
      if let Some(value)=value{let (digits,n)=format_value(value,value<0,used_places(value));field(174,off,174,&digits[..n]);}
      else{field(174,off,174,b"EMPTY");}
     }
     let preview=match focused{
      Some(HistoryAction::Memory(action @ (MemoryAction::Store|MemoryAction::Add|MemoryAction::Sub)))=>self.record_memory_candidate(slot,action).map(|v|(b"NEXT".as_slice(),Some(v))),
      Some(HistoryAction::Memory(MemoryAction::Undo))=>self.memory_undo.map(|v|(b"UNDO TO".as_slice(),v)),
      Some(HistoryAction::Memory(MemoryAction::Redo))=>self.memory_redo.map(|v|(b"REDO TO".as_slice(),v)),
      _=>None,
     };
     if let Some((label,value))=preview{
      field(42,203,124,label);
      if let Some(value)=value{let (digits,n)=format_value(value,value<0,used_places(value));field(174,203,174,&digits[..n]);}
      else{field(174,203,174,b"EMPTY");}
     }else if matches!(focused,Some(HistoryAction::Memory(MemoryAction::Store|MemoryAction::Add|MemoryAction::Sub))){
      field(42,203,306,b"MEMORY OUT OF RANGE");
     }else{field(42,203,306,b"SELECT MEMORY ACTION");}
     field(42,180,306,if record.truncated{b"TRUNCATED RECORD"}else{b"EXACT RECORD"});
     field(42,157,306,b"CURRENT ENTRY KEPT");
    }else{field(42,249,306,b"NO SUCH CALCULATION");}
   },
   HistoryPage::Memory=>{
    for (off,label,value) in [(249,b"MEMORY".as_slice(),self.memory),(226,b"INPUT",self.memory_input())]{
     field(42,off,124,label);
     if let Some(value)=value{let (digits,n)=format_value(value,value<0,used_places(value));field(174,off,174,&digits[..n]);}
     else{field(174,off,174,b"EMPTY");}
    }
    use MemoryAction::*;
    let preview=match focused{
     Some(HistoryAction::Memory(action @ (Store|Add|Sub)))=>self.memory_candidate(action).map(Some),
     Some(HistoryAction::Memory(Undo))=>self.memory_undo,
     Some(HistoryAction::Memory(Redo))=>self.memory_redo,
     Some(HistoryAction::Memory(Clear)) if self.memory.is_some()=>Some(None),
     _=>None,
    };
    if let Some(value)=preview{
     field(42,203,124,b"NEXT");
     if let Some(value)=value{let (digits,n)=format_value(value,value<0,used_places(value));field(174,203,174,&digits[..n]);}
     else{field(174,203,174,b"EMPTY");}
    }else if matches!(focused,Some(HistoryAction::Memory(Add|Sub)))&&self.memory_input().is_some(){
     field(42,203,306,b"MEMORY OUT OF RANGE");
    }else{field(42,203,306,self.memory_status);}

   },
  }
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
pub(super) const HISTORY_ENTRY:usize=21;
pub(super) const UNITS_ENTRY:usize=22;
const fn page_choices()->[LauncherChoice;23]{
 let mut choices=[((0,0,0,0),LauncherAction::DecimalMode(false),b"" as &[u8],b"" as &[u8]);23];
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
 choices[21]=(desktop_calculator::CHOICES[20].0,LauncherAction::DecimalHistory(HistoryAction::Open),b"HIST",b"");
 choices[UNITS_ENTRY]=((194,289,80,22),LauncherAction::DecimalHistory(HistoryAction::UnitOpen),b"UNITS",b"");
 choices
}
const CHOICES:[LauncherChoice;23]=page_choices();
const CANCEL_CHOICES:[LauncherChoice;23]={
 let mut choices=CHOICES;
 choices[20]=(desktop_calculator::CHOICES[21].0,LauncherAction::DecimalCalculator(DecimalKey::Key(Key::CancelOp)),b"UNDO",b"");
 choices
};

const fn history_choice(x:i16,bottom:i16,width:i16,action:HistoryAction,label:&'static[u8])->LauncherChoice{
 ((x,bottom,width,28),LauncherAction::DecimalHistory(action),label,b"")
}
const HISTORY_LIST:[LauncherChoice;11]=[
 history_choice(32,250,316,HistoryAction::Select(0),b""),
 history_choice(32,216,316,HistoryAction::Select(1),b""),
 history_choice(32,182,316,HistoryAction::Select(2),b""),
 history_choice(32,148,316,HistoryAction::Select(3),b""),
 history_choice(32,104,101,HistoryAction::Back,b"BACK"),
 history_choice(248,104,100,HistoryAction::Clear,b"CLEAR"),
 ((32,70,101,24),LauncherAction::DecimalHistory(HistoryAction::MemoryOpen),b"MEMORY",b""),
 ((248,70,100,24),LauncherAction::DecimalHistory(HistoryAction::UnitOpen),b"UNITS",b""),
 ((140,70,101,24),LauncherAction::DecimalHistory(HistoryAction::PercentOpen),b"PERCENT",b""),
 ((248,289,100,24),LauncherAction::DecimalHistory(HistoryAction::TransformOpen),b"RECOVER",b""),
 history_choice(140,104,101,HistoryAction::SummaryOpen,b"SUMMARY"),
];
const HISTORY_SUMMARY:[LauncherChoice;2]=[
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::StatsOpen,b"EXACT STATS"),
];
const HISTORY_STATS:[LauncherChoice;1]=[history_choice(32,80,316,HistoryAction::Back,b"BACK TO SUMMARY")];
const HISTORY_DETAIL:[LauncherChoice;6]=[
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::Use,b"USE RESULT"),
 ((32,70,153,24),LauncherAction::DecimalHistory(HistoryAction::Replay),b"REPLAY",b""),
 ((248,289,100,24),LauncherAction::DecimalHistory(HistoryAction::Remove),b"REMOVE",b""),
 ((195,70,153,24),LauncherAction::DecimalHistory(HistoryAction::RecordMemoryOpen),b"MEMORY",b""),
 history_choice(32,134,316,HistoryAction::RatioOpen,b"EXACT RATIO"),
];
const RATIO_REVIEW:[LauncherChoice;1]=[history_choice(32,80,316,HistoryAction::Back,b"BACK TO ITEM")];
const RECORD_MEMORY:[LauncherChoice;6]=[
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::Memory(MemoryAction::Store),b"STORE"),
 history_choice(32,70,153,HistoryAction::Memory(MemoryAction::Add),b"ADD TO MEM"),
 history_choice(195,70,153,HistoryAction::Memory(MemoryAction::Sub),b"SUB FROM MEM"),
 history_choice(32,134,153,HistoryAction::Memory(MemoryAction::Undo),b"UNDO"),
 history_choice(195,134,153,HistoryAction::Memory(MemoryAction::Redo),b"REDO"),
];
const HISTORY_CLEAR:[LauncherChoice;2]=[
 history_choice(32,104,153,HistoryAction::CancelClear,b"CANCEL"),
 history_choice(195,104,153,HistoryAction::ConfirmClear,b"CLEAR LIST"),
];
const MEMORY_CHOICES:[LauncherChoice;8]=[
 history_choice(32,180,153,HistoryAction::Memory(MemoryAction::Store),b"STORE"),
 history_choice(195,180,153,HistoryAction::Memory(MemoryAction::Recall),b"RECALL"),
 history_choice(32,145,153,HistoryAction::Memory(MemoryAction::Add),b"ADD TO MEM"),
 history_choice(195,145,153,HistoryAction::Memory(MemoryAction::Sub),b"SUB FROM MEM"),
 history_choice(32,110,153,HistoryAction::Memory(MemoryAction::Undo),b"UNDO"),
 history_choice(195,110,153,HistoryAction::Memory(MemoryAction::Redo),b"REDO"),
 history_choice(32,75,153,HistoryAction::Back,b"BACK"),
 history_choice(195,75,153,HistoryAction::Memory(MemoryAction::Clear),b"CLEAR MEM"),
];
const UNIT_MENU:[LauncherChoice;7]=[
 history_choice(32,250,316,HistoryAction::UnitSelect(UnitPair::Temperature),b"TEMPERATURE"),
 history_choice(32,216,316,HistoryAction::UnitSelect(UnitPair::MetresFeet),b"METRES / FEET"),
 history_choice(32,182,316,HistoryAction::UnitSelect(UnitPair::KilometresMiles),b"KILOMETRES / MILES"),
 history_choice(32,148,316,HistoryAction::UnitSelect(UnitPair::KilogramsPounds),b"KILOGRAMS / POUNDS"),
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::UnitNext,b"MORE UNITS"),
 ((32,70,316,24),LauncherAction::DecimalHistory(HistoryAction::UnitEdit),b"EDIT NUMBER",b""),
];
const UNIT_MORE:[LauncherChoice;7]=[
 history_choice(32,250,316,HistoryAction::UnitSelect(UnitPair::CentimetresInches),b"CENTIMETRES / INCHES"),
 history_choice(32,216,316,HistoryAction::UnitSelect(UnitPair::LitresUsGallons),b"LITRES / US GALLONS"),
 history_choice(32,182,316,HistoryAction::UnitSelect(UnitPair::Speed),b"SPEED KM/H / MPH"),
 history_choice(32,148,316,HistoryAction::UnitSelect(UnitPair::Area),b"SQUARE METRES / FEET"),
 history_choice(32,104,153,HistoryAction::UnitPrevious,b"PREVIOUS"),
 history_choice(195,104,153,HistoryAction::UnitNext,b"MORE UNITS"),
 ((32,70,316,24),LauncherAction::DecimalHistory(HistoryAction::UnitEdit),b"EDIT NUMBER",b""),
];
const UNIT_EXTRA:[LauncherChoice;6]=[
 history_choice(32,250,316,HistoryAction::UnitSelect(UnitPair::GramsOunces),b"GRAMS / OUNCES"),
 history_choice(32,216,316,HistoryAction::UnitSelect(UnitPair::MillilitresUsOunces),b"ML / US FL OUNCES"),
 history_choice(32,182,316,HistoryAction::UnitSelect(UnitPair::KilopascalsBar),b"PRESSURE KPA / BAR"),
 history_choice(32,148,316,HistoryAction::UnitSelect(UnitPair::WattHoursKilojoules),b"WATT HOURS / KILOJOULES"),
 history_choice(32,104,316,HistoryAction::UnitPrevious,b"PREVIOUS UNITS"),
 ((32,70,316,24),LauncherAction::DecimalHistory(HistoryAction::UnitEdit),b"EDIT NUMBER",b""),
];
const UNIT_DETAIL:[LauncherChoice;4]=[
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::UnitSwitch,b"REVERSE"),
 ((32,70,153,24),LauncherAction::DecimalHistory(HistoryAction::UnitUse),b"USE RESULT",b""),
 ((195,70,153,24),LauncherAction::DecimalHistory(HistoryAction::UnitFormula),b"FORMULA",b""),
];
const UNIT_FORMULA:[LauncherChoice;1]=[
 history_choice(32,104,316,HistoryAction::Back,b"BACK TO REVIEW"),
];
const PERCENT_MENU:[LauncherChoice;7]=[
 history_choice(32,250,316,HistoryAction::PercentSelect(PercentMode::Of),b"PERCENT OF BASE"),
 history_choice(32,216,316,HistoryAction::PercentSelect(PercentMode::Share),b"SHARE OF BASE"),
 history_choice(32,182,316,HistoryAction::PercentSelect(PercentMode::Change),b"CHANGE FROM BASE"),
 history_choice(32,148,316,HistoryAction::PercentSelect(PercentMode::Add),b"ADD PERCENT"),
 history_choice(32,114,316,HistoryAction::PercentSelect(PercentMode::Subtract),b"SUBTRACT PERCENT"),
 history_choice(32,80,153,HistoryAction::Back,b"BACK"),
 history_choice(195,80,153,HistoryAction::PercentSummary,b"COMPARE ALL"),
];
const PERCENT_SUMMARY:[LauncherChoice;1]=[history_choice(32,80,316,HistoryAction::Back,b"BACK")];
const TRANSFORM_REVIEW:[LauncherChoice;3]=[
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::TransformApply,b"RESTORE"),
 history_choice(32,70,316,HistoryAction::RemovedOpen,b"HISTORY UNDO"),
];
const CONFIRM_REMOVE:[LauncherChoice;2]=[
 history_choice(32,104,153,HistoryAction::CancelRemove,b"CANCEL"),
 history_choice(195,104,153,HistoryAction::ConfirmRemove,b"REMOVE"),
];
const REMOVED_REVIEW:[LauncherChoice;2]=[
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::RestoreRemoved,b"RESTORE"),
];
const PERCENT_REVIEW:[LauncherChoice;2]=[
 history_choice(32,104,153,HistoryAction::Back,b"BACK"),
 history_choice(195,104,153,HistoryAction::PercentUse,b"USE RESULT"),
];
pub(super) fn history_choices(page:HistoryPage)->&'static[LauncherChoice]{
 match page{HistoryPage::List=>&HISTORY_LIST,HistoryPage::Detail(_)=>&HISTORY_DETAIL,HistoryPage::Clear=>&HISTORY_CLEAR,HistoryPage::Memory=>&MEMORY_CHOICES,HistoryPage::UnitMenu=>&UNIT_MENU,HistoryPage::UnitMore=>&UNIT_MORE,HistoryPage::UnitExtra=>&UNIT_EXTRA,HistoryPage::UnitDetail(..)=>&UNIT_DETAIL,HistoryPage::UnitFormula(..)=>&UNIT_FORMULA,HistoryPage::PercentMenu=>&PERCENT_MENU,HistoryPage::PercentReview(_)=>&PERCENT_REVIEW,HistoryPage::PercentSummary=>&PERCENT_SUMMARY,HistoryPage::Transform=>&TRANSFORM_REVIEW,HistoryPage::ConfirmRemove(_)=>&CONFIRM_REMOVE,HistoryPage::Removed=>&REMOVED_REVIEW,HistoryPage::Summary=>&HISTORY_SUMMARY,HistoryPage::Stats=>&HISTORY_STATS,HistoryPage::RecordMemory(_)=>&RECORD_MEMORY,HistoryPage::Ratio(_)=>&RATIO_REVIEW}
}
pub(super) fn history_heading(page:HistoryPage)->&'static[u8]{
 match page{HistoryPage::List=>b"DECIMAL HISTORY",HistoryPage::Detail(_)=>b"DECIMAL ITEM",HistoryPage::Clear=>b"CLEAR DEC HISTORY",HistoryPage::Memory=>b"DECIMAL MEMORY",HistoryPage::UnitMenu=>b"UNIT CONVERTER",HistoryPage::UnitMore=>b"MORE UNITS",HistoryPage::UnitExtra=>b"ADDITIONAL UNITS",HistoryPage::UnitDetail(..)=>b"UNIT REVIEW",HistoryPage::UnitFormula(..)=>b"UNIT FORMULA",HistoryPage::PercentMenu=>b"PERCENT TOOLS",HistoryPage::PercentReview(mode)=>mode.title(),HistoryPage::PercentSummary=>b"PERCENT SUMMARY",HistoryPage::Transform=>b"VALUE RECOVERY",HistoryPage::ConfirmRemove(_)=>b"REMOVE DEC ITEM",HistoryPage::Removed=>b"REMOVED DEC ITEM",HistoryPage::Summary=>b"DECIMAL SUMMARY",HistoryPage::Stats=>b"DEC EXACT STATS",HistoryPage::RecordMemory(_)=>b"DEC RECORD MEMORY",HistoryPage::Ratio(_)=>b"DEC EXACT RATIO"}
}

#[cfg(test)]
mod tests{
 use super::*;
 fn type_keys(c:&mut DecimalCalculator,keys:&[u8]){for &k in keys{c.apply(DecimalKey::physical(k).unwrap());}}
 fn text(c:DecimalCalculator)->Vec<u8>{let (v,n)=c.value();v[..n].to_vec()}
 #[test]fn conversion_and_percent_recovery_restore_exact_entry_and_keep_other_registers(){
  let mut c=DecimalCalculator::new();type_keys(&mut c,b"100+100=");assert!(c.memory_action(MemoryAction::Store));
  type_keys(&mut c,b"x15.00");let original=c.entry_state();let history=c.history;
  assert!(c.use_percent(PercentMode::Subtract));let transformed=c.entry_state();
  assert_eq!(text(c),b"170");assert!(!c.transform_recovery().unwrap().redo);
  assert!(c.recover_transform());assert_eq!(c.entry_state(),original);assert_eq!(text(c),b"15.00");
  assert!(c.transform_recovery().unwrap().redo);
  // Memory adjustments do not change the recovered entry or its recovery.
  assert!(c.memory_action(MemoryAction::Add));assert_eq!(c.memory,Some(215000));
  assert!(c.recover_transform());assert_eq!(c.entry_state(),transformed);
  assert_eq!(c.history,history);assert_eq!(c.memory,Some(215000));
  assert!(c.recover_transform());type_keys(&mut c,b"1");assert!(c.transform_recovery().is_none());
  type_keys(&mut c,b"x0.00s");let negative_zero=c.entry_state();
  assert!(c.use_conversion(UnitPair::Temperature,false));let fahrenheit=c.entry_state();assert_eq!(text(c),b"32");
  assert!(c.recover_transform());assert_eq!(c.entry_state(),negative_zero);assert_eq!(text(c),b"-0.00");
  assert!(c.recover_transform());assert_eq!(c.entry_state(),fahrenheit);
  type_keys(&mut c,b"+");assert!(c.transform_recovery().is_none());assert!(!c.recover_transform());
  type_keys(&mut c,b"x7/3=");let prior_result=c.entry_state();
  assert!(c.use_conversion(UnitPair::MetresFeet,false));assert!(c.recover_transform());assert_eq!(c.entry_state(),prior_result);
  assert!(c.recover_transform());c.clear_history();assert!(!c.recover_transform());
 }
 #[test]fn percentage_preview_and_use_preserve_memory_history_and_pending_expressions(){
  let mut c=DecimalCalculator::new();
  assert_eq!(c.percent_preview(PercentMode::Of),None);
  assert!(!c.use_percent(PercentMode::Of));
  type_keys(&mut c,b"100+100=");assert!(c.memory_action(MemoryAction::Store));let history=c.history;
  type_keys(&mut c,b"x15");let before=c;
  for (mode,expect) in [(PercentMode::Of,30000),(PercentMode::Add,230000),(PercentMode::Subtract,170000),(PercentMode::Share,7500),(PercentMode::Change,-92500)]{
   assert_eq!(c.percent_preview(mode).unwrap().unwrap().units,expect);
   assert_eq!(c,before);
  }
  assert!(c.use_percent(PercentMode::Subtract));assert_eq!(text(c),b"170");
  assert_eq!(c.status,b"PERCENT EXACT");assert_eq!(c.history,history);assert_eq!(c.memory,Some(200000));assert_eq!(c.repeat,None);
  type_keys(&mut c,b"x9+15");let busy=c;
  assert_eq!(c.percent_preview(PercentMode::Of).unwrap().unwrap().units,30000);
  assert!(!c.use_percent(PercentMode::Of));assert_eq!(c,busy);
  type_keys(&mut c,b"x0.0001");let invalid=c;assert_eq!(c.percent_preview(PercentMode::Of),None);
  assert!(!c.use_percent(PercentMode::Of));assert_eq!(c,invalid);
  type_keys(&mut c,b"x0");assert!(c.memory_action(MemoryAction::Store));
  type_keys(&mut c,b"x1");let zero=c;assert_eq!(c.percent_preview(PercentMode::Share),Some(Err(ArithmeticError::DivideByZero)));
  assert!(!c.use_percent(PercentMode::Share));assert_eq!(c,zero);
  type_keys(&mut c,b"x0.001");assert!(c.memory_action(MemoryAction::Store));type_keys(&mut c,b"x50");
  assert!(c.use_percent(PercentMode::Subtract));assert_eq!(text(c),b"0");assert_eq!(c.status,b"PERCENT TRUNCATED");
 }
 #[test]fn exact_decimal_division_ratio_preserves_signed_fractional_milliunit_residual(){
  let mut c=DecimalCalculator::new();
  for (keys,value,numerator,denominator,remainder,remainder_denominator) in [
   (b"7/3=".as_slice(),2333,7,3,1,3),(b"s7/3=",-2333,-7,3,-1,3),
   (b"7/s3=",-2333,-7,3,-1,3),(b"0.001/2=",0,1,2000,1,2),(b"1/8=",125,1,8,0,1),
   (b"999999.999/1=",999999999,999999999,1000,0,1),
  ]{
   type_keys(&mut c,b"x");type_keys(&mut c,keys);let before=c;
   assert_eq!(c.division_ratio(0),Some(DivisionRatio{numerator,denominator,remainder,remainder_denominator,value}));
   assert_eq!(c,before);
  }
  type_keys(&mut c,b"x1+2=");assert!(c.division_ratio(0).is_none());let history=c.history;
  type_keys(&mut c,b"x999999.999/0.001=");assert_eq!(c.history,history);assert!(c.division_ratio(0).is_none());
 }
 #[test]fn history_record_memory_actions_are_checked_and_never_replace_busy_decimal_entry(){
  use MemoryAction::*;
  let mut c=DecimalCalculator::new();type_keys(&mut c,b"7/3=x9+1");
  let entry=c.entry_state();let history=c.history;
  assert_eq!(c.record_memory_candidate(0,Store),Some(2333));
  assert!(c.update_record_memory(0,Store));assert_eq!(c.memory,Some(2333));
  assert!(c.update_record_memory(0,Add));assert_eq!(c.memory,Some(4666));
  assert!(c.update_record_memory(0,Sub));assert_eq!(c.memory,Some(2333));
  assert_eq!(c.entry_state(),entry);assert_eq!(c.history,history);
  assert!(c.memory_action(Undo));assert_eq!(c.memory,Some(4666));
  assert!(c.memory_action(Redo));assert_eq!(c.memory,Some(2333));
  let before=c;assert!(!c.update_record_memory(1,Store));assert!(!c.update_record_memory(0,Recall));assert_eq!(c,before);
  type_keys(&mut c,b"x999999.999");assert!(c.memory_action(Store));let memory=c.memory;let undo=c.memory_undo;
  assert!(c.record_memory_candidate(0,Add).is_none());assert!(!c.update_record_memory(0,Add));assert_eq!(c.memory,memory);assert_eq!(c.memory_undo,undo);
  assert_eq!(c.memory_status,b"MEMORY OUT OF RANGE");assert_eq!(c.history,history);
 }
 #[test]fn decimal_statistics_are_exact_for_recorded_scaled_values_and_signed_remainders(){
  let mut c=DecimalCalculator::new();assert!(c.history_summary().is_none());assert!(c.history_stats().is_none());
  let record=|result,truncated|Some(DecimalRecord{first:result,operator:Operator::Add,second:0,result,truncated});
  c.history=[record(-1001,false),record(-1002,true),None,None];
  assert_eq!(c.history_summary(),Some(desktop_calculator::HistorySummary{count:2,min:-1002,max:-1001,total:-2003}));
  assert_eq!(c.history_stats(),Some([-1001,-1,2,-1001,-1,2]));assert_eq!(c.truncated_count(),1);
  c.history=[record(-LIMIT,false);HISTORY];
  let summary=c.history_summary().unwrap();assert_eq!(summary.total,-3_999_999_996);
  let (digits,n)=format_value(summary.total,true,used_places(summary.total));assert_eq!(&digits[..n],b"-3999999.996");
  c.history=[record(-LIMIT,false),record(LIMIT,false),record(LIMIT,false),record(LIMIT,false)];
  assert_eq!(c.history_summary().unwrap().total,1_999_999_998);
  assert_eq!(c.history_stats(),Some([499999999,2,4,LIMIT,0,2]));
  assert!(c.remove_record(1));assert_eq!(c.history_summary().unwrap().count,3);
  assert_eq!(c.restore_removed(),Some(1));assert_eq!(c.history_summary().unwrap().count,4);
  c.clear_history();assert!(c.history_stats().is_none());
 }
 #[test]fn decimal_history_removal_and_restore_are_slot_exact_and_independent(){
  let mut c=DecimalCalculator::new();
  for keys in [b"1+2=".as_slice(),b"x7/3=",b"x2*3=",b"x5-1="]{type_keys(&mut c,keys);}
  assert!(c.memory_action(MemoryAction::Store));assert!(c.use_conversion(UnitPair::MetresFeet,false));
  let original=c;assert!(!c.remove_record(4));assert_eq!(c,original);
  assert!(c.remove_record(2));
  let point=c.removed.unwrap();assert_eq!(point.0,2);assert!(point.1.truncated);
  assert_eq!(c.history,[original.history[0],original.history[1],original.history[3],None]);
  assert_eq!(c.entry_state(),original.entry_state());assert_eq!(c.memory,original.memory);assert_eq!(c.transformation,original.transformation);
  assert_eq!(c.restore_removed(),Some(2));assert_eq!(c,original);
  assert!(c.remove_record(1));assert!(c.remove_record(0));assert_eq!(c.restore_removed(),Some(0));
  assert_eq!(c.history,[original.history[0],original.history[2],original.history[3],None]);
  assert_eq!(c.restore_removed(),None);
  assert!(c.remove_record(0));type_keys(&mut c,b"x9/0=");assert!(c.removed.is_some());type_keys(&mut c,b"e3=");assert!(c.removed.is_none());
  assert!(c.remove_record(0));c.clear_history();assert!(c.removed.is_none());assert!(!c.has_history());
 }
 #[test]fn decimal_memory_is_checked_volatile_and_never_replaces_busy_work(){
  use MemoryAction::*;
  let mut c=DecimalCalculator::new();assert!(!c.memory_action(Store));assert!(!c.memory_action(Recall));
  type_keys(&mut c,b"0.1+0.2=");let history=c.history;
  assert!(c.memory_action(Store));assert_eq!(c.memory,Some(300));assert_eq!(c.history,history);
  type_keys(&mut c,b"x0.002");let expression=(c.units,c.places,c.first,c.history);
  assert!(c.memory_action(Add));assert_eq!(c.memory,Some(302));
  assert_eq!((c.units,c.places,c.first,c.history),expression);
  let busy=c;assert!(!c.memory_action(Recall));assert_eq!(c,busy);
  assert!(c.memory_action(Undo));assert_eq!(c.memory,Some(300));assert!(c.memory_action(Redo));assert_eq!(c.memory,Some(302));
  type_keys(&mut c,b"x");assert!(c.memory_action(Recall));assert_eq!(text(c),b"0.302");assert_eq!(c.history,history);
  assert!(c.memory_action(Sub));assert_eq!(c.memory,Some(0));assert!(c.memory_action(Clear));assert_eq!(c.memory,None);
  assert!(c.memory_action(Undo));assert_eq!(c.memory,Some(0));
  assert!(c.memory_action(Redo));assert_eq!(c.memory,None);
  type_keys(&mut c,b"x999999.999");assert!(c.memory_action(Store));
  type_keys(&mut c,b"x0.001");let old=c.memory;assert!(!c.memory_action(Add));assert_eq!(c.memory,old);
  assert_eq!(c.memory_status,b"MEMORY OUT OF RANGE");
  type_keys(&mut c,b"1");assert!(c.invalid);let invalid=c;assert!(!c.memory_action(Store));assert_eq!(c,invalid);
  assert_eq!(DecimalCalculator::new().memory,None);
 }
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
 fn native_base(w:u16,h:u16)->super::super::Manager{
  use super::super::Manager;
  let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
  wire[8..10].copy_from_slice(&w.to_le_bytes());wire[10..12].copy_from_slice(&h.to_le_bytes());wire[12]=1;
  for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
   for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}
   wire[at+8]=1;
  }
  Manager::new(&wire).unwrap()
 }
 fn native_fixture(w:u16,h:u16)->super::super::Manager{
  let mut m=native_base(w,h);
  m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
  for k in b"commands"{m.control(&[b'Q',*k]).unwrap();}m.control(b"K\n").unwrap();
  for k in b"math"{m.control(&[b'Q',*k]).unwrap();}m.control(b"K\n").unwrap();
  m
 }
 fn click_native(m:&mut super::super::Manager,x:u16,y:u16){
  let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
  m.control(&[b'M',a,b,c,d,1]).unwrap();m.control(&[b'M',a,b,c,d,0]).unwrap();
 }
 #[test]fn native_percent_menu_previews_and_explicitly_applies_one_result_at_both_viewports(){
  use super::super::{SettingsPage,desktop_launch};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let windows=m.frame.windows;
   for k in b"7+"{m.control(&[b'U',*k]).unwrap();}let integer=m.calculator;
   click_native(&mut m,205,h-274);
   for k in b"100+100="{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-58);
   m.control(b"K\n").unwrap(); // focused Store
   assert_eq!(m.decimal_calculator.memory,Some(200000));
   click_native(&mut m,100,h-61);click_native(&mut m,100,h-90);
   for k in b"x15"{m.control(&[b'U',*k]).unwrap();}
   let original=m.decimal_calculator;
   click_native(&mut m,310,h-274);
   // The old Memory and Units pointer targets are retained; new entry is separate.
   click_native(&mut m,190,h-58);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::PercentMenu)));
   assert_eq!(m.acknowledgement_mode(),desktop_launch::UTILITY_INPUT);
   for (slot,mode) in PercentMode::ALL.iter().copied().enumerate(){
    click_native(&mut m,100,h-236+34*slot as u16);
    assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::PercentReview(mode))));
    assert_eq!(m.launcher_focus,Some(0)); // Back initially focused, not Use
    for k in b"9x=hm"{m.control(&[b'U',*k]).unwrap();}
    assert_eq!(m.decimal_calculator,original);
    m.control(b"K\n").unwrap();
    assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::PercentMenu)));
    assert_eq!(m.launcher_focus,Some(slot));assert_eq!(m.decimal_calculator,original);
   }
   m.control(b"K\n").unwrap(); // reopen selected subtract using keyboard
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::PercentReview(PercentMode::Subtract))));
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   assert_eq!(text(m.decimal_calculator),b"170");
   assert_eq!(m.decimal_calculator.history,original.history);assert_eq!(m.decimal_calculator.memory,original.memory);
   assert_eq!(m.frame.windows,windows);assert_eq!(m.calculator,integer);assert!(!m.open_notes);
   for k in b"x9+15"{m.control(&[b'U',*k]).unwrap();}let busy=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,190,h-58);m.control(b"K\n").unwrap();
   click_native(&mut m,250,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::PercentReview(PercentMode::Of))));
   assert_eq!(m.decimal_calculator,busy);
   click_native(&mut m,100,h-90);click_native(&mut m,100,h-66);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::List)));assert_eq!(m.launcher_focus,Some(8));
   click_native(&mut m,100,h-90);assert_eq!(m.decimal_calculator,busy);
   m.control(b"U\0").unwrap();assert_eq!(m.decimal_calculator,DecimalCalculator::new());
  }
 }
 #[test]fn percentage_glyphs_show_exact_values_formulas_and_controls_at_both_resolutions(){
  use super::super::{Manager,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   for k in b"200"{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-58);m.control(b"K\n").unwrap();
   click_native(&mut m,100,h-61);click_native(&mut m,100,h-90);
   for k in b"x15"{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();
   m.control(&[b'M',x1,x2,y1,y2,0]).unwrap();
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    assert!(text.iter().all(|&ch|ch==b' '||font::glyph(ch)!=font::glyph(b'?')),"unsupported formula glyph {text:?}");
    let scale=if large&&text.len()*18<=span{3}else{2};
    let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=span,"cropped text {text:?}");
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];
     m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;
      let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");
     }
    }
   };
   let original=m.decimal_calculator;
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;
     let cursor=[b'M',x1,x2,y1,y2,0];
     check(&m,large,ink,150,if large{69}else{65},81,b"PERCENT");
     click_native(&mut m,190,h-58);m.control(&cursor).unwrap();
     for (slot,formula,expected,input_label,result_label) in [
      (0,b"BASE X RATE / 100".as_slice(),b"30".as_slice(),b"RATE PCT".as_slice(),b"RESULT".as_slice()),
      (1,b"AMOUNT X 100 / BASE",b"7.5",b"AMOUNT",b"RESULT PCT"),
      (2,b"[AMOUNT-BASE] X 100 / BASE",b"-92.5",b"AMOUNT",b"RESULT PCT"),
      (3,b"BASE X [100 ADD RATE]/100",b"230",b"RATE PCT",b"RESULT"),
      (4,b"BASE X [100-RATE] / 100",b"170",b"RATE PCT",b"RESULT"),
     ]{
      click_native(&mut m,100,h-236+34*slot);m.control(&cursor).unwrap();
      for (x,off,span,value) in [(42,249,124,b"MEM BASE".as_slice()),(174,249,174,b"200"),
       (42,226,124,input_label),(174,226,174,b"15"),(42,203,124,result_label),(174,203,174,expected),
       (42,180,306,b"EXACT RESULT"),(42,157,306,formula)]{
       check(&m,large,ink,x,off,span,value);
      }
      click_native(&mut m,100,h-90);
     }
     click_native(&mut m,100,h-66);m.control(&cursor).unwrap();
     assert_eq!(m.decimal_calculator,original);
    }
   }
  }
 }
 #[test]fn percent_summary_compares_all_results_without_applying_or_hiding_errors(){
  use super::super::{Manager,SettingsPage,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   let prepare=|m:&mut Manager,base:&[u8],amount:&[u8]|{
    for &k in b"x".iter().chain(base){m.control(&[b'U',k]).unwrap();}
    click_native(m,310,h-274);click_native(m,100,h-58);m.control(b"K\n").unwrap();
    click_native(m,100,h-61);click_native(m,100,h-90);
    for &k in b"x".iter().chain(amount){m.control(&[b'U',k]).unwrap();}
    let before=m.decimal_calculator;
    click_native(m,310,h-274);click_native(m,190,h-58);click_native(m,250,h-66);
    assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::PercentSummary)));assert_eq!(m.launcher_focus,Some(0));before
   };
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();let cursor=[b'M',x1,x2,y1,y2,0];
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};
    let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!(!text.is_empty()&&(text.len()-1)*pitch+5*scale<=span);
    for dy in 0..if large{21}else{14}{
     let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;
      let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");
     }
    }
   };
   for (base,input,values,labels) in [
    (b"200".as_slice(),b"15".as_slice(),[b"30".as_slice(),b"7.5",b"-92.5",b"230",b"170"],[b"EXACT".as_slice();5]),
    (b"0.001",b"50",[b"0",b"OUT RANGE",b"OUT RANGE",b"0.001",b"0"],[b"TRUNC",b"ERR",b"ERR",b"TRUNC",b"TRUNC"]),
    (b"0",b"10",[b"0",b"DIV ZERO",b"DIV ZERO",b"0",b"0"],[b"EXACT",b"ERR",b"ERR",b"EXACT",b"EXACT"]),
   ]{
    let before=prepare(&mut m,base,input);m.control(&cursor).unwrap();
    for large in [false,true]{
     if m.access_tools.large_labels()!=large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
     for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
      m.access=access;check(&m,large,ink,150,249,132,base);check(&m,large,ink,150,226,132,input);
      for slot in 0..5{let off=203-slot as u16*23;
       check(&m,large,ink,150,off,132,values[slot]);check(&m,large,ink,286,off,62,labels[slot]);
      }
     }
    }
    for k in b"9x=hm"{m.control(&[b'U',*k]).unwrap();}assert_eq!(m.decimal_calculator,before);
    m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::PercentMenu)));assert_eq!(m.launcher_focus,Some(6));
    click_native(&mut m,100,h-66);click_native(&mut m,100,h-90);assert_eq!(m.decimal_calculator,before);
   }
  }
 }
 #[test]fn native_transform_recovery_is_previewed_explicit_and_preserves_independent_state(){
  use super::super::{SettingsPage,Manager,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let windows=m.frame.windows;
   click_native(&mut m,205,h-274);
   for k in b"100.000"{m.control(&[b'U',*k]).unwrap();}
   let original=m.decimal_calculator.entry_state();
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);m.control(b"K\n").unwrap();
   click_native(&mut m,100,h-58);assert_eq!(text(m.decimal_calculator),b"212");
   let converted=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,300,h-274);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Transform)));assert_eq!(m.launcher_focus,Some(0));
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();let cursor=[b'M',x1,x2,y1,y2,0];m.control(&cursor).unwrap();
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;check(&m,large,ink,174,249,174,b"212");check(&m,large,ink,42,203,124,b"UNDO TO");
     check(&m,large,ink,174,203,174,b"100.000");check(&m,large,ink,42,157,306,b"MEMORY AND HISTORY KEPT");
    }
   }
   for k in b"9x=hm"{m.control(&[b'U',*k]).unwrap();}
   assert_eq!(m.decimal_calculator,converted);
   click_native(&mut m,250,h-90);m.control(&cursor).unwrap();
   assert_eq!(m.decimal_calculator.entry_state(),original);assert_eq!(m.launcher_focus,Some(0));
   check(&m,true,0xffffff,42,203,124,b"REDO TO");check(&m,true,0xffffff,174,203,174,b"212");
   // Enter from Back cannot unexpectedly redo.
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::List)));assert_eq!(m.launcher_focus,Some(9));assert_eq!(m.decimal_calculator.entry_state(),original);
   m.control(b"K\n").unwrap();m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.decimal_calculator,converted);assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
   click_native(&mut m,100,h-90);click_native(&mut m,100,h-90);
   m.control(b"U1").unwrap();assert!(m.decimal_calculator.transform_recovery().is_none());
   click_native(&mut m,310,h-274);click_native(&mut m,300,h-274);let changed=m.decimal_calculator;
   click_native(&mut m,250,h-90);assert_eq!(m.decimal_calculator,changed);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Transform)));
  }
 }
 #[test]fn decimal_history_remove_confirmation_and_undo_are_explicit_at_both_viewports(){
  use super::super::{SettingsPage,Manager,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let windows=m.frame.windows;click_native(&mut m,205,h-274);
   for k in b"1+2=x7/3=x2*3=x9+"{m.control(&[b'U',*k]).unwrap();}
   let original=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-203);click_native(&mut m,300,h-274);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::ConfirmRemove(1))));assert_eq!(m.launcher_focus,Some(0));
   assert_eq!(m.decimal_calculator,original);
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Detail(1))));assert_eq!(m.launcher_focus,Some(3));assert_eq!(m.decimal_calculator,original);
   m.control(b"K\n").unwrap();let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();let cursor=[b'M',x1,x2,y1,y2,0];m.control(&cursor).unwrap();
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for(access,ink)in[(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;check(&m,large,ink,174,180,174,b"2.333");check(&m,large,ink,42,157,306,b"TRUNCATED 3 PLACES");
    }
   }
   click_native(&mut m,250,h-90);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::List)));
   assert_eq!(m.decimal_calculator.entry_state(),original.entry_state());
   assert_eq!(m.decimal_calculator.history,[original.history[0],original.history[2],None,None]);
   click_native(&mut m,300,h-274);click_native(&mut m,100,h-56);m.control(&cursor).unwrap();
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Removed)));
   check(&m,true,0xffffff,174,180,174,b"2.333");check(&m,true,0xffffff,42,157,306,b"TRUNCATED 3 PLACES");
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Transform)));assert_eq!(m.launcher_focus,Some(2));
   m.control(b"K\n").unwrap();m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::List)));assert_eq!(m.launcher_focus,Some(1));assert_eq!(m.decimal_calculator,original);
   assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
  }
 }
 #[test]fn decimal_history_title_controls_have_disjoint_full_glyph_lanes(){
  use super::super::{Manager,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   for k in b"7/3="{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();let cursor=[b'M',x1,x2,y1,y2,0];
   m.control(&cursor).unwrap();let original=m.decimal_calculator;
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=span);
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;check(&m,false,ink,36,281,204,b"DECIMAL HISTORY");
     check(&m,large,ink,258,if large{288}else{284},80,b"RECOVER");
     click_native(&mut m,100,h-236);m.control(&cursor).unwrap();
     check(&m,false,ink,36,281,204,b"DECIMAL ITEM");
     check(&m,large,ink,258,if large{288}else{284},80,b"REMOVE");
     click_native(&mut m,100,h-90);m.control(&cursor).unwrap();
     assert_eq!(m.decimal_calculator,original);
    }
   }
  }
 }
 #[test]fn native_decimal_summary_and_exact_stats_render_all_recorded_values_without_mutating_input(){
  use super::super::{Manager,SettingsPage,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let windows=m.frame.windows;click_native(&mut m,205,h-274);
   for k in b"1+2=x7/3=x2*3=x9+1"{m.control(&[b'U',*k]).unwrap();}
   let original=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,190,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Summary)));
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();let cursor=[b'M',x1,x2,y1,y2,0];m.control(&cursor).unwrap();
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=span);
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;
     for (off,value) in [(249,b"3".as_slice()),(226,b"2.333"),(203,b"6"),(180,b"11.333"),(157,b"1")]{check(&m,large,ink,174,off,174,value);}
     check(&m,large,ink,42,134,306,b"RECORDED VALUES ONLY");
     click_native(&mut m,250,h-90);m.control(&cursor).unwrap();
     assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Stats)));
     for (slot,value) in [b"3.777".as_slice(),b"2",b"3",b"3",b"0",b"1"].into_iter().enumerate(){check(&m,large,ink,174,249-slot as u16*23,174,value);}
     check(&m,large,ink,42,111,306,b"REM IN .001 UNITS");
     for k in b"9x=hm"{m.control(&[b'U',*k]).unwrap();}assert_eq!(m.decimal_calculator,original);
     click_native(&mut m,100,h-66);m.control(&cursor).unwrap();assert_eq!(m.launcher_focus,Some(1));
    }
   }
   click_native(&mut m,100,h-90);assert_eq!(m.launcher_focus,Some(10));click_native(&mut m,100,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalCalculator));assert_eq!(m.decimal_calculator,original);assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]fn native_decimal_record_memory_preview_and_update_preserve_the_pending_expression(){
  use super::super::{Manager,SettingsPage,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let windows=m.frame.windows;
   click_native(&mut m,205,h-274);for k in b"7/3=x9+1"{m.control(&[b'U',*k]).unwrap();}
   let original=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-236);click_native(&mut m,250,h-58);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::RecordMemory(0))));assert_eq!(m.launcher_focus,Some(0));
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();let cursor=[b'M',x1,x2,y1,y2,0];m.control(&cursor).unwrap();
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=span);
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(1));
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);m.launcher_focus=Some(1);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;check(&m,large,ink,174,249,174,b"EMPTY");check(&m,large,ink,174,226,174,b"2.333");
     check(&m,large,ink,174,203,174,b"2.333");check(&m,large,ink,42,180,306,b"TRUNCATED RECORD");
     check(&m,large,ink,42,157,306,b"CURRENT ENTRY KEPT");
    }
   }
   assert_eq!(m.decimal_calculator,original);m.control(b"K\n").unwrap();assert_eq!(m.decimal_calculator.memory,Some(2333));
   click_native(&mut m,100,h-56);assert_eq!(m.decimal_calculator.memory,Some(4666));
   click_native(&mut m,250,h-56);assert_eq!(m.decimal_calculator.memory,Some(2333));
   assert_eq!(m.decimal_calculator.entry_state(),original.entry_state());assert_eq!(m.decimal_calculator.history,original.history);
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(4));m.control(&cursor).unwrap();
   check(&m,true,0xffffff,42,203,124,b"UNDO TO");check(&m,true,0xffffff,174,203,174,b"4.666");
   m.control(b"K\n").unwrap();assert_eq!(m.decimal_calculator.memory,Some(4666));assert_eq!(m.launcher_focus,Some(0));
   m.launcher_focus=Some(5);check(&m,true,0xffffff,42,203,124,b"REDO TO");check(&m,true,0xffffff,174,203,174,b"2.333");
   click_native(&mut m,250,h-120);assert_eq!(m.decimal_calculator.memory,Some(2333));assert_eq!(m.launcher_focus,Some(0));
   click_native(&mut m,100,h-90);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Detail(0))));assert_eq!(m.launcher_focus,Some(4));
   click_native(&mut m,100,h-90);click_native(&mut m,100,h-58);click_native(&mut m,100,h-96);
   assert_eq!(m.decimal_calculator.memory,Some(4666));assert_eq!(m.decimal_calculator.entry_state(),original.entry_state());
   click_native(&mut m,100,h-61);click_native(&mut m,100,h-90);assert_eq!(m.decimal_calculator.entry_state(),original.entry_state());
   assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
  }
 }
 #[test]fn native_exact_ratio_renders_signed_residual_without_replaying_history(){
  use super::super::{Manager,SettingsPage,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let windows=m.frame.windows;click_native(&mut m,205,h-274);
   for k in b"s7/3=x9+1"{m.control(&[b'U',*k]).unwrap();}
   let original=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-236);click_native(&mut m,100,h-120);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Ratio(0))));
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();let cursor=[b'M',x1,x2,y1,y2,0];m.control(&cursor).unwrap();
   let check=|m:&Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=span);
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;
     for (off,value) in [(249,b"-2.333".as_slice()),(226,b"-7"),(203,b"3"),(180,b"-1"),(157,b"3")]{check(&m,large,ink,174,off,174,value);}
     check(&m,large,ink,42,134,306,b"TRUNCATED 3 PLACES");check(&m,large,ink,42,111,306,b"REM IN .001 UNITS");
    }
   }
   for k in b"9x=hm"{m.control(&[b'U',*k]).unwrap();}assert_eq!(m.decimal_calculator,original);
   click_native(&mut m,100,h-66);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Detail(0))));assert_eq!(m.launcher_focus,Some(5));
   click_native(&mut m,100,h-90);click_native(&mut m,100,h-90);assert_eq!(m.decimal_calculator,original);assert_eq!(m.frame.windows,windows);
  }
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

 #[test]fn native_unit_converter_is_read_only_and_switches_exact_units_with_physical_routes(){
  use super::super::SettingsPage;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let windows=m.frame.windows;
   for k in b"8+"{m.control(&[b'U',*k]).unwrap();}let integer=m.calculator;
   click_native(&mut m,205,h-274);
   for k in b"100"{m.control(&[b'U',*k]).unwrap();}
   let decimal=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitMenu)));
   m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(UnitPair::Temperature,false))));
   assert_eq!(UnitPair::Temperature.convert(decimal.memory_input().unwrap(),false).unwrap().units,212000);
   click_native(&mut m,250,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(UnitPair::Temperature,true))));
   for k in b"9x="{m.control(&[b'U',*k]).unwrap();}
   assert_eq!(m.decimal_calculator,decimal);
   click_native(&mut m,100,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitMenu)));
   click_native(&mut m,100,h-203);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(UnitPair::MetresFeet,false))));
   click_native(&mut m,100,h-90);click_native(&mut m,100,h-90);click_native(&mut m,100,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalCalculator));assert_eq!(m.decimal_calculator,decimal);
   click_native(&mut m,310,h-62);assert_eq!(m.calculator,integer);assert_eq!(m.frame.windows,windows);
  }
 }

 #[test]fn decimal_search_alias_opens_existing_native_keypad_only_after_review(){
  use super::super::{CommandTarget,SettingsPage};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_base(w,h);let original=m.frame.windows;
   m.control(b"Ka").unwrap();m.control(b"Ks").unwrap();
   for k in b"commands"{m.control(&[b'Q',*k]).unwrap();}m.control(b"K\n").unwrap();
   click_native(&mut m,290,h-56);assert!(m.command_palette().unwrap().review_mode());
   for k in b"temperature"{m.control(&[b'Q',*k]).unwrap();}
   assert_eq!(m.command_palette().unwrap().single().unwrap().target,CommandTarget::DecimalMode);
   m.control(b"K\n").unwrap();
   assert_eq!(m.command_preview().unwrap().target,CommandTarget::DecimalMode);
   assert!(m.settings!=Some(SettingsPage::DecimalCalculator));
   assert_eq!(m.frame.windows,original);
   click_native(&mut m,250,h-80);
   assert!(m.settings==Some(SettingsPage::DecimalCalculator));assert_eq!(m.frame.windows,original);
   assert!(!m.open_notes);assert_eq!(m.decimal_calculator,DecimalCalculator::new());
  }
 }
 #[test]fn conversion_use_is_explicit_and_preserves_records_memory_and_pending_expressions(){
  use super::super::SettingsPage;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   for k in b"1+2=x9+1"{m.control(&[b'U',*k]).unwrap();}
   let busy=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);click_native(&mut m,100,h-203);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(UnitPair::MetresFeet,false))));
   click_native(&mut m,100,h-58);assert_eq!(m.decimal_calculator,busy);
   click_native(&mut m,100,h-90);click_native(&mut m,100,h-90);click_native(&mut m,100,h-90);
   for k in b"x1"{m.control(&[b'U',*k]).unwrap();}
   let before=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);click_native(&mut m,100,h-203);
   assert_eq!(m.decimal_calculator,before);
   click_native(&mut m,100,h-58);assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   assert_eq!(text(m.decimal_calculator),b"3.28");assert_eq!(m.decimal_calculator.status,b"CONVERTED TRUNCATED");
   assert_eq!(m.decimal_calculator.history,before.history);assert_eq!(m.decimal_calculator.memory,before.memory);
   // No stale repeat operation from the previous integer/decimal history.
   m.control(b"U=").unwrap();assert_eq!(text(m.decimal_calculator),b"3.28");
   m.control(b"Ux").unwrap();for k in b"100"{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);m.control(b"K\n").unwrap();
   click_native(&mut m,100,h-58);assert_eq!(text(m.decimal_calculator),b"212");
   assert_eq!(m.decimal_calculator.status,b"CONVERTED EXACT");
  }
 }

 #[test]fn utility_keyboard_shortcuts_reuse_visible_actions_and_never_type_into_review(){
  use super::super::SettingsPage;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let windows=m.frame.windows;
   for k in b"7+"{m.control(&[b'U',*k]).unwrap();}let integer=m.calculator;
   m.control(b"Ud").unwrap();assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   for k in b"0.1+0.2="{m.control(&[b'U',*k]).unwrap();}let decimal=m.decimal_calculator;
   m.control(b"Uh").unwrap();assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::List)));
   m.control(b"Um").unwrap();assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Memory)));
   for k in b"9x=dhi"{m.control(&[b'U',*k]).unwrap();}assert_eq!(m.decimal_calculator,decimal);
   click_native(&mut m,100,h-61);click_native(&mut m,100,h-90);
   m.control(b"Ui").unwrap();assert!(m.settings==Some(SettingsPage::Calculator));
   assert_eq!(m.calculator,integer);assert_eq!(m.frame.windows,windows);
   m.control(b"Uh").unwrap();assert!(matches!(m.settings,Some(SettingsPage::CalculatorHistory(_))));
   for k in b"9xd"{m.control(&[b'U',*k]).unwrap();}assert_eq!(m.calculator,integer);
  }
 }

 #[test]fn secondary_unit_menu_preserves_rank_return_and_read_only_source(){
  use super::super::SettingsPage;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   m.control(b"U1").unwrap();let before=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);click_native(&mut m,250,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitMore)));
   for (slot,pair) in UnitPair::ALL[4..8].iter().copied().enumerate(){
    click_native(&mut m,100,h-236+34*slot as u16);
    assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(pair,false))));
    click_native(&mut m,250,h-90);
    assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(pair,true))));
    click_native(&mut m,100,h-90);
    assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitMore)));
    assert_eq!(m.launcher_focus,Some(slot));assert_eq!(m.decimal_calculator,before);
   }
   click_native(&mut m,100,h-90);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitMenu)));
   assert_eq!(m.launcher_focus,Some(5));
   click_native(&mut m,100,h-90);click_native(&mut m,100,h-90);assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   assert_eq!(m.decimal_calculator,before);
  }
 }
 #[test]fn third_unit_page_keyboard_and_pointer_preserve_value_and_exact_return_focus(){
  use super::super::SettingsPage;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   m.control(b"U1").unwrap();let before=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);click_native(&mut m,250,h-90);
   click_native(&mut m,250,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitExtra)));
   for (slot,pair) in UnitPair::ALL[8..].iter().copied().enumerate(){
    click_native(&mut m,100,h-236+34*slot as u16);
    assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(pair,false))));
    click_native(&mut m,250,h-58);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitFormula(pair,false))));
    click_native(&mut m,100,h-90);click_native(&mut m,250,h-90);
    assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(pair,true))));
    click_native(&mut m,100,h-90);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitExtra)));
    assert_eq!(m.launcher_focus,Some(slot));assert_eq!(m.decimal_calculator,before);
   }
   click_native(&mut m,100,h-90);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitMore)));
   assert_eq!(m.launcher_focus,Some(5));
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitExtra)));
   click_native(&mut m,100,h-134);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(UnitPair::WattHoursKilojoules,false))));
   click_native(&mut m,100,h-58);assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   assert_eq!(m.decimal_calculator.memory_input(),Some(3600));
   assert!(m.decimal_calculator.recover_transform());assert_eq!(m.decimal_calculator.entry_state(),before.entry_state());
  }
 }
 #[test]fn unit_formula_is_read_only_reversible_and_draws_exact_factor_at_both_sizes(){
  use super::super::{SettingsPage,font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   m.control(b"U1").unwrap();let before=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);click_native(&mut m,250,h-90);
   click_native(&mut m,100,h-203);click_native(&mut m,250,h-58);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitFormula(UnitPair::LitresUsGallons,false))));
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();m.control(&[b'M',x1,x2,y1,y2,0]).unwrap();
   let check=|m:&super::super::Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];
     m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for(access,ink)in[(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;check(&m,large,ink,174,226,174,b"125000000");check(&m,large,ink,174,203,174,b"473176473");
     check(&m,large,ink,42,157,306,b"TRUNCATE AT END");
    }
   }
   for k in b"9x=dm"{m.control(&[b'U',*k]).unwrap();}
   assert_eq!(m.decimal_calculator,before);
   click_native(&mut m,100,h-90);assert_eq!(m.launcher_focus,Some(3));
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitDetail(UnitPair::LitresUsGallons,false))));
   click_native(&mut m,250,h-90);click_native(&mut m,250,h-58);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::UnitFormula(UnitPair::LitresUsGallons,true))));
   check(&m,true,0xffffff,174,226,174,b"473176473");check(&m,true,0xffffff,174,203,174,b"125000000");
   assert_eq!(m.decimal_calculator,before);
  }
 }

 #[test]fn unit_review_renders_exact_units_values_and_precision_in_both_access_modes(){
  use super::super::{font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   for k in b"1"{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-58);click_native(&mut m,100,h-169);
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();m.control(&[b'M',x1,x2,y1,y2,0]).unwrap();
   let check=|m:&super::super::Manager,large:bool,ink:u32,off:u16,text:&[u8]|{
    let scale=if large&&text.len()*18<=306{3}else{2};
    let pitch=if text.len()*6*scale<=306{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=306);
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];
     m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..306{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[42+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   let decimal=m.decimal_calculator;
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for(access,ink)in[(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;
     for (off,value) in [(249,b"KILOMETRES".as_slice()),(226,b"1"),(203,b"MILES"),(180,b"0.621"),(157,b"TRUNCATED 3 PLACES")]{check(&m,large,ink,off,value);}
    }
   }
   assert_eq!(m.decimal_calculator,decimal);
  }
 }

 #[test]fn decimal_memory_preview_uses_exact_values_and_never_mutates_on_focus(){
  use super::super::{font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   for k in b"s999999.999"{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-58);
   m.control(b"K\n").unwrap();
   click_native(&mut m,100,h-61);click_native(&mut m,100,h-90);
   for k in b"x0.001"{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-58);
   let before=m.decimal_calculator;
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();m.control(&[b'M',x1,x2,y1,y2,0]).unwrap();
   let check=|m:&super::super::Manager,large:bool,ink:u32,x:usize,off:u16,span:usize,text:&[u8]|{
    let scale=if large&&text.len()*18<=span{3}else{2};
    let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
    assert!((text.len()-1)*pitch+5*scale<=span);
    for dy in 0..if large{21}else{14}{let mut pixels=vec![0;usize::from(w)];
     m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
      assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
    }
   };
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for(access,ink)in[(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;
     m.launcher_focus=Some(2);
     check(&m,large,ink,174,249,174,b"-999999.999");
     check(&m,large,ink,174,226,174,b"0.001");
     check(&m,large,ink,174,203,174,b"-999999.998");
     m.launcher_focus=Some(3);
     check(&m,large,ink,42,203,306,b"MEMORY OUT OF RANGE");
     m.launcher_focus=Some(7);
     check(&m,large,ink,174,203,174,b"EMPTY");
    }
   }
   assert_eq!(m.decimal_calculator,before);
  }
 }

 #[test]fn native_decimal_memory_page_routes_preserve_integer_and_pending_decimal_work(){
  use super::super::SettingsPage;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let original=m.frame.windows;
   for k in b"8+"{m.control(&[b'U',*k]).unwrap();}
   let integer=m.calculator;click_native(&mut m,205,h-274);
   for k in b"0.1+0.2="{m.control(&[b'U',*k]).unwrap();}
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-58);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Memory)));
   assert_eq!(m.launcher_focus,Some(0));m.control(b"K\n").unwrap();assert_eq!(m.decimal_calculator.memory,Some(300));
   click_native(&mut m,100,h-131);assert_eq!(m.decimal_calculator.memory,Some(600));
   click_native(&mut m,100,h-96);assert_eq!(m.decimal_calculator.memory,Some(300));
   click_native(&mut m,250,h-96);assert_eq!(m.decimal_calculator.memory,Some(600));
   click_native(&mut m,100,h-61);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::List)));
   click_native(&mut m,100,h-90);assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   for k in b"x9+"{m.control(&[b'U',*k]).unwrap();}
   let busy=m.decimal_calculator;click_native(&mut m,310,h-274);click_native(&mut m,100,h-58);
   click_native(&mut m,250,h-166);assert_eq!(m.decimal_calculator,busy);
   click_native(&mut m,100,h-61);click_native(&mut m,100,h-90);
   m.control(b"Ux").unwrap();click_native(&mut m,310,h-274);click_native(&mut m,100,h-58);
   click_native(&mut m,250,h-166);assert_eq!(text(m.decimal_calculator),b"0.6");
   assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   click_native(&mut m,310,h-62);assert_eq!(m.calculator,integer);assert_eq!(m.frame.windows,original);
   m.control(b"U\0").unwrap();assert_eq!(m.decimal_calculator,DecimalCalculator::new());
  }
 }

 #[test]fn native_decimal_history_review_blocks_busy_replacement_and_replay_needs_new_equal(){
  use super::super::SettingsPage;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);let original=m.frame.windows;
   for k in b"8+"{m.control(&[b'U',*k]).unwrap();}
   let integer=m.calculator;click_native(&mut m,205,h-274);
   for k in b"7/3=x0.1+0.2=x9+"{m.control(&[b'U',*k]).unwrap();}
   let busy=m.decimal_calculator;
   click_native(&mut m,310,h-274);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::List)));
   click_native(&mut m,100,h-203);assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Detail(1))));
   for key in b"9x="{m.control(&[b'U',*key]).unwrap();}
   click_native(&mut m,250,h-90);click_native(&mut m,100,h-58);
   assert_eq!(m.decimal_calculator,busy);
   click_native(&mut m,100,h-90);click_native(&mut m,100,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalCalculator));
   m.control(b"Ux").unwrap();click_native(&mut m,310,h-274);click_native(&mut m,100,h-203);
   let before=m.decimal_calculator.history;click_native(&mut m,100,h-58);
   assert!(m.settings==Some(SettingsPage::DecimalCalculator));assert_eq!(m.decimal_calculator.first,Some((7000,Operator::Div)));
   assert_eq!(text(m.decimal_calculator),b"3");assert_eq!(m.decimal_calculator.history,before);
   m.control(b"K\n").unwrap();assert_eq!(text(m.decimal_calculator),b"2.333");assert!(m.decimal_calculator.record(0).unwrap().truncated);
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-203);
   let recorded=m.decimal_calculator.history;click_native(&mut m,250,h-90);
   assert_eq!(text(m.decimal_calculator),b"0.3");assert_eq!(m.decimal_calculator.history,recorded);
   click_native(&mut m,310,h-274);click_native(&mut m,250,h-90);
   assert!(m.settings==Some(SettingsPage::DecimalHistory(HistoryPage::Clear)));
   m.control(b"K\n").unwrap();assert_eq!(m.decimal_calculator.history,recorded);
   click_native(&mut m,250,h-90);click_native(&mut m,250,h-90);
   assert!(!m.decimal_calculator.has_history());assert_eq!(text(m.decimal_calculator),b"0.3");
   click_native(&mut m,100,h-90);click_native(&mut m,310,h-62);assert_eq!(m.calculator,integer);
   assert_eq!(m.frame.windows,original);
  }
 }

 #[test]fn decimal_history_exact_record_has_complete_glyphs_in_compact_and_enlarged_modes(){
  use super::super::{font,HIGH_CONTRAST,STRONG_FOCUS};
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=native_fixture(w,h);click_native(&mut m,205,h-274);
   for k in b"s999999.999/7="{m.control(&[b'U',*k]).unwrap();}
   let before=m.decimal_calculator;
   click_native(&mut m,310,h-274);click_native(&mut m,100,h-236);
   let [x1,x2]=(w-8).to_le_bytes();let [y1,y2]=100u16.to_le_bytes();
   m.control(&[b'M',x1,x2,y1,y2,0]).unwrap();
   for large in [false,true]{
    if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST|STRONG_FOCUS,0xffffff)]{
     m.access=access;
     for (x,off,span,text) in [(174usize,249u16,174usize,b"-999999.999".as_slice()),(174,226,174,b"DIV"),(174,203,174,b"7"),
       (174,180,174,b"-142857.142"),(42,157,306,b"TRUNCATED 3 PLACES")]{
      let scale=if large&&text.len()*18<=span{3}else{2};
      let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
      for dy in 0..if large{21}else{14}{
       let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<text.len()&&bit<5*scale&&font::glyph(text[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
        assert_eq!(pixels[x+dx]==ink,lit,"{text:?} {w}x{h} {dx} {dy}");}
      }
     }
    }
   }
   assert_eq!(m.decimal_calculator,before);
  }
 }

}
