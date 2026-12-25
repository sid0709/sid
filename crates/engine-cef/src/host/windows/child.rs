//! A page of its own in a child window of Sid's window, over the pages in it: an extension's popup
//! and its side panel, much as Developer Tools are docked. On macOS such a page is a window over
//! Sid's (`host/macos/chrome.rs`). Chrome style only, which is what runs extensions.

use std::{cell::Cell, io};

use cef::*;
use platform_windows::region::{self, Curve, Edges, Rounded};
use raw_window_handle::{RawWindowHandle, WindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_LBUTTON},
        WindowsAndMessaging::{
            GA_ROOTOWNER, GW_CHILD, GetAncestor, GetClientRect, GetCursorPos, GetForegroundWindow,
            GetWindow, HWND_TOP, IsChild, IsWindow, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetParent, SetWindowPos, ShowWindow,
            WS_VISIBLE, WindowFromPoint,
        },
    },
};

/// Where a page stands in Sid's window, in logical pixels from its top left.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// The corners of a page, and how round they are in logical pixels.
#[derive(Clone, Copy)]
pub(crate) enum Corners {
    /// Of a page that is a card of its own.
    All(f64),
    /// The lower two, of a page at the foot of a card that Sid draws.
    Lower(f64),
}

pub(crate) struct ChildPage {
    browser: Browser,
    parent: HWND,
    /// The form the window was shown in last, in the pixels of Sid's window; none while it is out
    /// of sight.
    shown: Cell<Option<Rounded>>,
}

impl ChildPage {
    /// Makes the page at `address`, out of sight, in Sid's window `parent` and the storage of
    /// `context`.
    pub(crate) fn create(
        parent: WindowHandle<'_>,
        client: &mut Client,
        address: &str,
        context: &mut RequestContext,
    ) -> io::Result<Self> {
        let RawWindowHandle::Win32(parent) = parent.as_raw() else {
            return Err(io::Error::other("CEF requires a Win32 window"));
        };
        let parent = parent.hwnd.get() as HWND;
        let one = cef::Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let mut info = WindowInfo::default().set_as_child(cef::sys::HWND(parent.cast()), &one);
        info.runtime_style = RuntimeStyle::CHROME;
        info.style &= !WS_VISIBLE;
        let settings = BrowserSettings {
            background_color: 0xff_ff_ff_ff,
            ..Default::default()
        };
        let browser = browser_host_create_browser_sync(
            Some(&info),
            Some(client),
            Some(&CefString::from(address)),
            Some(&settings),
            None,
            Some(context),
        )
        .ok_or_else(|| io::Error::other("Chromium could not make the extension's page."))?;
        let page = Self {
            browser,
            parent,
            shown: Cell::new(None),
        };
        page.hide();
        Ok(page)
    }

    pub(crate) fn browser(&self) -> &Browser {
        &self.browser
    }

    fn window(&self) -> Option<HWND> {
        let window: HWND = self.browser.host()?.window_handle().0.cast();
        // SAFETY: the call takes any handle.
        (!window.is_null() && unsafe { IsWindow(window) } != 0).then_some(window)
    }

    /// Whether the page is gone: closed by its own script, or its window.
    pub(crate) fn gone(&self) -> bool {
        self.browser.is_valid() == 0 || self.window().is_none()
    }

    fn scale(&self) -> f64 {
        // SAFETY: the call takes any handle.
        let dpi = unsafe { GetDpiForWindow(self.parent) };
        if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
    }

    /// The size of Sid's window, in logical pixels.
    pub(crate) fn room(&self) -> (f64, f64) {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: the call writes the RECT it is given.
        unsafe { GetClientRect(self.parent, &mut rect) };
        let scale = self.scale();
        (
            f64::from(rect.right) / scale,
            f64::from(rect.bottom) / scale,
        )
    }

    /// The edges of a page at `place`, in the pixels of Sid's window.
    pub(crate) fn edges(&self, place: Place) -> Edges {
        let scale = self.scale();
        let pixels = |value: f64| (value * scale).round() as i32;
        let (left, top) = (pixels(place.x), pixels(place.y));
        let (width, height) = (pixels(place.width).max(1), pixels(place.height).max(1));
        [left, top, left + width, top + height]
    }

    /// The form the page is seen in, in the pixels of Sid's window; none while it is out of sight.
    pub(crate) fn form(&self) -> Option<Rounded> {
        self.shown.get()
    }

