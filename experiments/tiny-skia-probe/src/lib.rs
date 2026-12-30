//! Standalone candidate evaluation only. No dependency of the native
//! desktop, no framebuffer or system-call authority, no guest allocator claim.
#![no_std]

use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Rect, Transform};

pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 240;
pub const BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;
const X: usize = 20;
const Y: usize = 40;
const W: usize = 180;
const H: usize = 72;
const R: f32 = 12.0;
const INK: [u8; 4] = [38, 53, 80, 255];

fn paint(antialiased: bool) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(INK[0], INK[1], INK[2], INK[3]);
    paint.anti_alias = antialiased;
    paint
}

/// Control: same integer rectangle and opaque RGBA pixels as the scalar
/// clip-and-fill operation. Only a preallocated disposable buffer is used.
pub fn scalar_rect(bytes: &mut [u8]) -> bool {
    if bytes.len() != BYTES { return false; }
    for row in bytes.chunks_exact_mut(WIDTH as usize * 4).skip(Y).take(H) {
        for pixel in row[X*4..(X+W)*4].chunks_exact_mut(4) {
            pixel.copy_from_slice(&INK);
        }
    }
    true
}

pub fn candidate_rect(bytes: &mut [u8]) -> bool {
    if bytes.len() != BYTES { return false; }
    let Some(mut pix)=PixmapMut::from_bytes(bytes,WIDTH,HEIGHT) else {return false;};
    let Some(rect)=Rect::from_xywh(X as f32,Y as f32,W as f32,H as f32) else {return false;};
    pix.fill_rect(rect,&paint(false),Transform::identity(),None);
    true
}

/// Gap under evaluation: an antialiased rounded selection plate. Native
/// rectangular fill has no path coverage; this candidate uses fixed geometry.
/// Path construction can allocate: a target rlib alone is not a guest heap test.
pub fn candidate_rounded(bytes: &mut [u8]) -> bool {
    if bytes.len()!=BYTES {return false;}
    let Some(mut pix)=PixmapMut::from_bytes(bytes,WIDTH,HEIGHT) else {return false;};
    let (l,t,r,b)=(X as f32,Y as f32,(X+W) as f32,(Y+H) as f32);
    let k=R*0.55228475;
    let mut path=PathBuilder::new();
    path.move_to(l+R,t);
    path.line_to(r-R,t);
    path.cubic_to(r-R+k,t,r,t+R-k,r,t+R);
    path.line_to(r,b-R);
    path.cubic_to(r,b-R+k,r-R+k,b,r-R,b);
    path.line_to(l+R,b);
    path.cubic_to(l+R-k,b,l,b-R+k,l,b-R);
    path.line_to(l,t+R);
    path.cubic_to(l,t+R-k,l+R-k,t,l+R,t);
    path.close();
    let Some(path)=path.finish() else {return false;};
    pix.fill_path(&path,&paint(true),FillRule::Winding,Transform::identity(),None);
    true
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;

    #[test]
    fn rectangle_matches_scalar_exact_rgba_and_rejects_wrong_lengths() {
        let mut baseline=vec![0;BYTES];
        let mut candidate=vec![0;BYTES];
        assert!(scalar_rect(&mut baseline));
        assert!(candidate_rect(&mut candidate));
        assert_eq!(baseline,candidate);
        assert!(!candidate_rect(&mut candidate[..BYTES-1]));
        assert!(!candidate_rounded(&mut candidate[..BYTES-1]));
    }

    #[test]
    fn rounded_plate_has_exact_interior_transparent_outside_and_subpixel_edges() {
        let mut guarded=vec![0xa5;BYTES+32];
        let bytes=&mut guarded[16..16+BYTES];bytes.fill(0);
        assert!(candidate_rounded(bytes));
        let mut partial=0usize;let mut opaque=0usize;
        for y in 0..HEIGHT as usize {
            for x in 0..WIDTH as usize {
                let p=&bytes[(y*WIDTH as usize+x)*4..][..4];
                if x<X||x>=X+W||y<Y||y>=Y+H {assert_eq!(p,&[0,0,0,0]);}
                if (X+12..X+W-12).contains(&x)&&(Y+12..Y+H-12).contains(&y) {assert_eq!(p,&INK);}
                if p[3]==255 {assert_eq!(p,&INK);opaque+=1;}
                if p[3]>0&&p[3]<255 {
                    partial+=1;
                    assert!(p[..3].iter().all(|&channel|channel<=p[3]));
                }
            }
        }
        assert!(partial>0&&partial<200);
        assert!(opaque>W*H-4*12*12);
        assert_eq!(&guarded[..16],&[0xa5;16]);assert_eq!(&guarded[16+BYTES..],&[0xa5;16]);
    }
}
