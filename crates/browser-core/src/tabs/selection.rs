use super::{TabId, Tabs};

impl Tabs {
    pub fn is_selected(&self, id: TabId) -> bool {
        self.selection.contains(&id)
    }

    /// The tabs picked with ⌘ or ⇧ click, in tab order.
    pub fn selection(&self) -> Vec<TabId> {
        self.visible()
            .map(|tab| tab.id)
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

    /// ⌘ click: adds the tab to the selection, or takes it out. The active tab joins the
    /// selection first, so that it is part of what is picked.
    pub fn toggle_selection(&mut self, id: TabId) {
        if !self.visible().any(|tab| tab.id == id) {
            return;
        }
        if self.selection.is_empty()
            && let Some(active) = self.active().map(|tab| tab.id)
        {
            self.selection.push(active);
        }
        if let Some(index) = self.selection.iter().position(|selected| *selected == id) {
            self.selection.remove(index);
        } else {
            self.selection.push(id);
        }
    }

    /// ⇧ click: selects every tab from the active tab to this one, in tab order.
    pub fn extend_selection(&mut self, id: TabId) {
        let ordered: Vec<TabId> = self.visible().map(|tab| tab.id).collect();
        let Some(target) = ordered.iter().position(|item| *item == id) else {
            return;
        };
        let anchor = self
            .active()
            .and_then(|tab| ordered.iter().position(|item| *item == tab.id))
            .unwrap_or(target);
        let (start, end) = (anchor.min(target), anchor.max(target));
        self.selection = ordered[start..=end].to_vec();
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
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
}
