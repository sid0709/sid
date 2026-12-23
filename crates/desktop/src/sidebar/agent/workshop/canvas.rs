//! Paper to draw on: a bitmap of CoreGraphics in plain colours, eight bits each, and the PNG it becomes.

use std::{ffi::c_void, io::Cursor, ptr};

use cocoa::{
    base::id,
    foundation::{NSPoint, NSRect, NSSize},
};

/// `kCGImageAlphaPremultipliedLast`: red, green, blue and how solid, in this order.
const RGBA: u32 = 1;
/// The most pixels a drawing may have: a picture of a hundred megapixels fits, and a file that says it is larger than any
/// picture does not fill the memory.
const MOST_PIXELS: usize = 200_000_000;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: id;
    fn CGColorSpaceCreateWithName(name: id) -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits: usize,
        row: usize,
        space: *mut c_void,
        info: u32,
    ) -> *mut c_void;
    fn CGBitmapContextGetData(context: *mut c_void) -> *const u8;
    fn CGContextRelease(context: *mut c_void);
    fn CGContextScaleCTM(context: *mut c_void, x: f64, y: f64);
    fn CGContextSetRGBFillColor(context: *mut c_void, red: f64, green: f64, blue: f64, alpha: f64);
    fn CGContextFillRect(context: *mut c_void, place: NSRect);
    fn CGContextDrawImage(context: *mut c_void, place: NSRect, image: *const c_void);
}

pub(super) struct Canvas {
    context: *mut c_void,
    width: usize,
    height: usize,
}

impl Canvas {
    /// See-through, for a picture that may be so in parts.
    pub(super) fn clear(width: usize, height: usize) -> Result<Self, String> {
        let fits = width
            .checked_mul(height)
            .is_some_and(|pixels| pixels > 0 && pixels <= MOST_PIXELS);
        if !fits {
            return Err(format!(
                "A picture of {width} by {height} pixels is too large to be drawn."
            ));
        }
        // SAFETY: a new context with memory of its own; the colour space is checked, and released once.
        let context = unsafe {
            let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            if space.is_null() {
                ptr::null_mut()
            } else {
                let context = CGBitmapContextCreate(
                    ptr::null_mut(),
                    width,
                    height,
                    8,
                    width * 4,
                    space,
                    RGBA,
                );
                CGColorSpaceRelease(space);
                context
            }
        };
        if context.is_null() {
            return Err("There is no memory to draw it.".into());
        }
        Ok(Self {
            context,
            width,
            height,
        })
    }

    /// White, as a page is.
    pub(super) fn paper(width: usize, height: usize) -> Result<Self, String> {
        let canvas = Self::clear(width, height)?;
        // SAFETY: the live context made above.
        unsafe {
            CGContextSetRGBFillColor(canvas.context, 1., 1., 1., 1.);
            CGContextFillRect(canvas.context, canvas.whole());
        }
        Ok(canvas)
    }

    pub(super) fn context(&self) -> *mut c_void {
        self.context
    }

    pub(super) fn scale(&self, by: f64) {
        // SAFETY: a live context.
        unsafe { CGContextScaleCTM(self.context, by, by) };
    }

    /// Draws a picture over the whole of it.
    ///
    /// # Safety
    /// `image` is a live `CGImageRef`.
    pub(super) unsafe fn cover(&self, image: *const c_void) {
        // SAFETY: a live context, and the image the caller answers for.
        unsafe { CGContextDrawImage(self.context, self.whole(), image) };
    }

