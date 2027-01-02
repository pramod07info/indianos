//! Session-only native display tools. No framebuffer mode or input changes.
use super::{LauncherAction as L, LauncherChoice, SceneRow, SettingsPage, WindowFrame, resolution_label, bare_decimal};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page { Home, Grid, Spotlight, WorkArea, Overlap, #[cfg(not(feature="slint-about"))] OverlapDetails, #[cfg(not(feature="slint-about"))] WorkspaceUsage, #[cfg(not(feature="slint-about"))] Presets, #[cfg(not(feature="slint-about"))] Review(Preset), #[cfg(not(feature="slint-about"))] RedoReview, #[cfg(not(feature="slint-about"))] UndoReview }
#[derive(Clone, Copy)]
pub(super) enum Action { GridOff, Grid32, Grid64, #[cfg(not(feature="slint-about"))] Grid16, SpotlightOff, SpotlightOn, WorkAreaOff, WorkAreaOn,
    #[cfg(not(feature="slint-about"))] ResetAll,
    #[cfg(not(feature="slint-about"))] UndoReset,
    #[cfg(not(feature="slint-about"))] ApplyPreset(Preset),
    #[cfg(not(feature="slint-about"))] RedoReset,
}

#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Preset { Focus, Grid, Quiet, Fine }
#[cfg(not(feature="slint-about"))]
impl Preset {
    const fn values(self)->(u16,bool,bool){match self{
        Self::Focus=>(0,true,true),Self::Grid=>(32,false,true),Self::Quiet=>(0,false,false),Self::Fine=>(16,false,true),
    }}
    const fn label(self)->&'static [u8]{match self{
        Self::Focus=>b"FOCUS WORK",Self::Grid=>b"GRID WORK",Self::Quiet=>b"CLEAR AIDS",Self::Fine=>b"FINE WORK",
    }}
    const fn index(self)->usize{match self{Self::Focus=>0,Self::Grid=>1,Self::Quiet=>2,Self::Fine=>6}}
}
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
    #[cfg(feature="slint-about")]
    ((32,96,316,28),L::Settings(SettingsPage::Display),b"BACK TO DISPLAY",b""),
    #[cfg(not(feature="slint-about"))]
    ((32,96,100,28),L::Settings(SettingsPage::Display),b"BACK",b""),
    #[cfg(not(feature="slint-about"))]
    ((140,96,100,28),L::DisplayTool(Action::ResetAll),b"RESET",b""),
    #[cfg(not(feature="slint-about"))]
    ((248,96,100,28),L::DisplayTool(Action::UndoReset),b"UNDO",b""),
    #[cfg(not(feature="slint-about"))]
    ((32,66,316,22),L::Settings(SettingsPage::DisplayTools(Page::Presets)),b"DISPLAY PRESETS",b""),
];
const GRID:&[LauncherChoice]=&[
    button(32,100,Action::GridOff,b"OFF"),button(140,100,Action::Grid32,b"32 PX"),
    button(248,100,Action::Grid64,b"64 PX"),
    #[cfg(not(feature="slint-about"))]
    ((195,108,153,28),L::DisplayTool(Action::Grid16),b"16 PX",b""),
    #[cfg(not(feature="slint-about"))]
    link(32,108,153,Page::Home,b"BACK"),
    #[cfg(feature="slint-about")]
    BACK,
];
const SPOT:&[LauncherChoice]=&[
    button(32,153,Action::SpotlightOff,b"OFF"),button(195,153,Action::SpotlightOn,b"ON"),BACK,
];
const AREA:&[LauncherChoice]=&[
    button(32,153,Action::WorkAreaOff,b"OFF"),
    button(195,153,Action::WorkAreaOn,b"ON"),
    BACK,
];
#[cfg(feature="slint-about")]
const OVERLAP:&[LauncherChoice]=&[BACK];
#[cfg(not(feature="slint-about"))]
const OVERLAP:&[LauncherChoice]=&[
    link(32,108,128,Page::Home,b"BACK"),
    link(250,108,98,Page::OverlapDetails,b"DETAILS"),
    link(166,108,78,Page::WorkspaceUsage,b"USAGE"),
];
#[cfg(not(feature="slint-about"))]
const WORKSPACE_USAGE:&[LauncherChoice]=&[
    link(32,108,153,Page::Overlap,b"BACK"),
    ((195,108,153,28),L::OpenOrganizer,b"ARRANGE",b""),
];
#[cfg(not(feature="slint-about"))]
const OVERLAP_DETAILS:&[LauncherChoice]=&[
    link(32,108,153,Page::Overlap,b"BACK"),
    ((195,108,153,28),L::OpenOrganizer,b"ARRANGE",b""),
];
pub(super) fn returning_from_overlap_details(from:Option<SettingsPage>,to:SettingsPage)->bool{
    #[cfg(not(feature="slint-about"))]
    {from==Some(SettingsPage::DisplayTools(Page::OverlapDetails))&&to==SettingsPage::DisplayTools(Page::Overlap)}
    #[cfg(feature="slint-about")]
    {let _=(from,to);false}
}
#[cfg(not(feature="slint-about"))]
const PRESETS:&[LauncherChoice]=&[
    link(32,197,316,Page::Review(Preset::Focus),b"FOCUS WORK"),
    link(32,159,153,Page::Review(Preset::Grid),b"GRID WORK"),
    link(32,125,153,Page::Review(Preset::Quiet),b"CLEAR AIDS"),
    link(32,96,153,Page::Home,b"BACK"),
    link(195,96,153,Page::RedoReview,b"REDO REVIEW"),
    link(195,125,153,Page::UndoReview,b"UNDO REVIEW"),
    link(195,159,153,Page::Review(Preset::Fine),b"FINE WORK"),
];
#[cfg(not(feature="slint-about"))]
const fn review(p:Preset)->[LauncherChoice;2]{
    [link(32,96,153,Page::Presets,b"CANCEL"),
     ((195,96,153,28),L::DisplayTool(Action::ApplyPreset(p)),b"APPLY",b"")]
}
#[cfg(not(feature="slint-about"))]
const FOCUS_REVIEW:[LauncherChoice;2]=review(Preset::Focus);
#[cfg(not(feature="slint-about"))]
const GRID_REVIEW:[LauncherChoice;2]=review(Preset::Grid);
#[cfg(not(feature="slint-about"))]
const QUIET_REVIEW:[LauncherChoice;2]=review(Preset::Quiet);
#[cfg(not(feature="slint-about"))]
const FINE_REVIEW:[LauncherChoice;2]=review(Preset::Fine);
#[cfg(not(feature="slint-about"))]
const REDO_REVIEW:[LauncherChoice;2]=[
    link(32,96,153,Page::Presets,b"CANCEL"),
    ((195,96,153,28),L::DisplayTool(Action::RedoReset),b"APPLY",b""),
];
#[cfg(not(feature="slint-about"))]
const UNDO_REVIEW:[LauncherChoice;2]=[
    link(32,96,153,Page::Presets,b"CANCEL"),
    ((195,96,153,28),L::DisplayTool(Action::UndoReset),b"APPLY",b""),
];
#[cfg(not(feature="slint-about"))]
pub(super) fn preset_focus(from:Option<SettingsPage>,to:SettingsPage)->Option<usize>{
    match (from,to){
        (_,SettingsPage::DisplayTools(Page::Review(_)|Page::RedoReview|Page::UndoReview|Page::WorkspaceUsage))=>Some(0),
        (Some(SettingsPage::DisplayTools(Page::WorkspaceUsage)),SettingsPage::DisplayTools(Page::Overlap))=>Some(2),
        (Some(SettingsPage::DisplayTools(Page::RedoReview)),SettingsPage::DisplayTools(Page::Presets))=>Some(4),
        (Some(SettingsPage::DisplayTools(Page::UndoReview)),SettingsPage::DisplayTools(Page::Presets))=>Some(5),
        (Some(SettingsPage::DisplayTools(Page::Review(p))),SettingsPage::DisplayTools(Page::Presets))=>Some(p.index()),
        (Some(SettingsPage::DisplayTools(Page::Presets)),SettingsPage::DisplayTools(Page::Home))=>Some(7),
        _=>None,
    }
}
#[cfg(not(feature="slint-about"))]
pub(super) fn applied_focus(preset:Preset)->(SettingsPage,usize){
    (SettingsPage::DisplayTools(Page::Presets),preset.index())
}
impl Page {
    pub(super) fn choices(self)->&'static [LauncherChoice]{match self{Self::Home=>HOME,Self::Grid=>GRID,Self::Spotlight=>SPOT,Self::WorkArea=>AREA,Self::Overlap=>OVERLAP,#[cfg(not(feature="slint-about"))] Self::OverlapDetails=>OVERLAP_DETAILS,
        #[cfg(not(feature="slint-about"))] Self::WorkspaceUsage=>WORKSPACE_USAGE,
        #[cfg(not(feature="slint-about"))] Self::Presets=>PRESETS,
        #[cfg(not(feature="slint-about"))] Self::Review(p)=>match p{Preset::Focus=>&FOCUS_REVIEW,Preset::Grid=>&GRID_REVIEW,Preset::Quiet=>&QUIET_REVIEW,Preset::Fine=>&FINE_REVIEW},
        #[cfg(not(feature="slint-about"))] Self::RedoReview=>&REDO_REVIEW,
        #[cfg(not(feature="slint-about"))] Self::UndoReview=>&UNDO_REVIEW,
    }}
    pub(super) fn title(self)->&'static [u8]{match self{Self::Home=>b"DISPLAY TOOLS",Self::Grid=>b"WORKSPACE GRID",Self::Spotlight=>b"WINDOW SPOTLIGHT",Self::WorkArea=>b"WORK AREA GUIDE",Self::Overlap=>b"WINDOW OVERLAP",#[cfg(not(feature="slint-about"))] Self::OverlapDetails=>b"OVERLAP DETAILS",
        #[cfg(not(feature="slint-about"))] Self::WorkspaceUsage=>b"WORK AREA USAGE",
        #[cfg(not(feature="slint-about"))] Self::Presets=>b"DISPLAY PRESETS",
        #[cfg(not(feature="slint-about"))] Self::Review(_)|Self::RedoReview|Self::UndoReview=>b"DISPLAY REVIEW",
    }}
}

