//! The tab model of the mobile apps: browser-core's `Tabs` for regular tabs, and a second set for
//! private tabs. Rust owns the order, the selection and the session; a platform owns one web
//! view per tab and reports what the page did. Private tabs are never written to the session and
//! never remembered as recently closed.

use std::sync::{Mutex, MutexGuard};

use browser_core::{EngineEvent, NEW_TAB, Navigation, Session, Tab, TabId, Tabs, web_address};

/// Both tab sets count ids from zero, so a private tab's id carries this bit and one number names
/// one tab in either set. Platforms treat ids as opaque.
const PRIVATE_BIT: u64 = 1 << 62;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileTab {
    pub id: u64,
    pub address: String,
    /// The page's own title, which is empty until the page has one. The app shows its words
    /// for the start page and falls back to the address.
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub private: bool,
    /// The tab shows no page yet: the app's new tab page stands in for it.
    pub is_start_page: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileState {
    /// The tabs of the set in front, in order.
    pub tabs: Vec<MobileTab>,
    pub active: Option<MobileTab>,
    /// The private set is in front. Its tabs, and only those, are in `tabs`.
    pub private_mode: bool,
    pub normal_count: u32,
    pub private_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileClosedTab {
    /// What `reopen_closed_at` takes.
    pub index: u32,
    pub title: String,
    pub address: String,
}

struct Inner {
    normal: Tabs,
    private: Tabs,
    private_mode: bool,
}

impl Inner {
    fn set(&self, private: bool) -> &Tabs {
        if private { &self.private } else { &self.normal }
    }

    fn set_mut(&mut self, private: bool) -> &mut Tabs {
        if private {
            &mut self.private
        } else {
            &mut self.normal
        }
    }

    /// The set and the tab an id names, if the tab is still there.
    fn locate(&self, id: u64) -> Option<(bool, TabId)> {
        let private = id & PRIVATE_BIT != 0;
        let local = id & !PRIVATE_BIT;
        self.set(private)
            .iter()
            .find(|tab| tab.id.value() == local)
            .map(|tab| (private, tab.id))
    }

    /// After a close: a regular set is never empty, and an empty private set ends private mode.
    fn settle(&mut self, private: bool) {
        if private {
            if self.private.iter().next().is_none() {
                self.private_mode = false;
            }
        } else if self.normal.iter().next().is_none() {
            self.normal.open(NEW_TAB.into());
        }
    }

    /// Private tabs leave nothing behind, not even a name in the recently closed list.
    fn forget_closed_private(&mut self) {
        self.private.set_closed_records(&[]);
    }
}

fn encode(private: bool, id: TabId) -> u64 {
    id.value() | if private { PRIVATE_BIT } else { 0 }
}

fn mobile_tab(tab: &Tab, private: bool) -> MobileTab {
    MobileTab {
        id: encode(private, tab.id),
        address: tab.address.clone(),
        title: tab.title.clone(),
        loading: tab.navigation.loading,
        can_go_back: tab.navigation.can_go_back,
        can_go_forward: tab.navigation.can_go_forward,
        private,
        is_start_page: tab.address == NEW_TAB,
    }
}

fn count(tabs: &Tabs) -> u32 {
    u32::try_from(tabs.iter().count()).unwrap_or(u32::MAX)
}

#[derive(uniffi::Object)]
pub struct MobileBrowser {
    inner: Mutex<Inner>,
}

impl MobileBrowser {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|error| error.into_inner())
    }
}

#[uniffi::export]
impl MobileBrowser {
    /// Restores the regular tabs of a saved session (the text `session` returned); an empty or
    /// unreadable one starts with a single new tab.
    #[uniffi::constructor]
    pub fn new(session: String) -> Self {
        let session: Session = serde_json::from_str(&session).unwrap_or_default();
        Self {
            inner: Mutex::new(Inner {
                normal: Tabs::restore(session),
                private: Tabs::default(),
                private_mode: false,
            }),
        }
    }

    pub fn state(&self) -> MobileState {
        let inner = self.inner();
        let private = inner.private_mode;
        let tabs = inner.set(private);
        MobileState {
            tabs: tabs.iter().map(|tab| mobile_tab(tab, private)).collect(),
            active: tabs.active().map(|tab| mobile_tab(tab, private)),
            private_mode: private,
            normal_count: count(&inner.normal),
            private_count: count(&inner.private),
        }
    }

    /// The regular web tabs for the account service. Private tabs never enter the returned snapshot.
    pub fn sync_tabs(&self) -> Vec<crate::sync::MobileOpenTab> {
        self.inner()
            .normal
            .iter()
            .filter(|tab| crate::omnibox::is_web_page(tab.address.clone()))
            .take(account::schema::MAX_SHARED_TABS)
            .map(|tab| crate::sync::MobileOpenTab {
                title: tab.label().into(),
                address: tab.address.clone(),
            })
            .collect()
    }

    /// The regular tabs as text to save. Private tabs are not in it.
    pub fn session(&self) -> String {
        serde_json::to_string(&self.inner().normal.snapshot()).unwrap_or_default()
    }

