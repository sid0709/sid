#![allow(unexpected_cfgs)]

use std::{cell::Cell, io};

use cocoa::base::id;
use objc::{
    runtime::{self, Class, Imp, Object, Sel},
    sel, sel_impl,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Quit {
    Allowed,
    Armed,
    Requested,
}

thread_local! { static QUIT: Cell<Quit> = const { Cell::new(Quit::Allowed) }; }

pub(crate) fn install_quit_handler() -> io::Result<()> {
    let delegate = Class::get("GPUIApplicationDelegate")
        .ok_or_else(|| io::Error::other("GPUI did not register its AppKit application delegate"))?;
    // SAFETY: The callback matches applicationShouldTerminate: on 64-bit AppKit.
    let installed = unsafe {
        runtime::class_addMethod(
            std::ptr::from_ref(delegate).cast_mut(),
            sel!(applicationShouldTerminate:),
            std::mem::transmute::<extern "C" fn(&Object, Sel, id) -> usize, Imp>(should_terminate),
            c"Q@:@".as_ptr(),
        )
    };
    if installed == cocoa::base::NO {
        return Err(io::Error::other(
            "Could not install Sid's AppKit quit handler",
        ));
    }
    Ok(())
}

pub(crate) fn arm_quit() {
    QUIT.set(Quit::Armed);
}

pub(crate) fn allow_quit() {
    QUIT.set(Quit::Allowed);
}

pub(crate) fn quit_requested() -> bool {
    QUIT.get() == Quit::Requested
}

extern "C" fn should_terminate(_delegate: &Object, _: Sel, _application: id) -> usize {
    const TERMINATE_CANCEL: usize = 0;
    const TERMINATE_NOW: usize = 1;
    if QUIT.get() == Quit::Allowed {
        TERMINATE_NOW
    } else {
        // Finish the request from the normal event loop after Chromium releases its browsers.
        QUIT.set(Quit::Requested);
        TERMINATE_CANCEL
    }
}
