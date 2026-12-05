use std::sync::{Mutex, MutexGuard};

use browser_core::{EngineEvent, NEW_TAB, Navigation, Tab, Tabs, resolve_web_address, web_address};

uniffi::setup_scaffolding!();

mod library;

pub use library::{MobileBookmark, MobileLibrary, MobileVisit};

#[derive(uniffi::Record)]
pub struct MobileTab {
    pub id: u64,
    pub address: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

impl From<&Tab> for MobileTab {
    fn from(tab: &Tab) -> Self {
        Self {
            id: tab.id.value(),
            address: tab.address.clone(),
            title: tab.label().to_owned(),
            loading: tab.navigation.loading,
            can_go_back: tab.navigation.can_go_back,
            can_go_forward: tab.navigation.can_go_forward,
        }
    }
}

#[derive(uniffi::Record)]
pub struct MobileState {
    pub tabs: Vec<MobileTab>,
    pub active: Option<MobileTab>,
}

#[derive(uniffi::Object)]
pub struct MobileBrowser {
    tabs: Mutex<Tabs>,
}

impl MobileBrowser {
    fn tabs(&self) -> MutexGuard<'_, Tabs> {
        self.tabs.lock().unwrap_or_else(|error| error.into_inner())
    }
}

#[uniffi::export]
impl MobileBrowser {
    #[uniffi::constructor]
    pub fn new(session: String) -> Self {
        Self {
            tabs: Mutex::new(Tabs::restore(
                serde_json::from_str(&session).unwrap_or_default(),
            )),
        }
    }

    pub fn state(&self) -> MobileState {
        let tabs = self.tabs();
        MobileState {
            tabs: tabs.iter().map(MobileTab::from).collect(),
            active: tabs.active().map(Into::into),
        }
    }

    pub fn session(&self) -> String {
        serde_json::to_string(&self.tabs().snapshot()).unwrap_or_default()
    }

    pub fn open(&self, address: String) -> u64 {
        self.tabs().open(resolve_web_address(&address)).value()
    }

    pub fn select(&self, id: u64) {
        let mut tabs = self.tabs();
        let id = tabs
            .iter()
            .find(|tab| tab.id.value() == id)
            .map(|tab| tab.id);
        if let Some(id) = id {
            tabs.activate(id);
        }
    }

    pub fn close(&self, id: u64) {
        let mut tabs = self.tabs();
        let id = tabs
            .iter()
            .find(|tab| tab.id.value() == id)
            .map(|tab| tab.id);
        if let Some(id) = id {
            tabs.close(id);
        }
        if tabs.active().is_none() {
            tabs.open(NEW_TAB.into());
        }
    }

    pub fn committed(
        &self,
        id: u64,
        address: String,
        title: String,
        loading: bool,
        back: bool,
        forward: bool,
    ) {
        let mut tabs = self.tabs();
        let Some(id) = tabs
            .iter()
            .find(|tab| tab.id.value() == id)
            .map(|tab| tab.id)
        else {
            return;
        };
        if let Some(address) = web_address(&address) {
            tabs.apply(EngineEvent::Address(id, address));
        }
        tabs.apply(EngineEvent::Title(id, title));
        tabs.apply(EngineEvent::Navigation(
            id,
            Navigation {
                loading,
                can_go_back: back,
                can_go_forward: forward,
            },
        ));
    }
}

#[uniffi::export]
pub fn address_for_input(input: String) -> String {
    resolve_web_address(&input)
}

#[uniffi::export]
pub fn allowed_page_address(address: String) -> bool {
    web_address(&address).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_sessions_restore_the_selected_real_page() {
        let browser = MobileBrowser::new(String::new());
        let first = browser.state().active.unwrap();
        let second = browser.open("example.org".into());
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
}
