//! Picking several tabs and dragging them: the model behind ⌘, ⇧ and ⇧⌘ click and the drop of a
//! drag, as Chrome has them.

use super::{DropAt, EngineEvent, GroupColor, NEW_TAB, Tab, TabId, Tabs};

/// A window with `count` tabs in one workspace, the last one in front.
fn window(count: usize) -> (Tabs, Vec<TabId>) {
    let mut tabs = Tabs::default();
    let ids = (0..count)
        .map(|index| tabs.open(format!("https://example.com/{index}")))
        .collect();
    (tabs, ids)
}

/// The ids of the tabs in tab order, hidden ones included.
fn order(tabs: &Tabs) -> Vec<TabId> {
    tabs.iter().map(|tab| tab.id).collect()
}

fn shown(tabs: &Tabs) -> TabId {
    tabs.active().expect("a tab is in front").id
}

fn group_of(tabs: &Tabs, id: TabId) -> Option<String> {
    tabs.iter().find(|tab| tab.id == id)?.group.clone()
}

#[test]
fn a_plain_click_picks_only_that_tab_and_shows_it() {
    let (mut tabs, ids) = window(4);
    tabs.activate(ids[0]);
    tabs.toggle_selection(ids[2]);
    assert_eq!(tabs.selection(), [ids[0], ids[2]]);

    assert!(tabs.select_only(ids[3]));
    assert!(tabs.selection().is_empty());
    assert_eq!(shown(&tabs), ids[3]);
    assert!(!tabs.is_selected(ids[0]));
    assert!(!tabs.select_only(TabId(999)), "no such tab");
}

#[test]
fn cmd_click_adds_and_takes_out_tabs_and_shows_the_tab_clicked() {
    let (mut tabs, ids) = window(5);
    tabs.activate(ids[1]);

    // The tab in front counts as picked before the first click.
    tabs.toggle_selection(ids[3]);
    assert_eq!(tabs.selection(), [ids[1], ids[3]]);
    assert_eq!(shown(&tabs), ids[3]);
    tabs.toggle_selection(ids[4]);
    assert_eq!(tabs.selection(), [ids[1], ids[3], ids[4]]);

    // A tab that is not in front goes out of the picked ones, and the one in front stays.
    tabs.toggle_selection(ids[3]);
    assert_eq!(tabs.selection(), [ids[1], ids[4]]);
    assert_eq!(shown(&tabs), ids[4]);

    // The tab in front goes out: the first tab still picked is shown, and one tab left is no
    // selection.
    tabs.toggle_selection(ids[4]);
    assert!(tabs.selection().is_empty());
    assert_eq!(shown(&tabs), ids[1]);
}

#[test]
fn the_last_picked_tab_cannot_be_taken_out() {
    let (mut tabs, ids) = window(3);
    tabs.activate(ids[1]);
    tabs.toggle_selection(ids[1]);
    assert!(tabs.selection().is_empty());
    assert_eq!(shown(&tabs), ids[1]);
    // A tab that cannot be seen is not picked either.
    tabs.toggle_selection(TabId(999));
    assert!(tabs.selection().is_empty());
}

#[test]
fn shift_click_picks_the_range_from_the_anchor_in_place_of_what_was_picked() {
    let (mut tabs, ids) = window(7);
    tabs.select_only(ids[1]);
    tabs.extend_selection(ids[3]);
    assert_eq!(tabs.selection(), &ids[1..=3]);
    assert_eq!(shown(&tabs), ids[3], "the tab clicked is shown");

    // The anchor stays, so the next ⇧ click counts from it again, and forwards or backwards.
    tabs.extend_selection(ids[5]);
    assert_eq!(tabs.selection(), &ids[1..=5]);
    tabs.extend_selection(ids[0]);
    assert_eq!(tabs.selection(), &ids[0..=1]);
    assert_eq!(tabs.anchor(), Some(ids[1]));

    // The anchor is the tab clicked last with ⌘, not the one in front: the range replaces what
    // was picked, tab 2 included.
    tabs.select_only(ids[2]);
    tabs.toggle_selection(ids[5]);
    assert_eq!(tabs.anchor(), Some(ids[5]));
    tabs.extend_selection(ids[6]);
    assert_eq!(tabs.selection(), [ids[5], ids[6]]);
    assert!(!tabs.is_selected(ids[2]));
}

