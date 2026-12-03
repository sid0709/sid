#![allow(unexpected_cfgs)]

use std::{cell::Cell, ffi::CString, io, os::unix::ffi::OsStrExt as _};

use cocoa::base::id;
use objc::{
    class, msg_send,
    runtime::{self, BOOL, Class, Imp, Object, Protocol, Sel},
    sel, sel_impl,
};

thread_local! { static SENDING_EVENT: Cell<BOOL> = const { Cell::new(cocoa::base::NO) }; }

pub(crate) fn load_framework(helper: bool) -> io::Result<()> {
    let executable = std::env::current_exe()?;
    let bundle = if helper { "../../.." } else { "../Frameworks" };
    let path = executable
        .parent()
        .ok_or_else(|| io::Error::other("Missing bundle path"))?
        .join(bundle)
        .join(cef::sys::FRAMEWORK_PATH);
    let path = path.canonicalize().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "Chromium framework unavailable at {}. Start SID from its app bundle.",
                path.display()
            ),
        )
    })?;
    let path = CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: CEF copies the null-terminated path in this call. The app controls its bundle.
    if unsafe { cef::load_library(Some(&*path.as_ptr())) } != 1 {
        return Err(io::Error::other("Could not load the Chromium framework"));
    }
    Ok(())
}

pub(crate) fn install_application_methods() -> io::Result<()> {
    let application = Class::get("GPUIApplication")
        .ok_or_else(|| io::Error::other("GPUI did not register its AppKit application class"))?;
    let class = std::ptr::from_ref(application).cast_mut();
    let (getter, setter) = if cfg!(target_arch = "aarch64") {
        (c"B@:", c"v@:B")
    } else {
        (c"c@:", c"v@:c")
    };
    // SAFETY: These methods are installed before CEF starts and match the ObjC protocol encodings.
    unsafe {
        runtime::class_addMethod(
            class,
            sel!(isHandlingSendEvent),
            std::mem::transmute::<extern "C" fn(&Object, Sel) -> BOOL, Imp>(is_sending),
            getter.as_ptr(),
        );
        runtime::class_addMethod(
            class,
            sel!(setHandlingSendEvent:),
            std::mem::transmute::<extern "C" fn(&Object, Sel, BOOL), Imp>(set_sending),
            setter.as_ptr(),
        );
        runtime::class_addMethod(
            class,
            sel!(sendEvent:),
            std::mem::transmute::<extern "C" fn(&Object, Sel, id), Imp>(send_event),
            c"v@:@".as_ptr(),
        );
        if let Some(protocol) = Protocol::get("CefAppProtocol") {
            runtime::class_addProtocol(class, protocol);
        }
        let _: id = msg_send![application, sharedApplication];
    }
    Ok(())
}

extern "C" fn is_sending(_application: &Object, _selector: Sel) -> BOOL {
    SENDING_EVENT.get()
}

extern "C" fn set_sending(_application: &Object, _selector: Sel, sending: BOOL) {
    SENDING_EVENT.set(sending);
}

extern "C" fn send_event(application: &Object, _selector: Sel, event: id) {
    let prior = SENDING_EVENT.replace(cocoa::base::YES);
    // SAFETY: AppKit passed an NSEvent to the application. GPUIApplication directly extends NSApplication.
    unsafe {
        let _: () = msg_send![super(application, class!(NSApplication)), sendEvent: event];
    }
    SENDING_EVENT.set(prior);
}
