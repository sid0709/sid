//! What the window draws over the page. The page's native view covers what the window draws, so the
//! view is cut open where a card, a menu or a hint stands. Its shadows still fall on the page
//! beside the cut: on Windows they are drawn over it there (`window/shade.rs`).

use std::{cell::Cell, rc::Rc};

use engine_cef::OverlayRect;
use gpui::{BoxShadow, IntoElement, Rgba, canvas, prelude::*};
use platform_windows::shade::Shadow;

/// Where something is drawn over the page.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) struct Cut {
    /// Where the page is cut open for it.
    pub(crate) place: OverlayRect,
    /// The shadows round it, in the window's pixels.
    pub(crate) shadows: [Option<Shadow>; 2],
    /// How many of the window's pixels a point is.
    pub(crate) scale: f32,
}

/// Where the window keeps a cut: what draws over the page says there where it is.
pub(crate) type Opening = Rc<Cell<Option<Cut>>>;

/// Cuts the page's view open where the element holding this is drawn, with its corners `radius`
/// round, so that it shows over the page. `shadows` are those the element is drawn with.
pub(crate) fn capture(
    opening: Opening,
    radius: i32,
    shadows: &[BoxShadow],
) -> impl IntoElement + use<> {
    debug_assert!(shadows.len() <= 2, "a cut keeps two shadows");
    let shadows = [shadows.first().cloned(), shadows.get(1).cloned()];
    canvas(
        move |bounds, window, _| {
            let scale = window.scale_factor();
            opening.set(Some(Cut {
                place: OverlayRect::at(super::points(bounds), radius, scale),
                shadows: shadows.map(|shadow| Some(in_pixels(&shadow?, scale))),
                scale,
            }));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// A shadow as GPUI is given it, in the pixels of a window `scale` times as fine.
pub(crate) fn in_pixels(shadow: &BoxShadow, scale: f32) -> Shadow {
    let color = Rgba::from(shadow.color);
    Shadow {
        down: f32::from(shadow.offset.y) * scale,
        sigma: f32::from(shadow.blur_radius) * scale,
        spread: f32::from(shadow.spread_radius) * scale,
        color: [color.r, color.g, color.b, color.a],
    }
}

#[cfg(test)]
mod tests {
    use design_tokens::{LIGHT, shadow};
    use gpui::{TestAppContext, div, point, px, size};

    use super::*;

    /// A card's cut is where it was drawn, with the shadows it was given.
    #[test]
    fn a_card_says_where_the_page_is_cut_open_and_what_falls_on_it() {
        let mut app = TestAppContext::single();
        let cx = app.add_empty_window();
        let opening = Opening::default();
        let cut = opening.clone();
        cx.draw(
            point(px(0.), px(0.)),
            size(px(400.), px(300.)),
            move |_, _| {
                div().size_full().child(
                    div()
                        .absolute()
                        .left(px(40.))
                        .top(px(30.))
                        .w(px(200.))
                        .h(px(100.))
                        .child(capture(cut, 14, &shadow(LIGHT.shadow_pop))),
                )
            },
        );
        let cut = opening.get().expect("a cut");
        let place = cut.place;
        assert_eq!(
            (place.x, place.y, place.width, place.height, place.radius),
            (40, 30, 200, 100, 14)
        );
        // The test's window has two pixels to a point.
        let scale = cut.scale;
        #[cfg(target_os = "windows")]
        assert_eq!(
            place.pixels,
            [40., 30., 240., 130.].map(|edge| (edge * scale) as i32)
        );
        let [near, far] = LIGHT.shadow_pop else {
            panic!("a menu has two shadows");
        };
        for (layer, drawn) in [near, far].into_iter().zip(cut.shadows) {
            let drawn = drawn.expect("a shadow");
            assert_eq!(drawn.down, layer.y * scale);
            // CSS's blur is two deviations.
            assert_eq!(drawn.sigma, layer.blur / 2. * scale);
            assert!((drawn.color[3] - layer.color.a).abs() < 1e-6);
            assert!((drawn.color[2] - layer.color.b).abs() < 1e-3);
        }
    }
}
