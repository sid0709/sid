//! Split views: two tabs shown side by side. The tabs of one are always next to each other in the
//! strip, the left pane's tab first, and share a group, as the two halves of the one tab the
//! strip draws for them.

use super::{DropAt, TabId, Tabs};

impl Tabs {
    pub fn active_split(&self) -> Option<(TabId, TabId)> {
        let id = self.active()?.id;
        self.split_pair(id)
    }

    /// The split view the tab is in: its left pane's tab, then its right pane's.
    pub fn split_pair(&self, id: TabId) -> Option<(TabId, TabId)> {
        self.splits
            .iter()
            .copied()
            .find(|&(left, right)| left == id || right == id)
    }

    pub fn split_partner(&self, id: TabId) -> Option<TabId> {
        self.split_pair(id)
            .map(|(left, right)| if left == id { right } else { left })
    }

    /// Whether the tab is the left pane's tab of a split view, which is the one that comes first
    /// in the strip.
    pub fn is_split_left(&self, id: TabId) -> bool {
        self.split_pair(id).is_some_and(|(left, _)| left == id)
    }

    /// Whether two tabs can be shown side by side at all: two tabs that are not the same one, not
    /// pinned and in the same workspace.
    fn pairable(&self, left: TabId, right: TabId) -> bool {
        if left == right {
            return false;
        }
        let mut pair = self
            .pages
            .iter()
            .filter(|tab| tab.id == left || tab.id == right);
        let (Some(first), Some(second)) = (pair.next(), pair.next()) else {
            return false;
        };
        !first.pinned && !second.pinned && first.workspace == second.workspace
    }

    /// Whether `pair(left, right)` would make a split view of two tabs that are in none yet: a
    /// menu that offers to show two tabs together asks this first, so that it never takes a tab
    /// out of the split view it is in.
    pub fn can_pair(&self, left: TabId, right: TabId) -> bool {
        self.pairable(left, right)
            && self.split_pair(left).is_none()
            && self.split_pair(right).is_none()
    }

    /// Shows `left` and `right` side by side, `left` in the left pane. They are put next to each
    /// other in the strip, in that order, and `right` joins the group of `left` (or has none, as
    /// `left` has none), so that the two stay one run. Tabs that are pinned, in different
    /// workspaces or the same tab cannot be paired; a tab that was in another split view leaves it.
    pub fn pair(&mut self, left: TabId, right: TabId) {
        if !self.pairable(left, right) {
            return;
        }
        self.remove_split(left);
        self.remove_split(right);
        self.splits.push((left, right));
        self.seat_split(left, right);
    }

    /// Puts `right` right after `left`, in `left`'s group.
    fn seat_split(&mut self, left: TabId, right: TabId) {
        let Some(from) = self.pages.iter().position(|tab| tab.id == right) else {
            return;
        };
        let mut tab = self.pages.remove(from);
        let Some(at) = self.pages.iter().position(|tab| tab.id == left) else {
            self.pages.insert(from, tab);
            return;
        };
        let beside = &self.pages[at];
        tab.group.clone_from(&beside.group);
        tab.group_color = beside.group_color;
        self.pages.insert(at + 1, tab);
    }

    /// The split view's panes trade places: the tab that was on the left is on the right, and in
    /// the strip, where the other half was. False when the tab is in no split view.
    pub fn swap_split(&mut self, id: TabId) -> bool {
        let Some(at) = self
            .splits
            .iter()
            .position(|&(left, right)| left == id || right == id)
        else {
            return false;
        };
        let (left, right) = self.splits[at];
        self.splits[at] = (right, left);
        let place = |id| self.pages.iter().position(|tab| tab.id == id);
        if let (Some(first), Some(second)) = (place(left), place(right)) {
            self.pages.swap(first, second);
        }
        true
    }

    pub fn remove_split(&mut self, id: TabId) {
        self.splits
            .retain(|&(left, right)| left != id && right != id);
    }

