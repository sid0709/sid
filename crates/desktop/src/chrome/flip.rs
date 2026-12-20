//! How the tabs move, as the canvas plays it (`flipCapture`, `flipPlay`): every tab, a group's head,
//! the new tab button, and Back, Forward, Reload and the address keep where they were drawn in the
//! frame before. When the tabs go from down the side to across the top or back, each slides from
//! there to its new place for 520 ms on the canvas's curve, one a little after another (10 ms each, at
//! most 140). When the tabs change places in their strip (dragged, moved, a group folded or opened, a
//! tab opened or closed), each slides for 200 ms, all together; a tab that was not drawn before comes
//! out from under its group's head when it has one, as a group opens, and is simply there otherwise.
//! Drawing the old place is a shift of the new one (`Window::with_element_offset`) for that time, so
//! the layout itself changes at once. With the system's Reduce motion, or Sid's own, nothing moves.

use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    time::{Duration, Instant},
};

use browser_core::TabId;
use design_tokens::motion::ease;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Point, Window, point, px,
};

/// How long a part takes to go to the other layout, how much later each one after the first begins,
/// and the most of that.
const LAYOUT: Duration = Duration::from_millis(520);
const STAGGER: Duration = Duration::from_millis(10);
const MOST_STAGGER: Duration = Duration::from_millis(140);
/// How long a part slides to its new place in the same layout.
const SLIDE: Duration = Duration::from_millis(200);

/// What moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Tab(TabId),
    /// A group's head, by its name.
    Group(u64),
    NewTab,
    Back,
    Forward,
    Reload,
    Address,
}

impl Key {
    /// The head of the group `name`.
    pub(crate) fn group(name: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        name.hash(&mut hasher);
        Self::Group(hasher.finish())
    }
}

/// What a move is: to the other layout, or to new places in the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Layout,
    Slide,
}

impl Kind {
    /// How long a part of this move takes, and how long after the move began the part at `turn`
    /// begins.
    fn timing(self, turn: usize) -> (Duration, Duration) {
        match self {
            Self::Layout => (LAYOUT, (STAGGER * turn as u32).min(MOST_STAGGER)),
            Self::Slide => (SLIDE, Duration::ZERO),
        }
    }

    /// How long the whole move takes.
    fn total(self) -> Duration {
        match self {
            Self::Layout => LAYOUT + MOST_STAGGER,
            Self::Slide => SLIDE,
        }
    }
}

/// A move that is playing: what it is, when it began, and where each part was, with its turn.
struct Run {
    kind: Kind,
    began: Instant,
    from: HashMap<Key, (Point<Pixels>, usize)>,
}

/// Where the parts were last drawn, and the move from there, if one plays. Kept by the window.
#[derive(Default)]
pub(crate) struct Flip {
    drawn: Rc<RefCell<HashMap<Key, Point<Pixels>>>>,
    run: Rc<RefCell<Option<Run>>>,
    /// The layout of the frame before (tabs across the top or not), and its tabs' order, groups and
    /// folds (`shape`).
    across: Option<bool>,
    shape: Option<u64>,
}

impl Flip {
    /// Called as the window is drawn, with whether its tabs run across the top and the shape of its
    /// strip (`BrowserWindow::strip_shape`): where either changed since the frame before, the parts
    /// move from where that frame drew them.
    pub(crate) fn see(&mut self, across: bool, shape: u64) {
        let turned = self.across.is_some_and(|before| before != across);
        let reshaped = self.shape.is_some_and(|before| before != shape);
        self.across = Some(across);
        self.shape = Some(shape);
        let mut run = self.run.borrow_mut();
        if run
            .as_ref()
            .is_some_and(|run| run.began.elapsed() > run.kind.total())
        {
            *run = None;
        }
        let kind = match (turned, reshaped) {
            (true, _) => Kind::Layout,
            (false, true) => Kind::Slide,
            (false, false) => return,
        };
        if crate::chrome::motion::reduced() {
            *run = None;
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
            kind,
            began: Instant::now(),
            from: drawn
                .into_iter()
                .enumerate()
                .map(|(turn, (key, place))| (key, (place, turn)))
                .collect(),
        });
        self.drawn.borrow_mut().clear();
    }

    /// Whether the tabs move to the other layout: the strip and the list of tabs draw what is outside
    /// them meanwhile, so a tab is seen all the way.
    pub(crate) fn moving(&self) -> bool {
        self.run
            .borrow()
            .as_ref()
            .is_some_and(|run| run.kind == Kind::Layout)
    }

    /// `part`, which moves as `key`.
    pub(crate) fn part(&self, key: Key, part: impl IntoElement) -> AnyElement {
        self.part_from(key, None, part)
    }

    /// `part`, which moves as `key`, and which, when it was not drawn before, comes out from where
    /// `origin` was (a tab from under its group's head).
    pub(crate) fn part_from(
        &self,
        key: Key,
        origin: Option<Key>,
        part: impl IntoElement,
    ) -> AnyElement {
        Part {
            key,
            origin,
            child: part.into_any_element(),
            drawn: self.drawn.clone(),
            run: self.run.clone(),
        }
        .into_any_element()
    }
}

