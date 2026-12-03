#![allow(deprecated, unexpected_cfgs)]

use cocoa::{
    base::{id, nil},
    foundation::NSRect,
};
use objc::{class, msg_send, rc::StrongPtr, sel, sel_impl};

#[link(name = "CoreImage", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGImageRelease(image: *mut std::ffi::c_void);
}

pub(super) fn encode(text: &str) -> Option<Vec<u8>> {
    let png = platform_png(text)?;
    let code = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .ok()?
        .to_luma8();
    const QUIET_ZONE: u32 = 4;
    let mut padded = image::GrayImage::from_pixel(
        code.width() + 2 * QUIET_ZONE,
        code.height() + 2 * QUIET_ZONE,
        image::Luma([255]),
    );
    image::imageops::replace(&mut padded, &code, QUIET_ZONE.into(), QUIET_ZONE.into());
    let mut bytes = std::io::Cursor::new(Vec::new());
    padded.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
    Some(bytes.into_inner())
}

fn platform_png(text: &str) -> Option<Vec<u8>> {
    // SAFETY: The filter and bitmap objects are created and used on the AppKit thread.
    // NSData copies the input, and the PNG bytes are copied before its owner can release them.
    unsafe {
        let message: id =
            msg_send![class!(NSData), dataWithBytes: text.as_ptr() length: text.len()];
        let name = string("CIQRCodeGenerator");
        let filter: id = msg_send![class!(CIFilter), filterWithName: *name];
        if filter.is_null() {
            return None;
        }
        let key = string("inputMessage");
        let _: () = msg_send![filter, setValue: message forKey: *key];
        let image: id = msg_send![filter, outputImage];
        if image.is_null() {
            return None;
        }
        let extent: NSRect = msg_send![image, extent];
        let context: id = msg_send![class!(CIContext), contextWithOptions: nil];
        let rendered: *mut std::ffi::c_void =
            msg_send![context, createCGImage: image fromRect: extent];
        if rendered.is_null() {
            return None;
        }
        let bitmap: id = msg_send![class!(NSBitmapImageRep), alloc];
        let bitmap = StrongPtr::new(msg_send![bitmap, initWithCGImage: rendered]);
        CGImageRelease(rendered);
        let options: id = msg_send![class!(NSDictionary), dictionary];
        const PNG_FILE_TYPE: usize = 4;
        let png: id =
            msg_send![*bitmap, representationUsingType: PNG_FILE_TYPE properties: options];
        if png.is_null() {
            return None;
        }
        let length: usize = msg_send![png, length];
        let bytes: *const u8 = msg_send![png, bytes];
        (!bytes.is_null()).then(|| std::slice::from_raw_parts(bytes, length).to_vec())
    }
}

unsafe fn string(value: &str) -> StrongPtr {
    use cocoa::foundation::NSString as _;
    // SAFETY: NSString copies the input UTF-8 during initialization.
    unsafe { StrongPtr::new(cocoa::foundation::NSString::alloc(nil).init_str(value)) }
}
