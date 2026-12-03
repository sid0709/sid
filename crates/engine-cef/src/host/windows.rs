use std::io;

use cef::{BrowserHost, ImplBrowserHost, WindowInfo};
use raw_window_handle::{RawWindowHandle, WindowHandle};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow,
};

use super::{OverlayRect, Viewport};

pub(crate) struct PageHost {
    parent: cef::sys::HWND,
    viewport: Viewport,
    overlay: Option<OverlayRect>,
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
        })
    }

    pub(crate) fn window_info(&self) -> WindowInfo {
        let mut info = WindowInfo::default().set_as_child(self.parent, &self.viewport.child_rect());
        info.runtime_style = cef::RuntimeStyle::ALLOY;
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
        if self.overlay.is_some() {
            self.apply_overlay(host);
        }
    }
    pub(crate) fn set_overlay(&mut self, host: &BrowserHost, overlay: Option<OverlayRect>) {
        if self.overlay != overlay {
            self.overlay = overlay;
            self.apply_overlay(host);
        }
    }

    fn apply_overlay(&self, host: &BrowserHost) {
        use windows_sys::Win32::Graphics::Gdi::{
            CombineRgn, CreateRectRgn, DeleteObject, RGN_DIFF, SetWindowRgn,
        };
        let window = host.window_handle().0.cast();
        // SAFETY: CEF provides a live HWND on the UI thread. SetWindowRgn takes ownership
        // of the destination region on success and leaves ownership with us on failure.
        unsafe {
            let Some(rect) = self.overlay else {
                SetWindowRgn(window, std::ptr::null_mut(), 1);
                return;
            };
            let bounds = physical_rect(self.viewport);
            let scale = |value| (value as f32 * self.viewport.scale).round() as i32;
            let left = scale(rect.x - self.viewport.x);
            let top = scale(rect.y - self.viewport.y);
            let drop = CreateRectRgn(
                left,
                top,
                left + scale(rect.width),
                top + scale(rect.height),
            );
            let region = CreateRectRgn(0, 0, bounds.width, bounds.height);
            if !region.is_null() {
                if drop.is_null()
                    || CombineRgn(region, region, drop, RGN_DIFF) == 0
                    || SetWindowRgn(window, region, 1) == 0
                {
                    DeleteObject(region);
                }
            }
            if !drop.is_null() {
                DeleteObject(drop);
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
