//! Where the chat stands as it grows (docs/agent-sidebar.md): at its end for who reads there, and where it is for who
//! went back to read something.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Bounds, DispatchPhase, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Rgba, ScrollHandle, Styled as _, canvas, fill, point, px,
    size,
};

/// The bar at the chat's right edge: how wide what is pressed is, how wide what is seen, and the least it is long.
const BAR: Pixels = px(12.);
const SEEN: Pixels = px(6.);
const SHORTEST: f32 = 28.;
/// Its room to the ends of the box.
const END: f32 = 4.;

/// How far from its end the chat still counts as at it: half a line.
const NEAR: Pixels = px(10.);

#[derive(Default)]
pub(super) struct Scroll {
    handle: ScrollHandle,
    /// The person moved the chat, or opened a part of it, since it was drawn last.
    moved: Rc<Cell<bool>>,
    /// Where on the bar the person holds it, from its top, while they drag it.
    held: Rc<Cell<Option<f32>>>,
}

/// Where the bar stands on its way: how far down its top is and how long it is, for a box `room` high, `past` of whose
/// words do not fit, scrolled down by `down`. None when all of them fit.
fn thumb(room: f32, past: f32, down: f32) -> Option<(f32, f32)> {
    let way = room - 2. * END;
    if past < 1. || way <= SHORTEST {
        return None;
    }
    let long = (way * room / (room + past)).max(SHORTEST);
    Some((END + (way - long) * (down / past).clamp(0., 1.), long))
}

/// How far down the words are when the bar's top is at `top`.
fn down_at(top: f32, room: f32, past: f32) -> f32 {
    let Some((_, long)) = thumb(room, past, 0.) else {
        return 0.;
    };
    let way = (room - 2. * END - long).max(1.);
    ((top - END) / way).clamp(0., 1.) * past
}

impl Scroll {
    /// Goes to the end wherever the person reads: they said something, or something there is for them.
    pub(super) fn to_end(&self) {
        self.moved.set(false);
        self.handle.scroll_to_bottom();
    }

    /// The person moved the chat, or opened a part of it, and is to find it where they left it.
    pub(super) fn moved(&self) {
        self.moved.set(true);
    }

    /// The handle of the chat's box, asked for as it is drawn. A chat that was at its end when it was drawn last is at
    /// its end again, whatever made it longer or its box smaller. An empty one is read from its start.
    pub(super) fn drawn(&self, empty: bool) -> &ScrollHandle {
        if !self.moved.take() && !empty && self.at_end() {
            self.handle.scroll_to_bottom();
        }
        &self.handle
    }

