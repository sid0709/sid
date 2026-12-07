//! Picking several tabs and dragging them: the model behind ⌘, ⇧ and ⇧⌘ click and the drop of a
//! drag, as Chrome has them.

use super::{DropAt, EngineEvent, GroupColor, NEW_TAB, Tab, TabId, Tabs};

mod edges;
mod moving;
mod picking;

/// A window with `count` tabs in one workspace, the last one in front.
fn window(count: usize) -> (Tabs, Vec<TabId>) {
    let mut tabs = Tabs::default();
    let ids = (0..count)
        .map(|index| tabs.open(format!("https://example.com/{index}")))
        .collect();
    (tabs, ids)
}

/// The ids of the tabs in tab order, hidden ones included.
fn order(tabs: &Tabs) -> Vec<TabId> {
    tabs.iter().map(|tab| tab.id).collect()
}

fn shown(tabs: &Tabs) -> TabId {
    tabs.active().expect("a tab is in front").id
}

fn group_of(tabs: &Tabs, id: TabId) -> Option<String> {
    tabs.iter().find(|tab| tab.id == id)?.group.clone()
}