/// The shape of a window's strip, as the moves follow it: the space, and the order, the group, the
/// fold and the pin of each tab it shows. Any change of it slides the tabs to their new places.
pub(crate) fn shape_of(tabs: &browser_core::Tabs) -> u64 {
    let mut hasher = DefaultHasher::new();
    tabs.workspace().hash(&mut hasher);
    for id in tabs.strip_order() {
        id.hash(&mut hasher);
        if let Some(tab) = tabs.iter().find(|tab| tab.id == id) {
            tab.pinned.hash(&mut hasher);
            tab.group.hash(&mut hasher);
            if let Some(group) = &tab.group {
                tabs.group_collapsed(group).hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

/// How far from its place a part is drawn, `elapsed` into a move of `kind`: all of the way from `from`
/// to `to` at first, none once its turn has gone by.
fn offset(
    from: Point<Pixels>,
    to: Point<Pixels>,
    turn: usize,
    kind: Kind,
    elapsed: Duration,
) -> (Point<Pixels>, bool) {
    let (length, delay) = kind.timing(turn);
    let along = elapsed.saturating_sub(delay).as_secs_f32() / length.as_secs_f32();
    if along >= 1. {
        return (point(px(0.), px(0.)), false);
    }
    let left = 1. - ease(along.clamp(0., 1.));
    (point((from.x - to.x) * left, (from.y - to.y) * left), true)
}

struct Part {
    key: Key,
    origin: Option<Key>,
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
        let shift = self.run.borrow().as_ref().and_then(|run| {
            let (from, turn) = run
                .from
                .get(&self.key)
                .or_else(|| run.from.get(&self.origin?))
                .copied()?;
            Some(offset(from, to, turn, run.kind, run.began.elapsed()))
        });
        // Where it is seen now: a move that begins meanwhile starts from there.
        let seen = shift.map_or(to, |(shift, _)| to + shift);
        self.drawn.borrow_mut().insert(self.key, seen);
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
        let (start, moving) = offset(from, to, 0, Kind::Layout, Duration::ZERO);
        assert!(moving);
        assert_eq!(start, at(-380., 240.));
        let (end, moving) = offset(from, to, 0, Kind::Layout, LAYOUT);
        assert!(!moving);
        assert_eq!(end, at(0., 0.));
    }

    #[test]
    fn later_parts_wait_their_turn_up_to_the_most() {
        let (from, to) = (at(0., 100.), at(0., 0.));
        // The fifth part has not begun 40 ms in; the thirtieth waits no more than 140 ms.
        assert_eq!(
            offset(from, to, 5, Kind::Layout, Duration::from_millis(40)).0,
            at(0., 100.)
        );
        assert!(
            offset(from, to, 30, Kind::Layout, Duration::from_millis(150))
                .0
                .y
                < px(100.)
        );
        assert!(!offset(from, to, 30, Kind::Layout, LAYOUT + MOST_STAGGER).1);
    }

    #[test]
    fn in_the_same_layout_every_part_slides_at_once_and_soon() {
        let (from, to) = (at(100., 0.), at(0., 0.));
        assert!(
            offset(from, to, 30, Kind::Slide, Duration::from_millis(10))
                .0
                .x
                < px(100.)
        );
        assert!(!offset(from, to, 30, Kind::Slide, SLIDE).1);
    }

    #[test]
    fn a_change_of_layout_or_of_the_strips_shape_starts_a_move() {
        let mut flip = Flip::default();
        flip.drawn.borrow_mut().insert(Key::Back, at(10., 10.));
        flip.see(true, 1);
        assert!(flip.run.borrow().is_none());
        flip.see(true, 1);
        assert!(flip.run.borrow().is_none());
        flip.see(false, 1);
        assert!(flip.moving());
        assert!(
            flip.run
                .borrow()
                .as_ref()
                .is_some_and(|run| run.from.contains_key(&Key::Back))
        );
        // A new order of the tabs in the same layout slides them, which is no layout move.
        flip.drawn.borrow_mut().insert(Key::Back, at(10., 10.));
        flip.see(false, 2);
        assert!(!flip.moving());
        assert!(
            flip.run
                .borrow()
                .as_ref()
                .is_some_and(|run| run.kind == Kind::Slide)
        );
    }

    #[test]
    fn a_group_is_known_by_its_name() {
        assert_eq!(Key::group("Trip"), Key::group("Trip"));
        assert_ne!(Key::group("Trip"), Key::group("Work"));
    }
}