#[derive(Clone, Copy, Default)]
pub(super) struct State { spacing:u16, spotlight:bool, work_area:bool,
    #[cfg(not(feature="slint-about"))] reset_undo:Option<(u16,bool,bool)>,
    #[cfg(not(feature="slint-about"))] reset_redo:Option<(u16,bool,bool)>,
}
impl State {
    #[cfg(not(feature="slint-about"))]
    fn values(self)->(u16,bool,bool){(self.spacing,self.spotlight,self.work_area)}
    #[cfg(not(feature="slint-about"))]
    pub(super) fn enabled(self,action:Action)->bool{match action{
        Action::ResetAll=>self.values()!=(0,false,false),
        Action::UndoReset=>self.reset_undo.is_some(),
        Action::RedoReset=>self.reset_redo.is_some(),
        _=>true,
    }}
    pub(super) fn apply(&mut self,action:Action){
        #[cfg(not(feature="slint-about"))]
        let before=self.values();
        match action {
        Action::GridOff=>self.spacing=0,Action::Grid32=>self.spacing=32,Action::Grid64=>self.spacing=64,
        #[cfg(not(feature="slint-about"))] Action::Grid16=>self.spacing=16,
        Action::SpotlightOff=>self.spotlight=false,Action::SpotlightOn=>self.spotlight=true,
        Action::WorkAreaOff=>self.work_area=false,Action::WorkAreaOn=>self.work_area=true,
        #[cfg(not(feature="slint-about"))]
        Action::ResetAll=>{
            if self.enabled(action){self.reset_undo=Some(before);self.reset_redo=None;(self.spacing,self.spotlight,self.work_area)=(0,false,false);}
            return;
        },
        #[cfg(not(feature="slint-about"))]
        Action::UndoReset=>{
            if let Some(values)=self.reset_undo.take(){self.reset_redo=Some(before);(self.spacing,self.spotlight,self.work_area)=values;}
            return;
        },
        #[cfg(not(feature="slint-about"))]
        Action::ApplyPreset(p)=>{
            let next=p.values();
            if before!=next{self.reset_undo=Some(before);self.reset_redo=None;(self.spacing,self.spotlight,self.work_area)=next;}
            return;
        },
        #[cfg(not(feature="slint-about"))]
        Action::RedoReset=>{
            if let Some(values)=self.reset_redo.take(){self.reset_undo=Some(before);(self.spacing,self.spotlight,self.work_area)=values;}
            return;
        },
    }
    // A real later edit supersedes a reset; selecting the same value does not.
    #[cfg(not(feature="slint-about"))]
    if before!=self.values(){self.reset_undo=None;self.reset_redo=None;}
    }

