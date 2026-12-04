use super::{TabId, Tabs};

impl Tabs {
    pub fn active_split(&self) -> Option<(TabId, TabId)> {
        let id = self.active()?.id;
        self.splits
            .iter()
            .copied()
            .find(|&(left, right)| left == id || right == id)
    }

    pub fn split_partner(&self, id: TabId) -> Option<TabId> {
        self.splits.iter().find_map(|&(left, right)| {
            if left == id {
                Some(right)
            } else {
                (right == id).then_some(left)
            }
        })
    }

    pub fn pair(&mut self, left: TabId, right: TabId) {
        let mut pair = self
            .pages
            .iter()
            .filter(|tab| tab.id == left || tab.id == right);
        let (Some(first), Some(second)) = (pair.next(), pair.next()) else {
            return;
        };
        if first.pinned || second.pinned || first.workspace != second.workspace {
            return;
        }
        self.remove_split(left);
        self.remove_split(right);
        self.splits.push((left, right));
    }

    pub fn remove_split(&mut self, id: TabId) {
        self.splits
            .retain(|&(left, right)| left != id && right != id);
    }
}
