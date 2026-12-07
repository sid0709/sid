//! Picking tabs with clicks, closing them and pinning them.

use super::*;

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
