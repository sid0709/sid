//! Windows Chromium's own UI makes without being asked: the window it opens to show an extension's
//! "added" card (`FindOrCreateVisibleBrowser`: Sid's pages are not tabbed windows, so Chromium
//! makes a Chrome window with a new-tab page in it), a page an extension opens when it is
//! installed (`chrome.tabs.create`, which then lands in that window), a link from one of
//! Chromium's pages. CEF asks the browser process for a client for such a browser
//! (`CefBrowserProcessHandler::GetDefaultClient`); with none the browser is unmanaged and keeps
//! Sid from shutting down until someone closes it.
//!
//! What such a window shows decides what Sid does with it:
//! - a web page, or an extension's own page: it is a tab of Sid's window, opened from its address,
//!   and the Chromium window (with the new-tab page it was made with) is closed;
//! - a page of Chromium's own, or one Sid cannot open in a tab: the window stays as Chromium made
//!   it (Sid only keeps track, so that quitting closes it).
//!
//! On a Mac the window is kept invisible until it is decided, and one that stays blank (a window
//! made only to show a card) is closed after a moment instead of staying invisible.
//!
//! Only the engine's own thread (CEF's UI thread) makes and ends these browsers.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

use browser_core::{EngineEvent, TabId};
use cef::*;

/// How long a window that shows nothing is kept before it is closed.
const BLANK_FOR: Duration = Duration::from_millis(3500);

/// What to do with a stray window once its address is known.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Not known yet: a blank page, or the new-tab page a Chrome window starts with.
    Wait,
    /// A page Sid shows in a tab: `address` opens as one, and the strays `close` (the page's own
    /// and the blank ones of its window) go.
    Adopt { address: String, close: Vec<i32> },
    /// A page of Chromium's own: the window stays as Chromium made it.
    Keep,
}

/// What Sid knows of the strays: the address each one last had, and which are already given up.
#[derive(Default)]
struct Registry {
    addresses: BTreeMap<i32, String>,
    taken: BTreeSet<i32>,
}

impl Registry {
    fn created(&mut self, id: i32) {
        self.addresses.entry(id).or_default();
    }

    fn ended(&mut self, id: i32) {
        self.addresses.remove(&id);
        self.taken.remove(&id);
    }

    fn address_changed(&mut self, id: i32, address: &str) -> Decision {
        self.addresses.insert(id, address.to_owned());
        if self.taken.contains(&id) || is_blank(address) {
            return Decision::Wait;
        }
        let Some(address) = tab_address(address) else {
            return Decision::Keep;
        };
        let mut close = vec![id];
        close.extend(
            self.addresses
                .iter()
                .filter(|(other, shown)| {
                    **other != id && !self.taken.contains(other) && is_blank(shown)
                })
                .map(|(other, _)| *other),
        );
        self.taken.extend(close.iter().copied());
        Decision::Adopt { address, close }
    }
}

/// Whether `address` is what a window shows before it shows anything: a blank page or the new-tab
/// page a Chrome window starts with. `chrome://newtab` becomes `chrome://new-tab-page/` (Google's,
/// with its doodle and "Customize Chromium") or the third-party one as it loads, and a window kept
/// for that was the Chromium window left beside Sid after an install (2026-12-11).
fn is_blank(address: &str) -> bool {
    let page = address
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('/');
    matches!(
        page,
        "" | "about:blank"
            | "chrome://newtab"
            | "chrome://new-tab-page"
            | "chrome://new-tab-page-third-party"
            | "chrome-search://local-ntp/local-ntp.html"
    )
}

/// The address a tab of Sid's opens for `address`, or none for a page it cannot show.
fn tab_address(address: &str) -> Option<String> {
    browser_core::web_address(address).or_else(|| extension_page_address(address))
}

