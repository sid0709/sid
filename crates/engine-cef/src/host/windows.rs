use std::io;

use cef::{BrowserHost, ImplBrowserHost, WindowInfo};
use raw_window_handle::{RawWindowHandle, WindowHandle};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow,
};

use super::Viewport;

pub(crate) struct PageHost {
    parent: cef::sys::HWND,
    viewport: Viewport,
}

impl PageHost {
    pub(crate) fn new(parent: WindowHandle<'_>, viewport: Viewport) -> io::Result<Self> {
        let RawWindowHandle::Win32(parent) = parent.as_raw() else {
            return Err(io::Error::other("CEF requires a Win32 window"));
        };
        Ok(Self {
            parent: cef::sys::HWND(parent.hwnd.get() as _),
            viewport,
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
