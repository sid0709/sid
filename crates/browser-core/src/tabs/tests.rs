use super::*;

#[test]
fn renderer_exit_stays_on_its_tab_until_a_reload() {
    let mut tabs = Tabs::default();
    let evicted = tabs.open("https://example.org/".into());
    let crashed = tabs.open("https://example.com/".into());
    tabs.apply(EngineEvent::Audible(evicted, true));
    tabs.apply(EngineEvent::RendererTerminated(
        evicted,
        RendererExit::MemoryEviction,
    ));
    tabs.apply(EngineEvent::RendererTerminated(
        crashed,
        RendererExit::Crash,
    ));
    let states = || {
        tabs.iter()
            .map(|tab| (tab.renderer_exit, tab.audible))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        states(),
        [
            (Some(RendererExit::MemoryEviction), false),
            (Some(RendererExit::Crash), false)
        ]
    );

    tabs.apply(EngineEvent::Navigation(
        evicted,
        Navigation {
            loading: true,
            ..Navigation::default()
        },
    ));
    assert_eq!(tabs.iter().next().unwrap().renderer_exit, None);
    assert_eq!(
        tabs.active().unwrap().renderer_exit,
        Some(RendererExit::Crash)
    );
    tabs.clear_renderer_exit(crashed);
    assert_eq!(tabs.active().unwrap().renderer_exit, None);
}

#[test]
fn closing_background_and_active_tabs_preserves_selection() {
    let mut tabs = Tabs::default();
    let first = tabs.open(NEW_TAB.into());
    let second = tabs.open("https://example.org/".into());
    let third = tabs.open("https://example.com/".into());
    tabs.activate(second);

    tabs.close(first);
    assert_eq!(tabs.active().unwrap().id, second);
    tabs.close(second);
    assert_eq!(tabs.active().unwrap().id, third);
    assert!(!tabs.apply(EngineEvent::Title(second, "Late event".into())));
}

#[test]
fn restores_active_position_and_skips_unsupported_addresses() {
    let session = Session {
        addresses: vec![
            NEW_TAB.into(),
            "https://example.org/".into(),
            "file:///tmp/a".into(),
        ],
        active: 1,
        ..Session::default()
    };
    let tabs = Tabs::restore(session);
    assert_eq!(tabs.iter().count(), 2);
    assert_eq!(tabs.active().unwrap().address, "https://example.org/");
}

#[test]
fn workspaces_preserve_selection_and_share_pins_after_restore() {
    let mut tabs = Tabs::default();
    let main = tabs.open("https://example.org/".into());
    let pin = tabs.open_page("https://example.com/".into(), "Example".into(), true);
    tabs.activate(main);
    tabs.switch_workspace(1);
    let work = tabs.open("https://www.rust-lang.org/".into());
    assert!(tabs.visible().any(|tab| tab.id == pin));
    assert!(!tabs.visible().any(|tab| tab.id == main));
    let mut restored = Tabs::restore(tabs.snapshot());
    assert_eq!(
        restored.active().unwrap().address,
        tabs.active().unwrap().address
    );
    restored.switch_workspace(0);
    assert_eq!(restored.active().unwrap().address, "https://example.org/");
    tabs.switch_workspace(1);
    assert_eq!(tabs.active().unwrap().id, work);
}

#[test]
fn reordering_keeps_the_selected_tab_and_workspace_order() {
    let mut tabs = Tabs::default();
    let first = tabs.open("https://example.org/".into());
    let second = tabs.open(NEW_TAB.into());
    let third = tabs.open("https://example.com/".into());
    tabs.activate(second);
    assert!(tabs.move_before(third, first));
    assert_eq!(tabs.active().unwrap().id, second);
    assert_eq!(
        tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
        [third, first, second]
    );
}

#[test]
fn closing_a_group_keeps_it_for_reopening_with_its_color() {
    let mut tabs = Tabs::default();
    let first = tabs.open("https://example.org/".into());
    let second = tabs.open("https://example.com/".into());
    let other = tabs.open("https://example.net/".into());
    assert!(tabs.group_tabs(&[first, second], "Research", GroupColor::Red));

    let saved = tabs.saved_group("Research").unwrap();
    assert_eq!(saved.color, GroupColor::Red);
    assert_eq!(saved.tabs.len(), 2);

    assert!(tabs.close_group("Research"));
    assert!(tabs.iter().all(|tab| tab.id != first && tab.id != second));
    assert_eq!(tabs.active().unwrap().id, other);

    let reopened = tabs.reopen().unwrap();
    assert_eq!(tabs.active().unwrap().id, reopened);
    let group: Vec<_> = tabs
        .iter()
        .filter(|tab| tab.group.as_deref() == Some("Research"))
        .collect();
    assert_eq!(group.len(), 2);
    assert!(group.iter().all(|tab| tab.group_color == GroupColor::Red));
}

