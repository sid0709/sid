mod inspector;

use std::{io, ptr};

use cef::{BrowserHost, ImplBrowserHost, WindowInfo};
use raw_window_handle::{RawWindowHandle, WindowHandle};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SetParent, SetWindowPos, ShowWindow,
    },
};

use super::{OverlayRect, Viewport};

pub(crate) use inspector::InspectorHost;

pub(crate) struct PageHost {
    parent: cef::sys::HWND,
    viewport: Viewport,
    overlay: Option<OverlayRect>,
    /// A card of Sid's that stays over the page (`set_card`).
    card: Option<OverlayRect>,
}

impl PageHost {
    pub(crate) fn new(parent: WindowHandle<'_>, viewport: Viewport) -> io::Result<Self> {
        let RawWindowHandle::Win32(parent) = parent.as_raw() else {
            return Err(io::Error::other("CEF requires a Win32 window"));
        };
        Ok(Self {
            parent: cef::sys::HWND(parent.hwnd.get() as _),
            viewport,
            overlay: None,
            card: None,
        })
    }

    /// Popups are kept as pages on macOS only so far: here there is never one to take in.
    pub(crate) fn adopt(
        _parent: WindowHandle<'_>,
        _viewport: Viewport,
        _host: &BrowserHost,
    ) -> io::Result<Self> {
        Err(io::Error::other("Popups are kept as pages on macOS only"))
    }

    pub(crate) fn reparent(
        &mut self,
        host: &BrowserHost,
        parent: WindowHandle<'_>,
    ) -> io::Result<()> {
        let RawWindowHandle::Win32(parent) = parent.as_raw() else {
            return Err(io::Error::other("CEF requires a Win32 window"));
        };
        let parent = cef::sys::HWND(parent.hwnd.get() as _);
        // SAFETY: Both handles are live HWNDs owned by the same UI thread.
        let previous = unsafe { SetParent(host.window_handle().0.cast(), parent.0.cast()) };
        if previous.is_null() {
            return Err(io::Error::last_os_error());
        }
        self.parent = parent;
        Ok(())
    }

    pub(crate) fn window_info(&self) -> WindowInfo {
        let mut info = WindowInfo::default().set_as_child(self.parent, &self.viewport.child_rect());
        // Chrome style, which runs extensions, is hosted by CEF as a Views window that is a
        // child of this HWND (`chrome_child_window.cc`).
        info.runtime_style = crate::runtime_style::cef_style();
        info.bounds = physical_rect(self.viewport);
        info
    }

    pub(crate) fn set_visible(&self, host: &BrowserHost, visible: bool) {
        // SAFETY: CEF supplies its live child window on the UI thread.
        unsafe {
            ShowWindow(
                host.window_handle().0.cast(),
                if visible { SW_SHOWNA } else { SW_HIDE },
            );
        }
    }

    pub(crate) fn detach_for_close(&self, host: &BrowserHost) {
        let child: HWND = host.window_handle().0.cast();
        if !child.is_null() {
            // SAFETY: CEF owns this hidden child HWND on the browser UI thread.
            unsafe {
                SetParent(child, ptr::null_mut());
            }
        }
    }

    pub(crate) fn resize(&mut self, host: &BrowserHost, viewport: Viewport) {
        if self.viewport == viewport {
            return;
        }
        self.viewport = viewport;
        let bounds = physical_rect(viewport);
        // SAFETY: CEF owns the child HWND and keeps it live during this UI-thread call.
        unsafe {
            SetWindowPos(
                host.window_handle().0.cast(),
                std::ptr::null_mut(),
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        if self.overlay.is_some() || self.card.is_some() {
            self.apply_overlay(host);
        }
    }
    pub(crate) fn set_overlay(&mut self, host: &BrowserHost, overlay: Option<OverlayRect>) {
        if self.overlay != overlay {
            self.overlay = overlay;
            self.apply_overlay(host);
        }
    }

    /// A card of Sid's stays over the page at `card`, or no longer does. What is cut out of the
    /// page's window is not the page's to be pressed, so its clicks go to the card.
    pub(crate) fn set_card(&mut self, host: &BrowserHost, card: Option<OverlayRect>) {
        if self.card != card {
            self.card = card;
            self.apply_overlay(host);
        }
    }

    fn apply_overlay(&self, host: &BrowserHost) {
        use windows_sys::Win32::Graphics::Gdi::{
            CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_DIFF, SetWindowRgn,
        };
        let window = host.window_handle().0.cast();
        // SAFETY: CEF provides a live HWND on the UI thread. SetWindowRgn takes ownership
        // of the destination region on success and leaves ownership with us on failure.
        unsafe {
            if self.overlay.is_none() && self.card.is_none() {
                SetWindowRgn(window, std::ptr::null_mut(), 1);
                return;
            }
            let bounds = physical_rect(self.viewport);
            let scale = |value| (value as f32 * self.viewport.scale).round() as i32;
            let region = CreateRectRgn(0, 0, bounds.width, bounds.height);
            if region.is_null() {
                return;
            }
            for rect in [self.overlay, self.card].into_iter().flatten() {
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
                if cutout.is_null() {
                    DeleteObject(region);
                    return;
                }
                let combined = CombineRgn(region, region, cutout, RGN_DIFF);
                DeleteObject(cutout);
                if combined == 0 {
                    DeleteObject(region);
                    return;
                }
            }
            if SetWindowRgn(window, region, 1) == 0 {
                DeleteObject(region);
            }
        }
    }
}

fn physical_rect(viewport: Viewport) -> cef::Rect {
    let scale = |value| (value as f32 * viewport.scale).round() as i32;
    cef::Rect {
        x: scale(viewport.x),
        y: scale(viewport.y),
        width: scale(viewport.width).max(1),
        height: scale(viewport.height).max(1),
    }
}