    pub(super) fn draw(self,r:&mut SceneRow<'_>,h:i32,page:Page,ink:u32,contrast:bool,front:u8,windows:[WindowFrame;2],_screen_width:u16,large:bool){
        // Shared live data and policy; only the raster lane changes.
        let mut show=|x,off,large_x,large_off,span,text:&[u8]|{
            #[cfg(not(feature="slint-about"))]
            if large{super::dock_quick::fitted_label(r,large_x,h-large_off,span,text,true,ink);return;}
            #[cfg(feature="slint-about")] let _=(large,large_x,large_off,span);
            r.text(x,h-off,text,ink);
        };
        match page{
        #[cfg(feature="slint-about")]
        Page::Home=>show(42,245,42,245,304,b"SESSION ONLY"),
        #[cfg(not(feature="slint-about"))]
        Page::Home=>{
            let grid:&[u8]=match self.spacing{16=>b"GRID 16",32=>b"GRID 32",64=>b"GRID 64",_=>b"GRID OFF"};
            show(42,251,42,260,144,grid);
            show(162,251,190,260,156,if !self.spotlight{b"SPOT OFF"}else if contrast{b"SPOT PAUSED"}else{b"SPOT ON"});
            show(42,229,42,237,144,if !self.work_area{b"AREA OFF"}else if contrast{b"AREA PAUSED"}else{b"AREA ON"});
            show(198,229,190,237,156,if self.reset_undo.is_some(){b"UNDO READY"}else if self.reset_redo.is_some(){b"REDO READY"}else{b"SESSION ONLY"});
        },
        #[cfg(not(feature="slint-about"))]
        Page::Presets=>{
            show(42,251,42,260,304,b"PREVIEW BEFORE APPLY");
            show(42,229,42,237,304,if self.reset_undo.is_some(){b"UNDO READY".as_slice()}else if self.reset_redo.is_some(){b"REDO READY".as_slice()}else{b"SESSION ONLY"});
        },
        #[cfg(not(feature="slint-about"))]
        Page::Review(_)|Page::RedoReview|Page::UndoReview=>{
            let old=self.values();
            let (label,next)=match page {
                Page::Review(p)=>(p.label(),p.values()),
                Page::UndoReview=>match self.reset_undo { Some(next)=>(b"UNDO DISPLAY".as_slice(),next),None=>return },
                Page::RedoReview=>match self.reset_redo { Some(next)=>(b"REDO DISPLAY".as_slice(),next),None=>return },
                _=>return,
            };
            show(42,251,42,260,304,label);
            show(138,229,138,237,90,b"NOW");show(228,229,238,237,108,b"NEXT");
            let grid=|v|match v{16=>b"16 PX".as_slice(),32=>b"32 PX",64=>b"64 PX",_=>b"OFF"};
            let on=|v|if v{b"ON".as_slice()}else{b"OFF"};
            for (i,(label,from,to)) in [(b"GRID".as_slice(),grid(old.0),grid(next.0)),
                (b"SPOT",on(old.1),on(next.1)),(b"AREA",on(old.2),on(next.2))].into_iter().enumerate(){
                let off=205-24*i as i32;let enlarged=214-23*i as i32;show(42,off,42,enlarged,90,label);
                show(138,off,138,enlarged,90,from);show(228,off,238,enlarged,108,to);
            }
            show(42,130,42,145,304,if contrast{b"SPOT AREA PAUSED IN HC".as_slice()}else{b"NO WINDOW MOVEMENT"});
        },
        Page::Grid=>{
            let status:&[u8]=match self.spacing{#[cfg(not(feature="slint-about"))] 16=>b"GRID EVERY 16 PIXELS",32=>b"GRID EVERY 32 PIXELS",64=>b"GRID EVERY 64 PIXELS",_=>b"GRID OFF"};
            show(42,244,42,255,304,status);
            show(42,218,42,232,304,b"LINES BEHIND WINDOWS");
            show(42,192,42,209,304,b"DOES NOT SNAP WINDOWS");
        },
        Page::Spotlight=>{
            let status:&[u8]=if !self.spotlight{b"SPOTLIGHT OFF"}else if contrast{b"PAUSED IN HIGH CONTRAST"}else{b"SPOTLIGHT ON"};
            show(42,244,42,255,304,status);
            show(42,218,42,232,304,b"DIMS INACTIVE WINDOW");
            show(42,192,42,209,304,b"DOES NOT CHANGE FOCUS");
        },
        Page::WorkArea=>{
            let status:&[u8]=if !self.work_area{b"WORK AREA GUIDE OFF"}
                else if contrast{b"PAUSED IN HIGH CONTRAST"}else{b"WORK AREA GUIDE ON"};
            show(42,244,42,255,304,status);
            show(42,218,42,232,304,b"16 PX INSIDE WORK AREA");
            show(42,192,42,209,304,b"WINDOWS DO NOT MOVE");
        },
        Page::Overlap=>{
            if let Some((width,height,percent))=overlap(front,windows){
                if width==0||height==0{
                    show(42,244,42,255,304,b"NO WINDOW OVERLAP");
                }else{
                    let (size,n)=resolution_label(width,height);
                    show(42,244,42,255,304,&size[..n]);
                    let mut status=*b"REAR COVERED        ";
                    let n=13+bare_decimal(percent as u16,&mut status[13..]);
                    status[n..n+4].copy_from_slice(b" PCT");
                    show(42,218,42,232,304,&status[..n+4]);
                }
            }else{show(42,244,42,255,304,b"NEEDS TWO VISIBLE WINDOWS");}
            #[cfg(feature="slint-about")]
            show(42,192,42,209,304,b"WINDOW BOUNDS ONLY");
            #[cfg(not(feature="slint-about"))]
            {
                // The diagram is a live, read-only view, not a drag target.
                show(42,192,42,209,304,b"FRONT SOLID REAR DASH");
                draw_window_map(r,h,ink,front,windows,_screen_width);
            }
        },
        #[cfg(not(feature="slint-about"))]
        Page::WorkspaceUsage=>{
            if let Some((total,used,free,percent))=workspace_usage(_screen_width,h as u16,windows){
                for (i,(label,value)) in [(b"AREA PX".as_slice(),total),(b"USED PX",used),(b"FREE PX",free),(b"USED PCT",percent)].into_iter().enumerate(){
                    let off=248-25*i as i32;let enlarged=260-23*i as i32;
                    show(42,off,42,enlarged,144,label);
                    let (digits,n)=super::desktop_capacity::decimal(u64::from(value));
                    show(186,off,190,enlarged,156,&digits[..n]);
                }
                show(42,150,42,155,304,b"WINDOW BOUNDS ONLY");
            }else{show(42,244,42,255,304,b"AREA UNAVAILABLE");}
        },
        #[cfg(not(feature="slint-about"))]
        Page::OverlapDetails=>{
            if let Some((covered,visible,total))=rear_areas(front,windows){
                let (front_app,rear_app)=if front==1{(b"FILES".as_slice(),b"TERMINAL".as_slice())}
                    else{(b"TERMINAL".as_slice(),b"FILES".as_slice())};
                show(42,248,42,260,144,b"FRONT");show(138,248,190,260,156,front_app);
                show(42,228,42,237,144,b"REAR");show(138,228,190,237,156,rear_app);
                for (i,(label,area)) in [(b"COVERED".as_slice(),covered),(b"UNCOVERED",visible),(b"REAR TOTAL",total)].into_iter().enumerate(){
                    let off=210-20*i as i32;let enlarged=214-23*i as i32;
                    show(42,off,42,enlarged,144,label);
                    let (digits,n)=super::desktop_capacity::decimal(u64::from(area));
                    show(186,off,190,enlarged,156,&digits[..n]);
                }
                show(42,150,42,145,304,b"PIXELS OF WINDOW BOUNDS");
            }else{
                show(42,244,42,255,304,b"NEEDS TWO VISIBLE WINDOWS");
                show(42,218,42,232,304,b"NO REAR AREA REPORTED");
            }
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
        #[cfg(not(feature="slint-about"))]
        {
            if across {
                for pixel in pixels.iter_mut(){*pixel=mix(*pixel,tone,masks);}
            }else{
                // Visit just the visible vertical lines, never every
                // background pixel with a dynamic modulo.
                for pixel in pixels.iter_mut().step_by(usize::from(self.spacing)){
                    *pixel=mix(*pixel,tone,masks);
                }
            }
        }
        #[cfg(feature="slint-about")]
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
// Bounds are normalized independently to a fixed compact diagram, rather
// than claiming physical dimensions. Clip before scaling and preserve a
// one-pixel outline for every nonempty visible window.
#[cfg(not(feature="slint-about"))]
fn map_rect(w:WindowFrame,screen_width:u16,screen_height:u16,left:i32,diagram_width:i32)->Option<(i32,i32,i32,i32)>{
    if w.minimized||screen_width==0||screen_height==0||diagram_width<5{return None;}
    let range=|start:u16,len:u16,limit:u16,pixels:u32|{
        let a=u32::from(start).min(u32::from(limit));
        let b=(u32::from(start)+u32::from(len)).min(u32::from(limit));
        if b<=a{return None;}
        let n=u32::from(limit);
        let first=a*pixels/n;
        let end=(b*pixels+n-1)/n;
        Some((first as i32,end as i32))
    };
    let (x1,x2)=range(w.x,w.width,screen_width,(diagram_width-4) as u32)?;
    let (y1,y2)=range(w.y,w.height,screen_height,62)?;
    Some((x1+left+2,y1,x2-x1,y2-y1))
}

#[cfg(not(feature="slint-about"))]
fn draw_window_map(r:&mut SceneRow<'_>,h:i32,ink:u32,front:u8,windows:[WindowFrame;2],width:u16){
    draw_window_map_at(r,42,h-175,294,ink,front,windows,width,h as u16);
}

#[cfg(not(feature="slint-about"))]
pub(super) fn draw_window_map_at(r:&mut SceneRow<'_>,left:i32,top:i32,diagram_width:i32,ink:u32,front:u8,windows:[WindowFrame;2],width:u16,height:u16){
    if r.y<top||r.y>=top+66||diagram_width<5{return;}
    // Shared normalized renderer: complete display border, clipped interior.
    r.fill(left,top,diagram_width,1,ink);r.fill(left,top+65,diagram_width,1,ink);
    r.fill(left,top,1,66,ink);r.fill(left+diagram_width-1,top,1,66,ink);
    for index in match front {1=>[1,0],2=>[0,1],_=>return}{
        if let Some((x,y,w,hh))=map_rect(windows[index],width,height,left,diagram_width){
            let y=top+2+y;
            if r.y<y||r.y>=y+hh{continue;}
            let active=index+1==usize::from(front);
            let edge=r.y==y||r.y==y+hh-1;
            if active{
                if edge {r.fill(x,r.y,w,1,ink);}
                else {r.fill(x,r.y,1,1,ink);r.fill(x+w-1,r.y,1,1,ink);}
            } else if edge {
                for col in (0..w).step_by(4){r.fill(x+col,r.y,2.min(w-col),1,ink);}
            } else if (r.y-y)%4<2 {
                r.fill(x,r.y,1,1,ink);r.fill(x+w-1,r.y,1,1,ink);
            }
        }
    }
}

pub(super) fn overlap(front:u8,windows:[WindowFrame;2])->Option<(u16,u16,u32)>{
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
// Reuse the same intersection as the map; count geometry, not opacity,
 // overlays, contents or physical display pixels.
#[cfg(not(feature="slint-about"))]
fn rear_areas(front:u8,windows:[WindowFrame;2])->Option<(u32,u32,u32)>{
    let (w,h,_)=overlap(front,windows)?;
    let rear=windows[usize::from(2-front)];
    let total=u32::from(rear.width)*u32::from(rear.height);
    let covered=u32::from(w)*u32::from(h);
    Some((covered,total.checked_sub(covered)?,total))
}
/// Count the union of visible window bounds clipped to the usable work
/// area (not content, transient overlays or detected physical pixels).
#[cfg(not(feature="slint-about"))]
pub(super) fn workspace_usage(width:u16,height:u16,windows:[WindowFrame;2])->Option<(u32,u32,u32,u32)>{
    let bottom=u32::from(height.checked_sub(42)?);
    let total=u32::from(width).checked_mul(bottom.checked_sub(48)?)?;
    if total==0{return None;}
    let bounds=|w:WindowFrame|{
        let left=u32::from(w.x).min(u32::from(width));
        let top=u32::from(w.y).clamp(48,bottom);
        let right=(u32::from(w.x)+u32::from(w.width)).min(u32::from(width));
        let end=(u32::from(w.y)+u32::from(w.height)).clamp(48,bottom);
        if w.minimized{(left,top,left,top)}else{(left,top,right,end)}
    };
    let area=|(l,t,r,b):(u32,u32,u32,u32)|r.saturating_sub(l)*b.saturating_sub(t);
    let a=bounds(windows[0]);let b=bounds(windows[1]);
    let common=area((a.0.max(b.0),a.1.max(b.1),a.2.min(b.2),a.3.min(b.3)));
    let used=area(a).checked_sub(common)?.checked_add(area(b))?;
    let free=total.checked_sub(used)?;
    let percent=(u64::from(used)*100/u64::from(total)) as u32;
    Some((total,used,free,percent))
}
/// Shared caption for the actual live and proposed work-area maps.
#[cfg(not(feature="slint-about"))]
pub(super) fn free_caption(width:u16,height:u16,windows:Option<[WindowFrame;2]>)->([u8;20],usize){
    let mut label=[b' ';20];label[..8].copy_from_slice(b"FREE PX ");
    let n=if let Some((_,_,free,_))=windows.and_then(|w|workspace_usage(width,height,w)){
        let (digits,n)=super::desktop_capacity::decimal(u64::from(free));
        label[8..8+n].copy_from_slice(&digits[..n]);8+n
    }else{label[8..12].copy_from_slice(b"NONE");12};
    (label,n)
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
    fn grid_is_off_by_default_bounded_and_has_exact_spacings(){
        let mut s=State::default();let mut row=[0;128];
        s.grid(&mut row,49,480,0xffffff,MASKS);assert_eq!(row,[0;128]);
        s.apply(Action::Grid32);s.grid(&mut row,49,480,0xffffff,MASKS);assert_eq!(row[32],0x3f3f3f);assert_eq!(row[33],0);
        row.fill(0);s.apply(Action::Grid64);s.grid(&mut row,49,480,0xffffff,MASKS);assert_eq!(row[32],0);assert_eq!(row[64],0x3f3f3f);
        #[cfg(not(feature="slint-about"))]
        {row.fill(0);s.apply(Action::Grid16);s.grid(&mut row,49,480,0xffffff,MASKS);
         assert_eq!(row[16],0x3f3f3f);assert_eq!(row[17],0);assert_eq!(row[48],0x3f3f3f);}
        row.fill(0);s.grid(&mut row,438,480,0xffffff,MASKS);assert_eq!(row,[0;128]);
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn fine_work_preset_reuses_exact_atomic_preview_and_recovery(){
        let mut state=State::default();state.apply(Action::Grid64);state.apply(Action::SpotlightOn);
        let original=state.values();
        assert_eq!(Preset::Fine.values(),(16,false,true));
        assert_eq!(Preset::Fine.label(),b"FINE WORK");
        assert_eq!(Preset::Fine.index(),6);
        assert!(applied_focus(Preset::Fine)==(SettingsPage::DisplayTools(Page::Presets),6));
        state.apply(Action::ApplyPreset(Preset::Fine));assert_eq!(state.values(),(16,false,true));
        state.apply(Action::ApplyPreset(Preset::Fine));assert!(state.enabled(Action::UndoReset));
        state.apply(Action::UndoReset);assert_eq!(state.values(),original);
        state.apply(Action::RedoReset);assert_eq!(state.values(),(16,false,true));
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn fine_grid_survives_reset_undo_redo_and_preset_recovery(){
        let mut s=State::default();s.apply(Action::Grid16);
        assert_eq!(s.values(),(16,false,false));
        s.apply(Action::ResetAll);assert_eq!(s.values(),(0,false,false));
        s.apply(Action::UndoReset);assert_eq!(s.values(),(16,false,false));
        s.apply(Action::RedoReset);assert_eq!(s.values(),(0,false,false));
        s.apply(Action::UndoReset);s.apply(Action::ApplyPreset(Preset::Grid));
        assert_eq!(s.values(),(32,false,true));s.apply(Action::UndoReset);
        assert_eq!(s.values(),(16,false,false));
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn native_grid_stride_matches_every_original_pixel_and_reserved_bits(){
        for width in [0usize,1,15,16,17,31,32,33,63,64,65,640,1280,1600]{
            for height in [40u16,90,480,800,1600]{
                for y in [0,47,48,49,79,80,111,112,height.saturating_sub(43),height.saturating_sub(42),height]{
                    for spacing in [0,16,32,64]{
                        let mut s=State::default();s.spacing=spacing;
                        for masks in [[0xff0000,0xff00,0xff],[0xff,0xff00,0xff0000],[0xff000000,0xff0000,0xff00]]{
                            let mut row:Vec<u32>=(0..width).map(|i|0xb1432578u32.wrapping_mul(i as u32+1)).collect();
                            let mut reference=row.clone();
                            let tone=0x7fc18532;
                            if spacing!=0&&y>=48&&y<height.saturating_sub(42){
                                for (x,pixel) in reference.iter_mut().enumerate(){
                                    if (y-48)%spacing==0||x%usize::from(spacing)==0{
                                        *pixel=mix(*pixel,tone,masks);
                                    }
                                }
                            }
                            s.grid(&mut row,y,height,tone,masks);
                            assert_eq!(row,reference,"{width}x{height} row {y} grid {spacing} masks {masks:?}");
                        }
                    }
                }
            }
        }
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
        #[cfg(not(feature="slint-about"))]
        {
            // This must be the actual Settings render path, not merely the
            // isolated map helper. Clicking inside the map is never a move.
            manager.control(&[b'M',244,1,200,0,2]).unwrap();
            for y in [305,370] {
                let mut pixels=[0u32;640];
                manager.render_row(y,&mut pixels,MASKS,|_,_,_|Some(())).unwrap();
                assert!(pixels[42..336].iter().all(|&p|p==0x263550));
            }
            for button in [3,2] {
                manager.control(&[b'M',190,0,84,1,button]).unwrap();
            }
            assert_eq!(manager.frame.windows,before);
            assert_eq!(manager.front(),2);
            assert!(manager.settings==Some(SettingsPage::DisplayTools(Page::Overlap)));
        }
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn live_map_clips_and_marks_front_solid_rear_dashed(){
        let a=WindowFrame{x:0,y:0,width:320,height:240,minimized:false};
        let b=WindowFrame{x:320,y:240,width:320,height:240,minimized:false};
        assert_eq!(map_rect(a,640,480,42,294),Some((44,0,145,31)));
        assert_eq!(map_rect(b,640,480,42,294),Some((189,31,145,31)));
        assert_eq!(map_rect(WindowFrame{x:639,y:479,width:u16::MAX,height:u16::MAX,..a},640,480,42,294),Some((333,61,1,1)));
        assert_eq!(map_rect(WindowFrame{x:640,..a},640,480,42,294),None);
        assert_eq!(map_rect(WindowFrame{minimized:true,..a},640,480,42,294),None);
        assert_eq!(map_rect(WindowFrame{width:0,..a},640,480,42,294),None);
        assert_eq!(map_rect(a,0,480,42,294),None);
        for (width,height) in [(640,480),(1280,800)]{
            let mut pixels=[0;1280];
            let top=height-175;
            let frame=[a,b];
            // Active upper boundary is solid, inactive upper boundary dashed.
            for front in [1,2]{
                pixels.fill(0);
                let mut row=SceneRow{y:top+2,pixels:&mut pixels[..width]};
                draw_window_map(&mut row,height,0xffffff,front,frame,width as u16);
                assert_eq!(&pixels[44..48],if front==1{&[0xffffff;4]}else{&[0xffffff,0xffffff,0,0]});
                assert_eq!([pixels[41],pixels[42],pixels[335],pixels[336]],[0,0xffffff,0xffffff,0]);
            }
            pixels.fill(0);
            let mut row=SceneRow{y:top-1,pixels:&mut pixels[..width]};
            draw_window_map(&mut row,height,0xffffff,1,frame,width as u16);
            assert!(pixels.iter().all(|p|*p==0));
        }
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn workspace_union_counts_overlap_once_and_clips_to_reserved_chrome(){
        // Exact independent pixel predicate for a small usable area.
        fn w(x:u16,y:u16,width:u16,height:u16,minimized:bool)->WindowFrame{
            WindowFrame{x,y,width,height,minimized}
        }
        for a in [w(0,48,4,4,false),w(3,46,5,7,false),w(7,54,5,5,false),w(0,48,4,4,true)]{
            for b in [w(1,49,4,3,false),w(7,54,2,2,false),w(0,0,10,100,false),w(0,48,8,4,true)]{
                let expected=(48..56).flat_map(|y|(0..8).map(move|x|(x,y)))
                    .filter(|&(x,y)|[a,b].into_iter().any(|q|!q.minimized&&x>=q.x&&x<q.x+q.width&&y>=q.y&&y<q.y+q.height)).count() as u32;
                assert_eq!(workspace_usage(8,98,[a,b]),Some((64,expected,64-expected,expected*100/64)));
                assert_eq!(workspace_usage(8,98,[b,a]),workspace_usage(8,98,[a,b]));
            }
        }
        let both=[w(0,0,u16::MAX,u16::MAX,false);2];
        assert_eq!(workspace_usage(u16::MAX,u16::MAX,both),Some((u32::from(u16::MAX)*(u32::from(u16::MAX)-90),u32::from(u16::MAX)*(u32::from(u16::MAX)-90),0,100)));
        assert_eq!(workspace_usage(640,90,both),None);
        let (label,n)=free_caption(640,480,None);assert_eq!(&label[..n],b"FREE PX NONE");
        let (label,n)=free_caption(640,90,Some(both));assert_eq!(&label[..n],b"FREE PX NONE");
        let (label,n)=free_caption(640,480,Some(both));assert_eq!(&label[..n],b"FREE PX 0");
        let empty=[w(0,0,u16::MAX,u16::MAX,true);2];
        let (label,n)=free_caption(u16::MAX,u16::MAX,Some(empty));
        assert_eq!(&label[..n],format!("FREE PX {}",u32::from(u16::MAX)*(u32::from(u16::MAX)-90)).as_bytes());
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn exact_rear_areas_follow_focus_and_never_change_window_state(){
        use super::super::{Manager,HIGH_CONTRAST};
        let a=WindowFrame{x:45,y:75,width:320,height:240,minimized:false};
        let b=WindowFrame{x:240,y:150,..a};
        assert_eq!(rear_areas(1,[a,b]),Some((20625,56175,76800)));
        assert_eq!(rear_areas(2,[a,b]),Some((20625,56175,76800)));
        assert_eq!(rear_areas(2,[a,WindowFrame{x:365,..b}]),Some((0,76800,76800)));
        assert_eq!(rear_areas(1,[a,WindowFrame{minimized:true,..b}]),None);
        let max=WindowFrame{x:1,y:1,width:u16::MAX,height:u16::MAX,minimized:false};
        assert_eq!(rear_areas(1,[max,max]),Some((4294836225,0,4294836225)));
        for (width,height) in [(640u16,480u16),(1280,800)]{
            let mut raw=[0u8;64];raw[..4].copy_from_slice(b"IWM1");raw[4]=1;
            raw[8..10].copy_from_slice(&width.to_le_bytes());raw[10..12].copy_from_slice(&height.to_le_bytes());raw[12]=2;
            for (at,w) in [(16,a),(32,b)]{
                for (offset,v) in [(0,w.x),(2,w.y),(4,w.width),(6,w.height)]{raw[at+offset..at+offset+2].copy_from_slice(&v.to_le_bytes());}
                raw[at+8]=1;
            }
            let mut m=Manager::new(&raw).unwrap();
            m.open_settings();m.activate_launcher_choice(1);m.activate_launcher_choice(DISPLAY_INDEX);m.activate_launcher_choice(3);
            let original=m.frame.windows;
            m.launcher_focus=Some(1);m.control(b"K\n").unwrap();
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::OverlapDetails)));
            for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                m.access=access;
                for (x,offset,label,count) in [(138,248,b"TERMINAL".as_slice(),180),(138,228,b"FILES",180),
                    (186,210,b"20625",144),(186,190,b"56175",144),(186,170,b"76800",144),
                    (42,150,b"PIXELS OF WINDOW BOUNDS",294)]{
                    for y in height-offset..height-offset+14{
                        let mut actual=vec![0;width as usize];m.render_row(y,&mut actual,MASKS,|_,_,_|Some(())).unwrap();
                        let mut expected=vec![0;width as usize];SceneRow{y:y as i32,pixels:&mut expected}.text(x as i32,(height-offset) as i32,label,ink);
                        assert!(actual[x..x+count].iter().zip(expected[x..x+count].iter()).all(|(&a,&e)|(a==ink)==(e==ink)),"{label:?} at {width}x{height}");
                    }
                }
            }
            assert_eq!(m.frame.windows,original);assert_eq!(m.front(),2);
            let [a,b]=100u16.to_le_bytes();let [c,d]=(height-94).to_le_bytes();
            for button in [3,2]{m.control(&[b'M',a,b,c,d,button]).unwrap();}
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Overlap)));
            assert_eq!(m.launcher_focus,Some(1));
            assert_eq!(m.frame.windows,original);assert_eq!(m.front(),2);
            m.control(b"K\t").unwrap();assert_eq!(m.launcher_focus,Some(2));m.control(b"K\n").unwrap();
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::WorkspaceUsage)));assert_eq!(m.launcher_focus,Some(0));
            let total=u32::from(width)*u32::from(height-90);let used=132975u32;
            let labels=[(b"AREA PX".as_slice(),total),(b"USED PX",used),(b"FREE PX",total-used),(b"USED PCT",used*100/total)];
            for large in [false,true]{
                if large{m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);}
                for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                    m.access=access;
                    for (i,(label,value)) in labels.into_iter().enumerate(){
                        let text=value.to_string();
                        for (x,span,bytes) in [(42usize,144usize,label),(if large{190}else{186},156,text.as_bytes())]{
                            let off=if large{260-23*i}else{248-25*i};let scale=if large&&bytes.len()*18<=span{3}else{2};let pitch=if bytes.len()*scale*6<=span{scale*6}else{scale*5+1};
                            for dy in 0..if large{21}else{14}{
                                let mut actual=vec![0;width as usize];m.render_row(height-off as u16+dy as u16,&mut actual,MASKS,|_,_,_|Some(())).unwrap();
                                for dx in 0..span{
                                    let (index,bit)=(dx/pitch,dx%pitch);
                                    let lit=index<bytes.len()&&bit<5*scale&&super::super::font::glyph(bytes[index])[dy/if large{3}else{2}]&(1<<(4-bit/scale))!=0;
                                    assert_eq!(actual[x+dx]==ink,lit,"workspace {width} {label:?} {dx},{dy}");
                                }
                            }
                        }
                    }
                }
            }
            m.control(b"K\n").unwrap();assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Overlap)));assert_eq!(m.launcher_focus,Some(2));
            let [a,b]=200u16.to_le_bytes();let [c,d]=(height-94).to_le_bytes();for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::WorkspaceUsage)));
            assert_eq!(m.frame.windows,original);assert_eq!(m.front(),2);
            m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
            assert!(m.organizer.page==Some(super::super::OrganizerPage::Home));
            let [a,b]=500u16.to_le_bytes();let [c,d]=(height-180).to_le_bytes();
            for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::WorkspaceUsage)));
            assert_eq!(m.launcher_focus,Some(1));assert_eq!(m.frame.windows,original);assert_eq!(m.front(),2);
        }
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