    /// How much of it, out of 1, is not white and outside these places, each the left, top, right and bottom of a box as
    /// parts of the sides.
    pub(super) fn inked_outside(&self, places: &[[f64; 4]]) -> f64 {
        let mut covered = vec![false; self.width * self.height];
        for [left, top, right, bottom] in places {
            // A letter may stand out of its box by a hair.
            let from = |part: f64, side: usize| {
                ((part * side as f64).floor().max(0.) as usize).saturating_sub(1)
            };
            let to = |part: f64, side: usize| {
                ((part * side as f64).ceil().max(0.) as usize)
                    .saturating_add(1)
                    .min(side)
            };
            for row in from(*top, self.height).min(self.height)..to(*bottom, self.height) {
                let (start, end) = (
                    from(*left, self.width).min(self.width),
                    to(*right, self.width),
                );
                if start < end {
                    covered[row * self.width + start..row * self.width + end].fill(true);
                }
            }
        }
        let inked = self
            .pixels()
            .chunks_exact(4)
            .zip(&covered)
            .filter(|(pixel, covered)| !**covered && pixel[..3].iter().any(|colour| *colour < 200))
            .count();
        inked as f64 / covered.len() as f64
    }

    pub(super) fn png(self) -> Result<Vec<u8>, String> {
        let mut pixels = self.pixels().to_vec();
        // CoreGraphics keeps the colours of a see-through part weakened by how see-through it is; a PNG does not.
        for pixel in pixels.chunks_exact_mut(4) {
            let solid = u32::from(pixel[3]);
            if solid > 0 && solid < 255 {
                for colour in &mut pixel[..3] {
                    *colour = (u32::from(*colour) * 255 / solid).min(255) as u8;
                }
            }
        }
        let picture = image::RgbaImage::from_raw(self.width as u32, self.height as u32, pixels);
        let picture =
            image::DynamicImage::ImageRgba8(picture.ok_or("The picture could not be made.")?);
        // Most have nothing see-through, and are a quarter smaller without saying so.
        let solid = self
            .pixels()
            .iter()
            .skip(3)
            .step_by(4)
            .all(|solid| *solid == 255);
        let picture = if solid {
            picture.to_rgb8().into()
        } else {
            picture
        };
        let mut out = Cursor::new(Vec::new());
        picture
            .write_to(&mut out, image::ImageFormat::Png)
            .map_err(|error| format!("The picture could not be written: {error}"))?;
        Ok(out.into_inner())
    }

    fn whole(&self) -> NSRect {
        NSRect::new(
            NSPoint::new(0., 0.),
            NSSize::new(self.width as f64, self.height as f64),
        )
    }

    /// The pixels, from the top row down.
    fn pixels(&self) -> &[u8] {
        // SAFETY: the context's own memory, `width * 4` bytes for each of its `height` rows as it was made, which lives as
        // long as the context does.
        unsafe {
            std::slice::from_raw_parts(
                CGBitmapContextGetData(self.context),
                self.width * self.height * 4,
            )
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: the context made in `clear`, released once.
        unsafe { CGContextRelease(self.context) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Of a dark picture that part is told that no words stand on, whichever side it is on.
    #[test]
    fn what_no_place_covers_is_told() {
        let canvas = Canvas::clear(40, 20).unwrap();
        // SAFETY: the live context made above.
        unsafe {
            CGContextSetRGBFillColor(canvas.context, 0., 0., 0., 1.);
            CGContextFillRect(canvas.context, canvas.whole());
        }
        let outside = |place: [f64; 4]| canvas.inked_outside(&[place]);
        assert_eq!(canvas.inked_outside(&[]), 1.);
        assert_eq!(outside([0., 0., 1., 1.]), 0.);
        for half in [
            [0.5, 0., 1., 1.],
            [0., 0., 0.5, 1.],
            [0., 0.5, 1., 1.],
            [0., 0., 1., 0.5],
        ] {
            assert!((0.4..0.5).contains(&outside(half)), "{half:?}");
        }
        // What is beside the page covers nothing of it, and so does a place whose sides are the wrong way round.
        assert_eq!(outside([1.2, 0., 1.4, 1.]), 1.);
        assert_eq!(outside([0.9, 0., 0.1, 1.]), 1.);
    }

    #[test]
    fn what_is_larger_than_any_picture_is_not_drawn() {
        for (width, height) in [(20_000, 20_000), (0, 5), (usize::MAX, 2)] {
            let refused = Canvas::clear(width, height).map(|_| ());
            assert!(refused.unwrap_err().contains("too large"), "{width}");
        }
    }
}
