//! What a card that stands over the page draws: its shadows, and its edge inside the cut.

use design_tokens::{DARK, LIGHT};
use gpui::{
    AnyElement, Bounds, Pixels, Render, TestAppContext, VisualTestContext, div, prelude::*, px,
};

use super::*;
use crate::lively;

struct Harness(Box<dyn Fn() -> AnyElement>);

impl Render for Harness {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        (self.0)()
    }
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} was not drawn"))
}

/// A card 240 wide and `height` high as the content of a popup, in a window with room round it.
fn popup(over_page: bool, height: f32, room: Option<f32>) -> AnyElement {
    let content = div()
        .w(px(240.))
        .h(px(height))
        .debug_selector(|| "card".into())
        .into_any_element();
    let card = if over_page {
        lifted_over_page(Popup::TabSearch, lively::LIGHT, room, [content])
    } else {
        lifted(Popup::TabSearch, lively::LIGHT, room, [content])
    };
    div()
        .p(px(40.))
        .child(div().w(px(240.)).child(card))
        .into_any_element()
}

#[test]
fn the_edge_of_a_popup_is_its_ring_and_then_its_shadows() {
    let popups = [
        Popup::TabSearch,
        Popup::Profile,
        Popup::Extensions,
        Popup::Shields,
        Popup::Proxy,
        Popup::Downloads,
        Popup::Bookmarks,
        Popup::History,
        Popup::More,
        Popup::Page,
        Popup::TaskManager,
    ];
    for tokens in [LIGHT, DARK] {
        for popup in popups {
            let layers = layers(popup, tokens);
            // The ring is a hairline that takes no room: grown by a point, not blurred, not moved.
            assert_eq!(
                (layers[0].y, layers[0].blur, layers[0].spread),
                (0., 0., 1.),
                "{popup:?}"
            );
            let whole = edge(popup, tokens);
            let shadows = shadows_over_page(popup, tokens);
            assert_eq!(whole.len(), layers.len(), "{popup:?}");
            // Over the page what is left of it is the shadows, every one of them blurred.
            assert_eq!(shadows, whole[1..], "{popup:?}");
            assert!(
                shadows.iter().all(|shadow| shadow.blur_radius > px(0.)),
                "{popup:?}"
            );
        }
    }
}

#[test]
fn a_card_over_the_page_draws_its_edge_over_all_of_itself() {
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Harness(Box::new(|| popup(true, 120., None))));
    let card = bounds(cx, "card");
    let edge = bounds(cx, "popup-edge");
    assert_eq!(edge, card);
    assert_eq!(card.size.width, px(240.));
    assert_eq!(card.size.height, px(120.));
}

#[test]
fn the_edge_stays_at_the_cards_edge_where_its_content_scrolls() {
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Harness(Box::new(|| popup(true, 400., Some(200.)))));
    // The content is 400 high and the card 200: the line is round the card, not round the content,
    // which would take it off with the scroll.
    let card = bounds(cx, "card");
    let edge = bounds(cx, "popup-edge");
    assert_eq!(card.size.height, px(400.));
    assert_eq!((edge.size.width, edge.size.height), (px(240.), px(200.)));
    assert_eq!(edge.origin, card.origin);
}

#[test]
fn a_card_that_the_page_does_not_cover_keeps_its_ring_and_adds_no_line() {
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Harness(Box::new(|| popup(false, 120., None))));
    bounds(cx, "card");
    assert!(cx.debug_bounds("popup-edge").is_none());
}
