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
    /// Its left, top, right and bottom edges in the pixels the window draws on. At a scale such as
    /// 1.25 those lie between whole points, and a page put at the points alone stood a pixel off
    /// the card drawn for it.
    #[cfg(target_os = "windows")]
    pub pixels: [i32; 4],
}

/// The edges of `bounds` (its left, top, width and height in a window's points) in the window's
/// pixels.
#[cfg(target_os = "windows")]
fn edges([x, y, width, height]: [f64; 4], scale: f32) -> [i32; 4] {
    [x, y, x + width, y + height].map(|edge| (edge * f64::from(scale)).round() as i32)
}

impl Viewport {
    /// A page's place at `bounds`: its left, top, width and height in the window's points, of which
    /// each is `scale` pixels.
    pub fn at(bounds: [f64; 4], scale: f32) -> Self {
        let [x, y, width, height] = bounds.map(|length| length.round() as i32);
        Self {
            x,
            y,
            width: width.max(1),
            height: height.max(1),
            scale,
            #[cfg(target_os = "windows")]
            pixels: edges(bounds, scale),
        }
    }

    /// The place that takes in both this one and `other`.
    pub fn joined(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
            scale: self.scale,
            #[cfg(target_os = "windows")]
            pixels: [
                self.pixels[0].min(other.pixels[0]),
                self.pixels[1].min(other.pixels[1]),
                self.pixels[2].max(other.pixels[2]),
                self.pixels[3].max(other.pixels[3]),
            ],
        }
    }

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
    /// Its edges as `Viewport::pixels` has them: the page is open there and not a pixel less, or it
    /// covers the line at the edge of what is drawn in the opening.
    #[cfg(target_os = "windows")]
    pub pixels: [i32; 4],
}

impl OverlayRect {
    /// What is drawn over a page at `bounds`, given as those of `Viewport::at` are, with corners
    /// `radius` round, or as round as they can be in it.
    pub fn at(bounds: [f64; 4], radius: i32, scale: f32) -> Self {
        let [x, y, width, height] = bounds;
        let (width, height) = (width.ceil() as i32, height.ceil() as i32);
        #[cfg(not(target_os = "windows"))]
        let _ = scale;
        Self {
            x: x.floor() as i32,
            y: y.floor() as i32,
            width,
            height,
            radius: radius.min(width.min(height) / 2),
            #[cfg(target_os = "windows")]
            pixels: edges(bounds, scale),
        }
    }
}
