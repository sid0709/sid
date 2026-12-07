//! Where a page's Developer Tools are on Windows: a child window of Sid's window, next to the
//! page's own. The desktop says where (`Engine::place_devtools`); CEF makes the front-end's
//! window there, and it is moved and shown the way the page's is.

use std::{io, ptr};

use cef::{BrowserHost, ImplBrowserHost, WindowInfo};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SetParent, SetWindowPos, ShowWindow,
    },
};

use super::{PageHost, physical_rect};
use crate::{OverlayRect, Viewport};

pub(crate) struct InspectorHost {
    parent: cef::sys::HWND,
    viewport: Viewport,
    /// What the window draws over the page region, which the tools' window leaves open too.
    overlay: Option<OverlayRect>,
}

impl PageHost {
    /// The tools' place at `viewport`: a child window of the page's own parent.
    pub(crate) fn inspector_host(&self, viewport: Viewport) -> io::Result<InspectorHost> {
        Ok(InspectorHost {
            parent: self.parent,
            viewport,
            overlay: self.overlay,
        })
    }
}

impl InspectorHost {
    /// Where CEF makes the front-end: an ordinary browser of Alloy style, whatever style the
    /// page is of.
    pub(crate) fn window_info(&self) -> WindowInfo {
        let mut info = WindowInfo::default().set_as_child(self.parent, &self.viewport.child_rect());
        info.runtime_style = cef::RuntimeStyle::ALLOY;
        info.bounds = physical_rect(self.viewport);
        info
    }

    /// Moves the front-end's window to `viewport`.
    pub(crate) fn place(&mut self, host: Option<&BrowserHost>, viewport: Viewport) {
        if self.viewport == viewport {
            return;
        }
        self.viewport = viewport;
        let Some(host) = host else {
            return;
        };
        let bounds = physical_rect(viewport);
        // SAFETY: CEF owns the child HWND and keeps it live during this UI-thread call.
        unsafe {
            SetWindowPos(
                host.window_handle().0.cast(),
                ptr::null_mut(),
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        if self.overlay.is_some() {
            self.apply_overlay(host);
        }
    }

    /// Leaves open the rectangle the window draws over the page region, if it reaches here.
    pub(crate) fn set_overlay(&mut self, host: Option<&BrowserHost>, overlay: Option<OverlayRect>) {
        if self.overlay != overlay {
            self.overlay = overlay;
            if let Some(host) = host {
                self.apply_overlay(host);
            }
        }
    }

    /// The window's region without the rectangle that is drawn over it, as the page's has.
    fn apply_overlay(&self, host: &BrowserHost) {
        use windows_sys::Win32::Graphics::Gdi::{
            CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_DIFF, SetWindowRgn,
        };
        let window = host.window_handle().0.cast();
        // SAFETY: CEF provides a live HWND on the UI thread. SetWindowRgn takes ownership of the
        // destination region on success and leaves ownership with us on failure.
        unsafe {
            let Some(rect) = self.overlay else {
                SetWindowRgn(window, ptr::null_mut(), 1);
                return;
            };
            let bounds = physical_rect(self.viewport);
            let scale = |value| (value as f32 * self.viewport.scale).round() as i32;
            let left = scale(rect.x - self.viewport.x);
            let top = scale(rect.y - self.viewport.y);
            let diameter = scale(rect.radius * 2);
            let cutout = CreateRoundRectRgn(
                left,
                top,
                left + scale(rect.width),
                top + scale(rect.height),
                diameter,
                diameter,
            );
            let region = CreateRectRgn(0, 0, bounds.width, bounds.height);
            if !region.is_null()
                && (cutout.is_null()
                    || CombineRgn(region, region, cutout, RGN_DIFF) == 0
                    || SetWindowRgn(window, region, 1) == 0)
            {
                DeleteObject(region);
            }
            if !cutout.is_null() {
                DeleteObject(cutout);
            }
        }
    }

    pub(crate) fn set_visible(&self, host: Option<&BrowserHost>, visible: bool) {
        if let Some(host) = host {
            // SAFETY: CEF supplies its live child window on the UI thread.
            unsafe {
                ShowWindow(
                    host.window_handle().0.cast(),
                    if visible { SW_SHOWNA } else { SW_HIDE },
                );
            }
        }
    }

    /// Lets the front-end's window go from Sid's before its browser closes: windowed CEF can send
    /// the close notification to the top-level owner of a browser it closes.
    pub(crate) fn detach_for_close(&self, host: &BrowserHost) {
        let child: HWND = host.window_handle().0.cast();
        if !child.is_null() {
            // SAFETY: CEF owns this child HWND on the browser UI thread.
            unsafe {
                SetParent(child, ptr::null_mut());
            }
        }
    }
}
