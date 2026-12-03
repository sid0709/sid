use gpui::WindowAppearance;
use objc::{class, msg_send, runtime::Object, sel, sel_impl};

const LIGHT: &[u8] = include_bytes!("../../../../assets/icon/AppIcon-1024.png");
const DARK: &[u8] = include_bytes!("../../../../assets/icon/AppIcon-Dark-1024.png");

/// Shows the light or dark S-loop tile in the Dock.
///
/// A packaged app already carries the light tile as its bundle icon. While the
/// system is in dark mode, the dark tile replaces it. A launch outside the app
/// bundle has no bundle icon, so either tile is applied from here.
pub(crate) fn sync_dock_icon(appearance: WindowAppearance) {
    let dark = matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    let artwork = if dark {
        Some(DARK)
    } else if bundle_has_icon() {
        None
    } else {
        Some(LIGHT)
    };
    // SAFETY: The PNG bytes outlive this call. NSData copies them, NSImage copies
    // the pixels, and NSApp retains the image. A null image restores the bundle icon.
    unsafe { set_application_icon(artwork) }
}

fn bundle_has_icon() -> bool {
    std::env::current_exe().ok().is_some_and(|executable| {
        executable
            .parent()
            .is_some_and(|directory| directory.join("../Resources/AppIcon.icns").is_file())
    })
}

/// # Safety
/// `artwork` must stay valid for this call when it is present. NSData copies those bytes.
unsafe fn set_application_icon(artwork: Option<&[u8]>) {
    let image = match artwork {
        Some(bytes) => unsafe { image_from_png(bytes) },
        None => std::ptr::null_mut(),
    };
    if artwork.is_some() && image.is_null() {
        return;
    }
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, setApplicationIconImage: image];
        if !image.is_null() {
            let _: () = msg_send![image, release];
        }
    }
}

/// # Safety
/// `bytes` must stay valid for this call. The returned image is owned by the caller.
unsafe fn image_from_png(bytes: &[u8]) -> *mut Object {
    unsafe {
        let data: *mut Object =
            msg_send![class!(NSData), dataWithBytes: bytes.as_ptr() length: bytes.len()];
        let image: *mut Object = msg_send![class!(NSImage), alloc];
        msg_send![image, initWithData: data]
    }
}
