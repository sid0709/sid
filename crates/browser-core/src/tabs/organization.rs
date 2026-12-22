use super::{GroupColor, Tab, TabId, Tabs};
use crate::Navigation;

/// How many entries the recently closed list keeps.
pub(super) const CLOSED_LIMIT: usize = 20;

/// An entry in the recently closed list: one tab, or a whole group closed together.
#[derive(Clone, Debug)]
pub enum ClosedEntry {
    Tab(Tab),
    Group {
        title: String,
        color: GroupColor,
        tabs: Vec<Tab>,
    },
}

impl ClosedEntry {
    pub fn label(&self) -> &str {
        match self {
            ClosedEntry::Tab(tab) => tab.label(),
            ClosedEntry::Group { title, .. } => title,
        }
    }
}

/// A recently closed entry as the profile keeps it between runs. It holds what reopening needs,
/// not the closed page or its history.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClosedRecord {
    Tab(ClosedTab),
    Group {
        title: String,
        color: GroupColor,
        tabs: Vec<ClosedTab>,
    },
}

/// A tab in a [`ClosedRecord`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClosedTab {
    pub address: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub workspace: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default)]
    pub group_color: GroupColor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
}

impl From<&Tab> for ClosedTab {
    fn from(tab: &Tab) -> Self {
        Self {
            address: tab.address.clone(),
            title: tab.title.clone(),
            pinned: tab.pinned,
            workspace: tab.workspace,
            group: tab.group.clone(),
            group_color: tab.group_color,
            container: tab.container.clone(),
        }
    }
}

impl From<&ClosedEntry> for ClosedRecord {
    fn from(entry: &ClosedEntry) -> Self {
        match entry {
            ClosedEntry::Tab(tab) => Self::Tab(tab.into()),
            ClosedEntry::Group { title, color, tabs } => Self::Group {
                title: title.clone(),
                color: *color,
                tabs: tabs.iter().map(ClosedTab::from).collect(),
            },
        }
    }
}

