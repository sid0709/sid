//! Where the parts of a pane stand: the page a margin inside its ring, and the foot with the chip
//! under the ring.

use browser_core::Tabs;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, size};

use super::*;
use crate::lively::LIGHT;

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} was not drawn"))
}

fn near(actual: Pixels, expected: f32) -> bool {
    (f32::from(actual) - expected).abs() < 0.51
}

/// A pane 400 px wide and 300 tall, with a stand-in for what the chip holds.
fn draw(cx: &mut VisualTestContext, in_front: bool) {
    let id = Tabs::default().open("https://example.com/".into());
    cx.draw(point(px(0.), px(0.)), size(px(400.), px(300.)), |_, _| {
        div()
            .w(px(400.))
            .h(px(300.))
            .flex()
            .flex_col()
            .child(
                framed(
                    card(LIGHT).debug_selector(|| "card".into()),
                    in_front,
                    LIGHT,
                )
                .debug_selector(|| "frame".into()),
            )
            .child(
                foot(
                    chip_shell(id, in_front, LIGHT)
                        .debug_selector(|| "chip".into())
                        .child(div().w(px(100.)).h(px(10.))),
                )
                .debug_selector(|| "foot".into()),
            )
    });
}

/// The page lies `MARGIN` inside the frame, the foot is `FOOT` tall under it, and the chip hangs
/// from the frame's foot with `CHIP_INSET` left to its right: the same on the pane in front and on
/// the other, so that the pages do not move as the panes change places.
#[test]
fn the_page_is_a_margin_inside_its_ring_and_the_chip_hangs_under_it() {
    for in_front in [true, false] {
        let mut app = TestAppContext::single();
        let cx = app.add_empty_window();
        draw(cx, in_front);
        let which = format!("in front: {in_front}");
        let (frame, card, foot, chip) = (
            bounds(cx, "frame"),
            bounds(cx, "card"),
            bounds(cx, "foot"),
            bounds(cx, "chip"),
        );
        assert!(near(frame.size.height, 300. - FOOT), "{which}");
        assert!(near(frame.size.width, 400.), "{which}");
        assert!(near(card.origin.x - frame.origin.x, MARGIN), "{which}");
        assert!(near(card.origin.y - frame.origin.y, MARGIN), "{which}");
        assert!(near(card.size.width, 400. - 2. * MARGIN), "{which}");
        assert!(near(card.size.height, 300. - FOOT - 2. * MARGIN), "{which}");
        // The foot is under the frame, and the chip is as tall as it and hangs from the frame's
        // edge, at the foot's right end less the inset.
        assert!(near(foot.origin.y, 300. - FOOT), "{which}");
        assert!(near(foot.size.height, FOOT), "{which}");
        assert!(near(chip.origin.y, 300. - FOOT), "{which}");
        assert!(near(chip.size.height, FOOT), "{which}");
        assert!(near(chip.right(), 400. - CHIP_INSET), "{which}");
    }
}

/// The ring's corners are round the page's, which are the page's own with the margin added.
#[test]
fn the_ring_is_concentric_with_the_page() {
    assert_eq!(frame_radius(), f32::from(sizes::RADIUS) + MARGIN);
    assert_eq!(frame_radius(), 20.);
}
