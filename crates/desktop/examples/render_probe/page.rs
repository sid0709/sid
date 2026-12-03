//! CPU-side BGRA frames for the only pixel path GPUI 0.2.2 can take from an
//! arbitrary producer.
//!
//! `RenderImage` stores BGRA. The `image` crate's `RgbaImage` is just a byte
//! buffer, so the first byte of each pixel is blue.

use image::{Rgba, RgbaImage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameKey {
    pub width: u32,
    pub height: u32,
    pub scroll: i32,
    pub seed: u8,
}

pub fn seed_for(url: &str) -> u8 {
    url.bytes().fold(1u8, |acc, byte| acc.wrapping_add(byte))
}

/// Build one BGRA frame. Each row is a solid band so the fill stays a memory
/// write, which is the cost this path actually has.
pub fn render_bgra(width: u32, height: u32, scroll: i32, seed: u8) -> RgbaImage {
    let mut image = RgbaImage::new(width, height);
    let stride = width as usize * 4;
    let pixels = image.as_mut_ptr() as *mut u8;
    for y in 0..height as usize {
        let band = ((y as i32 + scroll).div_euclid(36)).rem_euclid(5) as u8;
        let (blue, green, red) = band_color(band.wrapping_add(seed));
        // SAFETY: `pixels` points at width*height RGBA/BGRA bytes owned by `image`.
        unsafe {
            fill_row(
                pixels.add(y * stride),
                width as usize,
                [blue, green, red, 255],
            );
        }
    }

    if height > 8 && width > 8 {
        let marker = (scroll.rem_euclid(height as i32)) as usize;
        // SAFETY: marker is inside the image, which still owns `pixels`.
        unsafe {
            fill_row(
                pixels.add(marker * stride),
                width as usize,
                [40, 96, 220, 255],
            );
        }
    }

    // A small corner block so a URL change is visible even when scroll is 0.
    let block = 24.min(width).min(height);
    for y in 0..block as usize {
        for x in 0..block as usize {
            image.put_pixel(x as u32, y as u32, Rgba([seed, 40, 220, 255]));
        }
    }
    image
}

/// Fill a row with one pixel value by doubling the written prefix.
unsafe fn fill_row(row: *mut u8, width: usize, pixel: [u8; 4]) {
    if width == 0 {
        return;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(pixel.as_ptr(), row, 4);
        let mut filled = 1usize;
        while filled < width {
            let copy = filled.min(width - filled);
            std::ptr::copy_nonoverlapping(row, row.add(filled * 4), copy * 4);
            filled += copy;
        }
    }
}

fn band_color(band: u8) -> (u8, u8, u8) {
    match band % 5 {
        0 => (232, 236, 244),
        1 => (214, 220, 210),
        2 => (196, 214, 232),
        3 => (220, 210, 196),
        _ => (206, 206, 214),
    }
}

/// Largest uploaded frame. Larger windows are scaled down before the copy so a
/// resize cannot allocate an unbounded sprite-atlas texture.
pub fn upload_size(width: u32, height: u32) -> (u32, u32, bool) {
    const MAX_WIDTH: u32 = 1920;
    const MAX_HEIGHT: u32 = 1200;
    if width <= MAX_WIDTH && height <= MAX_HEIGHT {
        return (width.max(1), height.max(1), false);
    }
    let scale =
        (MAX_WIDTH as f32 / width.max(1) as f32).min(MAX_HEIGHT as f32 / height.max(1) as f32);
    let width = ((width as f32) * scale).round().max(1.0) as u32;
    let height = ((height as f32) * scale).round().max(1.0) as u32;
    (width, height, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_is_opaque_and_not_blank() {
        let image = render_bgra(64, 64, 0, 3);
        let pixel = image.get_pixel(40, 40).0;
        assert_eq!(pixel[3], 255);
        assert_ne!(pixel, [0, 0, 0, 255]);
        assert_eq!(image.get_pixel(0, 0).0[2], 220);
    }

    #[test]
    fn upload_size_caps_the_long_edge() {
        let (width, height, capped) = upload_size(4000, 1000);
        assert!(capped);
        assert!(width <= 1920);
        assert!(height <= 1200);
        assert_eq!(upload_size(800, 600), (800, 600, false));
    }
}
