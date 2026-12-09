//! Session-only native display tools. No framebuffer mode or input changes.
use super::{LauncherAction as L, LauncherChoice, SceneRow, SettingsPage, WindowFrame, resolution_label, bare_decimal};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page { Home, Grid, Spotlight, WorkArea, Overlap }
#[derive(Clone, Copy)]
pub(super) enum Action { GridOff, Grid32, Grid64, SpotlightOff, SpotlightOn, WorkAreaOff, WorkAreaOn }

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
    link(32,125,151,Page::WorkArea,b"WORK AREA"),
    link(195,125,153,Page::Overlap,b"OVERLAP"),
    ((32,96,316,28),L::Settings(SettingsPage::Display),b"BACK TO DISPLAY",b""),
];
const GRID:&[LauncherChoice]=&[
    button(32,100,Action::GridOff,b"OFF"),button(140,100,Action::Grid32,b"32 PX"),
    button(248,100,Action::Grid64,b"64 PX"),BACK,
];
const SPOT:&[LauncherChoice]=&[
    button(32,153,Action::SpotlightOff,b"OFF"),button(195,153,Action::SpotlightOn,b"ON"),BACK,
];
const AREA:&[LauncherChoice]=&[
    button(32,153,Action::WorkAreaOff,b"OFF"),
    button(195,153,Action::WorkAreaOn,b"ON"),
    BACK,
];
const OVERLAP:&[LauncherChoice]=&[BACK];
impl Page {
    pub(super) fn choices(self)->&'static [LauncherChoice]{match self{Self::Home=>HOME,Self::Grid=>GRID,Self::Spotlight=>SPOT,Self::WorkArea=>AREA,Self::Overlap=>OVERLAP}}
    pub(super) fn title(self)->&'static [u8]{match self{Self::Home=>b"DISPLAY TOOLS",Self::Grid=>b"WORKSPACE GRID",Self::Spotlight=>b"WINDOW SPOTLIGHT",Self::WorkArea=>b"WORK AREA GUIDE",Self::Overlap=>b"WINDOW OVERLAP"}}
}

