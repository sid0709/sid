//! Where the buttons that open a panel were last drawn. A panel that closes when the window is
//! pressed outside it must leave the press on its own button alone: that press is the button's
//! click, which closes the panel, and if the press closed it first the click would open it again.

use std::{cell::RefCell, rc::Rc};

use gpui::{Bounds, IntoElement, Pixels, Point, canvas, prelude::*};

use super::Popup;

/// The panel each button opens, and where the button is.
type Buttons = Vec<(Popup, Bounds<Pixels>)>;

#[derive(Clone, Default)]
pub(crate) struct Openers(Rc<RefCell<Buttons>>);

impl Openers {
    /// Forgets the buttons of the last frame: those drawn in this one say where they are again,
    /// and a button that is no longer drawn has no place.
    pub(crate) fn begin_frame(&self) {
        self.0.borrow_mut().clear();
    }

    /// Records where the button of `popup` is drawn; it goes inside the button.
    pub(crate) fn mark(&self, popup: Popup) -> impl IntoElement {
        let openers = self.clone();
        canvas(
            move |bounds, _, _| openers.0.borrow_mut().push((popup, bounds)),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full()
    }

    /// Where the button of `popup` is: the one `point` is on, or else the first drawn, for a panel
    /// that several buttons open.
    pub(crate) fn bounds_at(&self, popup: Popup, point: Point<Pixels>) -> Option<Bounds<Pixels>> {
        let buttons = self.0.borrow();
        let mut ones = buttons
            .iter()
            .filter(|(opens, _)| *opens == popup)
            .map(|(_, bounds)| *bounds);
        let first = ones.next()?;
        Some(
            std::iter::once(first)
                .chain(ones)
                .find(|bounds| bounds.contains(&point))
                .unwrap_or(first),
        )
    }

    /// Whether `point` is on a button that opens `popup`.
    pub(crate) fn on(&self, popup: Popup, point: Point<Pixels>) -> bool {
        self.0
            .borrow()
            .iter()
            .any(|(opens, bounds)| *opens == popup && bounds.contains(&point))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Modifiers, MouseButton, Render, TestAppContext, Window, div, point, px};

    /// A panel that closes on a press outside it, as `popup::panel` does, with its button beside it.
    struct Probe {
        openers: Openers,
        open: bool,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.openers.begin_frame();
            div()
                .size(px(300.))
                .relative()
                .child(
                    div()
                        .absolute()
                        .left(px(10.))
                        .top(px(10.))
                        .size(px(40.))
                        .child(self.openers.mark(Popup::Workspaces)),
                )
                .when(self.open, |root| {
                    root.child(
                        div()
                            .id("panel")
                            .absolute()
                            .left(px(100.))
                            .top(px(100.))
                            .size(px(100.))
                            .on_mouse_down_out(cx.listener(
                                |view, event: &gpui::MouseDownEvent, _, cx| {
                                    if !view.openers.on(Popup::Workspaces, event.position) {
                                        view.open = false;
                                        cx.notify();
                                    }
                                },
                            )),
                    )
                })
        }
    }

    fn press(at: (f32, f32)) -> bool {
        let mut app = TestAppContext::single();
        let (view, cx) = app.add_window_view(|_, _| Probe {
            openers: Openers::default(),
            open: true,
        });
        cx.run_until_parked();
        cx.simulate_mouse_down(
            point(px(at.0), px(at.1)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.run_until_parked();
        view.read_with(cx, |view, _| view.open)
    }

    #[test]
    fn a_press_outside_the_panel_closes_it() {
        assert!(!press((250., 250.)));
    }

    #[test]
    fn a_press_on_the_panel_leaves_it() {
        assert!(press((150., 150.)));
    }

    #[test]
    fn a_press_on_the_button_that_opens_it_leaves_it_to_the_click() {
        assert!(press((30., 30.)));
    }
}
