use browser_core::{NEW_TAB, TabId, web_address};
use gpui::{Context, Window};

use super::BrowserWindow;

impl BrowserWindow {
    pub(crate) fn open_split(
        &mut self,
        id: TabId,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.tabs.visible().any(|tab| tab.id == id && !tab.pinned) {
            self.open_url(address, true, window, cx);
            return;
        }
        let blank = address == NEW_TAB;
        let other = self.tabs.open_after(id, address);
        self.tabs.pair(id, other);
        super::drag::note(&format!(
            "split view: paired {} with {}: {}",
            id.value(),
            other.value(),
            self.tabs.split_partner(id) == Some(other)
        ));
        self.selection_changed(window, cx);
        if blank {
            self.focus_address(window, cx);
        } else {
            self.close_popup(window, cx);
        }
    }

    /// A split view started from a tab's menu. The page in front and the tab are shown together,
    /// the page in front on the left and still in front, as the page and the tab were chosen; when
    /// they cannot be (the tab is the page in front, or one of them is pinned or in a split view
    /// already) the tab is shown beside a new tab.
    pub(crate) fn start_split(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        match self.tabs.active().map(|tab| tab.id) {
            Some(front) if self.tabs.can_pair(front, id) => {
                self.tabs.pair(front, id);
                self.selection_changed(window, cx);
                self.close_popup(window, cx);
            }
            _ => self.open_split(id, NEW_TAB.to_owned(), window, cx),
        }
    }

    /// Two picked tabs are shown together, the one that is first in the strip on the left. The
    /// picking ends: the two are one tab in the strip now.
    pub(crate) fn split_picked(
        &mut self,
        left: TabId,
        right: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.pair(left, right);
        self.tabs.clear_selection();
        self.selection_changed(window, cx);
        self.close_popup(window, cx);
    }

    pub(crate) fn separate_split(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.remove_split(id);
        self.close_popup(window, cx);
    }

    /// A press on the toolbar's split view button: the page in front is split with a new tab beside
    /// it at once, with nothing to choose, or, where it is in a split view already, the menu of its
    /// two sides opens.
    pub(crate) fn press_split_button(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.active().map(|tab| tab.id) else {
            return;
        };
        let paired = self.tabs.split_partner(id).is_some();
        match crate::toolbar::split_press(self.tabs.active(), paired) {
            crate::toolbar::Press::Split => self.open_split(id, NEW_TAB.to_owned(), window, cx),
            crate::toolbar::Press::Menu => self.toggle_split_menu(id, window, cx),
            crate::toolbar::Press::Nothing => {}
        }
    }

    /// The split view the tab is in trades its sides: each page goes to the other side with the
    /// width it had, and the strip shows the two halves the other way round.
    pub(crate) fn swap_split_sides(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tabs.swap_split(id) {
            self.viewport.flip_split_ratio();
        }
        self.close_popup(window, cx);
    }

    pub(crate) fn open_bookmark_tabs(
        &mut self,
        addresses: Vec<String>,
        group: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let foreground = group.is_some();
        self.tabs.open_batch(addresses, group, foreground);
        self.close_popup(window, cx);
        self.selection_changed(window, cx);
    }

    pub(crate) fn toggle_tab_mute(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let muted = self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| !tab.muted);
        if let Some(muted) = muted {
            self.tabs.set_muted(id, muted);
            self.apply_tab_mute(id);
        }
        self.close_popup(window, cx);
    }

    pub(crate) fn toggle_site_mute(
        &mut self,
        site: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.profile.muted_sites.contains(&site) {
            self.profile.muted_sites.retain(|host| host != &site);
        } else {
            self.profile.muted_sites.push(site);
        }
        for tab in self.tabs.iter() {
            self.apply_tab_mute(tab.id);
        }
        self.save_profile();
        self.close_popup(window, cx);
    }

    pub(super) fn apply_tab_mute(&self, id: TabId) {
        if let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) {
            let site_muted =
                site(&tab.address).is_some_and(|host| self.profile.muted_sites.contains(&host));
            self.engine.set_audio_muted(id, tab.muted || site_muted);
        }
    }

    pub(crate) fn add_to_reading_list(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = !self.kind.is_private()
            && self
                .tabs
                .iter()
                .find(|tab| tab.id == id && tab.address != NEW_TAB && tab.renderer_exit.is_none())
                .is_some_and(|tab| self.profile.save_to_reading_list(tab.label(), &tab.address));
        if saved {
            self.save_profile();
        }
        self.close_popup(window, cx);
    }
}

pub(crate) fn site(address: &str) -> Option<String> {
    let url = url::Url::parse(&web_address(address)?).ok()?;
    url.host_str().map(str::to_owned)
}

impl BrowserWindow {
    pub(super) fn visible_split_partner(&self) -> Option<TabId> {
        if self.full_agent || self.tab_overview.is_open() {
            return None;
        }
        self.tabs.split_partner(self.tabs.active()?.id)
    }

    pub(super) fn sync_split(&mut self, window: &Window) {
        // A link's preview over the page hides both pages of a split view behind it.
        if !self.private_lock.locked()
            && !self.out_of_sight
            && self.link_preview_page().is_none()
            && let (Some(id), Ok(parent)) = (
                self.visible_split_partner(),
                raw_window_handle::HasWindowHandle::window_handle(window),
            )
            && let Some(bounds) = self.viewport.bounds_for(id)
            && let Some(tab) = self
                .tabs
                .iter()
                .find(|tab| tab.id == id && tab.address != NEW_TAB)
        {
            if let Ok(changed) = self.engine.show_secondary(id, &tab.address, parent, bounds) {
                if changed {
                    self.apply_tab_mute(id);
                }
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                self.engine.set_secondary_overlay(self.viewport.overlay());
            }
        } else {
            self.engine.hide_secondary();
        }
    }
}

impl BrowserWindow {
    pub(crate) fn open_urls_in_window(
        &mut self,
        addresses: Vec<String>,
        private: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut tabs = browser_core::Tabs::default();
        tabs.open_batch(addresses, None, true);
        let kind = if private {
            self.kind.incognito()
        } else {
            self.kind
        };
        self.close_popup(window, cx);
        if let Err(error) = crate::app::open_window_with_tabs(kind, tabs, cx) {
            self.context_error(
                "Could not open a new window",
                &error.to_string(),
                window,
                cx,
            );
        }
    }

    pub(crate) fn context_error(
        &self,
        title: &'static str,
        detail: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let detail = crate::locale::message(detail.to_owned());
        drop(window.prompt(
            gpui::PromptLevel::Warning,
            crate::locale::t(title),
            Some(&detail),
            &[crate::locale::t("OK")],
            cx,
        ));
    }
}
