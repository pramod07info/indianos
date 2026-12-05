//! Experimental software-renderer scanline adapter. Not used by normal boot.
//! The source contains opaque RGB samples, not packed BGRA or premultiplied RGBA.
//! Converting a row is deliberately separate from registering or publishing a canvas.
use crate::pixel_protocol::{NATIVE_CANVAS_HEIGHT, NATIVE_CANVAS_WIDTH};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowError {
    WrongCanvasSize,
    OutsideCanvas,
    InvalidSource,
}

#[derive(Clone, Copy)]
pub enum Samples<'a> {
    Rgb888(&'a [[u8; 3]]),
    /// Logical RGB565 words, not byte-order-dependent input bytes.
    Rgb565(&'a [u16]),
}

impl Samples<'_> {
    fn len(self) -> usize {
        match self {
            Self::Rgb888(samples) => samples.len(),
            Self::Rgb565(samples) => samples.len(),
        }
    }

    fn pixel(self, index: usize) -> u32 {
        match self {
            Self::Rgb888(samples) => {
                let [red, green, blue] = samples[index];
                opaque(red, green, blue)
            }
            Self::Rgb565(samples) => {
                let word = samples[index];
                let red = (word >> 11) as u8;
                let green = ((word >> 5) & 0x3f) as u8;
                let blue = (word & 0x1f) as u8;
                opaque((red << 3) | (red >> 2), (green << 2) | (green >> 4), (blue << 3) | (blue >> 2))
            }
        }
    }
}

fn opaque(red: u8, green: u8, blue: u8) -> u32 {
    0xff00_0000 | (u32::from(red) << 16) | (u32::from(green) << 8) | u32::from(blue)
}

#[derive(Clone, Copy)]
pub struct Source<'a> {
    samples: Samples<'a>,
    width: usize,
    height: usize,
    stride: usize,
}

impl<'a> Source<'a> {
    /// Stride is measured in samples. The final row need not store padding.
    pub fn new(samples: Samples<'a>, width: usize, height: usize, stride: usize) -> Result<Self, RowError> {
        if width == 0 || height == 0 || width > NATIVE_CANVAS_WIDTH || height > NATIVE_CANVAS_HEIGHT || stride < width {
            return Err(RowError::InvalidSource);
        }
        let needed = (height - 1).checked_mul(stride).and_then(|start| start.checked_add(width));
        if !matches!(needed, Some(len) if len <= samples.len()) {
            return Err(RowError::InvalidSource);
        }
        Ok(Self { samples, width, height, stride })
    }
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
    for (i, out) in canvas[start..start + samples.len()].iter_mut().enumerate() {
        *out = Samples::Rgb888(samples).pixel(i);
    }
    Ok(())
}
