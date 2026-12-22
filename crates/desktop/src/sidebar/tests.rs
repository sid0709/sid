mod kept;
mod record;
mod sent;

use gpui::{App, TestAppContext};
use sid_harness::mission::Change;

use super::{Sidebar, box_width, first_line};
use crate::locale::testing::drawn_in;

/// `act` done in a panel with no window round it, with Sid's screens in English.
fn in_a_panel<R>(act: impl FnOnce(&mut Sidebar, &mut App) -> R) -> R {
    TestAppContext::single().update(|cx| {
        let mut sidebar = Sidebar::new(cx);
        drawn_in(false, || act(&mut sidebar, cx)).0
    })
}

/// A change of the chat's mission as the window takes one (`mission.rs`): the harness records it, and the panel shows
/// what it recorded.
fn record(sidebar: &mut Sidebar, change: Change, cx: &mut App) {
    let mission = sidebar.mission.clone();
    let event = sidebar.missions.record(&mission, change);
    sidebar.show(&event.expect("the chat has a mission").change, cx);
}

#[test]
fn a_task_of_many_lines_shows_its_first_where_one_fits() {
    assert_eq!(first_line("Open the docs"), "Open the docs");
    assert_eq!(
        first_line("Open the docs \nthen sum them up"),
        "Open the docs…"
    );
}

#[test]
fn the_panel_is_the_canvas_card_with_the_room_round_it_while_the_window_has_the_room() {
    // 400 px for the card and 8 px each side for its box.
    let card = f32::from(design_tokens::agent::WIDTH);
    let room = 2. * f32::from(design_tokens::agent::ROOM);
    // The canvas's own window is wide: the card is as big as it gets.
    assert_eq!(box_width(1440.), card + room);
    // A narrower window gives it less.
    assert_eq!(box_width(700.), 380. + room);
    // And never most of a small one.
    assert_eq!(box_width(400.), 400. * 0.65 + room);
}
