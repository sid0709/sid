//! The parts' layout and motion: a card holds every line its words wrap to at any width, a page
//! scrolls rather than squeezing its cards, a switch slides from where it was, and a transition
//! runs its course on its curve, or not at all with less motion.

use std::time::{Duration, Instant};

use design_tokens::{LIGHT, motion as tokens_motion, page, row, switch, text};
use gpui::{
    AnyElement, Bounds, Pixels, Render, ScrollHandle, TestAppContext, VisualTestContext, div,
    prelude::*, px,
};

use crate::{
    Card, Page, Reveal, Row, SectionHead, Shot, Switch, Ui,
    motion::{QUICK, SLIDE, Transition, mix, over},
};

fn ui() -> Ui {
    Ui::new(LIGHT, text::FAMILY)
}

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

/// The test's text is 0.6 of its size a character: this detail runs to three lines in a card
/// 740 wide.
const DETAIL: &str = "Hold the right mouse button and drag the mouse to go back, forward, or open and close a tab. A plain right click still opens the page menu. The page shows the path of the mouse while you drag.";

/// A window `width` wide: a list of sections, and a page beside it with a section's head and a
/// card of `cards` rows, the first with the long detail and a switch.
fn settings(width: f32, cards: usize) -> AnyElement {
    let ui = ui();
    let mut page = Page::new("page").child(SectionHead::new(ui, "Mouse Gestures").line("Drag."));
    for index in 0..cards {
        let row = Row::new(ui, "Mouse gestures")
            .detail(DETAIL)
            .control(Switch::new(ui, ("switch", index), true));
        let row = div().flex().flex_col().child(row);
        let card = Card::new(ui).row(if index == 0 {
            row.debug_selector(|| "row".into())
        } else {
            row
        });
        let card = div().flex().flex_col().child(card);
        page = page.child(match index {
            0 => card.debug_selector(|| "card".into()),
            _ if index == cards - 1 => card.debug_selector(|| "last-card".into()),
            _ => card,
        });
    }
    div()
        .w(px(width))
        .h(px(600.))
        .relative()
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .child(div().w(px(250.)).h_full().flex_none())
                .child(page),
        )
        .into_any_element()
}

#[test]
fn a_card_holds_every_line_its_words_wrap_to_at_any_width() {
    for width in (520..1500).step_by(20) {
        let mut app = TestAppContext::single();
        let (_, cx) =
            app.add_window_view(move |_, _| Harness(Box::new(move || settings(width as f32, 1))));
        let card = bounds(cx, "card");
        let row_ = bounds(cx, "row");
        assert_eq!(
            card.size.height, row_.size.height,
            "at {width}: {card:?} {row_:?}"
        );
        // The words wrap to more than one line, and the row is that tall.
        let one_line = text::LABEL.line_height + row::TEXT_GAP + text::DETAIL.line_height;
        assert!(
            row_.size.height > one_line + row::PAD_Y * 2.,
            "at {width}: {row_:?}"
        );
        assert!(card.size.width <= page::MAX_WIDTH - page::PAD_X * 2.);
    }
}

#[test]
fn a_page_scrolls_rather_than_squeezing_its_cards() {
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Harness(Box::new(|| settings(1100., 8))));
    let first = bounds(cx, "card");
    let last = bounds(cx, "last-card");
    // Every card is as tall as the first, and the last runs past the window's bottom.
    assert_eq!(last.size.height, first.size.height);
    assert!(last.bottom() > px(600.), "{last:?}");
}

struct Toggle {
    on: bool,
}

impl Render for Toggle {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(Switch::new(ui(), "switch", self.on))
    }
}

#[test]
fn a_switch_slides_from_where_it_was_and_settles_where_it_goes() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Toggle { on: false });
    let off = bounds(cx, "switch-knob");
    assert_eq!(off.origin.x, switch::INSET);
    view.update(cx, |toggle, cx| {
        toggle.on = true;
        cx.notify();
    });
    // Just turned, the knob has not jumped: it starts where it was.
    let turned = bounds(cx, "switch-knob");
    assert!(turned.origin.x - off.origin.x < px(1.), "{turned:?}");
    std::thread::sleep(switch::SLIDE + Duration::from_millis(40));
    cx.update(|window, _| window.refresh());
    let on = bounds(cx, "switch-knob");
    assert_eq!(on.origin.x - off.origin.x, switch::TRAVEL);
}

#[test]
fn a_transition_runs_its_course_on_its_curve() {
    let start = Instant::now();
    let mut moving = Transition::at(false);
    assert_eq!(moving.sample_with(start, SLIDE, false), (0., false));
    moving.turn(true, start, SLIDE);
    let (at_start, moves) = moving.sample_with(start, SLIDE, false);
    assert!(moves && at_start.abs() < 1e-6, "{at_start}");
    let half = start + switch::SLIDE / 2;
    let (there, still) = moving.sample_with(half, SLIDE, false);
    assert!(
        still && (there - tokens_motion::ease(0.5)).abs() < 1e-3,
        "{there}"
    );
    assert_eq!(
        moving.sample_with(start + switch::SLIDE, SLIDE, false),
        (1., false)
    );
    // Turned back half way, it goes back from where it is, not from the end.
    moving.turn(false, half, SLIDE);
    let (back, _) = moving.sample_with(half, SLIDE, false);
    assert!((back - there).abs() < 1e-3, "{back} {there}");
    // With less motion it is already where it goes.
    let mut calm = Transition::at(false);
    calm.turn(true, start, QUICK);
    assert_eq!(calm.sample_with(start, QUICK, true), (1., false));
}

