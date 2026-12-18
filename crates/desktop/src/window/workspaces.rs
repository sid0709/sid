//! The person's own workspaces in a window: asking before one is removed, removing it, and what a
//! window does when another window of the same profile removed one.

use gpui::{Context, PromptLevel, Window};

use super::BrowserWindow;
use crate::{
    chrome::workspace_mark::Mark,
    locale::{phrase, t},
};

impl BrowserWindow {
    /// Asks whether to remove the workspace at `index`, and removes it if the answer is yes. Any
    /// can be removed while there is another, Main too; the last one is never asked about.
    pub(crate) fn ask_remove_workspace(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.profile.can_remove_workspace(index) {
            return;
        }
        let names: Vec<String> = self.workspace_names().map(str::to_owned).collect();
        // The tabs go to the first workspace, or to the one after it when the first is removed.
        let (name, to) = (&names[index], &names[usize::from(index == 0)]);
        let title = phrase("Remove the workspace “{}”?", &[name]);
        let detail = phrase("Its tabs are not closed: they move to {}.", &[to]);
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&detail),
            &[t("Cancel"), t("Remove")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if matches!(answer.await, Ok(1)) {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.remove_workspace(index, window, cx)
                });
            }
        })
        .detach();
    }

    /// What marks the workspace at `index`: the icon the person chose for it, or the one its place
    /// gives it.
    pub(crate) fn workspace_mark(&self, index: usize) -> Mark {
        Mark::of(self.profile.workspace_icon(index), index)
    }

    /// Gives the workspace at `index` the icon the person chose, or with None the one its place
    /// gives it, and closes the choice.
    pub(crate) fn set_workspace_icon(
        &mut self,
        index: usize,
        icon: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.profile.set_workspace_icon(index, icon) {
            self.save_profile();
        }
        self.close_popup(window, cx);
    }

    /// Takes the workspace at `index` away: its tabs go to the first, or to the one after it when
    /// the first is removed, the workspaces after it move up, and the window shows the first if it
    /// was showing this one.
    pub(crate) fn remove_workspace(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.profile.can_remove_workspace(index) {
            return;
        }
        // The recently closed tabs are the profile's, shared by its windows, so they are moved
        // along with the tabs.
        self.change_tabs(|tabs| tabs.remove_workspace(index));
        self.profile.remove_workspace(index);
        self.save_profile();
        self.selection_changed(window, cx);
        cx.notify();
    }

    /// Brings the tabs in step with the workspaces the profile has now, after another window
    /// changed the list: if it took one away, the tabs of this window follow the ones after it up,
    /// as that window's did. `before` is the names this window knew them by, the first's included.
    /// Whatever else changed, no tab is left in a workspace that is gone.
    pub(super) fn follow_workspaces(&mut self, before: &[String]) {
        let now: Vec<String> = self.workspace_names().map(str::to_owned).collect();
        if let Some(index) = removed_workspace(before, &now) {
            self.tabs.remove_workspace(index);
            // A name being typed follows its workspace up, or goes with it.
            self.workspace_edit = self
                .workspace_edit
                .and_then(|edit| edit.after_removal(index));
        }
        self.tabs.fit_workspaces(self.profile.workspace_count());
    }
}

/// The place of the workspace that `before` had and `after` has not, when `after` is `before` less
/// that one and no more. Both are the names of the workspaces in their order, the first's
/// included, so that the first's removal is found too: the one after it is named in its place.
fn removed_workspace(before: &[String], after: &[String]) -> Option<usize> {
    if before.len() != after.len() + 1 {
        return None;
    }
    let at = before
        .iter()
        .zip(after)
        .position(|(old, new)| old != new)
        .unwrap_or(after.len());
    (before[at + 1..] == after[at..]).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::removed_workspace;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_workspace_that_is_gone_is_found_by_its_place() {
        let before = names(&["Main", "Work", "Play", "Read"]);
        assert_eq!(
            removed_workspace(&before, &names(&["Main", "Play", "Read"])),
            Some(1)
        );
        assert_eq!(
            removed_workspace(&before, &names(&["Main", "Work", "Read"])),
            Some(2)
        );
        assert_eq!(
            removed_workspace(&before, &names(&["Main", "Work", "Play"])),
            Some(3)
        );
    }

    #[test]
    fn the_first_workspace_is_found_when_the_one_after_it_is_named_in_its_place() {
        // Removing Main: the next is the first now, and has the name of it.
        let before = names(&["Main", "Work", "Play"]);
        assert_eq!(
            removed_workspace(&before, &names(&["Work", "Play"])),
            Some(0)
        );
        assert_eq!(
            removed_workspace(&names(&["Home", "Work"]), &names(&["Work"])),
            Some(0)
        );
    }

    #[test]
    fn a_change_that_is_not_one_removal_is_not_taken_for_one() {
        let before = names(&["Main", "Work", "Play"]);
        // Nothing changed, one was added, one was renamed, and one was removed while another was
        // renamed.
        assert_eq!(removed_workspace(&before, &before), None);
        assert_eq!(
            removed_workspace(&before, &names(&["Main", "Work", "Play", "Read"])),
            None
        );
        assert_eq!(
            removed_workspace(&before, &names(&["Main", "Work", "Games"])),
            None
        );
        assert_eq!(removed_workspace(&before, &names(&["Main", "Games"])), None);
        // Main given another name is a rename, not a removal.
        assert_eq!(
            removed_workspace(&before, &names(&["Home", "Work", "Play"])),
            None
        );
    }
}
