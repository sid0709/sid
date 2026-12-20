use browser_core::{EngineEvent, NEW_TAB, NavigationCommand, TabId, resolve_address_with_search};
use gpui::{Context, Focusable as _, Window};

use super::BrowserWindow;
use crate::{
    address_bar::{CancelEdit, Submit},
    chrome::popup::Popup,
    locale::t,
};

impl BrowserWindow {
    pub(crate) fn open_builtin(
        &mut self,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.publish_internal_pages(cx);
        let Some(address) = browser_core::navigation_address(address) else {
            return;
        };
        let existing = self
            .tabs
            .visible()
            .find(|tab| {
                browser_core::navigation_address(&tab.address).as_deref() == Some(address.as_str())
            })
            .map(|tab| tab.id);
        if let Some(id) = existing {
            self.activate(id, window, cx);
        } else {
            self.open_url(address, true, window, cx);
        }
    }

    pub(crate) fn open_url(
        &mut self,
        url: String,
        new_tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_popup();
        if new_tab {
            self.tabs.open(url);
            self.selection_changed(window, cx);
        } else if let Some(id) = self.tabs.active().map(|tab| tab.id)
            && !self
                .engine
                .command(id, NavigationCommand::Load(url.clone()))
        {
            self.tabs.apply(EngineEvent::Address(id, url));
            self.tabs.apply(EngineEvent::Title(id, String::new()));
            self.selection_changed(window, cx);
        }
        self.focus_page(window);
        cx.notify();
    }

