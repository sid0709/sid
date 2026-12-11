use gpui::{Action, KeyContext, Keymap, Keystroke};

use super::*;
use crate::{
    address_bar::{NextSuggestion, Submit},
    keymap::Back,
};

/// What a key does first in a field of many lines, among the keys bound before the field's.
fn done_by(keys: &str) -> Box<dyn Action> {
    let mut bindings = vec![
        KeyBinding::new("enter", Submit, Some("AddressBar")),
        KeyBinding::new("down", NextSuggestion, Some("AddressBar")),
        KeyBinding::new("alt-left", Back, None),
    ];
    bindings.extend(key_bindings());
    let contexts =
        ["Browser", "AddressBar Multiline"].map(|context| KeyContext::parse(context).unwrap());
    let (found, _) =
        Keymap::new(bindings).bindings_for_input(&[Keystroke::parse(keys).unwrap()], &contexts);
    found[0].action().boxed_clone()
}

fn is(done: Box<dyn Action>, action: impl Action) -> bool {
    done.partial_eq(&action)
}

#[test]
fn return_sends_and_shift_return_starts_a_line() {
    assert!(is(done_by("enter"), Submit));
    for keys in ["shift-enter", "alt-enter", "ctrl-enter"] {
        assert!(is(done_by(keys), Insert { text: "\n" }), "{keys}");
    }
}

// As the text view of the original composer does with the keys, in a line where
// docs is 9..13 and the whole of it 0..30.

#[test]
fn a_word_motion_stops_at_the_end_that_stays() {
    let on = |selected: Range<usize>, reversed, back, to| {
        pulled(Pull::Stops, &selected, reversed, back, to)
    };
    assert_eq!(on(9..13, true, true, 5), (5..13, true));
    assert_eq!(on(5..13, true, false, 8), (8..13, true));
    assert_eq!(on(14..16, true, false, 18), (16..16, false));
    assert_eq!(on(12..14, false, true, 8), (12..12, false));
    // With nothing selected there is nothing to stop at.
    assert_eq!(on(13..13, false, false, 18), (13..18, false));
}

#[test]
fn a_motion_up_or_down_may_cross_to_the_other_side() {
    let on = pulled(Pull::Moves, &(10..13), true, false, 22);
    assert_eq!(on, (13..22, false));
}

#[test]
fn a_motion_to_an_edge_grows_the_selection_and_gives_none_up() {
    let on = |selected: Range<usize>, back, to| pulled(Pull::Grows, &selected, back, back, to);
    assert_eq!(on(9..13, true, 0), (0..13, true));
    assert_eq!(on(0..13, false, 30), (0..30, false));
    // The newline a selection ends with stays in it, though its line ends before.
    assert_eq!(on(8..19, false, 18), (8..19, false));
}

#[test]
fn the_field_takes_back_and_does_again() {
    let command = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    assert!(is(done_by(&format!("{command}-z")), Undo));
    assert!(is(done_by(&format!("{command}-shift-z")), Redo));
}

#[test]
fn the_arrows_move_the_caret_before_anything_else_takes_them() {
    let down = Go {
        motion: Motion::Down,
        extend: false,
    };
    assert!(is(done_by("down"), down));
    let word = Go {
        motion: Motion::WordBack,
        extend: false,
    };
    let keys = if cfg!(target_os = "macos") {
        "alt-left"
    } else {
        "ctrl-left"
    };
    assert!(is(done_by(keys), word));
}
