//! Picking several tabs, as Chrome does.
//!
//! A click on a tab picks that tab alone and shows it. ⌘ click adds a tab to the picked ones or
//! takes it out. ⇧ click picks every tab from the anchor to the one clicked, in place of what was
//! picked, and ⇧⌘ click adds that range to what was picked. The anchor is the last tab clicked
//! plainly or with ⌘ (the tab in front, when none was).
//!
//! The tab clicked is the one shown, so the tab in front is always among the picked ones: when it
//! is taken out of them the first tab that is still picked is shown in its place, and showing a
//! tab that is not picked by other means (a shortcut, a new tab) ends the picking. At least two
//! tabs are picked, or none: one tab alone is no selection. The picked tabs are the visible
//! ones; tabs of other workspaces are never among them.

use super::{TabId, Tabs};

impl Tabs {
    pub fn is_selected(&self, id: TabId) -> bool {
        self.selection.contains(&id)
    }

    /// The tabs picked with ⌘ or ⇧ click, in the order the strip shows them.
    pub fn selection(&self) -> Vec<TabId> {
        if self.selection.is_empty() {
            return Vec::new();
        }
        self.strip_order()
            .into_iter()
            .filter(|id| self.selection.contains(id))
            .collect()
    }

    /// The tabs an action on this tab applies to: the whole selection when the tab is part of
    /// it, otherwise the tab alone.
    pub fn targets(&self, id: TabId) -> Vec<TabId> {
        if self.is_selected(id) {
            self.selection()
        } else {
            vec![id]
        }
    }

    /// The tabs ⌘W closes, as Chrome has it: every picked tab when several are picked, else the tab
    /// in front.
    pub fn close_shortcut_targets(&self) -> Vec<TabId> {
        let picked = self.selection();
        if picked.len() > 1 {
            picked
        } else {
            self.active().map(|tab| vec![tab.id]).unwrap_or_default()
        }
    }

    /// The tab a ⇧ click counts from.
    pub fn anchor(&self) -> Option<TabId> {
        self.anchor
            .filter(|anchor| self.visible().any(|tab| tab.id == *anchor))
            .or_else(|| self.active().map(|tab| tab.id))
    }

    /// A plain click: only this tab is picked, and it is shown. It is the anchor.
    pub fn select_only(&mut self, id: TabId) -> bool {
        if !self.visible().any(|tab| tab.id == id) {
            return false;
        }
        self.selection.clear();
        self.anchor = Some(id);
        self.selected.insert(self.workspace, id);
        true
    }

    /// ⌘ click: adds the tab to the picked ones and shows it, or, if it was picked, takes it
    /// out. The tab in front counts as picked before the first of these. The last picked tab
    /// cannot be taken out.
    pub fn toggle_selection(&mut self, id: TabId) {
        let Some(active) = self.active().map(|tab| tab.id) else {
            return;
        };
        if !self.visible().any(|tab| tab.id == id) {
            return;
        }
        let mut picked = self.picked_with_active(active);
        if let Some(place) = picked.iter().position(|tab| *tab == id) {
            if picked.len() == 1 {
                return;
            }
            picked.remove(place);
            self.anchor = Some(id);
            if active == id
                && let Some(first) = self
                    .strip_order()
                    .into_iter()
                    .find(|tab| picked.contains(tab))
            {
                self.selected.insert(self.workspace, first);
            }
        } else {
            picked.push(id);
            self.anchor = Some(id);
            self.selected.insert(self.workspace, id);
        }
        self.selection = picked;
        self.tidy_selection();
    }

    /// ⇧ click: picks every tab from the anchor to this one, in the order of the strip, in place
    /// of what was picked, and shows this one. The anchor stays.
    pub fn extend_selection(&mut self, id: TabId) {
        let order = self.strip_order();
        self.extend_selection_in(&order, id);
    }

    /// ⇧ click, in an order the tabs are shown in that is not the strip's: the sidebar groups its
    /// tabs by day, so that tabs next to each other in tab order are not next to each other there.
    pub fn extend_selection_in(&mut self, order: &[TabId], id: TabId) {
        if let Some(range) = self.range_to(order, id) {
            self.selection = range;
            self.selected.insert(self.workspace, id);
            self.tidy_selection();
        }
    }

    /// ⇧⌘ click: adds every tab from the anchor to this one to the picked ones, and shows this
    /// one. The anchor stays.
    pub fn add_selection_range(&mut self, id: TabId) {
        let order = self.strip_order();
        self.add_selection_range_in(&order, id);
    }

    /// ⇧⌘ click, in the order the tabs are shown in, as `extend_selection_in` has it.
    pub fn add_selection_range_in(&mut self, order: &[TabId], id: TabId) {
        let Some(active) = self.active().map(|tab| tab.id) else {
            return;
        };
        if let Some(range) = self.range_to(order, id) {
            let mut picked = self.picked_with_active(active);
            for tab in range {
                if !picked.contains(&tab) {
                    picked.push(tab);
                }
            }
            self.selection = picked;
            self.selected.insert(self.workspace, id);
            self.tidy_selection();
        }
    }

