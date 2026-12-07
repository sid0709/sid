//! What picking leaves out of the session, late events, drops among the pinned tabs, ranges and the close shortcut.

use super::*;

#[test]
fn what_is_picked_is_not_saved_with_the_session() {
    let (mut tabs, ids) = window(3);
    tabs.select_only(ids[0]);
    tabs.extend_selection(ids[2]);
    let restored = Tabs::restore(tabs.snapshot());
    assert!(restored.selection().is_empty());
    assert_eq!(restored.iter().count(), 3);
}

#[test]
fn late_events_for_a_picked_tab_leave_the_picking_alone() {
    let (mut tabs, ids) = window(3);
    tabs.select_only(ids[0]);
    tabs.extend_selection(ids[2]);
    assert!(tabs.apply(EngineEvent::Title(ids[1], "A page".into())));
    assert_eq!(tabs.selection(), &ids[0..=2]);
}

#[test]
fn a_drop_among_the_pinned_tabs_lands_after_them_for_the_tabs_that_are_not_pinned() {
    let (mut tabs, ids) = window(5);
    tabs.toggle_pin(ids[0]);
    tabs.toggle_pin(ids[1]);
    // Before a pinned tab, or between them, tabs that are not pinned land first among the others.
    assert_eq!(
        tabs.landing(&[ids[4]], DropAt::Before(ids[0])),
        Some(DropAt::Before(ids[2]))
    );
    assert_eq!(
        tabs.landing(&[ids[4]], DropAt::After(ids[0])),
        Some(DropAt::Before(ids[2]))
    );
    // Pinned tabs dropped among the others land last among the pinned ones: before the first of
    // the others.
    assert_eq!(
        tabs.landing(&[ids[0]], DropAt::After(ids[3])),
        Some(DropAt::Before(ids[2]))
    );
    // Elsewhere the place is the place, said by the tab that stays after it, or the last one.
    assert_eq!(
        tabs.landing(&[ids[4]], DropAt::After(ids[2])),
        Some(DropAt::Before(ids[3]))
    );
    assert_eq!(
        tabs.landing(&[ids[2]], DropAt::After(ids[4])),
        Some(DropAt::After(ids[4]))
    );
    // Both kinds at once: the place of those that are not pinned.
    assert_eq!(
        tabs.landing(&[ids[1], ids[3]], DropAt::Before(ids[0])),
        Some(DropAt::Before(ids[2]))
    );
    // Nothing to carry, or a place that is carried.
    assert_eq!(tabs.landing(&[], DropAt::Before(ids[0])), None);
    assert_eq!(tabs.landing(&[ids[2]], DropAt::Before(ids[2])), None);
    // What it says is what `move_tabs` does.
    let at = tabs.landing(&[ids[4]], DropAt::Before(ids[0])).unwrap();
    assert!(tabs.move_tabs(&[ids[4]], at));
    assert_eq!(tabs.strip_order(), [ids[0], ids[1], ids[4], ids[2], ids[3]]);
}

#[test]
fn a_range_follows_the_order_the_tabs_are_shown_in() {
    // The sidebar shows the tabs not seen today under the others: tab order is not what it shows.
    let (mut tabs, ids) = window(6);
    let shown = [ids[3], ids[5], ids[0], ids[1], ids[2], ids[4]];
    tabs.select_only(ids[5]);
    tabs.extend_selection_in(&shown, ids[1]);
    assert_eq!(tabs.selection(), [ids[0], ids[1], ids[5]]);
    // Adding the range to what was picked.
    tabs.select_only(ids[3]);
    tabs.toggle_selection(ids[2]);
    tabs.add_selection_range_in(&shown, ids[4]);
    assert_eq!(tabs.selection(), [ids[2], ids[3], ids[4]]);
    // A tab that is not in the order, or that cannot be seen, is no end of a range.
    tabs.select_only(ids[0]);
    tabs.extend_selection_in(&[ids[0]], ids[2]);
    assert!(tabs.selection().is_empty());
    assert_eq!(tabs.active().map(|tab| tab.id), Some(ids[0]));
}

#[test]
fn the_close_shortcut_closes_every_picked_tab_else_the_tab_in_front() {
    let (mut tabs, ids) = window(5);
    tabs.select_only(ids[2]);
    assert_eq!(tabs.close_shortcut_targets(), [ids[2]]);
    // One tab picked alone is no selection: the tab in front.
    tabs.toggle_selection(ids[2]);
    assert_eq!(tabs.close_shortcut_targets(), [ids[2]]);

    tabs.extend_selection(ids[4]);
    let picked = tabs.close_shortcut_targets();
    assert_eq!(picked, [ids[2], ids[3], ids[4]]);
    assert_eq!(tabs.close_tabs(&picked), 3);
    assert_eq!(order(&tabs), [ids[0], ids[1]]);
    assert_eq!(shown(&tabs), ids[1]);
    assert_eq!(tabs.close_shortcut_targets(), [ids[1]]);

    // No tab in front, no tab to close.
    assert_eq!(Tabs::default().close_shortcut_targets(), []);
}