    /// `ids`, and the other half of each split view one of them is in, the left half first where
    /// the first of them was: a split view moves, groups and is dragged as one.
    pub fn with_split_partners(&self, ids: &[TabId]) -> Vec<TabId> {
        let mut all = Vec::with_capacity(ids.len() + 1);
        for id in ids {
            let halves = match self.split_pair(*id) {
                Some((left, right)) => vec![left, right],
                None => vec![*id],
            };
            for half in halves {
                if !all.contains(&half) {
                    all.push(half);
                }
            }
        }
        all
    }

    /// The place `at` names, moved out from between the two halves of a split view, if it was
    /// there: before the left half, or after the right one.
    pub fn outside_split(&self, at: DropAt) -> DropAt {
        match (at, self.split_pair(at.tab())) {
            (DropAt::Before(id), Some((left, right))) if id == right => DropAt::Before(left),
            (DropAt::After(id), Some((left, right))) if id == left => DropAt::After(right),
            _ => at,
        }
    }

    /// Where a tab opened after the tab at `index` goes: after it, or after its split view when it
    /// is the left half of one, so that the two halves stay next to each other.
    pub(super) fn after_split(&self, index: usize) -> usize {
        let beside_right = self.pages.get(index).is_some_and(|tab| {
            self.split_pair(tab.id).is_some_and(|(left, right)| {
                left == tab.id
                    && self
                        .pages
                        .get(index + 1)
                        .is_some_and(|next| next.id == right)
            })
        });
        index + usize::from(beside_right)
    }
}

#[cfg(test)]
mod tests {
    use crate::{DropAt, NEW_TAB, Tabs};

    use super::super::TabId;

    fn window(count: usize) -> (Tabs, Vec<TabId>) {
        let mut tabs = Tabs::default();
        let ids = (0..count)
            .map(|index| tabs.open(format!("https://example.com/{index}")))
            .collect();
        (tabs, ids)
    }

    fn order(tabs: &Tabs) -> Vec<TabId> {
        tabs.strip_order()
    }

    fn group_of(tabs: &Tabs, id: TabId) -> Option<String> {
        tabs.iter().find(|tab| tab.id == id).unwrap().group.clone()
    }

    #[test]
    fn a_pair_is_put_next_to_each_other_with_the_left_pane_first() {
        let (mut tabs, ids) = window(5);
        tabs.pair(ids[3], ids[0]);
        assert_eq!(order(&tabs), [ids[1], ids[2], ids[3], ids[0], ids[4]]);
        assert_eq!(tabs.split_pair(ids[0]), Some((ids[3], ids[0])));
        assert!(tabs.is_split_left(ids[3]));
        assert!(!tabs.is_split_left(ids[0]));
        // Pairing the same two the other way round turns the panes, and the strip follows.
        tabs.pair(ids[0], ids[3]);
        assert_eq!(order(&tabs), [ids[1], ids[2], ids[0], ids[3], ids[4]]);
    }

    #[test]
    fn the_partner_joins_the_group_of_the_tab_it_is_paired_with() {
        let (mut tabs, ids) = window(4);
        tabs.set_group(ids[0], Some("Work".into()));
        tabs.pair(ids[0], ids[3]);
        assert_eq!(group_of(&tabs, ids[3]).as_deref(), Some("Work"));
        assert_eq!(order(&tabs), [ids[0], ids[3], ids[1], ids[2]]);
        // And the other way: a partner of a group's tab that has none leaves its own group.
        tabs.set_group(ids[1], Some("Play".into()));
        tabs.pair(ids[2], ids[1]);
        assert_eq!(group_of(&tabs, ids[1]), None);
    }

