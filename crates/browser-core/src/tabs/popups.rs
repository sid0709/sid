//! Tabs a page opens itself, with `window.open` or a link with a target: the engine makes the
//! page before its tab is in the strip, so that it keeps its opener, under an id handed out
//! ahead from here.

use super::{GroupColor, Navigation, Tab, TabId, Tabs};

impl Tabs {
    /// An id no tab of this window has had, for a tab the engine opens by itself. An id that
    /// is never used is skipped.
    pub fn reserve_id(&mut self) -> TabId {
        self.fresh_id()
    }

    /// Adds the tab of a popup its opener's page made, under an id from `reserve_id`: right
    /// after the opener, in the opener's container, as its page shares the opener's storage,
    /// and selected unless it opened in the background. False when the id is already a tab's
    /// or was not handed out here.
    pub fn adopt_popup(
        &mut self,
        id: TabId,
        opener: TabId,
        address: String,
        background: bool,
    ) -> bool {
        if id.0 >= self.next_id || self.pages.iter().any(|tab| tab.id == id) {
            return false;
        }
        let source = self.pages.iter().position(|tab| tab.id == opener);
        let (workspace, container) =
            source
                .map(|index| &self.pages[index])
                .map_or((self.workspace, None), |tab| {
                    let workspace = if tab.pinned {
                        self.workspace
                    } else {
                        tab.workspace
                    };
                    (workspace, tab.container.clone())
                });
        let tab = Tab {
            id,
            address,
            title: String::new(),
            navigation: Navigation::default(),
            inactive: false,
            workspace,
            pinned: false,
            muted: false,
            group: None,
            group_color: GroupColor::default(),
            last_viewed_day: None,
            container,
            audible: false,
            renderer_exit: None,
        };
        match source {
            Some(index) => {
                let at = self.after_split(index);
                self.pages.insert(at + 1, tab);
            }
            None => self.pages.push(tab),
        }
        if !background {
            self.selection.clear();
            self.anchor = Some(id);
            self.selected.insert(workspace, id);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::{NEW_TAB, Tabs};

    #[test]
    fn a_popup_opens_after_its_opener_in_its_container() {
        let mut tabs = Tabs::default();
        let opener = tabs.open("https://shop.example/".into());
        let last = tabs.open(NEW_TAB.into());
        tabs.set_container(opener, Some("Work".into()));
        tabs.activate(opener);
        let popup = tabs.reserve_id();
        assert!(tabs.adopt_popup(popup, opener, "https://pay.example/".into(), false));
        let order: Vec<_> = tabs.iter().map(|tab| tab.id).collect();
        assert_eq!(order, [opener, popup, last]);
        let added = tabs.active().unwrap();
        assert_eq!(added.id, popup);
        assert_eq!(added.address, "https://pay.example/");
        assert_eq!(added.container.as_deref(), Some("Work"));
    }

    #[test]
    fn a_background_popup_leaves_the_selection() {
        let mut tabs = Tabs::default();
        let opener = tabs.open("https://example.org/".into());
        let popup = tabs.reserve_id();
        assert!(tabs.adopt_popup(popup, opener, "https://example.com/".into(), true));
        assert_eq!(tabs.active().unwrap().id, opener);
        assert_eq!(tabs.iter().count(), 2);
    }

    #[test]
    fn an_id_is_taken_once_and_only_when_handed_out() {
        let mut tabs = Tabs::default();
        let opener = tabs.open("https://example.org/".into());
        let popup = tabs.reserve_id();
        let later = tabs.open("https://example.net/".into());
        assert_ne!(popup, later, "a reserved id is never given to another tab");
        assert!(tabs.adopt_popup(popup, opener, "https://a.example/".into(), false));
        assert!(!tabs.adopt_popup(popup, opener, "https://b.example/".into(), false));
        assert!(!tabs.adopt_popup(opener, later, "https://c.example/".into(), false));
        let mut other = Tabs::default();
        assert!(!other.adopt_popup(popup, opener, "https://d.example/".into(), false));
        assert_eq!(other.iter().count(), 0);
    }

    #[test]
    fn a_popup_whose_opener_closed_goes_last() {
        let mut tabs = Tabs::default();
        let opener = tabs.open("https://example.org/".into());
        let other = tabs.open("https://example.net/".into());
        let popup = tabs.reserve_id();
        tabs.close(opener);
        assert!(tabs.adopt_popup(popup, opener, "https://example.com/".into(), false));
        let order: Vec<_> = tabs.iter().map(|tab| tab.id).collect();
        assert_eq!(order, [other, popup]);
    }
}
