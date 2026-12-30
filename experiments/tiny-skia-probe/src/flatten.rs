//! Candidate-only conversion of bounded premultiplied tile coverage against
//! an explicit opaque background. No transparency or new wire format is
//! introduced to the existing opaque RGB888 adapter.
use crate::{TILE_BYTES,TILE_HEIGHT,TILE_WIDTH};

pub const TILE_PIXELS:usize=TILE_WIDTH as usize*TILE_HEIGHT as usize;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FlattenError{WrongSize,InvalidPremultiplied}

/// Validate all shapes and premultiplication before touching the output.
/// Source is premultiplied RGBA; background and destination are opaque RGB.
pub fn flatten_tile(tile:&[u8],background:&[[u8;3]],out:&mut[[u8;3]])->Result<(),FlattenError>{
    if tile.len()!=TILE_BYTES||background.len()!=TILE_PIXELS||out.len()!=TILE_PIXELS{
        return Err(FlattenError::WrongSize);
    }
    if tile.chunks_exact(4).any(|p|p[..3].iter().any(|&v|v>p[3])){
        return Err(FlattenError::InvalidPremultiplied);
    }
    for ((p,bg),dst) in tile.chunks_exact(4).zip(background).zip(out){
        let remaining=u32::from(255-p[3]);
        for channel in 0..3{
            // Round to nearest byte. Premultiplied source guarantees this
            // sum is within 0..255, including the two exact opacity endpoints.
            dst[channel]=(u32::from(p[channel])+(u32::from(bg[channel])*remaining+127)/255) as u8;
        }
    }
    Ok(())
}
