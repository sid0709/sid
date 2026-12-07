//! Mouse gestures: hold the right button and drag. What the path means is decided here, from the
//! points the page saw: its direction strokes (left, right, up, down), what each stroke or pair of
//! strokes does, and whether a page menu that arrived while the button was down is shown or let go.
//!
//! Gestures are off until the person turns them on. A plain right click, and a drag shorter than
//! the threshold, are not gestures: the page menu opens as it always does.

use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};

use crate::TabId;

/// The shortest drag, in pixels, that counts as a gesture, and the stroke a direction must make.
pub const DEFAULT_THRESHOLD: u16 = 24;
pub const MIN_THRESHOLD: u16 = 10;
pub const MAX_THRESHOLD: u16 = 120;
/// The most strokes a gesture has.
pub const MAX_STROKES: usize = 2;

/// A direction of the pointer, as a stroke of a gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Up, Self::Down];

    pub fn key(self) -> char {
        match self {
            Self::Left => 'L',
            Self::Right => 'R',
            Self::Up => 'U',
            Self::Down => 'D',
        }
    }

    pub fn from_key(key: char) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|direction| direction.key() == key)
    }

    /// The arrow that shows it.
    pub fn arrow(self) -> char {
        match self {
            Self::Left => '←',
            Self::Right => '→',
            Self::Up => '↑',
            Self::Down => '↓',
        }
    }
}

/// The strokes of a path, from the points the pointer went through (page pixels, y down). A stroke
/// is a move of at least `stroke` pixels along one axis, clear of the other: a diagonal waits until
/// it is one or the other. A direction after itself is the same stroke. At most `MAX_STROKES`.
pub fn recognize(points: &[(f64, f64)], stroke: f64) -> Vec<Direction> {
    let mut strokes: Vec<Direction> = Vec::new();
    let Some(&first) = points.first() else {
        return strokes;
    };
    let stroke = stroke.max(1.);
    let mut anchor = first;
    for &point in &points[1..] {
        let (dx, dy) = (point.0 - anchor.0, point.1 - anchor.1);
        let (along, across) = if dx.abs() >= dy.abs() {
            (dx.abs(), dy.abs())
        } else {
            (dy.abs(), dx.abs())
        };
        if along < stroke {
            continue;
        }
        // Too diagonal to say: keep going until it is clear.
        if across > along * 0.6 {
            continue;
        }
        let direction = if dx.abs() >= dy.abs() {
            if dx < 0. {
                Direction::Left
            } else {
                Direction::Right
            }
        } else if dy < 0. {
            Direction::Up
        } else {
            Direction::Down
        };
        if strokes.last() != Some(&direction) {
            if strokes.len() == MAX_STROKES {
                // A third stroke is a wobble, not a gesture.
                return Vec::new();
            }
            strokes.push(direction);
        }
        anchor = point;
    }
    strokes
}

/// How a gesture is written: its strokes' letters, `L`, `DR`.
pub fn key_of(strokes: &[Direction]) -> String {
    strokes.iter().map(|direction| direction.key()).collect()
}

/// What a gesture can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureAction {
    Back,
    Forward,
    NewTab,
    CloseTab,
    Reload,
    ReopenTab,
    PreviousTab,
    NextTab,
    ScrollTop,
    ScrollBottom,
    /// Nothing: the gesture is left unused.
    None,
}

impl GestureAction {
    /// Every action, in the order the editor offers them: its key and its English name.
    pub const OPTIONS: [(Self, &'static str, &'static str); 11] = [
        (Self::None, "none", "Nothing"),
        (Self::Back, "back", "Back"),
        (Self::Forward, "forward", "Forward"),
        (Self::NewTab, "new-tab", "New tab"),
        (Self::CloseTab, "close-tab", "Close tab"),
        (Self::Reload, "reload", "Reload"),
        (Self::ReopenTab, "reopen-tab", "Reopen closed tab"),
        (Self::PreviousTab, "previous-tab", "Previous tab"),
        (Self::NextTab, "next-tab", "Next tab"),
        (Self::ScrollTop, "scroll-top", "Scroll to top"),
        (Self::ScrollBottom, "scroll-bottom", "Scroll to bottom"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(action, _, _)| *action == self)
            .map_or("none", |(_, key, _)| key)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .iter()
            .find(|(_, name, _)| *name == key)
            .map(|(action, _, _)| *action)
    }
}