    #[test]
    fn pinned_tabs_other_workspaces_and_one_tab_are_not_paired() {
        let (mut tabs, ids) = window(3);
        tabs.toggle_pin(ids[0]);
        tabs.pair(ids[0], ids[1]);
        assert_eq!(tabs.split_pair(ids[1]), None);
        tabs.pair(ids[1], ids[1]);
        assert_eq!(tabs.split_pair(ids[1]), None);
        tabs.pair(ids[1], TabId(999));
        assert_eq!(tabs.split_pair(ids[1]), None);
    }

    #[test]
    fn two_tabs_are_offered_a_split_view_only_when_neither_is_pinned_or_in_one_already() {
        let (mut tabs, ids) = window(6);
        assert!(tabs.can_pair(ids[0], ids[3]));
        assert!(tabs.can_pair(ids[3], ids[0]));
        // One tab, a tab that is not there, a pinned tab and a tab of another workspace.
        assert!(!tabs.can_pair(ids[0], ids[0]));
        assert!(!tabs.can_pair(ids[0], TabId(999)));
        tabs.toggle_pin(ids[1]);
        assert!(!tabs.can_pair(ids[0], ids[1]));
        assert!(tabs.move_to_workspace(ids[2], 1));
        assert!(!tabs.can_pair(ids[0], ids[2]));
        // A tab of a split view is not taken out of it, whichever side it is asked on.
        tabs.pair(ids[3], ids[4]);
        assert!(!tabs.can_pair(ids[0], ids[3]));
        assert!(!tabs.can_pair(ids[4], ids[0]));
        assert!(tabs.can_pair(ids[0], ids[5]));
        // Asking changed nothing.
        assert_eq!(tabs.split_pair(ids[3]), Some((ids[3], ids[4])));
        assert_eq!(tabs.split_pair(ids[0]), None);
    }

    #[test]
    fn a_tab_taken_into_a_new_pair_leaves_its_old_one() {
        let (mut tabs, ids) = window(4);
        tabs.pair(ids[0], ids[1]);
        tabs.pair(ids[1], ids[2]);
        assert_eq!(tabs.split_pair(ids[0]), None);
        assert_eq!(tabs.split_pair(ids[1]), Some((ids[1], ids[2])));
        assert_eq!(order(&tabs), [ids[0], ids[1], ids[2], ids[3]]);
    }

    #[test]
    fn swapping_turns_the_panes_and_the_halves_in_the_strip() {
        let (mut tabs, ids) = window(4);
        tabs.pair(ids[1], ids[2]);
        assert!(tabs.swap_split(ids[2]));
        assert_eq!(tabs.split_pair(ids[1]), Some((ids[2], ids[1])));
        assert_eq!(order(&tabs), [ids[0], ids[2], ids[1], ids[3]]);
        assert!(tabs.swap_split(ids[2]));
        assert_eq!(order(&tabs), [ids[0], ids[1], ids[2], ids[3]]);
        assert!(!tabs.swap_split(ids[0]));
    }

    #[test]
    fn a_pair_moves_as_one_and_never_lands_between_its_halves() {
        let (mut tabs, ids) = window(6);
        tabs.pair(ids[1], ids[2]);
        // Taken by one half, it takes the other with it.
        assert!(tabs.move_tabs(&[ids[2]], DropAt::After(ids[4])));
        assert_eq!(
            order(&tabs),
            [ids[0], ids[3], ids[4], ids[1], ids[2], ids[5]]
        );
        // A drop between the halves of a pair lands before it or after it, as the drop leans.
        assert!(tabs.move_tabs(&[ids[0]], DropAt::Before(ids[2])));
        assert_eq!(
            order(&tabs),
            [ids[3], ids[4], ids[0], ids[1], ids[2], ids[5]]
        );
        assert!(tabs.move_tabs(&[ids[3]], DropAt::After(ids[1])));
        assert_eq!(
            order(&tabs),
            [ids[4], ids[0], ids[1], ids[2], ids[3], ids[5]]
        );
        assert_eq!(tabs.split_pair(ids[1]), Some((ids[1], ids[2])));
    }

