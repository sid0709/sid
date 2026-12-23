//! Popups a page opens (`window.open`, a link with a target) kept as Sid's own pages, so that a
//! sign-in or payment window can still reach the page that opened it through `window.opener`.
//!
//! The window hands out tab ids ahead (browser-core gives them). CEF makes a popup's page parked
//! outside the window, under one of those ids, and the page is taken into its tab when the tab is
//! first shown. Without an id at hand, or off macOS, a popup opens as a new tab without its
//! opener, as before.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::{Rc, Weak},
    sync::{Arc, atomic::AtomicBool},
};

use browser_core::TabId;
use cef::{Browser, ImplBrowser as _, ImplBrowserHost as _};
use raw_window_handle::RawWindowHandle;

use crate::{
    client::{Events, drops::Drops},
    downloads::Downloads,
    scheme::PageCounts,
};

/// How many ids a window keeps at hand for popups.
const RESERVE: usize = 4;

/// A window's popups: the ids it handed out, and the pages made but not yet in a tab.
pub(crate) struct Popups(Rc<State>);

/// A page's way to its window's popups. A page moved to another window is pointed at that
/// window's.
#[derive(Clone, Default)]
pub(crate) struct PopupLink(Weak<State>);

/// How the opener's page asked for a popup.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Wanted {
    pub(crate) background: bool,
    /// A window of its own beside the page, and not a tab.
    pub(crate) is_window: bool,
}

/// What a popup's page was made with, kept until it is taken into its tab.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) struct Parts {
    pub(crate) opener: TabId,
    pub(crate) events: Events,
    pub(crate) accepts_focus: Arc<AtomicBool>,
    pub(crate) counts: Arc<PageCounts>,
    /// The window turned the popup down meanwhile: its page is closed as soon as it is made.
    refused: bool,
}

/// What a window's popup pages are made with besides their own parts.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) struct Shared {
    pub(crate) downloads: Downloads,
    pub(crate) https: Arc<crate::scheme::HttpsPolicy>,
    pub(crate) styles: Arc<crate::page_styles::PageStyles>,
    pub(crate) user_agent: Arc<std::sync::RwLock<String>>,
    pub(crate) blocks_ads: Arc<AtomicBool>,
    pub(crate) tally: Arc<crate::shields::ShieldTally>,
    pub(crate) drops: Drops,
}

struct State {
    shared: Shared,
    /// The windows of Chrome style that popups were given, by their tabs, until the tabs take
    /// them.
    #[cfg(target_os = "macos")]
    windows: RefCell<HashMap<TabId, crate::host::macos::chrome::ChromeWindow>>,
    /// The windows made for popup views, by their browser's id, until `made` says which tab the
    /// popup is for. CEF calls `OnPopupBrowserViewCreated` before `OnAfterCreated`, when only the
    /// view knows its browser.
    #[cfg(target_os = "macos")]
    unclaimed: RefCell<HashMap<i32, crate::host::macos::chrome::ChromeWindow>>,
    /// What the delegates of popups' views were told, until the popup is taken in.
    #[cfg(target_os = "macos")]
    views: RefCell<Vec<std::rc::Rc<crate::host::macos::chrome::Shared>>>,
    ids: RefCell<VecDeque<TabId>>,
    /// Popups asked for whose page CEF has not made yet.
    waiting: RefCell<HashMap<TabId, Parts>>,
    /// Popups whose page is made, waiting for their tab to be shown.
    made: RefCell<HashMap<TabId, (Parts, Browser)>>,
    /// The waiting popups by their opener's browser and CEF's id for the popup.
    requests: RefCell<HashMap<(i32, i32), TabId>>,
    /// The window a popup's page is parked in until its tab is shown.
    parent: Cell<Option<RawWindowHandle>>,
}

impl Popups {
    pub(crate) fn new(shared: Shared) -> Self {
        Self(Rc::new(State {
            shared,
            #[cfg(target_os = "macos")]
            windows: RefCell::default(),
            #[cfg(target_os = "macos")]
            unclaimed: RefCell::default(),
            #[cfg(target_os = "macos")]
            views: RefCell::default(),
            ids: RefCell::default(),
            waiting: RefCell::default(),
            made: RefCell::default(),
            requests: RefCell::default(),
            parent: Cell::new(None),
        }))
    }

