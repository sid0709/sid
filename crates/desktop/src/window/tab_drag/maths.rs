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

/// How much of a tab, around its middle along the strip, is over the tab itself rather than beside
/// it: a tab held there goes into that tab's group, or makes one with it once it has been held there
/// for `GROUP_DWELL`. The rest of the tab, at each end, is a place before or after it.
pub(crate) const ONTO_MIDDLE: f32 = 0.4;

/// How long a tab is held over the middle of a tab with no group before the two make a group.
pub(crate) const GROUP_DWELL: std::time::Duration = std::time::Duration::from_millis(500);

/// A group's head as the last frame drew it: the folder of the sidebar, the label of the strip.
#[derive(Clone, Debug)]
pub(crate) struct PlacedGroup {
    pub name: String,
    pub bounds: Bounds<Pixels>,
}

/// What the dragged tabs are over besides a place among the tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Onto {
    /// The middle of a tab that stays: its group takes them, or a new one is made with it.
    Tab(TabId),
    /// A group's head: the group takes them, at its end.
    Group(String),
}

/// Where the dragged tabs are aimed: the place among the tabs that stay, and what they are over.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Aim {
    pub at: Option<DropAt>,
    pub onto: Option<Onto>,
}

/// Where tabs dragged to `pointer` are aimed. Over a group's head they go into that group; over the
/// middle of a tab that stays they go to that tab (`ONTO_MIDDLE`); anywhere else they take the place
/// before or after the nearest tab that stays, as `slot` says. Carried tabs name nothing.
pub(crate) fn aim(
    placed: &[Placed],
    groups: &[PlacedGroup],
    carried: &[TabId],
    pointer: Point<Pixels>,
) -> Aim {
    if let Some(group) = groups.iter().find(|group| group.bounds.contains(&pointer)) {
        return Aim {
            at: None,
            onto: Some(Onto::Group(group.name.clone())),
        };
    }
    let at = slot(placed, carried, pointer);
    let onto = at.and_then(|at| {
        let tab = placed.iter().find(|tab| tab.id == at.tab())?;
        if !tab.bounds.contains(&pointer) {
            return None;
        }
        let (start, length, along) = match tab.axis {
            Axis::Across => (tab.bounds.left(), tab.bounds.size.width, pointer.x),
            Axis::Down => (tab.bounds.top(), tab.bounds.size.height, pointer.y),
        };
        let share = f32::from(along - start) / f32::from(length).max(1.);
        let margin = (1. - ONTO_MIDDLE) / 2.;
        (margin..=1. - margin)
            .contains(&share)
            .then_some(Onto::Tab(tab.id))
    });
    Aim { at, onto }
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
mod tests {
    use gpui::{Bounds, point, size};

    use super::*;

    fn id(value: usize) -> TabId {
        let mut tabs = browser_core::Tabs::default();
        let mut last = tabs.open(String::new());
        for _ in 0..value {
            last = tabs.open(String::new());
        }
        last
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn cell(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(at(x, y), size(px(width), px(height)))
    }

    /// Four tabs in a strip, 100 px wide with 4 px between, from x = 2.
    fn strip() -> Vec<Placed> {
        (0..4)
            .map(|index| Placed {
                id: id(index),
                bounds: cell(2. + 104. * index as f32, 5., 100., 34.),
                axis: Axis::Across,
            })
            .collect()
    }

    /// Four rows in the sidebar, 34 px tall with 2 px between, from y = 100.
    fn rows() -> Vec<Placed> {
        (0..4)
            .map(|index| Placed {
                id: id(index),
                bounds: cell(8., 100. + 36. * index as f32, 230., 34.),
                axis: Axis::Down,
            })
            .collect()
    }

    #[test]
    fn a_drop_in_a_strip_lands_by_the_half_of_the_tab_it_is_over() {
        let tabs = strip();
        let (a, b, c, d) = (tabs[0].id, tabs[1].id, tabs[2].id, tabs[3].id);
        assert_eq!(slot(&tabs, &[], at(10., 20.)), Some(DropAt::Before(a)));
        assert_eq!(slot(&tabs, &[], at(90., 20.)), Some(DropAt::After(a)));
        assert_eq!(slot(&tabs, &[], at(120., 20.)), Some(DropAt::Before(b)));
        assert_eq!(slot(&tabs, &[], at(300., 20.)), Some(DropAt::After(c)));
        // Past either end of the strip, and above or under it.
        assert_eq!(slot(&tabs, &[], at(-30., 20.)), Some(DropAt::Before(a)));
        assert_eq!(slot(&tabs, &[], at(900., 20.)), Some(DropAt::After(d)));
        assert_eq!(slot(&tabs, &[], at(250., -20.)), Some(DropAt::Before(c)));
        assert_eq!(slot(&tabs, &[], at(250., 90.)), Some(DropAt::Before(c)));
    }

    #[test]
    fn the_gap_between_two_tabs_belongs_to_the_nearer_one() {
        let tabs = strip();
        let (a, b) = (tabs[0].id, tabs[1].id);
        // The gap is x = 102 to 106.
        assert_eq!(slot(&tabs, &[], at(103., 20.)), Some(DropAt::After(a)));
        assert_eq!(slot(&tabs, &[], at(105., 20.)), Some(DropAt::Before(b)));
    }

    #[test]
    fn a_drop_in_a_list_lands_by_the_upper_or_lower_half_of_the_row() {
        let tabs = rows();
        let (a, b, d) = (tabs[0].id, tabs[1].id, tabs[3].id);
        assert_eq!(slot(&tabs, &[], at(100., 105.)), Some(DropAt::Before(a)));
        assert_eq!(slot(&tabs, &[], at(100., 130.)), Some(DropAt::After(a)));
        assert_eq!(slot(&tabs, &[], at(100., 138.)), Some(DropAt::Before(b)));
        assert_eq!(slot(&tabs, &[], at(100., 400.)), Some(DropAt::After(d)));
        assert_eq!(slot(&tabs, &[], at(100., 20.)), Some(DropAt::Before(a)));
    }

    #[test]
    fn tabs_that_are_carried_name_no_place() {
        let tabs = strip();
        let (a, b, c, d) = (tabs[0].id, tabs[1].id, tabs[2].id, tabs[3].id);
        // Over a tab that is carried, the nearest tab that stays names the place.
        assert_eq!(slot(&tabs, &[b], at(150., 20.)), Some(DropAt::After(a)));
        assert_eq!(slot(&tabs, &[b, c], at(250., 20.)), Some(DropAt::Before(d)));
        // With every tab carried there is no place.
        assert_eq!(slot(&tabs, &[a, b, c, d], at(150., 20.)), None);
        assert_eq!(slot(&[], &[], at(150., 20.)), None);
    }

    #[test]
    fn a_grid_of_pinned_tabs_is_dropped_into_along_its_rows() {
        // Two lines of tiles, 4 to a line, each 50 px wide and tall, 8 px apart.
        let tiles: Vec<Placed> = (0..8)
            .map(|index| Placed {
                id: id(index),
                bounds: cell(
                    8. + 58. * (index % 4) as f32,
                    10. + 58. * (index / 4) as f32,
                    50.,
                    50.,
                ),
                axis: Axis::Across,
            })
            .collect();
        // The left half of the second tile of the second line.
        assert_eq!(
            slot(&tiles, &[], at(70., 90.)),
            Some(DropAt::Before(tiles[5].id))
        );
        assert_eq!(
            slot(&tiles, &[], at(105., 40.)),
            Some(DropAt::After(tiles[1].id))
        );
    }

    #[test]
    fn a_press_is_a_drag_once_the_pointer_has_moved_far_enough() {
        let pressed = at(100., 20.);
        assert!(!is_drag(pressed, at(100., 20.)));
        assert!(!is_drag(pressed, at(103., 22.)));
        assert!(!is_drag(pressed, at(104., 20.)));
        assert!(is_drag(pressed, at(105., 20.)));
        assert!(is_drag(pressed, at(100., 14.)));
        assert!(is_drag(pressed, at(103., 24.)));
        assert!(is_drag(pressed, at(500., 400.)));
    }

    #[test]
    fn a_tab_is_taken_out_of_the_strip_beyond_the_reach() {
        let strip = cell(0., 0., 1000., 44.);
        assert!(in_reach(strip, at(500., 20.), false));
        // Above the window and under the strip, up to the reach.
        assert!(in_reach(strip, at(500., -39.), false));
        assert!(in_reach(strip, at(500., 83.), false));
        assert!(!in_reach(strip, at(500., -41.), false));
        assert!(!in_reach(strip, at(500., 85.), false));
        // Beside it, as the sidebar's column lies.
        let column = cell(0., 100., 248., 600.);
        assert!(in_reach(column, at(280., 300.), false));
        assert!(!in_reach(column, at(300., 300.), false));
        assert!(!in_reach(column, at(100., 800.), false));
    }

    /// A tab pulled down out of the strip across the top has left it after a short way, well
    /// before it is far down the toolbar under it; along the strip the reach is the same.
    #[test]
    fn a_tab_pulled_down_from_the_strip_across_the_top_leaves_it_sooner() {
        let strip = cell(0., 0., 1000., 50.);
        assert!(in_reach(strip, at(500., 25.), true));
        assert!(in_reach(strip, at(500., 50. + 17.), true));
        assert!(!in_reach(strip, at(500., 50. + 19.), true));
        assert!(!in_reach(strip, at(500., -19.), true));
        // The same pull in a sidebar's column is still the strip's old reach.
        assert!(in_reach(strip, at(500., 50. + 30.), false));
        // Along the strip, past its ends, the reach is the usual one.
        assert!(in_reach(strip, at(1039., 25.), true));
        assert!(!in_reach(strip, at(1041., 25.), true));
    }

    #[test]
    fn tabs_from_another_window_are_dropped_only_close_to_the_strip() {
        let strip = cell(0., 0., 1000., 44.);
        assert!(over_strip(strip, at(500., 20.)));
        assert!(over_strip(strip, at(500., 55.)));
        assert!(!over_strip(strip, at(500., 60.)));
        assert!(!over_strip(strip, at(500., 300.)));
    }

    #[test]
    fn a_strip_scrolls_towards_the_end_a_tab_is_held_at() {
        // A strip from 100 to 900.
        assert_eq!(scroll_step(500., 100., 900.), 0.);
        assert_eq!(scroll_step(136., 100., 900.), 0.);
        assert!(scroll_step(120., 100., 900.) < 0.);
        assert!(scroll_step(880., 100., 900.) > 0.);
        // Faster the nearer the end, and faster still beyond it, up to a limit.
        assert!(scroll_step(105., 100., 900.) < scroll_step(120., 100., 900.));
        assert!(scroll_step(895., 100., 900.) > scroll_step(870., 100., 900.));
        assert!(scroll_step(40., 100., 900.) < scroll_step(100., 100., 900.));
        assert_eq!(scroll_step(-500., 100., 900.), scroll_step(0., 100., 900.));
        assert_eq!(
            scroll_step(5000., 100., 900.),
            scroll_step(1000., 100., 900.)
        );
        // A strip too short for two edges still has a middle that stays.
        assert_eq!(scroll_step(50., 0., 100.), 0.);
        assert!(scroll_step(5., 0., 100.) < 0.);
    }

    #[test]
    fn the_middle_of_a_tab_aims_at_that_tab_and_its_ends_beside_it() {
        let tabs = strip();
        let (a, b) = (tabs[0].id, tabs[1].id);
        // Tab b lies from x = 106 to 206: its middle 40 px (136 to 176) is over it.
        let over = |x: f32| aim(&tabs, &[], &[], at(x, 20.));
        assert_eq!(over(156.).onto, Some(Onto::Tab(b)));
        assert_eq!(over(137.).onto, Some(Onto::Tab(b)));
        assert_eq!(
            over(120.),
            Aim {
                at: Some(DropAt::Before(b)),
                onto: None
            }
        );
        assert_eq!(
            over(200.),
            Aim {
                at: Some(DropAt::After(b)),
                onto: None
            }
        );
        // In a gap, above the strip or over a carried tab, nothing is over a tab.
        assert_eq!(over(104.).onto, None);
        assert_eq!(aim(&tabs, &[], &[], at(156., -10.)).onto, None);
        assert_eq!(aim(&tabs, &[], &[b], at(156., 20.)).onto, None);
        // Over a list's row, its middle is along its height.
        let rows = rows();
        assert_eq!(
            aim(&rows, &[], &[], at(100., 117.)).onto,
            Some(Onto::Tab(rows[0].id))
        );
        assert_eq!(aim(&rows, &[], &[], at(100., 103.)).onto, None);
        let _ = a;
    }

    #[test]
    fn a_groups_head_takes_the_tabs_whatever_is_near() {
        let tabs = strip();
        let head = PlacedGroup {
            name: "Trip".into(),
            bounds: cell(420., 5., 80., 34.),
        };
        assert_eq!(
            aim(&tabs, std::slice::from_ref(&head), &[], at(450., 20.)),
            Aim {
                at: None,
                onto: Some(Onto::Group("Trip".into()))
            }
        );
        assert_eq!(aim(&tabs, &[head], &[], at(300., 20.)).onto, None);
    }

    #[test]
    fn the_middle_of_a_tab_is_over_that_tab() {
        let tabs = strip();
        assert_eq!(
            slot(&tabs, &[], tabs[2].bounds.center()),
            Some(DropAt::After(tabs[2].id))
        );
    }
}
