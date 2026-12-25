//! The opening, as the canvas plays it (`st-a`, `st-b`): each part of the start page rises 12 pt into
//! place as it fades in, one after another, and the rainbow arc comes down from 48 pt above. Replay
//! the opening (`BrowserWindow::start_spin`) plays it again. Motion in Settings picks how: Quick is
//! the canvas's, Cinematic slower and from farther, and Still, or the system's Reduce motion, shows
//! everything in place at once.

use std::time::Duration;

use browser_core::StartMotion;
use design_tokens::motion::bezier;
use gpui::{Animation, AnimationExt as _, AnyElement, Div, Img, prelude::*, px};

use super::scene;

/// The canvas's curve for the opening, `cubic-bezier(.2, .8, .2, 1)`.
const CURVE: [f32; 4] = [0.2, 0.8, 0.2, 1.];

/// How the opening plays, in milliseconds and points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Motion {
    /// How long a part takes to rise into place, and from how far below.
    rise: f32,
    travel: f32,
    /// How long the arc takes to come down, and from how far above.
    fall: f32,
    drop: f32,
    /// How long after the part before each part begins.
    step: f32,
}

impl Motion {
    pub(super) fn of(motion: StartMotion) -> Option<Self> {
        if crate::chrome::motion::reduced() {
            return None;
        }
        match motion {
            StartMotion::Still => None,
            StartMotion::Quick => Some(Self {
                rise: 900.,
                travel: 12.,
                fall: 1600.,
                drop: 48.,
                step: 80.,
            }),
            StartMotion::Cinematic => Some(Self {
                rise: 1400.,
                travel: 24.,
                fall: 2400.,
                drop: 96.,
                step: 140.,
            }),
        }
    }
}

/// How far along a part is at `t` of a run `total` long, the part beginning `delay` in and taking
/// `length`: nothing before it begins, all of it once it is done, on the opening's curve between.
fn along(t: f32, total: f32, delay: f32, length: f32) -> f32 {
    bezier(CURVE, ((t * total - delay) / length).clamp(0., 1.))
}

/// The `step`th part of the page (the greeting is 0, the field 1, the shortcuts 2, the tabs to pick
/// up 3), rising into place in the opening's `take`th play.
pub(super) fn rise(part: Div, motion: Option<Motion>, take: usize, step: usize) -> AnyElement {
    let Some(motion) = motion else {
        return part.into_any_element();
    };
    let delay = motion.step * step as f32;
    let total = delay + motion.rise;
    part.relative()
        .with_animation(
            ("start-rise", take * 8 + step),
            Animation::new(Duration::from_secs_f32(total / 1000.)),
            move |part, t| {
                let done = along(t, total, delay, motion.rise);
                part.opacity(done).top(px(motion.travel * (1. - done)))
            },
        )
        .into_any_element()
}

/// The arc of a page `width` wide coming down into place, `strength` opaque at the end.
pub(super) fn arc(
    (arc, strength): (Img, f32),
    width: f32,
    motion: Option<Motion>,
    take: usize,
) -> AnyElement {
    let Some(motion) = motion else {
        return arc.opacity(strength).into_any_element();
    };
    arc.with_animation(
        ("start-arc", take),
        Animation::new(Duration::from_secs_f32(motion.fall / 1000.)),
        move |arc, t| {
            let done = along(t, 1., 0., 1.);
            scene::raised(
                arc.opacity(strength * done),
                width,
                motion.drop * (1. - done),
            )
        },
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_waits_for_its_turn_then_rises_on_the_canvas_curve() {
        // The field begins 80 ms into a run of 980.
        let (total, delay, length) = (980., 80., 900.);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(near(along(0., total, delay, length), 0.));
        assert!(near(along(79. / 980., total, delay, length), 0.));
        assert!(along(81. / 980., total, delay, length) < 0.01);
        assert!(along(0.5, total, delay, length) > 0.8);
        assert!(near(along(1., total, delay, length), 1.));
    }

    #[test]
    fn still_shows_the_page_at_once_and_quick_is_the_canvas() {
        assert_eq!(Motion::of(StartMotion::Still), None);
        let quick = Motion::of(StartMotion::Quick).unwrap();
        assert_eq!(
            (quick.rise, quick.travel, quick.fall, quick.drop),
            (900., 12., 1600., 48.)
        );
        let cinematic = Motion::of(StartMotion::Cinematic).unwrap();
        assert!(cinematic.rise > quick.rise && cinematic.drop > quick.drop);
    }
}
