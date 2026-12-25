//! The shape of a window that stands inside another: which of its pixels are seen. A page is as
//! round as the card it lies on, and open where the app draws something over it.
//!
//! The shape is worked out row by row, as the app's own renderer rounds a corner. GDI's round
//! rectangles end a pixel short of the edges they are given and stray several from the circle, which
//! hid the thin line at the edge of a card and broke it at the corners. Lengths are physical pixels.

use crate::{Error, Result};

/// A rectangle by its edges: left, top, right, bottom.
pub type Edges = [i32; 4];

/// A rectangle whose corners are all `radius` round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rounded {
    pub edges: Edges,
    pub radius: f32,
}

/// Which pixels on the curve of a round corner belong to it. The app's renderer blends them with
/// what is behind, which a window's shape cannot: a pixel is seen or it is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// Those that lie in it whole. The blended ones are left to what is drawn under the window.
    Within,
    /// Those that have their middle in it.
    Middle,
    /// All that it touches.
    Touched,
}

impl Curve {
    /// How far past the curve the middle of a pixel may be: the renderer blends a pixel whose middle
    /// is less than half a pixel from the curve.
    fn slack(self) -> f32 {
        match self {
            Self::Within => -0.5,
            Self::Middle => 0.,
            Self::Touched => 0.5,
        }
    }

    /// How many pixels a corner `radius` round takes off the row `row`, counted from its edge.
    fn inset(self, radius: f32, row: i32) -> i32 {
        let down = radius - (row as f32 + 0.5);
        if down <= 0. {
            return 0;
        }
        let reach = radius + self.slack();
        let across = (reach * reach - down * down).max(0.).sqrt();
        ((radius - 0.5 - across).ceil() as i32).max(0)
    }
}

impl Rounded {
    /// Where its pixels in the row `y` begin and end.
    fn span(&self, y: i32, curve: Curve) -> Option<(i32, i32)> {
        let [left, top, right, bottom] = self.edges;
        if !(top..bottom).contains(&y) {
            return None;
        }
        let most = (right - left).min(bottom - top) as f32 / 2.;
        let inset = curve.inset(self.radius.min(most), (y - top).min(bottom - 1 - y));
        let span = (left + inset, right - inset);
        (span.0 < span.1).then_some(span)
    }

    /// Its pixels as rectangles, from the top down and from left to right, less those of `cuts`.
    /// Every pixel a cut touches is taken out: the card in it is drawn with its blended edge.
    pub fn rects(&self, curve: Curve, cuts: &[Self]) -> Vec<Edges> {
        let mut rects: Vec<Edges> = Vec::new();
        // Where the rectangles that reach down to the row before begin.
        let mut above = 0;
        for y in self.edges[1]..self.edges[3] {
            let mut row: Vec<_> = self.span(y, curve).into_iter().collect();
            for (from, to) in cuts.iter().filter_map(|cut| cut.span(y, Curve::Touched)) {
                row = row
                    .into_iter()
                    .flat_map(|(left, right)| [(left, right.min(from)), (left.max(to), right)])
                    .filter(|(left, right)| left < right)
                    .collect();
            }
            let before = &mut rects[above..];
            let same = before.len() == row.len()
                && before
                    .iter()
                    .zip(&row)
                    .all(|(rect, span)| (rect[0], rect[2], rect[3]) == (span.0, span.1, y));
            if same {
                for rect in before {
                    rect[3] = y + 1;
                }
            } else {
                above = rects.len();
                rects.extend(row.iter().map(|&(from, to)| [from, y, to, y + 1]));
            }
        }
        rects
    }
}

fn handle(window: isize) -> Result<isize> {
    if window == 0 {
        Err(Error::invalid("There is no window to shape."))
    } else {
        Ok(window)
    }
}

/// Has `window` (an `HWND`) show of itself what lies in `form`, less what `cuts` touch. The window
/// has its top left at `at`; that, the form and the cuts are measured from its parent's top left.
pub fn shape(
    window: isize,
    at: (i32, i32),
    form: Rounded,
    curve: Curve,
    cuts: &[Rounded],
) -> Result<()> {
    let window = handle(window)?;
    let own = |[left, top, right, bottom]: Edges| {
        let rect = [
            left - at.0,
            (top - at.1).max(0),
            right - at.0,
            bottom - at.1,
        ];
        (rect[1] < rect[3]).then_some(rect)
    };
    let rects: Vec<Edges> = form
        .rects(curve, cuts)
        .into_iter()
        .filter_map(own)
        .collect();
    imp::set(window, Some(&rects))
}

/// Has `window` show all of itself again.
pub fn unshape(window: isize) -> Result<()> {
    imp::set(handle(window)?, None)
}

/// The rectangles of what is seen of the windows that stand in `window`, from its client area's top
/// left. They may lie over each other, and reach out of the window.
pub fn covered(window: isize) -> Result<Vec<Edges>> {
    imp::covered(handle(window)?)
}

