//! Native session-only magnetic drag policy. Default drag remains unchanged.
//! Candidate coordinates are bounded work-area or visible-peer edges.
use super::WindowFrame;
const DISTANCE:i32=8;

fn axis(raw:i32,min:i32,max:i32,peer:Option<(i32,i32)>,extent:i32)->u16{
    let raw=raw.clamp(min,max);
    let mut best=raw;
    let mut distance=DISTANCE+1;
    // Stable ties favor the work-area boundary before a peer edge.
    let mut consider=|candidate:i32|{
        if !(min..=max).contains(&candidate){return;}
        let d=(raw-candidate).abs();
        if d<distance{best=candidate;distance=d;}
    };
    consider(min);consider(max);
    if let Some((start,end))=peer{
        for edge in [start,end-extent,end,start-extent]{consider(edge);}
    }
    best as u16
}

pub(super) fn position(raw:(i32,i32),size:(u16,u16),window:WindowFrame,peer:WindowFrame)->(u16,u16){
    let (w,h)=(i32::from(window.width),i32::from(window.height));
    let peer_x=(!peer.minimized).then_some((i32::from(peer.x),i32::from(peer.x)+i32::from(peer.width)));
    let peer_y=(!peer.minimized).then_some((i32::from(peer.y),i32::from(peer.y)+i32::from(peer.height)));
    (axis(raw.0,0,i32::from(size.0)-w,peer_x,w),axis(raw.1,48,i32::from(size.1)-42-h,peer_y,h))
}

#[cfg(test)]
mod tests{
    use super::*;
    fn w(x:u16,y:u16,width:u16,height:u16,minimized:bool)->WindowFrame{WindowFrame{x,y,width,height,minimized}}
    #[test]
    fn edges_are_bounded_and_ties_prefer_work_area(){
        assert_eq!(axis(7,0,300,Some((10,20)),10),10);
        assert_eq!(axis(4,0,300,Some((8,20)),10),0);
        assert_eq!(axis(18,0,300,Some((10,20)),10),20);
        assert_eq!(axis(19,0,300,None,10),19);
        assert_eq!(axis(-90,0,300,Some((-8,10)),10),0);
        assert_eq!(axis(900,0,300,Some((450,550)),10),300);
    }
    #[test]
    fn peer_snap_uses_both_edges_and_ignores_minimized_windows(){
        let moving=w(45,75,300,214,false);
        let peer=w(340,320,240,140,false);
        assert_eq!(position((35,104),(800,600),moving,peer),(40,106));
        assert_eq!(position((35,104),(800,600),moving,w(340,320,240,140,true)),(35,104));
        assert_eq!(position((335,317),(800,600),moving,peer),(340,320));
        for size in [(640,480),(1280,800)]{
            let max=(size.0-moving.width,size.1-42-moving.height);
            for y in [-200,48,53,2000] { for x in [-200,4,300,2000] {
                let p=position((x,y),size,moving,peer);
                assert!(p.0<=max.0 && (48..=max.1).contains(&p.1));
            }}
        }
    }
}