    /// Shows the page with its edges at `edges`, over the window's other pages. Asked each turn, it
    /// does nothing more while the page stands there and is on top.
    pub(crate) fn show_at(&self, edges: Edges, corners: Corners) {
        let Some(window) = self.window() else {
            return;
        };
        let [left, top, right, bottom] = edges;
        // At the foot of a card, the card's other corners are above the window, and its blended
        // pixels are Sid's.
        let (radius, above, curve) = match corners {
            Corners::All(radius) => (radius, 0.0, Curve::Middle),
            Corners::Lower(radius) => (radius, radius * 2.0, Curve::Within),
        };
        let above = (above * self.scale()).ceil() as i32;
        let form = Rounded {
            edges: [left, top - above, right, bottom],
            radius: (radius * self.scale()) as f32,
        };
        // SAFETY: the window is live, seen above.
        unsafe {
            if self.shown.get() == Some(form) {
                if GetWindow(self.parent, GW_CHILD) != window {
                    let as_it_is = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                    SetWindowPos(window, HWND_TOP, 0, 0, 0, 0, as_it_is);
                }
                return;
            }
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let (width, height) = (right - left, bottom - top);
            SetWindowPos(window, HWND_TOP, left, top, width, height, flags);
        }
        // Without its shape the window has square corners, and all else is as it should be.
        let _ = region::shape(window as isize, (left, top), form, curve, &[]);
        self.shown.set(Some(form));
    }

    /// Gives the page its size at `edges` while it is out of sight, so that it lays out there.
    pub(crate) fn stand_at(&self, [left, top, right, bottom]: Edges) {
        let Some(window) = self.window() else {
            return;
        };
        let (width, height) = (right - left, bottom - top);
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        // SAFETY: a live window.
        unsafe {
            SetWindowPos(
                window,
                std::ptr::null_mut(),
                left,
                top,
                width,
                height,
                flags,
            )
        };
    }

    pub(crate) fn hide(&self) {
        self.shown.set(None);
        if let Some(window) = self.window() {
            self.give_back_keyboard();
            // SAFETY: a live window.
            unsafe { ShowWindow(window, SW_HIDE) };
        }
    }

    /// Whether the keyboard is in this page.
    pub(crate) fn has_keyboard(&self) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        // SAFETY: both calls take any handle.
        unsafe {
            let focus = GetFocus();
            !focus.is_null() && (focus == window || IsChild(window, focus) != 0)
        }
    }

    /// Whether the keyboard is in a window that hangs from Sid's: a dialog or a bubble that
    /// Chromium made for the page, or a file dialog it opened.
    pub(crate) fn dialog_has_keyboard(&self) -> bool {
        // SAFETY: both calls take any handle.
        unsafe {
            let front = GetForegroundWindow();
            !front.is_null()
                && front != self.parent
                && GetAncestor(front, GA_ROOTOWNER) == self.parent
        }
    }

    /// Whether no window is in front, as for a moment while one gives way to another.
    pub(crate) fn nothing_in_front(&self) -> bool {
        // SAFETY: the call takes nothing.
        unsafe { GetForegroundWindow().is_null() }
    }

    /// Whether Sid's window is the one in front.
    pub(crate) fn sid_in_front(&self) -> bool {
        // SAFETY: the call takes nothing.
        unsafe { GetForegroundWindow() == self.parent }
    }

    /// Whether the pointer is over Sid's window, or something in it, and not over this page.
    pub(crate) fn pointer_outside(&self) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        let mut at = POINT { x: 0, y: 0 };
        // SAFETY: GetCursorPos writes the point it is given; the rest take any handle.
        unsafe {
            if GetCursorPos(&mut at) == 0 {
                return false;
            }
            let hit = WindowFromPoint(at);
            let sids = hit == self.parent || IsChild(self.parent, hit) != 0;
            sids && hit != window && IsChild(window, hit) == 0
        }
    }

    /// Gives the page the keyboard.
    pub(crate) fn focus(&self) {
        if let Some(host) = self.browser.host() {
            host.set_focus(1);
        }
    }

    /// Gives the keyboard back to Sid's window where this page has it, or where it was left with
    /// no window while Sid's is in front (a page that closed itself).
    fn give_back_keyboard(&self) {
        // SAFETY: all calls take any handle, and this is Sid's window's own thread.
        unsafe {
            let left = GetFocus().is_null() && GetForegroundWindow() == self.parent;
            if left || self.has_keyboard() {
                SetFocus(self.parent);
            }
        }
    }

    /// Closes the page. Its window is taken out of Sid's first: CEF may ask the top-level window
    /// of what it closes to close, which would be Sid's.
    pub(crate) fn close(&self) {
        self.give_back_keyboard();
        let Some(host) = self.browser.host() else {
            return;
        };
        if let Some(window) = self.window() {
            // SAFETY: CEF owns this window on this thread.
            unsafe {
                ShowWindow(window, SW_HIDE);
                SetParent(window, std::ptr::null_mut());
            }
        }
        host.close_browser(1);
    }
}

/// Whether the left button is held, as far as this thread has heard: a press on Sid's window moves
/// the keyboard before the click is made.
pub(crate) fn pointer_down() -> bool {
    // SAFETY: the call takes a key code.
    unsafe { GetKeyState(i32::from(VK_LBUTTON)) < 0 }
}
