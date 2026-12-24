//! A workspace's name, edited where it is drawn. Pressing the name of the workspace in front, at
//! the foot of the sidebar or over the tabs, or the pencil of a row of the list of workspaces,
//! turns the name into a field in its place, with the name selected. Return and a press anywhere
//! else keep what was typed; Escape lets it go. The field is the popups' own, so a name is edited
//! in one place at a time.

use gpui::{Context, Focusable as _, Window};

use super::BrowserWindow;
use crate::locale::t;

/// Where a name is being edited: the field stands in the place of the name there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NamePlace {
    /// The pill of the workspace in front, at the foot of the sidebar.
    Foot,
    /// The row of the workspace in front, over the tabs of the sidebar.
    Header,
    /// The chip of the workspace in front, among the tabs over the page.
    Strip,
    /// A row of the list of workspaces.
    Manager,
}

/// The name that is being edited: its workspace's place in the list, and where it is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NameEdit {
    pub(crate) index: usize,
    pub(crate) place: NamePlace,
}

impl NameEdit {
    /// What is being edited once the workspace at `removed` is gone: the ones after it have moved
    /// up one place, and if it was that one there is nothing left to edit.
    pub(super) fn after_removal(self, removed: usize) -> Option<Self> {
        match self.index.cmp(&removed) {
            std::cmp::Ordering::Less => Some(self),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(Self {
                index: self.index - 1,
                ..self
            }),
        }
    }
}

impl BrowserWindow {
    /// Turns the name of the workspace at `index` into a field at `place`, with the name selected,
    /// so that typing replaces it.
    pub(crate) fn begin_workspace_rename(
        &mut self,
        index: usize,
        place: NamePlace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self.workspace_names().nth(index).map(str::to_owned) else {
            return;
        };
        // A name typed somewhere else is kept first, as a press outside its field would keep it.
        self.settle_workspace_name(true, cx);
        // The list of workspaces stays open under a name typed in it; any other panel goes.
        if place != NamePlace::Manager {
            self.dismiss_popup();
        }
        self.workspace_edit = Some(NameEdit { index, place });
        self.engine.focus(false);
        self.popup_input.update(cx, |input, cx| {
            input.set_placeholder(t("Workspace name"), cx);
            input.set_text(name, cx);
            input.follow_caret(true, cx);
            input.select_entire_address(window, cx);
        });
        window.focus(&self.popup_input.read(cx).focus_handle(cx));
        cx.notify();
    }

    /// Ends the editing of a name: with `keep`, what was typed becomes the workspace's name (an
    /// empty one changes nothing, but for Main's, which it gives back its own); without it the name
    /// stays as it was. It leaves the keys where they are. The edit that ended, if there was one.
    pub(crate) fn settle_workspace_name(
        &mut self,
        keep: bool,
        cx: &mut Context<Self>,
    ) -> Option<NameEdit> {
        let edit = self.workspace_edit.take()?;
        let typed = self.popup_input.read(cx).text().trim().to_owned();
        self.popup_input
            .update(cx, |input, cx| input.follow_caret(false, cx));
        if keep && self.profile.rename_workspace(edit.index, &typed) {
            self.save_profile();
        }
        cx.notify();
        Some(edit)
    }

    /// Ends the editing of a name, as [`Self::settle_workspace_name`] does, and gives the keys back
    /// if the field still has them: to the page, or, for a name typed in the list of workspaces,
    /// which stays open, to the list.
    pub(crate) fn finish_workspace_rename(
        &mut self,
        keep: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = self.settle_workspace_name(keep, cx) else {
            return;
        };
        if !self
            .popup_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            return;
        }
        if edit.place == NamePlace::Manager && self.popup.is_some() {
            self.engine.focus(false);
            window.focus(&self.page_focus);
        } else {
            self.focus_page(window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NameEdit, NamePlace};

    fn edit(index: usize) -> NameEdit {
        NameEdit {
            index,
            place: NamePlace::Foot,
        }
    }

    #[test]
    fn a_workspace_removed_before_the_one_edited_moves_it_up() {
        assert_eq!(edit(3).after_removal(1), Some(edit(2)));
        assert_eq!(edit(2).after_removal(1), Some(edit(1)));
    }

    #[test]
    fn a_workspace_removed_after_the_one_edited_leaves_it_alone() {
        assert_eq!(edit(1).after_removal(2), Some(edit(1)));
        assert_eq!(edit(0).after_removal(3), Some(edit(0)));
    }

    #[test]
    fn the_workspace_that_is_removed_is_not_edited_any_more() {
        assert_eq!(edit(2).after_removal(2), None);
    }

    #[test]
    fn the_place_stays_where_it_was_typed() {
        let edit = NameEdit {
            index: 2,
            place: NamePlace::Manager,
        };
        assert_eq!(
            edit.after_removal(1),
            Some(NameEdit {
                index: 1,
                place: NamePlace::Manager
            })
        );
    }
}
