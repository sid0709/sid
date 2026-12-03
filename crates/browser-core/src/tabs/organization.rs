use super::{TabId, Tabs};

impl Tabs {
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
