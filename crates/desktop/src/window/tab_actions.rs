use std::time::{Duration, Instant};

use browser_core::{GroupColor, LinkTarget, NavigationCommand, TabId};
use engine_cef::Viewport;
use gpui::{Context, Modifiers, Pixels, Point, Window};
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;

/// How often the inactive-tab check runs. It is cheap, but there is no need for every frame.
const ARCHIVE_CHECK: Duration = Duration::from_secs(60);

/// Whether a click adds a tab to the selection: ⌘ on macOS, Ctrl elsewhere.
fn toggles_selection(modifiers: Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.platform
    } else {
        modifiers.control
    }
}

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
                // A tab opened behind leaves the picked tabs picked.
                let id = self.tabs.keep_selection(|tabs| {
                    let id = tabs.open_after(source, address.clone());
                    if target == LinkTarget::Background {
                        tabs.activate(source);
                    }
                    id
                });
                if target == LinkTarget::Background {
                    self.preload_link(id, &address, window);
                }
                self.selection_changed(window, cx);
            }
        }
    }

    /// A press on a tab, as in Chrome. A plain press picks the tab alone and shows it, ⌘ adds the
    /// tab to the picked ones or takes it out, ⇧ picks the tabs from the anchor to it, and ⇧⌘ adds
    /// those to the picked ones. A press on one of several picked tabs changes nothing yet, so
    /// that a drag takes them all along; letting go without a drag ends the picking (`click_tab`).
    pub(crate) fn press_tab(
        &mut self,
        id: TabId,
        position: Point<Pixels>,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A press on a tab never moves the window, and a tab dragged is not a window dragged.
        super::drag::hold(window);
        let adds = toggles_selection(modifiers);
        if modifiers.shift && adds {
            let order = self.shown_tab_order();
            self.tabs.add_selection_range_in(&order, id);
        } else if modifiers.shift {
            let order = self.shown_tab_order();
            self.tabs.extend_selection_in(&order, id);
        } else if adds {
            self.tabs.toggle_selection(id);
        } else {
            let picked = self.tabs.is_selected(id);
            self.note_press(id, position, picked);
            if !picked {
                self.show_only(id, window, cx);
            }
            return;
        }
        self.note_press(id, position, false);
        self.dismiss_popup();
        self.selection_changed(window, cx);
        // The keyboard is the window's, so that Escape ends the picking and does not reach the page.
        self.engine.focus(false);
        window.focus(&self.page_focus);
    }

    /// The button let go on a tab it was pressed on, with no drag between. A press that picked or
    /// showed a tab has done its work; one on a picked tab ends the picking now.
    pub(crate) fn click_tab(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        if self.end_press(id) != Some(false) {
            self.show_only(id, window, cx);
        }
    }

    /// Picks only this tab and shows it.
    pub(crate) fn show_only(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.select_only(id) {
            self.dismiss_popup();
            self.selection_changed(window, cx);
            self.focus_page(window);
        }
    }

    /// Starts a link opened in the background, so that it loads while the page in front stays
    /// there. Without a window handle or a ready engine the tab loads when it is opened. False
    /// when its page cannot be made.
    pub(crate) fn preload_link(&mut self, id: TabId, address: &str, window: &Window) -> bool {
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return false;
        };
        let viewport = self.viewport.bounds().unwrap_or_else(|| {
            let size = window.viewport_size();
            Viewport {
                x: 0,
                y: 0,
                width: (size.width.to_f64() as i32).max(1),
                height: (size.height.to_f64() as i32).max(1),
                scale: window.scale_factor(),
            }
        });
        if let Err(error) = self.engine.preload(id, address, parent, viewport) {
            eprintln!("Sid: could not load a background tab: {error}");
            return false;
        }
        true
    }

    pub(crate) fn preload_agent_tab(
        &mut self,
        tab: TabId,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.preload_link(tab, address, window);
        self.selection_changed(window, cx);
    }

    /// Gives the group of a tab a new name. The group keeps its tabs, color and collapsed state.
    pub(crate) fn rename_group_of(&mut self, id: TabId, title: &str) {
        let Some(group) = self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .and_then(|tab| tab.group.clone())
        else {
            return;
        };
        self.tabs.rename_group(&group, title);
    }

    /// ⌘W and File > Close Tab, as Chrome has them: every picked tab closes when several are picked,
    /// else the tab in front.
    pub(crate) fn close_for_shortcut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.tabs.close_shortcut_targets();
        match ids.as_slice() {
            [] => {}
            [id] => self.close(*id, window, cx),
            _ => self.close_tabs(&ids, window, cx),
        }
    }

    /// Closes tabs and releases their pages. Each one goes to the recently closed list.
    pub(crate) fn close_tabs(
        &mut self,
        ids: &[TabId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_popup();
        self.tabs.clear_selection();
        if self.change_tabs(|tabs| tabs.close_tabs(ids)) > 0 {
            self.release_tabs(ids, window, cx);
        }
    }

    /// Opens a copy of each of the tabs, each right after its original, as Duplicate does.
    pub(crate) fn duplicate_tabs(
        &mut self,
        ids: &[TabId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for id in self.tabs.strip_order() {
            if ids.contains(&id) {
                self.tabs.duplicate(id);
            }
        }
        self.close_popup(window, cx);
        self.selection_changed(window, cx);
    }

    /// Pins the tabs, or lets them go. They stay picked.
    pub(crate) fn pin_tabs(
        &mut self,
        ids: &[TabId],
        pinned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.pin_tabs(ids, pinned);
        self.close_popup(window, cx);
    }

    /// Loads the pages of the tabs again. A tab with no page loaded has nothing to load.
    pub(crate) fn reload_tabs(
        &mut self,
        ids: &[TabId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for id in ids {
            self.engine.command(*id, NavigationCommand::Reload);
        }
        self.close_popup(window, cx);
    }

    /// Asks for the name of a folder that will hold a bookmark for each of the tabs, or for every
    /// tab of the window when `only` is empty.
    pub(crate) fn begin_bookmark_tabs(
        &mut self,
        only: Vec<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_drag.bookmark_only = only;
        self.begin_input(
            crate::chrome::popup::Popup::BookmarkTabs,
            "Bookmarked Tabs",
            window,
            cx,
        );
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

    pub(crate) fn mute_tabs(
        &mut self,
        ids: &[TabId],
        muted: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for id in ids {
            self.tabs.set_muted(*id, muted);
            self.apply_tab_mute(*id);
        }
        self.tabs.clear_selection();
        self.close_popup(window, cx);
    }

    pub(crate) fn ungroup_tabs(
        &mut self,
        ids: &[TabId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
        if self.change_tabs(|tabs| tabs.close_group(group)) {
            self.release_tabs(&ids, window, cx);
        }
    }

    /// Opens a saved group in this window. It leaves the saved list, as it is open again.
    pub(crate) fn open_saved_group(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    pub(crate) fn delete_saved_group(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index < self.profile.saved_groups.len() {
            self.profile.saved_groups.remove(index);
            self.save_profile();
        }
        self.close_popup(window, cx);
    }

    /// Reopens an entry of the recently closed list.
    pub(crate) fn reopen_closed(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.change_tabs(|tabs| tabs.reopen_at(index)).is_some() {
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

    pub(crate) fn new_container_tab(
        &mut self,
        container: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self
            .tabs
            .open_in_container(self.profile.new_tab_address(), container);
        self.engine.set_container(id, Some(container));
        self.selection_changed(window, cx);
        self.focus_new_tab(window, cx);
    }

    /// Loads a page again after its renderer exited.
    pub(crate) fn reload_terminated_renderer(&mut self, id: TabId) {
        self.tabs.clear_renderer_exit(id);
        self.engine.command(id, NavigationCommand::Reload);
    }

    pub(crate) fn shows_renderer_exit_page(&self) -> bool {
        self.tabs
            .active()
            .is_some_and(|tab| tab.renderer_exit.is_some())
    }

    /// Writes the window's session to disk when its tabs have changed, at most every two seconds.
    pub(super) fn checkpoint_session(&mut self) {
        const EVERY: Duration = Duration::from_secs(2);
        if self.closing || self.kind.is_private() || self.web_app.is_some() || self.disk.is_none() {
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
            if self.profile.preferences.account.syncs("tabs")
                && let Some(account) = &self.account
            {
                account.nudge_sync();
            }
        }
        self.last_checkpoint = Some((Instant::now(), key));
    }

    /// Discards tabs that have been hidden for the chosen time, and closes tabs nobody has
    /// viewed for the chosen number of days into the recently closed list.
    pub(super) fn retire_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let performance = &self.profile.preferences.performance;
        // An agent run may be using a background tab, so nothing is discarded while one runs.
        let running = self.sidebar.any_task();
        // The shorter of the limit in hours and the one in minutes decides.
        if let Some(after) = performance.discard_after().filter(|_| !running) {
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
        if days == 0
            || self
                .last_archive_check
                .is_some_and(|at| at.elapsed() < ARCHIVE_CHECK)
        {
            return;
        }
        self.last_archive_check = Some(Instant::now());
        let mut stale = self
            .tabs
            .stale_tabs(self.clock.date().to_julian_day(), days);
        stale.retain(|id| !self.background_run_owns(*id) && !self.foreground_run_owns(*id));
        if !stale.is_empty() && self.change_tabs(|tabs| tabs.close_tabs(&stale)) > 0 {
            self.release_tabs(&stale, window, cx);
        }
    }
}
