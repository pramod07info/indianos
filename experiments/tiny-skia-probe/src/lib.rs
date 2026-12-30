//! Standalone candidate evaluation only. No dependency of the native
//! desktop, no framebuffer or system-call authority, no guest allocator claim.
#![no_std]

use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Rect, Transform};
pub mod flatten;
#[cfg(test)]
#[path="../../../rust/kernel_core/src/pixel_protocol.rs"]
mod pixel_protocol;
#[cfg(test)]
#[path="../../../userland/rust/src/ui/shared/software_surface_probe.rs"]
mod software_surface_probe;

pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 240;
pub const BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;
const X: usize = 20;
const Y: usize = 40;
const W: usize = 180;
const H: usize = 72;
const R: f32 = 12.0;
pub const TILE_WIDTH:u32=W as u32+2;
pub const TILE_HEIGHT:u32=H as u32+2;
pub const TILE_BYTES:usize=TILE_WIDTH as usize*TILE_HEIGHT as usize*4;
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

/// A one-pixel gutter preserves the complete rounded selection plate
/// coverage without allocating the surrounding 320x240 transparent raster.
pub fn candidate_rect_tile(bytes:&mut[u8])->bool{
    if bytes.len()!=TILE_BYTES{return false;}
    let Some(mut pix)=PixmapMut::from_bytes(bytes,TILE_WIDTH,TILE_HEIGHT)else{return false;};
    let Some(rect)=Rect::from_xywh(1.0,1.0,W as f32,H as f32)else{return false;};
    pix.fill_rect(rect,&paint(false),Transform::identity(),None);
    true
}

/// Gap under evaluation: an antialiased rounded selection plate. Native
/// rectangular fill has no path coverage; this candidate uses fixed geometry.
/// Path construction can allocate: a target rlib alone is not a guest heap test.
pub fn candidate_rounded(bytes:&mut[u8])->bool{
    if bytes.len()!=BYTES{return false;}
    let Some(mut pix)=PixmapMut::from_bytes(bytes,WIDTH,HEIGHT)else{return false;};
    rounded(&mut pix,X as f32,Y as f32)
}

pub fn candidate_rounded_tile(bytes:&mut[u8])->bool{
    if bytes.len()!=TILE_BYTES{return false;}
    let Some(mut pix)=PixmapMut::from_bytes(bytes,TILE_WIDTH,TILE_HEIGHT)else{return false;};
    rounded(&mut pix,1.0,1.0)
}

