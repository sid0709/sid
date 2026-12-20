//! The arithmetic of dragging a tab: where a drop lands, when a press has become a drag, how far
//! from the strip a tab has to be taken to leave it, and how fast a strip scrolls under a tab held
//! at its edge. Plain numbers in, plain answers out, so each can be checked without a window.

use browser_core::{DropAt, TabId};
use gpui::{Bounds, Pixels, Point, point, px, size};

/// How far the pointer moves from where it was pressed before the press is a drag and not a click.
/// A hand on a trackpad moves a little while it clicks.
pub(crate) const DRAG_DISTANCE: f32 = 5.;

/// How far from the strip the pointer may be and still be dropping the tab into it. Beyond it a
/// release takes the tab out of the strip, into a window of its own or into another window.
pub(crate) const DETACH_DISTANCE: f32 = 40.;

/// The same for the strip across the top, above and under it. The window's toolbar lies right
/// under that strip, and the reach above counts from the top of the window, so a tab pulled
/// down by the 40 px of the sidebar's reach had not left the strip until it was far down the
/// toolbar, and a release there only put it back in its place. Chrome takes a tab out of its strip
/// after about this much.
pub(crate) const STRIP_DETACH_DISTANCE: f32 = 18.;

/// How far from another window's strip a tab may be let go and still be dropped into it.
pub(crate) const OVER_STRIP: f32 = 12.;

/// The edge of a strip that scrolls a tab held there into view, how fast it scrolls at the
/// outer end of it, and how much faster still beyond the strip.
const SCROLL_EDGE: f32 = 36.;
const SCROLL_SPEED: f32 = 14.;
const SCROLL_BEYOND: f32 = 1.5;

/// How the neighbours of a tab lie: beside it, as in the strip across the top and in the grid of
/// pinned tabs, or above and under it, as in the sidebar's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    Across,
    Down,
}

/// A tab as the last frame drew it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed {
    pub id: TabId,
    pub bounds: Bounds<Pixels>,
    pub axis: Axis,
}

fn distance(bounds: Bounds<Pixels>, pointer: Point<Pixels>) -> f32 {
    let along = |low: Pixels, high: Pixels, at: Pixels| {
        f32::from((low - at).max(px(0.))).max(f32::from((at - high).max(px(0.))))
    };
    along(bounds.left(), bounds.right(), pointer.x).hypot(along(
        bounds.top(),
        bounds.bottom(),
        pointer.y,
    ))
}

/// Where a drop at the pointer lands: right before or right after the tab it is nearest, by which
/// half of that tab it is in. The tabs that are carried are not candidates, as they leave their
/// places. None when there is no tab left to name the place.
pub(crate) fn slot(placed: &[Placed], carried: &[TabId], pointer: Point<Pixels>) -> Option<DropAt> {
    let nearest = placed
        .iter()
        .filter(|tab| !carried.contains(&tab.id))
        .min_by(|a, b| distance(a.bounds, pointer).total_cmp(&distance(b.bounds, pointer)))?;
    let middle = nearest.bounds.center();
    let first_half = match nearest.axis {
        Axis::Across => pointer.x < middle.x,
        Axis::Down => pointer.y < middle.y,
    };
    Some(if first_half {
        DropAt::Before(nearest.id)
    } else {
        DropAt::After(nearest.id)
    })
}

/// The part of a target, along the strip, that groups the dragged tabs with it when the middle of
/// the dragged tab is in it: from a quarter of the way to three quarters. Elsewhere tabs move.
pub(crate) const GROUP_SPAN: (f32, f32) = (0.25, 0.75);

/// A group's head as the last frame drew it: the folder of the sidebar, the label of the strip.
#[derive(Clone, Debug)]
pub(crate) struct PlacedGroup {
    pub name: String,
    pub bounds: Bounds<Pixels>,
}

/// What the dragged tabs would be grouped with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Onto {
    /// A tab with no group: a new group is made of it and them.
    Tab(TabId),
    /// A group they are not in: it takes them, at its end.
    Group(String),
}

/// Something the dragged tabs can be grouped with, as the last frame drew it: a tab with no group,
/// or a whole group they are not in (its head and its tabs).
#[derive(Clone, Debug)]
pub(crate) struct Target {
    pub onto: Onto,
    pub bounds: Bounds<Pixels>,
    pub axis: Axis,
    /// A group's first and last tabs: the dragged tabs over either end of it go outside it, there.
    pub ends: Option<(TabId, TabId)>,
}

/// Where the dragged tabs are aimed: the place among the tabs that stay, or what they would be
/// grouped with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Aim {
    pub at: Option<DropAt>,
    pub onto: Option<Onto>,
}