#[test]
fn shift_click_on_the_anchor_alone_is_no_selection() {
    let (mut tabs, ids) = window(3);
    tabs.select_only(ids[1]);
    tabs.extend_selection(ids[1]);
    assert!(tabs.selection().is_empty());
    assert_eq!(shown(&tabs), ids[1]);
}

#[test]
fn the_anchor_is_the_tab_in_front_after_another_way_of_showing_a_tab() {
    let (mut tabs, ids) = window(6);
    tabs.select_only(ids[0]);
    // ⌃Tab, ⌘1 to ⌘9 and the like show a tab: the next ⇧ click counts from it.
    tabs.activate_place(3);
    tabs.extend_selection(ids[5]);
    assert_eq!(tabs.selection(), &ids[2..=5]);
}

#[test]
fn shift_cmd_click_adds_the_range_to_what_was_picked() {
    let (mut tabs, ids) = window(8);
    tabs.select_only(ids[0]);
    tabs.toggle_selection(ids[2]);
    tabs.add_selection_range(ids[5]);
    assert_eq!(
        tabs.selection(),
        [ids[0], ids[2], ids[3], ids[4], ids[5]],
        "tab 1 was not in the range"
    );
    assert_eq!(shown(&tabs), ids[5]);
    assert_eq!(tabs.anchor(), Some(ids[2]));

    // Backwards from the same anchor, and what was picked stays.
    tabs.add_selection_range(ids[1]);
    assert_eq!(tabs.selection(), &ids[0..=5]);

    // With nothing picked yet the range starts from the tab in front, as ⇧ click does.
    tabs.select_only(ids[6]);
    tabs.add_selection_range(ids[7]);
    assert_eq!(tabs.selection(), [ids[6], ids[7]]);
}

#[test]
fn ranges_go_by_the_strip_with_the_pinned_tabs_first() {
    let (mut tabs, ids) = window(5);
    tabs.toggle_pin(ids[3]);
    assert_eq!(
        tabs.strip_order(),
        [ids[3], ids[0], ids[1], ids[2], ids[4]],
        "the pinned tab is first in the strip, wherever it sits in the tab order"
    );
    tabs.select_only(ids[3]);
    tabs.extend_selection(ids[1]);
    assert_eq!(tabs.selection(), [ids[3], ids[0], ids[1]]);
    assert_eq!(tabs.targets(ids[0]), [ids[3], ids[0], ids[1]]);
    assert_eq!(tabs.targets(ids[4]), [ids[4]]);
}

#[test]
fn a_range_covers_the_tabs_of_a_collapsed_group() {
    let (mut tabs, ids) = window(5);
    assert!(tabs.group_tabs(&[ids[1], ids[2]], "Docs", GroupColor::Red));
    tabs.toggle_group("Docs");
    assert!(tabs.group_collapsed("Docs"));
    tabs.select_only(ids[0]);
    tabs.extend_selection(ids[3]);
    assert_eq!(tabs.selection(), &ids[0..=3]);
}