#[cfg(windows)]
mod imp {
    use windows::Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Gdi::{
            CreateRectRgn, DeleteObject, ExtCreateRegion, GetRegionData, GetWindowRgn, HRGN,
            MapWindowPoints, RDH_RECTANGLES, RGN_ERROR, RGNDATA, RGNDATAHEADER, SetWindowRgn,
        },
        UI::WindowsAndMessaging::{
            GW_CHILD, GW_HWNDNEXT, GWL_STYLE, GetWindow, GetWindowLongW, GetWindowRect, WS_VISIBLE,
        },
    };

    use super::Edges;
    use crate::{Result, native};

    /// How many numbers the header of a region's data takes, before four for each rectangle.
    const HEADER: usize = size_of::<RGNDATAHEADER>() / size_of::<i32>();

    /// A region of GDI's, let go with the value.
    struct Region(HRGN);

    impl Drop for Region {
        fn drop(&mut self) {
            // SAFETY: the region is this value's alone; a window's is taken out of it (`set`).
            let _ = unsafe { DeleteObject(self.0.into()) };
        }
    }

    impl Region {
        fn empty() -> Result<Self> {
            // SAFETY: the call takes four numbers.
            let region = unsafe { CreateRectRgn(0, 0, 0, 0) };
            if region.is_invalid() {
                return Err(native::last_error("CreateRectRgn"));
            }
            Ok(Self(region))
        }

        fn of(rects: &[Edges]) -> Result<Self> {
            if rects.is_empty() {
                return Self::empty();
            }
            let around = rects.iter().copied().reduce(|one, other| {
                [
                    one[0].min(other[0]),
                    one[1].min(other[1]),
                    one[2].max(other[2]),
                    one[3].max(other[3]),
                ]
            });
            // A `RGNDATA` in numbers: its header, whose last four are the rectangle round all, and
            // the rectangles.
            let mut data = vec![
                size_of::<RGNDATAHEADER>() as i32,
                RDH_RECTANGLES as i32,
                rects.len() as i32,
                size_of_val(rects) as i32,
            ];
            data.extend(around.unwrap_or_default());
            data.extend(rects.iter().flatten());
            // SAFETY: the data is as long as the call is told, and laid out as its header says.
            let region = unsafe {
                ExtCreateRegion(
                    None,
                    size_of_val(data.as_slice()) as u32,
                    data.as_ptr().cast::<RGNDATA>(),
                )
            };
            if region.is_invalid() {
                return Err(native::last_error("ExtCreateRegion"));
            }
            Ok(Self(region))
        }

        fn rects(&self) -> Vec<Edges> {
            // SAFETY: asked without a place to write, the call answers how long the data is.
            let size = unsafe { GetRegionData(self.0, 0, None) };
            let mut data = vec![0_i32; (size as usize).div_ceil(size_of::<i32>())];
            // SAFETY: the data has the room the call is told of.
            let written =
                unsafe { GetRegionData(self.0, size, Some(data.as_mut_ptr().cast::<RGNDATA>())) };
            if written == 0 || data.len() < HEADER {
                return Vec::new();
            }
            let (rects, _) = data[HEADER..].as_chunks::<4>();
            rects.to_vec()
        }
    }

    pub(super) fn set(window: isize, rects: Option<&[Edges]>) -> Result<()> {
        let region = rects.map(Region::of).transpose()?;
        let given = region.as_ref().map(|region| region.0);
        // SAFETY: the window owns the region once the call succeeds, and does not where it fails.
        if unsafe { SetWindowRgn(native::hwnd(window), given, true) } == 0 {
            return Err(native::last_error("SetWindowRgn"));
        }
        std::mem::forget(region);
        Ok(())
    }

    pub(super) fn covered(window: isize) -> Result<Vec<Edges>> {
        let parent = native::hwnd(window);
        let mut covered = Vec::new();
        // SAFETY: the calls take any handle; one that has gone ends the walk.
        let mut next = unsafe { GetWindow(parent, GW_CHILD) }.ok();
        while let Some(child) = next.filter(|child| !child.is_invalid()) {
            // SAFETY: as above.
            unsafe {
                if GetWindowLongW(child, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0 {
                    covered.extend(seen(child, parent)?);
                }
                next = GetWindow(child, GW_HWNDNEXT).ok();
            }
        }
        Ok(covered)
    }

    /// What is seen of `child`, from the top left of its parent's client area.
    fn seen(child: HWND, parent: HWND) -> Result<Vec<Edges>> {
        let mut rect = RECT::default();
        // SAFETY: the call writes the RECT it is given.
        unsafe { GetWindowRect(child, &mut rect) }
            .map_err(|error| native::os("GetWindowRect", &error))?;
        let mut corner = [POINT {
            x: rect.left,
            y: rect.top,
        }];
        // SAFETY: the call writes the points it is given, and takes any handle.
        unsafe { MapWindowPoints(None, Some(parent), &mut corner) };
        let [POINT { x: left, y: top }] = corner;
        let region = Region::empty()?;
        // SAFETY: the call writes the region it is given, and takes any handle.
        if unsafe { GetWindowRgn(child, region.0) } == RGN_ERROR {
            let (right, bottom) = (left + rect.right - rect.left, top + rect.bottom - rect.top);
            return Ok(vec![[left, top, right, bottom]]);
        }
        let moved =
            |[from, first, to, last]: Edges| [left + from, top + first, left + to, top + last];
        Ok(region.rects().into_iter().map(moved).collect())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Edges;
    use crate::{Error, Result};

    pub(super) fn set(_: isize, _: Option<&[Edges]>) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn covered(_: isize) -> Result<Vec<Edges>> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests;
