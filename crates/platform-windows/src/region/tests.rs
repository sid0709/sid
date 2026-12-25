use super::*;

/// The pixels of `rects`, each once, in an area `width` by `height`.
fn pixels(rects: &[Edges], width: i32, height: i32) -> Vec<bool> {
    let mut seen = vec![false; (width * height) as usize];
    for &[left, top, right, bottom] in rects {
        assert!(left < right && top < bottom, "an empty rectangle");
        for y in top..bottom {
            for x in left..right {
                let pixel = &mut seen[(y * width + x) as usize];
                assert!(!*pixel, "{x}, {y} is in two rectangles");
                *pixel = true;
            }
        }
    }
    seen
}

/// How far the middle of the pixel at `x`, `y` is outside `shape`, as the app's renderer measures it
/// for the edge it blends.
fn outside(shape: &Rounded, x: i32, y: i32) -> f32 {
    let [left, top, right, bottom] = shape.edges.map(|edge| edge as f32);
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
    let across = (left + shape.radius - x).max(x - right + shape.radius);
    let down = (top + shape.radius - y).max(y - bottom + shape.radius);
    across.max(0.).hypot(down.max(0.)) + across.max(down).min(0.) - shape.radius
}

fn at(edges: Edges, radius: f32) -> Rounded {
    Rounded { edges, radius }
}

#[test]
fn a_square_shape_is_one_rectangle_to_its_very_edges() {
    let shape = at([10, 20, 110, 80], 0.);
    for curve in [Curve::Within, Curve::Middle, Curve::Touched] {
        assert_eq!(shape.rects(curve, &[]), [[10, 20, 110, 80]]);
    }
}

/// The corners the app draws are 10, 14, 16 and 20 round, at scales such as 1.25 and 1.5.
#[test]
fn a_corner_keeps_to_the_circle_the_renderer_draws() {
    for radius in [8., 12.5, 17.5, 20., 25., 24.] {
        let shape = at([3, 5, 93, 75], radius);
        for (curve, reach) in [
            (Curve::Within, -0.5),
            (Curve::Middle, 0.),
            (Curve::Touched, 0.5),
        ] {
            let seen = pixels(&shape.rects(curve, &[]), 100, 80);
            for y in 0..80 {
                for x in 0..100 {
                    let outside = outside(&shape, x, y);
                    // On the line itself a pixel may go either way.
                    if (outside - reach).abs() > 0.001 {
                        assert_eq!(
                            seen[(y * 100 + x) as usize],
                            outside < reach,
                            "{curve:?} {radius}: {x}, {y} is {outside} outside"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_radius_past_half_the_height_is_half_the_height() {
    let pill = at([0, 0, 60, 24], 999.);
    assert_eq!(
        pill.rects(Curve::Touched, &[]),
        at([0, 0, 60, 24], 12.).rects(Curve::Touched, &[])
    );
}

/// A page with a card over it: each pixel is the page's or the cut's, and the cut has every pixel the
/// card touches.
#[test]
fn a_cut_takes_out_all_that_the_card_touches_and_no_more() {
    let page = at([0, 0, 200, 150], 20.);
    let card = at([60, 40, 140, 170], 17.5);
    let other = at([10, 60, 50, 90], 8.);
    let whole = pixels(&page.rects(Curve::Within, &[]), 200, 170);
    let left = pixels(&page.rects(Curve::Within, &[card, other]), 200, 170);
    let mut cut = pixels(&card.rects(Curve::Touched, &[]), 200, 170);
    let second = pixels(&other.rects(Curve::Touched, &[]), 200, 170);
    cut.iter_mut()
        .zip(second)
        .for_each(|(pixel, second)| *pixel |= second);
    for (at, whole) in whole.iter().enumerate() {
        assert_eq!(left[at], *whole && !cut[at], "pixel {at}");
    }
}

#[test]
fn a_cut_over_everything_leaves_nothing() {
    let page = at([5, 5, 100, 100], 16.);
    let picture = at([0, 0, 200, 200], 0.);
    assert_eq!(page.rects(Curve::Within, &[picture]), [[0; 4]; 0]);
}

/// Windows takes a region's rectangles from the top down and from left to right, those of one band
/// beside each other.
#[test]
fn the_rectangles_come_in_the_order_windows_takes_them() {
    let page = at([0, 0, 200, 150], 20.);
    let cuts = [at([60, 40, 140, 170], 17.5), at([10, 60, 50, 90], 8.)];
    let rects = page.rects(Curve::Within, &cuts);
    for pair in rects.windows(2) {
        let [one, next] = [pair[0], pair[1]];
        let beside = (one[1], one[3]) == (next[1], next[3]) && one[2] <= next[0];
        assert!(beside || one[3] <= next[1], "{one:?} and then {next:?}");
    }
}

#[test]
fn no_window_is_refused() {
    let form = at([0, 0, 10, 10], 0.);
    assert!(matches!(
        shape(0, (0, 0), form, Curve::Middle, &[]),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(unshape(0), Err(Error::Invalid(_))));
    assert!(matches!(covered(0), Err(Error::Invalid(_))));
}

#[cfg(windows)]
#[test]
fn what_is_seen_of_a_window_is_its_shape() {
    let parent = crate::native::testing::Hidden::window();
    let page = parent.child([30, 40, 230, 190]);
    let whole = vec![[30, 40, 230, 190]];
    assert_eq!(covered(parent.handle()), Ok(whole.clone()));

    // Windows may divide the bands otherwise, so the pixels are what is compared.
    let form = at([30, 40, 230, 190], 20.);
    let card = at([100, 80, 160, 120], 14.);
    shape(page, (30, 40), form, Curve::Within, &[card]).expect("a shape");
    let seen = covered(parent.handle()).expect("the shape");
    let rects = form.rects(Curve::Within, &[card]);
    assert_eq!(pixels(&seen, 240, 200), pixels(&rects, 240, 200));

    let picture = at([0, 0, 400, 300], 0.);
    shape(page, (30, 40), form, Curve::Within, &[picture]).expect("nothing of it");
    assert_eq!(covered(parent.handle()), Ok(Vec::new()));

    unshape(page).expect("all of it");
    assert_eq!(covered(parent.handle()), Ok(whole));
}

/// The lower part of a card: the card's upper corners are above the window.
#[cfg(windows)]
#[test]
fn a_window_at_the_foot_of_a_card_is_round_at_its_foot_alone() {
    let parent = crate::native::testing::Hidden::window();
    let page = parent.child([30, 40, 230, 190]);
    let form = at([30, 0, 230, 190], 16.);
    shape(page, (30, 40), form, Curve::Within, &[]).expect("a shape");
    let seen = pixels(&covered(parent.handle()).expect("the shape"), 240, 200);
    let is_seen = |x: i32, y: i32| seen[(y * 240 + x) as usize];
    assert!(is_seen(30, 40) && is_seen(229, 40), "its upper corners");
    assert!(!is_seen(30, 189) && !is_seen(229, 189), "its lower corners");
    assert!(!is_seen(100, 39), "the card above it");
}
