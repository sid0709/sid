//! The view in a window with no screen, turned, dragged and pressed as the person does it.

use gpui::{
    Entity, Modifiers, ScrollDelta, TestAppContext, TouchPhase, VisualTestContext, point, size,
};
use image::{ImageFormat, Rgb, RgbImage};

use super::*;

struct Shown<'a> {
    cx: &'a mut VisualTestContext,
    view: Entity<PictureView>,
    asked: Rc<Cell<Option<Asked>>>,
}

fn words() -> Words {
    let word = |word: &'static str| word.into();
    Words {
        larger: word("larger"),
        smaller: word("smaller"),
        whole: word("whole"),
        open: word("open"),
        close: word("close"),
        broken: word("broken"),
    }
}

/// A picture of 2000 by 1000 in a window that has 1048 by 548 for it: whole, it is half as large.
fn shown(app: &mut TestAppContext, bytes: Vec<u8>) -> Shown<'_> {
    let handed = Handed::Bytes {
        name: "lamp.png".into(),
        bytes: bytes.into(),
    };
    let (view, cx) = app.add_window_view(|window, cx| {
        let view = PictureView::new(handed, "lamp.png".into(), words(), cx);
        window.focus(&view.focus);
        view
    });
    cx.simulate_resize(size(px(1048.), px(548.) + BAR));
    cx.run_until_parked();
    let asked = Rc::new(Cell::new(None));
    let heard = asked.clone();
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, what: &Asked, _| {
            heard.set(Some(what.clone()))
        })
        .detach();
    });
    Shown { cx, view, asked }
}

fn lamp() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    RgbImage::from_pixel(2000, 1000, Rgb([200, 10, 20]))
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

impl Shown<'_> {
    fn at(&mut self, name: &'static str) -> [f32; 4] {
        let at = self.cx.debug_bounds(name).expect("drawn");
        [at.origin.x, at.origin.y, at.size.width, at.size.height]
            .map(|side| f32::from(side).round())
    }

    fn turn(&mut self, up: f32, at: (f32, f32)) {
        self.cx.simulate_event(ScrollWheelEvent {
            position: point(px(at.0), px(at.1)),
            delta: ScrollDelta::Pixels(point(px(0.), px(up))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
        });
        self.cx.run_until_parked();
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        let (from, to) = (point(px(from.0), px(from.1)), point(px(to.0), px(to.1)));
        self.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        self.cx
            .simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        self.cx.run_until_parked();
    }
}

#[test]
fn the_wheel_makes_it_larger_and_a_drag_moves_what_is_in_view() {
    let mut app = TestAppContext::single();
    let mut shown = shown(&mut app, lamp());
    assert_eq!(shown.at("picture"), [24., 76., 1000., 500.]);
    // All of it is in view: a drag moves nothing, and is no press beside it either.
    shown.drag((500., 300.), (600., 340.));
    shown.drag((5., 300.), (300., 300.));
    assert_eq!(shown.at("picture"), [24., 76., 1000., 500.]);
    for _ in 0..3 {
        shown.turn(80., (524., 326.));
    }
    let [left, top, width, _] = shown.at("picture");
    assert_eq!(width, (1000. * 1f32.exp()).round());
    shown.drag((500., 300.), (560., 270.));
    let moved = shown.at("picture");
    assert_eq!([moved[0], moved[1]], [left + 60., top - 30.]);
    for _ in 0..6 {
        shown.turn(-90., (100., 100.));
    }
    assert_eq!(shown.at("picture"), [24., 76., 1000., 500.]);
    assert_eq!(shown.asked.take(), None);
}

#[test]
fn a_press_beside_it_and_escape_close_it_and_one_on_it_does_not() {
    let mut app = TestAppContext::single();
    let shown = shown(&mut app, lamp());
    shown
        .cx
        .simulate_click(point(px(500.), px(300.)), Modifiers::none());
    assert_eq!(shown.asked.take(), None);
    shown
        .cx
        .simulate_click(point(px(8.), px(300.)), Modifiers::none());
    assert_eq!(shown.asked.take(), Some(Asked::Close));
    shown.cx.simulate_keystrokes("escape");
    assert_eq!(shown.asked.take(), Some(Asked::Close));
    let close = shown.cx.debug_bounds("picture-close").unwrap().center();
    shown.cx.simulate_click(close, Modifiers::none());
    assert_eq!(shown.asked.take(), Some(Asked::Close));
}

#[test]
fn the_buttons_change_its_size_and_a_picture_that_cannot_be_read_has_none() {
    let mut app = TestAppContext::single();
    let mut shown = shown(&mut app, lamp());
    let press = |shown: &mut Shown, name| {
        let at = shown.cx.debug_bounds(name).unwrap().center();
        shown.cx.simulate_click(at, Modifiers::none());
        shown.cx.run_until_parked();
        shown.at("picture")[2]
    };
    assert_eq!(press(&mut shown, "picture-larger"), 1500.);
    assert_eq!(press(&mut shown, "picture-smaller"), 1000.);
    press(&mut shown, "picture-larger");
    assert_eq!(press(&mut shown, "picture-whole"), 1000.);

    let mut app = TestAppContext::single();
    let mut shown = self::shown(&mut app, b"no picture".to_vec());
    assert!(shown.cx.debug_bounds("picture-larger").is_none());
    assert!(shown.cx.debug_bounds("picture").is_none());
    let ready = shown.view.clone();
    assert!(shown.cx.update(|_, cx| !ready.read(cx).is_ready()));
    shown.turn(80., (500., 300.));
}
