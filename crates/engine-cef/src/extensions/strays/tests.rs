use super::{Decision, Registry, extension_page_address, is_blank};

#[test]
fn what_a_window_starts_with_is_blank() {
    for blank in [
        "",
        "about:blank",
        "chrome://newtab",
        "chrome://newtab/",
        "chrome://new-tab-page/",
        "chrome://new-tab-page/?r=1#a",
        "chrome://new-tab-page-third-party/",
    ] {
        assert!(is_blank(blank), "{blank}");
    }
    for shown in [
        "https://example.org/",
        "chrome://extensions/",
        "chrome-extension://abc/",
    ] {
        assert!(!is_blank(shown), "{shown}");
    }
}

#[test]
fn a_web_page_is_taken_with_the_blank_windows_around_it() {
    let mut strays = Registry::default();
    // The window Chromium makes for a card, with its new-tab page; then the extension's page
    // lands in it as a second tab.
    strays.created(1);
    assert_eq!(
        strays.address_changed(1, "chrome://newtab/"),
        Decision::Wait
    );
    // The new-tab page as it loads is still nothing to keep a window for.
    assert_eq!(
        strays.address_changed(1, "chrome://new-tab-page/"),
        Decision::Wait
    );
    strays.created(2);
    let decision = strays.address_changed(2, "https://getadblock.com/en/installed/?u=1");
    assert_eq!(
        decision,
        Decision::Adopt {
            address: "https://getadblock.com/en/installed/?u=1".into(),
            close: vec![2, 1],
        }
    );
    // Both are given up: what they report while they close changes nothing.
    assert_eq!(
        strays.address_changed(2, "https://getadblock.com/other"),
        Decision::Wait
    );
    assert_eq!(
        strays.address_changed(1, "https://x.example/"),
        Decision::Wait
    );
    strays.ended(1);
    strays.ended(2);
    assert!(strays.addresses.is_empty() && strays.taken.is_empty());
}

#[test]
fn a_page_of_chromiums_own_keeps_its_window() {
    let mut strays = Registry::default();
    strays.created(7);
    assert_eq!(
        strays.address_changed(7, "chrome://settings/"),
        Decision::Keep
    );
    assert_eq!(
        strays.address_changed(7, "file:///tmp/a.html"),
        Decision::Keep
    );
}

#[test]
fn an_extension_page_is_a_tab_when_its_id_is_one() {
    let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
    assert_eq!(
        extension_page_address(&format!("chrome-extension://{id}/dashboard.html#a")),
        Some(format!("chrome-extension://{id}/dashboard.html#a"))
    );
    assert_eq!(
        extension_page_address("chrome-extension://short/a.html"),
        None
    );
    assert_eq!(extension_page_address("https://example.org/"), None);
    let mut strays = Registry::default();
    strays.created(3);
    let page = format!("chrome-extension://{id}/welcome.html");
    assert_eq!(
        strays.address_changed(3, &page),
        Decision::Adopt {
            address: page,
            close: vec![3]
        }
    );
}