    /// The bar that says where in the chat the person is, and is dragged to go elsewhere. It lies over the box's right
    /// edge, and is drawn after the box, whose words it measures.
    pub(super) fn bar(&self, ink: Rgba) -> impl IntoElement + use<> {
        let (handle, moved, held) = (self.handle.clone(), self.moved.clone(), self.held.clone());
        let measured = handle.clone();
        canvas(
            move |track: Bounds<Pixels>, window, _| {
                let past = f32::from(measured.max_offset().height);
                let down = -f32::from(measured.offset().y);
                let (top, long) = thumb(track.size.height.into(), past, down)?;
                let bar = Bounds::new(
                    point(track.left(), track.top() + px(top)),
                    size(track.size.width, px(long)),
                );
                Some((bar, window.insert_hitbox(track, HitboxBehavior::BlockMouse)))
            },
            move |track, drawn, window, _| {
                let Some((bar, hitbox)) = drawn else {
                    held.set(None);
                    return;
                };
                let near = hitbox.is_hovered(window) || held.get().is_some();
                let seen = Bounds::new(
                    point(bar.right() - SEEN - px(3.), bar.top()),
                    size(SEEN, bar.size.height),
                );
                let mut colour = ink;
                colour.a = if near { 0.6 } else { 0.32 };
                window.paint_quad(fill(seen, colour).corner_radii(SEEN / 2.));
                let view = window.current_view();
                let (room, top) = (f32::from(track.size.height), track.top());
                let go = {
                    let handle = handle.clone();
                    move |bar_top: f32| {
                        let past = f32::from(handle.max_offset().height);
                        let down = down_at(bar_top, room, past);
                        handle.set_offset(point(handle.offset().x, px(-down)));
                        moved.set(true);
                    }
                };
                let (grab, drag, taken) = (held.clone(), held.clone(), go.clone());
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture
                        || event.button != MouseButton::Left
                        || !hitbox.is_hovered(window)
                    {
                        return;
                    }
                    // Beside the bar, it comes to the pointer.
                    let on = bar.contains(&event.position);
                    let from = if on {
                        f32::from(event.position.y - bar.top())
                    } else {
                        f32::from(bar.size.height) / 2.
                    };
                    grab.set(Some(from));
                    if !on {
                        taken(f32::from(event.position.y - top) - from);
                    }
                    cx.stop_propagation();
                    cx.notify(view);
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    let Some(from) = drag.get().filter(|_| phase == DispatchPhase::Capture) else {
                        return;
                    };
                    if event.pressed_button == Some(MouseButton::Left) {
                        go(f32::from(event.position.y - top) - from);
                        cx.stop_propagation();
                    } else {
                        drag.set(None);
                    }
                    cx.notify(view);
                });
                let held = held.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && held.take().is_some() {
                        cx.stop_propagation();
                        cx.notify(view);
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(BAR)
    }

    fn at_end(&self) -> bool {
        self.handle.max_offset().height + self.handle.offset().y <= NEAR
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, Entity, Modifiers, Render, ScrollDelta, ScrollWheelEvent, TestAppContext,
        TouchPhase, VisualTestContext, Window, div, point, prelude::*, size,
    };

    use super::*;

    /// A chat of lines of 20 px, in a box as tall as the window.
    #[derive(Default)]
    struct Chat {
        lines: usize,
        empty: bool,
        scroll: Scroll,
    }

    impl Render for Chat {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let line = || div().h(px(20.)).flex_none();
            let chat = div()
                .id("chat")
                .size_full()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(self.scroll.drawn(self.empty))
                .on_scroll_wheel(cx.listener(|chat, _, _, _| chat.scroll.moved()))
                .children((0..self.lines).map(|_| line()));
            div()
                .relative()
                .size_full()
                .child(chat)
                .child(self.scroll.bar(gpui::rgb(0)))
        }
    }

