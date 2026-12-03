use super::*;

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
