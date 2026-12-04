use super::{TabId, Tabs};

impl Tabs {
    /// The tabs nobody has viewed for `days` days or more, which may be closed to the recently
    /// closed list. Pinned, playing and shown tabs, and those never viewed, are kept.
    pub fn stale_tabs(&self, today: i32, days: u16) -> Vec<TabId> {
        if days == 0 {
            return Vec::new();
        }
        let shown: Vec<TabId> = self
            .selected
            .values()
            .copied()
            .chain(self.splits.iter().flat_map(|&(left, right)| [left, right]))
            .collect();
        self.pages
            .iter()
            .filter(|tab| {
                !tab.pinned
                    && !tab.audible
                    && !shown.contains(&tab.id)
                    && tab
                        .last_viewed_day
                        .is_some_and(|day| today - day >= i32::from(days))
            })
            .map(|tab| tab.id)
            .collect()
    }
}
