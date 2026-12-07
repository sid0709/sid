use browser_core::{
    Bookmark, Link, NEW_TAB, SitePermission, SiteRule, resolve_address, web_address,
};
use gpui::{ClipboardItem, Context, Focusable as _, PromptLevel, Window};

use crate::chrome::popup::Popup;
use crate::{app, profile_picker::PickerMode};

use super::BrowserWindow;

impl BrowserWindow {
    pub(crate) fn show_profile_picker(
        &mut self,
        mode: PickerMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The menu goes, but the keyboard does not go back to the page: a page of Chrome style is a
        // window of its own over Sid's, and making it the key window just before the picker opens
        // lets it take the front back from the picker.
        self.dismiss_popup();
        self.engine.cancel_page_menu();
        cx.notify();
        if let Err(error) = app::open_picker(mode, self.profile.theme, cx) {
            drop(window.prompt(
                PromptLevel::Warning,
                crate::locale::t("Could not open the profile picker"),
                Some(&error.to_string()),
                &[crate::locale::t("OK")],
                cx,
            ));
        }
    }

    pub(crate) fn show_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self
            .profile_id
            .unwrap_or_else(|| app::directory(cx).last_used);
        self.show_profile_picker(PickerMode::Import(id), window, cx);
    }

    pub(crate) fn open_profile(
        &mut self,
        id: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        if let Err(error) = app::open_browser(id, Vec::new(), cx) {
            drop(window.prompt(
                PromptLevel::Warning,
                crate::locale::t("Could not open the profile"),
                Some(&error.to_string()),
                &[crate::locale::t("OK")],
                cx,
            ));
        }
    }

    pub(crate) fn toggle_popup(
        &mut self,
        popup: Popup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.popup == Some(popup) {
            self.close_popup(window, cx);
        } else {
            self.load_recently_closed();
            self.popup = Some(popup);
            self.popup_anchor = Some(window.mouse_position());
            self.engine.focus(false);
            window.focus(&self.page_focus);
            cx.notify();
        }
    }

    /// Opens the search of tabs, or closes it if it is open: the button for it does both.
    pub(crate) fn toggle_tab_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup == Some(Popup::TabSearch) {
            self.close_popup(window, cx);
        } else {
            self.begin_input(Popup::TabSearch, "", window, cx);
        }
    }

    pub(crate) fn show_context(
        &mut self,
        popup: Popup,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.load_recently_closed();
        #[cfg(target_os = "macos")]
        if crate::chrome::popup::native::show(self, popup, position, window, cx) {
            return;
        }
        self.popup = Some(popup);
        self.context_submenu = None;
        self.popup_anchor = Some(position);
        if popup != Popup::Address || !self.address.read(cx).focus_handle(cx).is_focused(window) {
            self.engine.focus(false);
            window.focus(&self.page_focus);
        }
        cx.notify();
    }

    pub(crate) fn close_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_popup();
        // A page menu that is closed without an extension's entry having run leaves nothing
        // waiting in Chromium.
        self.engine.cancel_page_menu();
        self.focus_page(window);
        cx.notify();
    }

    pub(crate) fn begin_input(
        &mut self,
        popup: Popup,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.popup = Some(popup);
        self.engine.focus(false);
        // The one field serves every popup that asks for a line of text; only this one says what
        // it is for.
        let placeholder = if popup == Popup::TabSearch {
            crate::locale::t("Search tabs")
        } else {
            ""
        };
        self.popup_input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, cx);
            input.set_text(value.to_owned(), cx);
            input.select_entire_address(window, cx);
        });
        window.focus(&self.popup_input.read(cx).focus_handle(cx));
        cx.notify();
    }

    /// Empties the field of the popup and keeps the keys in it.
    pub(crate) fn clear_popup_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.popup_input
            .update(cx, |input, cx| input.set_text("", cx));
        window.focus(&self.popup_input.read(cx).focus_handle(cx));
        cx.notify();
    }

    pub(crate) fn submit_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.popup_input.read(cx).text().trim().to_owned();
        if self.popup == Some(Popup::TabSearch) {
            let query = input.to_lowercase();
            let found = self
                .tabs
                .iter()
                .find(|tab| {
                    tab.label().to_lowercase().contains(&query)
                        || tab.address.to_lowercase().contains(&query)
                })
                .map(|tab| tab.id);
            if let Some(id) = found {
                self.activate_search_result(id, window, cx);
            }
            return;
        }
        match self.popup {
            Some(Popup::NewBookmark(folder)) => {
                self.submit_bookmark_editor(None, folder, input, window, cx);
                return;
            }
            Some(Popup::EditBookmark(index, child)) => {
                self.submit_bookmark_editor(Some((index, child)), None, input, window, cx);
                return;
            }
            Some(Popup::NameWindow) => {
                self.tabs.set_window_name(input);
                self.refresh_selected(window, cx);
                self.close_popup(window, cx);
                return;
            }
            _ => {}
        }
        if input.is_empty() {
            return;
        }
        match self.popup {
            Some(Popup::BookmarkTabs) => self.bookmark_tabs_named(input, cx),
            Some(Popup::AddFolder) => self.profile.bookmarks.push(Bookmark::Folder {
                title: input,
                pages: Vec::new(),
                folders: Vec::new(),
            }),
            Some(Popup::RenameBookmark(index, child)) => self.rename_bookmark(index, child, input),
            Some(Popup::AddWorkspace) => {
                let workspace = self.workspace_names().count();
                self.profile.workspaces.push(input);
                self.switch_workspace(workspace, window, cx);
            }
            Some(Popup::GroupTab(id)) => self.group_targets(id, &input),
            Some(Popup::RenameGroup(id)) => self.rename_group_of(id, &input),
            Some(Popup::AddFavorite | Popup::AddShortcut | Popup::AddBookmark) => {
                let address = if input.contains("://") {
                    web_address(&input)
                } else {
                    Some(resolve_address(&input))
                };
                let Some(address) = address.filter(|address| address != NEW_TAB) else {
                    return;
                };
                let title = url::Url::parse(&address)
                    .ok()
                    .and_then(|url| url.host_str().map(str::to_owned))
                    .unwrap_or_else(|| input.clone());
                if self.popup == Some(Popup::AddFavorite) {
                    self.tabs.open_page(address, title, true);
                    self.selection_changed(window, cx);
                } else if self.popup == Some(Popup::AddBookmark) {
                    if !self.profile.is_bookmarked(&address) {
                        self.profile
                            .bookmarks
                            .push(Bookmark::Page(Link::new(title, address)));
                    }
                } else if !self
                    .profile
                    .shortcuts
                    .iter()
                    .any(|link| link.url == address)
                {
                    self.profile.shortcuts.push(Link::new(title, address));
                }
            }
            _ => return,
        }
        self.save_profile();
        self.close_popup(window, cx);
    }

    pub(crate) fn copy_address(&self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.active().filter(|tab| tab.address != NEW_TAB) {
            cx.write_to_clipboard(ClipboardItem::new_string(tab.address.clone()));
        }
    }

    /// Moves a site's permission on to the next choice: ask, allow, block, and ask again.
    pub(crate) fn cycle_site_permission(
        &mut self,
        origin: String,
        kind: SitePermission,
        cx: &mut Context<Self>,
    ) {
        let rules = &mut self.profile.site_preferences.rules;
        let rule = rules.entry(origin.clone()).or_default();
        match rule.permissions.get(&kind).copied() {
            None => {
                rule.permissions.insert(kind, true);
            }
            Some(true) => {
                rule.permissions.insert(kind, false);
            }
            Some(false) => {
                rule.permissions.remove(&kind);
            }
        }
        if *rule == SiteRule::default() {
            rules.remove(&origin);
        }
        self.engine
            .set_site_preferences(&self.profile.site_preferences);
        self.save_profile();
        cx.notify();
    }

    /// Lets a site's third-party cookies through, or takes that back.
    pub(crate) fn toggle_cookie_exception(&mut self, origin: String, cx: &mut Context<Self>) {
        let exceptions = &mut self.profile.site_preferences.cookie_exceptions;
        if !exceptions.remove(&origin) {
            exceptions.insert(origin);
        }
        self.engine
            .set_site_preferences(&self.profile.site_preferences);
        self.save_profile();
        cx.notify();
    }

    pub(crate) fn toggle_full_urls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.profile.show_full_urls = !self.profile.show_full_urls;
        self.save_profile();
        self.close_popup(window, cx);
    }

    pub(crate) fn toggle_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.uses_ai() {
            return;
        }
        self.dismiss_popup();
        self.sidebar.set_open(!self.sidebar.open);
        if self.sidebar.open {
            window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
        } else if self
            .sidebar
            .input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            self.focus_page(window);
        }
        window.refresh();
        cx.notify();
    }
}
