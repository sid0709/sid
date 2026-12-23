//! The system's caption buttons (minimize, maximize, close) of a window whose title bar the app
//! draws itself: the room they take of its client area, and the colour they are drawn on.

use crate::{Error, Result};

/// What the buttons take of the top right corner of a window's client area, in its own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Buttons {
    /// From the leftmost button's edge to the client area's right edge.
    pub width: u32,
    /// From the client area's top to the buttons' bottom.
    pub height: u32,
    /// How much of the client area's top lies above the screen: the client area reaches to the
    /// window's top, and a maximized window hangs over its monitor's edge by its frame.
    pub hidden: u32,
}

impl Buttons {
    /// The room that buttons with their left and bottom edges at `left` and `bottom`, measured
    /// from the window's corner, take of a client area that starts at `origin` from that corner
    /// and is `width` wide. None where they are not over the client area, as in a window with the
    /// system's own title bar, which holds them above it.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn over_client(left: i32, bottom: i32, origin: (i32, i32), width: i32) -> Option<Self> {
        let height = u32::try_from(bottom - origin.1).ok()?;
        let width = u32::try_from(width - (left - origin.0)).ok()?;
        (width > 0 && height > 0).then_some(Self {
            width,
            height,
            hidden: 0,
        })
    }
}

/// How far a client area whose top is at `top` on the screen reaches above `work`, the top of its
/// monitor's work area.
#[cfg_attr(not(windows), allow(dead_code))]
fn overhang(top: i32, work: i32) -> u32 {
    u32::try_from(work.saturating_sub(top)).unwrap_or(0)
}

/// Where the buttons of `window` lie over its client area, if they do. `window` is an `HWND`.
pub fn buttons(window: isize) -> Result<Option<Buttons>> {
    if window == 0 {
        return Err(Error::invalid("There is no window with buttons."));
    }
    imp::buttons(window)
}

/// Has the system draw the frame under the buttons of `window` in `background` (`0xRRGGBB`), and
/// their signs light where `dark`. Windows 10 keeps a colour of its own.
pub fn set_colors(window: isize, background: u32, dark: bool) -> Result<()> {
    if window == 0 {
        return Err(Error::invalid("There is no window to colour."));
    }
    imp::set_colors(window, background, dark)
}

/// A colour as Windows takes it: `0x00BBGGRR` for `0xRRGGBB`.
#[cfg_attr(not(windows), allow(dead_code))]
fn colorref(rgb: u32) -> u32 {
    let [_, red, green, blue] = rgb.to_be_bytes();
    u32::from_be_bytes([0, blue, green, red])
}

#[cfg(windows)]
mod imp {
    use std::{ffi::c_void, mem::size_of};

    use windows::{
        Win32::{
            Foundation::{POINT, RECT},
            Graphics::{
                Dwm::{
                    DWMWA_CAPTION_BUTTON_BOUNDS, DWMWA_CAPTION_COLOR,
                    DWMWA_USE_IMMERSIVE_DARK_MODE, DwmGetWindowAttribute, DwmSetWindowAttribute,
                },
                Gdi::{
                    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
                    MonitorFromWindow,
                },
            },
            UI::WindowsAndMessaging::{GetClientRect, GetWindowRect, IsZoomed},
        },
        core::BOOL,
    };

    use super::{Buttons, colorref, overhang};
    use crate::{Result, native};

