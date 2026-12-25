//! The shape of a page's window and of its docked tools': as round as the card Sid draws under it,
//! as on a Mac (`host/macos.rs`), and open where Sid draws something over it. What the window does
//! not show is not its own to be pressed either.

use cef::{BrowserHost, ImplBrowserHost};
use platform_windows::region::{self, Curve, Rounded};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::GetClientRect,
};

use crate::{OverlayRect, Viewport};

/// Shapes the window of `host`, which stands at `viewport` in Sid's window `parent`: its corners are
/// `corner` round, in the window's points, and it is open where `over` are.
pub(super) fn give(
    host: &BrowserHost,
    parent: cef::sys::HWND,
    viewport: Viewport,
    corner: f32,
    over: &[Option<OverlayRect>],
) {
    let window = host.window_handle().0 as isize;
    let cuts: Vec<Rounded> = over
        .iter()
        .flatten()
        .map(|over| Rounded {
            edges: over.pixels,
            radius: over.radius as f32 * viewport.scale,
        })
        .collect();
    let whole = has_all_of(parent.0.cast(), viewport.pixels);
    // A shape that cannot be made leaves the window as it was: square, or without the opening.
    let _ = if whole && cuts.is_empty() {
        region::unshape(window)
    } else {
        let [left, top, ..] = viewport.pixels;
        let page = Rounded {
            edges: viewport.pixels,
            radius: if whole { 0. } else { corner * viewport.scale },
        };
        region::shape(window, (left, top), page, Curve::Within, &cuts)
    };
}

/// Whether a page at `place` has all of the window `parent`, as one that is in full screen does.
fn has_all_of(parent: HWND, [left, top, right, bottom]: [i32; 4]) -> bool {
    let mut room = RECT::default();
    // SAFETY: the call writes the RECT it is given, and takes any handle.
    let known = unsafe { GetClientRect(parent, &mut room) } != 0;
    known && left <= 0 && top <= 0 && right >= room.right && bottom >= room.bottom
}
