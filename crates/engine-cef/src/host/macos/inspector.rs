//! The AppKit view a page's Developer Tools live in. The desktop lays the window out (the page,
//! a divider, the tools) and says where the tools go; this keeps a view of its own there, next to
//! the page's own view in Sid's window, and the front-end's browser is made inside it.

use std::io;

use cef::{BrowserHost, WindowInfo};
use cocoa::base::{NO, YES, id};
use objc::{msg_send, sel, sel_impl};

use super::{PageHost, detach_view, frame, overlay};
use crate::{OverlayRect, Viewport};

pub(crate) struct InspectorHost {
    container: id,
    viewport: Viewport,
    /// What the window draws over the page region, which the tools' view leaves open too.
    overlay: Option<OverlayRect>,
}

impl PageHost {
    /// A view for the tools at `viewport`, beside the page's, in the same window.
    pub(crate) fn inspector_host(&self, viewport: Viewport) -> io::Result<InspectorHost> {
        // SAFETY: The page's container is a live view of the GPUI window on the UI thread. The new
        // view keeps its own retain, balanced in `Drop`.
        unsafe {
            let parent: id = msg_send![self.container, superview];
            if parent.is_null() {
                return Err(io::Error::other("The page is not in a window"));
            }
            // The page's own kind of view, which leaves a hole where the window draws a menu.
            let container: id = msg_send![overlay::view_class(), alloc];
            let container: id = msg_send![container, initWithFrame: frame(parent, viewport)];
            if container.is_null() {
                return Err(io::Error::other(
                    "AppKit could not create the Developer Tools viewport",
                ));
            }
            let _: () = msg_send![container, setAutoresizingMask: 0usize];
            let _: () = msg_send![container, setWantsLayer: YES];
            let layer: id = msg_send![container, layer];
            let _: () = msg_send![layer, setCornerRadius: 16.0f64];
            let _: () = msg_send![layer, setMasksToBounds: YES];
            let _: () = msg_send![parent, addSubview: container];
            if self.overlay.is_some() {
                overlay::apply(container, viewport, self.overlay, None);
            }
            Ok(InspectorHost {
                container,
                viewport,
                overlay: self.overlay,
            })
        }
    }
}

impl InspectorHost {
    /// Where CEF makes the front-end: a view filling this one.
    pub(crate) fn window_info(&self) -> WindowInfo {
        let mut info =
            WindowInfo::default().set_as_child(self.container.cast(), &self.viewport.child_rect());
        info.runtime_style = cef::RuntimeStyle::ALLOY;
        info
    }

    /// Moves the view to `viewport`. The front-end's view follows it by itself.
    pub(crate) fn place(&mut self, _host: Option<&BrowserHost>, viewport: Viewport) {
        if self.viewport == viewport {
            return;
        }
        self.viewport = viewport;
        // SAFETY: The container and its parent are live views during this UI-thread call.
        unsafe {
            let parent: id = msg_send![self.container, superview];
            if !parent.is_null() {
                let _: () = msg_send![self.container, setFrame: frame(parent, viewport)];
            }
        }
        if self.overlay.is_some() {
            overlay::apply(self.container, self.viewport, self.overlay, None);
        }
    }

    /// Leaves open the rectangle the window draws over the page region, if it reaches here.
    pub(crate) fn set_overlay(
        &mut self,
        _host: Option<&BrowserHost>,
        overlay: Option<OverlayRect>,
    ) {
        if self.overlay != overlay {
            self.overlay = overlay;
            overlay::apply(self.container, self.viewport, self.overlay, None);
        }
    }

    pub(crate) fn set_visible(&self, _host: Option<&BrowserHost>, visible: bool) {
        // SAFETY: This is the retained AppKit container, used on the UI thread.
        unsafe {
            let _: () = msg_send![self.container, setHidden: if visible { NO } else { YES }];
        }
    }

    /// Takes the front-end's view out of the window before its browser closes.
    pub(crate) fn detach_for_close(&self, host: &BrowserHost) {
        detach_view(host);
    }
}

impl Drop for InspectorHost {
    fn drop(&mut self) {
        // SAFETY: The container has one retain from allocation, balanced here on the UI thread.
        unsafe {
            let _: () = msg_send![self.container, removeFromSuperview];
            let _: () = msg_send![self.container, release];
        }
    }
}