fn rounded(pix:&mut PixmapMut<'_>,l:f32,t:f32)->bool{
    let (r,b)=(l+W as f32,t+H as f32);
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
    let Some(path)=path.finish()else{return false;};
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
    fn reusable_row_conversion_matches_complete_tile_and_rejects_invalid_rows(){
        use crate::flatten::{flatten_tile,flatten_row,TILE_PIXELS,FlattenError};
        let mut tile=vec![0;TILE_BYTES];assert!(candidate_rounded_tile(&mut tile));
        let background:std::vec::Vec<[u8;3]>=(0..TILE_PIXELS).map(|i|[(i%256) as u8,((i*3)%256) as u8,((i*7)%256) as u8]).collect();
        let mut full=vec![[0;3];TILE_PIXELS];flatten_tile(&tile,&background,&mut full).unwrap();
        let w=TILE_WIDTH as usize;let mut scratch=[[0;3];TILE_WIDTH as usize];
        for (i,row) in tile.chunks_exact(w*4).enumerate(){
            flatten_row(row,&background[i*w..(i+1)*w],&mut scratch).unwrap();
            assert_eq!(&scratch,&full[i*w..(i+1)*w]);
        }
        let saved=scratch;
        assert_eq!(flatten_row(&tile[..w*4-1],&background[..w],&mut scratch),Err(FlattenError::WrongSize));
        tile[0..4].copy_from_slice(&[2,0,0,1]);
        assert_eq!(flatten_row(&tile[..w*4],&background[..w],&mut scratch),Err(FlattenError::InvalidPremultiplied));
        assert_eq!(scratch,saved);
    }

    #[test]
    fn opaque_flatten_matches_reference_endpoints_and_rejects_invalid_atomically(){
        use crate::flatten::{flatten_tile,TILE_PIXELS,FlattenError};
        let mut tile=vec![0;TILE_BYTES];let bg=vec![[50,100,200];TILE_PIXELS];
        let mut out=vec![[7,8,9];TILE_PIXELS];
        tile[0..4].copy_from_slice(&[10,20,30,255]);
        tile[4..8].copy_from_slice(&[0,0,0,0]);
        tile[8..12].copy_from_slice(&[64,32,0,128]);
        assert_eq!(flatten_tile(&tile,&bg,&mut out),Ok(()));
        assert_eq!(out[0],[10,20,30]);assert_eq!(out[1],bg[1]);assert_eq!(out[2],[89,82,100]);
        let saved=out.clone();
        assert_eq!(flatten_tile(&tile[..TILE_BYTES-1],&bg,&mut out),Err(FlattenError::WrongSize));
        tile[TILE_BYTES-4..].copy_from_slice(&[129,0,0,128]);
        assert_eq!(flatten_tile(&tile,&bg,&mut out),Err(FlattenError::InvalidPremultiplied));
        assert_eq!(out,saved);
    }

    #[test]
    fn flattened_rounded_tile_passes_existing_opaque_patch_adapter(){
        use crate::flatten::{flatten_tile,TILE_PIXELS};
        use crate::software_surface_probe::{Source,Samples,Patch,Rect,apply_patches};
        let mut tile=vec![0;TILE_BYTES];assert!(candidate_rounded_tile(&mut tile));
        let mut native=vec![0xff000000u32;(WIDTH*HEIGHT) as usize];
        let mut full=vec![0;BYTES];let mut background=vec![[0;3];TILE_PIXELS];
        // Nonuniform opaque background proves transparent coverage reveals
        // exact existing pixels rather than a synthesized uniform backdrop.
        for y in 0..HEIGHT as usize{for x in 0..WIDTH as usize{
            let rgb=[(x%256) as u8,(y%256) as u8,((x+y)%256) as u8];
            let i=y*WIDTH as usize+x;native[i]=0xff000000|u32::from(rgb[0])<<16|u32::from(rgb[1])<<8|u32::from(rgb[2]);
            full[i*4..i*4+4].copy_from_slice(&[rgb[0],rgb[1],rgb[2],255]);
            if (X-1..X-1+TILE_WIDTH as usize).contains(&x)&&(Y-1..Y-1+TILE_HEIGHT as usize).contains(&y){
                background[(y-(Y-1))*TILE_WIDTH as usize+x-(X-1)]=rgb;
            }
        }}
        let before=native.clone();
        let mut opaque=vec![[0;3];TILE_PIXELS];
        flatten_tile(&tile,&background,&mut opaque).unwrap();
        let src=Source::new(Samples::Rgb888(&opaque),TILE_WIDTH as usize,TILE_HEIGHT as usize,TILE_WIDTH as usize).unwrap();
        let patch=Patch{source:src,crop:Rect{x:0,y:0,width:TILE_WIDTH as usize,height:TILE_HEIGHT as usize},destination:(X-1,Y-1)};
        let damage=apply_patches(&mut native,&[patch]).unwrap().unwrap();
        assert!(damage.x>=X&&damage.y>=Y&&damage.x+damage.width<=X+W&&damage.y+damage.height<=Y+H);
        let tile_ref=tiny_skia::PixmapRef::from_bytes(&tile,TILE_WIDTH,TILE_HEIGHT).unwrap();
        let mut reference=tiny_skia::PixmapMut::from_bytes(&mut full,WIDTH,HEIGHT).unwrap();
        reference.draw_pixmap((X-1) as i32,(Y-1) as i32,tile_ref,&tiny_skia::PixmapPaint::default(),Transform::identity(),None);
        let mut largest_delta=0;
        for (i,p) in full.chunks_exact(4).enumerate(){
            assert_eq!(p[3],255);
            let x=i%WIDTH as usize;let y=i/WIDTH as usize;let v=native[i];
            if !(X..X+W).contains(&x)||!(Y..Y+H).contains(&y){assert_eq!(v,before[i]);}
            assert_eq!(v>>24,255);
            if (X-1..X-1+TILE_WIDTH as usize).contains(&x)&&(Y-1..Y-1+TILE_HEIGHT as usize).contains(&y){
                let local=((y-(Y-1))*TILE_WIDTH as usize+x-(X-1))*4;
                if tile[local+3]==0{assert_eq!(v,before[i]);}
                if tile[local+3]==255{assert_eq!(v,0xff263550);}
            }
            for (index,shift) in [16,8,0].into_iter().enumerate(){
                let delta=((v>>shift) as u8).abs_diff(p[index]);
                largest_delta=largest_delta.max(delta);
            }
        }
        // Different renderer rounding is allowed only a one-byte channel
        // difference at subpixel coverage. Fully opaque/transparent pixels
        // were checked independently; do not claim exact blend parity.
        assert!(largest_delta<=1,"max channel delta {largest_delta}");
    }

    #[test]
    fn clipped_tile_reconstructs_the_full_transparent_geometry_byte_for_byte(){
        let routes:[(fn(&mut[u8])->bool,fn(&mut[u8])->bool);2]=[
            (candidate_rect,candidate_rect_tile),(candidate_rounded,candidate_rounded_tile)
        ];
        for (full_draw,tile_draw) in routes {
            let mut full=vec![0;BYTES];
            let mut reconstructed=vec![0;BYTES];
            let mut guarded=vec![0xa5;TILE_BYTES+32];
            let tile=&mut guarded[16..16+TILE_BYTES];tile.fill(0);
            assert!(full_draw(&mut full));assert!(tile_draw(tile));
            for (row,src) in tile.chunks_exact(TILE_WIDTH as usize*4).enumerate(){
                let index=((Y-1+row)*WIDTH as usize+X-1)*4;
                reconstructed[index..index+src.len()].copy_from_slice(src);
            }
            assert_eq!(full,reconstructed);
            assert!(!tile_draw(&mut tile[..TILE_BYTES-1]));
            assert_eq!(&guarded[..16],&[0xa5;16]);
            assert_eq!(&guarded[16+TILE_BYTES..],&[0xa5;16]);
        }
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
