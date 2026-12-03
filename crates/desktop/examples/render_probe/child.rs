#![allow(unexpected_cfgs)]

//! Native child-view probe.
//!
//! GPUI 0.2.2 implements `raw_window_handle::HasWindowHandle` for `Window`.
//! On macOS that handle is the GPUI `NSView`. This module parents a plain
//! `NSView` to it. It is not a Chromium view. It answers one question: can a
//! native child stack inside the GPUI window, and does GPUI content paint
//! above it?
//!
//! There is no `platform_view` or `NativeView` type in the published 0.2.2
//! crate. Those APIs exist only on later Zed main, and `NativeView` is macOS
//! only there.

use gpui::{Bounds, Pixels, Window};

#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)]
pub enum ChildSync {
    Hidden,
    Placed { width: f64, height: f64 },
    Unsupported,
    Failed(&'static str),
}

pub struct ChildHost {
    view: Option<usize>,
}

impl ChildHost {
    pub fn new() -> Self {
        Self { view: None }
    }

    pub fn sync(
        &mut self,
        window: &Window,
        content: Bounds<Pixels>,
        visible: bool,
    ) -> ChildSync {
        sync_view(self, window, content, visible)
    }
}

impl Drop for ChildHost {
    fn drop(&mut self) {
        detach(self.view.take());
    }
}

#[cfg(target_os = "macos")]
fn sync_view(
    host: &mut ChildHost,
    window: &Window,
    content: Bounds<Pixels>,
    visible: bool,
) -> ChildSync {
    use cocoa::base::{id, NO, YES};
    use cocoa::foundation::{NSPoint, NSRect, NSSize};
    #[allow(unused_imports)]
    use objc::{class, msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // `Window::window_handle` is GPUI's own handle. The raw AppKit view is the
    // `raw_window_handle` trait method of the same name.
    let handle = match HasWindowHandle::window_handle(window) {
        Ok(handle) => handle,
        Err(_) => return ChildSync::Failed("GPUI did not return a raw window handle"),
    };
    let parent = match handle.as_raw() {
        RawWindowHandle::AppKit(appkit) => appkit.ns_view.as_ptr() as id,
        _ => return ChildSync::Failed("window handle was not AppKit"),
    };
    if parent.is_null() {
        return ChildSync::Failed("NSView pointer was null");
    }

    if host.view.is_none() {
        let view: id = unsafe { msg_send![class!(NSView), alloc] };
        let view: id = unsafe { msg_send![view, init] };
        if view.is_null() {
            return ChildSync::Failed("NSView init returned null");
        }
        let _: () = unsafe { msg_send![view, setWantsLayer: YES] };
        let color: id = unsafe {
            msg_send![class!(NSColor), colorWithCalibratedRed: 0.20f64 green: 0.55f64 blue: 0.95f64 alpha: 0.72f64]
        };
        let layer: id = unsafe { msg_send![view, layer] };
        let cg_color: id = unsafe { msg_send![color, CGColor] };
        if !layer.is_null() && !cg_color.is_null() {
            let _: () = unsafe { msg_send![layer, setBackgroundColor: cg_color] };
        }
        let _: () = unsafe { msg_send![parent, addSubview: view] };
        // `addSubview:` retains the view, so balance the `alloc`.
        let _: () = unsafe { msg_send![view, release] };
        host.view = Some(view as usize);
    }

    let Some(view) = host.view else {
        return ChildSync::Failed("child view was not stored");
    };
    let view = view as id;
    let _: () = unsafe { msg_send![view, setHidden: if visible { NO } else { YES }] };
    if !visible {
        return ChildSync::Hidden;
    }

    let parent_bounds: NSRect = unsafe { msg_send![parent, bounds] };
    let height = content.size.height.to_f64().clamp(0.0, 120.0);
    let width = content.size.width.to_f64().max(0.0);
    let frame = NSRect::new(
        NSPoint::new(
            content.origin.x.to_f64(),
            parent_bounds.size.height - content.origin.y.to_f64() - height,
        ),
        NSSize::new(width, height),
    );
    let _: () = unsafe { msg_send![view, setFrame: frame] };
    ChildSync::Placed { width, height }
}

#[cfg(not(target_os = "macos"))]
fn sync_view(
    _host: &mut ChildHost,
    _window: &Window,
    _content: Bounds<Pixels>,
    visible: bool,
) -> ChildSync {
    if visible {
        ChildSync::Unsupported
    } else {
        ChildSync::Hidden
    }
}

#[cfg(target_os = "macos")]
fn detach(view: Option<usize>) {
    use cocoa::base::id;
    #[allow(unused_imports)]
    use objc::{msg_send, sel, sel_impl};
    if let Some(view) = view {
        let view = view as id;
        let _: () = unsafe { msg_send![view, removeFromSuperview] };
    }
}

#[cfg(not(target_os = "macos"))]
fn detach(_view: Option<usize>) {}
