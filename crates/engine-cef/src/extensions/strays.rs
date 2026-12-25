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
//! On a Mac and on Windows the window is kept invisible until it is decided, and one that stays blank
//! (a window made only to show a card) is closed after a moment instead of staying invisible. CEF
//! names the browser before it is joined to its window, and Chromium shows the window, in front and
//! with the keyboard, in the same breath: so the window is hidden from the first moment it can be
//! found (a task right after, then every tick), with the card that hangs from it, and the keyboard
//! goes back to the window that had it. Hiding it only when it was named did nothing, and the Chromium
//! window with its new-tab page and its "added" card stayed on screen (2026-12-11). On Windows it is
//! looked for as the browser is named, too (`host/windows/stray.rs`).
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

#[cfg(target_os = "macos")]
use crate::host::macos::stray;
#[cfg(target_os = "windows")]
use crate::host::windows::stray;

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
    /// The strays kept invisible until they are decided, by browser id.
    hidden: BTreeSet<i32>,
    /// The window that had the keyboard as each stray was made, to give it back.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    key_before: BTreeMap<i32, std::rc::Rc<stray::KeyWindow>>,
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

/// Opens `address` as a tab of the window the person was last in, next to its tab in front: what
/// an extension's own window (its side panel) opens in a new window. False when it is not a page a
/// tab of Sid's shows, or there is no such window yet.
pub(crate) fn open_in_sid_tab(address: &str) -> bool {
    let Some(address) = tab_address(address) else {
        return false;
    };
    STATE.with_borrow(|state| {
        state
            .target
            .as_ref()
            .is_some_and(|(sender, tab)| sender.send(EngineEvent::OpenTab(*tab, address)).is_ok())
    })
}

/// Makes a stray window and the windows that hang from it invisible and deaf to the mouse, or
/// visible again. Not on Linux, where a stray is seen for the moment it takes to be decided. False
/// while the browser has no window yet.
fn set_visible(browser: &Browser, visible: bool) -> bool {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        browser
            .host()
            .is_some_and(|host| stray::set_visible(&host, visible))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (browser, visible);
        true
    }
}

/// Keeps every undecided stray invisible, with the card Chromium hangs from it later, and gives the
/// keyboard back to the window that had it before the stray was shown.
fn hide_undecided() {
    // Taken out first: giving the keyboard back can make Chromium tell Sid of a page taking it,
    // which comes back here (`set_target`), so nothing of the state is held while it happens.
    let strays: Vec<Browser> = STATE.with_borrow(|state| {
        state
            .browsers
            .iter()
            .filter(|browser| state.hidden.contains(&browser.identifier()))
            .cloned()
            .collect()
    });
    #[cfg(target_os = "windows")]
    stray::settle(
        &strays
            .iter()
            .filter_map(ImplBrowser::host)
            .collect::<Vec<_>>(),
    );
    for browser in strays {
        let hidden = set_visible(&browser, false);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if hidden && let Some(host) = browser.host() {
            let key =
                STATE.with_borrow(|state| state.key_before.get(&browser.identifier()).cloned());
            if let Some(key) = key {
                key.give_back_from(&host);
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let _ = hidden;
    }
}

// Runs right after the task that made a stray, once Chromium has shown its window.
wrap_task! {
    struct HideStrays {}
    impl Task {
        fn execute(&self) {
            hide_undecided();
        }
    }
}

/// The stray `id` is decided: it is seen as Chromium made it, or it goes.
fn stop_hiding(id: i32) {
    STATE.with_borrow_mut(|state| state.hidden.remove(&id));
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        // Let go of outside the state: letting go of a window can end it.
        let key = STATE.with_borrow_mut(|state| state.key_before.remove(&id));
        drop(key);
    }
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
        #[cfg(target_os = "windows")]
        stray::forget(&host);
        host.close_browser(1);
    }
}

wrap_life_span_handler! {
    struct StrayLifespan {}
    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                let id = browser.identifier();
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                let key = stray::KeyWindow::current();
                STATE.with_borrow_mut(|state| {
                    state.browsers.push(browser.clone());
                    state.registry.created(id);
                    state.made.insert(id, Instant::now());
                    state.hidden.insert(id);
                    #[cfg(any(target_os = "macos", target_os = "windows"))]
                    if let Some(key) = key {
                        state.key_before.insert(id, std::rc::Rc::new(key));
                    }
                });
                // Invisible until it is known what the window is for: now if it has its window
                // already, else right after Chromium shows it.
                let now = set_visible(browser, false);
                #[cfg(target_os = "windows")]
                if !now {
                    stray::hide_new();
                }
                crate::diagnostics::line(
                    "stray",
                    if now {
                        "Chromium made a window of its own: hidden at once"
                    } else {
                        "Chromium made a window of its own: hidden as it is shown"
                    },
                );
                let mut task = HideStrays::new();
                post_task(ThreadId::UI, Some(&mut task));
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
                stop_hiding(id);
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
            stop_hiding(id);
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
                stop_hiding(id);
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
                stop_hiding(id);
                set_visible(browser, true);
            }
        }
    }
}

/// Called as often as events are taken: a stray that has shown nothing for a moment (the window
/// Chromium makes to show a card, with a new-tab page in it) is closed.
pub(crate) fn tick() {
    hide_undecided();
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
mod tests;