impl Tabs {
    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }

    /// The recently closed entries, oldest first.
    pub fn recently_closed(&self) -> &[ClosedEntry] {
        &self.closed
    }

    /// The recently closed entries as the profile keeps them, oldest first.
    pub fn closed_records(&self) -> Vec<ClosedRecord> {
        self.closed.iter().map(ClosedRecord::from).collect()
    }

    /// Replaces the recently closed entries with the profile's, keeping the newest.
    pub fn set_closed_records(&mut self, records: &[ClosedRecord]) {
        let mut closed = Vec::with_capacity(records.len());
        for record in records {
            let entry = match record {
                ClosedRecord::Tab(tab) => ClosedEntry::Tab(self.closed_tab(tab)),
                ClosedRecord::Group { title, color, tabs } => ClosedEntry::Group {
                    title: title.clone(),
                    color: *color,
                    tabs: tabs.iter().map(|tab| self.closed_tab(tab)).collect(),
                },
            };
            closed.push(entry);
        }
        let excess = closed.len().saturating_sub(CLOSED_LIMIT);
        closed.drain(..excess);
        self.closed = closed;
    }

    /// A tab rebuilt from the profile, with an id of its own. Its page is not loaded until it is
    /// opened again.
    fn closed_tab(&mut self, saved: &ClosedTab) -> Tab {
        Tab {
            id: self.fresh_id(),
            address: saved.address.clone(),
            title: saved.title.clone(),
            navigation: Navigation::default(),
            inactive: false,
            workspace: saved.workspace,
            pinned: saved.pinned,
            muted: false,
            group: saved.group.clone(),
            group_color: saved.group_color,
            last_viewed_day: None,
            container: saved.container.clone(),
            audible: false,
            renderer_exit: None,
        }
    }

    /// Reopens the most recently closed entry.
    pub fn reopen(&mut self) -> Option<TabId> {
        self.reopen_at(self.closed.len().checked_sub(1)?)
    }

    /// Reopens the entry at this index of [`Tabs::recently_closed`].
    pub fn reopen_at(&mut self, index: usize) -> Option<TabId> {
        if index >= self.closed.len() {
            return None;
        }
        match self.closed.remove(index) {
            ClosedEntry::Tab(tab) => {
                let group = tab.group.clone().map(|name| (name, tab.group_color));
                Some(self.restore_tab(tab, group))
            }
            ClosedEntry::Group { title, color, tabs } => {
                let title = self.unique_group_title(&title);
                let workspace = tabs.first()?.workspace;
                self.workspace = workspace;
                let mut first = None;
                for tab in tabs {
                    let id = self.restore_tab(tab, Some((title.clone(), color)));
                    first.get_or_insert(id);
                }
                if let Some(id) = first {
                    self.activate(id);
                }
                first
            }
        }
    }

    fn restore_tab(&mut self, tab: Tab, group: Option<(String, GroupColor)>) -> TabId {
        self.workspace = tab.workspace;
        let id = self.open_page(tab.address, tab.title, tab.pinned);
        if let Some(added) = self.pages.last_mut() {
            added.navigation = tab.navigation;
            added.last_viewed_day = tab.last_viewed_day;
            added.muted = tab.muted;
            added.container = tab.container;
        }
        self.assign_group(id, group);
        id
    }

    /// Opens a tab right after `reference`. A tab opened from a tab of a group joins the group, as
    /// in Chrome, so that the group stays one run of tabs.
    pub fn open_after(&mut self, reference: TabId, address: String) -> TabId {
        let id = self.open(address);
        if let Some(index) = self.pages.iter().position(|tab| tab.id == reference)
            && let Some(mut tab) = self.pages.pop()
        {
            let from = &self.pages[index];
            if !from.pinned && from.workspace == tab.workspace {
                tab.group.clone_from(&from.group);
                tab.group_color = from.group_color;
            }
            let at = self.after_split(index);
            self.pages.insert(at + 1, tab);
        }
        id
    }

    /// Opens a tab behind the one in front, right after `reference`: in its workspace, its group and
    /// its container, whichever workspace is shown. What the person looks at and picked stays.
    pub fn open_behind(&mut self, reference: TabId, address: String) -> TabId {
        let workspace = self.workspace;
        let front = self.selected.get(&workspace).copied();
        self.keep_selection(|tabs| {
            let id = tabs.open_after(reference, address);
            match front {
                Some(front) => tabs.selected.insert(workspace, front),
                None => tabs.selected.remove(&workspace),
            };
            let from = tabs.pages.iter().find(|tab| tab.id == reference).cloned();
            if let Some(from) = from
                && let Some(tab) = tabs.pages.iter_mut().find(|tab| tab.id == id)
            {
                if !from.pinned {
                    tab.workspace = from.workspace;
                    tab.group = from.group;
                    tab.group_color = from.group_color;
                }
                tab.container = from.container;
            }
            id
        })
    }

    pub fn move_before(&mut self, id: TabId, target: TabId) -> bool {
        if id == target {
            return false;
        }
        let Some(source) = self.pages.iter().position(|tab| tab.id == id) else {
            return false;
        };
        let Some(destination) = self.pages.iter().position(|tab| tab.id == target) else {
            return false;
        };
        if self.pages[source].pinned != self.pages[destination].pinned
            || (!self.pages[source].pinned
                && self.pages[source].workspace != self.pages[destination].workspace)
        {
            return false;
        }
        let group = self.pages[destination].group.clone();
        let color = self.pages[destination].group_color;
        let mut tab = self.pages.remove(source);
        tab.group = group;
        tab.group_color = color;
        self.pages
            .insert(destination - usize::from(source < destination), tab);
        true
    }

    pub fn move_to_workspace(&mut self, id: TabId, workspace: usize) -> bool {
        let Some(tab) = self
            .pages
            .iter_mut()
            .find(|tab| tab.id == id && !tab.pinned)
        else {
            return false;
        };
        if tab.workspace == workspace {
            return false;
        }
        tab.workspace = workspace;
        tab.group = None;
        self.remove_split(id);
        self.forget_picked(id);
        self.ensure_active();
        true
    }

    /// Puts the tab in a group with this title, or takes it out of its group. It joins an
    /// existing group of that title in the workspace and keeps that group's color.
    pub fn set_group(&mut self, id: TabId, group: Option<String>) {
        let group = group.map(|name| (name, self.fresh_group_color()));
        self.assign_group(id, group);
    }

    pub fn group_collapsed(&self, group: &str) -> bool {
        self.collapsed_groups
            .iter()
            .any(|(workspace, name)| *workspace == self.workspace && name == group)
    }

    pub fn toggle_group(&mut self, group: &str) {
        if let Some(index) = self
            .collapsed_groups
            .iter()
            .position(|(space, name)| *space == self.workspace && name == group)
        {
            self.collapsed_groups.remove(index);
        } else {
            self.collapsed_groups.push((self.workspace, group.into()));
        }
    }

    pub fn mark_viewed(&mut self, day: i32) {
        let Some(id) = self.active().map(|tab| tab.id) else {
            return;
        };
        if let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) {
            tab.last_viewed_day = Some(day);
        }
    }
}