#[test]
fn colours_mix_and_a_wash_lies_over_its_ground() {
    let (card, ink) = (LIGHT.card, LIGHT.ink);
    assert_eq!(mix(card, ink, 0.), card);
    assert_eq!(mix(card, ink, 1.), ink);
    let washed = over(card, LIGHT.hover_ghost);
    assert!((washed.a - 1.).abs() < 1e-6);
    // A wash of .06 darkens white by .06 of the way to the hairlines' blue.
    let expected = 1. - 0.06 * (1. - 0x05 as f32 / 255.);
    assert!((washed.r - expected).abs() < 1e-4, "{washed:?}");
}

#[test]
fn a_knob_dragged_on_the_tint_pad_hands_on_its_colour_when_let_go() {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{Modifiers, MouseButton, point};

    use crate::{Hue, TintPad};

    let handed: Rc<RefCell<Vec<Vec<Hue>>>> = Rc::default();
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view({
        let handed = handed.clone();
        move |_, _| {
            Harness(Box::new({
                let handed = handed.clone();
                move || {
                    let handed = handed.clone();
                    div()
                        .w(px(320.))
                        .flex()
                        .flex_col()
                        .debug_selector(|| "pad".into())
                        .child(TintPad::new(ui(), "tint", vec![(620, 300)]).on_change(
                            move |colors, _, _| handed.borrow_mut().push(colors.to_vec()),
                        ))
                        .into_any_element()
                }
            }))
        }
    });
    // The pad is the first 168 of the column; its knob starts at hue 620, saturation 300.
    let pad = bounds(cx, "pad");
    let at = |hue: f32, saturation: f32| {
        point(
            pad.origin.x + pad.size.width * hue,
            pad.origin.y + px(168.) * (1. - saturation),
        )
    };
    cx.simulate_mouse_down(at(0.62, 0.3), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at(0.25, 0.75), Some(MouseButton::Left), Modifiers::none());
    assert!(
        handed.borrow().is_empty(),
        "nothing is handed on while dragging"
    );
    cx.simulate_mouse_up(at(0.25, 0.75), MouseButton::Left, Modifiers::none());
    let handed = handed.borrow();
    assert_eq!(handed.len(), 1, "{handed:?}");
    let (hue, saturation) = handed[0][0];
    assert!((hue as i32 - 250).abs() <= 2, "{hue}");
    assert!((saturation as i32 - 750).abs() <= 2, "{saturation}");
}

/// A page of thirty cards, the one named by `lit` wrapped to be brought into view (none for no
/// search), and its scroll handle.
struct Searched {
    scroll: ScrollHandle,
    lit: Option<usize>,
}

impl Render for Searched {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let ui = ui();
        let mut page = Page::new("page").scroll(&self.scroll);
        for index in 0..30 {
            let row = Row::new(ui, format!("Setting {index}")).detail("Said in a few words.");
            let part: AnyElement = if self.lit == Some(index) {
                Reveal::new("found", &self.scroll, row.lit(true)).into_any_element()
            } else {
                row.into_any_element()
            };
            let shown = div().flex().flex_col().child(part);
            page = page.child(Card::new(ui).row(if self.lit == Some(index) {
                shown.debug_selector(|| "lit".into())
            } else {
                shown
            }));
        }
        div().w(px(1100.)).h(px(600.)).child(page)
    }
}

#[test]
fn a_row_a_search_led_to_is_scrolled_into_view_once() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Searched {
        scroll: ScrollHandle::new(),
        lit: Some(24),
    });
    // The page lays out on the first frame and the row asks for the scroll on it; the scroll
    // takes effect on the frames that follow.
    for _ in 0..6 {
        cx.update(|window, _| window.refresh());
    }
    let lit = bounds(cx, "lit");
    let handle = view.read_with(cx, |searched, _| searched.scroll.clone());
    assert!(handle.offset().y < px(0.), "{:?}", handle.offset());
    assert!(
        lit.top() >= handle.bounds().top() && lit.bottom() <= handle.bounds().bottom(),
        "{lit:?} in {:?}",
        handle.bounds()
    );
    // Scrolled away by hand, it is left there: it looked once and was satisfied.
    handle.set_offset(gpui::point(px(0.), px(0.)));
    for _ in 0..4 {
        cx.update(|window, _| window.refresh());
    }
    assert_eq!(handle.offset().y, px(0.));
}

#[test]
fn a_page_with_nothing_found_stays_at_its_top() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Searched {
        scroll: ScrollHandle::new(),
        lit: None,
    });
    for _ in 0..4 {
        cx.update(|window, _| window.refresh());
    }
    let handle = view.read_with(cx, |searched, _| searched.scroll.clone());
    assert_eq!(handle.offset().y, px(0.));
}

#[test]
fn a_picture_in_a_row_is_shown_at_its_own_size() {
    let image = std::sync::Arc::new(gpui::RenderImage::new([image::Frame::new(
        image::RgbaImage::new(480, 300),
    )]));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| {
        Harness(Box::new(move || {
            div()
                .w(px(900.))
                .child(
                    Card::new(ui()).row(
                        Row::new(ui(), "Step 1 · working")
                            .detail("Opening the site.")
                            .under(
                                div().flex().child(
                                    div()
                                        .debug_selector(|| "shot".into())
                                        .child(Shot::new(image.clone())),
                                ),
                            ),
                    ),
                )
                .into_any_element()
        }))
    });
    let shot = bounds(cx, "shot");
    assert_eq!((shot.size.width, shot.size.height), (px(480.), px(300.)));
}
