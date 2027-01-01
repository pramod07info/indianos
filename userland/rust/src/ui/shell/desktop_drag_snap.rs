//! Native session-only magnetic drag policy. Default drag remains unchanged.
//! Candidate coordinates are bounded work-area or visible-peer edges.
use super::WindowFrame;
/// Session-local attraction range, independent of keyboard precision steps.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) enum Strength { Fine, #[default] Standard, Wide }
impl Strength {
    pub(super) fn pixels(self)->i32 {match self{Self::Fine=>4,Self::Standard=>8,Self::Wide=>16}}
    pub(super) fn next(self)->Self {match self{Self::Standard=>Self::Wide,Self::Wide=>Self::Fine,Self::Fine=>Self::Standard}}
    pub(super) fn label(self)->&'static [u8] {match self{Self::Fine=>b"SNAP 4 PX",Self::Standard=>b"SNAP 8 PX",Self::Wide=>b"SNAP 16 PX"}}
}

/// Magnetic candidates are independent of the always-enforced legal bounds.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) enum Scope { #[default] Both, WorkArea, Peer }
impl Scope {
    pub(super) fn next(self)->Self{match self{Self::Both=>Self::WorkArea,Self::WorkArea=>Self::Peer,Self::Peer=>Self::Both}}
    pub(super) fn label(self)->&'static [u8]{match self{Self::Both=>b"SNAP BOTH",Self::WorkArea=>b"SNAP AREA",Self::Peer=>b"SNAP PEER"}}
    fn area(self)->bool{self!=Self::Peer}
    fn peer(self)->bool{self!=Self::WorkArea}
}

/// Optional pointer-motion restriction. Held coordinates stay at the
/// actual capture origin; magnetic attraction cannot move that axis.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) enum Axis { #[default] Free, Horizontal, Vertical }
impl Axis{
    pub(super) fn next(self)->Self{match self{Self::Free=>Self::Horizontal,Self::Horizontal=>Self::Vertical,Self::Vertical=>Self::Free}}
    pub(super) fn label(self)->&'static [u8]{match self{Self::Free=>b"AXIS FREE",Self::Horizontal=>b"AXIS X",Self::Vertical=>b"AXIS Y"}}
    pub(super) fn restrict(self,next:(u16,u16),origin:(u16,u16))->(u16,u16){
        match self{Self::Free=>next,Self::Horizontal=>(next.0,origin.1),Self::Vertical=>(origin.0,next.1)}
    }
    pub(super) fn moved(self,previous:(u16,u16),next:(u16,u16))->bool {
        match self{Self::Free=>previous!=next,Self::Horizontal=>previous.0!=next.0,Self::Vertical=>previous.1!=next.1}
    }
}

/// One coherent snapshot for reset/undo. Keyboard precision and actual
/// window geometry are deliberately not part of drag preferences.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) struct Preferences {
    pub enabled:bool,
    pub strength:Strength,
    pub scope:Scope,
    pub axis:Axis,
    pub locked:[bool;2],
}
#[derive(Clone,Copy,Default)]
pub(super) struct Reset { previous:Option<Preferences> }
impl Reset{
    pub(super) fn changed(&mut self){self.previous=None;}
    pub(super) fn can_undo(&self,current:Preferences)->bool{
        current==Preferences::default()&&self.previous.is_some()
    }
    pub(super) fn enabled(&self,current:Preferences)->bool{
        current!=Preferences::default()||self.can_undo(current)
    }
    pub(super) fn apply(&mut self,current:Preferences)->Option<(Preferences,bool)>{
        if self.can_undo(current){return self.previous.take().map(|p|(p,true));}
        if current==Preferences::default(){return None;}
        self.previous=Some(current);Some((Preferences::default(),false))
    }
}

fn axis(raw:i32,min:i32,max:i32,peer:Option<(i32,i32)>,extent:i32,strength:Strength,scope:Scope)->u16{
    let raw=raw.clamp(min,max);
    let mut best=raw;
    let mut distance=strength.pixels()+1;
    // Stable ties favor the work-area boundary before a peer edge.
    let mut consider=|candidate:i32|{
        if !(min..=max).contains(&candidate){return;}
        let d=(raw-candidate).abs();
        if d<distance{best=candidate;distance=d;}
    };
    if scope.area(){consider(min);consider(max);}
    if let Some((start,end))=peer.filter(|_|scope.peer()){
        for edge in [start,end-extent,end,start-extent]{consider(edge);}
    }
    best as u16
}

pub(super) fn position(raw:(i32,i32),size:(u16,u16),window:WindowFrame,peer:WindowFrame,strength:Strength,scope:Scope)->(u16,u16){
    let (w,h)=(i32::from(window.width),i32::from(window.height));
    let peer_x=(!peer.minimized).then_some((i32::from(peer.x),i32::from(peer.x)+i32::from(peer.width)));
    let peer_y=(!peer.minimized).then_some((i32::from(peer.y),i32::from(peer.y)+i32::from(peer.height)));
    (axis(raw.0,0,i32::from(size.0)-w,peer_x,w,strength,scope),axis(raw.1,48,i32::from(size.1)-42-h,peer_y,h,strength,scope))
}