#[derive(Clone, Copy, Default)]
pub(super) struct State { spacing:u16, spotlight:bool, work_area:bool }
impl State {
    pub(super) fn apply(&mut self,action:Action){ match action {
        Action::GridOff=>self.spacing=0,Action::Grid32=>self.spacing=32,Action::Grid64=>self.spacing=64,
        Action::SpotlightOff=>self.spotlight=false,Action::SpotlightOn=>self.spotlight=true,
        Action::WorkAreaOff=>self.work_area=false,Action::WorkAreaOn=>self.work_area=true,
    } }
    pub(super) fn draw(self,r:&mut SceneRow<'_>,h:i32,page:Page,ink:u32,contrast:bool,front:u8,windows:[WindowFrame;2]){match page{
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
        Page::WorkArea=>{
            let status:&[u8]=if !self.work_area{b"WORK AREA GUIDE OFF"}
                else if contrast{b"PAUSED IN HIGH CONTRAST"}else{b"WORK AREA GUIDE ON"};
            r.text(42,h-244,status,ink);
            r.text(42,h-218,b"16 PX INSIDE WORK AREA",ink);
            r.text(42,h-192,b"WINDOWS DO NOT MOVE",ink);
        },
        Page::Overlap=>{
            if let Some((width,height,percent))=overlap(front,windows){
                if width==0||height==0{
                    r.text(42,h-244,b"NO WINDOW OVERLAP",ink);
                }else{
                    let (size,n)=resolution_label(width,height);
                    r.text(42,h-244,&size[..n],ink);
                    let mut status=*b"REAR COVERED        ";
                    let n=13+bare_decimal(percent as u16,&mut status[13..]);
                    status[n..n+4].copy_from_slice(b" PCT");
                    r.text(42,h-218,&status[..n+4],ink);
                }
            }else{r.text(42,h-244,b"NEEDS TWO VISIBLE WINDOWS",ink);}
            r.text(42,h-192,b"WINDOW BOUNDS ONLY",ink);
        },
    }}
    pub(super) fn work_area(self,pixels:&mut[u32],y:u16,height:u16,ink:u32,masks:[u32;3],contrast:bool){
        const INSET:usize=16;
        let top=48+INSET as u16;
        let bottom=height.saturating_sub(43+INSET as u16);
        if !self.work_area||contrast||top>=bottom||y<top||y>bottom||pixels.len()<=INSET*2{return;}
        let right=pixels.len()-1-INSET;
        if y==top||y==bottom{
            for (x,p) in pixels[INSET..=right].iter_mut().enumerate(){
                if (x/4)%2==0||INSET+x==right{*p=mix(*p,ink,masks);}
            }
        }else if ((y-top)/4)%2==0{
            for x in [INSET,right] {pixels[x]=mix(pixels[x],ink,masks);}
        }
    }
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
fn overlap(front:u8,windows:[WindowFrame;2])->Option<(u16,u16,u32)>{
    let (active,rear)=match front {1=>(windows[0],windows[1]),2=>(windows[1],windows[0]),_=>return None};
    if active.minimized||rear.minimized||rear.width==0||rear.height==0{return None;}
    let span=|a:u16,n:u16,b:u16,m:u16| {
        (u32::from(a)+u32::from(n)).min(u32::from(b)+u32::from(m))
            .saturating_sub(u32::from(a.max(b))) as u16
    };
    let w=span(active.x,active.width,rear.x,rear.width);
    let h=span(active.y,active.height,rear.y,rear.height);
    let percent=(u64::from(w)*u64::from(h)*100)/(u64::from(rear.width)*u64::from(rear.height));
    Some((w,h,percent as u32))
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
    #[test]
    fn work_area_default_edges_and_contrast(){
        let mut s=State::default();let mut row=[0;640];
        s.work_area(&mut row,64,480,0xffffff,MASKS,false);
        assert!(row.iter().all(|&p|p==0));
        s.apply(Action::WorkAreaOn);
        for (y,x,a,b) in [(63,16,0,0),(64,16,0x3f3f3f,0x3f3f3f),
                          (65,16,0x3f3f3f,0),(68,16,0,0),(421,16,0x3f3f3f,0x3f3f3f),(422,16,0,0)]{
            row.fill(0);s.work_area(&mut row,y,480,0xffffff,MASKS,false);
            assert_eq!([row[x],row[x+1],row[0]],[a,b,0]);
        }
        row.fill(0);s.work_area(&mut row,64,480,0xffffff,MASKS,true);
        assert!(row.iter().all(|&p|p==0));
        s.apply(Action::WorkAreaOff);
        s.work_area(&mut row,64,480,0xffffff,MASKS,false);
        assert!(row.iter().all(|&p|p==0));
    }
    #[test]
    fn compact_settings_guide_has_keyboard_and_pointer_routes_without_moving_windows(){
        use super::super::Manager;
        let mut raw=[0u8;64];
        raw[..4].copy_from_slice(b"IWM1");
        raw[4]=1;
        raw[8..10].copy_from_slice(&640u16.to_le_bytes());
        raw[10..12].copy_from_slice(&480u16.to_le_bytes());
        raw[12]=2;
        for (at,x,y) in [(16,45u16,75u16),(32,240,150)] {
            for (offset,value) in [(0,x),(2,y),(4,320u16),(6,240u16)] {
                raw[at+offset..at+offset+2].copy_from_slice(&value.to_le_bytes());
            }
            raw[at+8]=1;
        }
        let mut manager=Manager::new(&raw).unwrap();
        manager.open_settings();
        manager.activate_launcher_choice(1);
        manager.activate_launcher_choice(DISPLAY_INDEX);
        assert!(manager.settings==Some(SettingsPage::DisplayTools(Page::Home)));
        let before=manager.frame.windows;
        for _ in 0..3 { manager.control(b"K\t").unwrap(); }
        manager.control(b"K\n").unwrap();
        assert!(manager.settings==Some(SettingsPage::DisplayTools(Page::WorkArea)));
        let render=|m:&Manager|{
            let mut pixels=[0u32;640];
            m.render_row(65,&mut pixels,MASKS,|_,_,_|Some(())).unwrap();
            pixels
        };
        let off=render(&manager);
        for _ in 0..2 { manager.control(b"K\t").unwrap(); }
        manager.control(b"K\n").unwrap();
        let on=render(&manager);
        assert_ne!(on[623],off[623]);
        assert_eq!(on[624],off[624]);
        // Back, then choose Window Overlap using the real pointer handler.
        for (x,y) in [(90,380),(220,365)] {
            for button in [3,2] {
                manager.control(&[b'M',x,0,y as u8,(y>>8) as u8,button]).unwrap();
            }
        }
        assert!(manager.settings==Some(SettingsPage::DisplayTools(Page::Overlap)));
        assert_eq!(manager.frame.windows,before);
        assert_eq!(manager.front(),2);
        assert_eq!(overlap(manager.front(),manager.frame.windows),Some((125,165,26)));
    }
    #[test]
    fn overlap_rear_percentage_respects_focus_minimize_and_touching_edges(){
        let a=WindowFrame{x:40,y:60,width:300,height:200,minimized:false};
        let b=WindowFrame{x:190,y:60,width:200,height:100,minimized:false};
        assert_eq!(overlap(1,[a,b]),Some((150,100,75)));
        assert_eq!(overlap(2,[a,b]),Some((150,100,25)));
        assert_eq!(overlap(2,[a,WindowFrame{x:340,..b}]),Some((0,100,0)));
        assert_eq!(overlap(1,[a,WindowFrame{minimized:true,..b}]),None);
        assert_eq!(overlap(0,[a,b]),None);
        let max=WindowFrame{x:1,y:1,width:u16::MAX,height:u16::MAX,minimized:false};
        assert_eq!(overlap(2,[max,max]),Some((u16::MAX,u16::MAX,100)));
    }
}