    pub(crate) fn link(&self) -> PopupLink {
        PopupLink(Rc::downgrade(&self.0))
    }

    pub(crate) fn wants_id(&self) -> bool {
        self.0.ids.borrow().len() < RESERVE
    }

    pub(crate) fn give_id(&self, id: TabId) {
        self.0.ids.borrow_mut().push_back(id);
    }

    /// The window the engine's pages are in now.
    pub(crate) fn set_parent(&self, parent: RawWindowHandle) {
        self.0.parent.set(Some(parent));
    }

    /// Whether a tab's popup was asked for and its page is not made yet.
    pub(crate) fn is_waiting(&self, id: TabId) -> bool {
        self.0.waiting.borrow().contains_key(&id)
    }

    /// A made popup's page for its tab, once.
    pub(crate) fn take_made(&self, id: TabId) -> Option<(Parts, Browser)> {
        self.0.made.borrow_mut().remove(&id)
    }

    /// The window of Chrome style a popup was given, once, when its page is taken into its tab.
    #[cfg(target_os = "macos")]
    pub(crate) fn take_window(
        &self,
        id: TabId,
    ) -> Option<crate::host::macos::chrome::ChromeWindow> {
        self.0.windows.borrow_mut().remove(&id)
    }

    /// The tab of a popup was closed or turned down: its page goes, now or once it is made.
    pub(crate) fn refuse(&self, id: TabId) {
        #[cfg(target_os = "macos")]
        self.0.windows.borrow_mut().remove(&id);
        if let Some(parts) = self.0.waiting.borrow_mut().get_mut(&id) {
            parts.refused = true;
        }
        let made = self.0.made.borrow_mut().remove(&id);
        if let Some((parts, browser)) = made {
            close(&parts, &browser);
        }
    }

    /// The page of a popup closed by itself before its tab took it.
    pub(crate) fn forget(&self, id: TabId) {
        #[cfg(target_os = "macos")]
        self.0.windows.borrow_mut().remove(&id);
        self.0.waiting.borrow_mut().remove(&id);
        self.0.made.borrow_mut().remove(&id);
        self.0.requests.borrow_mut().retain(|_, tab| *tab != id);
    }

    /// The window is closing: every popup not yet in a tab goes.
    pub(crate) fn close_all(&self) {
        #[cfg(target_os = "macos")]
        {
            self.0.windows.borrow_mut().clear();
            self.0.unclaimed.borrow_mut().clear();
        }
        for parts in self.0.waiting.borrow_mut().values_mut() {
            parts.refused = true;
        }
        let made: Vec<_> = self.0.made.borrow_mut().drain().collect();
        for (_, (parts, browser)) in made {
            close(&parts, &browser);
        }
    }
}

impl PopupLink {
    /// Asks for a popup's tab: an id handed out ahead, the parts its page is made with, and the
    /// window it is parked in. None when there is no id at hand or no window yet.
    /// Popups are kept as pages on macOS and Windows; elsewhere they open as tabs without
    /// their opener.
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    pub(crate) fn open(
        &self,
        _opener: &Events,
        _route: Option<crate::client::PageRoute>,
        _request: (i32, i32),
        _address: String,
        _asked: Wanted,
        _chrome_opener: bool,
    ) -> Option<(Option<cef::WindowInfo>, cef::Client)> {
        None
    }

