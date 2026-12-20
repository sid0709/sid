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

/// A target over tab `index` of the strip, or over a run of them as a group.
fn tab_target(tabs: &[Placed], index: usize) -> Target {
    Target {
        onto: Onto::Tab(tabs[index].id),
        bounds: tabs[index].bounds,
        axis: Axis::Across,
        ends: None,
    }
}

#[test]
fn the_middle_half_of_a_tab_with_no_group_groups_and_the_rest_moves() {
    let tabs = strip();
    let b = tabs[1].id;
    let targets = [tab_target(&tabs, 1)];
    // Tab b lies from x = 106 to 206: its middle half is 131 to 181.
    let center = |x: f32| aim(&tabs, &targets, &[], at(x, 20.));
    assert_eq!(center(156.).onto, Some(Onto::Tab(b)));
    assert_eq!(center(131.).onto, Some(Onto::Tab(b)));
    assert_eq!(center(181.).onto, Some(Onto::Tab(b)));
    assert_eq!(
        center(120.),
        Aim {
            at: Some(DropAt::Before(b)),
            onto: None
        }
    );
    assert_eq!(
        center(195.),
        Aim {
            at: Some(DropAt::After(b)),
            onto: None
        }
    );
    // Far above the strip nothing is grouped with.
    assert_eq!(aim(&tabs, &targets, &[], at(156., -60.)).onto, None);
}

#[test]
fn over_a_group_the_middle_half_joins_it_and_the_ends_go_outside_it() {
    let tabs = strip();
    let (c, d) = (tabs[2].id, tabs[3].id);
    // A group of c and d with its label before them: from x = 190 to 414.
    let group = Target {
        onto: Onto::Group("Trip".into()),
        bounds: cell(190., 5., 224., 34.),
        axis: Axis::Across,
        ends: Some((c, d)),
    };
    let center = |x: f32| aim(&tabs, std::slice::from_ref(&group), &[], at(x, 20.));
    assert_eq!(center(302.).onto, Some(Onto::Group("Trip".into())));
    assert_eq!(
        center(200.),
        Aim {
            at: Some(DropAt::Before(c)),
            onto: None
        }
    );
    assert_eq!(
        center(405.),
        Aim {
            at: Some(DropAt::After(d)),
            onto: None
        }
    );
}

#[test]
fn a_list_groups_along_the_rows_height() {
    let rows = rows();
    let target = Target {
        onto: Onto::Tab(rows[1].id),
        bounds: rows[1].bounds,
        axis: Axis::Down,
        ends: None,
    };
    // Row 1 lies from y = 136 to 170: its middle half is 144.5 to 161.5.
    let center = |y: f32| aim(&rows, std::slice::from_ref(&target), &[], at(100., y));
    assert_eq!(center(153.).onto, Some(Onto::Tab(rows[1].id)));
    assert_eq!(
        center(140.),
        Aim {
            at: Some(DropAt::Before(rows[1].id)),
            onto: None
        }
    );
}

#[test]
fn the_middle_of_a_tab_is_over_that_tab() {
    let tabs = strip();
    assert_eq!(
        slot(&tabs, &[], tabs[2].bounds.center()),
        Some(DropAt::After(tabs[2].id))
    );
}