#[test]
fn tabs_of_other_workspaces_are_never_picked() {
    let (mut tabs, ids) = window(3);
    tabs.switch_workspace(1);
    let first = tabs.open("https://other.example/1".into());
    let second = tabs.open("https://other.example/2".into());

    tabs.toggle_selection(ids[0]);
    tabs.extend_selection(ids[0]);
    tabs.add_selection_range(ids[1]);
    assert!(tabs.selection().is_empty());
    assert_eq!(shown(&tabs), second);

    tabs.select_only(first);
    tabs.extend_selection(second);
    assert_eq!(tabs.selection(), [first, second]);
    // Leaving the workspace ends the picking, and coming back finds none.
    tabs.switch_workspace(0);
    assert!(tabs.selection().is_empty());
    tabs.switch_workspace(1);
    assert!(tabs.selection().is_empty());

    // A tab that goes to another workspace is not picked any more.
    tabs.select_only(first);
    tabs.extend_selection(second);
    assert!(tabs.move_to_workspace(first, 0));
    assert!(tabs.selection().is_empty());
    assert_eq!(shown(&tabs), second);
}

#[test]
fn escape_ends_the_picking_and_leaves_the_tab_in_front() {
    let (mut tabs, ids) = window(4);
    tabs.select_only(ids[0]);
    tabs.extend_selection(ids[2]);
    tabs.clear_selection();
    assert!(tabs.selection().is_empty());
    assert_eq!(shown(&tabs), ids[2]);
    assert_eq!(
        tabs.anchor(),
        Some(ids[2]),
        "the anchor is the tab in front again"
    );
}

#[test]
fn showing_another_tab_ends_the_picking() {
    let (mut tabs, ids) = window(5);
    tabs.select_only(ids[0]);
    tabs.extend_selection(ids[2]);
    // Showing the tab that is in front changes nothing, as a right click in its page does not.
    assert!(tabs.activate(ids[2]));
    assert_eq!(tabs.selection(), &ids[0..=2]);
    // Another tab, picked or not, ends it.
    assert!(tabs.activate(ids[1]));
    assert!(tabs.selection().is_empty());

    // A tab opened in front ends it too.
    tabs.select_only(ids[0]);
    tabs.extend_selection(ids[2]);
    tabs.open(NEW_TAB.into());
    assert!(tabs.selection().is_empty());
}

#[test]
fn tabs_opened_behind_leave_the_picking_alone() {
    let (mut tabs, ids) = window(4);
    tabs.select_only(ids[0]);
    tabs.extend_selection(ids[2]);

    // A link opened in the background: the tab opens, and the one in front is shown again.
    let behind = tabs.keep_selection(|tabs| {
        let id = tabs.open_after(ids[2], "https://behind.example/".into());
        tabs.activate(ids[2]);
        id
    });
    assert_eq!(tabs.selection(), &ids[0..=2]);
    assert_eq!(shown(&tabs), ids[2]);
    assert!(!tabs.is_selected(behind));

    tabs.open_batch(vec!["https://a.example/".into()], None, false);
    assert_eq!(tabs.selection(), &ids[0..=2]);
    assert_eq!(shown(&tabs), ids[2]);

    // Showing another tab inside the change ends the picking, as it does anywhere.
    tabs.keep_selection(|tabs| {
        tabs.activate(ids[3]);
    });
    assert!(tabs.selection().is_empty());

    // A popup in the background is no change to it either.
    tabs.select_only(ids[0]);
    tabs.extend_selection(ids[1]);
    let popup = tabs.reserve_id();
    assert!(tabs.adopt_popup(popup, ids[1], "https://popup.example/".into(), true));
    assert_eq!(tabs.selection(), &ids[0..=1]);
    let popup = tabs.reserve_id();
    assert!(tabs.adopt_popup(popup, ids[1], "https://front.example/".into(), false));
    assert!(tabs.selection().is_empty());
}