    /// Lets CEF make a popup the opener's page asked for as a page of Sid's: where it is
    /// parked and the client its page reports through, and the window is told of its tab.
    /// A popup of a page in Chrome style (`chrome_opener`) is given no window information: CEF
    /// makes it a Views window of Chrome style, which the opener's view delegate wraps
    /// (`host/macos/chrome.rs`); a parked view of Alloy style would not match the opener's style.
    /// On Windows every popup is given a hidden child window of the opener's style.
    /// None leaves the popup to the caller, which opens it as a tab without its opener.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn open(
        &self,
        opener: &Events,
        route: Option<crate::client::PageRoute>,
        request: (i32, i32),
        address: String,
        asked: Wanted,
        chrome_opener: bool,
    ) -> Option<(Option<cef::WindowInfo>, cef::Client)> {
        let address = if address.is_empty() {
            "about:blank".to_owned()
        } else {
            address
        };
        let state = self.0.upgrade()?;
        let parent = state.parent.get()?;
        #[cfg(target_os = "macos")]
        let info = if chrome_opener {
            None
        } else {
            Some(crate::host::macos::parked_window_info(parent)?)
        };
        #[cfg(target_os = "windows")]
        let info = Some(crate::host::windows::parked_window_info(parent, chrome_opener)?);
        let id = state.ids.borrow_mut().pop_front()?;
        let parts = Parts {
            opener: opener.id(),
            events: opener.for_tab(id),
            accepts_focus: Arc::default(),
            counts: Arc::default(),
            refused: false,
        };
        let shared = &state.shared;
        let client = crate::client::new(
            parts.events.clone(),
            route,
            shared.downloads.clone(),
            parts.accepts_focus.clone(),
            crate::scheme::PageRules {
                https: shared.https.clone(),
                upgraded: Arc::default(),
                styles: shared.styles.clone(),
                user_agent: shared.user_agent.clone(),
                blocks_ads: shared.blocks_ads.clone(),
                counts: parts.counts.clone(),
                tally: shared.tally.clone(),
                store_words: parts.events.store_words_switch(),
            },
            shared.drops.clone(),
        );
        state.requests.borrow_mut().insert(request, id);
        state.waiting.borrow_mut().insert(id, parts);
        opener.send(browser_core::EngineEvent::PopupOpened {
            opener: opener.id(),
            tab: id,
            address,
            background: asked.background,
            is_window: asked.is_window,
        });
        Some((info, client))
    }

    /// The delegate of a popup's view says what it will be told of the popup's browser.
    #[cfg(target_os = "macos")]
    pub(crate) fn note_popup_shared(
        &self,
        shared: std::rc::Rc<crate::host::macos::chrome::Shared>,
    ) {
        if let Some(state) = self.0.upgrade() {
            state.views.borrow_mut().push(shared);
        }
    }

    /// CEF made a popup's view for a page of Chrome style: it gets a window, hidden, which waits
    /// with the page for the popup's tab. False when the popup is not one of this window's, and
    /// CEF makes the window itself.
    ///
    /// CEF calls this before the popup's `OnAfterCreated` and before its view delegate hears of
    /// its browser (`ChromeBrowserHostImpl::CreateBrowser`: the opener's
    /// `PopupBrowserCreated` comes first, so that the Widget exists at `OnAfterCreated`), so
    /// neither the popup's tab nor the delegate's browser is known here. The delegate is the one
    /// CEF asked for a moment ago in the same call (`GetDelegateForPopupBrowserView`), the last one
    /// noted; the window waits under the view's browser id until `made` tells the tab.
    #[cfg(target_os = "macos")]
    pub(crate) fn adopt_view(&self, view: &cef::BrowserView) -> bool {
        use cef::ImplBrowserView as _;

        let Some(state) = self.0.upgrade() else {
            return false;
        };
        let Some(browser) = view.browser() else {
            return false;
        };
        // Not a popup this window asked for (the page was made by Chromium for itself): CEF's.
        if state.waiting.borrow().is_empty() {
            return false;
        }
        // The last one noted is this popup's; any older one belongs to a popup CEF gave up on.
        let shared = {
            let mut views = state.views.borrow_mut();
            let last = views.pop();
            views.clear();
            last
        };
        let Some(shared) = shared else {
            return false;
        };
        match crate::host::macos::chrome::ChromeWindow::adopt(view.clone(), shared) {
            Ok(window) => {
                state
                    .unclaimed
                    .borrow_mut()
                    .insert(browser.identifier(), window);
                true
            }
            Err(_) => false,
        }
    }

    /// CEF made a page. When it is a popup's, it waits for its tab, or goes when it was turned
    /// down meanwhile. True for a popup's page.
    pub(crate) fn made(&self, id: TabId, browser: &Browser) -> bool {
        let Some(state) = self.0.upgrade() else {
            return false;
        };
        let Some(parts) = state.waiting.borrow_mut().remove(&id) else {
            return false;
        };
        state.requests.borrow_mut().retain(|_, tab| *tab != id);
        #[cfg(target_os = "macos")]
        let window = state.unclaimed.borrow_mut().remove(&browser.identifier());
        if parts.refused {
            #[cfg(target_os = "macos")]
            drop(window);
            close(&parts, browser);
        } else {
            #[cfg(target_os = "macos")]
            if let Some(window) = window {
                state.windows.borrow_mut().insert(id, window);
            }
            state.made.borrow_mut().insert(id, (parts, browser.clone()));
        }
        true
    }

    /// CEF could not make a popup it was allowed to: its tab makes a page of its own when it is
    /// shown, without the opener.
    pub(crate) fn aborted(&self, request: (i32, i32)) {
        if let Some(state) = self.0.upgrade()
            && let Some(id) = state.requests.borrow_mut().remove(&request)
        {
            state.waiting.borrow_mut().remove(&id);
        }
    }
}

