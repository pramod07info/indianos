//! Ring-3 command retention and private pixel-row rasterization.
//! The same pure implementation is used by the app and host integration tests.
use crate::gui_protocol::{Command,COMMAND_LIMIT,FILL,TEXT,REPLACE_TEXT};
#[path="../../../../../rust/kernel_core/src/font5x7.rs"]
mod font5x7;
#[cfg(any(test,feature="desktop-terminal"))]
#[path="document_font.rs"]
mod document_font;
#[cfg(any(test,feature="desktop-terminal"))]
#[path="notes_menu_layout.rs"]
mod notes_menu_layout;
// Native app commands admit printable ASCII only. Build rows from the
// original faces at compile time, avoiding an entire-glyph switch and
// temporary seven-byte array in every client scanline.
const fn shell_rows()->[[u8;7];64]{
 let mut out=[[0;7];64];let mut i=0;
 while i<64{out[i]=font5x7::glyph(32+i as u8);i+=1;}
 out
}
static SHELL_ROWS:[[u8;7];64]=shell_rows();
#[cfg(any(test,feature="desktop-terminal"))]
const fn document_rows()->[[u8;7];95]{
 let mut out=[[0;7];95];let mut i=0;
 while i<95{out[i]=document_font::glyph(32+i as u8);i+=1;}
 out
}
#[cfg(any(test,feature="desktop-terminal"))]
static DOCUMENT_ROWS:[[u8;7];95]=document_rows();
fn shell_row(byte:u8,row:usize)->u8{
 let upper=byte.to_ascii_uppercase();
 let index=if (32..96).contains(&upper){usize::from(upper-32)}else{usize::from(b'?'-32)};
 SHELL_ROWS[index][row]
}
#[cfg(any(test,feature="desktop-terminal"))]
fn document_row(byte:u8,row:usize)->u8{
 let index=if (32..=126).contains(&byte){usize::from(byte-32)}else{usize::from(b'?'-32)};
 DOCUMENT_ROWS[index][row]
}
pub const MAX_EXTENT:u16=crate::pixel_protocol::MAX_WIDTH as u16;
pub const ROW_PIXELS:usize=crate::pixel_protocol::TILE_PIXELS as usize;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Dirty{pub x:u16,pub y:u16,pub width:u16,pub height:u16}
#[derive(Clone,Copy)]
pub struct State{
 window:u32,commands:[Command;COMMAND_LIMIT],count:usize,
 #[cfg(any(test,feature="desktop-terminal"))]
 document_mask:u8,
 #[cfg(any(test,feature="desktop-terminal"))]
 selection_masks:[u32;COMMAND_LIMIT],
}
impl State{
 pub const fn new(window:u32)->Self{Self{window,commands:[Command::EMPTY;COMMAND_LIMIT],count:0,
  #[cfg(any(test,feature="desktop-terminal"))]
  document_mask:0,
  #[cfg(any(test,feature="desktop-terminal"))]
  selection_masks:[0;COMMAND_LIMIT],
 }}
 pub fn from_commands(window:u32,commands:&[Command])->Option<Self>{
  if !matches!(window,1|2)||commands.len()>COMMAND_LIMIT{return None;}
  let mut state=Self::new(window);
  for &command in commands{
   if !valid(command,window)||!matches!(command.operation,FILL|TEXT){return None;}
   state.commands[state.count]=command;state.count+=1;
  }
  Some(state)
 }
 /// Validate the next retained command before changing the private model.
 /// A replacement changes only its existing field, including old glyph pixels.
 pub fn prepare(&mut self,wire:&[u8;64])->Option<Dirty>{self.prepare_style(wire,false,0)}
 /// Only PID3's exact Notes header/text fields may select the local
 /// case-sensitive face. Kernel command and canvas authority stay unchanged.
 #[cfg(any(test,feature="desktop-terminal"))]
 pub fn prepare_document_text(&mut self,wire:&[u8;64])->Option<Dirty>{self.prepare_style(wire,true,0)}
 #[cfg(any(test,feature="desktop-terminal"))]
 pub fn prepare_document_highlight(&mut self,wire:&[u8;64],mask:u32)->Option<Dirty>{
  self.prepare_style(wire,true,mask)
 }
 fn prepare_style(&mut self,wire:&[u8;64],document:bool,highlight:u32)->Option<Dirty>{
  let mut command=Command::parse(wire).ok()?;
  if !valid(command,self.window){return None;}
  #[cfg(any(test,feature="desktop-terminal"))]
  if document && !(self.window==2&&matches!(command.operation,TEXT|REPLACE_TEXT)&&
    command.x==notes_menu_layout::FIELD_X&&notes_menu_layout::FIELD_ROWS[..3].contains(&command.y)&&
    command.width==notes_menu_layout::FIELD_WIDTH&&command.height==notes_menu_layout::FIELD_HEIGHT&&
    command.rgb==0xffffff){return None;}
  #[cfg(any(test,feature="desktop-terminal"))]
  if highlight!=0&&(!document||!notes_menu_layout::FIELD_ROWS[1..3].contains(&command.y)||
      command.text_len>21||highlight&1!=0||highlight>>22!=0||
      highlight>>(u32::from(command.text_len)+1)!=0){return None;}
  #[cfg(not(any(test,feature="desktop-terminal")))]
  let _=(document,highlight);
  let index=if command.operation==REPLACE_TEXT{
   let index=self.commands[..self.count].iter().position(|old|
    old.operation==TEXT&&old.x==command.x&&old.y==command.y&&
    old.width==command.width&&old.height==command.height)?;
   command.operation=TEXT;index
  }else{if self.count==COMMAND_LIMIT{return None;}self.count};
  self.commands[index]=command;
  #[cfg(any(test,feature="desktop-terminal"))]
  {
   const _:()=assert!(COMMAND_LIMIT<=8);
   if document{self.document_mask|=1<<index;}else{self.document_mask&=!(1<<index);}
   self.selection_masks[index]=highlight;
  }
  if index==self.count{self.count+=1;}
  Some(Dirty{x:command.x,y:command.y,width:command.width,height:command.height})
 }
 /// Render only the damaged region, retaining all other mapped pixels.
 pub fn raster_canvas(&self, dirty: Dirty, canvas: &mut [u32], stride: usize) -> bool {
  let x = usize::from(dirty.x);
  let y = usize::from(dirty.y);
  let end_x = x + usize::from(dirty.width);
  let end_y = y + usize::from(dirty.height);
  if dirty.width == 0 || dirty.height == 0 || end_x > stride ||
     end_x > usize::from(MAX_EXTENT) || end_y > crate::pixel_protocol::MAX_HEIGHT as usize ||
     end_y.checked_mul(stride).is_none_or(|end| end > canvas.len()) {
   return false;
  }
  for row in y..end_y {
   let start = row * stride;
   // The whole dirty scanline is already bounded by the validated
   // private canvas. Do not replay the retained list for every wire tile.
   self.paint_row(x as u16,row as u16,&mut canvas[start+x..start+end_x]);
  }
  true
 }
 /// Emit canonical RGBA: zero means uncovered, ffRRGGBB means an app pixel.
 /// Replaying all retained commands in the dirty rectangle restores underlying
 /// fills after shorter text, instead of leaving old glyphs on the surface.
 pub fn row(&self,x:u16,y:u16,out:&mut[u32])->bool{
  if out.is_empty()||out.len()>ROW_PIXELS||y as u32>=crate::pixel_protocol::MAX_HEIGHT||
     x as usize+out.len()>MAX_EXTENT as usize{return false;}
  self.paint_row(x,y,out);
  true
 }
 // Internal mapped-canvas path; callers validate geometry before painting.
 // Public row() retains the protocol's tile-size limit.
 fn paint_row(&self,x:u16,y:u16,out:&mut[u32]){
  out.fill(0);
  let start=x as usize;
  let end=start+out.len();
  for (_index,command) in self.commands[..self.count].iter().enumerate(){
   let cy=y as usize;
   let left=command.x as usize;
   let top=command.y as usize;
   if cy<top||cy>=top+command.height as usize{continue;}
   let from=start.max(left);
   let to=end.min(left+command.width as usize);
   if from>=to{continue;}
   let color=0xff00_0000|command.rgb;
   if command.operation==FILL{
    out[from-start..to-start].fill(color);
    continue;
   }
   let ty=cy-top;
   if ty>=14{continue;}
   #[cfg(any(test,feature="desktop-terminal"))]
   {
    let mask=self.selection_masks[_index];
    if mask!=0{
     let first=(from-left)/12;let last=((to-left-1)/12+1).min(22);
     for cell in first..last{
      if mask&(1<<cell)==0{continue;}
      let a=from.max(left+cell*12);let b=to.min(left+(cell+1)*12);
      if a<b{out[a-start..b-start].fill(0xff28557a);}
     }
    }
   }
   // Look up each intersecting glyph once, then paint only its occupied
   // two-pixel runs. Transparent glyph gaps retain preceding commands.
   let first=(from-left)/12;
   let last=((to-left-1)/12+1).min(command.text_len as usize);
   for character in first..last {
    #[cfg(any(test,feature="desktop-terminal"))]
    let bits=if self.document_mask&(1<<_index)!=0{document_row(command.text[character],ty/2)}
        else{shell_row(command.text[character],ty/2)};
    #[cfg(not(any(test,feature="desktop-terminal")))]
    let bits=shell_row(command.text[character],ty/2);
    let glyph_x=left+character*12;
    for column in 0..5 {
     if bits&(1<<(4-column))==0{continue;}
     let run=glyph_x+column*2;
     let a=from.max(run);let b=to.min(run+2);
     if a<b{out[a-start..b-start].fill(color);}
    }
   }
  }
 }
}
fn valid(command:Command,window:u32)->bool{
 matches!(window,1|2)&&command.window==window&&command.width!=0&&command.height!=0&&
 command.within_client(crate::pixel_protocol::MAX_WIDTH,crate::pixel_protocol::MAX_HEIGHT)&&command.rgb<=0xffffff&&
 matches!(command.operation,FILL|TEXT|REPLACE_TEXT)&&
 (command.operation==FILL||((1..=24).contains(&command.text_len)&&
    command.text[..command.text_len as usize].iter().all(|b|(32..=126).contains(b))&&
    command.text_len as u32*12<=command.width as u32&&command.height>=14))
}

#[cfg(test)]
#[test]
fn native_row_tables_preserve_every_canonical_glyph_and_fallback(){
 for byte in 0..=255u8{
  let shell=font5x7::glyph(byte);let document=document_font::glyph(byte);
  for row in 0..7{
   assert_eq!(shell_row(byte,row),shell[row],"shell byte {byte} row {row}");
   assert_eq!(document_row(byte,row),document[row],"document byte {byte} row {row}");
  }
 }
}
