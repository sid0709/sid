//! PDFs through PDFKit, Word and other documents through `textutil`, which comes with macOS, and
//! pictures through ImageIO.

use std::{
    ffi::{CStr, c_char, c_void},
    io::Read as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr, thread,
    time::{Duration, Instant},
};

use cocoa::{
    base::{NO, YES, id, nil},
    foundation::{NSAutoreleasePool, NSRect, NSSize, NSString, NSUInteger},
};
use memory_vault::{Reading, analyze::MAX_TEXT_CHARS, names::random_id};
use objc::{class, msg_send, runtime::BOOL, sel, sel_impl};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{PICTURE_SIDE, beginning, nothing, words};

/// The pages of a PDF read for its text.
const PAGES: NSUInteger = 12;
/// A PDF with less text than this on its pages is taken for a scan.
const ENOUGH_TEXT: usize = 40;
/// `kPDFDisplayBoxMediaBox`.
const MEDIA_BOX: isize = 0;

#[link(name = "PDFKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImageSourceCreateThumbnailFromImageAlways: id;
    static kCGImageSourceCreateThumbnailWithTransform: id;
    static kCGImageSourceThumbnailMaxPixelSize: id;
    static kCGImageDestinationLossyCompressionQuality: id;
    fn CGImageSourceCreateWithURL(url: id, options: id) -> *const c_void;
    fn CGImageSourceCreateThumbnailAtIndex(
        source: *const c_void,
        index: usize,
        options: id,
    ) -> *const c_void;
    fn CGImageDestinationCreateWithURL(
        url: id,
        kind: id,
        count: usize,
        options: id,
    ) -> *const c_void;
    fn CGImageDestinationAddImage(destination: *const c_void, image: *const c_void, properties: id);
    fn CGImageDestinationFinalize(destination: *const c_void) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

/// Objective-C objects made on the vault's thread go when this does.
struct Pool(id);

impl Pool {
    fn new() -> Self {
        // SAFETY: a new pool, drained by this value on the same thread.
        Self(unsafe { msg_send![class!(NSAutoreleasePool), new] })
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: the pool made in `new`, drained once.
        unsafe {
            let _: () = msg_send![self.0, drain];
        }
    }
}

pub(super) fn pdf(file: &Path, folder: &Path, reads_images: bool) -> Reading {
    let _pool = Pool::new();
    // SAFETY: PDFKit calls with their documented types, on objects checked for nil, inside the
    // pool above. Page indexes are below the page count.
    unsafe {
        let document: id = msg_send![class!(PDFDocument), alloc];
        let document: id = msg_send![document, initWithURL: file_url(file)];
        if document == nil {
            return nothing("the PDF could not be opened");
        }
        let _: id = msg_send![document, autorelease];
        let locked: BOOL = msg_send![document, isLocked];
        if locked != NO {
            return nothing("the PDF is locked with a password");
        }
        let count: NSUInteger = msg_send![document, pageCount];
        let mut text = String::new();
        for index in 0..count.min(PAGES) {
            let page: id = msg_send![document, pageAtIndex: index];
            if page != nil {
                let found: id = msg_send![page, string];
                if found != nil {
                    text.push_str(&string(found));
                    text.push('\n');
                }
            }
            if text.graphemes(true).count() >= MAX_TEXT_CHARS {
                break;
            }
        }
        let text = text.trim();
        if text.graphemes(true).count() >= ENOUGH_TEXT {
            return Reading::Text(beginning(text).to_owned());
        }
        // Next to no text: a scan. A picture of its first page, if the model reads pictures.
        if !reads_images {
            return nothing(
                "the PDF has no text in it (a scan?), and the model does not read pictures",
            );
        }
        if count == 0 {
            return nothing("the PDF has no pages");
        }
        let page: id = msg_send![document, pageAtIndex: 0 as NSUInteger];
        if page == nil {
            return nothing("the PDF has no pages");
        }
        let bounds: NSRect = msg_send![page, boundsForBox: MEDIA_BOX];
        if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
            return nothing("the PDF has an empty page");
        }
        let scale = f64::from(PICTURE_SIDE) / bounds.size.width.max(bounds.size.height);
        let size = NSSize::new(bounds.size.width * scale, bounds.size.height * scale);
        let thumbnail: id = msg_send![page, thumbnailOfSize: size forBox: MEDIA_BOX];
        if thumbnail != nil {
            let image: *const c_void = msg_send![thumbnail,
                CGImageForProposedRect: ptr::null_mut::<NSRect>()
                context: nil
                hints: nil];
            if !image.is_null()
                && let Some(picture) = jpeg(image, folder)
            {
                return Reading::Image(picture);
            }
        }
        nothing("a picture of the PDF could not be made")
    }
}

