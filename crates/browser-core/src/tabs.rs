use crate::{EngineEvent, NEW_TAB, Navigation, Session, web_address};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabId(u64);

impl TabId {
    pub fn value(self) -> u64 {
        self.0
    }
}

#[derive(Debug)]
pub struct Tab {
    pub id: TabId,
    pub address: String,
    pub title: String,
    pub navigation: Navigation,
}

impl Tab {
    pub fn label(&self) -> &str {
        if self.address == NEW_TAB {
            "New tab"
        } else if !self.title.is_empty() {
            &self.title
        } else {
            &self.address
        }
    }
}

#[derive(Default)]
pub struct Tabs {
    pages: Vec<Tab>,
    active: usize,
    next_id: u64,
}

impl Tabs {
    pub fn restore(session: Session) -> Self {
        let mut tabs = Self::default();
        for address in session.addresses {
            if let Some(address) = web_address(&address) {
                tabs.open(address);
            }
        }
        if tabs.pages.is_empty() {
            tabs.open(NEW_TAB.into());
        } else {
            tabs.active = session.active.min(tabs.pages.len() - 1);
        }
        tabs
    }

    pub fn active(&self) -> Option<&Tab> {
        self.pages.get(self.active)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tab> {
        self.pages.iter()
    }

    pub fn snapshot(&self) -> Session {
        Session {
            addresses: self.pages.iter().map(|tab| tab.address.clone()).collect(),
            active: self.active,
        }
    }

    pub fn open(&mut self, address: String) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.pages.push(Tab {
            id,
            address,
            title: String::new(),
            navigation: Navigation::default(),
        });
        self.active = self.pages.len() - 1;
        id
    }

    pub fn activate(&mut self, id: TabId) -> bool {
        if let Some(index) = self.pages.iter().position(|tab| tab.id == id) {
            self.active = index;
            true
        } else {
            false
        }
    }

    pub fn cycle(&mut self, previous: bool) {
        if !self.pages.is_empty() {
            let count = self.pages.len();
            let step = if previous { count - 1 } else { 1 };
            self.active = (self.active + step) % count;
        }
    }

    pub fn close(&mut self, id: TabId) -> bool {
        let Some(index) = self.pages.iter().position(|tab| tab.id == id) else {
            return false;
        };
        self.pages.remove(index);
        if index < self.active || self.active == self.pages.len() {
            self.active = self.active.saturating_sub(1);
        }
        true
    }

    pub fn apply(&mut self, event: EngineEvent) -> bool {
        let id = match &event {
            EngineEvent::Address(id, _)
            | EngineEvent::Title(id, _)
            | EngineEvent::Navigation(id, _) => *id,
            EngineEvent::OpenTab(_) | EngineEvent::Closed(_) => return false,
        };
        let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) else {
            return false;
        };
        match event {
            EngineEvent::Address(_, address) => tab.address = address,
            EngineEvent::Title(_, title) => tab.title = title,
            EngineEvent::Navigation(_, navigation) => tab.navigation = navigation,
            EngineEvent::OpenTab(_) | EngineEvent::Closed(_) => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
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
        };
        let tabs = Tabs::restore(session);
        assert_eq!(tabs.iter().count(), 2);
        assert_eq!(tabs.active().unwrap().address, "https://example.org/");
    }
}
