//! Session-only exact byte capacity converter. No file, device, or clock input.
use super::{LauncherAction,LauncherChoice,SceneRow,SettingsPage};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Unit{Kib,Mib,Gib,Tib}
impl Unit{
 const fn bytes(self)->u64{1u64<<match self{Self::Kib=>10,Self::Mib=>20,Self::Gib=>30,Self::Tib=>40}}
 const fn si_bytes(self)->u64{match self{Self::Kib=>1_000,Self::Mib=>1_000_000,Self::Gib=>1_000_000_000,Self::Tib=>1_000_000_000_000}}
 const fn si_label(self)->&'static [u8]{match self{Self::Kib=>b"KB",Self::Mib=>b"MB",Self::Gib=>b"GB",Self::Tib=>b"TB"}}
 const fn label(self)->&'static [u8]{match self{Self::Kib=>b"KIB",Self::Mib=>b"MIB",Self::Gib=>b"GIB",Self::Tib=>b"TIB"}}
}
/// Hypothetical allocation sizes only. They do not describe any detected
/// disk, partition, filesystem or device.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum BlockSize{B512,K4,K8,K64,Custom(core::num::NonZeroU32)}
impl BlockSize{
 const ALL:[Self;4]=[Self::B512,Self::K4,Self::K8,Self::K64];
 const fn bytes(self)->u64{match self{Self::B512=>512,Self::K4=>4096,Self::K8=>8192,Self::K64=>65536,Self::Custom(value)=>value.get() as u64}}
 const fn label(self)->&'static [u8]{match self{Self::B512=>b"512",Self::K4=>b"4K",Self::K8=>b"8K",Self::K64=>b"64K",Self::Custom(_)=>b"CUSTOM"}}
 fn from_bytes(value:u32)->Option<Self>{
  if value>BlockDraft::MAX{return None;}
  Some(match value{512=>Self::B512,4096=>Self::K4,8192=>Self::K8,65536=>Self::K64,_=>Self::Custom(core::num::NonZeroU32::new(value)?)})
 }
}
/// A separate temporary decimal size entry. Rejected digits leave the
/// last valid prefix visible but unusable until explicit Delete/Clear.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct BlockDraft{value:u32,entered:bool,rejected:bool}
impl BlockDraft{
 const MAX:u32=1_048_576;
 fn seeded(size:BlockSize)->Self{Self{value:size.bytes() as u32,entered:true,rejected:false}}
 fn digit(&mut self,digit:u8){
  if self.rejected||digit>9{return;}
  if let Some(value)=self.value.checked_mul(10).and_then(|value|value.checked_add(u32::from(digit))).filter(|&value|value<=Self::MAX){
   self.value=value;self.entered=true;
  }else{self.rejected=true;}
 }
 fn delete(&mut self){if self.rejected{self.rejected=false;}else{self.value/=10;}}
 fn clear(&mut self){*self=Self{value:0,entered:false,rejected:false};}
 fn selected(self)->Option<BlockSize>{
  if self.rejected||!self.entered{return None;}BlockSize::from_bytes(self.value)
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct BlockAllocation{size:BlockSize,input:u64,count:u64,padding:u64,total:Option<u64>}
impl BlockAllocation{
 fn new(input:u64,size:BlockSize)->Self{
  let (count,padding,total)=Capacity::rounded(input,size.bytes());
  Self{size,input,count,padding,total}
 }
}
/// Exact required blocks and independently usable limit blocks. Limit
/// remainder is deliberately reported separately, never assumed usable
/// as a complete block. Counts remain available if a padded total overflows.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct BlockLimit{required:Option<u64>,available:Option<u64>,remainder:Option<u64>}
impl BlockLimit{
 fn new(size:BlockSize,required:Option<u64>,limit:Option<u64>)->Self{
  let usable=limit.map(|value|Capacity::parts_at(value,size.bytes()));
  Self{required:required.map(|bytes|BlockAllocation::new(bytes,size).count),
       available:usable.map(|(whole,_)|whole),remainder:usable.map(|(_,rem)|rem)}
 }
}
/// Signed display of independent payload allocation against a hypothetical
/// capacity. A positive number is spare bytes (including exact fit 0),
/// a negative number is shortfall, and unavailable inputs never become zero.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum BlockGap{Spare(u64),Short(u64),MissingPayload,MissingLimit,Overflow}
impl BlockGap{
 fn new(required:Option<u64>,limit:Option<u64>,size:BlockSize)->Self{
  let Some(required)=required else{return Self::MissingPayload;};
  let Some(total)=BlockAllocation::new(required,size).total else{return Self::Overflow;};
  Self::from_total(total,limit)
 }
 fn from_total(total:u64,limit:Option<u64>)->Self{
  match limit{
   None=>Self::MissingLimit,
   Some(limit) if total>limit=>Self::Short(total-limit),
   Some(limit)=>Self::Spare(limit-total),
  }
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum BlockMetric{Count,Padding,Total}
impl BlockMetric{
 const fn label(self)->&'static [u8]{match self{Self::Count=>b"NEEDED BLOCKS",Self::Padding=>b"PADDING BYTES",Self::Total=>b"TOTAL BYTES"}}
 fn value(self,allocation:BlockAllocation)->Option<u64>{match self{Self::Count=>Some(allocation.count),Self::Padding=>Some(allocation.padding),Self::Total=>allocation.total}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Key{Digit(u8),Unit(Unit),Delete,Clear,Swap,Overview,BackOverview,UseBytes,ToggleDecimal,Family,CalculatorReview,CalculatorCancel,CalculatorLoad,OverviewPrevious,OverviewNext,PlanOpen,PlanClose,PlanStep(bool),PlanFamily,BlockOpen,BlockClose,BlockPick(BlockSize),BlockCompare,BlockCompareBack,BlockMetric(BlockMetric),BlockFit,BlockFitBack,BlockLimitOpen,BlockLimitBack,BlockGapOpen,BlockGapBack,BlockCustomOpen,BlockCustomApply,BlockCustomCancel,FitReview,FitBack,CompareUnits,CompareBack,FitUsage,UsageBack,FitLimitUnits,LimitBack,PaddedFit,PaddedBack}
impl Key{
 pub(super) fn physical(byte:u8)->Option<Self>{Some(match byte{
  b'0'..=b'9'=>Self::Digit(byte-b'0'),8|127=>Self::Delete,b'x'=>Self::Clear,b's'=>Self::Swap,
  b'f'=>Self::Family,b'k'=>Self::Unit(Unit::Kib),b'm'=>Self::Unit(Unit::Mib),
  b'g'=>Self::Unit(Unit::Gib),b't'=>Self::Unit(Unit::Tib),_=>return None,
 })}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Capacity{value:u64,entered:bool,invalid:bool,unit:Unit,reverse:bool,
 other:(u64,bool,bool,Unit),overview:bool,overview_unit:Unit,calculator_review:bool,decimal_overview:bool,reverse_decimal:bool,forward_decimal:bool,plan:Option<(Unit,bool)>,block:Option<BlockSize>,block_compare:Option<BlockMetric>,block_fit_review:bool,block_limit_review:bool,block_gap_review:bool,block_custom:Option<BlockDraft>,fit_review:bool,compare_units:bool,fit_usage:bool,limit_units:bool,padded_fit:bool}
impl Capacity{
 pub(super) const fn new()->Self{Self{value:0,entered:false,invalid:false,unit:Unit::Gib,reverse:false,other:(0,false,false,Unit::Gib),overview:false,overview_unit:Unit::Kib,calculator_review:false,decimal_overview:false,reverse_decimal:false,forward_decimal:false,plan:None,block:None,block_compare:None,block_fit_review:false,block_limit_review:false,block_gap_review:false,block_custom:None,fit_review:false,compare_units:false,fit_usage:false,limit_units:false,padded_fit:false}}
 pub(super) fn seeded(value:u64)->Self{Self{value,entered:true,..Self::new()}}
 pub(super) fn unit(self)->Unit{self.unit}
 pub(super) fn overview(self)->bool{self.overview}
 pub(super) fn block_size(self)->Option<BlockSize>{self.block}
 pub(super) fn block_metric(self)->Option<BlockMetric>{self.block_compare}
 pub(super) fn transfer_value(self)->Option<u64>{
  if !self.calculator_review||!self.entered||self.other.1||self.other.2{return None;}
  self.exact_bytes().filter(|&bytes|bytes<=i32::MAX as u64)
 }
 fn transfer_status(self,calculator_available:bool)->&'static [u8]{
  if !self.entered{b"ENTER VALUE FIRST"}
  else if self.exact_bytes().is_none_or(|bytes|bytes>i32::MAX as u64){b"VALUE TOO LARGE"}
  else if self.other.1||self.other.2{b"OTHER REGISTER BUSY"}
  else if !calculator_available{b"CALCULATOR BUSY"}
  else{b"TRANSFER READY"}
 }
 pub(super) fn choices(self,large:bool)->&'static [LauncherChoice]{
  if self.block_custom.is_some(){return &BLOCK_CUSTOM_CHOICES;}
  if self.block_gap_review{return &BLOCK_GAP_CHOICES;}
  if self.block_limit_review{return &BLOCK_LIMIT_CHOICES;}
  if self.block_fit_review{return &BLOCK_FIT_CHOICES;}
  if self.block_compare.is_some(){return &BLOCK_COMPARE_CHOICES;}
  if self.block.is_some(){return &BLOCK_CHOICES;}
  if self.padded_fit{return &PADDED_CHOICES;}
  if self.limit_units{return &LIMIT_CHOICES;}
  if self.fit_usage{return &USAGE_CHOICES;}
  if self.compare_units{return &COMPARE_CHOICES;}
  if self.fit_review{return &FIT_CHOICES;}
  if let Some((_,si))=self.plan{return if si{&PLAN_SI}else{&PLAN_IEC};}
  if self.calculator_review{return &CALCULATOR_CHOICES;}
  if !self.overview{return if self.reverse{if self.reverse_decimal{&REVERSE_SI}else{&REVERSE_IEC}}else if self.forward_decimal{&FORWARD_SI}else{&FORWARD_IEC};}
  if !self.reverse{return if self.decimal_overview{if large{&OVERVIEW_DECIMAL_LARGE}else{&OVERVIEW_DECIMAL}}else if large{&OVERVIEW_CHOICES_LARGE}else{&OVERVIEW_CHOICES};}
  if self.other.1||self.other.2{return if large{&OVERVIEW_BUSY_LARGE}else{&OVERVIEW_BUSY};}
  if !self.entered{return if large{&OVERVIEW_EMPTY_LARGE}else{&OVERVIEW_EMPTY};}
  if large{&OVERVIEW_USE_LARGE}else{&OVERVIEW_USE}
 }
 fn can_use_bytes(self)->bool{
  self.overview&&self.reverse&&self.entered&&!self.other.1&&!self.other.2&&self.total().is_some()
 }
 pub(super) fn enabled(self,key:Key)->bool{
  if let Some(draft)=self.block_custom{
   return match key{
    Key::Digit(d)=>!draft.rejected&&d<=9,Key::Delete|Key::Clear=>draft.entered||draft.rejected,
    Key::BlockCustomCancel=>true,Key::BlockCustomApply=>draft.selected().is_some_and(|size|Some(size)!=self.block),
    _=>false
   };
  }
  if self.block_gap_review{return key==Key::BlockGapBack;}
  if self.block_limit_review{return matches!(key,Key::BlockLimitBack|Key::BlockGapOpen);}
  if self.block_fit_review{return matches!(key,Key::BlockFitBack|Key::BlockLimitOpen);}
  if self.block_compare.is_some(){return matches!(key,Key::BlockCompareBack|Key::BlockMetric(_));}
  if self.block.is_some(){return matches!(key,Key::BlockClose|Key::BlockPick(_)|Key::BlockCompare|Key::BlockFit|Key::BlockCustomOpen);}
  if self.padded_fit{return key==Key::PaddedBack;}
  if self.limit_units{return matches!(key,Key::LimitBack|Key::PaddedFit);}
  if self.fit_usage{return key==Key::UsageBack;}
  if self.compare_units{return key==Key::CompareBack;}
  if self.fit_review{return matches!(key,Key::FitBack|Key::CompareUnits|Key::FitUsage|Key::FitLimitUnits);}
  if self.plan.is_some(){return matches!(key,Key::PlanClose|Key::PlanStep(_)|Key::PlanFamily|Key::BlockOpen|Key::FitReview);}
  if self.calculator_review{return key==Key::CalculatorCancel||key==Key::CalculatorLoad&&self.transfer_value().is_some();}
  if self.overview{return matches!(key,Key::BackOverview|Key::CalculatorReview|Key::OverviewPrevious|Key::OverviewNext)||key==Key::UseBytes&&self.can_use_bytes()||key==Key::ToggleDecimal&&!self.reverse||key==Key::PlanOpen&&self.entered&&self.exact_bytes().is_some();}match key{
  Key::Digit(d)=>!self.invalid&&d<=9,Key::Unit(_)=>!self.invalid,
  Key::Delete|Key::Clear=>self.entered||self.invalid,Key::Swap=>true,
  Key::Family=>!self.invalid,
  Key::Overview=>self.exact_bytes().is_some(),Key::BackOverview|Key::UseBytes|Key::ToggleDecimal|Key::CalculatorReview|Key::CalculatorCancel|Key::CalculatorLoad|Key::OverviewPrevious|Key::OverviewNext|Key::PlanOpen|Key::PlanClose|Key::PlanStep(_)|Key::PlanFamily|Key::BlockOpen|Key::BlockClose|Key::BlockPick(_)|Key::BlockCompare|Key::BlockCompareBack|Key::BlockMetric(_)|Key::BlockFit|Key::BlockFitBack|Key::BlockLimitOpen|Key::BlockLimitBack|Key::BlockGapOpen|Key::BlockGapBack|Key::BlockCustomOpen|Key::BlockCustomApply|Key::BlockCustomCancel|Key::FitReview|Key::FitBack|Key::CompareUnits|Key::CompareBack|Key::FitUsage|Key::UsageBack|Key::FitLimitUnits|Key::LimitBack|Key::PaddedFit|Key::PaddedBack=>false,
 }}
 pub(super) fn apply(&mut self,key:Key){
  if !self.enabled(key){return;}
  if let Some(mut draft)=self.block_custom{
   match key{
    Key::Digit(d)=>{draft.digit(d);self.block_custom=Some(draft);},
    Key::Delete=>{draft.delete();self.block_custom=Some(draft);},
    Key::Clear=>{draft.clear();self.block_custom=Some(draft);},
    Key::BlockCustomCancel=>self.block_custom=None,
    Key::BlockCustomApply=>{self.block=draft.selected();self.block_custom=None;},
    _=>{}
   }
   return;
  }
  match key{
   Key::Digit(d)=>if let Some(value)=self.value.checked_mul(10).and_then(|v|v.checked_add(u64::from(d))){
    self.value=value;self.entered=true;
   }else{self.invalid=true;},
   Key::Unit(unit)=>self.unit=unit,
   Key::Delete=>if self.invalid{self.invalid=false;}else{self.value/=10;},
   Key::Clear=>{self.value=0;self.entered=false;self.invalid=false;},
   // Preserve each direction's independent input and unit. An overflow
   // in one direction never poisons the other.
   Key::Overview=>{self.overview=true;self.overview_unit=self.unit;self.decimal_overview=self.family_decimal();},
   Key::PlanOpen=>self.plan=Some((self.overview_unit,self.decimal_overview)),
   Key::PlanClose=>self.plan=None,
   Key::BlockOpen=>self.block=Some(BlockSize::B512),
   Key::BlockClose=>self.block=None,
   Key::BlockPick(size)=>self.block=Some(size),
   Key::BlockCompare=>self.block_compare=Some(BlockMetric::Count),
   Key::BlockCompareBack=>self.block_compare=None,
   Key::BlockMetric(metric)=>self.block_compare=Some(metric),
   Key::BlockFit=>self.block_fit_review=true,
   Key::BlockFitBack=>self.block_fit_review=false,
   Key::BlockLimitOpen=>self.block_limit_review=true,
   Key::BlockLimitBack=>self.block_limit_review=false,
   Key::BlockGapOpen=>self.block_gap_review=true,
   Key::BlockGapBack=>self.block_gap_review=false,
   Key::BlockCustomOpen=>self.block_custom=self.block.map(BlockDraft::seeded),
   Key::BlockCustomApply|Key::BlockCustomCancel=>{}, // isolated draft handled above
   Key::FitReview=>self.fit_review=true,
   Key::FitBack=>self.fit_review=false,
   Key::CompareUnits=>self.compare_units=true,
   Key::CompareBack=>self.compare_units=false,
   Key::FitUsage=>self.fit_usage=true,
   Key::UsageBack=>self.fit_usage=false,
   Key::FitLimitUnits=>self.limit_units=true,
   Key::LimitBack=>self.limit_units=false,
   Key::PaddedFit=>self.padded_fit=true,
   Key::PaddedBack=>self.padded_fit=false,
   Key::PlanStep(back)=>if let Some((unit,si))=self.plan{
    self.plan=Some((Self::adjacent_unit(unit,back),si));
   },
   Key::PlanFamily=>if let Some((unit,si))=self.plan{self.plan=Some((unit,!si));},
   Key::OverviewPrevious|Key::OverviewNext=>{
    self.overview_unit=Self::adjacent_unit(self.overview_unit,key==Key::OverviewPrevious);
   },
   Key::BackOverview=>{self.overview=false;self.overview_unit=Unit::Kib;self.decimal_overview=false;},
   Key::CalculatorReview=>self.calculator_review=true,
   Key::CalculatorCancel=>self.calculator_review=false,
   Key::CalculatorLoad=>{}, // Explicit checked handoff is owned by Manager.
   Key::ToggleDecimal=>self.decimal_overview=!self.decimal_overview,
   Key::Family=>if self.reverse{self.reverse_decimal=!self.reverse_decimal}else{self.forward_decimal=!self.forward_decimal},
   Key::UseBytes=>{
    let Some(bytes)=self.total()else{return;};
    // The other register must be unused. Keep its chosen unit and preserve
    // the reverse input, including a deliberately entered zero.
    let previous=(self.value,self.entered,self.invalid,self.unit);
    self.value=bytes;self.entered=true;self.invalid=false;self.unit=self.other.3;
    self.other=previous;self.reverse=false;self.overview=false;self.overview_unit=Unit::Kib;self.decimal_overview=false;
   },
   Key::Swap=>{let previous=(self.value,self.entered,self.invalid,self.unit);
    (self.value,self.entered,self.invalid,self.unit)=self.other;self.other=previous;self.reverse=!self.reverse;},
  }
 }
 fn family_decimal(self)->bool{if self.reverse{self.reverse_decimal}else{self.forward_decimal}}
 fn scale(self)->u64{if self.family_decimal(){self.unit.si_bytes()}else{self.unit.bytes()}}
 fn adjacent_unit(unit:Unit,back:bool)->Unit{
  let units=[Unit::Kib,Unit::Mib,Unit::Gib,Unit::Tib];
  let i=units.iter().position(|&u|u==unit).unwrap_or(0);
  units[(i+if back{3}else{1})%4]
 }
 // Ceiling division without the usual bytes + scale - 1 overflow.
 // The padded capacity is independently checked; the count and padding
 // are still mathematically exact if a rounded multiple exceeds u64.
 fn rounded(bytes:u64,scale:u64)->(u64,u64,Option<u64>){
  let (whole,remainder)=Self::parts_at(bytes,scale);
  let count=whole+u64::from(remainder!=0);
  let padding=if remainder==0{0}else{scale-remainder};
  (count,padding,count.checked_mul(scale))
 }
 // The forward register always represents a required byte count, and
 // the reverse register a separately entered capacity in its own family.
 // Missing/invalid input is never treated as zero; no physical disk is read.
 fn fit_inputs(self)->(Option<u64>,Option<u64>){
  let active=(self.value,self.entered,self.invalid,self.unit);
  let (required,limit)=if self.reverse{(self.other,active)}else{(active,self.other)};
  let bytes=if required.1&&!required.2{Some(required.0)}else{None};
  let capacity=if limit.1&&!limit.2{
   limit.0.checked_mul(if self.reverse_decimal{limit.3.si_bytes()}else{limit.3.bytes()})
  }else{None};
  (bytes,capacity)
 }
 fn fit_status(self)->(&'static [u8],Option<u64>){
  match self.fit_inputs(){
   (None,_) => (b"CHECK BYTE INPUT",None),
   (_,None) => (b"CHECK COUNT INPUT",None),
   (Some(required),Some(limit)) if required>limit => (b"SHORTFALL B",Some(required-limit)),
   (Some(required),Some(limit)) => (b"SPARE BYTES",Some(limit-required)),
  }
 }
 // Exact floor of (required * 100) / limit with no wide multiply.
 // Binary long multiplication needs only seven bounded steps rather than
 // 100 additions for every rendered percentage. The remainder stays < limit.
 fn used_percent(required:u64,limit:u64)->Option<u8>{
  if limit==0||required>limit{return None;}
  let mut rem=0u64;let mut percent=0u8;let gap=limit-required;
  for bit in (0..7).rev(){
   percent*=2;
   let double_gap=limit-rem;
   if rem>=double_gap{rem-=double_gap;percent+=1;}else{rem+=rem;}
   if 100&(1<<bit)!=0{
    if rem>=gap{rem-=gap;percent+=1;}else{rem+=required;}
   }
  }
  Some(percent)
 }
 fn draw_usage(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  if !(h-254..h-118).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let mut show=|off,text:&[u8]|fitted_label(row,42,h-off,300,text,large,ink);
  show(254,b"USED FLOOR PERCENT");
  match self.fit_inputs(){
   (Some(required),Some(limit)) if required>limit=>show(231,b"OVER CAPACITY"),
   (Some(required),Some(limit))=>{
    if let Some(value)=Self::used_percent(required,limit){
     let (digits,n)=decimal(u64::from(value));show(231,&digits[..n]);
    }else{show(231,b"ZERO LIMIT");}
   },
   _=>show(231,b"NOT AVAILABLE"),
  }
  let (status,amount)=self.fit_status();show(208,status);
  if let Some(amount)=amount{let (digits,n)=decimal(amount);show(185,&digits[..n]);}
  else{show(185,b"NO DISK ACCESS");}
  match self.fit_inputs(){
   (Some(required),Some(limit)) if required>limit=>{
    show(162,b"COVERAGE FLOOR PERCENT");
    if let Some(percent)=Self::used_percent(limit,required){
     let (digits,n)=decimal(u64::from(percent));show(139,&digits[..n]);
    }
   },
   (Some(required),Some(limit)) if limit>0=>{
    show(162,b"SPARE FLOOR PERCENT");
    if let Some(percent)=Self::used_percent(limit-required,limit){
     let (digits,n)=decimal(u64::from(percent));show(139,&digits[..n]);
    }
   },
   _=>{show(162,b"ENTERED VALUES ONLY");show(139,b"NO DEVICE READ");},
  }
 }
 // Exact rounded-up unit counts for the same byte input. Keep both
 // plans read-only and reuse checked ceiling division for each family.
 fn unit_counts(self)->Option<(Unit,u64,u64)>{
  let (unit,_)=self.plan?;let bytes=self.exact_bytes()?;
  Some((unit,Self::rounded(bytes,unit.si_bytes()).0,Self::rounded(bytes,unit.bytes()).0))
 }
 // Whole units that fit into the explicitly entered capacity, not
 // the rounded requirement. Neither register is modified.
 fn limit_unit_counts(self)->Option<(Unit,u64,u64)>{
  let (unit,_)=self.plan?;let (_,limit)=self.fit_inputs();let limit=limit?;
  Some((unit,limit/unit.si_bytes(),limit/unit.bytes()))
 }
 // Capacity can fit the unrounded payload and still reject its allocated units.
 fn padded_fit(self)->(&'static [u8],Option<u64>,Option<u64>){
  let (required,limit)=self.fit_inputs();
  let Some((unit,si))=self.plan else{return (b"CHECK BYTE INPUT",None,None);};
  let scale=if si{unit.si_bytes()}else{unit.bytes()};
  Self::padded_fit_at(required,limit,scale)
 }
 /// The block calculation uses the independent forward byte payload and
 /// reverse capacity registers, not the currently displayed direction.
 fn block_limit(self)->Option<BlockLimit>{
  let size=self.block?;let (required,limit)=self.fit_inputs();
  Some(BlockLimit::new(size,required,limit))
 }
 fn block_fit(self)->(&'static [u8],Option<u64>,Option<u64>){
  let Some(size)=self.block else{return (b"CHECK BYTE INPUT",None,None);};
  let (required,limit)=self.fit_inputs();
  Self::padded_fit_at(required,limit,size.bytes())
 }
 fn padded_fit_at(required:Option<u64>,limit:Option<u64>,scale:u64)->(&'static [u8],Option<u64>,Option<u64>){
  let Some(required)=required else{return (b"CHECK BYTE INPUT",None,None);};
  let Some(padded)=Self::rounded(required,scale).2 else{return (b"TOTAL OUT OF RANGE",None,None);};
  match BlockGap::from_total(padded,limit){
   BlockGap::MissingLimit=>(b"CHECK COUNT INPUT",Some(padded),None),
   BlockGap::Short(bytes)=>(b"PADDED SHORTFALL",Some(padded),Some(bytes)),
   BlockGap::Spare(bytes)=>(b"PADDED SPARE",Some(padded),Some(bytes)),
   _=>(b"CHECK BYTE INPUT",None,None),
  }
 }
 fn draw_padded_fit(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  let detail=self.plan.map(|(unit,si)|if si{unit.si_label()}else{unit.label()});
  Self::draw_padded_result(row,h,ink,large,b"ROUNDED LIMIT FIT",detail,b"PADDED BYTES",self.padded_fit());
 }
 fn draw_block_limit(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  if !(h-254..h-118).contains(&row.y){return;}
  let Some(report)=self.block_limit()else{return;};
  use super::dock_quick::fitted_label;
  let mut show=|off,text:&[u8]|fitted_label(row,42,h-off,300,text,large,ink);
  for (offset,label,value) in [(254,b"REQUIRED BLOCKS".as_slice(),report.required),
                              (208,b"LIMIT WHOLE BLOCKS",report.available),
                              (162,b"LIMIT REM BYTES",report.remainder)]{
   show(offset,label);
   if let Some(value)=value{let (digits,n)=decimal(value);show(offset-23,&digits[..n]);}
   else{show(offset-23,b"NOT AVAILABLE");}
  }
 }
 fn draw_block_gap(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  if !(h-254..h-118).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let (payload,limit)=self.fit_inputs();
  let mut show=|x,off,width,text:&[u8]|fitted_label(row,x,h-off,width,text,large,ink);
  show(42,254,300,b"PRESET BLOCK BYTES");
  show(42,231,300,b"SPARE / - SHORT BYTES");
  for (i,size) in BlockSize::ALL.into_iter().enumerate(){
   let off=208-23*i as i32;
   let (digits,n)=decimal(size.bytes());show(42,off,66,&digits[..n]);
   let gap=BlockGap::new(payload,limit,size);
   match gap{
    BlockGap::Spare(amount)|BlockGap::Short(amount)=>{
     let (digits,n)=decimal(amount);let mut text=[0;21];
     let start=usize::from(matches!(gap,BlockGap::Short(_)));
     if start!=0{text[0]=b'-';}
     text[start..start+n].copy_from_slice(&digits[..n]);show(108,off,234,&text[..start+n]);
    }
    BlockGap::MissingPayload=>show(108,off,234,b"CHECK BYTE INPUT"),
    BlockGap::MissingLimit=>show(108,off,234,b"CHECK COUNT INPUT"),
    BlockGap::Overflow=>show(108,off,234,b"OUT OF RANGE"),
   }
  }
 }
 fn draw_block_fit(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  let (_,limit)=self.fit_inputs();
  let (digits,n)=decimal(limit.unwrap_or(0));
  let detail=if limit.is_some(){&digits[..n]}else{b"NOT AVAILABLE"};
  Self::draw_padded_result(row,h,ink,large,b"REVERSE LIMIT",Some(detail),b"FORWARD PADDED",self.block_fit());
 }
 fn draw_padded_result(row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool,heading:&[u8],detail:Option<&[u8]>,padded_label:&[u8],(status,padded,gap):(&[u8],Option<u64>,Option<u64>)){
  if !(h-254..h-118).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let mut show=|off,text:&[u8]|fitted_label(row,42,h-off,300,text,large,ink);
  show(254,heading);
  if let Some(value)=detail{show(231,value);}
  show(208,padded_label);
  if let Some(value)=padded{let (digits,n)=decimal(value);show(185,&digits[..n]);}
  else{show(185,b"NOT AVAILABLE");}
  show(162,status);
  if let Some(value)=gap{let (digits,n)=decimal(value);show(139,&digits[..n]);}
  else{show(139,b"NO DEVICE READ");}
 }
 fn draw_limit_counts(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  if !(h-254..h-118).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let mut show=|off,text:&[u8]|fitted_label(row,42,h-off,300,text,large,ink);
  show(254,b"LIMIT UNIT COUNT");show(231,b"WHOLE UNITS ONLY");
  let Some((unit,si,iec))=self.limit_unit_counts()else{show(208,b"NOT AVAILABLE");show(162,b"ENTER CAPACITY FIRST");return;};
  for (offset,name,count) in [(208,unit.si_label(),si),(162,unit.label(),iec)]{
   show(offset,name);let (digits,n)=decimal(count);show(offset-23,&digits[..n]);
  }
 }
 fn draw_unit_counts(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  if !(h-254..h-118).contains(&row.y){return;}
  let Some((unit,si,iec))=self.unit_counts()else{return;};
  use super::dock_quick::fitted_label;
  let mut show=|x,off,width,text:&[u8]|fitted_label(row,x,h-off,width,text,large,ink);
  show(42,254,300,b"REQUIRED COUNT");
  for (offset,name,count) in [(208,unit.si_label(),si),(162,unit.label(),iec)]{
   show(42,offset,300,name);
   let (digits,n)=decimal(count);show(42,offset-23,300,&digits[..n]);
  }
  show(42,231,300,b"SAME BYTE INPUT");
 }
 fn draw_fit(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  if !(h-254..h-118).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let mut show=|off,text:&[u8]|fitted_label(row,42,h-off,300,text,large,ink);
  let (required,limit)=self.fit_inputs();
  for (offset,label,value) in [(254,b"REQUIRED BYTES".as_slice(),required),(208,b"LIMIT BYTES",limit)]{
   show(offset,label);
   if let Some(value)=value{let (digits,n)=decimal(value);show(offset-23,&digits[..n]);}
   else{show(offset-23,b"NOT AVAILABLE");}
  }
  let (status,amount)=self.fit_status();show(162,status);
  if let Some(amount)=amount{let (digits,n)=decimal(amount);show(139,&digits[..n]);}
  else{show(139,b"NO DISK ACCESS");}
 }
 fn draw_plan(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  let (Some((unit,si)),Some(bytes))=(self.plan,self.exact_bytes())else{return;};
  let (name,scale)=if si{(unit.si_label(),unit.si_bytes())}else{(unit.label(),unit.bytes())};
  Self::draw_rounded(row,h,ink,large,bytes,b"UNIT",name,Self::rounded(bytes,scale));
 }
 fn draw_block(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool){
  let (Some(size),Some(input))=(self.block,self.exact_bytes())else{return;};
  let block=BlockAllocation::new(input,size);
  let (digits,n)=decimal(block.size.bytes());
  Self::draw_rounded(row,h,ink,large,block.input,b"BLOCK B",&digits[..n],(block.count,block.padding,block.total));
 }
 fn draw_block_custom(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool,draft:BlockDraft){
  if !(h-254..h-209).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let mut show=|x,off,w,text:&[u8]|fitted_label(row,x,h-off,w,text,large,ink);
  show(42,254,132,b"BLOCK B");
  if draft.entered{let (digits,n)=decimal(u64::from(draft.value));show(174,254,168,&digits[..n]);}
  else{show(174,254,168,b"EMPTY");}
  show(42,230,144,b"1-1048576");
  let status: &[u8]=if draft.rejected{b"DEL OR CLR"}
   else if !draft.entered{b"ENTER SIZE"}
   else if draft.selected().is_none(){b"ZERO INVALID"}
   else if draft.selected()==self.block{b"UNCHANGED"}
   else{b"READY"};
  show(186,230,156,status);
 }
 fn draw_block_compare(self,row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool,metric:BlockMetric){
  if !(h-254..h-118).contains(&row.y){return;}
  let Some(input)=self.exact_bytes()else{return;};
  use super::dock_quick::fitted_label;
  let mut show=|x,off,width,text:&[u8]|fitted_label(row,x,h-off,width,text,large,ink);
  show(42,254,300,b"PRESET BLOCK BYTES");show(42,231,300,metric.label());
  for (i,size) in BlockSize::ALL.into_iter().enumerate(){
   let off=208-23*i as i32;
   let (label,n)=decimal(size.bytes());show(42,off,96,&label[..n]);
   if let Some(amount)=metric.value(BlockAllocation::new(input,size)){
    let (digits,n)=decimal(amount);show(138,off,204,&digits[..n]);
   }else{show(138,off,204,b"OUT OF RANGE");}
  }
 }
 fn draw_rounded(row:&mut SceneRow<'_>,h:i32,ink:u32,large:bool,bytes:u64,scale_label:&[u8],name:&[u8],(count,padding,total):(u64,u64,Option<u64>)){
  if !(h-254..h-118).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let mut show=|x,off,width,text:&[u8]|fitted_label(row,x,h-off,width,text,large,ink);
  show(42,254,300,b"INPUT BYTES");
  let (input,n)=decimal(bytes);show(42,231,300,&input[..n]);
  show(42,208,96,scale_label);show(138,208,204,name);
  for (off,label,value) in [(185,b"NEED".as_slice(),count),(162,b"PAD B",padding)]{
   let (digits,n)=decimal(value);show(42,off,96,label);show(138,off,204,&digits[..n]);
  }
  if let Some(total)=total{
   let (digits,n)=decimal(total);let mut text=[0;24];text[..4].copy_from_slice(b"TOT ");
   text[4..4+n].copy_from_slice(&digits[..n]);show(42,139,300,&text[..4+n]);
  }else{show(42,139,300,b"TOTAL OUT OF RANGE");}
 }
 fn parts_at(bytes:u64,scale:u64)->(u64,u64){(bytes/scale,bytes%scale)}
 fn parts(self)->Option<(u64,u64)>{(!self.reverse&&!self.invalid).then_some(Self::parts_at(self.value,self.scale()))}
 fn exact_bytes(self)->Option<u64>{if self.invalid{None}else if self.reverse{self.total()}else{Some(self.value)}}
 fn draw_overview(self,row:&mut SceneRow<'_>,h:i32,ink:u32){
  if !(h-254..h-80).contains(&row.y){return;}
  let Some(bytes)=self.exact_bytes()else{return;};
  let (value,n)=decimal(bytes);row.text(42,h-254,&value[..n],ink);
  row.text(42,h-235,b"REM BYTES",ink);
  for (i,unit) in [Unit::Kib,Unit::Mib,Unit::Gib,Unit::Tib].into_iter().enumerate(){
   let offset=214-35*i as i32;
   let (label,scale)=if self.decimal_overview{
    (unit.si_label(),unit.si_bytes())
   }else{(unit.label(),unit.bytes())};
   let (whole,remainder)=Self::parts_at(bytes,scale);
   row.text(42,h-offset,label,ink);
   let (v,n)=decimal(whole);row.text(102,h-offset,&v[..n],ink);
   row.text(42,h-offset+15,b"REM",ink);
   let (v,n)=decimal(remainder);row.text(102,h-offset+15,&v[..n],ink);
  }
 }

 fn draw_large_overview(self,row:&mut SceneRow<'_>,h:i32,ink:u32){
  if !(h-254..h-136).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let Some(bytes)=self.exact_bytes()else{return;};
  let unit=self.overview_unit;
  let (name,scale)=if self.decimal_overview{(unit.si_label(),unit.si_bytes())}else{(unit.label(),unit.bytes())};
  let (whole,remainder)=Self::parts_at(bytes,scale);
  let (value,n)=decimal(bytes);fitted_label(row,42,h-254,300,&value[..n],true,ink);
  fitted_label(row,42,h-230,96,b"UNIT",true,ink);
  fitted_label(row,138,h-230,204,name,true,ink);
  for (off,label,value) in [(207,b"SCALE".as_slice(),scale),(182,b"WHOLE",whole),(157,b"REM",remainder)]{
   fitted_label(row,42,h-off,96,label,true,ink);
   let (digits,count)=decimal(value);fitted_label(row,138,h-off,204,&digits[..count],true,ink);
  }
 }
 fn draw_large_primary(self,row:&mut SceneRow<'_>,h:i32,ink:u32){
  if !(h-266..h-202).contains(&row.y){return;}
  use super::dock_quick::fitted_label;
  let mut show=|x,off,width,text:&[u8]|fitted_label(row,x,h-off,width,text,true,ink);
  // Three complete 21-row lanes above the unchanged keypad. The widest
  // unsigned input or byte count occupies the full 20 digit lane; keep
  // the family switch separate from the remainder/error field.
  let (digits,n)=decimal(self.value);show(42,266,300,&digits[..n]);
  if self.reverse&&!self.invalid{
   if let Some(bytes)=self.total(){
    show(42,244,60,b"BYTES");let (digits,n)=decimal(bytes);show(102,244,240,&digits[..n]);
    show(42,223,182,b"EXACT");
   }else{show(42,244,300,b"OUT OF RANGE");show(42,223,182,b"UNIT OR DEL");}
  }else if let Some((whole,remainder))=self.parts(){
   show(42,244,60,if self.forward_decimal{self.unit.si_label()}else{self.unit.label()});
   let (digits,n)=decimal(whole);show(102,244,240,&digits[..n]);
   show(42,223,60,b"REM");let (digits,n)=decimal(remainder);show(102,223,144,&digits[..n]);
  }else{
   show(42,244,300,b"OUT OF RANGE");show(42,223,182,b"DEL OR CLR");
  }
 }
 fn total(self)->Option<u64>{if self.reverse&&!self.invalid{self.value.checked_mul(self.scale())}else{None}}
 pub(super) fn draw(self,row:&mut SceneRow<'_>,h:i32,ink:u32,history_copy:bool,calculator_available:bool,large:bool){
  if let Some(draft)=self.block_custom{row.text(162,h-281,b"CUSTOM BLOCK",ink);self.draw_block_custom(row,h,ink,large,draft);return;}
  if self.block_gap_review{row.text(162,h-281,b"COMPARE FIT",ink);self.draw_block_gap(row,h,ink,large);return;}
  if self.block_limit_review{row.text(162,h-281,b"BLOCK LIMIT",ink);self.draw_block_limit(row,h,ink,large);return;}
  if self.block_fit_review{row.text(162,h-281,b"BLOCK FIT",ink);self.draw_block_fit(row,h,ink,large);return;}
  if let Some(metric)=self.block_compare{row.text(162,h-281,b"BLOCK COMPARE",ink);self.draw_block_compare(row,h,ink,large,metric);return;}
  if self.block.is_some(){row.text(162,h-281,b"BLOCK PLAN",ink);self.draw_block(row,h,ink,large);return;}
  if self.padded_fit{row.text(222,h-281,b"PAD FIT",ink);self.draw_padded_fit(row,h,ink,large);return;}
  if self.limit_units{row.text(222,h-281,b"LIMIT UNITS",ink);self.draw_limit_counts(row,h,ink,large);return;}
  if self.compare_units{row.text(222,h-281,b"UNIT COUNTS",ink);self.draw_unit_counts(row,h,ink,large);return;}
  if self.fit_usage{row.text(222,h-281,b"USAGE",ink);self.draw_usage(row,h,ink,large);return;}
  if self.fit_review{row.text(222,h-281,b"FIT CHECK",ink);self.draw_fit(row,h,ink,large);return;}
  if self.plan.is_some(){row.text(162,h-281,b"ROUND UP",ink);self.draw_plan(row,h,ink,large);return;}
  if self.calculator_review{
   if !(h-254..h-121).contains(&row.y){return;}
   use super::dock_quick::fitted_label;
   fitted_label(row,42,h-254,300,b"CALCULATOR HANDOFF",large,ink);
   if let Some(bytes)=self.exact_bytes(){let (value,n)=decimal(bytes);fitted_label(row,42,h-226,300,&value[..n],large,ink);}
   fitted_label(row,42,h-198,300,b"EXACT BYTE COUNT",large,ink);
   fitted_label(row,42,h-170,300,self.transfer_status(calculator_available),large,ink);
   fitted_label(row,42,h-142,300,b"NO STORAGE ACCESS",large,ink);
   return;
  }
  if self.overview{
   if history_copy{row.text(162,h-281,b"COPY",ink);}
   row.text(222,h-281,if large{b"UNIT DETAIL".as_slice()}else if self.decimal_overview{b"SI UNITS".as_slice()}else{b"ALL UNITS"},ink);
   if large{self.draw_large_overview(row,h,ink);}else{self.draw_overview(row,h,ink);}
   return;
  }
  if self.reverse{let (unit,x)=if self.reverse_decimal{(self.unit.si_label(),198)}else{(self.unit.label(),210)};row.text(162,h-281,unit,ink);row.text(x,h-281,b"COUNT",ink);}
  else{row.text(162,h-281,b"BYTES",ink);}
  if history_copy{row.text(282,h-281,b"COPY",ink);}
  if large{self.draw_large_primary(row,h,ink);}
  else if (h-254..h-204).contains(&row.y){
  let (value,n)=decimal(self.value);row.text(42,h-254,&value[..n],ink);
  if self.reverse&&!self.invalid{
   if let Some(bytes)=self.total(){
    row.text(42,h-236,b"BYTES",ink);
    let (value,n)=decimal(bytes);row.text(102,h-236,&value[..n],ink);
    row.text(42,h-218,b"EXACT",ink);
   }else{row.text(42,h-236,b"OUT OF RANGE",ink);row.text(42,h-218,b"UNIT OR DEL",ink);}
  }else if let Some((whole,remainder))=self.parts(){
   row.text(42,h-236,if self.forward_decimal{self.unit.si_label()}else{self.unit.label()},ink);
   let (value,n)=decimal(whole);row.text(102,h-236,&value[..n],ink);
   row.text(42,h-218,b"REM",ink);
   let (value,n)=decimal(remainder);row.text(102,h-218,&value[..n],ink);
  }else{
   row.text(42,h-236,b"OUT OF RANGE",ink);row.text(42,h-218,b"DEL OR CLR",ink);
  }
  }
  row.text(42,h-76,if self.reverse{b"TO B".as_slice()}else{b"REM B"},ink);
  row.text(36,h-62,b"K M G T",ink);
 }
}
pub(super) fn decimal(mut value:u64)->([u8;20],usize){
 let mut out=[0;20];let mut start=20;
 loop{start-=1;out[start]=b'0'+(value%10) as u8;value/=10;if value==0{break;}}
 let n=20-start;out.copy_within(start..,0);(out,n)
}
const fn key(x:i16,bottom:i16,action:Key,label:&'static [u8])->LauncherChoice{
 ((x,bottom,76,28),LauncherAction::Capacity(action),label,label)
}
pub(super) const OVERVIEW_ENTRY:usize=17;
pub(super) const CHOICES:[LauncherChoice;19]=[
 key(32,200,Key::Digit(7),b"7"),key(112,200,Key::Digit(8),b"8"),key(192,200,Key::Digit(9),b"9"),key(272,200,Key::Unit(Unit::Kib),b"KIB"),
 key(32,169,Key::Digit(4),b"4"),key(112,169,Key::Digit(5),b"5"),key(192,169,Key::Digit(6),b"6"),key(272,169,Key::Unit(Unit::Mib),b"MIB"),
 key(32,138,Key::Digit(1),b"1"),key(112,138,Key::Digit(2),b"2"),key(192,138,Key::Digit(3),b"3"),key(272,138,Key::Unit(Unit::Gib),b"GIB"),
 key(32,107,Key::Digit(0),b"0"),key(112,107,Key::Delete,b"DEL"),key(192,107,Key::Clear,b"CLR"),key(272,107,Key::Unit(Unit::Tib),b"TIB"),
 key(192,76,Key::Swap,b"SWAP"),
 ((128,76,60,28),LauncherAction::Capacity(Key::Overview),b"ALL",b""),
 ((272,76,76,28),LauncherAction::Settings(SettingsPage::Home),b"BACK",b""),
];
// Both directions select the displayed family explicitly. Only reverse
// interprets a count; each family preference survives swapping registers.
const fn family_choices(si:bool,reverse:bool)->[LauncherChoice;20]{
 let mut choices=[CHOICES[0];20];
 let mut i=0;while i<CHOICES.len(){choices[i]=CHOICES[i];i+=1;}
 if si{
  choices[3]=key(272,200,Key::Unit(Unit::Kib),b"KB");
  choices[7]=key(272,169,Key::Unit(Unit::Mib),b"MB");
  choices[11]=key(272,138,Key::Unit(Unit::Gib),b"GB");
  choices[15]=key(272,107,Key::Unit(Unit::Tib),b"TB");
 }
 // Keep the full 20-digit result unobstructed and leave the keypad lane
 // untouched. Forward remainder is at most 12 digits (x102..246); the control begins at x250.
 choices[19]=((if reverse{230}else{250},222,if reverse{118}else{98},22),LauncherAction::Capacity(Key::Family),if reverse{if si{b"SET IEC"}else{b"SET SI"}}else if si{b"TO IEC"}else{b"TO SI"},b"");
 choices
}
const REVERSE_IEC:[LauncherChoice;20]=family_choices(false,true);
const REVERSE_SI:[LauncherChoice;20]=family_choices(true,true);
const FORWARD_IEC:[LauncherChoice;20]=family_choices(false,false);
const FORWARD_SI:[LauncherChoice;20]=family_choices(true,false);
const OVERVIEW_BACK:LauncherChoice=((272,76,76,28),LauncherAction::Capacity(Key::BackOverview),b"BACK",b"");
const fn decimal_toggle(label:&'static [u8])->LauncherChoice{
 ((32,76,232,28),LauncherAction::Capacity(Key::ToggleDecimal),label,b"")
}
const CALCULATOR_REVIEW:LauncherChoice=((250,240,98,22),LauncherAction::Capacity(Key::CalculatorReview),b"CALC",b"");
const PLANNING:LauncherChoice=((162,240,84,22),LauncherAction::Capacity(Key::PlanOpen),b"PLAN",b"");
const OVERVIEW_CHOICES:[LauncherChoice;4]=[OVERVIEW_BACK,decimal_toggle(b"DECIMAL KB TO TB"),CALCULATOR_REVIEW,PLANNING];
const OVERVIEW_DECIMAL:[LauncherChoice;4]=[OVERVIEW_BACK,decimal_toggle(b"BINARY KIB TO TIB"),CALCULATOR_REVIEW,PLANNING];
const CALCULATOR_CHOICES:[LauncherChoice;2]=[
 ((32,76,153,28),LauncherAction::Capacity(Key::CalculatorCancel),b"CANCEL",b""),
 ((195,76,153,28),LauncherAction::Capacity(Key::CalculatorLoad),b"LOAD BYTES",b""),
];
const fn transfer(label:&'static [u8])->[LauncherChoice;4]{
 [OVERVIEW_BACK,((32,76,232,28),LauncherAction::Capacity(Key::UseBytes),label,b""),CALCULATOR_REVIEW,PLANNING]
}
const OVERVIEW_USE:[LauncherChoice;4]=transfer(b"USE BYTES");
const OVERVIEW_BUSY:[LauncherChoice;4]=transfer(b"BYTE INPUT BUSY");
const OVERVIEW_EMPTY:[LauncherChoice;4]=transfer(b"ENTER COUNT FIRST");
const fn large_overview(source:[LauncherChoice;4])->[LauncherChoice;6]{
 [source[0],source[1],((195,103,153,24),LauncherAction::Capacity(Key::CalculatorReview),b"CALCULATOR",b""),
  ((32,130,153,24),LauncherAction::Capacity(Key::OverviewPrevious),b"PREVIOUS",b""),
  ((195,130,153,24),LauncherAction::Capacity(Key::OverviewNext),b"NEXT",b""),
  ((32,103,153,24),LauncherAction::Capacity(Key::PlanOpen),b"PLAN",b"")]
}
const OVERVIEW_CHOICES_LARGE:[LauncherChoice;6]=large_overview(OVERVIEW_CHOICES);
const OVERVIEW_DECIMAL_LARGE:[LauncherChoice;6]=large_overview(OVERVIEW_DECIMAL);
const OVERVIEW_USE_LARGE:[LauncherChoice;6]=large_overview(OVERVIEW_USE);
const OVERVIEW_BUSY_LARGE:[LauncherChoice;6]=large_overview(OVERVIEW_BUSY);
const OVERVIEW_EMPTY_LARGE:[LauncherChoice;6]=large_overview(OVERVIEW_EMPTY);
const fn plan_choices(family:&'static [u8])->[LauncherChoice;6]{
 [((32,112,153,28),LauncherAction::Capacity(Key::PlanStep(true)),b"PREVIOUS",b""),
  ((195,112,153,28),LauncherAction::Capacity(Key::PlanStep(false)),b"NEXT",b""),
  ((32,76,104,28),LauncherAction::Capacity(Key::PlanFamily),family,b""),
  ((210,76,138,28),LauncherAction::Capacity(Key::PlanClose),b"BACK",b""),
  ((140,76,65,28),LauncherAction::Capacity(Key::FitReview),b"FIT",b""),
  ((262,289,86,22),LauncherAction::Capacity(Key::BlockOpen),b"BLOCK",b"")]
}
const PLAN_IEC:[LauncherChoice;6]=plan_choices(b"TO SI");
const PLAN_SI:[LauncherChoice;6]=plan_choices(b"TO IEC");
const fn block_pick(index:usize,size:BlockSize)->LauncherChoice{
 ((32+index as i16*80,112,76,28),LauncherAction::Capacity(Key::BlockPick(size)),size.label(),b"")
}
const BLOCK_CHOICES:[LauncherChoice;8]=[
 ((252,76,96,28),LauncherAction::Capacity(Key::BlockClose),b"BACK",b""),
 block_pick(0,BlockSize::B512),block_pick(1,BlockSize::K4),block_pick(2,BlockSize::K8),block_pick(3,BlockSize::K64),
 ((32,76,112,28),LauncherAction::Capacity(Key::BlockCompare),b"COMPARE",b""),
 ((286,289,62,22),LauncherAction::Capacity(Key::BlockFit),b"FIT",b""),
 ((150,76,96,28),LauncherAction::Capacity(Key::BlockCustomOpen),b"CUSTOM",b"")
];
const BLOCK_CUSTOM_CHOICES:[LauncherChoice;14]=[
 ((32,76,153,28),LauncherAction::Capacity(Key::BlockCustomCancel),b"CANCEL",b""),
 ((195,76,153,28),LauncherAction::Capacity(Key::BlockCustomApply),b"APPLY",b""),
 key(32,200,Key::Digit(7),b"7"),key(112,200,Key::Digit(8),b"8"),key(192,200,Key::Digit(9),b"9"),key(272,200,Key::Delete,b"DEL"),
 key(32,169,Key::Digit(4),b"4"),key(112,169,Key::Digit(5),b"5"),key(192,169,Key::Digit(6),b"6"),key(272,169,Key::Clear,b"CLR"),
 key(32,138,Key::Digit(1),b"1"),key(112,138,Key::Digit(2),b"2"),key(192,138,Key::Digit(3),b"3"),
 key(112,107,Key::Digit(0),b"0")
];
const BLOCK_FIT_CHOICES:[LauncherChoice;2]=[
 ((32,76,153,28),LauncherAction::Capacity(Key::BlockFitBack),b"BACK",b""),
 ((195,76,153,28),LauncherAction::Capacity(Key::BlockLimitOpen),b"COUNTS",b"")
];
const BLOCK_LIMIT_CHOICES:[LauncherChoice;2]=[
 ((32,76,153,28),LauncherAction::Capacity(Key::BlockLimitBack),b"BACK TO FIT",b""),
 ((195,76,153,28),LauncherAction::Capacity(Key::BlockGapOpen),b"COMPARE FIT",b"")
];
const BLOCK_GAP_CHOICES:[LauncherChoice;1]=[
 ((32,76,316,28),LauncherAction::Capacity(Key::BlockGapBack),b"BACK TO COUNTS",b"")
];
const BLOCK_COMPARE_CHOICES:[LauncherChoice;4]=[
 ((272,76,76,28),LauncherAction::Capacity(Key::BlockCompareBack),b"BACK",b""),
 ((32,76,76,28),LauncherAction::Capacity(Key::BlockMetric(BlockMetric::Count)),b"COUNT",b""),
 ((112,76,76,28),LauncherAction::Capacity(Key::BlockMetric(BlockMetric::Padding)),b"PAD",b""),
 ((192,76,76,28),LauncherAction::Capacity(Key::BlockMetric(BlockMetric::Total)),b"TOTAL",b""),
];
const FIT_CHOICES:[LauncherChoice;4]=[
 ((195,76,153,28),LauncherAction::Capacity(Key::FitBack),b"BACK TO PLAN",b""),
 ((32,76,153,28),LauncherAction::Capacity(Key::CompareUnits),b"UNIT COUNTS",b""),
 ((32,108,153,28),LauncherAction::Capacity(Key::FitUsage),b"USAGE",b""),
 ((195,108,153,28),LauncherAction::Capacity(Key::FitLimitUnits),b"LIMIT UNITS",b""),
];
const LIMIT_CHOICES:[LauncherChoice;2]=[
 ((32,76,153,28),LauncherAction::Capacity(Key::LimitBack),b"BACK TO FIT",b""),
 ((195,76,153,28),LauncherAction::Capacity(Key::PaddedFit),b"PAD FIT",b""),
];
const PADDED_CHOICES:[LauncherChoice;1]=[((32,76,316,28),LauncherAction::Capacity(Key::PaddedBack),b"BACK TO LIMIT",b"")];
const USAGE_CHOICES:[LauncherChoice;1]=[((32,76,316,28),LauncherAction::Capacity(Key::UsageBack),b"BACK TO FIT",b"")];
const COMPARE_CHOICES:[LauncherChoice;1]=[((32,76,316,28),LauncherAction::Capacity(Key::CompareBack),b"BACK TO FIT",b"")];


#[cfg(test)]
mod tests{
 use super::*;
 fn digits(c:&mut Capacity,s:&[u8]){for &b in s{c.apply(Key::Digit(b-b'0'));}}
 #[test]fn hypothetical_block_sizes_reuse_checked_rounding_across_full_u64_boundaries(){
  for size in BlockSize::ALL{
   let scale=u128::from(size.bytes());
   for input in [0,1,size.bytes()-1,size.bytes(),size.bytes()+1,1025,4097,u64::MAX-size.bytes(),u64::MAX-1,u64::MAX]{
    let actual=BlockAllocation::new(input,size);
    let count=u128::from(input).div_ceil(scale);
    let padded=count*scale;
    assert_eq!(actual.size,size);assert_eq!(actual.input,input);
    assert_eq!(actual.count,u64::try_from(count).unwrap());
    assert_eq!(actual.padding,u64::try_from(padded-u128::from(input)).unwrap());
    assert_eq!(actual.total,u64::try_from(padded).ok());
   }
  }
  assert_eq!(BlockAllocation::new(1025,BlockSize::B512),BlockAllocation{size:BlockSize::B512,input:1025,count:3,padding:511,total:Some(1536)});
  assert_eq!(BlockAllocation::new(1025,BlockSize::K4).padding,3071);
  assert_eq!(BlockAllocation::new(u64::MAX,BlockSize::K64).total,None);
 }
 #[test]fn block_planning_preserves_both_input_registers_and_returns_to_original_plan(){
  for reverse in [false,true]{
   let mut c=Capacity::seeded(1025);c.apply(Key::Unit(Unit::Kib));c.apply(Key::Swap);
   digits(&mut c,b"7");c.apply(Key::Unit(Unit::Mib));c.apply(Key::Family);
   if !reverse{c.apply(Key::Swap);}
   assert!(!c.enabled(Key::BlockOpen));c.apply(Key::Overview);c.apply(Key::PlanOpen);
   c.apply(Key::PlanStep(false));c.apply(Key::PlanFamily);
   let original=c;
   let input=c.exact_bytes().unwrap();
   c.apply(Key::BlockOpen);assert_eq!(c.block,Some(BlockSize::B512));
   assert_eq!(c.choices(false).len(),8);
   assert_eq!(c.choices(true).len(),8);
   for size in BlockSize::ALL{
    c.apply(Key::BlockPick(size));assert_eq!(c.block,Some(size));
    for key in [Key::Digit(9),Key::Clear,Key::Swap,Key::PlanClose,Key::FitReview,Key::CalculatorLoad,Key::UseBytes]{
     let local=c;c.apply(key);assert_eq!(c,local);
    }
    assert_eq!(c.exact_bytes(),Some(input));
   }
   c.apply(Key::BlockClose);assert_eq!(c,original);
  }
  let mut empty=Capacity::new();
  empty.apply(Key::Overview);empty.apply(Key::PlanOpen);
  assert!(!empty.enabled(Key::BlockOpen));
  let mut zero=Capacity::seeded(0);zero.apply(Key::Overview);zero.apply(Key::PlanOpen);
  zero.apply(Key::BlockOpen);assert_eq!(zero.exact_bytes(),Some(0));
 }
 #[test]fn block_comparison_reports_exact_count_padding_and_overflow_per_preset_without_mutating_inputs(){
  let mut c=Capacity::seeded(u64::MAX);c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::BlockOpen);
  c.apply(Key::BlockPick(BlockSize::K8));let original=c;
  c.apply(Key::BlockCompare);assert_eq!(c.block_metric(),Some(BlockMetric::Count));
  for metric in [BlockMetric::Count,BlockMetric::Padding,BlockMetric::Total]{
   c.apply(Key::BlockMetric(metric));assert_eq!(c.block_metric(),Some(metric));
   for size in BlockSize::ALL{
    let allocation=BlockAllocation::new(c.exact_bytes().unwrap(),size);
    let expected=match metric{BlockMetric::Count=>Some(u64::MAX/size.bytes()+1),BlockMetric::Padding=>Some(1),BlockMetric::Total=>None};
    assert_eq!(metric.value(allocation),expected);
   }
   for key in [Key::BlockPick(BlockSize::K64),Key::BlockClose,Key::PlanClose,Key::FitReview,Key::Clear,Key::Swap,Key::Digit(1)]{
    let prior=c;c.apply(key);assert_eq!(c,prior);
   }
  }
  c.apply(Key::BlockCompareBack);assert_eq!(c,original);
  c.apply(Key::BlockClose);assert!(c.plan.is_some());
 }
 #[test]fn hypothetical_block_limit_reuses_checked_fit_across_forward_reverse_registers(){
  for reverse in [false,true]{
   let mut c=Capacity::seeded(1025);c.apply(Key::Swap);
   digits(&mut c,b"2");c.apply(Key::Unit(Unit::Kib));c.apply(Key::Family);
   if !reverse{c.apply(Key::Swap);}
   c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::BlockOpen);
   let original=c;
   assert_eq!(c.fit_inputs(),(Some(1025),Some(2000)));
   assert_eq!(c.block_fit(),(b"PADDED SPARE".as_slice(),Some(1536),Some(464)));
   c.apply(Key::BlockPick(BlockSize::K4));
   assert_eq!(c.block_fit(),(b"PADDED SHORTFALL".as_slice(),Some(4096),Some(2096)));
   c.apply(Key::BlockPick(BlockSize::B512));assert_eq!(c,original);
  }
  let mut no_limit=Capacity::seeded(1025);no_limit.apply(Key::Overview);no_limit.apply(Key::PlanOpen);no_limit.apply(Key::BlockOpen);
  assert_eq!(no_limit.block_fit(),(b"CHECK COUNT INPUT".as_slice(),Some(1536),None));
  let mut no_payload=Capacity::new();no_payload.apply(Key::Swap);digits(&mut no_payload,b"1");
  no_payload.apply(Key::Overview);no_payload.apply(Key::PlanOpen);no_payload.apply(Key::BlockOpen);
  assert_eq!(no_payload.block_fit(),(b"CHECK BYTE INPUT".as_slice(),None,None));
  let mut full=Capacity::seeded(u64::MAX);full.apply(Key::Overview);full.apply(Key::PlanOpen);full.apply(Key::BlockOpen);
  assert_eq!(full.block_fit(),(b"TOTAL OUT OF RANGE".as_slice(),None,None));
 }
 #[test]fn block_fit_review_is_read_only_and_returns_to_the_exact_previous_block(){
  let mut c=Capacity::seeded(1025);c.apply(Key::Swap);digits(&mut c,b"2");c.apply(Key::Unit(Unit::Kib));c.apply(Key::Family);c.apply(Key::Swap);
  c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::BlockOpen);c.apply(Key::BlockPick(BlockSize::K4));
  let prior=c;c.apply(Key::BlockFit);let review=c;
  assert!(c.block_fit_review);assert_eq!(c.choices(false).len(),2);
  assert_eq!(c.block_fit(),(b"PADDED SHORTFALL".as_slice(),Some(4096),Some(2096)));
  for key in [Key::Digit(9),Key::Delete,Key::Clear,Key::Swap,Key::BlockPick(BlockSize::B512),Key::BlockCompare,Key::BlockClose,Key::PlanClose,Key::FitReview,Key::UseBytes,Key::CalculatorLoad]{
   c.apply(key);assert_eq!(c,review);
  }
  c.apply(Key::BlockFitBack);assert_eq!(c,prior);
 }
 #[test]fn custom_block_draft_keeps_prefix_recovery_and_rejects_zero_or_out_of_range(){
  for preset in BlockSize::ALL{
   assert_eq!(BlockSize::from_bytes(preset.bytes() as u32),Some(preset));
   let mut draft=BlockDraft::seeded(preset);assert_eq!(draft.selected(),Some(preset));
   draft.clear();assert_eq!(draft.selected(),None);
   draft.digit(0);assert!(draft.entered);assert_eq!(draft.selected(),None);
  }
  for size in [1u32,3,1000,8193,BlockDraft::MAX]{
   let mut draft=BlockDraft::seeded(BlockSize::B512);draft.clear();
   for &digit in size.to_string().as_bytes(){draft.digit(digit-b'0');}
   let selected=draft.selected().unwrap();assert_eq!(selected.bytes(),u64::from(size));
   for payload in [0u64,1,u64::from(size)-1,u64::from(size),u64::from(size)+1,u64::MAX]{
    let allocation=BlockAllocation::new(payload,selected);let scale=u128::from(size);
    let padded=u128::from(payload).div_ceil(scale)*scale;
    assert_eq!(allocation.total,u64::try_from(padded).ok());
    assert_eq!(allocation.padding,u64::try_from(padded-u128::from(payload)).unwrap());
   }
  }
  assert_eq!(BlockSize::from_bytes(0),None);assert_eq!(BlockSize::from_bytes(BlockDraft::MAX+1),None);
  let mut draft=BlockDraft::seeded(BlockSize::K4);draft.clear();
  for &digit in b"1048577"{draft.digit(digit-b'0');}
  assert!(draft.rejected);assert_eq!(draft.value,104857);assert_eq!(draft.selected(),None);
  let rejected=draft;draft.digit(6);assert_eq!(draft,rejected);
  draft.delete();assert_eq!(draft.value,104857);assert!(!draft.rejected);
  draft.digit(6);assert_eq!(draft.selected().unwrap().bytes(),1048576);
  draft.digit(0);assert!(draft.rejected);assert_eq!(draft.selected(),None);
  draft.clear();assert_eq!(draft.selected(),None);
 }
 #[test]fn custom_block_review_edits_only_its_temporary_register_and_preserves_prior_plan_on_cancel(){
  let mut c=Capacity::seeded(1025);c.apply(Key::Swap);digits(&mut c,b"7");c.apply(Key::Unit(Unit::Kib));c.apply(Key::Swap);
  c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::BlockOpen);c.apply(Key::BlockPick(BlockSize::K4));
  let original=c;c.apply(Key::BlockCustomOpen);assert!(!c.enabled(Key::BlockCustomApply));
  c.apply(Key::Clear);digits(&mut c,b"1048577");
  assert_eq!(c.block_custom.unwrap().value,104857);assert!(!c.enabled(Key::BlockCustomApply));
  for key in [Key::Swap,Key::PlanClose,Key::BlockClose,Key::BlockCompare,Key::FitReview,Key::UseBytes,Key::CalculatorLoad]{
   let before=c;c.apply(key);assert_eq!(c,before);
  }
  c.apply(Key::BlockCustomCancel);assert_eq!(c,original);
  c.apply(Key::BlockCustomOpen);c.apply(Key::Clear);digits(&mut c,b"1000");
  assert!(c.enabled(Key::BlockCustomApply));c.apply(Key::BlockCustomApply);
  assert_eq!(c.block.unwrap().bytes(),1000);assert!(c.block_custom.is_none());
  assert_eq!(c.exact_bytes(),Some(1025));assert_eq!(c.other,original.other);
  let custom=c;c.apply(Key::BlockCompare);assert_eq!(c.block_metric(),Some(BlockMetric::Count));c.apply(Key::BlockCompareBack);assert_eq!(c,custom);
  c.apply(Key::BlockCustomOpen);assert!(!c.enabled(Key::BlockCustomApply));c.apply(Key::BlockCustomCancel);assert_eq!(c,custom);
  c.apply(Key::BlockCustomOpen);c.apply(Key::Clear);digits(&mut c,b"4096");c.apply(Key::BlockCustomApply);
  assert_eq!(c,original);
 }
 #[test]fn block_gap_compares_independent_payload_and_limit_for_every_preset(){
  for size in BlockSize::ALL{
   let scale=u128::from(size.bytes());
   for payload in [None,Some(0),Some(1025),Some(65536),Some(u64::MAX)]{
    for limit in [None,Some(0),Some(1536),Some(4096),Some(u64::MAX)]{
     let expected=match payload{
      None=>BlockGap::MissingPayload,
      Some(payload)=>{
       let total=u128::from(payload).div_ceil(scale)*scale;
       if total>u128::from(u64::MAX){BlockGap::Overflow}
       else{match limit{
        None=>BlockGap::MissingLimit,
        Some(limit) if u128::from(limit)<total=>BlockGap::Short((total-u128::from(limit)) as u64),
        Some(limit)=>BlockGap::Spare((u128::from(limit)-total) as u64),
       }}
      }
     };
     assert_eq!(BlockGap::new(payload,limit,size),expected);
    }
   }
  }
 }
 #[test]fn block_limit_counts_keep_partial_limit_separate_and_remain_exact_on_padded_overflow(){
  for size in BlockSize::ALL.into_iter().chain([BlockSize::from_bytes(3).unwrap(),BlockSize::from_bytes(1000).unwrap(),BlockSize::from_bytes(1).unwrap()]){
   let scale=u128::from(size.bytes());
   for required in [None,Some(0),Some(1025),Some(u64::MAX)]{
    for limit in [None,Some(0),Some(2000),Some(u64::MAX)]{
     let report=BlockLimit::new(size,required,limit);
     assert_eq!(report.required,required.map(|value|u64::try_from(u128::from(value).div_ceil(scale)).unwrap()));
     assert_eq!(report.available,limit.map(|value|value/size.bytes()));
     assert_eq!(report.remainder,limit.map(|value|value%size.bytes()));
    }
   }
  }
  let mut c=Capacity::seeded(1025);c.apply(Key::Swap);digits(&mut c,b"2");c.apply(Key::Unit(Unit::Kib));c.apply(Key::Family);c.apply(Key::Swap);
  c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::BlockOpen);c.apply(Key::BlockPick(BlockSize::K4));
  assert_eq!(c.block_limit(),Some(BlockLimit{required:Some(1),available:Some(0),remainder:Some(2000)}));
  let mut full=Capacity::seeded(u64::MAX);full.apply(Key::Overview);full.apply(Key::PlanOpen);full.apply(Key::BlockOpen);
  assert_eq!(full.block_fit(),(b"TOTAL OUT OF RANGE".as_slice(),None,None));
  assert_eq!(full.block_limit(),Some(BlockLimit{required:Some(36028797018963968),available:None,remainder:None}));
 }
 #[test]fn block_limit_review_is_inert_and_restores_exact_fit_and_previous_block(){
  let mut c=Capacity::seeded(1025);c.apply(Key::Swap);digits(&mut c,b"2");c.apply(Key::Unit(Unit::Kib));c.apply(Key::Family);c.apply(Key::Swap);
  c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::BlockOpen);c.apply(Key::BlockPick(BlockSize::K4));
  let block=c;c.apply(Key::BlockFit);let fit=c;c.apply(Key::BlockLimitOpen);let view=c;
  assert!(c.block_limit_review);assert_eq!(c.choices(false).len(),2);
  assert_eq!(c.block_limit(),Some(BlockLimit{required:Some(1),available:Some(0),remainder:Some(2000)}));
  for key in [Key::Digit(9),Key::Swap,Key::Clear,Key::BlockFitBack,Key::BlockClose,Key::BlockPick(BlockSize::B512),Key::BlockCustomOpen,Key::BlockCompare]{
   c.apply(key);assert_eq!(c,view);
  }
  c.apply(Key::BlockLimitBack);assert_eq!(c,fit);
  c.apply(Key::BlockFitBack);assert_eq!(c,block);
 }
 #[test]fn gap_review_preserves_both_inputs_and_the_custom_selection_on_every_return(){
  let mut c=Capacity::seeded(1025);c.apply(Key::Swap);digits(&mut c,b"2");c.apply(Key::Unit(Unit::Kib));c.apply(Key::Family);c.apply(Key::Swap);
  c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::BlockOpen);
  c.apply(Key::BlockPick(BlockSize::from_bytes(1000).unwrap()));
  c.apply(Key::BlockFit);c.apply(Key::BlockLimitOpen);let before=c;
  c.apply(Key::BlockGapOpen);let opened=c;
  assert!(c.block_gap_review);assert_eq!(c.choices(false).len(),1);assert!(c.enabled(Key::BlockGapBack));
  assert_eq!(BlockSize::ALL.map(|size|BlockGap::new(c.fit_inputs().0,c.fit_inputs().1,size)),
             [BlockGap::Spare(464),BlockGap::Short(2096),BlockGap::Short(6192),BlockGap::Short(63536)]);
  for key in [Key::Digit(9),Key::Clear,Key::Swap,Key::BlockLimitBack,Key::BlockFitBack,Key::BlockGapOpen,Key::BlockPick(BlockSize::K4),Key::BlockCustomOpen]{
   c.apply(key);assert_eq!(c,opened);
  }
  c.apply(Key::BlockGapBack);assert_eq!(c,before);
 }
 #[test]fn padded_fit_distinguishes_payload_fit_from_allocated_capacity_without_overflow(){
  let mut c=Capacity::seeded(2_000_000_000);
  c.apply(Key::Swap);c.apply(Key::Digit(2));c.apply(Key::Family);c.apply(Key::Swap);
  c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::FitReview);
  assert_eq!(c.fit_status(),(b"SPARE BYTES".as_slice(),Some(0)));
  assert_eq!(c.padded_fit(),(b"PADDED SHORTFALL".as_slice(),Some(2_147_483_648),Some(147_483_648)));
  c.apply(Key::FitLimitUnits);let old=c;c.apply(Key::PaddedFit);
  c.apply(Key::Digit(9));c.apply(Key::Swap);c.apply(Key::PaddedBack);assert_eq!(c,old);
  c.apply(Key::LimitBack);c.apply(Key::FitBack);c.apply(Key::PlanFamily);c.apply(Key::FitReview);
  assert_eq!(c.padded_fit(),(b"PADDED SPARE".as_slice(),Some(2_000_000_000),Some(0)));
  let mut c=Capacity::seeded(u64::MAX);c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::FitReview);
  assert_eq!(c.padded_fit(),(b"TOTAL OUT OF RANGE".as_slice(),None,None));
 }
 #[test]fn maximum_whole_units_derive_from_exact_limit_and_keep_required_bytes(){
  let mut c=Capacity::seeded(1025);c.apply(Key::Unit(Unit::Kib));c.apply(Key::Overview);c.apply(Key::PlanOpen);
  c.apply(Key::FitReview);assert_eq!(c.limit_unit_counts(),None);
  c.apply(Key::FitBack);c.apply(Key::PlanClose);c.apply(Key::BackOverview);
  c.apply(Key::Swap);c.apply(Key::Unit(Unit::Gib));c.apply(Key::Digit(2));c.apply(Key::Family);
  c.apply(Key::Swap);c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::FitReview);
  let before=c;assert_eq!(c.limit_unit_counts(),Some((Unit::Kib,2000000,1953125)));
  c.apply(Key::FitLimitUnits);c.apply(Key::Digit(9));c.apply(Key::Swap);
  assert_eq!(c.fit_inputs(),before.fit_inputs());c.apply(Key::LimitBack);assert_eq!(c,before);
 }
 #[test]fn used_percent_is_exact_and_never_overflows_or_implies_device_access(){
  for limit in [1,2,3,99,100,101,1024,1<<40,u64::MAX]{
   for required in [0,1,limit/3,limit/2,limit.saturating_sub(1),limit,u64::MAX]{
    let expected=if required<=limit{Some((u128::from(required)*100/u128::from(limit)) as u8)}else{None};
    assert_eq!(Capacity::used_percent(required,limit),expected);
   }
  }
  assert_eq!(Capacity::used_percent(0,0),None);
  for limit in 1..=256{
   for required in 0..=limit{
    assert_eq!(Capacity::used_percent(required,limit),Some((required*100/limit) as u8));
   }
  }
  let mut seed=0x6a09e667f3bcc909u64;
  for _ in 0..20_000{
   seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);
   let limit=seed.max(1);
   seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);
   let required=seed%limit;
   assert_eq!(Capacity::used_percent(required,limit),Some((u128::from(required)*100/u128::from(limit)) as u8));
  }
 }
 #[test]fn comparison_ceiling_counts_use_same_exact_input_and_keep_both_families(){
  for bytes in [0,999,1000,1001,1024,1025,1<<40,u64::MAX]{
   for unit in [Unit::Kib,Unit::Mib,Unit::Gib,Unit::Tib]{
    let mut c=Capacity::seeded(bytes);c.apply(Key::Unit(unit));c.apply(Key::Overview);c.apply(Key::PlanOpen);c.apply(Key::FitReview);
    let original=c;c.apply(Key::CompareUnits);
    let (selected,si,iec)=c.unit_counts().unwrap();assert_eq!(selected,unit);
    let ceil=|scale:u64|((u128::from(bytes)+u128::from(scale)-1)/u128::from(scale)) as u64;
    assert_eq!((si,iec),(ceil(unit.si_bytes()),ceil(unit.bytes())));
    for key in [Key::Digit(2),Key::Swap,Key::Family,Key::PlanClose,Key::FitBack]{c.apply(key);}
    assert_eq!(c.unit_counts(),Some((unit,si,iec)));c.apply(Key::CompareBack);assert_eq!(c,original);
   }
  }
 }
 #[test]fn fit_review_uses_exact_independent_registers_not_planned_rounding(){
  let mut c=Capacity::seeded(1025);c.apply(Key::Overview);c.apply(Key::PlanOpen);
  let before=c;c.apply(Key::FitReview);
  assert_eq!(c.fit_inputs(),(Some(1025),None));
  assert_eq!(c.fit_status(),(b"CHECK COUNT INPUT".as_slice(),None));
  for key in [Key::Digit(9),Key::Clear,Key::Swap,Key::PlanFamily,Key::PlanClose,Key::CalculatorReview]{c.apply(key);}
  c.apply(Key::FitBack);assert_eq!(c,before);
  c.apply(Key::PlanClose);c.apply(Key::BackOverview);c.apply(Key::Swap);c.apply(Key::Unit(Unit::Kib));c.apply(Key::Digit(1));
  assert_eq!(c.fit_status(),(b"SHORTFALL B".as_slice(),Some(1)));
  c.apply(Key::Family);assert_eq!(c.fit_status(),(b"SHORTFALL B".as_slice(),Some(25)));
  c.apply(Key::Clear);c.apply(Key::Digit(2));assert_eq!(c.fit_status(),(b"SPARE BYTES".as_slice(),Some(975)));
  let fit=c.fit_inputs();c.apply(Key::Swap);assert_eq!(c.fit_inputs(),fit);
  c.apply(Key::Swap);c.apply(Key::Clear);digits(&mut c,b"18446744073709551615");
  assert_eq!(c.fit_inputs(),(Some(1025),None)); // checked multiplication
  c.apply(Key::Swap);c.apply(Key::Clear);c.apply(Key::Digit(0));
  c.apply(Key::Swap);c.apply(Key::Clear);c.apply(Key::Digit(0));
  assert_eq!(c.fit_status(),(b"SPARE BYTES".as_slice(),Some(0)));
  c.apply(Key::Swap);c.apply(Key::Clear);assert_eq!(c.fit_status(),(b"CHECK BYTE INPUT".as_slice(),None));
 }
 #[test]fn rounding_counts_and_padding_never_wrap_full_width_input(){
  for scale in [1000,1024,1_000_000,1<<20,1_000_000_000,1<<30,1_000_000_000_000,1<<40]{
   assert_eq!(Capacity::rounded(0,scale),(0,0,Some(0)));
   assert_eq!(Capacity::rounded(scale,scale),(1,0,Some(scale)));
   assert_eq!(Capacity::rounded(scale+1,scale),(2,scale-1,Some(scale*2)));
   let n=u64::MAX/scale;let total=n*scale;
   assert_eq!(Capacity::rounded(total,scale),(n,0,Some(total)));
   assert_eq!(Capacity::rounded(total+1,scale),(n+1,scale-1,None));
   assert_eq!(Capacity::rounded(u64::MAX,scale),(n+1,scale-u64::MAX%scale,None));
  }
  let mut c=Capacity::new();c.apply(Key::Overview);assert!(!c.enabled(Key::PlanOpen));c.apply(Key::BackOverview);
  c.apply(Key::Digit(0));c.apply(Key::Overview);assert!(c.enabled(Key::PlanOpen));
  let original=c;c.apply(Key::PlanOpen);c.apply(Key::PlanStep(true));c.apply(Key::PlanFamily);
  c.apply(Key::Digit(9));c.apply(Key::Swap);c.apply(Key::UseBytes);c.apply(Key::CalculatorReview);
  assert_eq!(c.exact_bytes(),Some(0));assert!(c.plan.is_some());
  c.apply(Key::PlanClose);assert_eq!(c,original);
 }
 #[test]fn block_planner_actual_native_focus_and_pixels_preserve_prior_plan_at_both_sizes(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra,font};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
    wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
    for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
     for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
    }
    wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&100u16.to_le_bytes());
    let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Capacity);
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
    let verify=|m:&mut Manager,enlarged:bool,fields:&[(usize,u16,usize,&[u8])]|{
     let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
     for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
      m.access=access;
      for &(x,off,span,label) in fields{
       let scale=if enlarged&&label.len()*18<=span{3}else{2};let pitch=if label.len()*6*scale<=span{scale*6}else{5*scale+1};
       for dy in 0..if enlarged{21}else{14}{
        let mut row=vec![0;usize::from(width)];m.render_row(height-off+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
        for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if enlarged{3}else{2}]&(1<<(4-bit/scale))!=0;
         assert_eq!(row[x+dx]==ink,lit,"block {width} {label:?} {dx},{dy}");}
       }
      }
     }
    };
    m.capacity=Capacity::seeded(1025);m.capacity.apply(Key::Unit(Unit::Kib));m.capacity.apply(Key::Swap);
    m.capacity.apply(Key::Digit(7));m.capacity.apply(Key::Family);m.capacity.apply(Key::Swap);m.capacity.apply(Key::Overview);
    let before=m.capacity;
    if large{click(&mut m,100,height-92);}else{click(&mut m,200,height-229);}
    let plan=m.capacity;assert!(plan.plan.is_some());
    verify(&mut m,false,&[(162,281,96,b"ROUND UP"),(272,285,66,b"BLOCK")]);
    click(&mut m,305,height-278);assert_eq!(m.launcher_focus,Some(0));assert_eq!(m.capacity.block_size(),Some(BlockSize::B512));
    verify(&mut m,large,&[(42,231,300,b"1025"),(138,208,204,b"512"),(138,185,204,b"3"),(138,162,204,b"511"),(42,139,300,b"TOT 1536")]);
    click(&mut m,150,height-98);let prior=m.capacity;assert_eq!(prior.block_size(),Some(BlockSize::K4));
    verify(&mut m,large,&[(138,185,204,b"1"),(138,162,204,b"3071"),(42,139,300,b"TOT 4096")]);
    click(&mut m,100,height-62);assert_eq!(m.launcher_focus,Some(0));
    verify(&mut m,large,&[(42,231,300,b"NEEDED BLOCKS"),(138,208,204,b"3"),(138,185,204,b"1"),(138,162,204,b"1"),(138,139,204,b"1")]);
    click(&mut m,150,height-62);verify(&mut m,large,&[(42,231,300,b"PADDING BYTES"),(138,208,204,b"511"),(138,185,204,b"3071"),(138,162,204,b"7167"),(138,139,204,b"64511")]);
    click(&mut m,230,height-62);verify(&mut m,large,&[(42,231,300,b"TOTAL BYTES"),(138,208,204,b"1536"),(138,185,204,b"4096"),(138,162,204,b"8192"),(138,139,204,b"65536")]);
    m.control(b"U9").unwrap();m.control(b"Us").unwrap();
    click(&mut m,310,height-62);assert_eq!(m.capacity,prior);assert_eq!(m.launcher_focus,Some(5));
    click(&mut m,270,height-62);assert_eq!(m.capacity,plan);assert_eq!(m.launcher_focus,Some(5));
    click(&mut m,260,height-62);assert_eq!(m.capacity,before);
    assert_eq!(m.frame.windows,windows);
    m.capacity=Capacity::seeded(u64::MAX);m.capacity.apply(Key::Overview);m.capacity.apply(Key::PlanOpen);m.capacity.apply(Key::BlockOpen);
    verify(&mut m,large,&[(42,231,300,b"18446744073709551615"),(138,185,204,b"36028797018963968"),(138,162,204,b"1"),(42,139,300,b"TOTAL OUT OF RANGE")]);
    click(&mut m,100,height-62);click(&mut m,230,height-62);
    verify(&mut m,large,&[(138,208,204,b"OUT OF RANGE"),(138,185,204,b"OUT OF RANGE"),(138,162,204,b"OUT OF RANGE"),(138,139,204,b"OUT OF RANGE")]);
   }
  }
 }
 #[test]fn native_custom_block_editor_and_fit_preserve_registers_focus_and_exact_pixels(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra,font};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   for large in [false,true]{
    let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
    wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
    for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
     for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
    }
    wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&100u16.to_le_bytes());
    let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Capacity);
    if large{m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
    let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
    let verify=|m:&mut Manager,fields:&[(usize,u16,usize,&[u8])]|{
     let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
     for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
      m.access=access;
      for &(x,off,span,label) in fields{
       let scale=if large&&label.len()*18<=span{3}else{2};let pitch=if label.len()*6*scale<=span{scale*6}else{5*scale+1};
       for dy in 0..if large{21}else{14}{
        let mut row=vec![0;usize::from(width)];m.render_row(height-off+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
        for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
         assert_eq!(row[x+dx]==ink,lit,"custom block {width} {label:?} {dx},{dy}");}
       }
      }
     }
    };
    m.capacity=Capacity::seeded(1025);m.capacity.apply(Key::Swap);digits(&mut m.capacity,b"2");m.capacity.apply(Key::Unit(Unit::Kib));m.capacity.apply(Key::Family);m.capacity.apply(Key::Swap);
    m.capacity.apply(Key::Overview);m.capacity.apply(Key::PlanOpen);m.capacity.apply(Key::BlockOpen);
    let before=m.capacity;
    click(&mut m,200,height-62);assert_eq!(m.launcher_focus,Some(0));assert!(m.capacity.block_custom.is_some());
    verify(&mut m,&[(174,254,168,b"512"),(186,230,156,b"UNCHANGED")]);
    m.control(b"K\n").unwrap();assert_eq!(m.capacity,before);assert_eq!(m.launcher_focus,Some(7));
    click(&mut m,200,height-62);click(&mut m,310,height-155);
    for &d in b"1048577"{m.control(&[b'U',d]).unwrap();}
    verify(&mut m,&[(174,254,168,b"104857"),(186,230,156,b"DEL OR CLR")]);
    m.control(b"U6").unwrap();assert!(m.capacity.block_custom.unwrap().rejected);
    m.control(b"U\x08").unwrap();m.control(b"U6").unwrap();
    verify(&mut m,&[(174,254,168,b"1048576"),(186,230,156,b"READY")]);
    click(&mut m,270,height-62);assert_eq!(m.capacity.block_size().unwrap().bytes(),1048576);
    assert!(m.capacity.block_custom.is_none());assert_eq!(m.launcher_focus,Some(7));
    verify(&mut m,&[(42,231,300,b"1025"),(138,208,204,b"1048576"),(138,185,204,b"1"),(42,139,300,b"TOT 1048576")]);
    click(&mut m,317,height-278);assert_eq!(m.launcher_focus,Some(0));assert!(m.capacity.block_fit_review);
    verify(&mut m,&[(42,254,300,b"REVERSE LIMIT"),(42,231,300,b"2000"),(42,208,300,b"FORWARD PADDED"),(42,185,300,b"1048576"),(42,162,300,b"PADDED SHORTFALL"),(42,139,300,b"1046576")]);
    let fit=m.capacity;click(&mut m,270,height-62);assert_eq!(m.launcher_focus,Some(0));assert!(m.capacity.block_limit_review);
    verify(&mut m,&[(42,254,300,b"REQUIRED BLOCKS"),(42,231,300,b"1"),(42,208,300,b"LIMIT WHOLE BLOCKS"),(42,185,300,b"0"),(42,162,300,b"LIMIT REM BYTES"),(42,139,300,b"2000")]);
    let counts=m.capacity;
    m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(1));m.control(b"K\n").unwrap();
    assert!(m.capacity.block_gap_review);assert_eq!(m.launcher_focus,Some(0));
    verify(&mut m,&[(42,254,300,b"PRESET BLOCK BYTES"),(42,231,300,b"SPARE / - SHORT BYTES"),
       (42,208,66,b"512"),(108,208,234,b"464"),(42,185,66,b"4096"),(108,185,234,b"-2096"),
       (42,162,66,b"8192"),(108,162,234,b"-6192"),(42,139,66,b"65536"),(108,139,234,b"-63536")]);
    m.control(b"U9").unwrap();m.control(b"Us").unwrap();m.control(b"K\n").unwrap();
    assert_eq!(m.capacity,counts);assert_eq!(m.launcher_focus,Some(1));
    click(&mut m,270,height-62);assert!(m.capacity.block_gap_review);click(&mut m,100,height-62);
    assert_eq!(m.capacity,counts);click(&mut m,100,height-62);
    assert_eq!(m.capacity,fit);assert_eq!(m.launcher_focus,Some(1));
    click(&mut m,100,height-62);assert_eq!(m.launcher_focus,Some(6));
    let custom=m.capacity;click(&mut m,100,height-62);
    verify(&mut m,&[(42,254,300,b"PRESET BLOCK BYTES"),(42,208,96,b"512"),(138,208,204,b"3")]);
    click(&mut m,310,height-62);assert_eq!(m.capacity,custom);
    click(&mut m,200,height-62);click(&mut m,310,height-155);m.control(b"U0").unwrap();
    verify(&mut m,&[(174,254,168,b"0"),(186,230,156,b"ZERO INVALID")]);
    assert!(!m.capacity.enabled(Key::BlockCustomApply));click(&mut m,100,height-62);assert_eq!(m.capacity,custom);
    click(&mut m,200,height-62);click(&mut m,310,height-155);for &d in b"1000"{m.control(&[b'U',d]).unwrap();}
    click(&mut m,270,height-62);assert_eq!(m.capacity.block_size().unwrap().bytes(),1000);
    click(&mut m,317,height-278);verify(&mut m,&[(42,185,300,b"2000"),(42,162,300,b"PADDED SPARE"),(42,139,300,b"0")]);
    click(&mut m,100,height-62);click(&mut m,310,height-62);
    assert_eq!(m.capacity.plan,before.plan);assert_eq!(m.capacity.value,before.value);assert_eq!(m.capacity.other,before.other);
    assert_eq!(m.frame.windows,windows);
    // The widest supported 20-digit shortfall needs the entire 21-glyph
    // lane. Preserve every digit at both accessibility scales.
    m.capacity=Capacity::seeded(u64::MAX-65535);m.capacity.apply(Key::Swap);digits(&mut m.capacity,b"0");m.capacity.apply(Key::Swap);
    m.capacity.apply(Key::Overview);m.capacity.apply(Key::PlanOpen);m.capacity.apply(Key::BlockOpen);
    m.capacity.apply(Key::BlockFit);m.capacity.apply(Key::BlockLimitOpen);m.capacity.apply(Key::BlockGapOpen);
    verify(&mut m,&[(108,208,234,b"-18446744073709486080"),(108,139,234,b"-18446744073709486080")]);
    m.capacity=Capacity::seeded(u64::MAX);m.capacity.apply(Key::Overview);m.capacity.apply(Key::PlanOpen);
    m.capacity.apply(Key::BlockOpen);m.capacity.apply(Key::BlockFit);m.capacity.apply(Key::BlockLimitOpen);m.capacity.apply(Key::BlockGapOpen);
    verify(&mut m,&[(108,208,234,b"OUT OF RANGE"),(108,139,234,b"OUT OF RANGE")]);
   }
  }
 }
 #[test]fn planning_uses_existing_overview_and_keeps_both_registers_and_family(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra,font};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&100u16.to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Capacity);
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   let verify=|m:&mut Manager,large:bool,fields:&[(usize,u16,usize,&[u8])]|{
    let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for &(x,off,span,label) in fields{
      let scale=if large&&label.len()*18<=span{3}else{2};let pitch=if label.len()*6*scale<=span{scale*6}else{5*scale+1};
      assert!((label.len()-1)*pitch+5*scale<=span);
      for dy in 0..if large{21}else{14}{
       let mut row=vec![0;usize::from(width)];m.render_row(height-off+dy as u16,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..span{let i=dx/pitch;let bit=dx%pitch;let lit=i<label.len()&&bit<5*scale&&font::glyph(label[i])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
        assert_eq!(row[x+dx]==ink,lit,"{width} {label:?} {dx},{dy}");}
      }
     }
    }
   };
   m.capacity=Capacity::seeded(1025);m.capacity.apply(Key::Unit(Unit::Kib));m.capacity.apply(Key::Swap);
   m.capacity.apply(Key::Digit(7));m.capacity.apply(Key::Family);m.capacity.apply(Key::Swap);m.capacity.apply(Key::Overview);
   let before=m.capacity;click(&mut m,200,height-229);assert_eq!(m.capacity.plan,Some((Unit::Kib,false)));
   verify(&mut m,false,&[(150,71,45,b"FIT"),(42,231,300,b"1025"),(138,208,204,b"KIB"),(138,185,204,b"2"),(138,162,204,b"1023"),(42,139,300,b"TOT 2048")]);
   click(&mut m,100,height-62);assert_eq!(m.capacity.plan,Some((Unit::Kib,true)));
   let plan=m.capacity;click(&mut m,166,height-62);assert!(m.capacity.fit_review);
   verify(&mut m,false,&[(42,231,300,b"1025"),(42,185,300,b"7000000000"),(42,162,300,b"SPARE BYTES"),(42,139,300,b"6999998975")]);
   m.control(b"U9").unwrap();m.control(b"Us").unwrap();
   assert!(m.capacity.fit_review);let fit=m.capacity;
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(1));m.control(b"K\n").unwrap();
   assert!(m.capacity.compare_units);verify(&mut m,false,&[(42,254,300,b"REQUIRED COUNT"),(42,208,300,b"KB"),(42,185,300,b"2"),(42,162,300,b"KIB"),(42,139,300,b"2")]);
   m.control(b"U9").unwrap();m.control(b"K\n").unwrap();assert_eq!(m.capacity,fit);assert_eq!(m.launcher_focus,Some(1));
   click(&mut m,100,height-94);assert!(m.capacity.fit_usage);
   verify(&mut m,false,&[(42,254,300,b"USED FLOOR PERCENT"),(42,231,300,b"0"),(42,208,300,b"SPARE BYTES"),(42,185,300,b"6999998975"),(42,162,300,b"SPARE FLOOR PERCENT"),(42,139,300,b"99")]);
   m.control(b"U9").unwrap();m.control(b"Us").unwrap();
   click(&mut m,100,height-62);assert_eq!(m.capacity,fit);assert_eq!(m.launcher_focus,Some(2));
   click(&mut m,270,height-94);assert!(m.capacity.limit_units);
   let limit=m.capacity;click(&mut m,270,height-62);assert!(m.capacity.padded_fit);
   verify(&mut m,false,&[(42,254,300,b"ROUNDED LIMIT FIT"),(42,231,300,b"KB"),(42,185,300,b"2000"),(42,162,300,b"PADDED SPARE"),(42,139,300,b"6999998000")]);
   m.control(b"U9").unwrap();click(&mut m,100,height-62);assert_eq!(m.capacity,limit);assert_eq!(m.launcher_focus,Some(1));
   click(&mut m,100,height-62);assert_eq!(m.capacity,fit);assert_eq!(m.launcher_focus,Some(3));

   click(&mut m,270,height-62);
   assert_eq!(m.capacity,plan);assert_eq!(m.launcher_focus,Some(4));
   click(&mut m,100,height-62);
   click(&mut m,100,height-62); // restore same SI plan and family focus

   verify(&mut m,false,&[(138,208,204,b"KB"),(138,185,204,b"2"),(138,162,204,b"975"),(42,139,300,b"TOT 2000")]);
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(3));m.control(b"K\n").unwrap();
   assert_eq!(m.capacity,before);assert_eq!(m.launcher_focus,Some(3));
   m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   m.capacity=Capacity::seeded(u64::MAX);m.capacity.apply(Key::Unit(Unit::Kib));m.capacity.apply(Key::Overview);let before=m.capacity;
   click(&mut m,100,height-92);assert_eq!(m.capacity.plan,Some((Unit::Kib,false)));
   verify(&mut m,true,&[(150,73,45,b"FIT"),(42,231,300,b"18446744073709551615"),(138,185,204,b"18014398509481984"),(138,162,204,b"1"),(42,139,300,b"TOTAL OUT OF RANGE")]);
   click(&mut m,166,height-62);assert!(m.capacity.fit_review);
   verify(&mut m,true,&[(42,231,300,b"18446744073709551615"),(42,185,300,b"NOT AVAILABLE"),(42,162,300,b"CHECK COUNT INPUT"),(42,139,300,b"NO DISK ACCESS")]);
   click(&mut m,100,height-62);assert!(m.capacity.compare_units);
   verify(&mut m,true,&[(42,185,300,b"18446744073709552"),(42,139,300,b"18014398509481984")]);
   m.control(b"K\n").unwrap();
   click(&mut m,100,height-94);assert!(m.capacity.fit_usage);
   verify(&mut m,true,&[(42,254,300,b"USED FLOOR PERCENT"),(42,231,300,b"NOT AVAILABLE"),(42,208,300,b"CHECK COUNT INPUT"),(42,185,300,b"NO DISK ACCESS"),(42,162,300,b"ENTERED VALUES ONLY"),(42,139,300,b"NO DEVICE READ")]);
   click(&mut m,100,height-62);
   click(&mut m,250,height-62);
   click(&mut m,250,height-98);assert_eq!(m.capacity.plan,Some((Unit::Mib,false)));
   click(&mut m,250,height-62);assert_eq!(m.capacity,before);assert_eq!(m.launcher_focus,Some(5));
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  }
 }
 #[test]fn exact_calculator_handoff_preserves_both_registers_and_pending_calculation(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_calculator};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Capacity);
   let click=|m:&mut Manager,x:u16,y:u16|{
    let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
    for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}
   };
   let verify=|m:&mut Manager,label:&[u8]|{
    let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for y in height-170..height-156{
      let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];SceneRow{y:y as i32,pixels:&mut expected}.text(42,(height-170)as i32,label,ink);
      assert!(actual[42..342].iter().zip(&expected[42..342]).all(|(&a,&b)|(a==ink)==(b==ink)),"{width} {label:?} {y}");
     }
    }
    m.access=0;
   };
   m.capacity=Capacity::seeded(u64::MAX);m.capacity.apply(Key::Overview);
   let before=m.capacity;click(&mut m,299,height-229);verify(&mut m,b"VALUE TOO LARGE");
   click(&mut m,245,height-62);assert!(m.settings==Some(SettingsPage::Capacity));
   click(&mut m,100,height-62);assert_eq!(m.capacity,before);assert_eq!(m.launcher_focus,Some(2));
   m.capacity=Capacity::seeded(42);m.capacity.apply(Key::Swap);m.capacity.apply(Key::Digit(1));m.capacity.apply(Key::Swap);
   m.capacity.apply(Key::Overview);let before=m.capacity;click(&mut m,299,height-229);verify(&mut m,b"OTHER REGISTER BUSY");
   click(&mut m,245,height-62);click(&mut m,100,height-62);assert_eq!(m.capacity,before);
   m.capacity=Capacity::new();m.capacity.apply(Key::Swap);m.capacity.apply(Key::Family);m.capacity.apply(Key::Digit(2));m.capacity.apply(Key::Overview);
   m.calculator.apply(desktop_calculator::Key::Digit(7));let busy=m.calculator;
   let before=m.capacity;click(&mut m,299,height-229);verify(&mut m,b"CALCULATOR BUSY");
   click(&mut m,245,height-62);assert_eq!(m.calculator,busy);click(&mut m,100,height-62);assert_eq!(m.capacity,before);
   m.calculator.apply(desktop_calculator::Key::Clear);click(&mut m,299,height-229);verify(&mut m,b"TRANSFER READY");
   assert_eq!(m.capacity.transfer_value(),Some(2_000_000_000));
   m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(1));m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::Calculator));let mut expected=desktop_calculator::Calculator::new();assert!(expected.import_unsigned(2_000_000_000));
   assert_eq!(m.calculator,expected);assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]fn large_primary_capacity_readouts_fit_full_unsigned_values_and_preserve_direction_registers(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra,font};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&100u16.to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Capacity);
   m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   let verify=|m:&mut Manager,fields:&[(usize,u16,usize,&[u8])]|{
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for &(x,off,span,text) in fields{
      let scale=if text.len()*18<=span{3}else{2};
      let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
      assert!((text.len()-1)*pitch+5*scale<=span);
      for dy in 0..21{
       let mut actual=vec![0;usize::from(width)];m.render_row(height-off+dy as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       for dx in 0..span{
        let (i,local)=(dx/pitch,dx%pitch);
        let lit=i<text.len()&&local<5*scale&&font::glyph(text[i])[dy/3]&(1<<(4-local/scale))!=0;
        assert_eq!(actual[x+dx]==ink,lit,"{width} {text:?} {dx},{dy}");
       }
      }
     }
    }
   };
   for &key in b"18446744073709551615ft"{m.control(&[b'U',key]).unwrap();}
   let forward=m.capacity;assert_eq!(forward.value,u64::MAX);
   verify(&mut m,&[(42,266,300,b"18446744073709551615"),(42,244,60,b"TB"),(102,244,240,b"18446744"),(42,223,60,b"REM"),(102,223,144,b"73709551615")]);
   for &key in b"sk18014398509481983"{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.capacity.total(),Some(18446744073709550592));
   verify(&mut m,&[(42,266,300,b"18014398509481983"),(42,244,60,b"BYTES"),(102,244,240,b"18446744073709550592"),(42,223,182,b"EXACT")]);
   m.control(b"U9").unwrap();assert!(m.capacity.total().is_none());
   verify(&mut m,&[(42,244,300,b"OUT OF RANGE"),(42,223,182,b"UNIT OR DEL")]);
   m.control(b"U\x08").unwrap();assert_eq!(m.capacity.total(),Some(18446744073709550592));
   m.control(b"Us").unwrap();assert_eq!((m.capacity.value,m.capacity.unit,m.capacity.forward_decimal),(forward.value,forward.unit,forward.forward_decimal));
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  }
 }
 #[test]fn large_unit_detail_renders_all_twenty_digits_and_never_changes_source(){
  use super::super::{Manager,HIGH_CONTRAST,desktop_accessibility_extra,dock_quick};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;m.control(b"Ka").unwrap();m.settings=Some(SettingsPage::Capacity);
   m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
    for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   let verify=|m:&mut Manager,fields:&[(usize,u16,&[u8],usize)]|{
    let [a,b]=(width-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for &(x,off,label,span) in fields{
      for y in height-off..height-off+21{
       let mut actual=vec![0;usize::from(width)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       let mut expected=vec![0;usize::from(width)];dock_quick::fitted_label(&mut SceneRow{y:y as i32,pixels:&mut expected},x as i32,(height-off)as i32,span as i32,label,true,ink);
       assert!(actual[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{width} {label:?} {y}");
      }
     }
    }
   };
   m.capacity=Capacity::seeded(u64::MAX);m.capacity.apply(Key::Unit(Unit::Kib));m.capacity.apply(Key::Overview);
   verify(&mut m,&[(42,254,b"18446744073709551615",300),(138,230,b"KIB",204),(138,207,b"1024",204),(138,182,b"18014398509481983",204),(138,157,b"1023",204)]);
   click(&mut m,245,height-120);assert_eq!(m.capacity.overview_unit,Unit::Mib);
   verify(&mut m,&[(138,230,b"MIB",204),(138,207,b"1048576",204),(138,182,b"17592186044415",204),(138,157,b"1048575",204)]);
   click(&mut m,100,height-62);assert!(m.capacity.decimal_overview);
   verify(&mut m,&[(138,230,b"MB",204),(138,207,b"1000000",204),(138,182,b"18446744073709",204),(138,157,b"551615",204)]);
   click(&mut m,245,height-92);assert!(m.capacity.calculator_review);
   verify(&mut m,&[(42,226,b"18446744073709551615",300),(42,170,b"VALUE TOO LARGE",300)]);
   click(&mut m,245,height-62);assert!(m.settings==Some(SettingsPage::Capacity));
   click(&mut m,100,height-62);assert!(!m.capacity.calculator_review);assert_eq!(m.capacity.overview_unit,Unit::Mib);
   assert!(m.capacity.decimal_overview);assert_eq!(m.launcher_focus,Some(2));
   click(&mut m,100,height-120);assert_eq!(m.capacity.overview_unit,Unit::Kib);
   click(&mut m,310,height-62);assert!(!m.capacity.overview);assert_eq!(m.capacity.value,u64::MAX);assert_eq!(m.capacity.unit,Unit::Kib);
   assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]fn native_capacity_route_and_pixel_oracles_preserve_both_apps(){
  use super::super::{Manager,HIGH_CONTRAST};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");
   wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
   let click=|m:&mut Manager,x:u16,y:u16|{
    let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
    for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}
   };
   m.control(b"Ka").unwrap();m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::Utilities));
   click(&mut m,250,height-102);
   assert!(m.settings==Some(SettingsPage::Capacity));
   assert_eq!(m.acknowledgement_mode(),super::super::desktop_launch::UTILITY_INPUT);
   for &key in b"1099511627899"{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.capacity.parts(),Some((1024,123)));
   click(&mut m,310,height-93);assert_eq!(m.capacity.parts(),Some((1,123)));
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,label,count) in [(36,281,b"DATA SIZE".as_slice(),120usize),(42,254,b"1099511627899",300),
     (42,236,b"TIB",60),(102,236,b"1",240),(42,218,b"REM",60),(102,218,b"123",144),(42,76,b"REM B",60),(36,62,b"K M G T",84)]{
     let top=i32::from(height)-offset;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(width)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x as i32,top,label,ink);
      assert!(actual[x..x+count].iter().zip(expected[x..x+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
     }
    }
   }
   // Exercise the maximum 12-digit SI remainder beside the independent
   // family button at both display sizes, including enlarged labels.
   m.access=0;click(&mut m,300,height-213);
   m.control(b"Ux").unwrap();for &key in b"1999999999999"{m.control(&[b'U',key]).unwrap();}
   assert_eq!(m.capacity.parts(),Some((1,999999999999)));
   let [a,b]=(width-8).to_le_bytes();let [c,d]=(height/2).to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,label,count) in [(102,218,b"999999999999".as_slice(),144usize),(260,218,b"TO IEC",84)]{
     let top=i32::from(height)-offset;
     for y in top..top+14{
      let mut pixels=vec![0;usize::from(width)];m.render_row(y as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x as i32,top,label,ink);
      assert!(pixels[x..x+count].iter().zip(&expected[x..x+count]).all(|(&a,&e)|(a==ink)==(e==ink)), "SI label {label:?} row {y}");
     }
    }
   }
   // A 98-pixel box leaves 78 pixels inside the shared large-label
   // renderer's margins. Both five/six-character actions fit at scale 2.
   for family in [false,true]{
    let choice=family_choices(family,false)[19];
    assert!(choice.2.len()*12<=(choice.0.2-20) as usize);
   }
   m.access=0;
   let before=m.capacity;m.control(b"UF").unwrap();assert_eq!(m.capacity,before);
   click(&mut m,310,height-62);assert!(m.settings==Some(SettingsPage::Utilities));assert_eq!(m.launcher_focus,Some(2));
   assert_eq!(m.capacity,Capacity::new());
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Capacity));assert_eq!(m.capacity,Capacity::new());
   m.control(b"U9").unwrap();m.control(b"U\0").unwrap();assert_eq!(m.capacity,Capacity::new());
   m.control(b"Ka").unwrap();assert_eq!(m.capacity,Capacity::new());assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);assert!(!m.open_notes);
  }
 }
 #[test]fn utility_hub_has_three_equal_visible_cards_before_back(){
  use super::super::{Manager,HIGH_CONTRAST,UTILITY_CHOICES};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");
   wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();
   let windows=m.frame.windows;
   m.control(b"Ka").unwrap();m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   assert!(m.settings==Some(SettingsPage::Utilities));
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (offset,label,count) in [(251,b"LOCAL SESSION UTILITIES".as_slice(),276usize),
     (234,b"BACK CLEARS EACH TOOL",300),(209,b"CALCULATOR",144),
     (187,b"MATH HISTORY MEMORY",300),(159,b"CONVERTER",108),
     (137,b"DEC HEX BIN SECONDS",300),(109,b"DATA SIZE",108),
     (87,b"BYTES KIB MIB GIB TIB",300),(64,b"BACK",48)]{
     let top=i32::from(height)-offset;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(width)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(42,top,label,ink);
      assert!(actual[42..42+count].iter().zip(expected[42..42+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),"hub label {} row {y}",core::str::from_utf8(label).unwrap());
     }
    }
   }
   m.access=0;
   for (slot,(_,action,_,_)) in UTILITY_CHOICES.iter().copied().enumerate(){
    m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(slot));
    assert!(m.launcher_choice_enabled(action));
   }
   // Up from Back means Data Size, not a hidden or unrelated application.
   m.control(&[b'K',0x10]).unwrap();assert_eq!(m.launcher_focus,Some(2));
   m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::Capacity));
   m.control(b"U7").unwrap();assert_eq!(m.capacity.parts(),Some((0,7)));
   let click=|m:&mut Manager,x:u16,y:u16|{
    let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
    for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}
   };
   click(&mut m,310,height-62);
   assert!(m.settings==Some(SettingsPage::Utilities));assert_eq!(m.launcher_focus,Some(2));
   assert_eq!(m.capacity,Capacity::new());
   // Descriptions are not invisible hit targets; both ends of the wider
   // actual Data Size button are, and Back is the final keyboard item.
   click(&mut m,300,height-79);assert!(m.settings==Some(SettingsPage::Utilities));
   click(&mut m,340,height-102);assert!(m.settings==Some(SettingsPage::Capacity));
   click(&mut m,310,height-62);m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(3));
   m.control(b"K\n").unwrap();assert!(m.settings.is_none());assert_eq!(m.launcher_focus,Some(4));
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);assert!(!m.open_notes);
  }
 }
 #[test]fn reverse_capacity_exact_overflow_recovery_and_independent_inputs(){
  let mut c=Capacity::new();digits(&mut c,b"1099511627899");c.apply(Key::Unit(Unit::Tib));
  c.apply(Key::Swap);assert!(c.reverse);assert_eq!(c.value,0);assert_eq!(c.unit,Unit::Gib);
  digits(&mut c,b"2");assert_eq!(c.total(),Some(2147483648));
  c.apply(Key::Unit(Unit::Tib));assert_eq!(c.total(),Some(2199023255552));
  c.apply(Key::Clear);digits(&mut c,b"16777216");assert_eq!(c.total(),None);
  assert!(!c.invalid);assert!(c.enabled(Key::Unit(Unit::Kib)));c.apply(Key::Unit(Unit::Kib));
  assert_eq!(c.total(),Some(17179869184));c.apply(Key::Unit(Unit::Tib));c.apply(Key::Delete);
  assert_eq!(c.total(),Some(1677721*1099511627776));
  c.apply(Key::Clear);digits(&mut c,b"18014398509481983");c.apply(Key::Unit(Unit::Kib));
  assert_eq!(c.total(),Some(u64::MAX-1023));
  c.apply(Key::Digit(0));assert_eq!(c.total(),None);
  c.apply(Key::Swap);assert!(!c.reverse);assert_eq!(c.parts(),Some((1,123)));
  c.apply(Key::Clear);c.apply(Key::Swap);assert_eq!(c.value,180143985094819830);
  c.apply(Key::Clear);digits(&mut c,b"18446744073709551615");c.apply(Key::Digit(9));
  assert!(c.invalid);c.apply(Key::Swap);assert_eq!(c.parts(),Some((0,0)));
  c.apply(Key::Swap);assert!(c.invalid);c.apply(Key::Delete);assert_eq!(c.value,u64::MAX);
 }
 #[test]fn capacity_unit_shortcuts_reuse_enabled_choices_and_independent_direction(){
  use super::super::{Manager};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");
   wire[4..8].copy_from_slice(&1u32.to_le_bytes());wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
   m.control(b"Ka").unwrap();m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   let [a,b]=250u16.to_le_bytes();let [c,d]=(height-102).to_le_bytes();
   for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}
   assert!(m.settings==Some(SettingsPage::Capacity));
   for &digit in b"1099511627899"{m.control(&[b'U',digit]).unwrap();}
   for (key,unit,whole,slot) in [(b'k',Unit::Kib,1073741824,3),(b'm',Unit::Mib,1048576,7),(b'g',Unit::Gib,1024,11),(b't',Unit::Tib,1,15)]{
    m.control(&[b'U',key]).unwrap();
    assert_eq!(m.capacity.unit(),unit);assert_eq!(m.capacity.parts(),Some((whole,123)));
    assert_eq!(m.launcher_focus,Some(slot));
   }
   m.control(b"Uf").unwrap();assert_eq!(m.capacity.parts(),Some((1,99511627899)));
   assert!(m.capacity.forward_decimal);assert_eq!(m.launcher_focus,Some(19));
   m.control(b"Us").unwrap();m.control(b"U2").unwrap();m.control(b"Um").unwrap();
   assert_eq!(m.capacity.total(),Some(2097152));m.control(b"Us").unwrap();
   assert_eq!(m.capacity.parts(),Some((1,99511627899)));m.control(b"Uf").unwrap();assert_eq!(m.capacity.parts(),Some((1,123)));m.control(b"Us").unwrap();
   assert_eq!(m.capacity.total(),Some(2097152));
   m.control(b"Ux").unwrap();for &d in b"184467440737095516150"{m.control(&[b'U',d]).unwrap();}
   let invalid=m.capacity;assert!(invalid.invalid);m.control(b"Uk").unwrap();assert_eq!(m.capacity,invalid);
   m.control(b"U\0").unwrap();assert_eq!(m.capacity,Capacity::new());
   assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
  }
 }
 #[test]fn reverse_capacity_keyboard_pointer_and_exact_pixel_oracles(){
  use super::super::{Manager,HIGH_CONTRAST};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");
   wire[4..8].copy_from_slice(&1u32.to_le_bytes());wire[8..10].copy_from_slice(&width.to_le_bytes());
   wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   m.control(b"Ka").unwrap();m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   click(&mut m,250,height-102);m.control(b"U9").unwrap();
   click(&mut m,230,height-62);assert!(m.capacity.reverse);m.control(b"U2").unwrap();
   assert_eq!(m.capacity.total(),Some(2147483648));assert_eq!(m.frame.windows,windows);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,label,count) in [(162,281,b"GIB".as_slice(),36usize),(210,281,b"COUNT",60),
     (42,254,b"2",240),(42,236,b"BYTES",60),(102,236,b"2147483648",240),
     (42,218,b"EXACT",120),(42,76,b"TO B",60),(36,62,b"K M G T",84)]{
     let top=i32::from(height)-offset;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(width)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x,top,label,ink);
      assert!(actual[x as usize..x as usize+count].iter().zip(expected[x as usize..x as usize+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),"label {:?} row {}",label,y);
     }
    }
   }
   m.access=0;
   click(&mut m,280,height-213);assert!(m.capacity.reverse_decimal);assert_eq!(m.capacity.total(),Some(2_000_000_000));
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,label,count) in [(162,281,b"GB COUNT".as_slice(),96usize),(102,236,b"2000000000",240)]{
     let top=i32::from(height)-offset;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(width)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(x,top,label,ink);
      assert!(actual[x as usize..x as usize+count].iter().zip(expected[x as usize..x as usize+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)));
     }
    }
   }
   m.control(b"K\n").unwrap();assert!(!m.capacity.reverse_decimal);assert_eq!(m.capacity.total(),Some(2147483648));
   m.access=0;m.control(b"Us").unwrap();assert_eq!(m.capacity.parts(),Some((0,9)));
   m.control(b"Us").unwrap();assert_eq!(m.capacity.total(),Some(2147483648));
   m.control(b"U\0").unwrap();assert_eq!(m.capacity,Capacity::new());
   assert_eq!(m.frame.windows,windows);assert!(!m.open_notes);
  }
 }
 #[test]fn reverse_family_button_never_obscures_full_twenty_digit_result(){
  use super::super::{Manager,HIGH_CONTRAST};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");
   wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();
   m.control(b"Ka").unwrap();m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   click(&mut m,250,height-102);
   for &key in b"sk18014398509481983"{m.control(&[b'U',key]).unwrap();}
   for (reverse_decimal,number) in [(false,b"18446744073709550592".as_slice()),(true,b"18014398509481983000")]{
    assert_eq!(m.capacity.reverse_decimal,reverse_decimal);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     let top=i32::from(height)-236;
     for y in top..top+14{
      let mut actual=vec![0;usize::from(width)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(width)];SceneRow{y,pixels:&mut expected}.text(102,top,number,ink);
      assert!(actual[102..342].iter().zip(&expected[102..342]).all(|(&a,&e)|(a==ink)==(e==ink)),"20-digit result row {y}, SI {reverse_decimal}");
     }
    }
    m.access=0;click(&mut m,280,height-213);
   }
   assert_eq!(m.capacity.total(),Some(u64::MAX-1023));
  }
 }
 #[test]fn reverse_decimal_scale_is_explicit_checked_and_survives_swap_transfer(){
  let mut c=Capacity::new();digits(&mut c,b"123");c.apply(Key::Swap);
  digits(&mut c,b"2");assert_eq!(c.total(),Some(2147483648));
  c.apply(Key::Family);assert_eq!(c.total(),Some(2_000_000_000));
  for (unit,scale) in [(Unit::Kib,1000),(Unit::Mib,1_000_000),(Unit::Gib,1_000_000_000),(Unit::Tib,1_000_000_000_000)]{
   c.apply(Key::Unit(unit));assert_eq!(c.total(),Some(2*scale));
  }
  c.apply(Key::Swap);assert_eq!(c.value,123);c.apply(Key::Family);assert!(c.forward_decimal);assert_eq!(c.parts(),Some((0,123)));c.apply(Key::Family);
  c.apply(Key::Clear);c.apply(Key::Swap);assert!(c.reverse_decimal);
  c.apply(Key::Unit(Unit::Kib));c.apply(Key::Clear);digits(&mut c,b"18446744073709551");
  assert_eq!(c.total(),Some(18446744073709551000));c.apply(Key::Family);assert!(c.total().is_none());
  c.apply(Key::Family);assert_eq!(c.total(),Some(18446744073709551000));
  c.apply(Key::Overview);assert!(c.decimal_overview);assert!(!c.enabled(Key::Family));assert!(c.can_use_bytes());
  c.apply(Key::UseBytes);assert!(!c.reverse);assert!(!c.decimal_overview);assert_eq!(c.value,18446744073709551000);
  c.apply(Key::Swap);assert!(c.reverse_decimal);assert_eq!(c.value,18446744073709551);
  c.apply(Key::Clear);digits(&mut c,b"184467440737095516159");assert!(c.invalid);
  let bad=c;c.apply(Key::Family);assert_eq!(c,bad);
 }
 #[test]fn forward_family_preserves_exact_bytes_and_overflow_recovery(){
  let mut c=Capacity::seeded(u64::MAX);
  c.apply(Key::Family);
  assert!(c.forward_decimal);assert!(!c.reverse_decimal);
  for unit in [Unit::Kib,Unit::Mib,Unit::Gib,Unit::Tib]{
   c.apply(Key::Unit(unit));let (q,r)=c.parts().unwrap();
   assert_eq!(q*unit.si_bytes()+r,u64::MAX);assert!(r<unit.si_bytes());
  }
  c.apply(Key::Overview);assert!(c.decimal_overview);
  let old=c;c.apply(Key::Family);assert_eq!(c,old);
  c.apply(Key::ToggleDecimal);assert!(!c.decimal_overview);
  c.apply(Key::BackOverview);assert!(c.forward_decimal);
  c.apply(Key::Swap);assert!(!c.reverse_decimal);c.apply(Key::Swap);
  assert_eq!(c.value,u64::MAX);assert!(c.forward_decimal);
  c.apply(Key::Digit(0));let bad=c;c.apply(Key::Family);assert_eq!(c,bad);
  c.apply(Key::Delete);c.apply(Key::Family);assert!(!c.forward_decimal);
  assert_eq!(c.value,u64::MAX);assert_eq!(c.parts(),Some((u64::MAX/(1<<40),u64::MAX%(1<<40))));
 }
 #[test]fn exact_binary_capacity_and_full_u64_boundary(){
  let mut c=Capacity::new();digits(&mut c,b"1099511627899");assert_eq!(c.parts(),Some((1024,123)));
  c.apply(Key::Unit(Unit::Tib));assert_eq!(c.parts(),Some((1,123)));
  c.apply(Key::Unit(Unit::Kib));assert_eq!(c.parts(),Some((1073741824,123)));
  c.apply(Key::Clear);digits(&mut c,b"18446744073709551615");assert_eq!(c.value,u64::MAX);
  let (n,len)=decimal(c.value);assert_eq!(&n[..len],b"18446744073709551615");
  for unit in [Unit::Kib,Unit::Mib,Unit::Gib,Unit::Tib]{
   c.apply(Key::Unit(unit));let(q,r)=c.parts().unwrap();assert_eq!(q*unit.bytes()+r,u64::MAX);assert!(r<unit.bytes());
  }
  c.apply(Key::Digit(0));assert!(c.invalid);assert_eq!(c.parts(),None);
  let bad=c;c.apply(Key::Unit(Unit::Kib));c.apply(Key::Digit(1));assert_eq!(c,bad);
  c.apply(Key::Delete);assert_eq!(c.value,u64::MAX);assert!(!c.invalid);
  c.apply(Key::Delete);assert_eq!(c.value,u64::MAX/10);
  c.apply(Key::Clear);assert_eq!(c.value,0);assert_eq!(c.unit,Unit::Tib);
 }
}

