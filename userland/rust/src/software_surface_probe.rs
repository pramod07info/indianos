//! Experimental software-renderer scanline adapter. Not used by normal boot.
//! The source contains opaque RGB samples, not packed BGRA or premultiplied RGBA.
//! Converting a row is deliberately separate from registering or publishing a canvas.
use crate::pixel_protocol::{NATIVE_CANVAS_HEIGHT, NATIVE_CANVAS_WIDTH};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowError {
    WrongCanvasSize,
    OutsideCanvas,
}

/// Copy a span into the existing tightly-packed native canvas as 0xffRRGGBB.
/// All dimensions are validated before writing; an error leaves the canvas unchanged.
/// Adjacent pixels and all other rows are left intact. Empty spans are rejected.
pub fn write_opaque_rgb_span(
    canvas: &mut [u32],
    x: usize,
    y: usize,
    samples: &[[u8; 3]],
) -> Result<(), RowError> {
    if canvas.len() != NATIVE_CANVAS_WIDTH * NATIVE_CANVAS_HEIGHT {
        return Err(RowError::WrongCanvasSize);
    }
    if y >= NATIVE_CANVAS_HEIGHT
        || x >= NATIVE_CANVAS_WIDTH
        || samples.is_empty()
        || samples.len() > NATIVE_CANVAS_WIDTH - x
    {
        return Err(RowError::OutsideCanvas);
    }
    let start = y * NATIVE_CANVAS_WIDTH + x;
    for (out, &[red, green, blue]) in canvas[start..start + samples.len()].iter_mut().zip(samples) {
        *out = 0xff00_0000 | (u32::from(red) << 16) | (u32::from(green) << 8) | u32::from(blue);
    }
    Ok(())
}
