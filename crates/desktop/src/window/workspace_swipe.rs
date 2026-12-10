//! Switching workspaces by swiping two fingers across the sidebar, as Arc does.
//!
//! The trackpad's scroll events are watched over the sidebar before the tabs' list gets them, so
//! a swipe that drifts a little up or down does not scroll the list on its way: a gesture is
//! settled as sideways or as up and down a moment after it begins, and only the sideways ones are
//! taken. One swipe switches one workspace, and the momentum after the fingers lift is ignored.

use gpui::{
    App, Context, DispatchPhase, IntoElement, ScrollDelta, ScrollWheelEvent, TouchPhase, Window,
    canvas, prelude::*,
};

use super::BrowserWindow;

/// How far a gesture goes before it is settled as sideways or as up and down.
const SETTLE_AFTER: f32 = 8.;
/// How much further sideways than up and down a gesture goes to count as sideways.
const SIDEWAYS_BY: f32 = 1.5;
/// How far a sideways swipe goes to switch.
const SWITCH_AFTER: f32 = 56.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Sideways,
    UpAndDown,
}

/// What a scroll event of a swipe asks of the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Not a swipe, or not yet: the list under the fingers scrolls as it does.
    Pass,
    /// A swipe that is on: the list does not scroll with it.
    Hold,
    /// To the workspace after this one (1) or before it (-1).
    Switch(i8),
}

#[derive(Default)]
pub(crate) struct Swipe {
    moved: (f32, f32),
    axis: Option<Axis>,
    switched: bool,
    /// Which way the sidebar's body slides in after a switch: 1 from the right, -1 from the left.
    slide: i8,
}

impl Swipe {
    /// The way the body of the sidebar slides in after the last switch, or 0 when none was made.
    pub(crate) fn slide(&self) -> i8 {
        self.slide
    }

    pub(crate) fn slid(&mut self, direction: i8) {
        self.slide = direction;
    }

    /// Takes one scroll event of the fingers on the trackpad: how far they moved sideways and up
    /// and down since the last one.
    pub(crate) fn scroll(&mut self, phase: TouchPhase, sideways: f32, up_and_down: f32) -> Step {
        if matches!(phase, TouchPhase::Started) {
            self.moved = (0., 0.);
            self.axis = None;
            self.switched = false;
        }
        self.moved.0 += sideways;
        self.moved.1 += up_and_down;
        let (x, y) = (self.moved.0.abs(), self.moved.1.abs());
        if self.axis.is_none() && x + y >= SETTLE_AFTER {
            self.axis = Some(if x > y * SIDEWAYS_BY {
                Axis::Sideways
            } else {
                Axis::UpAndDown
            });
        }
        match self.axis {
            Some(Axis::Sideways) if self.switched => Step::Hold,
            Some(Axis::Sideways) if x >= SWITCH_AFTER => {
                self.switched = true;
                // The fingers move left to bring in what is on the right: the next workspace.
                Step::Switch(if self.moved.0 < 0. { 1 } else { -1 })
            }
            Some(Axis::Sideways) => Step::Hold,
            _ => Step::Pass,
        }
    }
}

impl BrowserWindow {
    /// Switches workspace one step, if there is one that way. A step past the first or the last
    /// goes nowhere.
    pub(crate) fn step_workspace(
        &mut self,
        direction: i8,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = self.tabs.workspace() as isize + direction as isize;
        if (0..self.workspace_names().count() as isize).contains(&next) {
            self.switch_workspace(next as usize, window, cx);
        }
    }

    /// A scroll event over the sidebar. Whether the swipe takes it, so that the list does not.
    fn swipe_workspaces(
        &mut self,
        phase: TouchPhase,
        sideways: f32,
        up_and_down: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // With a panel open the scroll is the panel's; with one workspace there is nowhere to go.
        if self.popup.is_some() || self.full_agent || self.workspace_names().count() < 2 {
            return false;
        }
        match self.workspace_swipe.scroll(phase, sideways, up_and_down) {
            Step::Pass => false,
            Step::Hold => true,
            Step::Switch(direction) => {
                self.step_workspace(direction, window, cx);
                true
            }
        }
    }
}

/// What goes inside a part of the sidebar to make a swipe over it switch workspaces.
pub(crate) fn watch(cx: &Context<BrowserWindow>) -> impl IntoElement {
    let view = cx.entity().downgrade();
    watch_scrolls(move |event, window, cx| {
        // A wheel or a mouse that scrolls by lines is not a swipe.
        let ScrollDelta::Pixels(delta) = event.delta else {
            return false;
        };
        view.update(cx, |browser, cx| {
            browser.swipe_workspaces(
                event.touch_phase,
                f32::from(delta.x),
                f32::from(delta.y),
                window,
                cx,
            )
        })
        .unwrap_or(false)
    })
}