/// Closes a popup's page that never reached a tab, without a word to the window.
fn close(parts: &Parts, browser: &Browser) {
    parts.events.silence();
    if let Some(host) = browser.host() {
        #[cfg(target_os = "macos")]
        crate::host::macos::detach_view(&host);
        host.close_browser(1);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::{ptr::NonNull, sync::mpsc};

    use browser_core::{EngineEvent, Tabs};
    use raw_window_handle::{AppKitWindowHandle, RawWindowHandle};

    use super::{Popups, Shared, Wanted};
    use crate::client::Events;

    fn popups() -> Popups {
        Popups::new(Shared {
            downloads: Default::default(),
            https: Default::default(),
            styles: Default::default(),
            user_agent: Default::default(),
            blocks_ads: Default::default(),
            tally: Default::default(),
            drops: Default::default(),
        })
    }

    /// A window handle that is only stored, never used: no AppKit view is touched.
    fn window() -> RawWindowHandle {
        RawWindowHandle::AppKit(AppKitWindowHandle::new(NonNull::<u8>::dangling().cast()))
    }

    #[test]
    fn a_popup_takes_a_reserved_id_and_tells_the_window() {
        let mut tabs = Tabs::default();
        let opener_id = tabs.open("https://shop.example/".into());
        let popups = popups();
        let (sender, events) = mpsc::channel();
        let opener = Events::new(opener_id, sender, Default::default(), popups.link());
        let link = opener.popups();

        // No window yet, then no id at hand: the caller opens a plain tab.
        assert!(
            link.open(&opener, None, (1, 1), String::new(), Wanted::default(), false)
                .is_none()
        );
        popups.set_parent(window());
        assert!(
            link.open(&opener, None, (1, 1), String::new(), Wanted::default(), false)
                .is_none()
        );

        while popups.wants_id() {
            popups.give_id(tabs.reserve_id());
        }
        let window_of_its_own = Wanted { is_window: true, ..Wanted::default() };
        assert!(
            link.open(&opener, None, (1, 2), String::new(), window_of_its_own, false)
                .is_some()
        );
        let Ok(EngineEvent::PopupOpened {
            opener: from,
            tab,
            address,
            background,
            is_window,
        }) = events.try_recv()
        else {
            panic!("the window is told of the popup");
        };
        assert_eq!(from, opener_id);
        assert_eq!(address, "about:blank");
        assert!(!background && is_window);
        assert!(popups.is_waiting(tab));
        assert!(popups.wants_id(), "the id taken is to be given again");

        // CEF gave up on it: the tab makes a page of its own when shown.
        link.aborted((1, 2));
        assert!(!popups.is_waiting(tab));
    }

    #[test]
    fn a_closed_or_refused_popup_is_forgotten() {
        let mut tabs = Tabs::default();
        let opener_id = tabs.open("https://example.org/".into());
        let popups = popups();
        popups.set_parent(window());
        popups.give_id(tabs.reserve_id());
        let (sender, _events) = mpsc::channel();
        let opener = Events::new(opener_id, sender, Default::default(), popups.link());
        let link = opener.popups();
        assert!(
            link.open(
                &opener,
                None,
                (3, 1),
                "https://pay.example/".into(),
                Wanted { background: true, ..Wanted::default() },
                false
            )
            .is_some()
        );
        let tab = popups.0.waiting.borrow().keys().copied().next().unwrap();
        popups.refuse(tab);
        assert!(popups.0.waiting.borrow()[&tab].refused);
        popups.forget(tab);
        assert!(!popups.is_waiting(tab));
        assert!(popups.0.requests.borrow().is_empty());
    }
}