/// The gestures the editor shows, in its order: the four strokes, then the pairs.
pub fn patterns() -> Vec<String> {
    let mut patterns: Vec<String> = Direction::ALL
        .into_iter()
        .map(|direction| direction.key().to_string())
        .collect();
    for first in Direction::ALL {
        for second in Direction::ALL {
            if first != second {
                patterns.push(format!("{}{}", first.key(), second.key()));
            }
        }
    }
    patterns
}

/// Whether `pattern` is a gesture the editor knows: one stroke, or two different ones.
pub fn is_pattern(pattern: &str) -> bool {
    let strokes: Vec<Option<Direction>> = pattern.chars().map(Direction::from_key).collect();
    match strokes.as_slice() {
        [Some(_)] => true,
        [Some(first), Some(second)] => first != second,
        _ => false,
    }
}

/// What the person chose for gestures.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GesturePreferences {
    /// Off until turned on.
    pub enabled: bool,
    /// The shortest drag that counts, in pixels.
    pub threshold: u16,
    /// What each gesture does, by its letters. A gesture with no entry does nothing.
    pub map: BTreeMap<String, GestureAction>,
}

impl Default for GesturePreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold: DEFAULT_THRESHOLD,
            map: BTreeMap::from([
                ("L".into(), GestureAction::Back),
                ("R".into(), GestureAction::Forward),
                ("U".into(), GestureAction::NewTab),
                ("D".into(), GestureAction::CloseTab),
            ]),
        }
    }
}

impl GesturePreferences {
    /// The threshold, kept within what makes sense.
    pub fn stroke(&self) -> f64 {
        f64::from(self.threshold.clamp(MIN_THRESHOLD, MAX_THRESHOLD))
    }

    /// What a path does: the action of the gesture its points make, when it has one.
    pub fn action_for(&self, points: &[(f64, f64)]) -> Option<GestureAction> {
        let strokes = recognize(points, self.stroke());
        if strokes.is_empty() {
            return None;
        }
        self.map
            .get(&key_of(&strokes))
            .copied()
            .filter(|action| *action != GestureAction::None)
    }

    /// What a gesture is set to do.
    pub fn action(&self, pattern: &str) -> GestureAction {
        self.map
            .get(pattern)
            .copied()
            .unwrap_or(GestureAction::None)
    }

    /// Sets what a gesture does. False for a pattern the editor does not know.
    pub fn set(&mut self, pattern: &str, action: GestureAction) -> bool {
        if !is_pattern(pattern) {
            return false;
        }
        if action == GestureAction::None {
            self.map.remove(pattern);
        } else {
            self.map.insert(pattern.to_owned(), action);
        }
        true
    }

    /// Goes back to the gestures a profile starts with.
    pub fn reset_map(&mut self) {
        self.map = Self::default().map;
    }
}

/// How long a page menu that comes before anything is heard of the button is held.
const HOLD_UNKNOWN: Duration = Duration::from_millis(350);
/// How long a page menu waits while the button is down, if its release is never heard of.
const HOLD_DOWN: Duration = Duration::from_secs(8);
/// How long after the button was let go a page menu is still its.
const LATE: Duration = Duration::from_millis(500);

/// What to do with a page menu that was held back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Release<T> {
    /// Show it: the button went up without a gesture.
    Show(T),
    /// Let it go: the drag was a gesture.
    Drop,
}

/// The page menu and the right button. Chromium asks for the page menu when the button goes down on
/// a Mac and when it comes up elsewhere, so a gesture cannot be told from a click in time to keep
/// the menu from opening. The menu is held until the page says how the button came up.
///
/// Time is given by the caller, so that the rules are tested with any clock.
#[derive(Debug)]
pub struct MenuHold<T, I> {
    held: Option<(TabId, T, I)>,
    down: Option<(TabId, I)>,
    ended: Option<(TabId, bool, I)>,
}

impl<T, I> Default for MenuHold<T, I> {
    fn default() -> Self {
        Self {
            held: None,
            down: None,
            ended: None,
        }
    }
}