#[test]
fn a_new_group_gets_a_color_no_other_group_uses() {
    let mut tabs = Tabs::default();
    let first = tabs.open("https://example.org/".into());
    let second = tabs.open("https://example.com/".into());
    tabs.set_group(first, Some("One".into()));
    tabs.set_group(second, Some("Two".into()));
    let one = tabs.group_color("One").unwrap();
    let two = tabs.group_color("Two").unwrap();
    assert_ne!(one, two);
}

#[test]
fn selection_toggles_and_extends_in_tab_order() {
    let mut tabs = Tabs::default();
    let first = tabs.open("https://example.org/".into());
    let second = tabs.open("https://example.com/".into());
    let third = tabs.open("https://example.net/".into());
    tabs.activate(first);

    tabs.toggle_selection(third);
    assert_eq!(tabs.selection(), vec![first, third]);
    tabs.clear_selection();

    // The tab clicked with ⌘ was shown, and a ⇧ click counts from the tab that was clicked last,
    // so the range starts from the first tab again once that one is clicked plainly.
    tabs.select_only(first);
    tabs.extend_selection(third);
    assert_eq!(tabs.selection(), vec![first, second, third]);
    assert_eq!(tabs.targets(second), vec![first, second, third]);
    assert_eq!(tabs.close_tabs(&tabs.selection()), 3);
    assert!(tabs.selection().is_empty());
}

#[test]
fn containers_are_limited_to_the_offered_names() {
    let mut tabs = Tabs::default();
    let id = tabs.open("https://example.org/".into());
    assert!(!tabs.set_container(id, Some("Unknown".into())));
    assert!(tabs.set_container(id, Some("Work".into())));
    let session = tabs.snapshot();
    assert_eq!(session.details[0].container.as_deref(), Some("Work"));
}

#[test]
fn stale_tabs_skip_shown_pinned_and_playing_tabs() {
    let mut tabs = Tabs::default();
    let shown = tabs.open_page("https://example.org/".into(), String::new(), false);
    tabs.open_page("https://example.com/".into(), String::new(), false);
    tabs.open_page("https://example.net/".into(), String::new(), true);
    tabs.open_page("https://example.info/".into(), String::new(), false);
    tabs.activate(shown);
    let mut session = tabs.snapshot();
    for detail in session.details.iter_mut().skip(1) {
        detail.last_viewed_day = Some(10);
    }
    let mut tabs = Tabs::restore(session);
    let id_of =
        |tabs: &Tabs, address: &str| tabs.iter().find(|tab| tab.address == address).unwrap().id;
    let playing = id_of(&tabs, "https://example.info/");
    tabs.apply(EngineEvent::Audible(playing, true));
    let stale = tabs.stale_tabs(20, 7);
    assert_eq!(stale, vec![id_of(&tabs, "https://example.com/")]);
}

#[test]
fn renaming_a_group_keeps_its_tabs_color_and_collapsed_state() {
    let mut tabs = Tabs::default();
    let first = tabs.open("https://example.org/".into());
    let second = tabs.open("https://example.com/".into());
    assert!(tabs.group_tabs(&[first, second], "Work", GroupColor::Red));
    tabs.toggle_group("Work");

    assert!(tabs.rename_group("Work", "  Job  "));
    assert_eq!(tabs.group_ids("Job"), vec![first, second]);
    assert_eq!(tabs.group_color("Job"), Some(GroupColor::Red));
    assert!(tabs.group_collapsed("Job"));
    assert!(tabs.group_ids("Work").is_empty());
    assert!(!tabs.rename_group("Job", "   "));
    assert!(!tabs.rename_group("Job", "Job"));
}

#[test]
fn closed_tabs_round_trip_through_the_profile_newest_last() {
    let mut tabs = Tabs::default();
    let kept = tabs.open("https://example.net/".into());
    tabs.open("https://example.org/".into());
    let org = tabs
        .iter()
        .find(|tab| tab.address.ends_with("org/"))
        .unwrap()
        .id;
    tabs.close(org);
    let group = tabs.open("https://example.com/".into());
    tabs.group_tabs(&[group], "Shop", GroupColor::Green);
    tabs.close_group("Shop");
    tabs.activate(kept);

    let records = tabs.closed_records();
    assert_eq!(records.len(), 2);
    let json = serde_json::to_string(&records).unwrap();
    let parsed: Vec<ClosedRecord> = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, records);

    let mut restored = Tabs::default();
    restored.set_closed_records(&parsed);
    assert_eq!(restored.closed_records(), records);
    let reopened = restored.reopen().unwrap();
    assert_eq!(restored.iter().last().unwrap().id, reopened);
    assert_eq!(restored.group_color("Shop"), Some(GroupColor::Green));
    assert_eq!(restored.recently_closed().len(), 1);
}

