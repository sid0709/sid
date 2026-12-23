//! The panel's windows, as Windows has them: where a point of the browser window is on the
//! screen, how a panel is made a menu's, and where it is put. `place` measures the screen as
//! AppKit does, from the bottom up, so here heights are told upward from the top of the primary
//! monitor, in the browser window's logical pixels.

use gpui::{AnyWindowHandle, App, Window};
use platform_windows::{outside_press, panel};

use super::place::{Screen, Spot};
use crate::app::hwnd;

/// Watches for presses outside the panel while it is up.
pub(super) type Watch = Option<outside_press::OutsidePress>;

/// The browser window, for a panel to belong to.
pub(super) fn owner(window: &Window) -> Option<isize> {
    hwnd::of(window).ok()
}

/// Where the point `x`, `y` of the window (from its top left, in logical pixels) is on the screen,
/// and the room windows may use on the monitor it is on: all of it but the taskbar.
pub(super) fn to_screen(window: &Window, x: f32, y: f32) -> Option<(f64, f64, Screen)> {
    let handle = hwnd::of(window).ok()?;
    let scale = window.scale_factor();
    let pixels = |value: f32| (value * scale).round() as i32;
    let ((x, y), monitor) = panel::on_screen(handle, pixels(x), pixels(y)).ok()?;
    let logical = |value: i32| f64::from(value) / f64::from(scale);
    let work = monitor.work;
    Some((
        logical(x),
        -logical(y),
        Screen {
            left: logical(work.left),
            right: logical(work.left + work.width),
            bottom: -logical(work.top + work.height),
            top: -logical(work.top),
        },
    ))
}

/// Makes the panel a menu of the browser window `owner`'s: it stays over that window, and a press
/// outside it closes it. GPUI has made it bare and keeps it from taking the focus
/// (`third_party/gpui/SID-PATCH.md`).
pub(super) fn configure(window: &Window, owner: Option<isize>) -> Watch {
    let (Ok(popup), Some(owner)) = (hwnd::of(window), owner) else {
        return None;
    };
    if let Err(error) = panel::own(popup, owner) {
        engine_cef::diagnostic("menu", &format!("the panel's owner: {error}"));
    }
    outside_press::watch(popup, owner)
        .inspect_err(|error| engine_cef::diagnostic("menu", &format!("outside presses: {error}")))
        .ok()
}

/// Puts the panel at `spot`, and shows it if `show`. It is done after the frame: moving a window
/// tells GPUI, which is busy while it draws and would miss the news. `spot` is measured in the
/// logical pixels of the browser window `host`.
pub(super) fn place(
    panel: AnyWindowHandle,
    host: AnyWindowHandle,
    spot: Spot,
    show: bool,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        let Ok(scale) = host.update(cx, |_, window, _| f64::from(window.scale_factor())) else {
            return;
        };
        let Ok(Some(handle)) = panel.update(cx, |_, window, _| hwnd::of(window).ok()) else {
            return;
        };
        let pixels = |value: f64| (value * scale).round() as i32;
        let rect = panel::Rect {
            left: pixels(spot.left),
            top: pixels(-spot.top),
            width: pixels(spot.width),
            height: pixels(spot.height),
        };
        if let Err(error) = panel::place(handle, rect, show) {
            engine_cef::diagnostic("menu", &format!("the panel: {error}"));
        }
    })
    .detach();
}
