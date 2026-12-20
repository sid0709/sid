use super::{ClosedEntry, Tab, TabId, Tabs};
use crate::Link;

/// The colors a tab group can take, in the order a new group is given one.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum GroupColor {
    #[default]
    Blue,
    Red,
    Yellow,
    Green,
    Pink,
    Purple,
    Cyan,
    Grey,
}

impl GroupColor {
    pub const ALL: [GroupColor; 8] = [
        GroupColor::Blue,
        GroupColor::Red,
        GroupColor::Yellow,
        GroupColor::Green,
        GroupColor::Pink,
        GroupColor::Purple,
        GroupColor::Cyan,
        GroupColor::Grey,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GroupColor::Blue => "Blue",
            GroupColor::Red => "Red",
            GroupColor::Yellow => "Yellow",
            GroupColor::Green => "Green",
            GroupColor::Pink => "Pink",
            GroupColor::Purple => "Purple",
            GroupColor::Cyan => "Cyan",
            GroupColor::Grey => "Grey",
        }
    }
}

/// A group of tabs kept after it was closed, to be opened again later.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedGroup {
    pub title: String,
    pub color: GroupColor,
    pub tabs: Vec<Link>,
}

impl Tabs {
    /// The color the group with this title has in the current workspace.
    pub fn group_color(&self, group: &str) -> Option<GroupColor> {
        self.visible()
            .find(|tab| tab.group.as_deref() == Some(group))
            .map(|tab| tab.group_color)
    }

    /// Gives every tab of the group in the current workspace the new color.
    pub fn set_group_color(&mut self, group: &str, color: GroupColor) {
        let workspace = self.workspace;
        for tab in self.pages.iter_mut().filter(|tab| {
            tab.workspace == workspace && !tab.pinned && tab.group.as_deref() == Some(group)
        }) {
            tab.group_color = color;
        }
    }

    /// Renames a group in the current workspace. Its tabs keep their color and whether it is
    /// collapsed. A name that another group here already uses joins that group, which takes the
    /// renamed group's color.
    pub fn rename_group(&mut self, group: &str, title: &str) -> bool {
        let title = title.trim();
        let Some(color) = self.group_color(group) else {
            return false;
        };
        if title.is_empty() || title == group {
            return false;
        }
        let workspace = self.workspace;
        let mut changed = false;
        for tab in self.pages.iter_mut().filter(|tab| {
            tab.workspace == workspace && !tab.pinned && tab.group.as_deref() == Some(group)
        }) {
            tab.group = Some(title.into());
            changed = true;
        }
        if !changed {
            return false;
        }
        self.set_group_color(title, color);
        for (collapsed_workspace, name) in &mut self.collapsed_groups {
            if *collapsed_workspace == workspace && name.as_str() == group {
                *name = title.into();
            }
        }
        true
    }

    /// A title no group in the current workspace uses yet, based on `base`.
    pub fn unique_group_title(&self, base: &str) -> String {
        let used = |name: &str| self.visible().any(|tab| tab.group.as_deref() == Some(name));
        if !used(base) {
            return base.into();
        }
        (2..)
            .map(|index| format!("{base} ({index})"))
            .find(|name| !used(name))
            .unwrap_or_else(|| base.into())
    }

    /// The color a brand-new group gets: the first one no group here uses.
    pub fn fresh_group_color(&self) -> GroupColor {
        GroupColor::ALL
            .into_iter()
            .find(|color| {
                !self
                    .visible()
                    .any(|tab| tab.group.is_some() && tab.group_color == *color)
            })
            .unwrap_or_default()
    }