#[test]
fn closing_picked_tabs_leaves_the_others_picked_and_one_of_them_in_front() {
    let (mut tabs, ids) = window(6);
    tabs.select_only(ids[1]);
    tabs.extend_selection(ids[4]);
    assert_eq!(shown(&tabs), ids[4]);

    tabs.close(ids[2]);
    assert_eq!(tabs.selection(), [ids[1], ids[3], ids[4]]);
    assert_eq!(shown(&tabs), ids[4]);

    // The tab in front closes: the first of those still picked is in front.
    tabs.close(ids[4]);
    assert_eq!(tabs.selection(), [ids[1], ids[3]]);
    assert_eq!(shown(&tabs), ids[1]);

    // One tab left picked is no selection.
    tabs.close(ids[3]);
    assert!(tabs.selection().is_empty());
    assert_eq!(shown(&tabs), ids[1]);
}

#[test]
fn closing_all_the_picked_tabs_shows_the_tab_next_to_them() {
    let (mut tabs, ids) = window(6);
    tabs.select_only(ids[1]);
    tabs.extend_selection(ids[3]);
    let picked = tabs.selection();
    assert_eq!(tabs.close_tabs(&picked), 3);
    assert!(tabs.selection().is_empty());
    assert_eq!(order(&tabs), [ids[0], ids[4], ids[5]]);
    assert_eq!(shown(&tabs), ids[4]);
}

#[test]
fn pinning_the_picked_tabs_keeps_them_picked() {
    let (mut tabs, ids) = window(5);
    tabs.select_only(ids[1]);
    tabs.extend_selection(ids[2]);
    let picked = tabs.selection();
    tabs.pin_tabs(&picked, true);
    assert!(tabs.iter().filter(|tab| tab.pinned).count() == 2);
    assert_eq!(tabs.selection(), [ids[1], ids[2]]);
    assert_eq!(tabs.strip_order()[..2], [ids[1], ids[2]]);
    tabs.pin_tabs(&picked, false);
    assert!(tabs.iter().all(|tab| !tab.pinned));
    assert_eq!(tabs.selection(), [ids[1], ids[2]]);
}

#[test]
fn a_tab_is_moved_before_or_after_a_tab_that_stays() {
    let (mut tabs, ids) = window(4);
    assert!(tabs.move_tabs(&[ids[0]], DropAt::After(ids[2])));
    assert_eq!(order(&tabs), [ids[1], ids[2], ids[0], ids[3]]);
    assert!(tabs.move_tabs(&[ids[3]], DropAt::Before(ids[1])));
    assert_eq!(order(&tabs), [ids[3], ids[1], ids[2], ids[0]]);

    // Where the tab already is, nothing changes.
    assert!(!tabs.move_tabs(&[ids[3]], DropAt::Before(ids[1])));
    assert!(!tabs.move_tabs(&[ids[1]], DropAt::After(ids[3])));
    assert!(!tabs.move_tabs(&[ids[0]], DropAt::After(ids[2])));
    // A place told by a tab that moves, by a tab that is not here, or no tab to move.
    assert!(!tabs.move_tabs(&[ids[1]], DropAt::Before(ids[1])));
    assert!(!tabs.move_tabs(&[ids[1]], DropAt::Before(TabId(999))));
    assert!(!tabs.move_tabs(&[], DropAt::Before(ids[1])));
    assert_eq!(order(&tabs), [ids[3], ids[1], ids[2], ids[0]]);
}

#[test]
fn moved_tabs_keep_the_order_they_have_and_stay_picked() {
    let (mut tabs, ids) = window(6);
    tabs.select_only(ids[1]);
    tabs.toggle_selection(ids[3]);
    tabs.toggle_selection(ids[4]);
    let picked = tabs.selection();

    // The ids may come in any order: the tabs keep the order of the strip.
    assert!(tabs.move_tabs(&[ids[4], ids[1], ids[3]], DropAt::After(ids[5])));
    assert_eq!(
        order(&tabs),
        [ids[0], ids[2], ids[5], ids[1], ids[3], ids[4]]
    );
    assert_eq!(tabs.selection(), picked);
    assert_eq!(shown(&tabs), ids[4]);

    assert!(tabs.move_tabs(&picked, DropAt::Before(ids[0])));
    assert_eq!(
        order(&tabs),
        [ids[1], ids[3], ids[4], ids[0], ids[2], ids[5]]
    );
    assert_eq!(tabs.selection(), picked);

    // Every tab carried: there is no tab to name the place.
    let all = order(&tabs);
    assert!(!tabs.move_tabs(&all, DropAt::Before(ids[1])));
}