impl<T, I> MenuHold<T, I>
where
    I: Copy + Clock,
{
    /// The right button went down on a page.
    pub fn pressed(&mut self, tab: TabId, now: I) {
        self.down = Some((tab, now));
        self.ended = None;
    }

    /// The button came up; `gesture` says whether the drag was one.
    pub fn released(&mut self, tab: TabId, gesture: bool, now: I) -> Option<Release<T>> {
        self.down = None;
        self.ended = Some((tab, gesture, now));
        let (held_tab, menu, since) = self.held.take()?;
        if held_tab != tab {
            // Another page's menu is not this release's to settle.
            self.held = Some((held_tab, menu, since));
            return None;
        }
        Some(if gesture {
            Release::Drop
        } else {
            Release::Show(menu)
        })
    }

    /// A page asked for its menu. Shown now, dropped, or held (nothing returned).
    pub fn menu(&mut self, tab: TabId, menu: T, now: I) -> Option<Release<T>> {
        if let Some((ended_tab, gesture, at)) = self.ended
            && ended_tab == tab
            && now.since(at) <= LATE
        {
            return Some(if gesture {
                Release::Drop
            } else {
                Release::Show(menu)
            });
        }
        self.held = Some((tab, menu, now));
        None
    }

    /// Lets a menu go that waited for a word that did not come: a page that tells nothing of its
    /// button (an internal page, or one the bridge does not reach) gets its menu a moment late.
    pub fn tick(&mut self, now: I) -> Option<Release<T>> {
        let (tab, since) = self.held.as_ref().map(|(tab, _, at)| (*tab, *at))?;
        let waited = now.since(since);
        let limit = match self.down {
            Some((down_tab, _)) if down_tab == tab => HOLD_DOWN,
            _ => HOLD_UNKNOWN,
        };
        if waited < limit {
            return None;
        }
        let (_, menu, _) = self.held.take()?;
        self.down = None;
        Some(Release::Show(menu))
    }

    /// A tab went: what is held for it goes with it.
    pub fn forget(&mut self, tab: TabId) {
        if self.held.as_ref().is_some_and(|(held, _, _)| *held == tab) {
            self.held = None;
        }
        if self.down.is_some_and(|(down, _)| down == tab) {
            self.down = None;
        }
    }

    pub fn is_holding(&self) -> bool {
        self.held.is_some()
    }
}

/// A moment, as the hold counts time.
pub trait Clock {
    /// How long since `earlier`.
    fn since(self, earlier: Self) -> Duration;
}

