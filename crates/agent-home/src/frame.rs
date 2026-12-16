//! How often a view is drawn.
//!
//! GPUI draws a view again, with the views round it up to the window's, each time it is notified,
//! and an animation that repeats asks for that at every refresh of the display: 120 times a second
//! on a ProMotion screen. What turns here turns in steps on a timer instead, `STEP` apart, and one
//! redraw is on its way to a view at a time however many of its parts turn.

use std::{
    cell::RefCell,
    collections::HashSet,
    sync::OnceLock,
    time::{Duration, Instant},
};

use gpui::{
    App, Div, EntityId, IntoElement, Styled as _, Svg, Transformation, Window, canvas, div,
    percentage, prelude::*,
};

/// How far apart the steps of what turns are: 30 a second.
pub const STEP: Duration = Duration::from_millis(33);

thread_local! {
    /// The views a redraw is on its way to.
    static DUE: RefCell<HashSet<EntityId>> = RefCell::new(HashSet::new());
}

/// Draws the view being drawn again in `after`, unless a redraw is on its way to it already.
pub fn redraw_in(after: Duration, window: &Window, cx: &mut App) {
    let view = window.current_view();
    if !DUE.with(|due| due.borrow_mut().insert(view)) {
        return;
    }
    let timer = cx.background_executor().timer(after);
    cx.spawn(async move |cx| {
        timer.await;
        DUE.with(|due| due.borrow_mut().remove(&view));
        let _ = cx.update(|cx| cx.notify(view));
    })
    .detach();
}

/// A part of a view that draws the view again after `step`: what turns beside it takes its next step then.
pub fn redraw_after(step: Duration) -> impl IntoElement {
    canvas(
        move |_, window, cx| redraw_in(step, window, cx),
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

/// The time on the clock that what turns is drawn by, counted in whole steps.
pub fn stepped(step: Duration) -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    let elapsed = START.get_or_init(Instant::now).elapsed();
    let step_ms = step.as_millis().max(1);
    Duration::from_millis(u64::try_from(elapsed.as_millis() / step_ms * step_ms).unwrap_or(0))
}

/// How far round something that turns once in `period` is at `at`, from 0 to 1.
pub fn turned(at: Duration, period: Duration) -> f32 {
    let period_ms = period.as_millis().max(1);
    (at.as_millis() % period_ms) as f32 / period_ms as f32
}

/// `icon`, turning once in `period`, a step every `STEP`.
pub fn turning(icon: Svg, period: Duration) -> Div {
    turning_every(icon, period, STEP)
}

/// `icon`, turning once in `period`, a step every `step`.
pub fn turning_every(icon: Svg, period: Duration, step: Duration) -> Div {
    let round = turned(stepped(step), period);
    div()
        .relative()
        .flex_none()
        .child(icon.with_transformation(Transformation::rotate(percentage(round))))
        .child(redraw_after(step))
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, Render, TestAppContext, Window, div, prelude::*, svg};

    use super::*;

    #[test]
    fn a_turn_goes_round_once_in_its_period() {
        let period = Duration::from_millis(900);
        assert_eq!(turned(Duration::ZERO, period), 0.0);
        assert_eq!(turned(Duration::from_millis(450), period), 0.5);
        assert_eq!(turned(Duration::from_millis(900), period), 0.0);
        assert!((turned(Duration::from_millis(1125), period) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn the_clock_of_what_turns_moves_in_whole_steps() {
        let step = Duration::from_millis(33);
        let at = stepped(step);
        assert_eq!(at.as_millis() % 33, 0);
    }

    /// A view with two rings that turn, counting how often it is drawn.
    struct Rings {
        drawn: Rc<Cell<usize>>,
        turning: bool,
    }

    impl Render for Rings {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.drawn.set(self.drawn.get() + 1);
            let ring = || turning(svg().path("spinner").size_4(), Duration::from_millis(900));
            div()
                .size_full()
                .when(self.turning, |rings| rings.child(ring()).child(ring()))
        }
    }

    #[gpui::test]
    fn what_turns_draws_its_view_once_a_step_and_not_at_every_refresh(cx: &mut TestAppContext) {
        let drawn = Rc::new(Cell::new(0));
        let (rings, cx) = cx.add_window_view(|_, _| Rings {
            drawn: drawn.clone(),
            turning: true,
        });
        cx.run_until_parked();
        let first = drawn.get();
        assert!(first >= 1);
        // Two rings, one redraw a step.
        for step in 1..=5 {
            cx.executor().advance_clock(STEP);
            cx.run_until_parked();
            assert_eq!(drawn.get(), first + step, "step {step}");
        }
        // Once nothing turns, the view is drawn no more.
        rings.update(cx, |rings, cx| {
            rings.turning = false;
            cx.notify();
        });
        cx.run_until_parked();
        cx.executor().advance_clock(STEP);
        cx.run_until_parked();
        let still = drawn.get();
        for _ in 0..5 {
            cx.executor().advance_clock(STEP);
            cx.run_until_parked();
        }
        assert_eq!(drawn.get(), still);
    }
}
