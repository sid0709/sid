//! Taking a workspace away.

use std::cmp::Ordering;

use super::{ClosedEntry, Tabs};

impl Tabs {
    /// Takes the workspace at `removed` away. Its tabs go to the first workspace, and each
    /// workspace after it moves up one place, in the tabs, in the tab shown in each, in the groups
    /// that are folded and in the recently closed. A window that showed the removed workspace
    /// shows the first. When the first is the one removed, its tabs go to the one after it, which
    /// is the first now: the places move up the same way, so that is the one place they all go to.
    /// That a workspace is left to take its place is for whoever asks (`Profile::remove_workspace`).
    pub fn remove_workspace(&mut self, removed: usize) {
        let after = |workspace: usize| match workspace.cmp(&removed) {
            Ordering::Less => workspace,
            Ordering::Equal => 0,
            Ordering::Greater => workspace - 1,
        };
        for tab in &mut self.pages {
            tab.workspace = after(tab.workspace);
        }
        for entry in &mut self.closed {
            match entry {
                ClosedEntry::Tab(tab) => tab.workspace = after(tab.workspace),
                ClosedEntry::Group { tabs, .. } => {
                    for tab in tabs {
                        tab.workspace = after(tab.workspace);
                    }
                }
            }
        }
        // The tab each workspace shows. The removed workspace's goes into the first, which keeps
        // showing its own.
        for (workspace, id) in std::mem::take(&mut self.selected) {
            if workspace != removed {
                self.selected.insert(after(workspace), id);
            }
        }
        // The groups that are folded: the removed workspace's join the first's.
        let mut folded: Vec<(usize, String)> = Vec::new();
        for (workspace, name) in std::mem::take(&mut self.collapsed_groups) {
            let entry = (after(workspace), name);
            if !folded.contains(&entry) {
                folded.push(entry);
            }
        }
        self.collapsed_groups = folded;
        if self.workspace == removed {
            self.workspace = 0;
            // The tabs that were picked were in the workspace that is gone.
            self.clear_selection();
        } else {
            self.workspace = after(self.workspace);
        }
        self.ensure_active();
    }
}

#[cfg(test)]
mod tests {
    use crate::{TabId, Tabs};

    use super::ClosedEntry;

    /// Tabs in four workspaces, one each, and the ids in order of the workspaces.
    fn four_workspaces() -> (Tabs, Vec<TabId>) {
        let mut tabs = Tabs::default();
        let ids = (0..4)
            .map(|workspace| {
                tabs.switch_workspace(workspace);
                tabs.active().expect("a workspace shows a tab").id
            })
            .collect();
        (tabs, ids)
    }

    fn workspace_of(tabs: &Tabs, id: TabId) -> usize {
        tabs.iter().find(|tab| tab.id == id).unwrap().workspace
    }

    #[test]
    fn its_tabs_go_to_the_first_workspace_and_the_later_ones_move_up() {
        let (mut tabs, ids) = four_workspaces();
        tabs.remove_workspace(2);
        let places: Vec<_> = ids.iter().map(|id| workspace_of(&tabs, *id)).collect();
        assert_eq!(places, [0, 1, 0, 2]);
    }

    #[test]
    fn a_window_in_the_removed_workspace_shows_the_first_and_others_stay_where_they_are() {
        let (mut tabs, ids) = four_workspaces();
        tabs.switch_workspace(2);
        tabs.remove_workspace(2);
        assert_eq!(tabs.workspace(), 0);
        assert_eq!(
            tabs.active().unwrap().id,
            ids[0],
            "the first shows its own tab"
        );

        // On a later workspace the window stays on it, which is one place earlier now.
        let (mut tabs, ids) = four_workspaces();
        tabs.switch_workspace(3);
        tabs.remove_workspace(2);
        assert_eq!(tabs.workspace(), 2);
        assert_eq!(tabs.active().unwrap().id, ids[3]);

        // On an earlier one it does not move at all.
        let (mut tabs, ids) = four_workspaces();
        tabs.switch_workspace(1);
        tabs.remove_workspace(2);
        assert_eq!(tabs.workspace(), 1);
        assert_eq!(tabs.active().unwrap().id, ids[1]);
    }