/// Where tabs are aimed when the middle of the dragged tab is at `center`. With that middle between
/// a quarter and three quarters of the way along a target (`GROUP_SPAN`), they would be grouped with
/// it; over either end of a group they go outside it, at that end; anywhere else they take the place
/// before or after the nearest tab that stays, as `slot` says.
pub(crate) fn aim(
    placed: &[Placed],
    targets: &[Target],
    carried: &[TabId],
    center: Point<Pixels>,
) -> Aim {
    for target in targets {
        let bounds = target.bounds;
        let (start, length, along, off) = match target.axis {
            Axis::Across => (
                bounds.left(),
                bounds.size.width,
                center.x,
                (center.y - bounds.center().y).abs() > bounds.size.height,
            ),
            Axis::Down => (
                bounds.top(),
                bounds.size.height,
                center.y,
                (center.x - bounds.center().x).abs() > bounds.size.width,
            ),
        };
        let share = f32::from(along - start) / f32::from(length).max(1.);
        if off || !(0.0..=1.0).contains(&share) {
            continue;
        }
        if (GROUP_SPAN.0..=GROUP_SPAN.1).contains(&share) {
            return Aim {
                at: None,
                onto: Some(target.onto.clone()),
            };
        }
        if let Some((first, last)) = target.ends {
            let at = if share < 0.5 {
                DropAt::Before(first)
            } else {
                DropAt::After(last)
            };
            return Aim {
                at: Some(at),
                onto: None,
            };
        }
    }
    Aim {
        at: slot(placed, carried, center),
        onto: None,
    }
}

/// Which side of the page a tab dropped on it takes in a split view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SplitSide {
    Left,
    Right,
}

/// How much of the page's width, at each side, takes a tab dropped there into a split view.
pub(crate) const SPLIT_EDGE: f32 = 0.3;
/// How much does once the tab is carried in a window of its own (`carry.rs`), which goes with the
/// pointer over the rest of the page.
pub(crate) const CARRIED_SPLIT_EDGE: f32 = 0.12;
/// A page narrower than this is not split by a drop.
const SPLIT_MIN_WIDTH: f32 = 400.;

/// The side of the page a tab let go at `pointer` takes in a split view, when the pointer is over
/// one of the page's edges. `page` is where the page is in the window: left, top, width, height.
/// `edge` of the page's width, at each side, takes the tab: `SPLIT_EDGE` mostly.
pub(crate) fn split_side_within(
    page: (f32, f32, f32, f32),
    pointer: Point<Pixels>,
    edge: f32,
) -> Option<SplitSide> {
    let (left, top, width, height) = page;
    let (x, y) = (f32::from(pointer.x), f32::from(pointer.y));
    if width < SPLIT_MIN_WIDTH || x < left || x > left + width || y < top || y > top + height {
        return None;
    }
    if x <= left + width * edge {
        Some(SplitSide::Left)
    } else if x >= left + width * (1. - edge) {
        Some(SplitSide::Right)
    } else {
        None
    }
}

/// Whether the pointer has moved far enough from the press to be dragging.
pub(crate) fn is_drag(pressed: Point<Pixels>, now: Point<Pixels>) -> bool {
    let (dx, dy) = (f32::from(now.x - pressed.x), f32::from(now.y - pressed.y));
    dx.hypot(dy) >= DRAG_DISTANCE
}

/// Whether the pointer is near enough to the strip for a release to drop the tab into it. `across`
/// is whether the strip is the one across the top of the window, which is let go of sooner above
/// and under it (`STRIP_DETACH_DISTANCE`).
pub(crate) fn in_reach(strip: Bounds<Pixels>, pointer: Point<Pixels>, across: bool) -> bool {
    let (along, over) = (
        px(DETACH_DISTANCE),
        px(if across {
            STRIP_DETACH_DISTANCE
        } else {
            DETACH_DISTANCE
        }),
    );
    Bounds::new(
        point(strip.origin.x - along, strip.origin.y - over),
        size(
            strip.size.width + along + along,
            strip.size.height + over + over,
        ),
    )
    .contains(&pointer)
}

/// Whether the pointer is over a strip, as far as a tab dropped from another window is concerned.
pub(crate) fn over_strip(strip: Bounds<Pixels>, pointer: Point<Pixels>) -> bool {
    strip.dilate(px(OVER_STRIP)).contains(&pointer)
}

/// How far to scroll a strip, in pixels for one step, when the pointer is `pointer` along it and the
/// strip lies from `start` to `end`: nothing away from the ends; towards the start (a negative
/// answer) near its start, towards the end near its end, faster the closer the pointer is to the
/// end and beyond it.
pub(crate) fn scroll_step(pointer: f32, start: f32, end: f32) -> f32 {
    let edge = SCROLL_EDGE.min((end - start) / 2.).max(1.);
    let depth = |into: f32| (into / edge).clamp(0., SCROLL_BEYOND) * SCROLL_SPEED;
    if pointer < start + edge {
        -depth(start + edge - pointer)
    } else if pointer > end - edge {
        depth(pointer - (end - edge))
    } else {
        0.
    }
}

#[cfg(test)]
mod tests;
