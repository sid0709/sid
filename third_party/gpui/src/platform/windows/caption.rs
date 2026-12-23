//! Sid: the system's own minimize, maximize and close buttons in a window whose title bar the app
//! draws itself (`TitlebarOptions::appears_transparent`), and the moving of such a window.
//!
//! The frame is extended into the top of the client area, so that DWM goes on drawing the buttons
//! there, under GPUI's picture: the renderer leaves their rectangle clear, and DWM answers the hit
//! test over them, so they light up and offer the snap layouts as in any window. See SID-PATCH.md
//! in the crate's folder.

use ::util::ResultExt;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{
            DWMWA_CAPTION_BUTTON_BOUNDS, DwmDefWindowProc, DwmExtendFrameIntoClientArea,
            DwmGetWindowAttribute,
        },
        Gdi::ClientToScreen,
    },
    UI::{
        Controls::MARGINS,
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::ReleaseCapture,
        WindowsAndMessaging::{
            GetWindowRect, HTCAPTION, IsZoomed, PostMessageW, SC_MOVE, SW_MAXIMIZE, SW_RESTORE,
            ShowWindowAsync, USER_DEFAULT_SCREEN_DPI, WM_SYSCOMMAND,
        },
    },
};

/// How far down the frame reaches into the client area, in 96 dpi pixels: further than the buttons
/// are tall, since it shows only where the picture over it is clear.
const FRAME_HEIGHT: u32 = 48;

/// Extends the frame into the client area. Called when the window is made and activated, and when
/// its scale changes.
pub(crate) fn extend_frame(hwnd: HWND) {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let margins = MARGINS {
        cxLeftWidth: 0,
        cxRightWidth: 0,
        cyTopHeight: (FRAME_HEIGHT * dpi / USER_DEFAULT_SCREEN_DPI) as i32,
        cyBottomHeight: 0,
    };
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) }.log_err();
}

/// What DWM makes of a message over its buttons: their hit test, and the pointer leaving them.
pub(crate) fn dwm_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<isize> {
    let mut result = LRESULT(0);
    let handled = unsafe { DwmDefWindowProc(hwnd, msg, wparam, lparam, &mut result) };
    handled.as_bool().then_some(result.0)
}

/// Where the buttons are, in the client area's own pixels.
pub(crate) fn buttons_rect(hwnd: HWND) -> Option<RECT> {
    let mut bounds = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_BUTTON_BOUNDS,
            &mut bounds as *mut RECT as *mut _,
            size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    // DWM measures from the window's corner, which lies outside the client area's.
    let mut window = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut window) }.ok()?;
    let mut origin = POINT::default();
    if !unsafe { ClientToScreen(hwnd, &mut origin) }.as_bool() {
        return None;
    }
    let (x, y) = (origin.x - window.left, origin.y - window.top);
    let rect = RECT {
        left: bounds.left - x,
        top: (bounds.top - y).max(0),
        right: bounds.right - x,
        bottom: bounds.bottom - y,
    };
    (rect.left < rect.right && rect.top < rect.bottom).then_some(rect)
}

/// Starts the system's move loop for the button that is down, as a press on a title bar does, with
/// the snapping that goes with it. Posted, so that it begins once the press has been handled.
pub(crate) fn start_move(hwnd: HWND) {
    unsafe {
        ReleaseCapture().log_err();
        PostMessageW(
            Some(hwnd),
            WM_SYSCOMMAND,
            WPARAM((SC_MOVE | HTCAPTION) as usize),
            LPARAM(0),
        )
        .log_err();
    }
}

/// Maximizes the window, or restores it, as pressing a title bar twice does.
pub(crate) fn toggle_maximized(hwnd: HWND) {
    let show = if unsafe { IsZoomed(hwnd) }.as_bool() {
        SW_RESTORE
    } else {
        SW_MAXIMIZE
    };
    unsafe { ShowWindowAsync(hwnd, show) }.ok().log_err();
}