    struct Shown<'a> {
        cx: &'a mut VisualTestContext,
        chat: Entity<Chat>,
    }

    impl<'a> Shown<'a> {
        /// Thirty lines, 600 px, in a box of 200.
        fn new(app: &'a mut TestAppContext) -> Self {
            let (chat, cx) = app.add_window_view(|_, _| Chat {
                lines: 30,
                ..Chat::default()
            });
            cx.simulate_resize(size(px(300.), px(200.)));
            let mut shown = Self { cx, chat };
            shown.change(|chat| chat.scroll.to_end());
            assert_eq!(shown.top(), 400.);
            shown
        }

        fn change(&mut self, change: impl FnOnce(&mut Chat)) {
            self.chat.update(self.cx, |chat, cx| {
                change(chat);
                cx.notify();
            });
            self.cx.run_until_parked();
        }

        /// How much of the chat is above the box.
        fn top(&mut self) -> f32 {
            let chat = self.chat.clone();
            let offset = |chat: &Chat| -f32::from(chat.scroll.handle.offset().y);
            self.cx.update(|_, cx| offset(chat.read(cx)))
        }

        /// The person turns the wheel, down the chat for a number above nought.
        fn turn(&mut self, down: f32) {
            self.cx.simulate_event(ScrollWheelEvent {
                position: point(px(100.), px(100.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(-down))),
                modifiers: Modifiers::none(),
                touch_phase: TouchPhase::Moved,
            });
            self.cx.run_until_parked();
        }
    }

    #[test]
    fn who_reads_at_the_end_stays_there_whatever_moves_it() {
        let mut app = TestAppContext::single();
        let mut shown = Shown::new(&mut app);
        shown.change(|chat| chat.lines = 33);
        assert_eq!(shown.top(), 460.);
        // The box gets lower, as the field under it takes a line more.
        shown.cx.simulate_resize(size(px(300.), px(150.)));
        shown.change(|_| {});
        assert_eq!(shown.top(), 510.);
        // A card folds and opens again.
        shown.change(|chat| chat.lines = 12);
        assert_eq!(shown.top(), 90.);
        shown.change(|chat| chat.lines = 30);
        assert_eq!(shown.top(), 450.);
    }

    /// The first words of a chat with nothing in it, in a window that is too low for them.
    #[test]
    fn an_empty_chat_is_read_from_its_start() {
        let mut app = TestAppContext::single();
        let (chat, cx) = app.add_window_view(|_, _| Chat {
            lines: 30,
            empty: true,
            ..Chat::default()
        });
        cx.simulate_resize(size(px(300.), px(200.)));
        let mut shown = Shown { cx, chat };
        shown.change(|_| {});
        assert_eq!(shown.top(), 0.);
    }

    #[test]
    fn who_went_back_is_left_where_they_read_until_they_are_at_the_end_again() {
        let mut app = TestAppContext::single();
        let mut shown = Shown::new(&mut app);
        shown.turn(-120.);
        assert_eq!(shown.top(), 280.);
        for lines in [31, 32, 40] {
            shown.change(|chat| chat.lines = lines);
            assert_eq!(shown.top(), 280.);
        }
        // Down to the end, which is as far as the wheel goes.
        shown.turn(900.);
        assert_eq!(shown.top(), 600.);
        shown.change(|chat| chat.lines = 41);
        assert_eq!(shown.top(), 620.);
    }

    #[test]
    fn what_the_person_says_or_is_asked_is_shown_wherever_they_read() {
        let mut app = TestAppContext::single();
        let mut shown = Shown::new(&mut app);
        shown.turn(-120.);
        shown.change(|chat| {
            chat.lines = 31;
            chat.scroll.to_end();
        });
        assert_eq!(shown.top(), 420.);
        shown.change(|chat| chat.lines = 32);
        assert_eq!(shown.top(), 440.);
    }

    /// What a press opens is read from its start: the chat does not run to the end of it, nor when it grows after.
    #[test]
    fn a_part_that_is_opened_at_the_end_does_not_move_the_chat() {
        let mut app = TestAppContext::single();
        let mut shown = Shown::new(&mut app);
        shown.change(|chat| {
            chat.scroll.moved();
            chat.lines = 80;
        });
        assert_eq!(shown.top(), 400.);
        shown.change(|chat| chat.lines = 81);
        assert_eq!(shown.top(), 400.);
        // Folded again, the chat ends where it stands, and goes on with what comes.
        shown.change(|chat| {
            chat.scroll.moved();
            chat.lines = 30;
        });
        assert_eq!(shown.top(), 400.);
        shown.change(|chat| chat.lines = 31);
        assert_eq!(shown.top(), 420.);
    }

    #[test]
    fn the_bar_is_as_long_as_what_is_in_view_and_stands_where_it_is() {
        assert_eq!(thumb(200., 0., 0.), None);
        assert_eq!(thumb(208., 208., 0.), Some((4., 100.)));
        assert_eq!(thumb(208., 208., 208.), Some((104., 100.)));
        assert_eq!(thumb(208., 100_000., 50_000.), Some((90., 28.)));
        for down in [0., 60., 208.] {
            let (top, _) = thumb(208., 208., down).unwrap();
            assert!((down_at(top, 208., 208.) - down).abs() < 0.01);
        }
        assert_eq!(down_at(-50., 208., 208.), 0.);
        assert_eq!(down_at(500., 208., 208.), 208.);
    }

    #[test]
    fn the_bar_is_dragged_and_the_chat_follows_and_stays_there() {
        let mut app = TestAppContext::single();
        let mut shown = Shown::new(&mut app);
        let at = |y: f32| point(px(294.), px(y));
        // At the end the bar is at the foot of its way.
        let button = gpui::MouseButton::Left;
        shown
            .cx
            .simulate_mouse_down(at(180.), button, Modifiers::none());
        // Past the box's edge the drag goes on.
        shown
            .cx
            .simulate_mouse_move(point(px(100.), px(116.)), button, Modifiers::none());
        shown.cx.run_until_parked();
        assert_eq!(shown.top(), 200.);
        shown
            .cx
            .simulate_mouse_up(at(116.), button, Modifiers::none());
        shown.change(|chat| chat.lines = 31);
        assert_eq!(shown.top(), 200.);
        // Let go of, it follows no pointer; a press beside it brings it there.
        shown
            .cx
            .simulate_mouse_move(at(190.), None, Modifiers::none());
        assert_eq!(shown.top(), 200.);
        shown.cx.simulate_click(at(3.), Modifiers::none());
        assert_eq!(shown.top(), 0.);
    }
}
