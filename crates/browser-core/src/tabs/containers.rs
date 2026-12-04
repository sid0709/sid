use super::{GroupColor, TabId, Tabs};

/// The containers a profile offers. A container keeps its tabs' cookies and storage apart
/// from the profile's own and from each other.
pub const CONTAINERS: [&str; 4] = ["Personal", "Work", "Banking", "Shopping"];

pub fn container_color(name: &str) -> GroupColor {
    match name {
        "Work" => GroupColor::Red,
        "Banking" => GroupColor::Green,
        "Shopping" => GroupColor::Yellow,
        _ => GroupColor::Blue,
    }
}

impl Tabs {
    /// Moves a tab into a container, or out of its container with None. Returns whether the
    /// tab changed. The engine must load the page again in the new container.
    pub fn set_container(&mut self, id: TabId, container: Option<String>) -> bool {
        let container = container.filter(|name| CONTAINERS.contains(&name.as_str()));
        let Some(tab) = self.pages.iter_mut().find(|tab| tab.id == id) else {
            return false;
        };
        if tab.container == container {
            return false;
        }
        tab.container = container;
        true
    }

    pub fn open_in_container(&mut self, address: String, container: &str) -> TabId {
        let id = self.open(address);
        self.set_container(id, Some(container.into()));
        id
    }
}
