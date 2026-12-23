#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::{InspectorHost, PageHost};

#[cfg(target_os = "windows")]
pub(crate) mod capture;
#[cfg(target_os = "windows")]
pub(crate) mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::{InspectorHost, PageHost};

#[cfg(target_os = "linux")]
pub(crate) use crate::offscreen::PageHost;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
}

impl Viewport {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn child_rect(self) -> cef::Rect {
        cef::Rect {
            x: 0,
            y: 0,
            width: self.width.max(1),
            height: self.height.max(1),
        }
    }
}

/// The corner of a page that the page gives up to something of Sid's drawn there, as the chip in the
/// corner of a split view's pane stands in it: the page is cut away from this point to its bottom
/// right. The page has a concave corner above and to the left of the cut, and its two corners where
/// the cut meets its own right and bottom edges are round. In the window's own coordinates, from
/// its top left, as `OverlayRect`. Only a Mac cuts a page's window so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notch {
    pub x: i32,
    pub y: i32,
    /// How round the page's concave corner is, at the cut's top left.
    pub radius: i32,
    /// How round its two corners are where the cut meets the page's edges.
    pub ear: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub radius: i32,
}
