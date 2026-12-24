pub(crate) mod child;
mod inspector;

use std::{io, ptr};

use cef::{BrowserHost, ImplBrowserHost, WindowInfo};
use raw_window_handle::{RawWindowHandle, WindowHandle};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::{GetFocus, SetFocus},
        WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongW, IsChild, SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER,
            SetParent, SetWindowPos, ShowWindow, WS_VISIBLE,
        },
    },
};

use super::{OverlayRect, Viewport};

pub(crate) use inspector::InspectorHost;

pub(crate) struct PageHost {
    parent: cef::sys::HWND,
    viewport: Viewport,
    /// Whether the page's window has been put at `viewport`. The bounds it is made with do not do
    /// that: CEF reads a Chrome-style page's in units of its own, and the page came up too large,
    /// over the toolbar, until the window was next resized.
    placed: bool,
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
            placed: false,
            overlay: None,
            card: None,
        })
    }

    /// Takes a popup's page, which waited hidden in its window (`parked_window_info`), into its
    /// tab's place.
    pub(crate) fn adopt(
        parent: WindowHandle<'_>,
        viewport: Viewport,
        host: &BrowserHost,
    ) -> io::Result<Self> {
        let mut page = Self::new(parent, viewport)?;
        let window: HWND = host.window_handle().0.cast();
        if window.is_null() {
            return Err(io::Error::other("The popup's page has no window"));
        }
        // SAFETY: both are live windows of this thread.
        unsafe { SetParent(window, page.parent.0.cast()) };
        page.resize(host, viewport);
        Ok(page)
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

    /// Whether the keyboard is in the page's window, or a window inside it.
    pub(crate) fn has_keyboard(&self, host: &BrowserHost) -> bool {
        let page: HWND = host.window_handle().0.cast();
        // SAFETY: both calls take any handle.
        unsafe {
            let focus = GetFocus();
            !focus.is_null() && (focus == page || IsChild(page, focus) != 0)
        }
    }

    /// Gives the keyboard back to Sid's window where a page, this one or another in it, has it: a page keeps it until
    /// a program moves it, and what was typed in Sid's address bar went into the page.
    pub(crate) fn release_keyboard(&self) {
        let window: HWND = self.parent.0.cast();
        // SAFETY: both calls take any handle, and this is the window's own thread.
        unsafe {
            if IsChild(window, GetFocus()) != 0 {
                SetFocus(window);
            }
        }
    }

    pub(crate) fn set_visible(&self, host: &BrowserHost, visible: bool) {
        // A page that is hidden keeps no keyboard.
        if !visible && self.has_keyboard(host) {
            self.release_keyboard();
        }
        // SAFETY: CEF supplies its live child window on the UI thread.
        unsafe {
            ShowWindow(
                host.window_handle().0.cast(),
                if visible { SW_SHOWNA } else { SW_HIDE },
            );
        }
    }

    /// Whether the page's window is one that is shown, whatever Sid's own window is. None when it is
    /// gone.
    pub(crate) fn is_visible(&self, host: &BrowserHost) -> Option<bool> {
        let window: HWND = host.window_handle().0.cast();
        // SAFETY: the call takes any handle. A window's style is 0 only when there is no window.
        let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
        (style != 0).then_some(style & WS_VISIBLE != 0)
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
        if self.placed && self.viewport == viewport {
            return;
        }
        self.placed = true;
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

/// The window a popup's page is made in: a child of Sid's window `parent`, hidden until the
/// popup's tab is shown. It has the style of the page that asked for it: a popup of the other style
/// takes CEF down (`client/popup.rs`).
pub(crate) fn parked_window_info(
    parent: RawWindowHandle,
    chrome_opener: bool,
) -> Option<WindowInfo> {
    let RawWindowHandle::Win32(parent) = parent else {
        return None;
    };
    let parent = cef::sys::HWND(parent.hwnd.get() as _);
    let one = cef::Rect {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };
    let mut info = WindowInfo::default().set_as_child(parent, &one);
    info.runtime_style = if chrome_opener {
        cef::RuntimeStyle::CHROME
    } else {
        cef::RuntimeStyle::ALLOY
    };
    info.style &= !WS_VISIBLE;
    Some(info)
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
