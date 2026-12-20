//! What the person made of the workspaces: their names, their icons, and taking one away.
//!
//! The first workspace is built in and is not in `workspaces`, which lists the ones after it. It
//! is Main until the person names it otherwise, which `main_name` keeps. It can be removed too,
//! when there is another: the one after it takes its place as the first, with its name in
//! `main_name`. The icon of every workspace, the first's included, is in `workspace_icons`, by its
//! place in the order: an icon that is empty, or that the list does not reach, is the workspace's
//! own default.

use super::Profile;

impl Profile {
    /// How many workspaces there are: the first and the ones after it.
    pub fn workspace_count(&self) -> usize {
        1 + self.workspaces.len()
    }

    /// Whether the workspace at `index` can be removed: any of them can while there is another to
    /// stay, the first included, and the last one cannot.
    pub fn can_remove_workspace(&self, index: usize) -> bool {
        self.workspace_count() > 1 && index < self.workspace_count()
    }

    /// The icon the person chose for the workspace at `index`, an emoji or the name of one of
    /// Sid's glyphs. None is the workspace's own default.
    pub fn workspace_icon(&self, index: usize) -> Option<&str> {
        self.workspace_icons
            .get(index)
            .map(String::as_str)
            .filter(|icon| !icon.is_empty())
    }

    /// Gives the workspace at `index` an icon, or with None its default again. Whether that
    /// changed anything.
    pub fn set_workspace_icon(&mut self, index: usize, icon: Option<&str>) -> bool {
        let icon = icon.map(str::trim).filter(|icon| !icon.is_empty());
        if index >= self.workspace_count() || self.workspace_icon(index) == icon {
            return false;
        }
        if self.workspace_icons.len() <= index {
            self.workspace_icons.resize(index + 1, String::new());
        }
        self.workspace_icons[index] = icon.unwrap_or_default().to_owned();
        // The list ends at the last icon that is set, so a profile with none keeps no list.
        while self.workspace_icons.last().is_some_and(String::is_empty) {
            self.workspace_icons.pop();
        }
        true
    }

    /// Names the workspace at `index`. A name is what is left of `name` between its spaces. The
    /// workspaces after Main cannot be left without one, so an empty name changes nothing there;
    /// Main's own is empty to say it keeps the name it is born with. Whether that changed
    /// anything.
    pub fn rename_workspace(&mut self, index: usize, name: &str) -> bool {
        let name = name.trim();
        match index {
            0 if self.main_name != name => {
                self.main_name = name.to_owned();
                true
            }
            0 => false,
            _ => match self.workspaces.get_mut(index - 1) {
                Some(current) if !name.is_empty() && current != name => {
                    *current = name.to_owned();
                    true
                }
                _ => false,
            },
        }
    }

