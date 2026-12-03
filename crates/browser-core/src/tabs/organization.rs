use super::{Tab, TabId, Tabs};

impl Tabs {
    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }

    pub fn reopen(&mut self) -> Option<TabId> {
        let tab = self.closed.pop()?;
        self.workspace = tab.workspace;
        let id = self.open_page(tab.address, tab.title, tab.pinned);
        self.set_group(id, tab.group);
        self.set_muted(id, tab.muted);
        Some(id)
    }

    pub fn open_after(&mut self, reference: TabId, address: String) -> TabId {
        let id = self.open(address);
        if let Some(index) = self.pages.iter().position(|tab| tab.id == reference)
            && let Some(tab) = self.pages.pop()
        {
            self.pages.insert(index + 1, tab);
        }
        id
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
        let mut tab = self.pages.remove(source);
        tab.group = group;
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
        self.selected.retain(|_, selected| *selected != id);
        self.ensure_active();
        true
    }

    pub fn set_group(&mut self, id: TabId, group: Option<String>) {
        if let Some(tab) = self
            .pages
            .iter_mut()
            .find(|tab| tab.id == id && !tab.pinned)
        {
            tab.group = group;
        }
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
        copy.pinned = tab.pinned;
        Some(duplicate)
    }

    pub fn open_batch(&mut self, addresses: Vec<String>, group: Option<String>, foreground: bool) {
        let selected = self.active().map(|tab| tab.id);
        let group = group.map(|base| {
            let used = |name: &str| self.visible().any(|tab| tab.group.as_deref() == Some(name));
            if !used(&base) {
                return base;
            }
            (2..)
                .map(|index| format!("{base} ({index})"))
                .find(|name| !used(name))
                .unwrap_or(base)
        });
        let mut first = None;
        for address in addresses {
            let id = self.open(address);
            first.get_or_insert(id);
            self.set_group(id, group.clone());
        }
        if let Some(id) = selected.filter(|_| !foreground).or(first) {
            self.activate(id);
        }
    }
}

impl Tabs {
    pub fn close(&mut self, id: TabId) -> bool {
        let Some(tab) = self.detach(id) else {
            return false;
        };
        self.closed.push(tab);
        if self.closed.len() > 20 {
            self.closed.remove(0);
        }
        true
    }

    pub fn detach(&mut self, id: TabId) -> Option<Tab> {
        let index = self.pages.iter().position(|tab| tab.id == id)?;
        let partner = self.split_partner(id);
        self.remove_split(id);
        let was_active = self.active().is_some_and(|tab| tab.id == id);
        let tab = self.pages.remove(index);
        self.selected.retain(|_, selected| *selected != id);
        if was_active && partner.is_some_and(|other| self.activate(other)) {
            return Some(tab);
        }
        if was_active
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

    pub fn receive(&mut self, tab: &Tab) -> TabId {
        let id = self.open_page(tab.address.clone(), tab.title.clone(), tab.pinned);
        if let Some(added) = self.pages.last_mut() {
            added.navigation = tab.navigation;
            added.muted = tab.muted;
            added.group = tab.group.clone();
            added.last_viewed_day = tab.last_viewed_day;
        }
        id
    }
}