    #[test]
    fn a_place_between_the_halves_is_moved_to_the_pairs_edge() {
        let (mut tabs, ids) = window(4);
        tabs.pair(ids[1], ids[2]);
        let outside = |at| tabs.outside_split(at);
        assert_eq!(outside(DropAt::Before(ids[2])), DropAt::Before(ids[1]));
        assert_eq!(outside(DropAt::After(ids[1])), DropAt::After(ids[2]));
        // The pair's own edges, and places beside other tabs, are what they were.
        assert_eq!(outside(DropAt::Before(ids[1])), DropAt::Before(ids[1]));
        assert_eq!(outside(DropAt::After(ids[2])), DropAt::After(ids[2]));
        assert_eq!(outside(DropAt::Before(ids[3])), DropAt::Before(ids[3]));
        assert_eq!(tabs.with_split_partners(&[ids[2]]), [ids[1], ids[2]]);
        assert_eq!(
            tabs.with_split_partners(&[ids[3], ids[2], ids[1]]),
            [ids[3], ids[1], ids[2]]
        );
    }

    #[test]
    fn a_pair_cannot_be_dropped_on_itself() {
        let (mut tabs, ids) = window(4);
        tabs.pair(ids[1], ids[2]);
        assert!(!tabs.move_tabs(&[ids[1]], DropAt::After(ids[2])));
        assert!(!tabs.move_tabs(&[ids[2]], DropAt::Before(ids[1])));
        assert_eq!(order(&tabs), [ids[0], ids[1], ids[2], ids[3]]);
    }

    #[test]
    fn a_split_view_started_at_once_has_a_new_blank_tab_beside_the_page_and_in_front() {
        // What the toolbar's button, the tab's menu and the browser menu do: a blank tab is opened
        // after the page in front, and the two are paired, with nothing chosen between.
        let (mut tabs, ids) = window(3);
        tabs.activate(ids[1]);
        let blank = tabs.open_after(ids[1], NEW_TAB.into());
        tabs.pair(ids[1], blank);
        assert_eq!(tabs.split_pair(ids[1]), Some((ids[1], blank)));
        assert_eq!(order(&tabs), [ids[0], ids[1], blank, ids[2]]);
        assert_eq!(tabs.active().map(|tab| tab.id), Some(blank));
    }

    #[test]
    fn a_tab_opened_after_the_left_half_lands_after_the_pair() {
        let (mut tabs, ids) = window(3);
        tabs.pair(ids[0], ids[1]);
        let next = tabs.open_after(ids[0], NEW_TAB.into());
        assert_eq!(order(&tabs), [ids[0], ids[1], next, ids[2]]);
        let copy = tabs.duplicate(ids[0]).unwrap();
        assert_eq!(order(&tabs), [ids[0], ids[1], copy, next, ids[2]]);
        assert_eq!(tabs.split_pair(ids[0]), Some((ids[0], ids[1])));
    }

    #[test]
    fn grouping_one_half_groups_both() {
        let (mut tabs, ids) = window(4);
        tabs.pair(ids[1], ids[2]);
        tabs.group_tabs(&[ids[2]], "Read", crate::GroupColor::Red);
        assert_eq!(group_of(&tabs, ids[1]).as_deref(), Some("Read"));
        assert_eq!(group_of(&tabs, ids[2]).as_deref(), Some("Read"));
        tabs.ungroup_tabs(&[ids[1]]);
        assert_eq!(group_of(&tabs, ids[2]), None);
        assert_eq!(order(&tabs), [ids[0], ids[1], ids[2], ids[3]]);
    }

    #[test]
    fn closing_one_half_leaves_the_other_as_a_tab_of_its_own_in_front() {
        let (mut tabs, ids) = window(3);
        tabs.pair(ids[0], ids[1]);
        tabs.activate(ids[0]);
        assert!(tabs.close(ids[0]));
        assert_eq!(tabs.split_pair(ids[1]), None);
        assert_eq!(tabs.active().unwrap().id, ids[1]);
    }
}
