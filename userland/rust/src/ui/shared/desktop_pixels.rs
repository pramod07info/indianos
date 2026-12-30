//! Ring-3 command retention and private pixel-row rasterization.
//! The same pure implementation is used by the app and host integration tests.
use crate::gui_protocol::{Command,COMMAND_LIMIT,FILL,TEXT,REPLACE_TEXT};
#[path="../../../../../rust/kernel_core/src/font5x7.rs"]
mod font5x7;
pub const MAX_EXTENT:u16=crate::pixel_protocol::MAX_WIDTH as u16;
pub const ROW_PIXELS:usize=crate::pixel_protocol::TILE_PIXELS as usize;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Dirty{pub x:u16,pub y:u16,pub width:u16,pub height:u16}
#[derive(Clone,Copy)]
pub struct State{window:u32,commands:[Command;COMMAND_LIMIT],count:usize}
impl State{
 pub const fn new(window:u32)->Self{Self{window,commands:[Command::EMPTY;COMMAND_LIMIT],count:0}}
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
 pub fn prepare(&mut self,wire:&[u8;64])->Option<Dirty>{
  let mut command=Command::parse(wire).ok()?;
  if !valid(command,self.window){return None;}
  let index=if command.operation==REPLACE_TEXT{
   let index=self.commands[..self.count].iter().position(|old|
    old.operation==TEXT&&old.x==command.x&&old.y==command.y&&
    old.width==command.width&&old.height==command.height)?;
   command.operation=TEXT;index
  }else{if self.count==COMMAND_LIMIT{return None;}self.count};
  self.commands[index]=command;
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
  for command in &self.commands[..self.count]{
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
   // Look up each intersecting glyph once, then paint only its occupied
   // two-pixel runs. Transparent glyph gaps retain preceding commands.
   let first=(from-left)/12;
   let last=((to-left-1)/12+1).min(command.text_len as usize);
   for character in first..last {
    let bits=font5x7::glyph(command.text[character])[ty/2];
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