/// What goes inside a part of the window to hear the scrolls over it before what is under the
/// fingers does, which a bubbling listener would not: `take` says whether it took one, and that
/// one then goes no further.
fn watch_scrolls(
    take: impl Fn(&ScrollWheelEvent, &mut Window, &mut App) -> bool + Clone + 'static,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let take = take.clone();
            window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && bounds.contains(&event.position)
                    && take(event, window, cx)
                {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swipe(phase: TouchPhase, steps: &[(f32, f32)]) -> (Swipe, Vec<Step>) {
        let mut swipe = Swipe::default();
        let mut phase = phase;
        let mut results = Vec::new();
        for &(x, y) in steps {
            results.push(swipe.scroll(phase, x, y));
            phase = TouchPhase::Moved;
        }
        (swipe, results)
    }

    #[test]
    fn a_long_swipe_to_the_left_goes_to_the_next_workspace() {
        let (_, steps) = swipe(
            TouchPhase::Started,
            &[(-6., 1.), (-20., 2.), (-20., 1.), (-20., 0.), (-20., 0.)],
        );
        assert_eq!(
            steps,
            vec![
                Step::Pass,
                Step::Hold,
                Step::Hold,
                Step::Switch(1),
                Step::Hold
            ]
        );
    }

    #[test]
    fn a_swipe_to_the_right_goes_to_the_one_before() {
        let (_, steps) = swipe(TouchPhase::Started, &[(30., 0.), (30., 0.), (30., 0.)]);
        assert!(steps.contains(&Step::Switch(-1)));
    }

    #[test]
    fn the_momentum_after_a_switch_switches_nothing_more() {
        let (mut swipe, _) = swipe(TouchPhase::Started, &[(-70., 0.)]);
        for _ in 0..30 {
            assert_eq!(swipe.scroll(TouchPhase::Moved, -40., 0.), Step::Hold);
        }
    }

    #[test]
    fn a_swipe_up_and_down_is_left_to_the_list() {
        let (_, steps) = swipe(
            TouchPhase::Started,
            &[(3., 20.), (5., 40.), (30., 40.), (60., 10.)],
        );
        assert!(steps.iter().all(|step| *step == Step::Pass));
    }

    #[test]
    fn a_new_touch_starts_over() {
        let (mut swipe, _) = swipe(TouchPhase::Started, &[(-70., 0.)]);
        assert_eq!(swipe.scroll(TouchPhase::Started, -4., 0.), Step::Pass);
        assert_eq!(swipe.scroll(TouchPhase::Moved, -80., 0.), Step::Switch(1));
    }

    #[test]
    fn a_short_nudge_sideways_switches_nothing_but_is_not_the_lists() {
        let (_, steps) = swipe(TouchPhase::Started, &[(-10., 0.), (-10., 0.)]);
        assert_eq!(steps, vec![Step::Hold, Step::Hold]);
    }

    use std::{cell::RefCell, rc::Rc};

    use gpui::{Modifiers, TestAppContext, div, point, px};

    struct Scroller {
        /// What the swipe was asked, and how far the list under it scrolled.
        heard: Rc<RefCell<Vec<f32>>>,
        scrolled: Rc<RefCell<f32>>,
        take: bool,
    }

    impl Render for Scroller {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let heard = self.heard.clone();
            let take = self.take;
            let scrolled = self.scrolled.clone();
            div()
                .size(px(200.))
                .relative()
                .child(
                    div()
                        .id("list")
                        .size_full()
                        .on_scroll_wheel(move |event, _, _| {
                            if let ScrollDelta::Pixels(delta) = event.delta {
                                *scrolled.borrow_mut() += f32::from(delta.y);
                            }
                        }),
                )
                .child(watch_scrolls(move |event, _, _| {
                    if let ScrollDelta::Pixels(delta) = event.delta {
                        heard.borrow_mut().push(f32::from(delta.x));
                    }
                    take
                }))
        }
    }

    fn scroll(take: bool, at: (f32, f32)) -> (Vec<f32>, f32) {
        let mut app = TestAppContext::single();
        let (heard, scrolled) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(0.)));
        let (seen, moved) = (heard.clone(), scrolled.clone());
        let (_, cx) = app.add_window_view(move |_, _| Scroller {
            heard: seen,
            scrolled: moved,
            take,
        });
        cx.run_until_parked();
        cx.simulate_event(ScrollWheelEvent {
            position: point(px(at.0), px(at.1)),
            delta: ScrollDelta::Pixels(point(px(-30.), px(4.))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
        });
        (heard.borrow().clone(), *scrolled.borrow())
    }

    #[test]
    fn a_scroll_over_the_watched_part_is_heard_before_the_list() {
        assert_eq!(scroll(false, (100., 100.)), (vec![-30.], 4.));
    }

    #[test]
    fn a_scroll_that_is_taken_does_not_reach_the_list() {
        assert_eq!(scroll(true, (100., 100.)), (vec![-30.], 0.));
    }

    #[test]
    fn a_scroll_outside_the_watched_part_is_not_heard() {
        assert_eq!(scroll(true, (300., 300.)).0, Vec::<f32>::new());
    }
}
