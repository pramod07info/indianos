//! Software-renderer pixel adapter for an existing, registered native canvas.
//! Compiled by the desktop pixel tests; not used by normal boot yet.
use crate::pixel_protocol::{NATIVE_CANVAS_HEIGHT, NATIVE_CANVAS_WIDTH};

const CANVAS_LEN: usize = NATIVE_CANVAS_WIDTH * NATIVE_CANVAS_HEIGHT;
pub const MAX_PATCHES: usize = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowError {
    WrongCanvasSize,
    InvalidSource,
    OutsideCanvas,
    TooManyPatches,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Rect {
    fn end_within(self, width: usize, height: usize) -> bool {
        self.width > 0
            && self.height > 0
            && matches!(self.x.checked_add(self.width), Some(end) if end <= width)
            && matches!(self.y.checked_add(self.height), Some(end) if end <= height)
    }
}

#[derive(Clone, Copy)]
pub struct Patch<'a> {
    pub source: Source<'a>,
    pub crop: Rect,
    pub destination: (usize, usize),
}

impl Patch<'_> {
    fn validate(self) -> Result<(), RowError> {
        if !self.crop.end_within(self.source.width, self.source.height) {
            return Err(RowError::InvalidSource);
        }
        let (x, y) = self.destination;
        let target = Rect { x, y, width: self.crop.width, height: self.crop.height };
        if !target.end_within(NATIVE_CANVAS_WIDTH, NATIVE_CANVAS_HEIGHT) {
            return Err(RowError::OutsideCanvas);
        }
        Ok(())
    }
}

/// Apply a bounded batch to the caller's private canvas in slice order.
/// Validation of every crop and destination completes before any writes.
/// Later overlapping patches win. Return a conservative bounding rectangle
/// around pixels changed during the batch (None if no write changed a value).
/// This does not publish a surface or authorize a window.
pub fn apply_patches(canvas: &mut [u32], patches: &[Patch<'_>]) -> Result<Option<Rect>, RowError> {
    if canvas.len() != CANVAS_LEN {
        return Err(RowError::WrongCanvasSize);
    }
    if patches.len() > MAX_PATCHES {
        return Err(RowError::TooManyPatches);
    }
    for patch in patches {
        patch.validate()?;
    }

    let (mut left, mut top, mut right, mut bottom) = (NATIVE_CANVAS_WIDTH, NATIVE_CANVAS_HEIGHT, 0, 0);
    for patch in patches {
        let (x, y) = patch.destination;
        for row in 0..patch.crop.height {
            let input = (patch.crop.y + row) * patch.source.stride + patch.crop.x;
            let output = (y + row) * NATIVE_CANVAS_WIDTH + x;
            for column in 0..patch.crop.width {
                let next = patch.source.samples.pixel(input + column);
                let current = &mut canvas[output + column];
                if *current != next {
                    *current = next;
                    left = left.min(x + column);
                    top = top.min(y + row);
                    right = right.max(x + column + 1);
                    bottom = bottom.max(y + row + 1);
                }
            }
        }
    }
    if right == 0 {
        Ok(None)
    } else {
        Ok(Some(Rect { x: left, y: top, width: right - left, height: bottom - top }))
    }
}

/// Convenience path for a single nonempty opaque RGB888 span.
pub fn write_opaque_rgb_span(
    canvas: &mut [u32],
    x: usize,
    y: usize,
    samples: &[[u8; 3]],
) -> Result<(), RowError> {
    if canvas.len() != CANVAS_LEN {
        return Err(RowError::WrongCanvasSize);
    }
    if samples.is_empty() || samples.len() > NATIVE_CANVAS_WIDTH {
        return Err(RowError::OutsideCanvas);
    }
    let source = Source::new(Samples::Rgb888(samples), samples.len(), 1, samples.len())?;
    let patch = Patch {
        source,
        crop: Rect { x: 0, y: 0, width: samples.len(), height: 1 },
        destination: (x, y),
    };
    apply_patches(canvas, &[patch]).map(|_| ())
}