#[cfg(all(test,not(feature="slint-about")))]
mod native_reset_tests {
    use super::*;
    use super::super::{Manager, HIGH_CONTRAST};
    #[test]
    fn reset_is_atomic_and_one_shot_with_noop_and_new_edit_semantics(){
        let mut state=State::default();
        assert!(!state.enabled(Action::ResetAll));assert!(!state.enabled(Action::UndoReset));
        state.apply(Action::Grid64);state.apply(Action::SpotlightOn);state.apply(Action::WorkAreaOn);
        assert_eq!(state.values(),(64,true,true));
        state.apply(Action::ResetAll);assert_eq!(state.values(),(0,false,false));
        state.apply(Action::ResetAll);state.apply(Action::GridOff);
        assert!(state.enabled(Action::UndoReset));
        state.apply(Action::UndoReset);assert_eq!(state.values(),(64,true,true));
        state.apply(Action::UndoReset);assert_eq!(state.values(),(64,true,true));
        state.apply(Action::ResetAll);state.apply(Action::Grid32);
        assert!(!state.enabled(Action::UndoReset));state.apply(Action::UndoReset);
        assert_eq!(state.values(),(32,false,false));
    }
    #[test]
    fn all_preset_combinations_share_the_exact_single_use_recovery(){
        let mut state=State::default();
        state.apply(Action::Grid64);
        state.apply(Action::ApplyPreset(Preset::Focus));
        assert_eq!(state.values(),(0,true,true));
        state.apply(Action::ApplyPreset(Preset::Grid));
        assert_eq!(state.values(),(32,false,true));
        state.apply(Action::ApplyPreset(Preset::Grid)); // No-op preserves Focus recovery.
        state.apply(Action::UndoReset);
        assert_eq!(state.values(),(0,true,true));assert!(!state.enabled(Action::UndoReset));
        state.apply(Action::ApplyPreset(Preset::Quiet));
        assert_eq!(state.values(),(0,false,false));
        state.apply(Action::GridOff); // No-op preserves the prior setup.
        state.apply(Action::UndoReset);
        assert_eq!(state.values(),(0,true,true));
        state.apply(Action::ApplyPreset(Preset::Grid));
        state.apply(Action::Grid64);
        assert!(!state.enabled(Action::UndoReset));
        assert_eq!(state.values(),(64,false,true));
    }
    #[test]
    fn redo_restores_exact_reset_or_preset_and_never_overwrites_a_later_edit(){
        let mut s=State::default();
        assert!(!s.enabled(Action::RedoReset));
        s.apply(Action::Grid64);s.apply(Action::SpotlightOn);
        s.apply(Action::ApplyPreset(Preset::Grid));assert_eq!(s.values(),(32,false,true));
        s.apply(Action::UndoReset);assert_eq!(s.values(),(64,true,false));
        assert!(s.enabled(Action::RedoReset));
        // Re-selecting the current value leaves redo intact.
        s.apply(Action::Grid64);assert!(s.enabled(Action::RedoReset));
        s.apply(Action::RedoReset);assert_eq!(s.values(),(32,false,true));
        assert!(!s.enabled(Action::RedoReset));assert!(s.enabled(Action::UndoReset));
        s.apply(Action::UndoReset);assert_eq!(s.values(),(64,true,false));
        s.apply(Action::WorkAreaOn);assert!(!s.enabled(Action::RedoReset));
        s.apply(Action::RedoReset);assert_eq!(s.values(),(64,true,true));
        s.apply(Action::ResetAll);s.apply(Action::UndoReset);assert!(s.enabled(Action::RedoReset));
        s.apply(Action::RedoReset);assert_eq!(s.values(),(0,false,false));
        s.apply(Action::UndoReset);assert_eq!(s.values(),(64,true,true));
    }
    #[cfg(not(feature="slint-about"))]
    #[test]
    fn enlarged_display_diagnostics_and_preset_confirmation_remain_exact_and_read_only(){
        use super::super::{desktop_accessibility_extra,font};
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let mut raw=[0u8;64];raw[..4].copy_from_slice(b"IWM1");raw[4]=1;raw[12]=2;
            raw[8..10].copy_from_slice(&w.to_le_bytes());raw[10..12].copy_from_slice(&h.to_le_bytes());
            for (at,x,y) in [(16,45u16,75u16),(32,240,150)]{
                for (offset,value) in [(0,x),(2,y),(4,320u16),(6,240u16)]{
                    raw[at+offset..at+offset+2].copy_from_slice(&value.to_le_bytes());
                }raw[at+8]=1;
            }
            let mut m=Manager::new(&raw).unwrap();
            let windows=m.frame.windows;
            m.access_tools.apply(desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
            m.open_settings();m.activate_launcher_choice(1);m.activate_launcher_choice(DISPLAY_INDEX);
            let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
                for buttons in [1,0]{m.control(&[b'M',a,b,c,d,buttons]).unwrap();}};
            let verify=|m:&mut Manager,fields:&[(usize,u16,usize,&[u8])]|{
                let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
                let ink=if m.access&HIGH_CONTRAST!=0{0xffffff}else{0x263550};
                for &(x,off,span,label) in fields{
                    let scale=if label.len()*18<=span{3}else{2};
                    let pitch=if label.len()*6*scale<=span{scale*6}else{scale*5+1};
                    assert!((label.len()-1)*pitch+5*scale<=span);
                    for dy in 0..21{
                        let mut actual=vec![0;w as usize];m.render_row(h-off+dy as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                        for dx in 0..span{
                            let (i,loc)=(dx/pitch,dx%pitch);
                            let lit=i<label.len()&&loc<5*scale&&font::glyph(label[i])[dy/3]&(1<<(4-loc/scale))!=0;
                            assert_eq!(actual[x+dx]==ink,lit,"{w} {label:?} {dx},{dy}");
                        }
                    }
                }
            };
            // Select existing aids by pointer. High contrast pauses visuals
            // but never changes the logical setting or the undo state.
            click(&mut m,100,h-183);click(&mut m,190,h-133);click(&mut m,100,h-94);
            click(&mut m,100,h-145);click(&mut m,250,h-133);click(&mut m,100,h-94);
            click(&mut m,100,h-111);click(&mut m,250,h-133);click(&mut m,100,h-94);
            let before=m.display_tools.values();assert_eq!(before,(32,true,true));
            for (access,spot,area) in [(0,b"SPOT ON".as_slice(),b"AREA ON".as_slice()),(HIGH_CONTRAST,b"SPOT PAUSED",b"AREA PAUSED")]{
                m.access=access;verify(&mut m,&[(42,260,144,b"GRID 32"),(190,260,156,spot),(42,237,144,area),(190,237,156,b"SESSION ONLY")]);
            }
            click(&mut m,160,h-55);click(&mut m,160,h-183);
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Review(Preset::Focus))));
            for (access,policy) in [(0,b"NO WINDOW MOVEMENT".as_slice()),(HIGH_CONTRAST,b"SPOT AREA PAUSED IN HC")]{
                m.access=access;verify(&mut m,&[(42,260,304,b"FOCUS WORK"),(138,237,90,b"NOW"),(238,237,108,b"NEXT"),
                  (42,214,90,b"GRID"),(138,214,90,b"32 PX"),(238,214,108,b"OFF"),(42,191,90,b"SPOT"),
                  (138,191,90,b"ON"),(238,191,108,b"ON"),(42,168,90,b"AREA"),(138,168,90,b"ON"),(238,168,108,b"ON"),(42,145,304,policy)]);
            }
            m.control(b"K\n").unwrap();assert_eq!(m.display_tools.values(),before);
            click(&mut m,160,h-183);click(&mut m,270,h-82);
            click(&mut m,270,h-111);
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::UndoReview)));
            for access in [0,HIGH_CONTRAST]{
                m.access=access;verify(&mut m,&[(42,260,304,b"UNDO DISPLAY"),(138,214,90,b"OFF"),(238,214,108,b"32 PX"),
                (138,191,90,b"ON"),(238,191,108,b"ON"),(138,168,90,b"ON"),(238,168,108,b"ON")]);
            }
            m.control(b"K\n").unwrap();assert_eq!(m.display_tools.values(),(0,true,true));
            click(&mut m,270,h-111);click(&mut m,270,h-82);assert_eq!(m.display_tools.values(),before);
            click(&mut m,100,h-82);click(&mut m,270,h-111);click(&mut m,270,h-94);
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::OverlapDetails)));
            for access in [0,HIGH_CONTRAST]{
                m.access=access;verify(&mut m,&[(42,260,144,b"FRONT"),(190,260,156,b"TERMINAL"),(42,237,144,b"REAR"),(190,237,156,b"FILES"),
                  (42,214,144,b"COVERED"),(190,214,156,b"20625"),(42,191,144,b"UNCOVERED"),(190,191,156,b"56175"),(42,168,144,b"REAR TOTAL"),(190,168,156,b"76800"),(42,145,304,b"PIXELS OF WINDOW BOUNDS")]);
            }
            assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),2);assert_eq!(m.display_tools.values(),before);
        }
    }
    #[test]
    fn fine_work_preview_cancel_apply_and_return_preserve_windows(){
        use super::super::Manager;
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let mut raw=[0u8;64];raw[..4].copy_from_slice(b"IWM1");raw[4]=1;raw[12]=2;
            raw[8..10].copy_from_slice(&w.to_le_bytes());raw[10..12].copy_from_slice(&h.to_le_bytes());
            for (at,x,y) in [(16,45u16,75u16),(32,240,150)]{
                for (offset,value) in [(0,x),(2,y),(4,320u16),(6,240u16)]{raw[at+offset..at+offset+2].copy_from_slice(&value.to_le_bytes());}raw[at+8]=1;
            }
            let mut m=Manager::new(&raw).unwrap();let original=m.frame.windows;
            let click=|m:&mut Manager,x:u16,y:u16|{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();for down in [1,0]{m.control(&[b'M',a,b,c,d,down]).unwrap();}};
            m.open_settings();m.activate_launcher_choice(1);m.activate_launcher_choice(DISPLAY_INDEX);
            click(&mut m,160,h-55);click(&mut m,270,h-145);
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Review(Preset::Fine))));
            assert_eq!(m.display_tools.values(),(0,false,false));
            m.control(b"K\n").unwrap();assert_eq!(m.launcher_focus,Some(6));
            m.control(b"K\n").unwrap();m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
            assert_eq!(m.display_tools.values(),(16,false,true));assert_eq!(m.launcher_focus,Some(6));
            assert_eq!(m.frame.windows,original);
        }
    }
    #[test]
    fn native_home_reports_actual_settings_and_reset_restore_leave_windows_unchanged(){
        for (w,h) in [(640u16,480u16),(1280,800)]{
            let mut raw=[0u8;64];raw[..4].copy_from_slice(b"IWM1");raw[4]=1;raw[12]=2;
            raw[8..10].copy_from_slice(&w.to_le_bytes());raw[10..12].copy_from_slice(&h.to_le_bytes());
            for (at,x,y) in [(16,45u16,75u16),(32,240,150)]{
                for (offset,value) in [(0,x),(2,y),(4,320u16),(6,240u16)]{
                    raw[at+offset..at+offset+2].copy_from_slice(&value.to_le_bytes());
                }raw[at+8]=1;
            }
            let mut m=Manager::new(&raw).unwrap();
            let original=m.frame.windows;
            m.open_settings();m.activate_launcher_choice(1);m.activate_launcher_choice(DISPLAY_INDEX);
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Home)));
            assert!(!m.launcher_choice_enabled(L::DisplayTool(Action::ResetAll)));
            assert!(!m.launcher_choice_enabled(L::DisplayTool(Action::UndoReset)));
            let pointer=|m:&mut Manager,x:u16,y:u16,button:u8|{
                m.control(&[b'M',x as u8,(x>>8) as u8,y as u8,(y>>8) as u8,button]).unwrap();
            };
            let click=|m:&mut Manager,x,y|{pointer(m,x,y,1);pointer(m,x,y,0);};
            click(&mut m,100,h-183);click(&mut m,190,h-133);click(&mut m,100,h-94);
            click(&mut m,100,h-145);click(&mut m,250,h-133);click(&mut m,100,h-94);
            click(&mut m,100,h-111);click(&mut m,250,h-133);click(&mut m,100,h-94);
            assert_eq!(m.display_tools.values(),(32,true,true));
            pointer(&mut m,w-30,100,0);
            let check=|m:&Manager,x:usize,offset:u16,label:&[u8],pixels:usize,ink:u32|{
                let top=i32::from(h-offset);
                for y in top..top+14{
                    let mut actual=vec![0;usize::from(w)];
                    m.render_row(y as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
                    let mut expected=vec![0;usize::from(w)];
                    SceneRow{y,pixels:&mut expected}.text(x as i32,top,label,ink);
                    assert!(actual[x..x+pixels].iter().zip(&expected[x..x+pixels]).all(|(&a,&b)|(a==ink)==(b==ink)));
                }
            };
            for (access,ink,spot,area) in [(0,0x263550,b"SPOT ON".as_slice(),b"AREA ON".as_slice()),(HIGH_CONTRAST,0xffffff,b"SPOT PAUSED",b"AREA PAUSED")]{
                m.access=access;
                check(&m,42,251,b"GRID 32",108,ink);
                check(&m,162,251,spot,156,ink);
                check(&m,42,229,area,144,ink);
            }
            m.access=0;
            click(&mut m,190,h-82);
            assert_eq!(m.display_tools.values(),(0,false,false));
            assert_eq!(m.launcher_focus,Some(6));
            pointer(&mut m,w-30,100,0);
            check(&m,198,229,b"UNDO READY",144,0x263550);
            m.control(b"K\n").unwrap();
            assert_eq!(m.display_tools.values(),(32,true,true));
            assert!(!m.display_tools.enabled(Action::UndoReset));
            assert_eq!(m.launcher_focus,Some(0));
            assert_eq!(m.frame.windows,original);assert_eq!(m.front(),2);
            // Closing/reopening retains active session settings, not a consumed undo.
            m.control(b"Ka").unwrap();
            m.open_settings();m.activate_launcher_choice(1);m.activate_launcher_choice(DISPLAY_INDEX);
            assert_eq!(m.display_tools.values(),(32,true,true));assert!(!m.display_tools.enabled(Action::UndoReset));
            click(&mut m,160,h-55);assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Presets)));
            click(&mut m,160,h-183);assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Review(Preset::Focus))));
            assert_eq!(m.launcher_focus,Some(0));assert_eq!(m.display_tools.values(),(32,true,true));
            pointer(&mut m,w-30,100,0);
            for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                m.access=access;
                check(&m,42,251,b"FOCUS WORK",144,ink);
                for (offset,old,next) in [(205,b"32 PX".as_slice(),b"OFF".as_slice()),(181,b"ON",b"ON"),(157,b"ON",b"ON")]{
                    check(&m,138,offset,old,72,ink);check(&m,228,offset,next,72,ink);
                }
                if access!=0{check(&m,42,130,b"SPOT AREA PAUSED IN HC",300,ink);}
            }
            m.access=0;m.control(b"K\n").unwrap();
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Presets)));assert_eq!(m.launcher_focus,Some(0));
            assert_eq!(m.display_tools.values(),(32,true,true));
            m.control(b"K\n").unwrap();m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
            assert_eq!(m.display_tools.values(),(0,true,true));assert!(m.display_tools.enabled(Action::UndoReset));
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Presets)));
            // Reapply the same preset without destroying the prior setup.
            m.control(b"K\n").unwrap();click(&mut m,270,h-82);
            assert!(m.display_tools.enabled(Action::UndoReset));
            click(&mut m,100,h-82);assert_eq!(m.launcher_focus,Some(7));
            click(&mut m,290,h-82);assert_eq!(m.display_tools.values(),(32,true,true));
            // Redo is a review of the exact previously undone preset.
            click(&mut m,160,h-55);
            assert!(m.launcher_choice_enabled(L::Settings(SettingsPage::DisplayTools(Page::RedoReview))));
            click(&mut m,270,h-82);
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::RedoReview)));
            assert_eq!(m.launcher_focus,Some(0));assert_eq!(m.display_tools.values(),(32,true,true));
            pointer(&mut m,w-30,100,0);
            for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                m.access=access;
                check(&m,42,251,b"REDO DISPLAY",144,ink);
                check(&m,138,205,b"32 PX",72,ink);check(&m,228,205,b"OFF",72,ink);
            }
            m.access=0;m.control(b"K\n").unwrap(); // Default focus cancels.
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Presets)));
            assert_eq!(m.launcher_focus,Some(4));assert_eq!(m.display_tools.values(),(32,true,true));
            m.control(b"K\n").unwrap();m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Presets)));
            assert_eq!(m.launcher_focus,Some(3));assert_eq!(m.display_tools.values(),(0,true,true));
            assert!(!m.launcher_choice_enabled(L::Settings(SettingsPage::DisplayTools(Page::RedoReview))));
            assert!(m.launcher_choice_enabled(L::Settings(SettingsPage::DisplayTools(Page::UndoReview))));
            click(&mut m,270,h-111);
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::UndoReview)));
            assert_eq!(m.launcher_focus,Some(0));
            pointer(&mut m,w-30,100,0);
            for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
                m.access=access;
                check(&m,42,251,b"UNDO DISPLAY",144,ink);
                for (off,now,next) in [(205,b"OFF".as_slice(),b"32 PX".as_slice()),(181,b"ON",b"ON"),(157,b"ON",b"ON")]{
                    check(&m,138,off,now,72,ink);check(&m,228,off,next,72,ink);
                }
            }
            m.access=0;m.control(b"K\n").unwrap();
            assert_eq!(m.launcher_focus,Some(5));assert_eq!(m.display_tools.values(),(0,true,true));
            m.control(b"K\n").unwrap();
            m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
            assert!(m.settings==Some(SettingsPage::DisplayTools(Page::Presets)));
            assert_eq!(m.launcher_focus,Some(4));assert_eq!(m.display_tools.values(),(32,true,true));
            assert!(!m.launcher_choice_enabled(L::Settings(SettingsPage::DisplayTools(Page::UndoReview))));
            assert!(m.launcher_choice_enabled(L::Settings(SettingsPage::DisplayTools(Page::RedoReview))));
            assert_eq!(m.frame.windows,original);assert_eq!(m.front(),2);
        }
    }
}
