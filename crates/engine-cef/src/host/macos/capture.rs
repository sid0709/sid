use std::{cell::RefCell, collections::HashMap, io, sync::OnceLock};

use cocoa::{
    base::{BOOL, YES, id, nil},
    foundation::NSString,
};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    rc::{StrongPtr, WeakPtr},
    runtime::{Class, Object, Sel},
    sel, sel_impl,
};

const SHARING_NONE: usize = 0;

#[derive(Default)]
struct Capture {
    excluded: bool,
    observer: Option<StrongPtr>,
    previous: HashMap<id, (WeakPtr, usize)>,
}

thread_local! { static CAPTURE: RefCell<Capture> = RefCell::default(); }

/// Updates every AppKit window in this process, including Chromium windows and native panels.
pub fn set_window_capture_excluded(exclude: bool) -> io::Result<()> {
    // SAFETY: NSThread can be queried from any thread. AppKit is used only on the main thread.
    let main_thread: BOOL = unsafe { msg_send![class!(NSThread), isMainThread] };
    if main_thread != YES {
        return Err(io::Error::other(
            "Window capture settings require the AppKit thread.",
        ));
    }

    CAPTURE.with(|capture| {
        let mut capture = capture.borrow_mut();
        if exclude {
            // SAFETY: AppKit owns the application and this call is on its main thread.
            let application = unsafe { msg_send![class!(NSApplication), sharedApplication] };
            if capture.observer.is_none() {
                capture.observer = Some(observe_updates(application));
            }
            capture.excluded = true;
            capture.exclude_windows(application);
        } else {
            capture.excluded = false;
            capture.restore_windows();
        }
    });
    Ok(())
}

impl Capture {
    fn exclude_windows(&mut self, application: id) {
        self.previous
            .retain(|_, (window, _)| !window.load().is_null());
        // SAFETY: This runs on the AppKit thread. The array keeps each NSWindow alive during the scan.
        unsafe {
            let windows = StrongPtr::retain(msg_send![application, windows]);
            let count: usize = msg_send![*windows, count];
            for index in 0..count {
                let window: id = msg_send![*windows, objectAtIndex: index];
                let sharing: usize = msg_send![window, sharingType];
                if sharing != SHARING_NONE {
                    self.previous
                        .entry(window)
                        .or_insert_with(|| (WeakPtr::new(window), sharing));
                    let _: () = msg_send![window, setSharingType: SHARING_NONE];
                }
            }
        }
    }

    fn restore_windows(&mut self) {
        for (_, (window, previous)) in self.previous.drain() {
            let window = window.load();
            if !window.is_null() {
                // SAFETY: The window is retained for these calls on the AppKit thread.
                unsafe {
                    let sharing: usize = msg_send![*window, sharingType];
                    if sharing == SHARING_NONE {
                        let _: () = msg_send![*window, setSharingType: previous];
                    }
                }
            }
        }
    }
}

fn observe_updates(application: id) -> StrongPtr {
    static OBSERVER: OnceLock<&'static Class> = OnceLock::new();
    let observer_class = *OBSERVER.get_or_init(|| {
        let mut class = ClassDecl::new("SidWindowCaptureObserver", class!(NSObject))
            .expect("register the SID window capture observer");
        // SAFETY: The callback has the notification center's selector signature.
        unsafe {
            class.add_method(
                sel!(applicationDidUpdate:),
                did_update as extern "C" fn(&Object, Sel, id),
            );
        }
        class.register()
    });
    // SAFETY: Registration is on the AppKit thread. The observer is retained in Capture.
    unsafe {
        let observer = StrongPtr::new(msg_send![observer_class, new]);
        let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
        let name =
            StrongPtr::new(NSString::alloc(nil).init_str("NSApplicationDidUpdateNotification"));
        let _: () = msg_send![center, addObserver: *observer selector: sel!(applicationDidUpdate:)
            name: *name object: application];
        observer
    }
}

extern "C" fn did_update(_: &Object, _: Sel, notification: id) {
    let _ = CAPTURE.try_with(|capture| {
        // A native call can post another notification while the current update is in progress.
        if let Ok(mut capture) = capture.try_borrow_mut()
            && capture.excluded
        {
            // SAFETY: The observer receives this notification only from the registered NSApplication.
            let application = unsafe { msg_send![notification, object] };
            capture.exclude_windows(application);
        }
    });
}
