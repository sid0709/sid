//! What the person made of the workspaces: their names, their icons, and taking one away.
//!
//! The first workspace, Main, is built in and is not in `workspaces`, which lists the ones after
//! it. Its name, if the person gave it one, is `main_name`. The icon of every workspace, Main's
//! included, is in `workspace_icons`, by its place in the order: an icon that is empty, or that
//! the list does not reach, is the workspace's own default.

use super::Profile;

impl Profile {
    /// How many workspaces there are: Main and the ones after it.
    pub fn workspace_count(&self) -> usize {
        1 + self.workspaces.len()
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
    /// it up. Main cannot be removed. Whether a workspace was.
    pub fn remove_workspace(&mut self, index: usize) -> bool {
        if index == 0 || index > self.workspaces.len() {
            return false;
        }
        self.workspaces.remove(index - 1);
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
    fn main_and_workspaces_that_are_not_there_cannot_be_removed() {
        let mut profile = with_workspaces(&["Work"]);
        assert!(!profile.remove_workspace(0));
        assert!(!profile.remove_workspace(2));
        assert_eq!(profile.workspaces, ["Work"]);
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