/// `textutil -convert txt -stdout`, which is not waited for longer than twenty seconds.
pub(super) fn document(file: &Path) -> Reading {
    let spawned = Command::new("/usr/bin/textutil")
        .args(["-convert", "txt", "-stdout"])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut process) = spawned else {
        return nothing("the document reader could not be started");
    };
    let output = process.stdout.take();
    let reader = thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(mut output) = output {
            let _ = output.read_to_end(&mut data);
        }
        data
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    let finished = loop {
        match process.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = process.kill();
                let _ = process.wait();
                break false;
            }
        }
    };
    let data = reader.join().unwrap_or_default();
    if !finished {
        return nothing("the document could not be read");
    }
    words(
        &String::from_utf8_lossy(&data),
        "there is no text in the document",
    )
}

pub(super) fn picture(file: &Path, folder: &Path) -> Reading {
    let _pool = Pool::new();
    // SAFETY: ImageIO calls with toll-free bridged Foundation objects. Each object made by a
    // `Create` function is checked and released once.
    unsafe {
        let source = CGImageSourceCreateWithURL(file_url(file), nil);
        if source.is_null() {
            return nothing("the picture could not be opened");
        }
        let side: id = msg_send![class!(NSNumber), numberWithUnsignedInt: PICTURE_SIDE];
        let on: id = msg_send![class!(NSNumber), numberWithBool: YES];
        let options = dictionary(&[
            (kCGImageSourceCreateThumbnailFromImageAlways, on),
            (kCGImageSourceCreateThumbnailWithTransform, on),
            (kCGImageSourceThumbnailMaxPixelSize, side),
        ]);
        let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options);
        CFRelease(source);
        if image.is_null() {
            return nothing("the picture could not be shrunk");
        }
        let written = jpeg(image, folder);
        CFRelease(image);
        written.map_or_else(
            || nothing("the picture could not be shrunk"),
            Reading::Image,
        )
    }
}

/// Writes `image` as a JPEG of its own in `folder`.
///
/// # Safety
/// `image` is a live `CGImageRef`, and an autorelease pool is in place.
unsafe fn jpeg(image: *const c_void, folder: &Path) -> Option<PathBuf> {
    let path = folder.join(format!("{}.jpg", random_id("", 32)));
    // SAFETY: the arguments are the documented types; the destination is checked and released.
    unsafe {
        let kind = NSString::alloc(nil).init_str("public.jpeg").autorelease();
        let destination = CGImageDestinationCreateWithURL(file_url(&path), kind, 1, nil);
        if destination.is_null() {
            return None;
        }
        let quality: id = msg_send![class!(NSNumber), numberWithDouble: 0.7_f64];
        let properties = dictionary(&[(kCGImageDestinationLossyCompressionQuality, quality)]);
        CGImageDestinationAddImage(destination, image, properties);
        let written = CGImageDestinationFinalize(destination);
        CFRelease(destination);
        written.then_some(path)
    }
}

/// # Safety
/// An autorelease pool is in place.
unsafe fn file_url(path: &Path) -> id {
    // SAFETY: a Foundation string and URL, autoreleased.
    unsafe {
        let path = NSString::alloc(nil)
            .init_str(&path.to_string_lossy())
            .autorelease();
        msg_send![class!(NSURL), fileURLWithPath: path]
    }
}

/// # Safety
/// Every key and value is a live Objective-C object, and an autorelease pool is in place.
unsafe fn dictionary(entries: &[(id, id)]) -> id {
    // SAFETY: an autoreleased mutable dictionary filled with the live objects given.
    unsafe {
        let made: id = msg_send![class!(NSMutableDictionary), dictionary];
        for &(key, value) in entries {
            let _: () = msg_send![made, setObject: value forKey: key];
        }
        made
    }
}

/// # Safety
/// `value` is a live `NSString`.
unsafe fn string(value: id) -> String {
    // SAFETY: `UTF8String` is a NUL-terminated string that lives as long as the pool.
    unsafe {
        let bytes: *const c_char = msg_send![value, UTF8String];
        if bytes.is_null() {
            return String::new();
        }
        CStr::from_ptr(bytes).to_string_lossy().into_owned()
    }
}
