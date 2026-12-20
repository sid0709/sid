//! The move between tabs down the side and tabs across the top, as the canvas plays it (`flipCapture`,
//! `flipPlay`): every tab, the new tab button, and Back, Forward, Reload and the address keep where they
//! were drawn in the frame before, and when the layout changes each slides from there to its new place
//! for 520 ms on the canvas's curve, the first a little before the next (10 ms each, at most 140).
//! Drawing the old place is a shift of the new one (`Window::with_element_offset`) for that time, so the
//! layout itself changes at once. A part that is only in the new layout is simply there. With the
//! system's Reduce motion, or Sid's own, the layout changes without moving.

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use browser_core::TabId;
use design_tokens::motion::ease;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Point, Window, point, px,
};

/// How long a part slides, how much later each one after the first begins, and the most of that.
const SLIDE: Duration = Duration::from_millis(520);
const STAGGER: Duration = Duration::from_millis(10);
const MOST_STAGGER: Duration = Duration::from_millis(140);

/// What moves between the two layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Tab(TabId),
    NewTab,
    Back,
    Forward,
    Reload,
    Address,
}

/// A move that is playing: when it began, and where each part was, with its turn.
struct Run {
    began: Instant,
    from: HashMap<Key, (Point<Pixels>, usize)>,
}

/// Where the parts were last drawn, and the move from there, if one plays. Kept by the window.
#[derive(Default)]
pub(crate) struct Flip {
    drawn: Rc<RefCell<HashMap<Key, Point<Pixels>>>>,
    run: Rc<RefCell<Option<Run>>>,
    /// The layout of the frame before: tabs across the top or not.
    across: Option<bool>,
}

impl Flip {
    /// Called as the window is drawn, with whether its tabs run across the top: where that changed
    /// since the frame before, the parts move from where that frame drew them.
    pub(crate) fn see(&mut self, across: bool) {
        let changed = self.across.is_some_and(|before| before != across);
        self.across = Some(across);
        let mut run = self.run.borrow_mut();
        if run
            .as_ref()
            .is_some_and(|run| run.began.elapsed() > SLIDE + MOST_STAGGER)
        {
            *run = None;
        }
        if !changed || crate::chrome::motion::reduced() {
            return;
        }
        let mut drawn: Vec<(Key, Point<Pixels>)> =
            self.drawn.borrow().iter().map(|(k, p)| (*k, *p)).collect();
        // The parts take their turns from the top of the window down and from left to right, as the
        // canvas's take them in the order of its page.
        drawn.sort_by(|a, b| {
            (a.1.y, a.1.x)
                .partial_cmp(&(b.1.y, b.1.x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        *run = Some(Run {
            began: Instant::now(),
            from: drawn
                .into_iter()
                .enumerate()
                .map(|(turn, (key, place))| (key, (place, turn)))
                .collect(),
        });
        self.drawn.borrow_mut().clear();
    }

    /// Whether a move plays: the strip and the list of tabs draw what is outside them meanwhile, so
    /// a tab is seen all the way.
    pub(crate) fn moving(&self) -> bool {
        self.run.borrow().is_some()
    }

    /// `part`, which moves between the layouts as `key`.
    pub(crate) fn part(&self, key: Key, part: impl IntoElement) -> AnyElement {
        Part {
            key,
            child: part.into_any_element(),
            drawn: self.drawn.clone(),
            run: self.run.clone(),
        }
        .into_any_element()
    }
}

/// How far from its place a part is drawn, `elapsed` into a move: all of the way from `from` to `to`
/// at first, none once its turn has slid.
fn offset(
    from: Point<Pixels>,
    to: Point<Pixels>,
    turn: usize,
    elapsed: Duration,
) -> (Point<Pixels>, bool) {
    let delay = (STAGGER * turn as u32).min(MOST_STAGGER);
    let along = elapsed.saturating_sub(delay).as_secs_f32() / SLIDE.as_secs_f32();
    if along >= 1. {
        return (point(px(0.), px(0.)), false);
    }
    let left = 1. - ease(along.clamp(0., 1.));
    (point((from.x - to.x) * left, (from.y - to.y) * left), true)
}

struct Part {
    key: Key,
    child: AnyElement,
    drawn: Rc<RefCell<HashMap<Key, Point<Pixels>>>>,
    run: Rc<RefCell<Option<Run>>>,
}

impl IntoElement for Part {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Part {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let to = bounds.origin;
        self.drawn.borrow_mut().insert(self.key, to);
        let shift = self.run.borrow().as_ref().and_then(|run| {
            let (from, turn) = *run.from.get(&self.key)?;
            Some(offset(from, to, turn, run.began.elapsed()))
        });
        match shift {
            Some((shift, moving)) => {
                if moving {
                    window.request_animation_frame();
                }
                window.with_element_offset(shift, |window| {
                    self.child.prepaint(window, cx);
                });
            }
            None => {
                self.child.prepaint(window, cx);
            }
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    #[test]
    fn a_part_starts_where_it_was_and_ends_where_it_is() {
        let (from, to) = (at(20., 300.), at(400., 60.));
        let (start, moving) = offset(from, to, 0, Duration::ZERO);
        assert!(moving);
        assert_eq!(start, at(-380., 240.));
        let (end, moving) = offset(from, to, 0, SLIDE);
        assert!(!moving);
        assert_eq!(end, at(0., 0.));
    }

    #[test]
    fn later_parts_wait_their_turn_up_to_the_most() {
        let (from, to) = (at(0., 100.), at(0., 0.));
        // The fifth part has not begun 40 ms in; the thirtieth waits no more than 140 ms.
        assert_eq!(
            offset(from, to, 5, Duration::from_millis(40)).0,
            at(0., 100.)
        );
        assert!(offset(from, to, 30, Duration::from_millis(150)).0.y < px(100.));
        assert!(!offset(from, to, 30, SLIDE + MOST_STAGGER).1);
    }

    #[test]
    fn only_a_change_of_layout_starts_a_move() {
        let mut flip = Flip::default();
        flip.drawn.borrow_mut().insert(Key::Back, at(10., 10.));
        flip.see(true);
        assert!(!flip.moving());
        flip.see(true);
        assert!(!flip.moving());
        flip.see(false);
        assert!(flip.moving());
        assert!(
            flip.run
                .borrow()
                .as_ref()
                .is_some_and(|run| run.from.contains_key(&Key::Back))
        );
    }
}