    /// Puts the tabs into a group with this title and color. Pinned tabs stay out of groups.
    pub fn group_tabs(&mut self, ids: &[TabId], title: &str, color: GroupColor) -> bool {
        let mut changed = false;
        // The halves of a split view are grouped together.
        for id in &self.with_split_partners(ids) {
            if let Some(tab) = self
                .pages
                .iter_mut()
                .find(|tab| tab.id == *id && !tab.pinned)
            {
                tab.group = Some(title.into());
                tab.group_color = color;
                changed = true;
            }
        }
        if changed {
            self.set_group_color(title, color);
            self.gather_group(title);
        }
        changed
    }

    /// Puts the group's tabs in the current workspace next to each other, where its first tab is,
    /// in their order: a group is one run of tabs in the strip, as in Chrome.
    pub(super) fn gather_group(&mut self, title: &str) {
        let workspace = self.workspace;
        let member = |tab: &Tab| {
            tab.workspace == workspace && !tab.pinned && tab.group.as_deref() == Some(title)
        };
        let Some(first) = self.pages.iter().position(member) else {
            return;
        };
        // Every tab before the first member is not one, so the members go back in at its place.
        let (members, mut pages): (Vec<Tab>, Vec<Tab>) = std::mem::take(&mut self.pages)
            .into_iter()
            .partition(member);
        let at = first.min(pages.len());
        pages.splice(at..at, members);
        self.pages = pages;
    }

    /// The group's tabs in the current workspace as a saved group, or None if there are none.
    pub fn saved_group(&self, title: &str) -> Option<SavedGroup> {
        let tabs: Vec<&Tab> = self.group_members(title);
        let color = tabs.first()?.group_color;
        Some(SavedGroup {
            title: title.into(),
            color,
            tabs: tabs
                .iter()
                .map(|tab| Link::new(tab.label(), tab.address.clone()))
                .collect(),
        })
    }

    /// Closes every tab of the group in the current workspace. They are kept as one entry in
    /// the recently closed list, so the whole group can be reopened.
    pub fn close_group(&mut self, title: &str) -> bool {
        let ids = self.group_ids(title);
        if ids.is_empty() {
            return false;
        }
        let color = self.group_color(title).unwrap_or_default();
        let mut tabs = Vec::new();
        for id in ids {
            if let Some(tab) = self.detach(id) {
                tabs.push(tab);
            }
        }
        self.push_closed(ClosedEntry::Group {
            title: title.into(),
            color,
            tabs,
        });
        true
    }

    /// Opens a saved group's pages as a group in the current workspace. Returns the first tab.
    pub fn open_saved_group(&mut self, group: &SavedGroup) -> Option<TabId> {
        let title = self.unique_group_title(&group.title);
        let mut first = None;
        for link in &group.tabs {
            let id = self.open_page(link.url.clone(), link.title.clone(), false);
            self.assign_group(id, Some((title.clone(), group.color)));
            first.get_or_insert(id);
        }
        if let Some(id) = first {
            self.activate(id);
        }
        first
    }

    /// The ids of the group's tabs in the current workspace, in tab order.
    pub fn group_ids(&self, title: &str) -> Vec<TabId> {
        self.group_members(title).iter().map(|tab| tab.id).collect()
    }

    fn group_members(&self, title: &str) -> Vec<&Tab> {
        self.visible()
            .filter(|tab| !tab.pinned && tab.group.as_deref() == Some(title))
            .collect()
    }

    /// Sets a tab's group, giving it the color of the group it joins. A new group gets a
    /// color no other group here uses.
    pub(super) fn assign_group(&mut self, id: TabId, group: Option<(String, GroupColor)>) {
        let group = group.map(|(name, color)| {
            let color = self.group_color(&name).unwrap_or(color);
            (name, color)
        });
        // The halves of a split view are in one group, or in none.
        for id in self.with_split_partners(&[id]) {
            if let Some(tab) = self
                .pages
                .iter_mut()
                .find(|tab| tab.id == id && !tab.pinned)
            {
                match group.clone() {
                    Some((name, color)) => {
                        tab.group = Some(name);
                        tab.group_color = color;
                    }
                    None => tab.group = None,
                }
            }
        }
    }
}
