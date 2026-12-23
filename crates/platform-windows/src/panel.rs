//! Windows of the app's own that stand over its windows, as the menus drawn past a window's edges
//! and the sloth do: where they stand on the screen, what a monitor leaves them, and where the
//! pointer is. Lengths are physical pixels, from the primary monitor's top left corner.

use crate::{Error, Result};

/// A rectangle on the screen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// A monitor, and what it leaves windows: all of it but the taskbar.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub whole: Rect,
    pub work: Rect,
}

fn handle(window: isize) -> Result<isize> {
    if window == 0 {
        Err(Error::invalid("There is no window."))
    } else {
        Ok(window)
    }
}

/// Where the point `x`, `y` of the client area of `window` (an `HWND`) is on the screen, and the
/// monitor that point is on.
pub fn on_screen(window: isize, x: i32, y: i32) -> Result<((i32, i32), Monitor)> {
    imp::on_screen(handle(window)?, x, y)
}

/// The primary monitor.
pub fn primary_monitor() -> Result<Monitor> {
    imp::primary_monitor()
}

/// Where `window` stands.
pub fn frame(window: isize) -> Result<Rect> {
    imp::frame(handle(window)?)
}

/// Puts `window` at `rect`, over the other windows and without giving it the focus, and shows it
/// if `show`.
pub fn place(window: isize, rect: Rect, show: bool) -> Result<()> {
    if rect.width <= 0 || rect.height <= 0 {
        return Err(Error::invalid("A window cannot be empty."));
    }
    imp::place(handle(window)?, rect, show)
}

/// Makes `popup` belong to `owner`: it stays over it, and is hidden when the owner is minimized.
pub fn own(popup: isize, owner: isize) -> Result<()> {
    imp::own(handle(popup)?, handle(owner)?)
}

/// Where the pointer is, and whether the main button is down.
pub fn pointer() -> Result<((i32, i32), bool)> {
    imp::pointer()
}

/// Where the pointer is in the client area of `window`.
pub fn pointer_in(window: isize) -> Result<(i32, i32)> {
    imp::pointer_in(handle(window)?)
}

#[cfg(windows)]
mod imp {
    use windows::Win32::{
        Foundation::{ERROR_SUCCESS, GetLastError, POINT, RECT, SetLastError},
        Graphics::Gdi::{
            ClientToScreen, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST,
            MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, ScreenToClient,
        },
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
            WindowsAndMessaging::{
                GWLP_HWNDPARENT, GetCursorPos, GetSystemMetrics, GetWindowRect, HWND_TOPMOST,
                SM_SWAPBUTTON, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos,
            },
        },
    };

    use super::{Monitor, Rect};
    use crate::{Result, native};

    fn rect(rect: RECT) -> Rect {
        Rect {
            left: rect.left,
            top: rect.top,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
        }
    }

    fn monitor(monitor: HMONITOR) -> Result<Monitor> {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the call writes the MONITORINFO whose size is set.
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return Err(native::last_error("GetMonitorInfoW"));
        }
        Ok(Monitor {
            whole: rect(info.rcMonitor),
            work: rect(info.rcWork),
        })
    }

    pub(super) fn on_screen(window: isize, x: i32, y: i32) -> Result<((i32, i32), Monitor)> {
        let mut point = POINT { x, y };
        // SAFETY: the call writes the POINT it is given; a stale handle is refused.
        if !unsafe { ClientToScreen(native::hwnd(window), &mut point) }.as_bool() {
            return Err(native::last_error("ClientToScreen"));
        }
        // SAFETY: the call takes any point.
        let nearest = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
        Ok(((point.x, point.y), monitor(nearest)?))
    }

    pub(super) fn primary_monitor() -> Result<Monitor> {
        // SAFETY: the call takes any point.
        monitor(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) })
    }

    pub(super) fn frame(window: isize) -> Result<Rect> {
        let mut frame = RECT::default();
        // SAFETY: the call writes the RECT it is given.
        unsafe { GetWindowRect(native::hwnd(window), &mut frame) }
            .map_err(|error| native::os("GetWindowRect", &error))?;
        Ok(rect(frame))
    }

    pub(super) fn place(window: isize, rect: Rect, show: bool) -> Result<()> {
        let mut flags = SWP_NOACTIVATE;
        if show {
            flags |= SWP_SHOWWINDOW;
        }
        // SAFETY: the call takes any handle; a stale one is an error.
        unsafe {
            SetWindowPos(
                native::hwnd(window),
                Some(HWND_TOPMOST),
                rect.left,
                rect.top,
                rect.width,
                rect.height,
                flags,
            )
        }
        .map_err(|error| native::os("SetWindowPos", &error))
    }

    pub(super) fn own(popup: isize, owner: isize) -> Result<()> {
        // SAFETY: the calls take any handle. For a top-level window GWLP_HWNDPARENT is its owner.
        unsafe {
            SetLastError(ERROR_SUCCESS);
            if SetWindowLongPtrW(native::hwnd(popup), GWLP_HWNDPARENT, owner) == 0
                && GetLastError() != ERROR_SUCCESS
            {
                return Err(native::last_error("SetWindowLongPtrW"));
            }
        }
        Ok(())
    }

    fn cursor() -> Result<POINT> {
        let mut point = POINT::default();
        // SAFETY: the call writes the POINT it is given.
        unsafe { GetCursorPos(&mut point) }
            .map_err(|error| native::os("GetCursorPos", &error))?;
        Ok(point)
    }

    pub(super) fn pointer() -> Result<((i32, i32), bool)> {
        let point = cursor()?;
        // SAFETY: both calls only read the system's state. The key state is of the button as it
        // is on the mouse, so a left-handed person's main button is the right one.
        let down = unsafe {
            let main = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
                VK_RBUTTON
            } else {
                VK_LBUTTON
            };
            GetAsyncKeyState(i32::from(main.0)) < 0
        };
        Ok(((point.x, point.y), down))
    }

    pub(super) fn pointer_in(window: isize) -> Result<(i32, i32)> {
        let mut point = cursor()?;
        // SAFETY: the call writes the POINT it is given; a stale handle is refused.
        if !unsafe { ScreenToClient(native::hwnd(window), &mut point) }.as_bool() {
            return Err(native::last_error("ScreenToClient"));
        }
        Ok((point.x, point.y))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Monitor, Rect};
    use crate::{Error, Result};

    pub(super) fn on_screen(_: isize, _: i32, _: i32) -> Result<((i32, i32), Monitor)> {
        Err(Error::Unsupported)
    }

    pub(super) fn primary_monitor() -> Result<Monitor> {
        Err(Error::Unsupported)
    }

    pub(super) fn frame(_: isize) -> Result<Rect> {
        Err(Error::Unsupported)
    }

    pub(super) fn place(_: isize, _: Rect, _: bool) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn own(_: isize, _: isize) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn pointer() -> Result<((i32, i32), bool)> {
        Err(Error::Unsupported)
    }

    pub(super) fn pointer_in(_: isize) -> Result<(i32, i32)> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_window_and_no_room_are_refused() {
        let rect = Rect {
            left: 0,
            top: 0,
            width: 10,
            height: 10,
        };
        assert!(matches!(place(0, rect, true), Err(Error::Invalid(_))));
        assert!(matches!(
            place(1, Rect { width: 0, ..rect }, true),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(on_screen(0, 1, 1), Err(Error::Invalid(_))));
        assert!(matches!(own(1, 0), Err(Error::Invalid(_))));
        assert!(matches!(frame(0), Err(Error::Invalid(_))));
        assert!(matches!(pointer_in(0), Err(Error::Invalid(_))));
    }
}