#[test]
fn pinned_tabs_stay_in_front_and_the_others_stay_out_of_the_pinned_area() {
    let (mut tabs, ids) = window(5);
    tabs.toggle_pin(ids[0]);
    tabs.toggle_pin(ids[1]);

    // A tab that is not pinned, dropped before a pinned one, is first of the others.
    assert!(tabs.move_tabs(&[ids[4]], DropAt::Before(ids[0])));
    assert_eq!(tabs.strip_order(), [ids[0], ids[1], ids[4], ids[2], ids[3]]);
    assert!(
        tabs.iter()
            .find(|tab| tab.id == ids[4])
            .is_some_and(|tab| !tab.pinned)
    );

    // A pinned tab dropped after one that is not pinned is last of the pinned.
    assert!(tabs.move_tabs(&[ids[0]], DropAt::After(ids[3])));
    assert_eq!(tabs.strip_order(), [ids[1], ids[0], ids[4], ids[2], ids[3]]);

    // Both kinds at once: each goes to its own side of the line.
    assert!(tabs.move_tabs(&[ids[1], ids[2]], DropAt::After(ids[3])));
    assert_eq!(tabs.strip_order(), [ids[0], ids[1], ids[4], ids[3], ids[2]]);
}

#[test]
fn tabs_dropped_between_two_tabs_of_a_group_join_it_and_leave_it_anywhere_else() {
    let (mut tabs, ids) = window(6);
    assert!(tabs.group_tabs(&[ids[1], ids[2], ids[3]], "Docs", GroupColor::Red));

    // Between two members: the tab joins, with the group's color.
    assert!(tabs.move_tabs(&[ids[5]], DropAt::After(ids[1])));
    assert_eq!(group_of(&tabs, ids[5]).as_deref(), Some("Docs"));
    assert_eq!(tabs.group_color("Docs"), Some(GroupColor::Red));
    assert_eq!(
        order(&tabs),
        [ids[0], ids[1], ids[5], ids[2], ids[3], ids[4]]
    );

    // Moving inside the group keeps the tab in it.
    assert!(tabs.move_tabs(&[ids[3]], DropAt::Before(ids[5])));
    assert_eq!(group_of(&tabs, ids[3]).as_deref(), Some("Docs"));
    assert_eq!(tabs.group_ids("Docs").len(), 4);

    // At either end of the group, or away from it, a tab is not in the group.
    assert!(tabs.move_tabs(&[ids[4]], DropAt::Before(ids[1])));
    assert_eq!(group_of(&tabs, ids[4]), None);
    assert!(tabs.move_tabs(&[ids[2]], DropAt::After(ids[0])));
    assert_eq!(group_of(&tabs, ids[2]), None, "taken out of its group");
    assert_eq!(
        group_of(&tabs, ids[1]).as_deref(),
        Some("Docs"),
        "the others stay"
    );

    // Where a tab already is, it keeps its group: a drag that goes nowhere changes nothing, even
    // at the edge of the group, where a drop would take the tab out of it.
    let before = order(&tabs);
    let last_member = *tabs.group_ids("Docs").last().unwrap();
    let place = before.iter().position(|id| *id == last_member).unwrap();
    assert!(place > 0);
    assert!(!tabs.move_tabs(&[last_member], DropAt::After(before[place - 1])));
    assert_eq!(group_of(&tabs, last_member).as_deref(), Some("Docs"));
    assert_eq!(order(&tabs), before);
}