#[cfg(test)]
mod overview_tests{
 use super::*;
 #[test]fn overview_uses_the_exact_value_in_both_directions_and_never_truncates(){
  let mut c=Capacity::seeded(u64::MAX);
  let original=c;
  c.apply(Key::Overview);assert!(c.overview());assert_eq!(c.exact_bytes(),Some(u64::MAX));
  for u in [Unit::Kib,Unit::Mib,Unit::Gib,Unit::Tib]{
   let (whole,rem)=Capacity::parts_at(c.exact_bytes().unwrap(),u.bytes());
   assert_eq!(whole*u.bytes()+rem,u64::MAX);assert!(rem<u.bytes());
  }
  for k in [Key::Digit(9),Key::Delete,Key::Clear,Key::Swap,Key::Unit(Unit::Tib)]{c.apply(k);}
  c.apply(Key::BackOverview);assert_eq!(c,original);
  c.apply(Key::Digit(9));assert!(!c.enabled(Key::Overview));c.apply(Key::Overview);assert!(!c.overview());
  c.apply(Key::Delete);c.apply(Key::Swap);c.apply(Key::Digit(2));c.apply(Key::Unit(Unit::Gib));
  let reverse=c;c.apply(Key::Overview);assert_eq!(c.exact_bytes(),Some(2147483648));
  c.apply(Key::BackOverview);assert_eq!(c,reverse);
  c.apply(Key::Clear);for b in b"18446744073709551615"{c.apply(Key::Digit(b-b'0'));}
  c.apply(Key::Unit(Unit::Tib));assert!(c.total().is_none());assert!(!c.enabled(Key::Overview));
 }
 #[test]fn decimal_overview_is_exact_and_changes_no_input(){
  for value in [0,999,1000,1_000_000,1099511627899,u64::MAX]{
   let mut c=Capacity::seeded(value);let original=c;
   c.apply(Key::Overview);c.apply(Key::ToggleDecimal);
   assert!(c.decimal_overview);assert_eq!(c.exact_bytes(),Some(value));
   for scale in [1_000,1_000_000,1_000_000_000,1_000_000_000_000]{
    let (q,r)=Capacity::parts_at(value,scale);
    assert_eq!(q*scale+r,value);assert!(r<scale);
   }
   c.apply(Key::Digit(9));c.apply(Key::Swap);assert_eq!(c.exact_bytes(),Some(value));
   c.apply(Key::BackOverview);assert_eq!(c,original);
   c.apply(Key::Swap);c.apply(Key::Overview);
   assert!(!c.enabled(Key::ToggleDecimal));let reverse=c;c.apply(Key::ToggleDecimal);assert_eq!(c,reverse);
  }
 }
 #[test]fn overview_raster_and_read_only_return_are_exact_at_both_viewports(){
  use super::super::{Manager,HIGH_CONTRAST};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");
   wire[4..8].copy_from_slice(&1u32.to_le_bytes());wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   m.control(b"Ka").unwrap();m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   click(&mut m,250,height-102);assert!(m.settings==Some(SettingsPage::Capacity));
   for &key in b"1099511627899"{m.control(&[b'U',key]).unwrap();}
   m.control(b"Ut").unwrap();let original=m.capacity;
   click(&mut m,155,height-62);assert!(m.capacity.overview());assert_eq!(m.launcher_focus,Some(0));
   let expected=m.capacity;
   for &key in b"9xskmgt"{m.control(&[b'U',key]).unwrap();}assert_eq!(m.capacity,expected);
   let [pxl,pxh]=(width-30).to_le_bytes();m.control(&[b'M',pxl,pxh,100,0,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (i,whole) in [b"1073741824".as_slice(),b"1048576",b"1024",b"1"].into_iter().enumerate(){
     for (offset,label) in [(214-35*i as i32,whole),(199-35*i as i32,b"123".as_slice())]{
      let top=i32::from(height)-offset;
      for y in top..top+14{
       let mut actual=vec![0;usize::from(width)];
       m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       let mut target=vec![0;usize::from(width)];
       SceneRow{y,pixels:&mut target}.text(102,top,label,ink);
       assert!(actual[102..342].iter().zip(&target[102..342]).all(|(&a,&b)|(a==ink)==(b==ink)));
      }
     }
    }
   }
   // The same fixed glyph lanes must show exact decimal labels and
   // remainders in both native themes. Changing this view is not an edit.
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert!(m.capacity.decimal_overview);
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (i,(label,scale)) in [(b"KB".as_slice(),1_000u64),(b"MB",1_000_000),(b"GB",1_000_000_000),(b"TB",1_000_000_000_000)].into_iter().enumerate(){
     let (q,r)=Capacity::parts_at(original.value,scale);
     let (whole,n)=decimal(q);let (rem,k)=decimal(r);
     for (x,count,offset,text) in [(42,60,214-35*i as i32,label),(102,240,214-35*i as i32,&whole[..n]),(102,240,199-35*i as i32,&rem[..k])]{
      let top=i32::from(height)-offset;
      for y in top..top+14{
       let mut actual=vec![0;usize::from(width)];m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       let mut target=vec![0;usize::from(width)];SceneRow{y,pixels:&mut target}.text(x as i32,top,text,ink);
       assert!(actual[x..x+count].iter().zip(&target[x..x+count]).all(|(&a,&b)|(a==ink)==(b==ink)));
      }
     }
    }
   }
   m.access=0;click(&mut m,100,height-62);assert!(!m.capacity.decimal_overview);
   m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.capacity,original);assert_eq!(m.launcher_focus,Some(OVERVIEW_ENTRY));
   m.control(b"K\n").unwrap();assert!(m.capacity.overview());m.control(b"U\0").unwrap();
   assert_eq!(m.capacity,Capacity::new());assert!(!m.capacity.overview());
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  }
 }
 #[test]fn reverse_overview_transfers_only_into_empty_forward_input(){
  let mut c=Capacity::new();c.apply(Key::Unit(Unit::Tib));c.apply(Key::Swap);
  c.apply(Key::Overview);let zero=c;assert!(!c.enabled(Key::UseBytes));c.apply(Key::UseBytes);assert_eq!(c,zero);
  c.apply(Key::BackOverview);c.apply(Key::Digit(2));c.apply(Key::Unit(Unit::Gib));
  c.apply(Key::Overview);let preview=c;assert!(c.can_use_bytes());
  c.apply(Key::Digit(9));c.apply(Key::Swap);assert_eq!(c,preview);
  c.apply(Key::UseBytes);assert_eq!((c.value,c.unit,c.reverse,c.overview),(2147483648,Unit::Tib,false,false));
  assert_eq!(c.parts(),Some((0,2147483648)));
  c.apply(Key::Swap);assert_eq!((c.value,c.unit,c.reverse),(2,Unit::Gib,true));
  c.apply(Key::Overview);let occupied=c;assert!(!c.can_use_bytes());c.apply(Key::UseBytes);assert_eq!(c,occupied);
  c.apply(Key::BackOverview);c.apply(Key::Swap);assert_eq!(c.value,2147483648);
  c.apply(Key::Clear);c.apply(Key::Swap);c.apply(Key::Clear);c.apply(Key::Digit(0));c.apply(Key::Overview);assert!(c.can_use_bytes());
  c.apply(Key::UseBytes);assert_eq!(c.value,0);assert!(c.entered);
  c.apply(Key::Swap);c.apply(Key::Overview);assert!(!c.can_use_bytes());// Typed zero is busy, not blank.
  c.apply(Key::BackOverview);c.apply(Key::Swap);
  for b in b"18446744073709551616"{c.apply(Key::Digit(b-b'0'));}
  assert!(c.invalid);c.apply(Key::Swap);c.apply(Key::Overview);assert!(!c.can_use_bytes());
 }
 #[test]fn reverse_transfer_requires_visible_explicit_control_in_both_viewports(){
  use super::super::{Manager,HIGH_CONTRAST};
  for (width,height) in [(640u16,480u16),(1280,800)]{
   let mut wire=[0u8;64];wire[..4].copy_from_slice(b"IWM1");wire[4..8].copy_from_slice(&1u32.to_le_bytes());
   wire[8..10].copy_from_slice(&width.to_le_bytes());wire[10..12].copy_from_slice(&height.to_le_bytes());wire[12]=1;
   for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{
    for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{wire[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}wire[at+8]=1;
   }
   wire[48..50].copy_from_slice(&(width-8).to_le_bytes());wire[50..52].copy_from_slice(&(height/2).to_le_bytes());
   let mut m=Manager::new(&wire).unwrap();let windows=m.frame.windows;
   let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
   m.control(b"Ka").unwrap();m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   click(&mut m,250,height-102);assert!(m.settings==Some(SettingsPage::Capacity));
   m.control(b"Us").unwrap();m.control(b"U2").unwrap();click(&mut m,155,height-62);
   assert_eq!(m.launcher_focus,Some(0));assert!(m.capacity.can_use_bytes());
   let old=m.capacity;m.control(b"U9").unwrap();assert_eq!(m.capacity,old);
   // Default focused Back cancels; a separate Tab then Enter transfers.
   m.control(b"K\n").unwrap();assert!(m.capacity.reverse);assert_eq!(m.capacity.value,2);
   m.control(b"K\n").unwrap();m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(1));
   m.control(b"K\n").unwrap();assert_eq!(m.capacity.value,2147483648);assert!(!m.capacity.reverse);assert_eq!(m.launcher_focus,Some(OVERVIEW_ENTRY));
   m.control(b"Us").unwrap();click(&mut m,155,height-62);assert!(!m.capacity.can_use_bytes());
   let [pxl,pxh]=(width-30).to_le_bytes();m.control(&[b'M',pxl,pxh,100,0,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for y in height-71..height-57{
     let mut actual=vec![0;width as usize];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let mut expected=vec![0;width as usize];SceneRow{y:y as i32,pixels:&mut expected}.text(42,i32::from(height)-71,b"BYTE INPUT BUSY",ink);
     assert!(actual[42..234].iter().zip(&expected[42..234]).all(|(&a,&e)|(a==ink)==(e==ink)));
    }
   }
   let before=m.capacity;click(&mut m,100,height-62);assert_eq!(m.capacity,before);
   m.access=0;click(&mut m,310,height-62);assert!(!m.capacity.overview());m.control(b"Us").unwrap();assert!(!m.capacity.reverse);m.control(b"Ux").unwrap();assert!(!m.capacity.entered);m.control(b"Us").unwrap();
   click(&mut m,155,height-62);assert!(m.capacity.can_use_bytes());click(&mut m,100,height-62);
   assert_eq!(m.capacity.value,2147483648);assert!(!m.capacity.reverse);assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
   m.control(b"U\0").unwrap();assert_eq!(m.capacity,Capacity::new());
  }
 }

}
