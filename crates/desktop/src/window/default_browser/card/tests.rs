//! The card stands in the page's bottom right corner with everything inside it, in both languages
//! and both themes, and is offered only where there is something to ask.

use gpui::{Bounds, Pixels, Render, TestAppContext, VisualTestContext, div, prelude::*, px};

use super::*;
use crate::{lively, locale};

struct Page(Palette);

impl Render for Page {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let nothing = || -> Press { Box::new(|_, _, _| {}) };
        div().size_full().flex().child(
            div()
                .relative()
                .flex_1()
                .child(card(
                    self.0,
                    div().into_any_element(),
                    Presses {
                        never: nothing(),
                        make: nothing(),
                        close: nothing(),
                    },
                ))
                .debug_selector(|| "page".into()),
        )
    }
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} was not drawn"))
}

fn within(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.top() >= outer.top()
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

#[test]
fn sid_offers_itself_only_where_it_is_known_not_to_be_the_default() {
    assert!(offered(Some(false), false, false));
    // Not known yet, or it is the default already.
    assert!(!offered(None, false, false));
    assert!(!offered(Some(true), false, false));
    // Said never to ask, or passed over since Sid started.
    assert!(!offered(Some(false), true, false));
    assert!(!offered(Some(false), false, true));
}

fn stands_whole(cx: &mut TestAppContext, palette: Palette) {
    let (_, cx) = cx.add_window_view(|_, _| Page(palette));
    cx.run_until_parked();
    let page = bounds(cx, "page");
    let card = bounds(cx, "default-browser-card");
    assert_eq!(card.size.width, prompt::WIDTH);
    assert_eq!(page.right() - card.right(), prompt::MARGIN);
    assert_eq!(page.bottom() - card.bottom(), prompt::MARGIN);
    for part in [
        "default-browser-tile",
        "default-browser-title",
        "default-browser-why",
        "default-browser-never",
        "default-browser-make",
        "default-browser-close",
    ] {
        assert!(within(bounds(cx, part), card), "{part} leaves the card");
    }
    let why = bounds(cx, "default-browser-why");
    let never = bounds(cx, "default-browser-never");
    let make = bounds(cx, "default-browser-make");
    // The two ways out stand under the words, apart, the button at the card's inner edge.
    assert!(never.top() >= why.bottom());
    assert!(make.top() >= why.bottom());
    assert!(never.right() < make.left(), "the link runs into the button");
    assert_eq!(card.right() - make.right(), prompt::PAD);
    // The cross does not stand on the title's words.
    let title = bounds(cx, "default-browser-title");
    let close = bounds(cx, "default-browser-close");
    assert!(title.right() - px(24.) <= close.left());
}

#[gpui::test]
fn the_card_holds_all_of_itself_in_the_pages_bottom_right_corner(cx: &mut TestAppContext) {
    for korean in [false, true] {
        for palette in [lively::LIGHT, lively::DARK] {
            let ((), missing) = locale::testing::drawn_in(korean, || stands_whole(cx, palette));
            assert!(missing.is_empty(), "no Korean for {missing:?}");
        }
    }
}