    #[test]
    fn each_workspace_keeps_the_tab_it_showed() {
        let (mut tabs, ids) = four_workspaces();
        tabs.remove_workspace(1);
        for (workspace, id) in [(0, ids[0]), (1, ids[2]), (2, ids[3])] {
            tabs.switch_workspace(workspace);
            assert_eq!(tabs.active().unwrap().id, id, "workspace {workspace}");
        }
        // The removed workspace's tab is in the first one now, with the first's own.
        tabs.switch_workspace(0);
        let shown: Vec<_> = tabs.visible().map(|tab| tab.id).collect();
        assert_eq!(shown, [ids[0], ids[1]]);
    }

    #[test]
    fn the_first_workspace_can_be_removed_and_its_tabs_join_the_one_that_takes_its_place() {
        let (mut tabs, ids) = four_workspaces();
        tabs.remove_workspace(0);
        let places: Vec<_> = ids.iter().map(|id| workspace_of(&tabs, *id)).collect();
        // The first's tab is with the second's, which is the first now, and the rest moved up.
        assert_eq!(places, [0, 0, 1, 2]);
    }

    #[test]
    fn a_window_in_the_first_workspace_shows_the_one_that_took_its_place() {
        let (mut tabs, ids) = four_workspaces();
        tabs.switch_workspace(0);
        tabs.remove_workspace(0);
        assert_eq!(tabs.workspace(), 0);
        assert_eq!(
            tabs.active().unwrap().id,
            ids[1],
            "it shows the tab the second one showed"
        );
        let shown: Vec<_> = tabs.visible().map(|tab| tab.id).collect();
        assert_eq!(shown, [ids[0], ids[1]], "with the tab of the one removed");

        // A window on a later one stays on it, which is one place earlier now.
        let (mut tabs, ids) = four_workspaces();
        tabs.switch_workspace(2);
        tabs.remove_workspace(0);
        assert_eq!(tabs.workspace(), 1);
        assert_eq!(tabs.active().unwrap().id, ids[2]);
    }

    #[test]
    fn folded_groups_follow_their_workspaces_and_the_removed_ones_join_the_first() {
        let (mut tabs, _) = four_workspaces();
        for workspace in [0, 2, 3] {
            tabs.switch_workspace(workspace);
            tabs.toggle_group("Reading");
        }
        tabs.switch_workspace(3);
        tabs.toggle_group("Later");
        tabs.remove_workspace(2);
        let folded = |tabs: &mut Tabs, workspace: usize, group: &str| {
            tabs.switch_workspace(workspace);
            tabs.group_collapsed(group)
        };
        // The first keeps its own fold, and the removed one's is the same group by name.
        assert!(folded(&mut tabs, 0, "Reading"));
        assert!(!folded(&mut tabs, 1, "Reading"));
        // The one after moved up.
        assert!(folded(&mut tabs, 2, "Reading"));
        assert!(folded(&mut tabs, 2, "Later"));
        assert!(!folded(&mut tabs, 0, "Later"));
    }

    #[test]
    fn recently_closed_tabs_reopen_in_the_workspace_they_are_in_now() {
        let (mut tabs, _) = four_workspaces();
        tabs.switch_workspace(3);
        let closing = tabs.open("https://example.org/".into());
        tabs.close(closing);
        tabs.switch_workspace(2);
        let removed = tabs.open("https://example.com/".into());
        tabs.close(removed);
        tabs.remove_workspace(2);
        let places: Vec<_> = tabs
            .recently_closed()
            .iter()
            .filter_map(|entry| match entry {
                ClosedEntry::Tab(tab) => Some(tab.workspace),
                ClosedEntry::Group { .. } => None,
            })
            .collect();
        // The one from workspace 3 is in 2 now, and the one from the removed workspace in 0.
        assert_eq!(places, [2, 0]);
    }

    #[test]
    fn the_tabs_that_were_picked_in_the_removed_workspace_are_not_picked_any_more() {
        let (mut tabs, _) = four_workspaces();
        tabs.switch_workspace(2);
        let first = tabs.open("https://example.org/".into());
        let second = tabs.open("https://example.com/".into());
        tabs.select_only(first);
        tabs.toggle_selection(second);
        assert_eq!(tabs.selection().len(), 2);
        tabs.remove_workspace(2);
        assert!(tabs.selection().is_empty());
    }
}
