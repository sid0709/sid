use std::time::{Duration, Instant};

use browser_core::{GroupColor, LinkTarget, NavigationCommand, TabId};
use gpui::{Context, Modifiers, Window};

use super::BrowserWindow;

/// How often the inactive-tab check runs. It is cheap, but there is no need for every frame.
const ARCHIVE_CHECK: Duration = Duration::from_secs(60);

impl BrowserWindow {
    /// A link the page opened with ⌘ or a middle click (background), ⇧⌘ (foreground) or ⇧
    /// (new window).
    pub(crate) fn open_link(
        &mut self,
        source: TabId,
        address: String,
        target: LinkTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            LinkTarget::Window => self.open_urls_in_window(vec![address], false, window, cx),
            LinkTarget::Background | LinkTarget::Foreground => {
                self.tabs.open_after(source, address);
                if target == LinkTarget::Background {
                    self.tabs.activate(source);
                }
                self.selection_changed(window, cx);
            }
        }
    }

    /// A click on a tab. A plain click selects the tab, ⌘ click adds or removes it from the
    /// selection, and ⇧ click selects the range from the active tab.
    pub(crate) fn click_tab(
        &mut self,
        id: TabId,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if modifiers.shift {
            self.tabs.extend_selection(id);
        } else if modifiers.platform || modifiers.control {
            self.tabs.toggle_selection(id);
        } else {
            self.tabs.clear_selection();
            self.activate(id, window, cx);
            return;
        }
        cx.notify();
    }

    /// Closes tabs and releases their pages. Each one goes to the recently closed list.
    pub(crate) fn close_tabs(&mut self, ids: &[TabId], window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_popup();
        self.tabs.clear_selection();
        if self.tabs.close_tabs(ids) > 0 {
            self.release_tabs(ids, window, cx);
        }
    }

    /// Drops what the window keeps for tabs that have left the tab strip.
    fn release_tabs(&mut self, ids: &[TabId], window: &mut Window, cx: &mut Context<Self>) {
        for id in ids {
            self.favicons.remove(*id, window);
            self.forget_translation(*id);
            self.discard_tab_preview(*id, window);
            self.engine.close(*id);
        }
        self.ensure_tab(window, cx);
    }

    /// Puts the tabs into the group named in the input, or into the existing group of that name.
    pub(crate) fn group_targets(&mut self, id: TabId, title: &str) {
        let ids = self.tabs.targets(id);
        let color = self
            .tabs
            .group_color(title)
            .unwrap_or_else(|| self.tabs.fresh_group_color());
        self.tabs.group_tabs(&ids, title, color);
        self.tabs.clear_selection();
    }

    pub(crate) fn set_group_color(
        &mut self,
        group: &str,
        color: GroupColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.set_group_color(group, color);
        self.close_popup(window, cx);
    }

    pub(crate) fn mute_tabs(&mut self, ids: &[TabId], muted: bool, window: &mut Window, cx: &mut Context<Self>) {
        for id in ids {
            self.tabs.set_muted(*id, muted);
            self.apply_tab_mute(*id);
        }
        self.tabs.clear_selection();
        self.close_popup(window, cx);
    }

    pub(crate) fn ungroup_tabs(&mut self, ids: &[TabId], window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.ungroup_tabs(ids);
        self.tabs.clear_selection();
        self.close_popup(window, cx);
    }

    /// Closes a group. When `save` is set the group is also kept in the profile, so it can be
    /// opened again from the tab menu. Private windows never save.
    pub(crate) fn close_group(
        &mut self,
        group: &str,
        save: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids = self.tabs.group_ids(group);
        if save
            && !self.kind.is_private()
            && let Some(saved) = self.tabs.saved_group(group)
        {
            self.profile.saved_groups.push(saved);
            self.save_profile();
        }
        self.dismiss_popup();
        if self.tabs.close_group(group) {
            self.release_tabs(&ids, window, cx);
        }
    }

    /// Opens a saved group in this window. It leaves the saved list, as it is open again.
    pub(crate) fn open_saved_group(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.profile.saved_groups.len() {
            return;
        }
        let saved = self.profile.saved_groups.remove(index);
        self.save_profile();
        if self.tabs.open_saved_group(&saved).is_some() {
            self.close_popup(window, cx);
            self.selection_changed(window, cx);
        }
    }

    pub(crate) fn delete_saved_group(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index < self.profile.saved_groups.len() {
            self.profile.saved_groups.remove(index);
            self.save_profile();
        }
        self.close_popup(window, cx);
    }

    /// Reopens an entry of the recently closed list.
    pub(crate) fn reopen_closed(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.reopen_at(index).is_some() {
            self.close_popup(window, cx);
            self.selection_changed(window, cx);
        }
    }

    /// Moves tabs into a container, or out of it with None. A page that is already loaded is
    /// loaded again in its new container.
    pub(crate) fn set_tab_container(
        &mut self,
        ids: &[TabId],
        container: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for id in ids {
            let name = container.map(str::to_owned);
            if self.tabs.set_container(*id, name.clone()) {
                self.engine.set_container(*id, name.as_deref());
            }
        }
        self.tabs.clear_selection();
        self.close_popup(window, cx);
        self.selection_changed(window, cx);
    }

    pub(crate) fn new_container_tab(&mut self, container: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let id = self
            .tabs
            .open_in_container(self.profile.new_tab_address(), container);
        self.engine.set_container(id, Some(container));
        self.selection_changed(window, cx);
        self.focus_address(window, cx);
    }

    /// Loads a crashed page again.
    pub(crate) fn reload_crashed(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.clear_crashed(id);
        self.engine.command(id, NavigationCommand::Reload);
        self.focus_page(window);
        cx.notify();
    }

    pub(crate) fn shows_crash_page(&self) -> bool {
        self.tabs.active().is_some_and(|tab| tab.crashed)
    }

    /// Writes the window's session to disk when its tabs have changed, at most every two seconds.
    pub(super) fn checkpoint_session(&mut self) {
        const EVERY: Duration = Duration::from_secs(2);
        if self.closing || self.kind.is_private() || self.disk.is_none() {
            return;
        }
        if self
            .last_checkpoint
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() < EVERY)
        {
            return;
        }
        let session = self.tabs.snapshot();
        let key = serde_json::to_string(&session).unwrap_or_default();
        if self
            .last_checkpoint
            .as_ref()
            .is_none_or(|(_, last)| *last != key)
            && let Some(disk) = &self.disk
        {
            disk.checkpoint(session);
        }
        self.last_checkpoint = Some((Instant::now(), key));
    }

    /// Discards tabs that have been hidden for the chosen time, and closes tabs nobody has
    /// viewed for the chosen number of days into the recently closed list.
    pub(super) fn retire_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let performance = &self.profile.preferences.performance;
        // An agent run may be using a background tab, so nothing is discarded while one runs.
        let running = self.sidebar.has_run() || self.full_run.is_some();
        if performance.discard_after_hours > 0 && !running {
            let after = Duration::from_secs(u64::from(performance.discard_after_hours) * 3600);
            self.engine.discard_idle_tabs(after, |id, address| {
                self.tabs
                    .iter()
                    .find(|tab| tab.id == id)
                    .is_some_and(|tab| tab.pinned)
                    || self.tabs.split_partner(id).is_some()
                    || browser_core::site_origin(address)
                        .is_some_and(|origin| performance.keep_active.contains(&origin))
            });
        }
        let days = performance.archive_after_days;
        if days == 0 || self.last_archive_check.is_some_and(|at| at.elapsed() < ARCHIVE_CHECK) {
            return;
        }
        self.last_archive_check = Some(Instant::now());
        let stale = self.tabs.stale_tabs(self.clock.date().to_julian_day(), days);
        if !stale.is_empty() && self.tabs.close_tabs(&stale) > 0 {
            self.release_tabs(&stale, window, cx);
        }
    }
}
