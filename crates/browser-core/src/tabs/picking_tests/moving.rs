//! Moving the picked tabs and dropping them.

use super::*;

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