#[test]
fn pinned_tabs_never_join_a_group() {
    let (mut tabs, ids) = window(5);
    assert!(tabs.group_tabs(&[ids[3], ids[4]], "Docs", GroupColor::Blue));
    tabs.toggle_pin(ids[0]);
    tabs.toggle_pin(ids[1]);
    // Dropped among the group's tabs, a pinned tab lands last among the pinned ones.
    assert!(tabs.move_tabs(&[ids[0]], DropAt::After(ids[3])));
    assert_eq!(group_of(&tabs, ids[0]), None);
    assert!(tabs.iter().find(|tab| tab.id == ids[0]).unwrap().pinned);
    assert_eq!(tabs.strip_order()[..2], [ids[1], ids[0]]);
    assert_eq!(tabs.group_ids("Docs"), [ids[3], ids[4]]);
}

#[test]
fn tabs_of_other_workspaces_keep_their_places_when_tabs_move() {
    let mut tabs = Tabs::default();
    let a = tabs.open("https://a.example/".into());
    let b = tabs.open("https://b.example/".into());
    // A workspace with no tab opens one, which is the hidden one from the first workspace.
    tabs.switch_workspace(1);
    let hidden = shown(&tabs);
    tabs.switch_workspace(0);
    let c = tabs.open("https://c.example/".into());

    assert!(tabs.move_tabs(&[c], DropAt::Before(a)));
    assert_eq!(order(&tabs), [c, a, hidden, b]);
    assert_eq!(tabs.strip_order(), [c, a, b]);
    // A tab that cannot be seen is not moved, and is no place.
    assert!(!tabs.move_tabs(&[hidden], DropAt::Before(a)));
    assert!(!tabs.move_tabs(&[a], DropAt::Before(hidden)));
    assert_eq!(order(&tabs), [c, a, hidden, b]);
}

#[test]
fn tabs_received_from_another_window_land_where_dropped_and_stay_picked() {
    let (source, ids) = window(3);
    let moved: Vec<Tab> = ids
        .iter()
        .filter_map(|id| source.iter().find(|tab| tab.id == *id).cloned())
        .collect();
    let (mut target, theirs) = window(3);

    let received = target.receive_all(&moved[..2], Some(DropAt::Before(theirs[1])), Some(1));
    assert_eq!(received.len(), 2);
    assert_eq!(
        order(&target),
        [theirs[0], received[0], received[1], theirs[1], theirs[2]]
    );
    assert_eq!(target.selection(), received);
    assert_eq!(
        shown(&target),
        received[1],
        "the tab that was in front stays so"
    );

    // One tab alone is no selection, and without a place it is last.
    let one = target.receive_all(&moved[2..], None, None);
    assert!(target.selection().is_empty());
    assert_eq!(shown(&target), one[0]);
    assert_eq!(order(&target).last(), one.first());
    assert!(target.receive_all(&[], None, None).is_empty());
}

#[test]
fn a_new_window_holds_the_tabs_dragged_into_it_and_shows_the_one_that_was_in_front() {
    let (mut source, ids) = window(4);
    source.select_only(ids[0]);
    source.toggle_selection(ids[3]);
    source.toggle_selection(ids[2]);
    assert_eq!(shown(&source), ids[2]);
    let carried: Vec<Tab> = source
        .selection()
        .into_iter()
        .filter_map(|id| source.iter().find(|tab| tab.id == id).cloned())
        .collect();
    let front = carried.iter().position(|tab| tab.id == shown(&source));

    let mut window = Tabs::default();
    let ids_there = window.receive_all(&carried, None, front);
    assert_eq!(ids_there.len(), 3);
    assert_eq!(shown(&window), ids_there[1]);
    assert_eq!(window.selection(), ids_there);
    assert_eq!(
        window
            .iter()
            .map(|tab| tab.address.clone())
            .collect::<Vec<_>>(),
        [
            "https://example.com/0",
            "https://example.com/2",
            "https://example.com/3"
        ]
    );
}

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
