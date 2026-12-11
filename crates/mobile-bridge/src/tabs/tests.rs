use super::*;

fn browser() -> MobileBrowser {
    MobileBrowser::new(String::new())
}

fn load(browser: &MobileBrowser, id: u64, address: &str, title: &str) {
    browser.committed(id, address.into(), title.into(), false, false, false);
}

#[test]
fn mobile_sessions_restore_the_selected_real_page() {
    let browser = browser();
    let first = browser.state().active.unwrap();
    let second = browser.open("https://example.org".into(), false, false);
    browser.committed(
        second,
        "https://example.org/about".into(),
        "Example".into(),
        false,
        true,
        false,
    );
    assert_eq!(browser.state().active.unwrap().title, "Example");
    browser.close(first.id);
    let restored = MobileBrowser::new(browser.session());
    let active = restored.state().active.unwrap();
    assert_eq!(active.address, "https://example.org/about");
    assert!(!active.can_go_back);
}

#[test]
fn a_new_browser_has_one_start_page_and_junk_opens_one_too() {
    let browser = browser();
    let state = browser.state();
    assert_eq!(state.tabs.len(), 1);
    assert!(state.active.as_ref().unwrap().is_start_page);
    assert!(!state.private_mode);

    let opened = browser.open("javascript:alert(1)".into(), false, false);
    assert!(browser.state().active.unwrap().is_start_page);
    browser.close(opened);
    let opened = browser.open("file:///private".into(), false, false);
    assert_eq!(browser.state().active.unwrap().id, opened);
    assert!(browser.state().active.unwrap().is_start_page);
}

#[test]
fn closing_the_last_regular_tab_leaves_a_new_one() {
    let browser = browser();
    let only = browser.state().active.unwrap();
    browser.close(only.id);
    let state = browser.state();
    assert_eq!(state.tabs.len(), 1);
    assert!(state.active.unwrap().is_start_page);
    // An id that is not there changes nothing.
    browser.close(12345);
    assert_eq!(browser.state().tabs.len(), 1);
}

#[test]
fn private_tabs_are_a_set_of_their_own_with_ids_of_their_own() {
    let browser = browser();
    let regular = browser.state().active.unwrap();
    let private = browser.open("https://secret.example/".into(), true, false);
    assert_ne!(private, regular.id);
    assert_eq!(private & PRIVATE_BIT, PRIVATE_BIT);

    let state = browser.state();
    assert!(state.private_mode);
    assert_eq!(state.tabs.len(), 1);
    assert!(state.active.as_ref().unwrap().private);
    assert_eq!((state.normal_count, state.private_count), (1, 1));

    // Selecting a regular tab brings the regular set back.
    browser.select(regular.id);
    let state = browser.state();
    assert!(!state.private_mode);
    assert_eq!(state.active.unwrap().id, regular.id);
    // And a private tab brings private mode.
    browser.select(private);
    assert!(browser.state().private_mode);
}

#[test]
fn private_tabs_are_not_saved_nor_remembered_as_closed() {
    let browser = browser();
    let private = browser.open("https://secret.example/".into(), true, false);
    load(&browser, private, "https://secret.example/a", "Secret");
    let saved = browser.session();
    assert!(!saved.contains("secret.example"), "{saved}");
    assert!(!MobileBrowser::new(saved).state().private_mode);

    browser.close(private);
    let state = browser.state();
    assert!(
        !state.private_mode,
        "the last private tab ends private mode"
    );
    assert_eq!(state.private_count, 0);
    assert!(browser.recently_closed().is_empty());
    assert!(!browser.can_reopen_closed());
}

#[test]
fn closing_all_private_tabs_ends_private_mode_and_a_regular_set_keeps_one_tab() {
    let browser = browser();
    browser.open("https://a.example/".into(), true, false);
    browser.open("https://b.example/".into(), true, false);
    assert_eq!(browser.state().private_count, 2);
    browser.close_all(true);
    let state = browser.state();
    assert_eq!((state.private_count, state.private_mode), (0, false));

    browser.open("https://c.example/".into(), false, false);
    browser.close_all(false);
    let state = browser.state();
    assert_eq!(state.normal_count, 1);
    assert!(state.active.unwrap().is_start_page);
}

