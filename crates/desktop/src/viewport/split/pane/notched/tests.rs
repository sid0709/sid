//! Where the parts of a notched pane stand: the page a margin inside the frame, and the chip in the
//! frame's corner, as wide as the cut the engine is told of.

use browser_core::Tabs;
use engine_cef::Viewport;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, size};

use super::*;
#[cfg(target_os = "macos")]
use crate::viewport::ViewportState;

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} was not drawn"))
}

fn near(actual: Pixels, expected: f32) -> bool {
    (f32::from(actual) - expected).abs() < 0.51
}

/// A pane 400 px wide and 300 tall, with a notch `cut` wide and a stand-in for what its chip holds.
fn draw(cx: &mut VisualTestContext, cut: f32) {
    let id = Tabs::default().open("https://example.com/".into());
    cx.draw(point(px(0.), px(0.)), size(px(400.), px(300.)), |_, _| {
        div().w(px(400.)).h(px(300.)).flex().flex_col().child(
            frame(
                div(),
                card().debug_selector(|| "card".into()),
                chip_shell(id, cut)
                    .debug_selector(|| "chip".into())
                    .child(div().w(px(10.)).h(px(10.))),
            )
            .debug_selector(|| "frame".into()),
        )
    });
}

/// The frame is the whole pane, with no foot under it; the page lies `MARGIN` inside it, and the chip
/// stands in the frame's bottom right corner, as wide as the cut and as tall as the cut is.
#[test]
fn the_page_is_a_margin_inside_its_ring_and_the_chip_stands_in_the_corner() {
    for cut in [notch::CLOSE_ONLY, 120.] {
        let mut app = TestAppContext::single();
        let cx = app.add_empty_window();
        draw(cx, cut);
        let which = format!("cut {cut}");
        let (frame, card, chip) = (bounds(cx, "frame"), bounds(cx, "card"), bounds(cx, "chip"));
        assert!(near(frame.size.height, 300.), "{which}");
        assert!(near(frame.size.width, 400.), "{which}");
        assert!(near(card.origin.x - frame.origin.x, MARGIN), "{which}");
        assert!(near(card.origin.y - frame.origin.y, MARGIN), "{which}");
        assert!(near(card.size.width, 400. - 2. * MARGIN), "{which}");
        assert!(near(card.size.height, 300. - 2. * MARGIN), "{which}");
        assert!(near(chip.right(), 400.), "{which}");
        assert!(near(chip.bottom(), 300.), "{which}");
        assert!(near(chip.size.width, cut), "{which}");
        assert!(near(chip.size.height, notch::HEIGHT), "{which}");
    }
}

/// The engine cuts the page where the chip's notch is: a margin before the chip and above it, which
/// is where the ring goes round the notch.
#[test]
fn the_engine_is_told_to_cut_the_page_where_the_chip_stands() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    draw(cx, 90.);
    let (card, chip) = (bounds(cx, "card"), bounds(cx, "chip"));
    let page = Viewport {
        x: f32::from(card.origin.x).round() as i32,
        y: f32::from(card.origin.y).round() as i32,
        width: f32::from(card.size.width).round() as i32,
        height: f32::from(card.size.height).round() as i32,
        scale: 2.,
    };
    let cut = notch::page_notch(page, 90., MARGIN);
    assert!(near(chip.left(), (cut.x as f32) + MARGIN));
    assert!(near(chip.top(), (cut.y as f32) + MARGIN));
}

/// The two panes' notches are told by the tab each belongs to, and a pane with none gives none.
#[cfg(target_os = "macos")]
#[test]
fn the_viewport_hands_out_each_notch_by_its_tab() {
    let mut tabs = Tabs::default();
    let (left, right) = (
        tabs.open("https://a.example/".into()),
        tabs.open("https://b.example/".into()),
    );
    let page = Viewport {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
        scale: 2.,
    };
    let viewport = ViewportState::default();
    assert!(viewport.notches().is_empty());
    viewport
        .split_bounds
        .set([(Some(left), Some(page)), (Some(right), Some(page))]);
    let cut = notch::page_notch(page, 34., MARGIN);
    viewport.split_notches.set([Some(cut), None]);
    assert_eq!(viewport.notches(), vec![(left, cut)]);
    viewport.split_notches.set([None, Some(cut)]);
    assert_eq!(viewport.notches(), vec![(right, cut)]);
}
