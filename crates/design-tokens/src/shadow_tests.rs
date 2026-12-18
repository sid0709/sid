//! The canvas's shadows as GPUI takes them.

use gpui::px;

use super::*;

/// GPUI's shader weighs a shadow's samples with a Gaussian whose deviation is the radius it is
/// given (`shadow_fragment`), and CSS blurs with a deviation of half its blur radius. The canvas's
/// blur goes in halved, or every popup has a haze twice as wide as the canvas draws, which the
/// edge of a panel of its own cuts off in a line.
#[test]
fn a_canvas_blur_is_given_to_gpui_as_the_deviation_css_blurs_with() {
    assert_eq!(blur_radius(40.), px(20.));
    assert_eq!(blur_radius(0.), px(0.));
    // The card that hangs from a button: its ring takes no room, then `0 16px 40px`.
    let drawn = shadow(LIGHT.sheet_edge);
    assert_eq!(
        (drawn[0].blur_radius, drawn[0].spread_radius),
        (px(0.), px(1.))
    );
    assert_eq!(
        (drawn[2].offset.y, drawn[2].blur_radius),
        (px(16.), px(20.))
    );
    // Every layer of the edges follows the one rule, in both themes.
    for tokens in [LIGHT, DARK] {
        for layers in [
            tokens.pop_edge,
            tokens.sheet_edge,
            tokens.dialog_edge,
            tokens.pane_edge,
        ] {
            for (layer, drawn) in layers.iter().zip(shadow(layers)) {
                assert_eq!(drawn.blur_radius, px(layer.blur / 2.));
            }
        }
    }
}