impl Clock for std::time::Instant {
    fn since(self, earlier: Self) -> Duration {
        self.saturating_duration_since(earlier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clock for the tests: milliseconds.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Ms(u64);

    impl Clock for Ms {
        fn since(self, earlier: Self) -> Duration {
            Duration::from_millis(self.0.saturating_sub(earlier.0))
        }
    }

    fn tab(number: u64) -> TabId {
        let mut tabs = crate::Tabs::default();
        let mut id = tabs.open("https://a.example/".into());
        for _ in 0..number {
            id = tabs.open("https://b.example/".into());
        }
        id
    }

    fn line(from: (f64, f64), to: (f64, f64)) -> Vec<(f64, f64)> {
        (0..=10)
            .map(|step| {
                let at = f64::from(step) / 10.;
                (from.0 + (to.0 - from.0) * at, from.1 + (to.1 - from.1) * at)
            })
            .collect()
    }

    #[test]
    fn a_straight_drag_is_one_stroke_in_its_direction() {
        let at = |to| recognize(&line((200., 200.), to), 24.);
        assert_eq!(at((100., 200.)), [Direction::Left]);
        assert_eq!(at((300., 205.)), [Direction::Right]);
        assert_eq!(at((200., 100.)), [Direction::Up]);
        assert_eq!(at((195., 330.)), [Direction::Down]);
    }

    #[test]
    fn a_short_drag_and_a_plain_click_are_not_gestures() {
        assert!(recognize(&[], 24.).is_empty());
        assert!(recognize(&[(10., 10.)], 24.).is_empty());
        assert!(recognize(&line((100., 100.), (110., 104.)), 24.).is_empty());
        // The same drag is a gesture for a person who asked for a shorter threshold.
        assert_eq!(
            recognize(&line((100., 100.), (115., 100.)), 10.),
            [Direction::Right]
        );
    }

    #[test]
    fn two_strokes_make_one_gesture_and_the_same_direction_twice_is_one_stroke() {
        let mut path = line((200., 100.), (200., 220.));
        path.extend(line((200., 220.), (320., 220.)));
        assert_eq!(recognize(&path, 24.), [Direction::Down, Direction::Right]);
        let mut straight = line((100., 100.), (180., 100.));
        straight.extend(line((180., 100.), (300., 102.)));
        assert_eq!(recognize(&straight, 24.), [Direction::Right]);
    }

    #[test]
    fn a_diagonal_waits_until_it_is_clear_and_a_wobble_is_nothing() {
        // A diagonal that ends up going right.
        let mut path = line((100., 100.), (140., 130.));
        path.extend(line((140., 130.), (260., 134.)));
        assert_eq!(recognize(&path, 24.), [Direction::Right]);
        // Three strokes are a scribble.
        let mut scribble = line((100., 100.), (200., 100.));
        scribble.extend(line((200., 100.), (200., 200.)));
        scribble.extend(line((200., 200.), (100., 200.)));
        assert!(recognize(&scribble, 24.).is_empty());
    }

    #[test]
    fn the_four_strokes_start_as_back_forward_new_tab_and_close_tab() {
        let preferences = GesturePreferences::default();
        assert!(!preferences.enabled);
        let drag = |to| preferences.action_for(&line((200., 200.), to));
        assert_eq!(drag((100., 200.)), Some(GestureAction::Back));
        assert_eq!(drag((300., 200.)), Some(GestureAction::Forward));
        assert_eq!(drag((200., 100.)), Some(GestureAction::NewTab));
        assert_eq!(drag((200., 300.)), Some(GestureAction::CloseTab));
        assert_eq!(drag((205., 195.)), None);
    }

    #[test]
    fn what_a_gesture_does_can_be_changed_and_a_pair_can_be_set() {
        let mut preferences = GesturePreferences::default();
        assert!(preferences.set("L", GestureAction::Reload));
        assert!(preferences.set("DR", GestureAction::ReopenTab));
        assert!(preferences.set("U", GestureAction::None));
        assert!(!preferences.set("LL", GestureAction::Back));
        assert!(!preferences.set("X", GestureAction::Back));
        assert!(!preferences.set("LRU", GestureAction::Back));
        assert_eq!(preferences.action("L"), GestureAction::Reload);
        assert_eq!(preferences.action("U"), GestureAction::None);
        let mut path = line((200., 100.), (200., 220.));
        path.extend(line((200., 220.), (320., 220.)));
        assert_eq!(
            preferences.action_for(&path),
            Some(GestureAction::ReopenTab)
        );
        // A gesture set to nothing is no gesture.
        assert_eq!(
            preferences.action_for(&line((200., 200.), (200., 100.))),
            None
        );
        preferences.reset_map();
        assert_eq!(preferences.action("L"), GestureAction::Back);
        assert_eq!(preferences.action("DR"), GestureAction::None);
    }

    #[test]
    fn every_pattern_of_the_editor_is_a_pattern_and_every_action_has_a_key() {
        let patterns = patterns();
        assert_eq!(patterns.len(), 4 + 12);
        assert!(patterns.iter().all(|pattern| is_pattern(pattern)));
        for (action, key, _) in GestureAction::OPTIONS {
            assert_eq!(GestureAction::from_key(key), Some(action));
            assert_eq!(action.key(), key);
        }
        assert_eq!(GestureAction::from_key("fly"), None);
    }

    #[test]
    fn a_windows_gesture_choices_are_committed_each_on_its_own() {
        use crate::Profile;
        let previous = Profile::default();
        assert!(!previous.preferences.gestures.enabled);
        let older: Profile = serde_json::from_str(r#"{"preferences":{}}"#).unwrap();
        assert_eq!(older.preferences.gestures, GesturePreferences::default());
        let mut edited = previous.clone();
        edited.preferences.gestures.enabled = true;
        edited.preferences.gestures.threshold = 40;
        edited.preferences.gestures.set("L", GestureAction::Reload);
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.preferences.gestures, edited.preferences.gestures);
        // A window that left them alone keeps what another window chose.
        let mut other = stored.clone();
        other.preferences.warn_on_quit = !other.preferences.warn_on_quit;
        assert!(stored.apply_changes(&edited, &other));
        assert!(stored.preferences.gestures.enabled);
        // Each is committed on its own.
        for change in [
            |profile: &mut Profile| profile.preferences.gestures.enabled = false,
            |profile: &mut Profile| profile.preferences.gestures.threshold = 60,
            |profile: &mut Profile| {
                profile
                    .preferences
                    .gestures
                    .set("R", GestureAction::NextTab);
            },
        ] {
            let mut changed = stored.clone();
            change(&mut changed);
            let mut target = stored.clone();
            assert!(target.apply_changes(&stored, &changed));
            assert_eq!(target.preferences.gestures, changed.preferences.gestures);
        }
    }

    #[test]
    fn gestures_are_off_and_old_profiles_read_with_the_defaults() {
        let preferences: GesturePreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(preferences, GesturePreferences::default());
        let text = serde_json::to_string(&GesturePreferences::default()).unwrap();
        assert_eq!(
            serde_json::from_str::<GesturePreferences>(&text).unwrap(),
            GesturePreferences::default()
        );
    }

    // A Mac asks for the menu as the button goes down.
    #[test]
    fn a_menu_that_comes_with_the_press_is_shown_when_the_button_comes_up_plain() {
        let mut hold = MenuHold::<&str, Ms>::default();
        let one = tab(0);
        hold.pressed(one, Ms(0));
        assert_eq!(hold.menu(one, "menu", Ms(2)), None);
        assert!(hold.is_holding());
        assert_eq!(hold.tick(Ms(100)), None);
        assert_eq!(
            hold.released(one, false, Ms(150)),
            Some(Release::Show("menu"))
        );
        assert!(!hold.is_holding());
    }

    #[test]
    fn a_menu_that_comes_with_the_press_is_let_go_when_the_drag_was_a_gesture() {
        let mut hold = MenuHold::<&str, Ms>::default();
        let one = tab(0);
        hold.pressed(one, Ms(0));
        hold.menu(one, "menu", Ms(1));
        assert_eq!(hold.released(one, true, Ms(400)), Some(Release::Drop));
    }

    // Elsewhere the menu is asked for as the button comes up, after the page has said so.
    #[test]
    fn a_menu_that_comes_after_the_release_follows_the_release() {
        let mut hold = MenuHold::<&str, Ms>::default();
        let one = tab(0);
        hold.pressed(one, Ms(0));
        assert_eq!(hold.released(one, false, Ms(90)), None);
        assert_eq!(hold.menu(one, "menu", Ms(95)), Some(Release::Show("menu")));
        hold.pressed(one, Ms(1_000));
        assert_eq!(hold.released(one, true, Ms(1_300)), None);
        assert_eq!(hold.menu(one, "menu", Ms(1_320)), Some(Release::Drop));
        // A menu long after is a new one.
        assert_eq!(hold.menu(one, "later", Ms(5_000)), None);
        assert!(hold.is_holding());
    }

    #[test]
    fn a_menu_the_page_says_nothing_of_comes_a_moment_late() {
        let mut hold = MenuHold::<&str, Ms>::default();
        let one = tab(0);
        assert_eq!(hold.menu(one, "menu", Ms(0)), None);
        assert_eq!(hold.tick(Ms(300)), None);
        assert_eq!(hold.tick(Ms(350)), Some(Release::Show("menu")));
        assert_eq!(hold.tick(Ms(400)), None);
    }

    #[test]
    fn a_button_that_is_never_heard_of_again_does_not_keep_the_menu_for_ever() {
        let mut hold = MenuHold::<&str, Ms>::default();
        let one = tab(0);
        hold.pressed(one, Ms(0));
        hold.menu(one, "menu", Ms(1));
        assert_eq!(hold.tick(Ms(5_000)), None);
        assert_eq!(hold.tick(Ms(8_001)), Some(Release::Show("menu")));
    }

    #[test]
    fn another_pages_release_leaves_a_held_menu_alone_and_a_closed_tab_takes_its_menu() {
        let mut hold = MenuHold::<&str, Ms>::default();
        let (one, two) = (tab(0), tab(1));
        hold.menu(one, "menu", Ms(0));
        assert_eq!(hold.released(two, false, Ms(10)), None);
        assert!(hold.is_holding());
        hold.forget(one);
        assert!(!hold.is_holding());
        assert_eq!(hold.tick(Ms(10_000)), None);
    }
}