    /// Opens a tab and returns its id. `address` is a web address, or anything else for the
    /// start page (resolve what a person typed with `MobileLibrary::address_for` first). A
    /// background tab leaves the page in front where it is; otherwise the new tab is shown, and
    /// a private one brings private mode with it.
    pub fn open(&self, address: String, private: bool, background: bool) -> u64 {
        let mut inner = self.inner();
        let address = web_address(&address).unwrap_or_else(|| NEW_TAB.into());
        let shown = inner.private_mode;
        let tabs = inner.set_mut(private);
        let previous = tabs.active().map(|tab| tab.id);
        let id = tabs.open(address);
        if background {
            if private == shown
                && let Some(previous) = previous
            {
                tabs.activate(previous);
            }
        } else {
            inner.private_mode = private;
        }
        encode(private, id)
    }

    /// Shows a tab, and the set it is in.
    pub fn select(&self, id: u64) {
        let mut inner = self.inner();
        if let Some((private, tab)) = inner.locate(id) {
            inner.set_mut(private).activate(tab);
            inner.private_mode = private;
        }
    }

    /// Brings the regular or the private set to the front.
    pub fn set_private_mode(&self, private: bool) {
        self.inner().private_mode = private;
    }

    pub fn close(&self, id: u64) {
        let mut inner = self.inner();
        let Some((private, tab)) = inner.locate(id) else {
            return;
        };
        inner.set_mut(private).close(tab);
        if private {
            inner.forget_closed_private();
        }
        inner.settle(private);
    }

    /// Closes every tab of a set. A regular set keeps one new tab.
    pub fn close_all(&self, private: bool) {
        let mut inner = self.inner();
        let ids: Vec<TabId> = inner.set(private).iter().map(|tab| tab.id).collect();
        inner.set_mut(private).close_tabs(&ids);
        if private {
            inner.forget_closed_private();
        }
        inner.settle(private);
    }

    /// Copies a tab next to itself and shows the copy.
    pub fn duplicate(&self, id: u64) -> Option<u64> {
        let mut inner = self.inner();
        let (private, tab) = inner.locate(id)?;
        let copy = inner.set_mut(private).duplicate(tab)?;
        inner.private_mode = private;
        Some(encode(private, copy))
    }

    /// Moves a tab in front of another tab of the same set.
    pub fn move_before(&self, id: u64, target: u64) -> bool {
        let mut inner = self.inner();
        match (inner.locate(id), inner.locate(target)) {
            (Some((private, tab)), Some((other, before))) if private == other => {
                inner.set_mut(private).move_before(tab, before)
            }
            _ => false,
        }
    }

    pub fn can_reopen_closed(&self) -> bool {
        self.inner().normal.can_reopen()
    }

    /// Regular tabs closed lately, newest first.
    pub fn recently_closed(&self) -> Vec<MobileClosedTab> {
        let inner = self.inner();
        inner
            .normal
            .recently_closed()
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(index, entry)| match entry {
                browser_core::ClosedEntry::Tab(tab) => Some(MobileClosedTab {
                    index: u32::try_from(index).ok()?,
                    title: tab.title.clone(),
                    address: tab.address.clone(),
                }),
                browser_core::ClosedEntry::Group { .. } => None,
            })
            .collect()
    }

    /// Opens the tab closed last again, in front of the regular set.
    pub fn reopen_closed(&self) -> Option<u64> {
        let mut inner = self.inner();
        let id = inner.normal.reopen()?;
        inner.private_mode = false;
        Some(encode(false, id))
    }

    pub fn reopen_closed_at(&self, index: u32) -> Option<u64> {
        let mut inner = self.inner();
        let id = inner.normal.reopen_at(usize::try_from(index).ok()?)?;
        inner.private_mode = false;
        Some(encode(false, id))
    }

    /// Open tabs of the set in front whose title or address has the words, the one in front
    /// left out, for the address bar's suggestions.
    pub fn tab_matches(&self, query: String, limit: u32) -> Vec<MobileTab> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let inner = self.inner();
        let private = inner.private_mode;
        let tabs = inner.set(private);
        let active = tabs.active().map(|tab| tab.id);
        tabs.iter()
            .filter(|tab| tab.address != NEW_TAB && Some(tab.id) != active)
            .filter(|tab| {
                tab.title.to_lowercase().contains(&needle)
                    || tab.address.to_lowercase().contains(&needle)
            })
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|tab| mobile_tab(tab, private))
            .collect()
    }

    /// What a web view reports for its tab: the address and title it shows now and whether it
    /// is loading and can go back and forward. Reports for a tab that is gone are ignored.
    pub fn committed(
        &self,
        id: u64,
        address: String,
        title: String,
        loading: bool,
        back: bool,
        forward: bool,
    ) {
        let mut inner = self.inner();
        let Some((private, tab)) = inner.locate(id) else {
            return;
        };
        let tabs = inner.set_mut(private);
        if let Some(address) = web_address(&address) {
            tabs.apply(EngineEvent::Address(tab, address));
        }
        tabs.apply(EngineEvent::Title(tab, title));
        tabs.apply(EngineEvent::Navigation(
            tab,
            Navigation {
                loading,
                can_go_back: back,
                can_go_forward: forward,
            },
        ));
    }
}

#[cfg(test)]
mod tests {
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
}
