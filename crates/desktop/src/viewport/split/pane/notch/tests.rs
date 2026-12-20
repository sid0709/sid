use super::*;

type Outline = Vec<(f32, f32)>;

/// Whether the closed outline has the point inside it.
fn holds(outline: &[(f32, f32)], (x, y): (f32, f32)) -> bool {
    let mut inside = false;
    let mut before = *outline.last().unwrap();
    for &now in outline {
        if (now.1 > y) != (before.1 > y)
            && x < (before.0 - now.0) * (y - now.1) / (before.1 - now.1) + now.0
        {
            inside = !inside;
        }
        before = now;
    }
    inside
}

/// How far the point is from the closed outline.
fn distance(outline: &[(f32, f32)], (x, y): (f32, f32)) -> f32 {
    let mut least = f32::MAX;
    let mut before = *outline.last().unwrap();
    for &now in outline {
        let (dx, dy) = (now.0 - before.0, now.1 - before.1);
        let along = (((x - before.0) * dx + (y - before.1) * dy) / (dx * dx + dy * dy).max(1e-6))
            .clamp(0., 1.);
        least = least.min((x - before.0 - along * dx).hypot(y - before.1 - along * dy));
        before = now;
    }
    least
}

/// The ring and the page of a frame 400 wide and 300 tall with a cut 34 wide, as the pane draws
/// them: the frame's corners 20 round, the ring 2 wide and the page 4 in.
fn ring_and_page() -> (Outline, Outline) {
    (
        outline(400., 300., 34., 20., 1.),
        outline(400., 300., 34., 20., 4.),
    )
}

#[test]
fn the_ring_goes_in_round_the_cut_and_keeps_the_rest_of_the_frame() {
    let (ring, _) = ring_and_page();
    // The cut is 34 wide and 28 tall at the bottom right: from 366 in and 272 down.
    assert!(!holds(&ring, (390., 290.)), "the middle of the cut");
    assert!(!holds(&ring, (370., 275.)), "the cut's top left");
    assert!(holds(&ring, (390., 260.)), "above the cut");
    assert!(holds(&ring, (350., 290.)), "left of the cut");
    assert!(holds(&ring, (200., 150.)), "the middle of the frame");
    // The frame's corners are round, and it keeps its own edges.
    assert!(!holds(&ring, (1., 1.)), "the top left corner");
    assert!(!holds(&ring, (1., 299.)), "the bottom left corner");
    assert!(holds(&ring, (10., 10.)));
    assert!(
        ring.iter()
            .all(|&(x, y)| (0. ..=400.).contains(&x) && (0. ..=300.).contains(&y))
    );
}

#[test]
fn the_page_is_the_same_distance_inside_the_ring_all_the_way_round() {
    let (ring, page) = ring_and_page();
    // The ring is drawn 1 in from the frame's edge (the middle of its 2) and the page 4 in: 3 apart,
    // on the straight edges, on the frame's corners and round the cut, where the outline goes the
    // other way.
    for &point in &page {
        assert!(holds(&ring, point), "{point:?} is inside the ring");
        let apart = distance(&ring, point);
        assert!(
            (apart - 3.).abs() < 0.2,
            "{point:?} is {apart} from the ring"
        );
    }
}

#[test]
fn the_engine_cuts_the_page_where_its_outline_does() {
    // The page is the frame less the margin all round: 392 by 292, at (104, 204) in the window.
    let page = Viewport {
        x: 104,
        y: 204,
        width: 392,
        height: 292,
        scale: 2.,
    };
    let notch = page_notch(page, 34., 4.);
    assert_eq!(
        notch,
        Notch {
            x: 462,
            y: 468,
            radius: 14,
            ear: 6
        }
    );
    // In the frame (at (100, 200)) that is 362 in and 268 down, where the page's outline has the
    // cut's left edge and the concave corner's top: its edge is at 366 less the margin, and it runs
    // from 268 + 10 down.
    let (_, outline) = ring_and_page();
    let (left, top) = ((notch.x - 100) as f32, (notch.y - 200) as f32);
    assert_eq!((left, top), (362., 268.));
    assert!(
        outline
            .iter()
            .any(|&(x, y)| (x - left).abs() < 0.01 && (y - (top + 14.)).abs() < 0.01),
        "the end of the concave corner is on the cut's left edge"
    );
}

#[test]
fn the_cut_is_as_wide_as_its_chip_and_never_more_than_the_frame_allows() {
    // A × alone.
    assert_eq!(width(None, 400.), CLOSE_ONLY);
    // A name 80 wide, with the mark and the × round it.
    assert_eq!(width(Some(80.), 400.), BESIDE_NAME + 80.);
    assert_eq!(width(Some(80.2), 400.), BESIDE_NAME + 81.);
    assert_eq!(width(Some(0.), 400.), BESIDE_NAME);
    // A name too long for the frame: the cut leaves 40 of it.
    assert_eq!(width(Some(500.), 400.), 360.);
    // A frame too narrow for anything: the × alone is what fits.
    assert_eq!(width(Some(500.), 50.), CLOSE_ONLY);
}