#[cfg(test)]
mod tests{
    use super::*;
    fn w(x:u16,y:u16,width:u16,height:u16,minimized:bool)->WindowFrame{WindowFrame{x,y,width,height,minimized}}
    #[test]
    fn edges_are_bounded_and_ties_prefer_work_area(){
        assert_eq!(axis(7,0,300,Some((10,20)),10,Strength::Standard,Scope::Both),10);
        assert_eq!(axis(4,0,300,Some((8,20)),10,Strength::Standard,Scope::Both),0);
        assert_eq!(axis(18,0,300,Some((10,20)),10,Strength::Standard,Scope::Both),20);
        assert_eq!(axis(19,0,300,None,10,Strength::Standard,Scope::Both),19);
        assert_eq!(axis(-90,0,300,Some((-8,10)),10,Strength::Standard,Scope::Both),0);
        assert_eq!(axis(900,0,300,Some((450,550)),10,Strength::Standard,Scope::Both),300);
    }
    #[test]
    fn strengths_have_exact_inclusive_ranges_and_round_trip(){
        let mut strength=Strength::default();
        for (mode,limit,label) in [(Strength::Standard,8,b"SNAP 8 PX".as_slice()),(Strength::Wide,16,b"SNAP 16 PX"),(Strength::Fine,4,b"SNAP 4 PX")]{
            assert_eq!(strength,mode);assert_eq!(strength.pixels(),limit);assert_eq!(strength.label(),label);
            assert_eq!(axis(limit,0,300,None,50,strength,Scope::Both),0);
            assert_eq!(axis(limit+1,0,300,None,50,strength,Scope::Both),(limit+1) as u16);
            assert_eq!(axis(300-limit,0,300,None,50,strength,Scope::Both),300);
            assert_eq!(axis(300-limit-1,0,300,None,50,strength,Scope::Both),(300-limit-1) as u16);
            strength=strength.next();
        }
        assert_eq!(strength,Strength::default());
    }
    #[test]
    fn scope_excludes_only_attraction_candidates_not_legal_bounds(){
        let peer=Some((20,100));
        assert_eq!(axis(5,0,300,peer,50,Strength::Standard,Scope::Both),0);
        assert_eq!(axis(5,0,300,peer,50,Strength::Standard,Scope::Peer),5);
        assert_eq!(axis(18,0,300,peer,50,Strength::Standard,Scope::WorkArea),18);
        assert_eq!(axis(18,0,300,peer,50,Strength::Standard,Scope::Peer),20);
        assert_eq!(axis(-20,0,300,peer,50,Strength::Standard,Scope::Peer),0);
        assert_eq!(axis(320,0,300,peer,50,Strength::Standard,Scope::Peer),300);
        assert_eq!(axis(18,0,300,None,50,Strength::Standard,Scope::Peer),18);
        let mut mode=Scope::default();
        for (expected,label) in [(Scope::Both,b"SNAP BOTH".as_slice()),(Scope::WorkArea,b"SNAP AREA"),(Scope::Peer,b"SNAP PEER")]{
            assert_eq!(mode,expected);assert_eq!(mode.label(),label);mode=mode.next();
        }
        assert_eq!(mode,Scope::default());
    }
    #[test]
    fn axis_constraints_preserve_capture_origin_and_ignore_disallowed_pointer_motion(){
        let origin=(45,75);let next=(0,48);
        let mut mode=Axis::default();
        for (expected,label,position,x,y) in [
            (Axis::Free,b"AXIS FREE".as_slice(),(0,48),true,true),
            (Axis::Horizontal,b"AXIS X",(0,75),true,false),
            (Axis::Vertical,b"AXIS Y",(45,48),false,true),
        ]{
            assert_eq!(mode,expected);assert_eq!(mode.label(),label);
            assert_eq!(mode.restrict(next,origin),position);
            assert_eq!(mode.moved((60,85),(61,85)),x);
            assert_eq!(mode.moved((60,85),(60,86)),y);
            assert!(!mode.moved((60,85),(60,85)));
            mode=mode.next();
        }
        assert_eq!(mode,Axis::default());
    }
    #[test]
    fn reset_captures_only_exact_nondefault_drag_settings_and_invalidates_on_new_edits(){
        let defaults=Preferences::default();
        let modified=Preferences{enabled:true,strength:Strength::Wide,scope:Scope::Peer,axis:Axis::Vertical,locked:[true,false]};
        let mut reset=Reset::default();
        assert!(!reset.enabled(defaults));assert_eq!(reset.apply(defaults),None);
        assert_eq!(reset.apply(modified),Some((defaults,false)));
        assert!(reset.can_undo(defaults));
        assert_eq!(reset.apply(defaults),Some((modified,true)));
        assert!(!reset.can_undo(defaults));
        assert_eq!(reset.apply(modified),Some((defaults,false)));
        reset.changed();assert!(!reset.can_undo(defaults));
        let newer=Preferences{axis:Axis::Horizontal,..defaults};
        assert_eq!(reset.apply(newer),Some((defaults,false)));
        assert_eq!(reset.apply(defaults),Some((newer,true)));
    }
    #[test]
    fn peer_snap_uses_both_edges_and_ignores_minimized_windows(){
        let moving=w(45,75,300,214,false);
        let peer=w(340,320,240,140,false);
        assert_eq!(position((35,104),(800,600),moving,peer,Strength::Standard,Scope::Both),(40,106));
        assert_eq!(position((35,104),(800,600),moving,w(340,320,240,140,true),Strength::Standard,Scope::Both),(35,104));
        assert_eq!(position((335,317),(800,600),moving,peer,Strength::Standard,Scope::Both),(340,320));
        for size in [(640,480),(1280,800)]{
            let max=(size.0-moving.width,size.1-42-moving.height);
            for y in [-200,48,53,2000] { for x in [-200,4,300,2000] {
                let p=position((x,y),size,moving,peer,Strength::Standard,Scope::Both);
                assert!(p.0<=max.0 && (48..=max.1).contains(&p.1));
            }}
        }
    }
}
