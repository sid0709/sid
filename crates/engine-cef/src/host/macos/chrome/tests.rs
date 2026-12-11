use cocoa::foundation::{NSPoint, NSRect, NSSize};

use super::geometry::*;
use crate::{OverlayRect, Viewport};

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