    /// Ends the picking. The tab in front stays in front, and is the anchor.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
        self.anchor = self.active().map(|tab| tab.id);
    }

    /// Runs a change that may open and show tabs, and gives the picking back as it was after it,
    /// as long as the tab in front is still among the picked tabs. A link opened in the
    /// background does not end it.
    pub fn keep_selection<R>(&mut self, change: impl FnOnce(&mut Self) -> R) -> R {
        let (selection, anchor) = (self.selection.clone(), self.anchor);
        let result = change(self);
        self.selection = selection;
        self.anchor = anchor;
        self.tidy_selection();
        result
    }

    /// Closes the tabs. Each one goes to the recently closed list. Returns how many closed.
    pub fn close_tabs(&mut self, ids: &[TabId]) -> usize {
        ids.iter().filter(|id| self.close(**id)).count()
    }

    /// Takes the tabs out of their groups.
    pub fn ungroup_tabs(&mut self, ids: &[TabId]) {
        for id in ids {
            self.assign_group(*id, None);
        }
    }

    /// Pins the tabs, or lets them go. A tab that already is as asked is left alone. A tab that
    /// is pinned has no group and leaves its split view, and is in every workspace.
    pub fn pin_tabs(&mut self, ids: &[TabId], pinned: bool) {
        let ids: Vec<TabId> = ids
            .iter()
            .copied()
            .filter(|id| {
                self.pages
                    .iter()
                    .any(|tab| tab.id == *id && tab.pinned != pinned)
            })
            .collect();
        for id in ids {
            self.remove_split(id);
            let workspace = self.workspace;
            if let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) {
                tab.pinned = pinned;
                tab.group = None;
                tab.workspace = workspace;
            }
        }
        self.tidy_selection();
    }

    /// Selects the tab at `place` (1 is the first) as the strip shows them, pinned tabs first,
    /// or the last tab for 9, as ⌘1 to ⌘9 do. False when there is no such tab.
    pub fn activate_place(&mut self, place: u8) -> bool {
        let mut ordered: Vec<_> = self.visible().collect();
        ordered.sort_by_key(|tab| !tab.pinned);
        let tab = if place >= 9 {
            ordered.last()
        } else {
            ordered.get(usize::from(place.max(1)) - 1)
        };
        match tab.map(|tab| tab.id) {
            Some(id) => self.activate(id),
            None => false,
        }
    }

    /// The picked tabs, or just the one in front when nothing is picked yet.
    fn picked_with_active(&self, active: TabId) -> Vec<TabId> {
        if self.selection.is_empty() {
            vec![active]
        } else {
            self.selection.clone()
        }
    }

    /// The tabs from the anchor to this one, whichever comes first. None when this tab is not
    /// in the strip.
    fn range_to(&self, order: &[TabId], id: TabId) -> Option<Vec<TabId>> {
        let order: Vec<TabId> = order
            .iter()
            .copied()
            .filter(|tab| self.visible().any(|visible| visible.id == *tab))
            .collect();
        let target = order.iter().position(|tab| *tab == id)?;
        let anchor = self
            .anchor()
            .and_then(|anchor| order.iter().position(|tab| *tab == anchor))
            .unwrap_or(target);
        let (start, end) = (anchor.min(target), anchor.max(target));
        Some(order[start..=end].to_vec())
    }

    /// Takes a tab out of the picked ones, as it is closed, moved away or pinned. When the tab
    /// in front goes, another picked tab is shown.
    pub(super) fn forget_picked(&mut self, id: TabId) {
        // The tab may be out of the window's tabs by now, which `active` would not see.
        let was_shown = self.selected.get(&self.workspace) == Some(&id);
        self.selection.retain(|picked| *picked != id);
        if self.anchor == Some(id) {
            self.anchor = None;
        }
        // The tab is not shown in any workspace any more.
        self.selected.retain(|_, shown| *shown != id);
        if was_shown
            && let Some(next) = self
                .strip_order()
                .into_iter()
                .find(|tab| self.selection.contains(tab))
        {
            self.selected.insert(self.workspace, next);
        }
        self.tidy_selection();
    }

    /// Keeps the picking what it says it is: visible tabs only, the tab in front among them, and
    /// at least two. Anything else is no picking.
    pub(super) fn tidy_selection(&mut self) {
        let active = self.active().map(|tab| tab.id);
        let visible = |tabs: &Self, id: TabId| tabs.visible().any(|tab| tab.id == id);
        let picked: Vec<TabId> = self
            .selection
            .iter()
            .copied()
            .filter(|id| visible(self, *id))
            .collect();
        let mut seen = Vec::with_capacity(picked.len());
        for id in picked {
            if !seen.contains(&id) {
                seen.push(id);
            }
        }
        self.selection = seen;
        if self.selection.len() < 2 || active.is_none_or(|id| !self.selection.contains(&id)) {
            self.selection.clear();
        }
    }
}
