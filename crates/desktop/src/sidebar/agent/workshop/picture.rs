//! A picture of any kind ImageIO opens, as a PNG: photographs of a phone, scans of several pages. It stands upright, as the
//! camera noted it was held.

use std::{ffi::c_void, path::Path};

use cocoa::base::{YES, id, nil};
use objc::{class, msg_send, sel, sel_impl};

use super::canvas::Canvas;
use crate::foundation::{Pool, dictionary, file_url};

/// The longest side a picture is given, in pixels: more than any camera makes.
const LONGEST_SIDE: u32 = 16_384;

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImageSourceCreateThumbnailFromImageAlways: id;
    static kCGImageSourceCreateThumbnailWithTransform: id;
    static kCGImageSourceThumbnailMaxPixelSize: id;
    fn CGImageSourceCreateWithURL(url: id, options: id) -> *const c_void;
    fn CGImageSourceGetCount(source: *const c_void) -> usize;
    fn CGImageSourceCreateThumbnailAtIndex(
        source: *const c_void,
        index: usize,
        options: id,
    ) -> *const c_void;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGImageGetWidth(image: *const c_void) -> usize;
    fn CGImageGetHeight(image: *const c_void) -> usize;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

/// An object made by a `Create` function, released once.
struct Owned(*const c_void);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: a live object this value owns, which is only made of one that was checked.
        unsafe { CFRelease(self.0) };
    }
}

/// The picture at `file` as a PNG; of one that holds several, as a scan of many pages does, the one with this number.
pub(super) fn drawn(file: &Path, number: usize) -> Result<Vec<u8>, String> {
    let _pool = Pool::new();
    let broken = || "The picture is broken, or of a kind this computer does not open.".to_string();
    // SAFETY: ImageIO calls with toll-free bridged Foundation objects; what a `Create` function gives is checked, and owned
    // from there on; the index is below the count.
    unsafe {
        let source = CGImageSourceCreateWithURL(file_url(file), nil);
        if source.is_null() {
            return Err(broken());
        }
        let source = Owned(source);
        let count = CGImageSourceGetCount(source.0);
        if count == 0 {
            return Err(broken());
        }
        if number == 0 || number > count {
            return Err(format!(
                "There is no picture {number} in the file: it holds {count}."
            ));
        }
        let on: id = msg_send![class!(NSNumber), numberWithBool: YES];
        let side: id = msg_send![class!(NSNumber), numberWithUnsignedInt: LONGEST_SIDE];
        // The size is the most a side may have, so a smaller picture keeps its own.
        let options = dictionary(&[
            (kCGImageSourceCreateThumbnailFromImageAlways, on),
            (kCGImageSourceCreateThumbnailWithTransform, on),
            (kCGImageSourceThumbnailMaxPixelSize, side),
        ]);
        let image = CGImageSourceCreateThumbnailAtIndex(source.0, number - 1, options);
        if image.is_null() {
            return Err(broken());
        }
        let image = Owned(image);
        let canvas = Canvas::clear(CGImageGetWidth(image.0), CGImageGetHeight(image.0))?;
        canvas.cover(image.0);
        canvas.png()
    }
}
