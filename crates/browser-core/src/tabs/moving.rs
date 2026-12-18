//! Moving tabs inside the strip: one tab, or the picked ones together, to the place they were
//! dropped on, and taking tabs in from another window.

use std::collections::HashMap;

use super::{Tab, TabId, Tabs};

/// Where dragged tabs land, told by a tab that stays: right before it or right after it, in the
/// order the strip shows. A tab the drag does not carry is always the one to name, so the place
/// does not change with how many tabs are carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropAt {
    Before(TabId),
    After(TabId),
}

impl DropAt {
    /// The tab that stays, which the place is told by.
    pub fn tab(self) -> TabId {
        match self {
            Self::Before(id) | Self::After(id) => id,
        }
    }
}

/// A drop of tabs, worked out: the strip as it is, the tabs that move and those that stay, the
/// place in the tabs that stay where the tabs would go if nothing kept the pinned ones in front,
/// and how many of those that stay are pinned.
struct Placement {
    order: Vec<TabId>,
    moving: Vec<TabId>,
    rest: Vec<TabId>,
    index: usize,
    rest_pinned: usize,
}

impl Tabs {
    /// The tabs of the window in the order the strip shows them: the pinned tabs first, then the
    /// others, each in tab order. Those of other workspaces are not in it.
    pub fn strip_order(&self) -> Vec<TabId> {
        let mut ordered: Vec<&Tab> = self.visible().collect();
        ordered.sort_by_key(|tab| !tab.pinned);
        ordered.into_iter().map(|tab| tab.id).collect()
    }

    /// Moves the tabs, in the order they have, to the place told by a tab that stays. Pinned
    /// tabs stay among the pinned and the others out of them, whatever the place says: a picked
    /// pinned tab lands at the nearest place of the pinned area, a picked other one at the
    /// nearest place of the rest. Tabs that land between two tabs of one group join it, and
    /// tabs that land anywhere else leave their group. Returns false, with nothing changed, when
    /// the tabs end where they were or the place is not a tab that stays.
    pub fn move_tabs(&mut self, ids: &[TabId], at: DropAt) -> bool {
        let Some(Placement {
            order,
            moving,
            rest,
            index,
            rest_pinned,
        }) = self.drop_of(ids, at)
        else {
            return false;
        };
        let pinned = |id: &TabId| self.pages.iter().any(|tab| tab.id == *id && tab.pinned);
        let (moving_pinned, moving_other): (Vec<TabId>, Vec<TabId>) =
            moving.iter().copied().partition(&pinned);
        let (into_pinned, into_other) = (index.min(rest_pinned), index.max(rest_pinned));
        let mut next = Vec::with_capacity(order.len());
        next.extend_from_slice(&rest[..into_pinned]);
        next.extend_from_slice(&moving_pinned);
        next.extend_from_slice(&rest[into_pinned..into_other]);
        let first_other = next.len();
        next.extend_from_slice(&moving_other);
        next.extend_from_slice(&rest[into_other..]);
        if next == order {
            return false;
        }

        // The tabs that are not pinned join the group their two neighbours share, if they do.
        let group_at = |position: Option<usize>| {
            position
                .and_then(|position| next.get(position))
                .and_then(|id| self.pages.iter().find(|tab| tab.id == *id && !tab.pinned))
                .and_then(|tab| tab.group.clone().map(|group| (group, tab.group_color)))
        };
        let joined = if moving_other.is_empty() {
            None
        } else {
            let before = group_at(first_other.checked_sub(1));
            let after = group_at(Some(first_other + moving_other.len()));
            before.filter(|(group, _)| after.as_ref().is_some_and(|(other, _)| other == group))
        };

        // The visible tabs fill the places the visible tabs had, so that tabs of other
        // workspaces keep theirs.
        let slots: Vec<usize> = self
            .pages
            .iter()
            .enumerate()
            .filter(|(_, tab)| tab.pinned || tab.workspace == self.workspace)
            .map(|(index, _)| index)
            .collect();
        let mut tabs: HashMap<TabId, Tab> = slots
            .iter()
            .map(|slot| (self.pages[*slot].id, self.pages[*slot].clone()))
            .collect();
        for (slot, id) in slots.iter().zip(&next) {
            if let Some(tab) = tabs.remove(id) {
                self.pages[*slot] = tab;
            }
        }
        for tab in self
            .pages
            .iter_mut()
            .filter(|tab| moving_other.contains(&tab.id))
        {
            match &joined {
                Some((group, color)) => {
                    tab.group = Some(group.clone());
                    tab.group_color = *color;
                }
                None => tab.group = None,
            }
        }
        true
    }

