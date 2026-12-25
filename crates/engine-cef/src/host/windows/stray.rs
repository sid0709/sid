//! The window of a browser Chromium made on its own (`extensions/strays.rs`), as Windows sees it.
//!
//! Chromium shows such a window, in front and with the keyboard, before CEF can say which window the
//! browser is in, and `chrome.tabs.create` shows it even before it makes the tab CEF tells Sid of. So
//! Sid looks for the window itself as it hears of the browser (`hide_new`), and again a moment later,
//! when CEF knows it. A hidden window is cloaked: the system goes on composing it and nobody sees it,
//! nor the windows it owns (the "added" card Chromium shows after an install). The keyboard goes back
//! to the window that had it.

use std::{cell::RefCell, mem::size_of, ptr};

use cef::{BrowserHost, ImplBrowserHost};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM},
        Graphics::Dwm::{
            DWM_CLOAKED_APP, DWMWA_CLOAK, DWMWA_CLOAKED, DwmGetWindowAttribute,
            DwmSetWindowAttribute,
        },
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
            WindowsAndMessaging::{
                EnumThreadWindows, GA_ROOT, GA_ROOTOWNER, GW_HWNDNEXT, GW_OWNER, GWL_STYLE,
                GetAncestor, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongW,
                GetWindowThreadProcessId, IsWindow, IsWindowVisible, SetForegroundWindow,
                WS_CAPTION,
            },
        },
    },
    core::BOOL,
};

/// What the name of every window class of Chromium's begins with (`ui/gfx/win/window_impl.cc`).
const CHROMIUM_CLASS: &str = "Chrome_WidgetWin_";

thread_local! {
    /// The windows `hide_new` hid, until it is known which are a stray's.
    static HIDDEN: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

/// The window a browser of Chromium's own is in. None while CEF knows of none.
fn window_of(host: &BrowserHost) -> Option<HWND> {
    let window: HWND = host.window_handle().0.cast();
    is_browser_window(window).then_some(window)
}

/// Whether `window` is one a browser of Chromium's own stands in: a window of Sid's thread with a title
/// bar, that no other owns. Sid's pages are child windows of Sid's, and what hangs from Sid's window has
/// it for its owner. Other programs built on Chromium name their windows as it does, and one of them may
/// be in front.
fn is_browser_window(window: HWND) -> bool {
    if window.is_null() {
        return false;
    }
    let mut name = [0_u16; 32];
    // SAFETY: the calls take any handle; the name is written within the buffer it is given.
    unsafe {
        let length = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&name[..length]).starts_with(CHROMIUM_CLASS)
            && GetWindowThreadProcessId(window, ptr::null_mut()) == GetCurrentThreadId()
            && GetAncestor(window, GA_ROOT) == window
            && GetWindow(window, GW_OWNER).is_null()
            && GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION
    }
}

fn cloak(window: HWND, hidden: bool) {
    let hidden = BOOL::from(hidden);
    // SAFETY: the call takes any handle, and reads the BOOL it is given.
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_CLOAK as u32,
            (&raw const hidden).cast(),
            size_of::<BOOL>() as u32,
        );
    }
}

fn is_cloaked(window: HWND) -> bool {
    let mut state = 0_u32;
    // SAFETY: the call takes any handle, and writes the number it is given.
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            (&raw mut state).cast(),
            size_of::<u32>() as u32,
        );
    }
    state & DWM_CLOAKED_APP != 0
}

/// Hides the stray's window and what it owns, or shows it again, in front. False when CEF knows of no
/// window of the browser's yet.
pub(crate) fn set_visible(host: &BrowserHost, visible: bool) -> bool {
    let Some(window) = window_of(host) else {
        return false;
    };
    if !visible {
        cloak(window, true);
    } else if is_cloaked(window) {
        cloak(window, false);
        // SAFETY: a live window. The keyboard went back to Sid's window while this one was hidden, and
        // brought that window over it.
        unsafe { SetForegroundWindow(window) };
    }
    true
}

/// Hides the window Chromium has just made for a browser CEF knows no window of yet: it is in front
/// already, or has not been shown.
pub(crate) fn hide_new() {
    unsafe extern "system" fn unshown(window: HWND, _: LPARAM) -> BOOL {
        // SAFETY: the call takes any handle.
        if unsafe { IsWindowVisible(window) } == 0 && is_browser_window(window) {
            hide(window);
        }
        1
    }
    fn hide(window: HWND) {
        if !is_cloaked(window) {
            cloak(window, true);
            HIDDEN.with_borrow_mut(|hidden| hidden.push(window));
        }
    }
    // SAFETY: the calls take nothing, or a function of this thread that lasts.
    unsafe {
        let front = GetForegroundWindow();
        if is_browser_window(front) {
            hide(front);
        }
        EnumThreadWindows(GetCurrentThreadId(), Some(unshown), 0);
    }
}

/// Once CEF knows the windows of the strays, what `hide_new` hid that is none of theirs is seen again.
pub(crate) fn settle(strays: &[BrowserHost]) {
    if HIDDEN.with_borrow(Vec::is_empty) {
        return;
    }
    let Some(strays) = strays.iter().map(window_of).collect::<Option<Vec<HWND>>>() else {
        return;
    };
    for window in HIDDEN.with_borrow_mut(std::mem::take) {
        if !strays.contains(&window) {
            cloak(window, false);
        }
    }
}

/// The stray of `host` is about to be closed: its window stays hidden until it is gone.
pub(crate) fn forget(host: &BrowserHost) {
    if let Some(window) = window_of(host) {
        HIDDEN.with_borrow_mut(|hidden| hidden.retain(|other| *other != window));
    }
}

/// Where the keyboard was before Chromium showed a stray's window.
pub(crate) struct KeyWindow {
    window: HWND,
    /// The window in it that had the keyboard, a page's for one; null where that is not known.
    focus: HWND,
}

impl KeyWindow {
    /// The window of Sid's that has the keyboard, or that had it until Chromium showed its own: the
    /// next one of Sid's behind that.
    pub(crate) fn current() -> Option<Self> {
        // SAFETY: the calls take nothing, or any handle.
        unsafe {
            let mut focus = GetFocus();
            let mut window = GetAncestor(focus, GA_ROOT);
            if is_browser_window(window) {
                focus = ptr::null_mut();
                let thread = GetCurrentThreadId();
                while !window.is_null() {
                    window = GetWindow(window, GW_HWNDNEXT);
                    if GetWindowThreadProcessId(window, ptr::null_mut()) == thread
                        && IsWindowVisible(window) != 0
                        && GetWindow(window, GW_OWNER).is_null()
                        && !is_browser_window(window)
                    {
                        break;
                    }
                }
            }
            (!window.is_null()).then_some(Self { window, focus })
        }
    }

    /// Gives the keyboard back to this window when the stray of `host`, or a window it owns, has taken
    /// it.
    pub(crate) fn give_back_from(&self, host: &BrowserHost) {
        let Some(stray) = window_of(host) else {
            return;
        };
        // SAFETY: the calls take any handle, and these are windows of this thread.
        unsafe {
            if GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) != stray
                || IsWindow(self.window) == 0
            {
                return;
            }
            SetForegroundWindow(self.window);
            if IsWindow(self.focus) != 0 {
                SetFocus(self.focus);
            }
        }
    }
}
