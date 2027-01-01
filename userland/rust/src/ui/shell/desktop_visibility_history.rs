//! Native session-only visibility history. Geometry and tiling remain
//! owned by the window manager; they are never inferred or replayed.
use super::{DesktopFrame,WindowFrame};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Live {
    windows:[WindowFrame;2],
    size:(u16,u16),
    front:u8,
    tiled:bool,
}
impl Live {
    fn from(frame:&DesktopFrame,tiled:bool)->Self {
        Self{windows:frame.windows,size:(frame.width,frame.height),front:frame.front,tiled}
    }
    fn same_geometry(self,other:Self)->bool {
        self.size==other.size&&self.tiled==other.tiled&&
        self.windows.iter().zip(other.windows).all(|(a,b)|
            (a.x,a.y,a.width,a.height)==(b.x,b.y,b.width,b.height))
    }
    fn visibility(self)->Visibility{
        Visibility{hidden:self.windows.map(|w|w.minimized),front:self.front}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Visibility {hidden:[bool;2],front:u8}
impl Visibility {
    fn state(self,slot:usize)->&'static [u8]{
        if self.hidden[slot]{b"MINIMIZED"}else if usize::from(self.front)==slot+1{b"ACTIVE"}else{b"VISIBLE"}
    }
    fn apply(self,frame:&mut DesktopFrame)->bool {
        if !(1..=2).contains(&self.front)||self.hidden[usize::from(self.front-1)]{return false;}
        for (w,hidden) in frame.windows.iter_mut().zip(self.hidden){w.minimized=hidden;}
        frame.front=self.front;true
    }
}

#[derive(Clone,Copy,Default)]
pub(super) struct History {
    observed:Option<Live>,
    undo:Option<Visibility>,
    redo:Option<Visibility>,
}
impl History {
    pub(super) fn observe(&mut self,frame:&DesktopFrame,tiled:bool){
        let live=Live::from(frame,tiled);
        if self.observed!=Some(live){
            self.undo=None;self.redo=None;self.observed=Some(live);
        }
    }
    pub(super) fn record(&mut self,before:&DesktopFrame,tiled_before:bool,after:&DesktopFrame,tiled_after:bool){
        self.observe(before,tiled_before);
        let a=Live::from(before,tiled_before);let b=Live::from(after,tiled_after);
        if !a.same_geometry(b){
            // A hide that exits tiling is not a visibility-only undo.
            self.observe(after,tiled_after);return;
        }
        if a.visibility()!=b.visibility(){
            self.undo=Some(a.visibility());self.redo=None;self.observed=Some(b);
        }
    }
    pub(super) fn can_replay(&self,redo:bool,frame:&DesktopFrame,tiled:bool)->bool{
        self.observed==Some(Live::from(frame,tiled))&&(if redo{self.redo}else{self.undo}).is_some()
    }
    /// Preview only the retained flags and active client. Never mutate
    /// live geometry or offer a stale/unavailable target.
    pub(super) fn preview(&self,redo:bool,frame:&DesktopFrame,tiled:bool)->Option<[&'static [u8];2]>{
        if !self.can_replay(redo,frame,tiled){return None;}
        let target=(if redo{self.redo}else{self.undo})?;
        Some([target.state(0),target.state(1)])
    }
    pub(super) fn replay(&mut self,redo:bool,frame:&mut DesktopFrame,tiled:bool)->bool{
        if !self.can_replay(redo,frame,tiled){return false;}
        let previous=Live::from(frame,tiled).visibility();
        let target=if redo{self.redo}else{self.undo};
        if !target.is_some_and(|v|v.apply(frame)){return false;}
        if redo{self.redo=None;self.undo=Some(previous);}
        else{self.undo=None;self.redo=Some(previous);}
        self.observed=Some(Live::from(frame,tiled));true
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn fixture()->DesktopFrame{DesktopFrame{width:800,height:600,front:1,launcher:true,pointer_x:400,pointer_y:300,windows:[
        WindowFrame{x:45,y:75,width:300,height:214,minimized:false},
        WindowFrame{x:240,y:145,width:340,height:242,minimized:false},
    ]}}
    #[test]
    fn exact_visibility_and_focus_undo_redo_never_replays_geometry_or_pointer(){
        let before=fixture();let mut after=before;
        after.windows[0].minimized=true;after.front=2;
        let mut h=History::default();h.record(&before,false,&after,false);
        after.pointer_x=22;after.launcher=false;h.observe(&after,false);
        assert!(h.can_replay(false,&after,false));
        assert!(h.replay(false,&mut after,false));assert_eq!(after.windows,before.windows);
        assert_eq!(after.front,1);assert_eq!(after.pointer_x,22);assert!(!after.launcher);
        assert!(!h.can_replay(false,&after,false));assert!(h.replay(true,&mut after,false));
        assert_eq!(after.front,2);assert!(after.windows[0].minimized);
        assert!(!h.can_replay(true,&after,false));
    }
    #[test]
    fn geometry_or_external_visibility_change_invalidates_replay_even_if_restored_later(){
        let before=fixture();let mut after=before;
        after.windows[1].minimized=true;
        let mut h=History::default();h.record(&before,false,&after,false);
        let expected=after;after.windows[0].x+=1;h.observe(&after,false);
        after=expected;h.observe(&after,false);
        assert!(!h.replay(false,&mut after,false));assert_eq!(after,expected);
        h.record(&before,false,&after,false);
        after.front=2;after.windows[1].minimized=false;h.observe(&after,false);
        assert!(!h.can_replay(false,&after,false));
    }
    #[test]
    fn preview_shows_exact_future_visibility_and_focus_without_mutation(){
        let before=fixture();let mut after=before;
        after.windows[0].minimized=true;after.front=2;
        let mut h=History::default();h.record(&before,false,&after,false);
        let expected=after;
        assert_eq!(h.preview(false,&after,false),Some([b"ACTIVE".as_slice(),b"VISIBLE".as_slice()]));
        assert_eq!(h.preview(true,&after,false),None);assert_eq!(after,expected);
        assert!(h.replay(false,&mut after,false));
        assert_eq!(h.preview(true,&after,false),Some([b"MINIMIZED".as_slice(),b"ACTIVE".as_slice()]));
        assert_eq!(after,before);
        after.windows[0].x+=1;
        assert_eq!(h.preview(true,&after,false),None);assert!(!h.replay(true,&mut after,false));
    }
    #[test]
    fn tiling_transition_does_not_fabricate_a_visibility_undo(){
        let before=fixture();let mut after=before;
        after.windows[1].minimized=true;after.windows[0].x+=5;
        let mut h=History::default();h.record(&before,true,&after,false);
        assert!(!h.can_replay(false,&after,false));
    }
    #[test]
    fn no_op_does_not_replace_a_valid_undo_and_branch_discards_old_redo(){
        let before=fixture();let mut after=before;after.windows[1].minimized=true;
        let mut h=History::default();h.record(&before,false,&after,false);
        h.record(&after,false,&after,false);assert!(h.replay(false,&mut after,false));
        assert!(h.can_replay(true,&after,false));
        let mut next=after;next.windows[0].minimized=true;next.front=2;
        h.record(&after,false,&next,false);assert!(!h.can_replay(true,&next,false));
        assert!(h.replay(false,&mut next,false));assert_eq!(next,before);
    }
}
