mod archive;
mod containers;
mod groups;
mod moving;
mod organization;
mod popups;
mod selection;
mod split;
mod workspaces;

use std::collections::BTreeMap;

use crate::{
    EngineEvent, NEW_TAB, Navigation, RendererExit, Session, navigation_address,
    session::TabDetails,
};

pub use containers::{CONTAINERS, container_color};
pub use groups::{GroupColor, SavedGroup};
pub use moving::DropAt;
pub use organization::{ClosedEntry, ClosedRecord, ClosedTab};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabId(u64);

impl TabId {
    pub fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub id: TabId,
    pub address: String,
    pub title: String,
    pub navigation: Navigation,
    pub inactive: bool,
    pub workspace: usize,
    pub pinned: bool,
    pub muted: bool,
    pub group: Option<String>,
    pub group_color: GroupColor,
    pub last_viewed_day: Option<i32>,
    /// The container the tab's cookies and storage are kept in, if it is not the profile's own.
    pub container: Option<String>,
    /// Whether the page is playing sound right now.
    pub audible: bool,
    /// Why the page's renderer ended, until the page is loaded again.
    pub renderer_exit: Option<RendererExit>,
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
    closed: Vec<ClosedEntry>,
    collapsed_groups: Vec<(usize, String)>,
    splits: Vec<(TabId, TabId)>,
    window_name: String,
    /// The tabs picked with ⌘ or ⇧ click, in the order they were picked. Not saved. It is empty
    /// or holds at least two tabs, the tab in front among them (see `selection.rs`).
    selection: Vec<TabId>,
    /// The tab a ⇧ click counts from: the last one clicked plainly or with ⌘. None means the tab
    /// in front. Not saved.
    anchor: Option<TabId>,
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
                    tab.group_color = detail.group_color;
                    tab.muted = detail.muted;
                    tab.last_viewed_day = detail.last_viewed_day;
                    tab.container = detail
                        .container
                        .filter(|name| CONTAINERS.contains(&name.as_str()));
                }
                Some(id)
            })
            .collect();
        for (workspace, index) in session.selections {
            if let Some(id) = ids.get(index).copied().flatten() {
                tabs.selected.insert(workspace, id);
            }
        }
        for (left, right) in session.splits {
            if let (Some(Some(left)), Some(Some(right))) = (ids.get(left), ids.get(right)) {
                tabs.pair(*left, *right);
            }
        }
        tabs.window_name = session.window_name;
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

    /// Puts the tabs of a workspace that is not there (one a saved session had, and the profile
    /// no longer lists) in the first, which always is, so that no tab is left where nothing shows it.
    pub fn fit_workspaces(&mut self, count: usize) {
        for tab in self.pages.iter_mut().filter(|tab| tab.workspace >= count) {
            tab.workspace = 0;
        }
        if self.workspace >= count {
            self.workspace = 0;
            self.ensure_active();
        }
    }

    pub fn switch_workspace(&mut self, workspace: usize) {
        self.workspace = workspace;
        self.clear_selection();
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
                    muted: tab.muted,
                    group: tab.group.clone(),
                    group_color: tab.group_color,
                    last_viewed_day: tab.last_viewed_day,
                    container: tab.container.clone(),
                })
                .collect(),
            workspace: self.workspace,
            window_name: self.window_name.clone(),
            splits: self
                .splits
                .iter()
                .filter_map(|&(left, right)| Some((index(left)?, index(right)?)))
                .collect(),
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

    /// An id this window has not given to a tab before.
    fn fresh_id(&mut self) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn open_page(&mut self, address: String, title: String, pinned: bool) -> TabId {
        let id = self.fresh_id();
        self.pages.push(Tab {
            id,
            address,
            title,
            navigation: Navigation::default(),
            inactive: false,
            workspace: self.workspace,
            pinned,
            muted: false,
            group: None,
            group_color: GroupColor::default(),
            last_viewed_day: None,
            container: None,
            audible: false,
            renderer_exit: None,
        });
        // A new tab is shown, which ends the picking unless the change keeps it.
        self.selection.clear();
        self.anchor = Some(id);
        self.selected.insert(self.workspace, id);
        id
    }

    /// Shows the tab. Showing another tab than the one in front ends the picking of several.
    pub fn activate(&mut self, id: TabId) -> bool {
        if self.visible().any(|tab| tab.id == id) {
            if self.active().is_none_or(|tab| tab.id != id) {
                self.selection.clear();
                self.anchor = Some(id);
            }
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
        self.remove_split(id);
        let workspace = self.workspace;
        if let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) {
            tab.pinned = !tab.pinned;
            tab.group = None;
            tab.workspace = workspace;
        }
        self.tidy_selection();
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
            | EngineEvent::Navigation(id, _)
            | EngineEvent::Inactive(id, _)
            | EngineEvent::Audible(id, _)
            | EngineEvent::RendererTerminated(id, _) => *id,
            _ => return false,
        };
        let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) else {
            return false;
        };
        match event {
            EngineEvent::Address(_, address) => tab.address = address,
            EngineEvent::Title(_, title) => tab.title = title,
            EngineEvent::Navigation(_, navigation) => {
                if navigation.loading {
                    tab.renderer_exit = None;
                }
                tab.navigation = navigation;
            }
            EngineEvent::Inactive(_, inactive) => tab.inactive = inactive,
            EngineEvent::Audible(_, audible) => tab.audible = audible,
            EngineEvent::RendererTerminated(_, reason) => {
                tab.renderer_exit = Some(reason);
                tab.audible = false;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
#[path = "tabs/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tabs/picking_tests/mod.rs"]
mod picking_tests;
