//! Session-only native display tools. No framebuffer mode or input changes.
use super::{LauncherAction as L, LauncherChoice, SceneRow, SettingsPage};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page { Home, Grid, Spotlight }
#[derive(Clone, Copy)]
pub(super) enum Action { GridOff, Grid32, Grid64, SpotlightOff, SpotlightOn }

pub(super) const DISPLAY_INDEX: usize = 6;
pub(super) const DISPLAY_ENTRY: LauncherChoice = ((248,104,100,32),L::Settings(SettingsPage::DisplayTools(Page::Home)),b"TOOLS",b"");
const fn link(x:i32,y:i32,w:i32,page:Page,label:&'static [u8])->LauncherChoice {
    ((x,y,w,28),L::Settings(SettingsPage::DisplayTools(page)),label,b"")
}
const fn button(x:i32,w:i32,a:Action,label:&'static [u8])->LauncherChoice {
    ((x,147,w,28),L::DisplayTool(a),label,b"")
}
const BACK:LauncherChoice=link(32,108,316,Page::Home,b"BACK TO TOOLS");
const HOME:&[LauncherChoice]=&[
    link(32,197,316,Page::Grid,b"WORKSPACE GRID"),
    link(32,159,316,Page::Spotlight,b"WINDOW SPOTLIGHT"),
    ((32,108,316,28),L::Settings(SettingsPage::Display),b"BACK TO DISPLAY",b""),
];
const GRID:&[LauncherChoice]=&[
    button(32,100,Action::GridOff,b"OFF"),button(140,100,Action::Grid32,b"32 PX"),
    button(248,100,Action::Grid64,b"64 PX"),BACK,
];
const SPOT:&[LauncherChoice]=&[
    button(32,153,Action::SpotlightOff,b"OFF"),button(195,153,Action::SpotlightOn,b"ON"),BACK,
];
impl Page {
    pub(super) fn choices(self)->&'static [LauncherChoice]{match self{Self::Home=>HOME,Self::Grid=>GRID,Self::Spotlight=>SPOT}}
    pub(super) fn title(self)->&'static [u8]{match self{Self::Home=>b"DISPLAY TOOLS",Self::Grid=>b"WORKSPACE GRID",Self::Spotlight=>b"WINDOW SPOTLIGHT"}}
}

#[derive(Clone, Copy, Default)]
pub(super) struct State { spacing:u16, spotlight:bool }
impl State {
    pub(super) fn apply(&mut self,action:Action){ match action {
        Action::GridOff=>self.spacing=0,Action::Grid32=>self.spacing=32,Action::Grid64=>self.spacing=64,
        Action::SpotlightOff=>self.spotlight=false,Action::SpotlightOn=>self.spotlight=true,
    } }
    pub(super) fn draw(self,r:&mut SceneRow<'_>,h:i32,page:Page,ink:u32,contrast:bool){match page{
        Page::Home=>r.text(42,h-245,b"SESSION ONLY",ink),
        Page::Grid=>{
            let status:&[u8]=match self.spacing{32=>b"GRID EVERY 32 PIXELS",64=>b"GRID EVERY 64 PIXELS",_=>b"GRID OFF"};
            r.text(42,h-244,status,ink);
            r.text(42,h-218,b"LINES BEHIND WINDOWS",ink);
            r.text(42,h-192,b"DOES NOT SNAP WINDOWS",ink);
        },
        Page::Spotlight=>{
            let status:&[u8]=if !self.spotlight{b"SPOTLIGHT OFF"}else if contrast{b"PAUSED IN HIGH CONTRAST"}else{b"SPOTLIGHT ON"};
            r.text(42,h-244,status,ink);
            r.text(42,h-218,b"DIMS INACTIVE WINDOW",ink);
            r.text(42,h-192,b"DOES NOT CHANGE FOCUS",ink);
        },
    }}
    pub(super) fn grid(self,pixels:&mut[u32],y:u16,height:u16,tone:u32,masks:[u32;3]){
        if self.spacing==0||y<48||y>=height.saturating_sub(42){return;}
        let across=(y-48)%self.spacing==0;
        for (x,pixel) in pixels.iter_mut().enumerate(){
            if across||x%usize::from(self.spacing)==0{*pixel=mix(*pixel,tone,masks);}
        }
    }
    pub(super) fn dim(self,pixels:&mut[u32],row:u16,x:u16,y:u16,w:u16,h:u16,masks:[u32;3]){
        if !self.spotlight||row<y||u32::from(row)>=u32::from(y)+u32::from(h){return;}
        let start=usize::from(x);let end=start+usize::from(w);
        if let Some(span)=pixels.get_mut(start..end){for p in span{*p=mix(*p,0,masks);}}
    }
}
fn mix(a:u32,b:u32,masks:[u32;3])->u32{
    masks.into_iter().fold(a & !(masks[0]|masks[1]|masks[2]),|out,mask|{
        if mask==0 {return out;}
        let shift=mask.trailing_zeros();let a=(a&mask)>>shift;let b=(b&mask)>>shift;
        out|(((a*3+b)/4)<<shift)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const MASKS:[u32;3]=[0xff0000,0xff00,0xff];
    #[test]
    fn grid_is_off_by_default_bounded_and_has_two_spacings(){
        let mut s=State::default();let mut row=[0;128];
        s.grid(&mut row,49,480,0xffffff,MASKS);assert_eq!(row,[0;128]);
        s.apply(Action::Grid32);s.grid(&mut row,49,480,0xffffff,MASKS);assert_eq!(row[32],0x3f3f3f);assert_eq!(row[33],0);
        row.fill(0);s.apply(Action::Grid64);s.grid(&mut row,49,480,0xffffff,MASKS);assert_eq!(row[32],0);assert_eq!(row[64],0x3f3f3f);
        row.fill(0);s.grid(&mut row,438,480,0xffffff,MASKS);assert_eq!(row,[0;128]);
    }
    #[test]
    fn spotlight_only_dims_requested_window_span(){
        let mut s=State::default();let mut row=[0xff8142;8];s.dim(&mut row,60,2,60,3,10,MASKS);
        assert_eq!(row,[0xff8142;8]);s.apply(Action::SpotlightOn);s.dim(&mut row,60,2,60,3,10,MASKS);
        assert_eq!(row,[0xff8142,0xff8142,0xbf6031,0xbf6031,0xbf6031,0xff8142,0xff8142,0xff8142]);
        s.apply(Action::SpotlightOff);s.dim(&mut row,60,2,60,3,10,MASKS);assert_eq!(row[2],0xbf6031);
    }
}
