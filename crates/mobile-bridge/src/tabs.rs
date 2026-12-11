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
mod tests;