    /// Where `move_tabs` would really put the tabs: the place told by a tab that stays, once the
    /// pinned tabs are kept in front. A place among the pinned tabs, for tabs that are not
    /// pinned, is the first place after them, and the other way round. For a strip to show where a
    /// drop lands. None when there is nowhere to put them.
    pub fn landing(&self, ids: &[TabId], at: DropAt) -> Option<DropAt> {
        let drop = self.drop_of(ids, at)?;
        let others = drop
            .moving
            .iter()
            .any(|id| !self.pages.iter().any(|tab| tab.id == *id && tab.pinned));
        let index = if others {
            drop.index.max(drop.rest_pinned)
        } else {
            drop.index.min(drop.rest_pinned)
        };
        match drop.rest.get(index) {
            Some(tab) => Some(DropAt::Before(*tab)),
            None => drop.rest.last().map(|tab| DropAt::After(*tab)),
        }
    }

    /// What a drop of these tabs at this place is made of, or None when it is no drop: no tab to
    /// carry, or a place that is not a tab that stays. A split view is carried whole, and a
    /// place between its two halves is the place before it or after it, as the drop leans.
    fn drop_of(&self, ids: &[TabId], at: DropAt) -> Option<Placement> {
        let ids = self.with_split_partners(ids);
        let order = self.strip_order();
        let moving: Vec<TabId> = order
            .iter()
            .copied()
            .filter(|id| ids.contains(id))
            .collect();
        let rest: Vec<TabId> = order
            .iter()
            .copied()
            .filter(|id| !moving.contains(id))
            .collect();
        if moving.is_empty() {
            return None;
        }
        let place = rest.iter().position(|id| *id == at.tab())?;
        let mut index = place + usize::from(matches!(at, DropAt::After(_)));
        if index > 0
            && index < rest.len()
            && self.split_partner(rest[index - 1]) == Some(rest[index])
        {
            if matches!(at, DropAt::Before(_)) {
                index -= 1;
            } else {
                index += 1;
            }
        }
        let rest_pinned = rest
            .iter()
            .filter(|id| self.pages.iter().any(|tab| tab.id == **id && tab.pinned))
            .count();
        Some(Placement {
            order,
            moving,
            rest,
            index,
            rest_pinned,
        })
    }

    /// Adds tabs moved from another window, in the order given, and shows the one at place
    /// `active` (the first, if there is none). They keep what the tab had, as `receive` does.
    /// With a place they land there, as `move_tabs` puts them; without one, last. Several of
    /// them are picked together. Returns their ids here, in the order given.
    pub fn receive_all(
        &mut self,
        tabs: &[Tab],
        at: Option<DropAt>,
        active: Option<usize>,
    ) -> Vec<TabId> {
        let ids: Vec<TabId> = tabs.iter().map(|tab| self.receive(tab)).collect();
        if let Some(at) = at {
            self.move_tabs(&ids, at);
        }
        self.selection = ids.clone();
        self.anchor = None;
        if let Some(shown) = active.and_then(|place| ids.get(place)).or(ids.first()) {
            self.selected.insert(self.workspace, *shown);
            self.anchor = Some(*shown);
        }
        self.tidy_selection();
        ids
    }
}
