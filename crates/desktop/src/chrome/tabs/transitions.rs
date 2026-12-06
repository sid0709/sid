use std::{collections::HashMap, time::Instant};

use browser_core::{Tab, TabId, Tabs};

use crate::chrome::motion::Reveal;

const SECONDS: f32 = 0.22;

pub(super) struct VisualTab {
    pub tab: Tab,
    pub selected: bool,
    pub closing: bool,
    pub extent: f32,
    reveal: Reveal,
}

#[derive(Default)]
pub(crate) struct TabTransitions {
    workspace: Option<usize>,
    slots: Vec<VisualTab>,
}

impl TabTransitions {
    pub(crate) fn sync(&mut self, tabs: &Tabs) -> bool {
        let now = Instant::now();
        let active = tabs.active().map(|tab| tab.id);
        let workspace = tabs.workspace();
        let reset = self.workspace.replace(workspace) != Some(workspace);
        let pages: Vec<_> = tabs.visible().collect();
        if reset {
            self.slots = pages.iter().map(|tab| VisualTab::new(tab, true)).collect();
        } else if !self.same_order(&pages) {
            self.reconcile(&pages, now);
        }

        let mut moving = false;
        let mut live = pages.into_iter();
        self.slots.retain_mut(|slot| {
            if !slot.closing
                && let Some(tab) = live.next()
            {
                slot.tab.clone_from(tab);
                slot.selected = Some(tab.id) == active;
            }
            let (extent, animating) = slot.reveal.sample(now, SECONDS);
            slot.extent = extent;
            moving |= animating;
            !slot.closing || animating
        });
        moving
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &VisualTab> {
        self.slots.iter()
    }

    fn same_order(&self, pages: &[&Tab]) -> bool {
        self.slots
            .iter()
            .filter(|slot| !slot.closing)
            .map(|slot| slot.tab.id)
            .eq(pages.iter().map(|tab| tab.id))
    }

    fn reconcile(&mut self, pages: &[&Tab], now: Instant) {
        let indices: HashMap<_, _> = pages
            .iter()
            .enumerate()
            .map(|(i, tab)| (tab.id, i))
            .collect();
        let mut existing = HashMap::<TabId, VisualTab>::new();
        let mut leaving = HashMap::<usize, Vec<VisualTab>>::new();
        let mut next = pages.len();
        for mut slot in self.slots.drain(..).rev() {
            if let Some(&index) = indices.get(&slot.tab.id) {
                next = index;
                slot.closing = false;
                slot.reveal.set(true, now, SECONDS);
                existing.insert(slot.tab.id, slot);
            } else {
                slot.closing = true;
                slot.reveal.set(false, now, SECONDS);
                leaving.entry(next).or_default().push(slot);
            }
        }
        for (index, tab) in pages.iter().enumerate() {
            if let Some(slots) = leaving.remove(&index) {
                self.slots.extend(slots.into_iter().rev());
            }
            self.slots.push(existing.remove(&tab.id).unwrap_or_else(|| {
                let mut slot = VisualTab::new(tab, false);
                slot.reveal.set(true, now, SECONDS);
                slot
            }));
        }
        if let Some(slots) = leaving.remove(&pages.len()) {
            self.slots.extend(slots.into_iter().rev());
        }
    }
}

impl VisualTab {
    fn new(tab: &Tab, visible: bool) -> Self {
        Self {
            tab: tab.clone(),
            selected: false,
            closing: false,
            extent: if visible { 1. } else { 0. },
            reveal: Reveal::at(visible),
        }
    }
}

#[cfg(test)]
mod tests {
    use browser_core::{DropAt, Tabs};

    use super::TabTransitions;

    /// A drag moves several tabs at once, from places that are not next to each other. The strip
    /// takes the tabs to their new places, and none is left behind as one that is closing.
    #[test]
    fn tabs_moved_together_take_their_new_places_and_leave_no_ghost() {
        let mut tabs = Tabs::default();
        let ids: Vec<_> = (0..6)
            .map(|index| tabs.open(format!("https://example.com/{index}")))
            .collect();
        let mut transitions = TabTransitions::default();
        transitions.sync(&tabs);

        assert!(tabs.move_tabs(&[ids[1], ids[3], ids[4]], DropAt::After(ids[5])));
        transitions.sync(&tabs);
        let drawn: Vec<_> = transitions.iter().map(|slot| slot.tab.id).collect();
        assert_eq!(drawn, [ids[0], ids[2], ids[5], ids[1], ids[3], ids[4]]);
        assert!(transitions.iter().all(|slot| !slot.closing));

        // Pinning moves nothing in the Vec but the strip has the pinned tab first.
        assert!(tabs.move_tabs(&[ids[5]], DropAt::Before(ids[0])));
        transitions.sync(&tabs);
        let drawn: Vec<_> = transitions.iter().map(|slot| slot.tab.id).collect();
        assert_eq!(drawn, [ids[5], ids[0], ids[2], ids[1], ids[3], ids[4]]);
    }
}