#[test]
fn profile_keeps_only_the_newest_closed_records() {
    let mut tabs = Tabs::default();
    for index in 0..25 {
        let id = tabs.open(format!("https://example.org/{index}"));
        tabs.close(id);
    }
    let records = tabs.closed_records();
    assert_eq!(records.len(), 20);
    let mut restored = Tabs::default();
    restored.set_closed_records(&records);
    assert_eq!(restored.recently_closed().len(), 20);
    assert_eq!(
        restored.recently_closed()[19].label(),
        "https://example.org/24"
    );
}

#[test]
fn a_place_selects_tabs_as_the_strip_shows_them() {
    let mut tabs = Tabs::default();
    let first = tabs.open("https://a.example/".into());
    let second = tabs.open("https://b.example/".into());
    let pinned = tabs.open_page("https://pinned.example/".into(), "Pinned".into(), true);
    let last = tabs.open("https://c.example/".into());
    assert!(tabs.activate_place(1));
    assert_eq!(tabs.active().unwrap().id, pinned, "pinned tabs come first");
    assert!(tabs.activate_place(3));
    assert_eq!(tabs.active().unwrap().id, second);
    assert!(tabs.activate_place(9));
    assert_eq!(tabs.active().unwrap().id, last);
    assert!(!tabs.activate_place(7));
    assert_eq!(tabs.active().unwrap().id, last);
    assert!(tabs.activate_place(2));
    assert_eq!(tabs.active().unwrap().id, first);
}

#[test]
fn tabs_of_a_workspace_that_is_gone_go_to_the_first() {
    let mut tabs = Tabs::default();
    let first = tabs.open("https://example.org/".into());
    tabs.switch_workspace(2);
    let second = tabs.open("https://example.com/".into());
    tabs.fit_workspaces(1);
    assert_eq!(tabs.workspace(), 0);
    assert!(tabs.visible().any(|tab| tab.id == first));
    assert!(tabs.visible().any(|tab| tab.id == second));
}

#[test]
fn a_group_is_one_run_of_tabs_and_a_tab_opened_from_it_joins_it() {
    let mut tabs = Tabs::default();
    let first = tabs.open("https://a.example/".into());
    let between = tabs.open("https://b.example/".into());
    let last = tabs.open("https://c.example/".into());
    // Grouping the first and the last brings them together, where the first was.
    assert!(tabs.group_tabs(&[first, last], "Trip", GroupColor::Green));
    let order: Vec<_> = tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(order, [first, last, between]);
    // A tab opened from a tab of the group joins it, with its color.
    let opened = tabs.open_after(first, "https://d.example/".into());
    let tab = tabs.iter().find(|tab| tab.id == opened).unwrap();
    assert_eq!(tab.group.as_deref(), Some("Trip"));
    assert_eq!(tab.group_color, GroupColor::Green);
    assert_eq!(tabs.group_ids("Trip"), [first, opened, last]);
    // One opened from a tab of no group stays out of groups.
    let plain = tabs.open_after(between, "https://e.example/".into());
    assert!(
        tabs.iter()
            .find(|tab| tab.id == plain)
            .unwrap()
            .group
            .is_none()
    );
}

#[test]
fn a_tab_opened_behind_goes_with_the_one_it_came_from_and_leaves_the_person_where_they_are() {
    let mut tabs = Tabs::default();
    let work = tabs.open("https://work.example/".into());
    assert!(tabs.group_tabs(&[work], "Sid", GroupColor::Green));
    assert!(tabs.set_container(work, Some(CONTAINERS[0].into())));
    let last = tabs.open("https://last.example/".into());
    // The person is in another workspace, on the second of two tabs, both picked.
    tabs.switch_workspace(1);
    let first = tabs.open("https://first.example/".into());
    let second = tabs.open("https://second.example/".into());
    tabs.toggle_selection(first);
    tabs.toggle_selection(second);
    tabs.toggle_selection(second);
    let (front, picked) = (tabs.active().unwrap().id, tabs.targets(first));

    let behind = tabs.open_behind(work, "https://behind.example/".into());
    assert_eq!(tabs.workspace(), 1);
    assert_eq!(tabs.active().unwrap().id, front);
    assert_eq!(tabs.targets(first), picked);
    assert!(!tabs.visible().any(|tab| tab.id == behind));
    let order: Vec<_> = tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(order[..3], [work, behind, last]);
    let tab = tabs.iter().find(|tab| tab.id == behind).unwrap();
    assert_eq!((tab.workspace, tab.group.as_deref()), (0, Some("Sid")));
    assert_eq!(tab.group_color, GroupColor::Green);
    assert_eq!(tab.container.as_deref(), Some(CONTAINERS[0]));

    // One that came from a pinned tab, which every workspace shows, is where the person is.
    tabs.toggle_pin(first);
    let near = tabs.open_behind(first, "https://near.example/".into());
    let tab = tabs.iter().find(|tab| tab.id == near).unwrap();
    assert_eq!(
        (tab.workspace, tab.group.as_deref(), tab.pinned),
        (1, None, false)
    );
    assert_eq!(tabs.active().unwrap().id, front);
}
