//! Where the chat stands as it grows (docs/agent-sidebar.md): at its end for who reads there, and where it is for who
//! went back to read something.

use std::cell::Cell;

use gpui::{Pixels, ScrollHandle, px};

/// How far from its end the chat still counts as at it: half a line.
const NEAR: Pixels = px(10.);

#[derive(Default)]
pub(super) struct Scroll {
    handle: ScrollHandle,
    /// The person moved the chat, or opened a part of it, since it was drawn last.
    moved: Cell<bool>,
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
            div()
                .id("chat")
                .size_full()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(self.scroll.drawn(self.empty))
                .on_scroll_wheel(cx.listener(|chat, _, _, _| chat.scroll.moved()))
                .children((0..self.lines).map(|_| line()))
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
}