#[test]
fn a_background_tab_leaves_the_page_in_front_alone() {
    let browser = browser();
    let front = browser.state().active.unwrap().id;
    let background = browser.open("https://bg.example/".into(), false, true);
    let state = browser.state();
    assert_eq!(state.tabs.len(), 2);
    assert_eq!(state.active.unwrap().id, front);
    browser.select(background);
    assert_eq!(browser.state().active.unwrap().id, background);

    // A private tab opened behind does not bring private mode.
    browser.open("https://p.example/".into(), true, true);
    let state = browser.state();
    assert!(!state.private_mode);
    assert_eq!(state.private_count, 1);
}

#[test]
fn reports_for_a_tab_find_it_in_either_set() {
    let browser = browser();
    let private = browser.open("https://p.example/".into(), true, false);
    browser.committed(
        private,
        "https://p.example/next".into(),
        "Private page".into(),
        true,
        true,
        false,
    );
    let tab = browser.state().active.unwrap();
    assert_eq!(tab.address, "https://p.example/next");
    assert!(tab.loading && tab.can_go_back && !tab.can_go_forward);
    // A tab that is gone, and an address that is no web page, change nothing.
    browser.committed(
        999,
        "https://x.example/".into(),
        "x".into(),
        false,
        false,
        false,
    );
    browser.committed(
        private,
        "javascript:1".into(),
        "Title".into(),
        false,
        false,
        false,
    );
    let tab = browser.state().active.unwrap();
    assert_eq!(tab.address, "https://p.example/next");
    assert_eq!(tab.title, "Title");
}

#[test]
fn closed_regular_tabs_can_be_opened_again_newest_first() {
    let browser = browser();
    let a = browser.open("https://a.example/".into(), false, false);
    load(&browser, a, "https://a.example/", "A");
    let b = browser.open("https://b.example/".into(), false, false);
    load(&browser, b, "https://b.example/", "B");
    browser.close(a);
    browser.close(b);
    let closed = browser.recently_closed();
    assert_eq!(closed.len(), 2);
    assert_eq!(closed[0].address, "https://b.example/");
    assert!(browser.can_reopen_closed());

    let reopened = browser.reopen_closed_at(closed[1].index).unwrap();
    assert_eq!(browser.state().active.unwrap().id, reopened);
    assert_eq!(
        browser.state().active.unwrap().address,
        "https://a.example/"
    );
    let reopened = browser.reopen_closed().unwrap();
    assert_eq!(browser.state().active.unwrap().id, reopened);
    assert!(browser.reopen_closed().is_none());
}

#[test]
fn tabs_move_within_a_set_and_duplicate_next_to_themselves() {
    let browser = browser();
    let first = browser.state().active.unwrap().id;
    let second = browser.open("https://b.example/".into(), false, false);
    let third = browser.open("https://c.example/".into(), false, false);
    let order = |browser: &MobileBrowser| -> Vec<u64> {
        browser.state().tabs.iter().map(|tab| tab.id).collect()
    };
    assert_eq!(order(&browser), [first, second, third]);
    assert!(browser.move_before(third, first));
    assert_eq!(order(&browser), [third, first, second]);
    assert!(!browser.move_before(third, third));
    let private = browser.open("https://p.example/".into(), true, true);
    assert!(!browser.move_before(third, private), "sets are not mixed");

    let copy = browser.duplicate(first).unwrap();
    assert_eq!(order(&browser), [third, first, copy, second]);
    assert_eq!(browser.state().active.unwrap().id, copy);
}

#[test]
fn open_tabs_match_the_address_bar_words_but_not_the_one_in_front() {
    let browser = browser();
    let first = browser.open("https://docs.example/guide".into(), false, false);
    load(&browser, first, "https://docs.example/guide", "The Guide");
    let second = browser.open("https://news.example/".into(), false, false);
    load(&browser, second, "https://news.example/", "News");
    let matches = browser.tab_matches("guide".into(), 5);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].id, first);
    assert!(
        browser.tab_matches("news".into(), 5).is_empty(),
        "it is in front"
    );
    assert!(browser.tab_matches("  ".into(), 5).is_empty());
}
