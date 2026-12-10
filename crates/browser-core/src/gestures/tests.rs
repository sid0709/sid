//! Tests of the mouse gestures.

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
