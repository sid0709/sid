use std::{cell::RefCell, io, sync::OnceLock};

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

mod tracker;

use tracker::{Handle, Tracker, Window};

#[derive(Default)]
struct Capture {
    excluded: bool,
    observer: Option<StrongPtr>,
    windows: Tracker<id, Weak>,
}

thread_local! { static CAPTURE: RefCell<Capture> = RefCell::default(); }

/// Updates every AppKit window in this process, including Chromium windows and native panels.
///
/// Returns how many windows people can see stay visible to capture although `exclude` asks to hide
/// them: macOS 27 hides a window from capture once, and not again after it was shown (see
/// `tracker`). They are hidden when Sid starts again.
pub fn set_window_capture_excluded(exclude: bool) -> io::Result<usize> {
    // SAFETY: NSThread can be queried from any thread. AppKit is used only on the main thread.
    let main_thread: BOOL = unsafe { msg_send![class!(NSThread), isMainThread] };
    if main_thread != YES {
        return Err(io::Error::other(
            "Window capture settings require the AppKit thread.",
        ));
    }

    Ok(CAPTURE.with(|capture| {
        let mut capture = capture.borrow_mut();
        if exclude {
            // SAFETY: AppKit owns the application and this call is on its main thread.
            let application = unsafe { msg_send![class!(NSApplication), sharedApplication] };
            if capture.observer.is_none() {
                capture.observer = Some(observe_updates(application));
            }
            capture.excluded = true;
            capture.exclude_windows(application)
        } else {
            capture.excluded = false;
            capture.windows.show();
            0
        }
    }))
}

impl Capture {
    /// Hides the windows the application has now. Returns how many of those people can see stay
    /// visible to capture.
    fn exclude_windows(&mut self, application: id) -> usize {
        self.windows.forget_gone();
        let mut kept = 0;
        // SAFETY: This runs on the AppKit thread. The array keeps each NSWindow alive during the scan.
        unsafe {
            let windows = StrongPtr::retain(msg_send![application, windows]);
            let count: usize = msg_send![*windows, count];
            for index in 0..count {
                let window: id = msg_send![*windows, objectAtIndex: index];
                let hidden = self
                    .windows
                    .hide(window, &Live(window), || Weak(WeakPtr::new(window)));
                if !hidden && seen_by_people(window) {
                    kept += 1;
                }
            }
        }
        kept
    }
}

/// Whether a window is on the screen, or can be brought back to it.
fn seen_by_people(window: id) -> bool {
    // SAFETY: The caller holds the window, and this runs on the AppKit thread.
    unsafe {
        let visible: BOOL = msg_send![window, isVisible];
        let minimized: BOOL = msg_send![window, isMiniaturized];
        visible == YES || minimized == YES
    }
}

/// A window the application lists, which is alive while the list is.
struct Live(id);

impl Window for Live {
    fn sharing(&self) -> usize {
        // SAFETY: The window is alive, and this runs on the AppKit thread.
        unsafe { msg_send![self.0, sharingType] }
    }

    fn set_sharing(&self, sharing: usize) {
        // SAFETY: As above.
        let _: () = unsafe { msg_send![self.0, setSharingType: sharing] };
    }
}

/// A way back to a window that does not keep it alive.
struct Weak(WeakPtr);

impl Handle for Weak {
    fn with(&self, with: &mut dyn FnMut(&dyn Window)) -> bool {
        let window = self.0.load();
        if window.is_null() {
            return false;
        }
        with(&Live(*window));
        true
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
