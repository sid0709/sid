//! The line a card draws inside its own edge where the page's view covers its ring: it has to
//! show on a card that stands on a page of the card's own colour.

use gpui::Rgba;

use super::*;

/// The colour as `0xRRGGBB`.
fn rgb_of(color: Rgba) -> u32 {
    let channel = |value: f32| (value * 255.).round() as u32;
    (channel(color.r) << 16) | (channel(color.g) << 8) | channel(color.b)
}

/// WCAG's contrast between two opaque colours.
fn contrast(a: Rgba, b: Rgba) -> f32 {
    let luminance = |color: Rgba| {
        let linear = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    };
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn the_edge_over_the_page_is_the_fields_ring_in_the_hairlines_blue() {
    // The hairlines' blue at .18 in light; in dark the pale blue at 1.15 times that, as every hairline.
    assert_eq!(rgb_of(LIGHT.overlay_edge), 0x053659);
    assert!((LIGHT.overlay_edge.a - 0.18).abs() < 1e-6);
    assert_eq!(rgb_of(DARK.overlay_edge), 0xE1EBF5);
    assert!((DARK.overlay_edge.a - LIGHT.overlay_edge.a * 1.15).abs() < 5e-4);
    // It is stronger than the strongest hairline, which a ring of the canvas's `.08` is far from.
    for tokens in [LIGHT, DARK] {
        assert!(tokens.overlay_edge.a > tokens.hairline_strong.a);
    }
}

#[test]
fn the_edge_over_the_page_shows_on_a_card_that_stands_on_its_own_colour() {
    for (tokens, wanted) in [(LIGHT, 1.3), (DARK, 1.5)] {
        let line = over(tokens.card, tokens.overlay_edge);
        let ring = over(tokens.card, tokens.pop_edge[0].color);
        let seen = contrast(tokens.card, line);
        assert!(seen >= wanted, "{seen} against {wanted}");
        // The ring the canvas draws outside the card, which the page's view covers anyway, was
        // far fainter than this.
        assert!(seen > contrast(tokens.card, ring) + 0.1);
    }
}
