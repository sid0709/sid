use cocoa::foundation::{NSPoint, NSRect, NSSize};

use super::geometry::*;
use super::mask::{self, Local};
use crate::{Notch, OverlayRect, Viewport};

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

#[test]
fn a_rectangle_keeps_whole_points_at_its_edges() {
    let rounded = on_whole_points(rect(10.4, 20.6, 100.3, 50.2));
    // The left edge 10.4 and the right edge 110.7 round to 10 and 111.
    assert_eq!(as_tuple(rounded), (10.0, 21.0, 101.0, 50.0));
    // Both edges are rounded, not the size, so neighbours still meet.
    let right = on_whole_points(rect(110.7, 20.6, 40.0, 50.2));
    assert_eq!(as_tuple(right), (111.0, 21.0, 40.0, 50.0));
}

#[test]
fn the_hole_is_measured_from_the_pages_bottom_left() {
    let viewport = Viewport {
        x: 0,
        y: 100,
        width: 800,
        height: 600,
        scale: 2.0,
    };
    let overlay = OverlayRect {
        x: 700,
        y: 120,
        width: 90,
        height: 40,
        radius: 8,
    };
    let hole = hole_in(viewport, overlay);
    assert_eq!(as_tuple(hole), (700.0, 540.0, 90.0, 40.0));
}

#[test]
fn only_a_page_wholly_left_of_the_window_is_parked() {
    let at = |x| Viewport {
        x,
        y: 0,
        width: 800,
        height: 600,
        scale: 1.0,
    };
    assert!(is_parked(at(-801)));
    assert!(is_parked(at(-800)));
    assert!(!is_parked(at(-799)));
    assert!(!is_parked(at(0)));
    assert!(!is_parked(at(240)));
}

#[test]
fn the_page_takes_the_mouse_only_when_shown_with_nothing_of_sids_over_it() {
    assert!(!ignores_mouse(false, false));
    // A form or menu of Sid's over the page: its clicks are Sid's, not the page's.
    assert!(ignores_mouse(false, true));
    assert!(ignores_mouse(true, false));
    assert!(ignores_mouse(true, true));
}

/// A window 800 wide and 600 tall, from its bottom left, as its layer is.
fn window() -> NSRect {
    rect(0., 0., 800., 600.)
}

fn at(x: f64, y: f64) -> NSPoint {
    NSPoint::new(x, y)
}

#[test]
fn a_notch_is_measured_from_the_pages_top_left() {
    let viewport = Viewport {
        x: 100,
        y: 200,
        width: 800,
        height: 600,
        scale: 2.0,
    };
    let notch = Notch {
        x: 780,
        y: 740,
        radius: 12,
        ear: 6,
    };
    assert_eq!(
        Local::of(viewport, notch),
        Local {
            left: 680.,
            top: 540.,
            radius: 12.,
            ear: 6.
        }
    );
}

#[test]
fn a_notch_takes_the_pages_bottom_right_corner_and_leaves_the_rest() {
    // The cut starts 700 in and 560 down: from there to the corner, which is 100 wide and 40 tall.
    let notch = Some(Local {
        left: 700.,
        top: 560.,
        radius: 10.,
        ear: 0.,
    });
    let shows = |x, y| mask::shows(window(), None, notch, None, at(x, y));
    assert!(!shows(750., 20.), "the middle of the cut");
    assert!(!shows(799., 1.), "the corner itself");
    assert!(shows(750., 100.), "above the cut");
    assert!(shows(600., 20.), "left of the cut");
    assert!(shows(5., 5.), "the other corners are the page's");
    // The cut's top left corner is round: a point that is in the square of it, but outside the
    // circle that rounds it, is the page's.
    assert!(shows(701., 39.), "outside the round corner");
    assert!(!shows(705., 35.), "inside it");
}

#[test]
fn a_hole_over_the_page_is_cut_as_before_and_a_page_with_neither_is_whole() {
    let hole = Some((rect(100., 100., 50., 50.), 4.));
    assert!(!mask::shows(window(), hole, None, None, at(120., 120.)));
    assert!(mask::shows(window(), hole, None, None, at(300., 300.)));
    assert!(mask::shows(window(), None, None, None, at(120., 120.)));
}

#[test]
fn a_hole_and_a_notch_that_overlap_take_out_what_each_takes_and_the_page_shows_nowhere_else() {
    let notch = Some(Local {
        left: 700.,
        top: 560.,
        radius: 10.,
        ear: 0.,
    });
    // A menu that stands over the notch's top left, as one opened from the chip does.
    let hole = Some((rect(680., 10., 60., 60.), 6.));
    let shows = |x, y| mask::shows(window(), hole, notch, None, at(x, y));
    assert!(!shows(720., 20.), "where both are");
    assert!(!shows(690., 50.), "the hole alone");
    assert!(!shows(760., 20.), "the cut alone");
    assert!(shows(600., 300.), "elsewhere");
    assert!(shows(750., 300.), "above both");
}

#[test]
fn the_page_is_round_where_the_cut_meets_its_right_and_bottom_edges() {
    // The cut starts 700 in and 560 down. Its two ears have a radius of 10: the page's corner at
    // the right edge, above the cut, is round, and so is the one at the bottom, left of it.
    let notch = Some(Local {
        left: 700.,
        top: 560.,
        radius: 10.,
        ear: 10.,
    });
    let shows = |x, y| mask::shows(window(), None, notch, None, at(x, y));
    // Above the cut, by the right edge: the square corner is out, a point inside the curve is in.
    assert!(!shows(799., 41.), "the square corner by the right edge");
    assert!(shows(795., 45.), "inside the curve");
    assert!(shows(780., 60.), "well above the cut");
    // Left of the cut, by the bottom edge.
    assert!(!shows(699., 1.), "the square corner by the bottom edge");
    assert!(shows(695., 5.), "inside the curve");
    assert!(shows(680., 20.), "well left of the cut");
    // The cut itself is still cut.
    assert!(!shows(750., 20.));
}

#[test]
fn a_card_that_stays_over_the_page_is_cut_with_and_without_a_form_beside_it() {
    let card = Some((rect(440., 16., 344., 120.), 20.));
    let shows = |hole, point| mask::shows(window(), hole, None, card, point);
    assert!(!shows(None, at(600., 60.)), "the card");
    assert!(shows(None, at(300., 60.)), "beside the card");
    assert!(shows(None, at(600., 300.)), "above the card");
    // A tip over the toolbar's side of the page leaves both cut.
    let tip = Some((rect(10., 500., 100., 30.), 6.));
    assert!(!shows(tip, at(600., 60.)));
    assert!(!shows(tip, at(50., 515.)));
    // Something of Sid's over the card: its hole is the only one there, and what the two would
    // share does not show the page again.
    let menu = Some((rect(400., 60., 200., 200.), 8.));
    assert!(!shows(menu, at(500., 100.)), "where both are");
    assert!(!shows(menu, at(450., 200.)), "the menu alone");
    assert!(shows(menu, at(700., 30.)), "the card behind the menu goes");
}
