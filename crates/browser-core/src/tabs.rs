mod organization;

use std::collections::BTreeMap;

use crate::{EngineEvent, NEW_TAB, Navigation, Session, navigation_address, session::TabDetails};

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
    pub workspace: usize,
    pub pinned: bool,
    pub group: Option<String>,
    pub last_viewed_day: Option<i32>,
}

impl Tab {
    pub fn label(&self) -> &str {
        if self.address == NEW_TAB {
            "Start Page"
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
    selected: BTreeMap<usize, TabId>,
    workspace: usize,
    next_id: u64,
    closed: Vec<Tab>,
    collapsed_groups: Vec<(usize, String)>,
}

impl Tabs {
    pub fn restore(session: Session) -> Self {
        let mut tabs = Self::default();
        let mut details = session.details.into_iter();
        let ids: Vec<_> = session
            .addresses
            .iter()
            .map(|address| {
                let detail = details.next().unwrap_or_default();
                let address = navigation_address(address)?;
                tabs.workspace = detail.workspace;
                let id = tabs.open_page(address, detail.title, detail.pinned);
                if let Some(tab) = tabs.pages.last_mut() {
                    tab.group = detail.group;
                    tab.last_viewed_day = detail.last_viewed_day;
                }
                Some(id)
            })
            .collect();
        for (workspace, index) in session.selections {
            if let Some(id) = ids.get(index).copied().flatten() {
                tabs.selected.insert(workspace, id);
            }
        }
        tabs.workspace = session.workspace;
        tabs.collapsed_groups = session.collapsed_groups;
        let active = session.active.min(ids.len().saturating_sub(1));
        if let Some(id) = ids.get(active).copied().flatten() {
            tabs.activate(id);
        }
        tabs.ensure_active();
        tabs
    }

    pub fn active(&self) -> Option<&Tab> {
        let id = self.selected.get(&self.workspace)?;
        self.visible().find(|tab| tab.id == *id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tab> {
        self.pages.iter()
    }

    pub fn visible(&self) -> impl Iterator<Item = &Tab> {
        self.pages
            .iter()
            .filter(|tab| tab.pinned || tab.workspace == self.workspace)
    }

    pub fn workspace(&self) -> usize {
        self.workspace
    }

    pub fn switch_workspace(&mut self, workspace: usize) {
        self.workspace = workspace;
        self.ensure_active();
    }

    pub fn snapshot(&self) -> Session {
        let index = |id| self.pages.iter().position(|tab| tab.id == id);
        Session {
            addresses: self.pages.iter().map(|tab| tab.address.clone()).collect(),
            active: self.active().and_then(|tab| index(tab.id)).unwrap_or(0),
            details: self
                .pages
                .iter()
                .map(|tab| TabDetails {
                    title: tab.title.clone(),
                    workspace: tab.workspace,
                    pinned: tab.pinned,
                    group: tab.group.clone(),
                    last_viewed_day: tab.last_viewed_day,
                })
                .collect(),
            workspace: self.workspace,
            collapsed_groups: self.collapsed_groups.clone(),
            selections: self
                .selected
                .iter()
                .filter_map(|(&workspace, &id)| Some((workspace, index(id)?)))
                .collect(),
        }
    }

    pub fn open(&mut self, address: String) -> TabId {
        self.open_page(address, String::new(), false)
    }

    pub fn open_page(&mut self, address: String, title: String, pinned: bool) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.pages.push(Tab {
            id,
            address,
            title,
            navigation: Navigation::default(),
            workspace: self.workspace,
            pinned,
            group: None,
            last_viewed_day: None,
        });
        self.selected.insert(self.workspace, id);
        id
    }

    pub fn activate(&mut self, id: TabId) -> bool {
        if self.visible().any(|tab| tab.id == id) {
            self.selected.insert(self.workspace, id);
            true
        } else {
            false
        }
    }

    pub fn cycle(&mut self, previous: bool) {
        let active = self.active().map(|tab| tab.id);
        let mut ordered: Vec<_> = self.visible().collect();
        ordered.sort_by_key(|tab| !tab.pinned);
        if let Some(index) = ordered.iter().position(|tab| Some(tab.id) == active) {
            let count = ordered.len();
            let step = if previous { count - 1 } else { 1 };
            let id = ordered[(index + step) % count].id;
            self.activate(id);
        }
    }

    pub fn toggle_pin(&mut self, id: TabId) {
        let workspace = self.workspace;
        if let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) {
            tab.pinned = !tab.pinned;
            tab.group = None;
            tab.workspace = workspace;
        }
    }

    pub fn close(&mut self, id: TabId) -> bool {
        let Some(index) = self.pages.iter().position(|tab| tab.id == id) else {
            return false;
        };
        let was_active = self.active().is_some_and(|tab| tab.id == id);
        self.closed.push(self.pages.remove(index));
        if self.closed.len() > 20 {
            self.closed.remove(0);
        }
        self.selected.retain(|_, selected| *selected != id);
        if was_active
            && let Some(fallback) = self.pages[index..]
                .iter()
                .chain(self.pages[..index].iter().rev())
                .find(|tab| tab.workspace == self.workspace && !tab.pinned)
                .map(|tab| tab.id)
        {
            self.activate(fallback);
        }
        true
    }

    fn ensure_active(&mut self) {
        if self.active().is_none() {
            if let Some(id) = self
                .pages
                .iter()
                .find(|tab| !tab.pinned && tab.workspace == self.workspace)
                .map(|tab| tab.id)
            {
                self.activate(id);
            } else {
                self.open(NEW_TAB.into());
            }
        }
    }

    pub fn apply(&mut self, event: EngineEvent) -> bool {
        let id = match &event {
            EngineEvent::Address(id, _)
            | EngineEvent::Title(id, _)
            | EngineEvent::Navigation(id, _) => *id,
            _ => return false,
        };
        let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) else {
            return false;
        };
        match event {
            EngineEvent::Address(_, address) => tab.address = address,
            EngineEvent::Title(_, title) => tab.title = title,
            EngineEvent::Navigation(_, navigation) => tab.navigation = navigation,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
#[path = "tabs/tests.rs"]
mod tests;