    pub(super) fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.submit_settings_field(window, cx) {
            return;
        }
        // The model list searches as it is typed in.
        if self
            .sidebar
            .model_search()
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            return;
        }
        if self
            .sidebar
            .input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            // A Return that commits what an input method still composes is the input method's.
            if !self.sidebar.input.read(cx).is_composing() {
                self.submit_agent(window, cx);
            }
            return;
        }
        if self.find_input.read(cx).focus_handle(cx).is_focused(window) {
            self.step_find(true);
            return;
        }
        if self
            .settings_search
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            self.submit_settings_search(window, cx);
            return;
        }
        if self
            .popup_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
            || self
                .bookmark_url
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        {
            self.submit_popup(window, cx);
            return;
        }
        let home = self
            .home_search
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        if !home && self.popup == Some(Popup::CommandBar) && self.command_enter(window, cx) {
            return;
        }
        self.go_to_typed(home, window, cx);
    }

    /// What the start page's arrow does, as Return in its field does: asks the agent when the field
    /// is set to ask, else searches or goes to what is typed.
    pub(crate) fn submit_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_typed(true, window, cx);
    }

    /// Return in the start page's field (`home`) or in the address: the agent gets what the start
    /// page's field asks, else what is typed is searched or gone to.
    fn go_to_typed(&mut self, home: bool, window: &mut Window, cx: &mut Context<Self>) {
        if home && self.start_asks_agent() {
            self.ask_from_start(window, cx);
            return;
        }
        let input = if home {
            &self.home_search
        } else {
            &self.address
        };
        let text = input.read(cx).text().trim();
        if !text.is_empty() {
            let local = text
                .split_once(char::is_whitespace)
                .map_or((text, ""), |(key, query)| (key, query.trim()));
            let url = match local.0 {
                "@tabs" | "@bookmarks" | "@history" => {
                    let section = if local.0 == "@tabs" {
                        "inspect"
                    } else {
                        &local.0[1..]
                    };
                    let query = url::form_urlencoded::Serializer::new(String::new())
                        .append_pair("q", local.1)
                        .finish();
                    format!("sid://{section}/?{query}")
                }
                _ => self.search_address(text, local),
            };
            self.home_search
                .update(cx, |input, cx| input.set_text("", cx));
            let new_tab = !home && std::mem::take(&mut self.address_new_tab);
            self.open_url(url, new_tab, window, cx);
        }
    }

    /// The address Return takes `text` to: the address typed, a search of a site that has a
    /// keyword (`keyword words`), or a search of the engine.
    pub(super) fn address_for(&self, text: &str) -> String {
        let local = text
            .split_once(char::is_whitespace)
            .map_or((text, ""), |(key, query)| (key, query.trim()));
        self.search_address(text, local)
    }

    fn search_address(&self, text: &str, (keyword, query): (&str, &str)) -> String {
        let preferences = &self.profile.preferences;
        let searches = preferences.site_searches();
        if !query.is_empty()
            && let Some(address) = searches
                .iter()
                .find(|entry| entry.keyword.eq_ignore_ascii_case(keyword))
                .and_then(|entry| entry.address(query))
        {
            return address;
        }
        let endpoint = self.profile.search_engine.endpoint();
        let address = resolve_address_with_search(text, endpoint);
        if address == browser_core::search_address(endpoint, text)
            && let Some(custom) = searches
                .iter()
                .find(|entry| entry.keyword == preferences.default_site_search)
                .and_then(|entry| entry.address(text))
        {
            return custom;
        }
        address
    }

    pub(crate) fn open_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = crate::app::policy::current()
            .homepage_location
            .as_deref()
            .unwrap_or(&self.profile.preferences.home_url);
        let address = browser_core::web_address(home).unwrap_or_else(|| NEW_TAB.into());
        self.open_url(address, false, window, cx);
    }

    pub(super) fn cancel_edit(
        &mut self,
        _: &CancelEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Escape over a name being typed lets the name go, and nothing else.
        if self.workspace_edit.is_some() {
            self.finish_workspace_rename(false, window, cx);
            return;
        }
        if self
            .sidebar
            .input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            self.focus_page(window);
            return;
        }
        if self.find_input.read(cx).focus_handle(cx).is_focused(window) {
            self.hide_find();
            self.focus_page(window);
            cx.notify();
            return;
        }
        if self.cancel_settings_field(window, cx) {
            return;
        }
        // Escape in the search of Settings clears it, as the page's does, and then leaves it.
        let search = self.settings_search.read(cx);
        if search.focus_handle(cx).is_focused(window) && !search.text().is_empty() {
            self.settings_search
                .update(cx, |input, cx| input.set_text("", cx));
            cx.notify();
            return;
        }
        self.dismiss_popup();
        self.sync_address(cx);
        self.focus_page(window);
        cx.notify();
    }

    /// Opens the command bar, with the page's address in its field, selected. With the bar open
    /// already it keeps what was typed and only selects it again.
    pub(crate) fn focus_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The bar is drawn over the browser: a window that shows something else has none.
        if self.web_app.is_some()
            || self.full_agent
            || self.tab_overview.is_open()
            || self.private_lock.locked()
        {
            return;
        }
        if self.popup != Some(Popup::CommandBar) {
            self.dismiss_popup();
            self.sync_address(cx);
            self.address.update(cx, |input, cx| {
                input.set_placeholder(t("Search tabs, the web, or type an address"), cx)
            });
            self.popup = Some(Popup::CommandBar);
            self.show_idle(cx);
        }
        self.engine.focus(false);
        window.focus(&self.address.read(cx).focus_handle(cx));
        self.address
            .update(cx, |view, cx| view.select_entire_address(window, cx));
        cx.notify();
    }

    /// Puts the keys where a new tab is begun: in the search of its Start Page, or on the page
    /// it opened to.
    pub(crate) fn focus_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_popup();
        if self.shows_start_page() {
            self.engine.focus(false);
            window.focus(&self.home_search.read(cx).focus_handle(cx));
        } else {
            self.focus_page(window);
        }
        cx.notify();
    }

    pub(crate) fn focus_page(&self, window: &mut Window) {
        window.focus(&self.page_focus);
        self.engine.focus(!self.shows_native_page());
    }

    pub(crate) fn command(&self, command: NavigationCommand) {
        if let Some(tab) = self.tabs.active() {
            self.engine.command(tab.id, command);
        }
    }

    pub(crate) fn reload(&self, stop_if_loading: bool) {
        let loading = self.tabs.active().is_some_and(|tab| tab.navigation.loading);
        self.command(if stop_if_loading && loading {
            NavigationCommand::Stop
        } else {
            NavigationCommand::Reload
        });
    }

    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.open(self.profile.new_tab_address());
        self.selection_changed(window, cx);
        self.focus_new_tab(window, cx);
    }

    /// What the New Tab button and its keys do: open the command bar to make the tab from what is
    /// chosen or typed in it, or make the tab at once, as Settings says.
    pub(crate) fn request_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.profile.preferences.new_tab_search && !self.address_new_tab {
            self.focus_address(window, cx);
            if self.popup == Some(Popup::CommandBar) {
                self.address_new_tab = true;
                self.address.update(cx, |input, cx| input.set_text("", cx));
                return;
            }
        }
        self.address_new_tab = false;
        self.new_tab(window, cx);
    }

    pub(crate) fn new_tab_after(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.open_after(id, self.profile.new_tab_address());
        self.selection_changed(window, cx);
        self.focus_new_tab(window, cx);
    }

    pub(crate) fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.change_tabs(|tabs| tabs.reopen()).is_some() {
            self.close_popup(window, cx);
            self.selection_changed(window, cx);
        }
    }

    pub(crate) fn activate_search_result(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tabs.activate_any(id) {
            self.dismiss_popup();
            self.selection_changed(window, cx);
            self.focus_page(window);
        }
    }

    pub(crate) fn activate(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.activate(id) {
            self.dismiss_popup();
            self.selection_changed(window, cx);
            self.focus_page(window);
        }
    }

    pub(crate) fn close(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_popup();
        let private_start = self.kind.is_private()
            && self
                .tabs
                .iter()
                .any(|tab| tab.id == id && tab.address == NEW_TAB);
        let closed = if private_start {
            self.tabs.detach(id).is_some()
        } else {
            self.change_tabs(|tabs| tabs.close(id))
        };
        if closed {
            self.favicons.remove(id, window);
            self.discard_tab_preview(id, window);
            self.engine.close(id);
            self.ensure_tab(window, cx);
        }
    }

    pub(super) fn ensure_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind.is_private() && self.tabs.iter().next().is_none() {
            self.prepare_to_close(false, cx);
            window.remove_window();
        } else if self.tabs.active().is_none() {
            self.new_tab(window, cx);
        } else {
            self.selection_changed(window, cx);
        }
    }

    pub(super) fn cycle(&mut self, previous: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_popup();
        self.tabs.cycle(previous);
        self.selection_changed(window, cx);
        self.focus_page(window);
    }

    pub(crate) fn switch_workspace(
        &mut self,
        workspace: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_popup();
        let before = self.tabs.workspace();
        self.workspace_swipe.slid(match workspace.cmp(&before) {
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
        });
        self.tabs.switch_workspace(workspace);
        self.selection_changed(window, cx);
        self.focus_page(window);
    }
}
