//! Settings drawn in GPUI (`viewport::native_settings`) in a window: which section the window draws
//! over the page of Settings, the changes it makes, and going to another section.

use gpui::{Context, SharedString, Window};

use super::BrowserWindow;
use crate::{
    pages::PageSnapshot,
    viewport::native_settings::{Detail, Section, Shown, first_found, first_match},
};

impl BrowserWindow {
    /// What of Settings the window draws over the page in front, when it draws that one: not in a
    /// split view, whose two pages stay as they are.
    pub(crate) fn native_settings(&self) -> Option<Shown> {
        if self.tabs.active_split().is_some() {
            return None;
        }
        self.tabs.active().and_then(|tab| Shown::of(&tab.address))
    }

    /// Whether the window draws what is in place of the page in front: the start page, or a
    /// section of Settings. The page itself is hidden then, and has no keyboard.
    pub(crate) fn shows_native_page(&self) -> bool {
        self.shows_start_page() || self.native_settings().is_some()
    }

    /// The address of the page in front, which says which part of a section is drawn (one site of
    /// Site Settings, for one).
    pub(crate) fn settings_address(&self) -> Option<&str> {
        self.tabs.active().map(|tab| tab.address.as_str())
    }

    /// What the pages of Settings drawn here need from the window as it runs: the task manager's
    /// rows, the runs folder read, and the page behind Graphics and Media codecs.
    pub(super) fn watch_settings_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.watch_opened_section();
        if self.settings_dirty.take() && self.native_settings().is_some() {
            cx.notify();
        }
        self.publish_tasks(cx);
        self.watch_run_history(window, cx);
        self.watch_probe_page(window, cx);
        self.watch_downloads_page(cx);
    }

    /// A section of Settings that is opened (a tab goes to it, or opens on it) does what asking for
    /// its page once did: the Diary writes today's summary, Connected Apps checks the sign-ins,
    /// and what Sid keeps private is read for the sections that show it. Coming back to a tab
    /// that stays on its section is not opening it.
    fn watch_opened_section(&mut self) {
        let live: Vec<_> = self.tabs.iter().map(|tab| tab.id).collect();
        self.settings_opened.retain(|(id, _)| live.contains(id));
        let Some((id, address)) = self.tabs.active().map(|tab| (tab.id, tab.address.clone()))
        else {
            return;
        };
        if self
            .settings_opened
            .iter()
            .any(|(seen, at)| *seen == id && *at == address)
        {
            return;
        }
        self.settings_opened.retain(|(seen, _)| *seen != id);
        let Some(Shown::Section(section)) = Shown::of(&address) else {
            return;
        };
        self.settings_opened.push((id, address));
        match section {
            Section::Diary => self.internal_pages.open_diary(),
            Section::ConnectedApps => {
                self.internal_pages.open_connected_apps();
                self.internal_pages.want_private_data();
            }
            Section::SignIn | Section::Autofill | Section::Plugins | Section::Memory => {
                self.internal_pages.want_private_data()
            }
            _ => {}
        }
    }

    /// The downloads of this session, the newest first, for the page of them.
    pub(crate) fn session_downloads(&self) -> Vec<engine_cef::Download> {
        self.engine.session_downloads()
    }

    /// What the engine told of one thing it was asked for Graphics and Media codecs.
    pub(crate) fn probe(&self, name: &str) -> Option<crate::pages::ProbeAnswer> {
        self.internal_pages.probe(name)
    }

    /// Graphics and Media codecs are drawn here, but what they show only a page can ask the
    /// engine: so the tab has a page behind them (`pages/probe.rs`), parked out of sight, which
    /// asks and tells; and they are drawn again when an answer comes.
    pub(super) fn watch_probe_page(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.internal_pages.take_probed() {
            cx.notify();
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if !(tab.address.starts_with("sid://settings/system/gpu")
            || tab.address.starts_with("sid://settings/system/codecs"))
            || self.engine.has_page(tab.id)
        {
            return;
        }
        let (id, address) = (tab.id, tab.address.clone());
        if matches!(
            Detail::of(&address),
            Some(Detail::Graphics | Detail::Codecs)
        ) {
            self.preload_link(id, &address, window);
        }
    }

    /// The settings as Settings draws them, for Settings in GPUI: the page's own snapshot.
    pub(crate) fn with_settings<R>(&self, read: impl FnOnce(&PageSnapshot) -> R) -> R {
        self.internal_pages.with_snapshot(read)
    }

    /// Changes a setting from Settings in GPUI, as the page's form with one `value` would.
    pub(crate) fn change_setting(
        &mut self,
        key: &str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_setting_form(key, &[("value", value)], window, cx);
    }

    /// Changes a setting from Settings in GPUI, as the page's form with these fields would, on
    /// the profile as it is now. Whether the change was taken: one that is not says so on the
    /// section, as the page does.
    pub(crate) fn change_setting_form(
        &mut self,
        key: &str,
        fields: &[(&str, &str)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.settings_menu = None;
        self.publish_internal_pages(cx);
        let taken = self.internal_pages.change(key, fields);
        if taken {
            self.apply_internal_pages(window, cx);
        }
        cx.notify();
        taken
    }

    /// What Settings in GPUI shows of the agent now.
    pub(crate) fn agent_view(&self) -> crate::pages::AgentView {
        self.internal_pages
            .agent_now(self.agent_running(), self.sidebar.open)
    }

    /// Changes the agent's settings from Settings in GPUI, as its page posts the change `name`;
    /// one that is refused says why on the section. Whether it was taken.
    pub(crate) fn change_agent(
        &mut self,
        name: &str,
        fields: &[(&str, &str)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.settings_menu = None;
        let taken = match self.internal_pages.change_agent(name, fields) {
            Ok(()) => true,
            Err(why) => {
                self.internal_pages.status(why, true);
                false
            }
        };
        self.sync_agent_settings(window, cx);
        cx.notify();
        taken
    }

    /// Opens the menu of choices `id` in Settings in GPUI, or closes it when it is open.
    pub(crate) fn toggle_settings_menu(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.settings_menu = if self.settings_menu.as_ref() == Some(&id) {
            None
        } else {
            Some(id)
        };
        cx.notify();
    }

    pub(crate) fn close_settings_menu(&mut self, cx: &mut Context<Self>) {
        self.settings_menu = None;
        cx.notify();
    }

    /// Goes to a section of Settings from the list, as the page's links do: what the window draws
    /// follows the address. A tab opened on a section drawn here (restored with the session, or
    /// opened straight to it) has never shown its page, so it has none to load the address in: the
    /// address then moves on the tab itself, as `open_url` does for any tab without a page, and a
    /// section the page draws gets its page when it is shown.
    pub(crate) fn open_settings_section(
        &mut self,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_search
            .update(cx, |input, cx| input.set_text("", cx));
        self.forget_settings_fields();
        self.settings_scroll
            .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        self.open_url(address.to_owned(), false, window, cx);
    }

    /// Return in the search: the first thing it found, a row in its section or a section by its
    /// name.
    pub(super) fn submit_settings_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.settings_search.read(cx).text().to_owned();
        let found = first_found(self, window, cx, &query).or_else(|| first_match(&query));
        if let Some(address) = found {
            self.open_settings_section(&address, window, cx);
        }
    }
}
