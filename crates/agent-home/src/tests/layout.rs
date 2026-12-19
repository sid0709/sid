//! Where the canvas puts the parts of the screen, in a window of 1440 by 900.

use gpui::{Bounds, Pixels, TestAppContext, px, size};

use super::Stage;

/// The left, top, right and bottom edge of what is called `name`.
fn place(stage: &mut Stage, name: &str) -> (f32, f32, f32, f32) {
    let bounds: Bounds<Pixels> = stage.at(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    (
        x,
        y,
        x + f32::from(bounds.size.width),
        y + f32::from(bounds.size.height),
    )
}

#[test]
fn the_parts_of_the_screen_stand_where_the_canvas_has_them() {
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    stage.cx.simulate_resize(size(px(1440.), px(900.)));
    stage.cx.run_until_parked();
    // The rail is 268 wide from the top to the bottom of the window.
    assert_eq!(place(&mut stage, "fa-rail"), (0., 0., 268., 900.));
    // The header runs from the rail to the panel, 8 under the top and 40 high; the wires follow, 70 high; the
    // desk, the page when no mission is shown, ends 140 above the bottom, where the row of missions begins.
    assert_eq!(place(&mut stage, "fa-header"), (268., 8., 1004., 48.));
    assert_eq!(place(&mut stage, "fa-wires"), (268., 50., 1004., 120.));
    assert_eq!(place(&mut stage, "fa-desk"), (268., 120., 1004., 760.));
    assert_eq!(place(&mut stage, "fa-dock"), (268., 768., 1004., 892.));
    // At the right, the person's row and the panel under it: 420 wide, 8 from the edge of the window.
    assert_eq!(place(&mut stage, "fa-person"), (1012., 8., 1432., 48.));
    assert_eq!(place(&mut stage, "fa-panel"), (1012., 52., 1432., 892.));

    // A mission's page takes the desk's place, and the rest stands where it did.
    let key = stage.begin("Find the invoice from Hanbit");
    let page = format!("fa-page-{key}");
    assert_eq!(place(&mut stage, &page), (268., 120., 1004., 760.));
    assert_eq!(place(&mut stage, "fa-dock"), (268., 768., 1004., 892.));
    assert_eq!(place(&mut stage, "fa-panel"), (1012., 52., 1432., 892.));

    // With no room for the rail the centre takes its place, the header has the way back to the tabs, and the
    // right side stays.
    stage.cx.simulate_resize(size(px(1000.), px(720.)));
    stage.cx.run_until_parked();
    assert!(!stage.shows("fa-rail") && stage.shows("fa-to-browser"));
    assert_eq!(place(&mut stage, "fa-header"), (8., 8., 564., 48.));
    assert_eq!(place(&mut stage, "fa-panel"), (572., 52., 992., 712.));
}

/// Whether what is called `inner` lies within what is called `outer`.
fn lies_within(stage: &mut Stage, inner: &str, outer: &str) -> bool {
    let (a, b) = (place(stage, inner), place(stage, outer));
    a.0 >= b.0 && a.1 >= b.1 && a.2 <= b.2 && a.3 <= b.3
}

#[test]
fn what_is_in_a_part_of_the_screen_stays_in_it() {
    use sid_harness::{
        mission::Change,
        resource::{ResourceEvent, ResourceKind, ResourceStatus},
    };
    let mut app = TestAppContext::single();
    let mut stage = Stage::open(&mut app);
    stage.cx.simulate_resize(size(px(1440.), px(900.)));
    let key = stage.begin("Find the invoice from Hanbit");
    let started = ResourceEvent {
        run_id: "r1".into(),
        step: 1,
        sequence: 1,
        kind: ResourceKind::App,
        id: "gmail".into(),
        title: "Gmail".into(),
        status: ResourceStatus::Started,
        purpose: None,
        related: None,
    };
    let used = Change::Resources {
        events: vec![started],
    };
    stage.run_says(key, used);
    for (inner, outer) in [
        // The rail: its lines run in what is left under the counts.
        ("fa-today-lines", "fa-rail"),
        // The header: the buttons a run at work allows.
        ("fa-take-1", "fa-header"),
        ("fa-stop-1", "fa-header"),
        ("fa-tab-1", "fa-header"),
        // The wires: what the run uses.
        ("fa-node-0", "fa-wires"),
        // The row of missions: the card of the mission and the one that begins another.
        ("fa-mission-head-1", "fa-dock"),
        ("fa-new-mission", "fa-dock"),
        // The panel: the conversation, and the composer at its foot with the Stop of the mission at work.
        ("fa-chat", "fa-panel"),
        ("fa-composer", "fa-panel"),
        ("fa-stop", "fa-composer"),
        ("fa-side", "fa-panel"),
    ] {
        assert!(
            lies_within(&mut stage, inner, outer),
            "{inner} {:?} is not within {outer} {:?}",
            place(&mut stage, inner),
            place(&mut stage, outer)
        );
    }
    // The composer is at the foot of the panel, and the conversation fills what is above it.
    let (chat, composer) = (
        place(&mut stage, "fa-chat"),
        place(&mut stage, "fa-composer"),
    );
    assert!(
        chat.3 <= composer.1 && composer.3 <= 892.,
        "{chat:?} {composer:?}"
    );
}