#[derive(Default)]
struct State {
    registry: Registry,
    browsers: Vec<Browser>,
    /// When each stray was made, for the blank ones that are closed after a moment.
    made: BTreeMap<i32, Instant>,
    /// Where an adopted page goes: the window the person was last in, and its shown tab.
    target: Option<(Sender<EngineEvent>, TabId)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Names the window an adopted page opens in, and a tab of it: called as a window shows a page
/// or takes the keyboard, so that it is the window the person is using.
pub(crate) fn set_target(sender: &Sender<EngineEvent>, tab: TabId) {
    crate::cdp_bridge::name_tab_target(sender, tab);
    STATE.with_borrow_mut(|state| state.target = Some((sender.clone(), tab)));
}

/// Makes a stray window invisible and deaf to the mouse, or visible again. Only on a Mac so far:
/// elsewhere a stray is seen for the moment it takes to be decided.
fn set_visible(browser: &Browser, visible: bool) {
    #[cfg(target_os = "macos")]
    if let Some(host) = browser.host() {
        crate::host::macos::set_stray_visible(&host, visible);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (browser, visible);
}

fn close(id: i32) {
    let browser = STATE.with_borrow(|state| {
        state
            .browsers
            .iter()
            .find(|browser| browser.identifier() == id)
            .cloned()
    });
    if let Some(host) = browser.and_then(|browser| browser.host()) {
        host.close_browser(1);
    }
}

wrap_life_span_handler! {
    struct StrayLifespan {}
    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                let id = browser.identifier();
                // Invisible until it is known what the window is for.
                set_visible(browser, false);
                STATE.with_borrow_mut(|state| {
                    state.browsers.push(browser.clone());
                    state.registry.created(id);
                    state.made.insert(id, Instant::now());
                });
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                let id = browser.identifier();
                STATE.with_borrow_mut(|state| {
                    state.browsers.retain(|stray| stray.identifier() != id);
                    state.registry.ended(id);
                    state.made.remove(&id);
                });
            }
        }
    }
}

wrap_display_handler! {
    struct StrayDisplay {}
    impl DisplayHandler {
        fn on_address_change(
            &self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>,
        ) {
            let (Some(browser), Some(frame), Some(url)) = (browser, frame, url) else { return };
            if frame.is_main() == 0 {
                return;
            }
            decide(browser, &url.to_string());
        }
    }
}

/// What the window at `address` is for, and doing it.
fn decide(browser: &Browser, address: &str) {
    let id = browser.identifier();
    let (decision, target) = STATE.with_borrow_mut(|state| {
        (
            state.registry.address_changed(id, address),
            state.target.clone(),
        )
    });
    match decision {
        Decision::Wait => {}
        Decision::Keep => {
            set_visible(browser, true);
            crate::diagnostics::line(
                "stray",
                "a window Chromium made shows a page of its own: kept",
            );
        }
        Decision::Adopt {
            address,
            close: ids,
        } => {
            let Some((sender, tab)) = target else {
                // No window of Sid's to open it in: the window stays as Chromium made it.
                set_visible(browser, true);
                return;
            };
            let host = url::Url::parse(&address)
                .ok()
                .and_then(|url| url.host_str().map(str::to_owned))
                .unwrap_or_default();
            crate::diagnostics::line(
                "stray",
                &format!("a window Chromium made shows a page ({host}): opened as a tab of Sid's"),
            );
            if sender.send(EngineEvent::OpenTab(tab, address)).is_ok() {
                for id in ids {
                    close(id);
                }
            } else {
                set_visible(browser, true);
            }
        }
    }
}

/// Called as often as events are taken: a stray that has shown nothing for a moment (the window
/// Chromium makes to show a card, with a new-tab page in it) is closed.
pub(crate) fn tick() {
    let now = Instant::now();
    let old: Vec<i32> = STATE.with_borrow(|state| {
        state
            .made
            .iter()
            .filter(|(id, made)| {
                now.duration_since(**made) > BLANK_FOR
                    && state
                        .registry
                        .addresses
                        .get(id)
                        .is_some_and(|a| is_blank(a))
                    && !state.registry.taken.contains(id)
            })
            .map(|(id, _)| *id)
            .collect()
    });
    for id in old {
        crate::diagnostics::line("stray", "a window Chromium made showed nothing: closed");
        STATE.with_borrow_mut(|state| state.made.remove(&id));
        close(id);
    }
}

wrap_client! {
    struct Stray {}
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(StrayLifespan::new())
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(StrayDisplay::new())
        }
    }
}

/// The client of a browser Chromium makes by itself.
pub(crate) fn client() -> Client {
    Stray::new()
}

/// Closes every such browser that is still open: Sid is quitting.
pub(crate) fn close_all() {
    let strays = STATE.with_borrow(|state| state.browsers.clone());
    for stray in strays {
        if let Some(host) = stray.host() {
            host.close_browser(1);
        }
    }
}

/// The address of a page an extension made, `chrome-extension://<id>/<path>`, which a tab of
/// Sid's shows as Chromium's own extension pages are shown (it is the engine that loads it).
pub(crate) fn extension_page_address(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    if url.scheme() != "chrome-extension" {
        return None;
    }
    let id = url.host_str()?;
    super::is_extension_id(id).then(|| url.into())
}

#[cfg(test)]
mod tests {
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
}
