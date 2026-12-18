use std::sync::Arc;

use browser_core::{TabId, Tabs};
use gpui::RenderImage;

use super::{Favicons, SITES_KEPT, same_site};

fn picture() -> Arc<RenderImage> {
    Arc::new(RenderImage::new([image::Frame::new(
        image::RgbaImage::new(1, 1),
    )]))
}

fn ids(count: usize) -> Vec<TabId> {
    let mut tabs = Tabs::default();
    (0..count)
        .map(|_| tabs.open("about:blank".into()))
        .collect()
}

#[test]
fn a_site_keeps_its_icon_across_its_own_pages_only() {
    assert!(same_site(
        "https://stackoverflow.com/questions",
        "https://stackoverflow.com/questions/1/why?tab=newest#answer"
    ));
    assert!(same_site(
        "https://example.org/",
        "https://example.org:443/a"
    ));
    assert!(!same_site("https://example.org/", "http://example.org/"));
    assert!(!same_site(
        "https://example.org/",
        "https://www.example.org/"
    ));
    assert!(!same_site(
        "https://example.org/",
        "https://example.org:8443/"
    ));
    assert!(!same_site("https://a.example/", "sid://settings"));
    assert!(same_site("not an address", "not an address"));
}

#[test]
fn a_tab_that_comes_to_a_site_the_window_has_shown_has_its_icon_from_the_start() {
    let [first, second] = ids(2)[..] else {
        unreachable!()
    };
    let mut icons = Favicons::default();
    let youtube = picture();
    assert!(
        icons
            .keep(first, "https://www.youtube.com/".into(), youtube.clone())
            .is_empty()
    );
    // Another tab opens a video: before its page sends an icon, the site's is there.
    let shown = icons.of(second, "https://www.youtube.com/watch?v=JMJ2DDsXsf");
    assert!(shown.is_some_and(|shown| Arc::ptr_eq(&shown, &youtube)));
    // A site the window has not shown has none.
    assert!(icons.of(second, "https://example.org/").is_none());
    assert!(icons.of(second, "not an address").is_none());
    // The first tab's page is closed: the site's icon stays for the next tab.
    assert!(icons.forget(first).is_none(), "the site still keeps it");
    assert!(icons.of(second, "https://www.youtube.com/").is_some());
}

#[test]
fn a_page_s_own_icon_comes_before_the_site_s() {
    let [first, second] = ids(2)[..] else {
        unreachable!()
    };
    let mut icons = Favicons::default();
    let (old, new) = (picture(), picture());
    icons.keep(first, "https://example.org/a".into(), old.clone());
    icons.keep(second, "https://example.org/b".into(), new.clone());
    let own = icons.of(first, "https://example.org/c").unwrap();
    assert!(Arc::ptr_eq(&own, &old));
    // Away from the site its icon came with, the tab shows the icon of the site it is on.
    let elsewhere = picture();
    icons.keep(second, "https://other.example/".into(), elsewhere.clone());
    let shown = icons.of(first, "https://other.example/x").unwrap();
    assert!(Arc::ptr_eq(&shown, &elsewhere));
}

#[test]
fn icons_nothing_keeps_are_let_go_of_and_the_sites_kept_are_capped() {
    let tabs = ids(SITES_KEPT + 1);
    let mut icons = Favicons::default();
    let first = picture();
    assert!(
        icons
            .keep(tabs[0], "https://site0.example/".into(), first.clone())
            .is_empty()
    );
    // A new icon of the same page and site: the old one is kept for nothing.
    let again = picture();
    let gone = icons.keep(tabs[0], "https://site0.example/".into(), again);
    assert_eq!(gone.len(), 1);
    assert!(Arc::ptr_eq(&gone[0], &first));
    // More sites than are kept: the one shown longest ago goes, once no page keeps its icon.
    assert!(icons.forget(tabs[0]).is_none());
    let mut let_go = 0;
    for (at, tab) in tabs.iter().enumerate().skip(1) {
        let_go += icons
            .keep(*tab, format!("https://site{at}.example/"), picture())
            .len();
    }
    assert_eq!(let_go, 1, "site0's icon, kept by no page");
    assert!(icons.of(tabs[0], "https://site0.example/").is_none());
    assert!(
        icons
            .of(tabs[0], &format!("https://site{SITES_KEPT}.example/"))
            .is_some()
    );
}
