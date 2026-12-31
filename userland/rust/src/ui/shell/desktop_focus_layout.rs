//! Reviewable single-app focus layout. This is a bounded presentation
//! choice, not client resizing, process suspension or input authority.
//! The exact original geometry is retained only for a safe local restore.
use super::wire::{DesktopFrame,WindowFrame};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) struct Layout{pub windows:[WindowFrame;2],pub front:u8,extent:(u16,u16)}
impl Layout{
    fn read(frame:&DesktopFrame)->Self{Self{windows:frame.windows,front:frame.front,extent:(frame.width,frame.height)}}
    fn matches(self,frame:&DesktopFrame)->bool{self==Self::read(frame)}
    fn apply(self,frame:&mut DesktopFrame){frame.windows=self.windows;frame.front=self.front;}
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
struct Review{original:Layout,proposed:Layout,stale:bool}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum ReferenceState{None,Ready,Stale}
#[derive(Clone,Copy,Default)]
pub(super) struct FocusLayout{review:Option<Review>,applied:Option<Review>}
impl FocusLayout{
    fn centered(mut result:Layout,target:usize)->Option<Layout>{
        if target>=2{return None;}
        let (width,height)=result.extent;
        let w=&mut result.windows[target];
        w.x=width.checked_sub(w.width)?/2;
        w.y=48+height.checked_sub(90)?.checked_sub(w.height)?/2;
        w.minimized=false;
        result.windows[1-target].minimized=true;
        result.front=target as u8+1;
        Some(result)
    }
    pub(super) fn proposal(frame:&DesktopFrame,target:usize)->Option<Layout>{
        let result=Self::centered(Layout::read(frame),target)?;
        (!result.matches(frame)).then_some(result)
    }
    fn candidate(&self,frame:&DesktopFrame,target:usize,tiled:bool)->Option<Layout>{
        if tiled{return None;}
        match self.applied{
            None=>Self::proposal(frame,target),
            Some(r) if self.can_restore(frame,tiled)=>{
                // Always derive the next focus arrangement from the original
                // baseline, not accumulated positions from earlier switches.
                let result=Self::centered(r.original,target)?;
                (!result.matches(frame)).then_some(result)
            },
            _=>None,
        }
    }
    pub(super) fn can_preview(&self,frame:&DesktopFrame,target:usize,tiled:bool)->bool{
        self.candidate(frame,target,tiled).is_some()
    }
    pub(super) fn preview(&mut self,frame:&DesktopFrame,target:usize,tiled:bool)->bool{
        let Some(proposed)=self.candidate(frame,target,tiled)else{return false;};
        self.review=Some(Review{original:Layout::read(frame),proposed,stale:false});
        true
    }
    pub(super) fn proposed(&self,frame:&DesktopFrame,tiled:bool)->Option<Layout>{
        if self.applied.is_some()&&!self.can_restore(frame,tiled){return None;}
        self.review.filter(|r|!r.stale&&!tiled&&r.original.matches(frame)).map(|r|r.proposed)
    }
    /// Invalidate on each accepted geometry change, even if another
    /// operation later recreates identical positions (ABA protection).
    pub(super) fn observe(&mut self,frame:&DesktopFrame,tiled:bool){
        if let Some(r)=&mut self.review{r.stale|=tiled||!r.original.matches(frame);}
        if let Some(r)=&mut self.applied{r.stale|=tiled||!r.proposed.matches(frame);}
    }
    pub(super) fn has_review(&self)->bool{self.review.is_some()}
    pub(super) fn cancel(&mut self){self.review=None;}
    pub(super) fn apply(&mut self,frame:&mut DesktopFrame,tiled:bool)->bool{
        let Some(r)=self.review else{return false;};
        if self.proposed(frame,tiled).is_none(){self.cancel();return false;}
        let original=self.applied.map_or(r.original,|previous|previous.original);
        self.review=None;r.proposed.apply(frame);
        self.applied=Some(Review{original,proposed:r.proposed,stale:false});true
    }
    pub(super) fn can_restore(&self,frame:&DesktopFrame,tiled:bool)->bool{
        self.applied.is_some_and(|r|!r.stale&&!tiled&&r.proposed.matches(frame))
    }
    pub(super) fn original(&self,frame:&DesktopFrame,tiled:bool)->Option<Layout>{
        self.applied.filter(|_|self.can_restore(frame,tiled)).map(|r|r.original)
    }
    pub(super) fn reference_state(&self,frame:&DesktopFrame,tiled:bool)->ReferenceState{
        if self.can_restore(frame,tiled){ReferenceState::Ready}
        else if self.applied.is_some(){ReferenceState::Stale}
        else{ReferenceState::None}
    }
    pub(super) fn has_reference(&self)->bool{self.applied.is_some()}
    pub(super) fn restore(&mut self,frame:&mut DesktopFrame,tiled:bool)->bool{
        let Some(original)=self.original(frame,tiled)else{return false;};
        original.apply(frame);self.review=None;self.applied=None;true
    }
    pub(super) fn forget(&mut self){self.review=None;self.applied=None;}
}

#[cfg(test)]
mod tests{
    use super::*;
    fn frame(w:u16,h:u16)->DesktopFrame{
        DesktopFrame{width:w,height:h,front:1,launcher:true,pointer_x:0,pointer_y:0,windows:[
            WindowFrame{x:12,y:55,width:338,height:294,minimized:false},
            WindowFrame{x:200,y:70,width:338,height:294,minimized:false},
        ]}
    }
    #[test]
    fn both_dimensions_and_targets_preview_cancel_apply_restore_exact_without_resize(){
        for (w,h) in [(640,480),(1280,800)]{for target in 0..2{
            let mut f=frame(w,h);let before=f;let mut focus=FocusLayout::default();
            assert!(focus.preview(&f,target,false));assert_eq!(f,before);
            let p=focus.proposed(&f,false).unwrap();let chosen=p.windows[target];
            assert_eq!((chosen.x,chosen.y),((w-338)/2,48+(h-90-294)/2));
            assert_eq!((chosen.width,chosen.height),(338,294));
            assert!(!chosen.minimized);assert!(p.windows[1-target].minimized);
            assert_eq!(p.front,target as u8+1);
            focus.cancel();assert_eq!(f,before);assert!(!focus.apply(&mut f,false));
            assert!(focus.preview(&f,target,false));assert!(focus.apply(&mut f,false));
            assert_eq!(Layout::read(&f),p);assert!(DesktopFrame::parse(&f.wire()).is_some());
            assert_eq!(f.pointer_x,before.pointer_x);assert_eq!(f.launcher,before.launcher);
            assert!(focus.restore(&mut f,false));assert_eq!(f,before);
        }}
    }
    #[test]
    fn accepted_change_then_identical_return_never_revives_review_or_reference(){
        let mut f=frame(640,480);let mut focus=FocusLayout::default();
        assert!(focus.preview(&f,1,false));
        f.windows[0].x+=1;focus.observe(&f,false);f.windows[0].x-=1;focus.observe(&f,false);
        assert!(!focus.apply(&mut f,false));
        assert!(focus.preview(&f,1,false));assert!(focus.apply(&mut f,false));
        let original=f;
        f.front=1;f.windows[0].minimized=false;focus.observe(&f,false);f=original;focus.observe(&f,false);
        assert!(!focus.can_restore(&f,false));assert!(!focus.restore(&mut f,false));assert!(focus.has_reference());
    }
    #[test]
    fn stale_preview_and_restore_never_override_later_user_window_changes(){
        let mut f=frame(640,480);let mut focus=FocusLayout::default();
        assert!(!focus.preview(&f,0,true));
        assert!(focus.preview(&f,1,false));f.windows[0].x+=1;
        let changed=f;assert!(focus.proposed(&f,false).is_none());
        assert!(!focus.apply(&mut f,false));assert_eq!(f,changed);
        assert!(focus.preview(&f,1,false));assert!(focus.apply(&mut f,false));
        f.windows[0].minimized=false;f.front=1;
        let changed=f;
        assert!(!focus.can_restore(&f,false));assert!(focus.original(&f,false).is_none());
        assert!(!focus.restore(&mut f,false));assert_eq!(f,changed);
        assert!(focus.has_reference());focus.forget();assert!(!focus.has_reference());
        assert!(focus.preview(&f,0,false));
    }
    #[test]
    fn switching_between_focus_apps_reuses_original_baseline_and_never_accumulates_geometry(){
        for (w,h) in [(640,480),(1280,800)]{
            let mut f=frame(w,h);let baseline=f;let mut focus=FocusLayout::default();
            assert!(focus.preview(&f,0,false));assert!(focus.apply(&mut f,false));
            let first=f;
            assert!(!focus.can_preview(&f,0,false));assert!(focus.can_preview(&f,1,false));
            assert!(focus.preview(&f,1,false));let candidate=focus.proposed(&f,false).unwrap();
            assert_eq!(f,first);assert_eq!(candidate.windows[0].x,baseline.windows[0].x);
            assert!(candidate.windows[0].minimized);assert_eq!(candidate.front,2);
            focus.cancel();assert_eq!(f,first);
            assert_eq!(focus.original(&f,false),Some(Layout::read(&baseline)));
            for target in [1,0,1,0,1]{
                assert!(focus.preview(&f,target,false));assert!(focus.apply(&mut f,false));
                assert_eq!(focus.original(&f,false),Some(Layout::read(&baseline)));
                assert_eq!(f.front,target as u8+1);
                assert_eq!(f.windows[1-target].x,baseline.windows[1-target].x);
                assert_eq!(f.windows[1-target].y,baseline.windows[1-target].y);
                assert!(f.windows[1-target].minimized);assert!(DesktopFrame::parse(&f.wire()).is_some());
            }
            assert!(focus.preview(&f,0,false));assert!(focus.restore(&mut f,false));
            assert_eq!(f,baseline);assert!(!focus.has_review());assert!(!focus.has_reference());
        }
    }
    #[test]
    fn stale_or_forgotten_focus_reference_cannot_be_used_for_a_pending_switch(){
        let mut f=frame(640,480);let mut focus=FocusLayout::default();
        assert!(focus.preview(&f,0,false));assert!(focus.apply(&mut f,false));
        assert!(focus.preview(&f,1,false));let applied=f;
        f.windows[0].x+=1;focus.observe(&f,false);f=applied;focus.observe(&f,false);
        assert!(!focus.can_preview(&f,1,false));assert!(focus.proposed(&f,false).is_none());
        assert!(!focus.apply(&mut f,false));assert_eq!(f,applied);
        focus.forget();assert!(!focus.has_review());assert!(focus.preview(&f,1,false));
        assert!(focus.apply(&mut f,false));assert!(focus.restore(&mut f,false));assert_eq!(f,applied);
    }

}