    pub(super) fn buttons(window: isize) -> Result<Option<Buttons>> {
        let handle = native::hwnd(window);
        let mut bounds = RECT::default();
        // SAFETY: the attribute is a RECT, and its size is given; a stale handle is an error.
        unsafe {
            DwmGetWindowAttribute(
                handle,
                DWMWA_CAPTION_BUTTON_BOUNDS,
                (&raw mut bounds).cast::<c_void>(),
                size_of::<RECT>() as u32,
            )
        }
        .map_err(|error| native::os("DwmGetWindowAttribute", &error))?;
        let (mut frame, mut client) = (RECT::default(), RECT::default());
        // SAFETY: each call writes the RECT it is given.
        unsafe { GetWindowRect(handle, &mut frame) }
            .and_then(|()| unsafe { GetClientRect(handle, &mut client) })
            .map_err(|error| native::os("GetWindowRect", &error))?;
        let mut origin = POINT::default();
        // SAFETY: the call writes the POINT it is given.
        if !unsafe { ClientToScreen(handle, &mut origin) }.as_bool() {
            return Err(native::last_error("ClientToScreen"));
        }
        let buttons = Buttons::over_client(
            bounds.left,
            bounds.bottom,
            (origin.x - frame.left, origin.y - frame.top),
            client.right,
        );
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the calls take any handle, and write the MONITORINFO whose size is set.
        let maximized = unsafe { IsZoomed(handle) }.as_bool()
            && unsafe {
                let screen = MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST);
                GetMonitorInfoW(screen, &mut monitor)
            }
            .as_bool();
        let hidden = if maximized {
            overhang(origin.y, monitor.rcWork.top)
        } else {
            0
        };
        Ok(buttons.map(|buttons| Buttons { hidden, ..buttons }))
    }

    pub(super) fn set_colors(window: isize, background: u32, dark: bool) -> Result<()> {
        let handle = native::hwnd(window);
        let dark = BOOL::from(dark);
        // SAFETY: the attribute is a BOOL, and its size is given.
        unsafe {
            DwmSetWindowAttribute(
                handle,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark).cast::<c_void>(),
                size_of::<BOOL>() as u32,
            )
        }
        .map_err(|error| native::os("DwmSetWindowAttribute", &error))?;
        let color = colorref(background);
        // SAFETY: the attribute is a COLORREF, a u32, and its size is given. Windows 10 does not
        // know it and answers with an error, which leaves its own colour.
        let _ = unsafe {
            DwmSetWindowAttribute(
                handle,
                DWMWA_CAPTION_COLOR,
                (&raw const color).cast::<c_void>(),
                size_of::<u32>() as u32,
            )
        };
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Buttons;
    use crate::{Error, Result};

    pub(super) fn buttons(_: isize) -> Result<Option<Buttons>> {
        Err(Error::Unsupported)
    }

    pub(super) fn set_colors(_: isize, _: u32, _: bool) -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A client area that starts 8 px in from the window's corner, 1000 wide, with buttons whose
    /// left edge is 869 px from that corner and whose bottom is 45 px down.
    #[test]
    fn the_room_runs_from_the_leftmost_button_to_the_right_edge() {
        let room = Buttons::over_client(869, 45, (8, 0), 1000);
        assert_eq!(
            room,
            Some(Buttons {
                width: 139,
                height: 45,
                hidden: 0
            })
        );
    }

    #[test]
    fn what_hangs_over_the_screens_edge_is_hidden() {
        // Maximized: the window's top is its frame's thickness above the work area's.
        assert_eq!(overhang(-11, 0), 11);
        // A monitor above the first, whose work area begins above the screen's zero.
        assert_eq!(overhang(-1451, -1440), 11);
        // Restored, well inside.
        assert_eq!(overhang(200, 0), 0);
    }

    #[test]
    fn buttons_above_the_client_area_take_no_room_of_it() {
        // A system title bar 45 px high holds them.
        assert_eq!(Buttons::over_client(869, 31, (8, 45), 1000), None);
        // Nothing known yet: an empty rectangle.
        assert_eq!(Buttons::over_client(0, 0, (8, 0), 0), None);
    }

    #[test]
    fn a_colour_is_turned_round_for_windows() {
        assert_eq!(colorref(0x11_22_33), 0x0033_2211);
    }

    #[test]
    fn no_window_is_refused() {
        assert!(matches!(buttons(0), Err(Error::Invalid(_))));
        assert!(matches!(set_colors(0, 0, false), Err(Error::Invalid(_))));
    }
}