impl Tabs {
    pub fn window_name(&self) -> &str {
        &self.window_name
    }

    /// Forgets the renderer's termination once a reload has been requested.
    pub fn clear_renderer_exit(&mut self, id: TabId) {
        if let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) {
            tab.renderer_exit = None;
        }
    }

    pub fn set_window_name(&mut self, name: String) {
        self.window_name = name;
    }

    pub fn set_muted(&mut self, id: TabId, muted: bool) {
        if let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) {
            tab.muted = muted;
        }
    }

    pub fn duplicate(&mut self, id: TabId) -> Option<TabId> {
        let tab = self.pages.iter().find(|tab| tab.id == id)?.clone();
        let duplicate = self.open_after(id, tab.address);
        let copy = self.pages.iter_mut().find(|tab| tab.id == duplicate)?;
        copy.title = tab.title;
        copy.muted = tab.muted;
        copy.group = tab.group;
        copy.group_color = tab.group_color;
        copy.pinned = tab.pinned;
        copy.container = tab.container;
        Some(duplicate)
    }

    pub fn open_batch(&mut self, addresses: Vec<String>, group: Option<String>, foreground: bool) {
        let selected = self.active().map(|tab| tab.id);
        let group = group.map(|base| self.unique_group_title(&base));
        let mut first = None;
        let picked = (!foreground).then(|| (self.selection.clone(), self.anchor));
        for address in addresses {
            let id = self.open(address);
            first.get_or_insert(id);
            self.set_group(id, group.clone());
        }
        if let Some(id) = selected.filter(|_| !foreground).or(first) {
            self.activate(id);
        }
        // Tabs opened behind leave the tabs that were picked picked.
        if let Some((selection, anchor)) = picked {
            self.selection = selection;
            self.anchor = anchor;
            self.tidy_selection();
        }
    }
}

impl Tabs {
    pub fn close(&mut self, id: TabId) -> bool {
        let Some(tab) = self.detach(id) else {
            return false;
        };
        self.push_closed(ClosedEntry::Tab(tab));
        true
    }

    pub(super) fn push_closed(&mut self, entry: ClosedEntry) {
        self.closed.push(entry);
        if self.closed.len() > CLOSED_LIMIT {
            self.closed.remove(0);
        }
    }

    pub fn detach(&mut self, id: TabId) -> Option<Tab> {
        let index = self.pages.iter().position(|tab| tab.id == id)?;
        let partner = self.split_partner(id);
        self.remove_split(id);
        let was_active = self.active().is_some_and(|tab| tab.id == id);
        let tab = self.pages.remove(index);
        // With several tabs picked, the first of those left takes the place of the one closed.
        self.forget_picked(id);
        if was_active && partner.is_some_and(|other| self.activate(other)) {
            return Some(tab);
        }
        if was_active
            && self.active().is_none()
            && let Some(fallback) = self.pages[index..]
                .iter()
                .chain(self.pages[..index].iter().rev())
                .find(|tab| tab.workspace == self.workspace && !tab.pinned)
                .map(|tab| tab.id)
        {
            self.activate(fallback);
        }
        Some(tab)
    }

    pub fn activate_any(&mut self, id: TabId) -> bool {
        let Some(tab) = self.pages.iter().find(|tab| tab.id == id) else {
            return false;
        };
        if !tab.pinned {
            self.workspace = tab.workspace;
        }
        self.activate(id)
    }

    pub fn related_to_close(&self, id: TabId, to_right: bool) -> Vec<TabId> {
        let tabs: Vec<_> = self.visible().collect();
        let Some(index) = tabs.iter().position(|tab| tab.id == id) else {
            return Vec::new();
        };
        let start = if !to_right || tabs[index].pinned {
            0
        } else {
            index + 1
        };
        tabs[start..]
            .iter()
            .filter(|tab| !tab.pinned && tab.id != id)
            .map(|tab| tab.id)
            .collect()
    }

    /// Adds a tab moved from another window, keeping its page state, group and container.
    pub fn receive(&mut self, tab: &Tab) -> TabId {
        let id = self.open_page(tab.address.clone(), tab.title.clone(), tab.pinned);
        if let Some(added) = self.pages.last_mut() {
            added.navigation = tab.navigation;
            added.muted = tab.muted;
            added.last_viewed_day = tab.last_viewed_day;
            added.container = tab.container.clone();
        }
        self.assign_group(id, tab.group.clone().map(|name| (name, tab.group_color)));
        id
    }
}
