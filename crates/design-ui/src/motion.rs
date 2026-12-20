//! How the parts move: a [`Transition`] from where a part is toward where it goes, for a token's
//! time on a token's curve, kept from frame to frame while the part is drawn
//! (`Window::use_keyed_state`); and whether to move at all.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use design_tokens::{Layer, motion, switch};
use gpui::{App, BoxShadow, ElementId, Entity, Rgba, Window, point, px};

static REDUCED: AtomicBool = AtomicBool::new(false);

/// Whether the parts take their place without moving, as the person asked for less motion.
pub fn reduced_motion() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

/// Tells the parts whether to move: off when Sid's own setting or the system's asks for less
/// motion.
pub fn set_reduced_motion(reduce: bool) {
    REDUCED.store(reduce, Ordering::Relaxed);
}

/// A time and a curve.
pub(crate) type Way = (Duration, fn(f32) -> f32);

/// A control's wash and colours: quick, on the canvas's curve (its `.b`).
pub(crate) const QUICK: Way = (motion::QUICK, motion::ease);
/// A switch's knob, on the canvas's curve, and its track's colour, on CSS's `ease`.
pub(crate) const SLIDE: Way = (switch::SLIDE, motion::ease);
pub(crate) const FADE: Way = (switch::FADE, motion::css_ease);

/// A part's way between two states, off at 0 and on at 1.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Transition {
    on: bool,
    from: f32,
    start: Option<Instant>,
}

impl Transition {
    /// Still, at `on`.
    pub(crate) fn at(on: bool) -> Self {
        Self {
            on,
            from: if on { 1. } else { 0. },
            start: None,
        }
    }

    /// Turns toward `on` at `now`, from wherever it is.
    pub(crate) fn turn(&mut self, on: bool, now: Instant, way: Way) {
        if on != self.on {
            self.from = self.sample(now, way).0;
            self.on = on;
            self.start = Some(now);
        }
    }

    /// Where it is at `now`, from 0 to 1, and whether it still moves.
    pub(crate) fn sample(&self, now: Instant, way: Way) -> (f32, bool) {
        self.sample_with(now, way, reduced_motion())
    }

    /// As `sample`; with `reduced`, it is already where it goes.
    pub(crate) fn sample_with(
        &self,
        now: Instant,
        (time, curve): Way,
        reduced: bool,
    ) -> (f32, bool) {
        let target = if self.on { 1. } else { 0. };
        let Some(start) = self.start else {
            return (target, false);
        };
        let total = time.as_secs_f32();
        let elapsed = now.saturating_duration_since(start).as_secs_f32();
        if reduced || total <= 0. || elapsed >= total {
            return (target, false);
        }
        (
            self.from + (target - self.from) * curve(elapsed / total),
            true,
        )
    }
}

/// A pressable part's moving states: its wash under the pointer, and its being chosen.
pub(crate) struct Lit {
    hover: Transition,
    chosen: Transition,
}

/// The moving states of the part `id`, turned toward `chosen` now: the handle its hover listener
/// turns, and how far its wash and its choice are, each 0 to 1. While either moves, the part's
/// view is drawn again next frame.
pub(crate) fn lit(
    id: &ElementId,
    chosen: bool,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<Lit>, f32, f32) {
    let state = window.use_keyed_state(id.clone(), cx, |_, _| Lit {
        hover: Transition::at(false),
        chosen: Transition::at(chosen),
    });
    let now = Instant::now();
    let (hover, choice, moving) = state.update(cx, |lit, _| {
        lit.chosen.turn(chosen, now, QUICK);
        let (hover, washing) = lit.hover.sample(now, QUICK);
        let (choice, choosing) = lit.chosen.sample(now, QUICK);
        (hover, choice, washing || choosing)
    });
    if moving {
        window.request_animation_frame();
    }
    (state, hover, choice)
}

/// What a part's hover listener does: turns its wash toward being under the pointer, and draws
/// the part's view again.
pub(crate) fn on_hover(state: Entity<Lit>) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    move |over, _, cx| {
        state.update(cx, |lit, cx| {
            lit.hover.turn(*over, Instant::now(), QUICK);
            cx.notify();
        });
    }
}

/// A colour `t` of the way from `a` to `b`.
pub(crate) fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0., 1.);
    // Weighed at both ends, so that each end is its colour exactly.
    let along = |from: f32, to: f32| from * (1. - t) + to * t;
    Rgba {
        r: along(a.r, b.r),
        g: along(a.g, b.g),
        b: along(a.b, b.b),
        a: along(a.a, b.a),
    }
}

/// `color` at `t` of its alpha, as it fades in.
pub(crate) fn faded(color: Rgba, t: f32) -> Rgba {
    Rgba {
        a: color.a * t.clamp(0., 1.),
        ..color
    }
}

/// `wash` laid over `ground`, as one colour.
pub(crate) fn over(ground: Rgba, wash: Rgba) -> Rgba {
    let alpha = wash.a + ground.a * (1. - wash.a);
    if alpha <= 0. {
        return ground;
    }
    let channel = |top: f32, under: f32| (top * wash.a + under * ground.a * (1. - wash.a)) / alpha;
    Rgba {
        r: channel(wash.r, ground.r),
        g: channel(wash.g, ground.g),
        b: channel(wash.b, ground.b),
        a: alpha,
    }
}

/// A shadow's layers at `t` of their strength, as they come in.
pub(crate) fn shadow_at(layers: &[Layer], t: f32) -> Vec<BoxShadow> {
    layers
        .iter()
        .map(|layer| BoxShadow {
            color: faded(layer.color, t).into(),
            offset: point(px(0.), px(layer.y)),
            blur_radius: design_tokens::blur_radius(layer.blur),
            spread_radius: px(layer.spread),
        })
        .collect()
}