    /// Takes the workspace at `index` away, with its icon, and moves the icons of the ones after
    /// it up. When it is the first, the one after it is the first now, and its name is Main's.
    /// Whether a workspace was removed: not the last one, and not one that is not there.
    pub fn remove_workspace(&mut self, index: usize) -> bool {
        if !self.can_remove_workspace(index) {
            return false;
        }
        if index == 0 {
            self.main_name = self.workspaces.remove(0);
        } else {
            self.workspaces.remove(index - 1);
        }
        if index < self.workspace_icons.len() {
            self.workspace_icons.remove(index);
        }
        while self.workspace_icons.last().is_some_and(String::is_empty) {
            self.workspace_icons.pop();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_workspaces(names: &[&str]) -> Profile {
        Profile {
            workspaces: names.iter().map(|name| (*name).to_owned()).collect(),
            ..Profile::default()
        }
    }

    #[test]
    fn a_workspace_has_no_icon_until_the_person_chooses_one() {
        let mut profile = with_workspaces(&["Work", "Play"]);
        assert_eq!(profile.workspace_count(), 3);
        assert_eq!(profile.workspace_icon(1), None);
        assert!(profile.set_workspace_icon(2, Some("🎮")));
        assert_eq!(profile.workspace_icon(2), Some("🎮"));
        assert_eq!(
            profile.workspace_icon(1),
            None,
            "the ones before it keep theirs"
        );
        // The same icon again changes nothing, and neither does one for a workspace that is not
        // there.
        assert!(!profile.set_workspace_icon(2, Some("🎮")));
        assert!(!profile.set_workspace_icon(3, Some("🎮")));
        // Going back to the default leaves no list behind.
        assert!(profile.set_workspace_icon(2, None));
        assert!(profile.workspace_icons.is_empty());
    }

    #[test]
    fn main_can_have_an_icon_and_a_name_of_its_own() {
        let mut profile = with_workspaces(&["Work"]);
        assert!(profile.set_workspace_icon(0, Some("🏠")));
        assert_eq!(profile.workspace_icon(0), Some("🏠"));
        assert!(profile.rename_workspace(0, "  Home "));
        assert_eq!(profile.main_name, "Home", "trimmed");
        assert!(!profile.rename_workspace(0, "Home"));
        // An empty name is Main's way of keeping the name it is born with.
        assert!(profile.rename_workspace(0, ""));
        assert!(profile.main_name.is_empty());
    }

    #[test]
    fn the_other_workspaces_are_renamed_but_never_left_without_a_name() {
        let mut profile = with_workspaces(&["Work", "Play"]);
        assert!(profile.rename_workspace(2, "Games"));
        assert_eq!(profile.workspaces, ["Work", "Games"]);
        assert!(
            !profile.rename_workspace(1, "   "),
            "an empty name changes nothing"
        );
        assert!(!profile.rename_workspace(1, "Work"));
        assert!(!profile.rename_workspace(3, "Nowhere"));
        assert_eq!(profile.workspaces, ["Work", "Games"]);
    }

    #[test]
    fn removing_a_workspace_takes_its_icon_and_moves_the_later_icons_up() {
        let mut profile = with_workspaces(&["Work", "Play", "Read"]);
        for (index, icon) in [(0, "🏠"), (1, "💼"), (2, "🎮"), (3, "📚")] {
            assert!(profile.set_workspace_icon(index, Some(icon)));
        }
        assert!(profile.remove_workspace(2));
        assert_eq!(profile.workspaces, ["Work", "Read"]);
        assert_eq!(
            profile.workspace_icons,
            ["🏠", "💼", "📚"],
            "the icons follow their workspaces"
        );
        // A workspace after the last icon has none to take.
        let mut profile = with_workspaces(&["Work", "Play"]);
        assert!(profile.set_workspace_icon(1, Some("💼")));
        assert!(profile.remove_workspace(2));
        assert_eq!(profile.workspace_icons, ["", "💼"]);
        assert!(profile.remove_workspace(1));
        assert!(profile.workspace_icons.is_empty());
    }

    #[test]
    fn a_workspace_that_is_not_there_cannot_be_removed_and_neither_can_the_last_one() {
        let mut profile = with_workspaces(&["Work"]);
        assert!(!profile.can_remove_workspace(2));
        assert!(!profile.remove_workspace(2));
        assert_eq!(profile.workspaces, ["Work"]);
        // Only the built-in first is there: nothing would be left.
        let mut profile = Profile::default();
        assert!(!profile.can_remove_workspace(0));
        assert!(!profile.remove_workspace(0));
        assert_eq!(profile.workspace_count(), 1);
    }

    #[test]
    fn the_first_workspace_can_be_removed_when_there_is_another_and_the_next_takes_its_place() {
        let mut profile = with_workspaces(&["Work", "Play"]);
        assert!(profile.rename_workspace(0, "Home"));
        for (index, icon) in [(0, "🏠"), (1, "💼"), (2, "🎮")] {
            assert!(profile.set_workspace_icon(index, Some(icon)));
        }
        assert!(profile.can_remove_workspace(0));
        assert!(profile.remove_workspace(0));
        assert_eq!(
            profile.main_name, "Work",
            "the first has the name of the one that took its place, not the name it had"
        );
        assert_eq!(profile.workspaces, ["Play"]);
        assert_eq!(
            profile.workspace_icons,
            ["💼", "🎮"],
            "the icons follow their workspaces"
        );
        // Again, down to the last, which stays.
        assert!(profile.remove_workspace(0));
        assert_eq!(profile.main_name, "Play");
        assert!(profile.workspaces.is_empty());
        assert_eq!(profile.workspace_icons, ["🎮"]);
        assert!(!profile.remove_workspace(0));
        assert_eq!(profile.workspace_count(), 1);
    }

    #[test]
    fn a_first_workspace_that_took_the_place_can_be_given_its_own_name_again() {
        let mut profile = with_workspaces(&["Work"]);
        assert!(profile.remove_workspace(0));
        assert_eq!(profile.main_name, "Work");
        // An empty name is the first's way of keeping the name it is born with.
        assert!(profile.rename_workspace(0, ""));
        assert!(profile.main_name.is_empty());
    }

    #[test]
    fn a_window_commits_the_icon_and_the_name_it_changed_and_keeps_another_windows_workspaces() {
        let previous = with_workspaces(&["Work"]);
        let mut edited = previous.clone();
        edited.set_workspace_icon(1, Some("💼"));
        edited.rename_workspace(0, "Home");
        // Another window added a workspace in the meantime.
        let mut stored = previous.clone();
        stored.workspaces.push("Play".into());
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.workspace_icon(1), Some("💼"));
        assert_eq!(stored.main_name, "Home");
        assert_eq!(stored.workspaces, ["Work", "Play"]);
    }

    #[test]
    fn a_profile_saved_before_the_icons_reads_with_none() {
        let profile: Profile = serde_json::from_str(r#"{"workspaces":["Work"]}"#).unwrap();
        assert!(profile.workspace_icons.is_empty() && profile.main_name.is_empty());
        // And a profile without any does not write them.
        let written = serde_json::to_string(&profile).unwrap();
        assert!(!written.contains("workspace_icons") && !written.contains("main_name"));
    }
}
