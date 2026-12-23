use browser_core::{Bookmark, Link, NEW_TAB, SitePermission, resolve_address, web_address};
use gpui::{ClipboardItem, Context, Focusable as _, PromptLevel, Window};

use crate::chrome::popup::{Popup, SitePage};
use crate::{app, profile_picker::PickerMode};

use super::BrowserWindow;

impl BrowserWindow {
    pub(crate) fn show_profile_picker(
        &mut self,
        mode: PickerMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        engine_cef::diagnostic(
            "profiles",
            match mode {
                PickerMode::List => "asked to show the picker: the list",
                PickerMode::Add => "asked to show the picker: add a profile",
                PickerMode::Rename(_) => "asked to show the picker: edit a profile",
                PickerMode::Remove(_) => "asked to show the picker: remove a profile",
                PickerMode::Import(_) => "asked to show the picker: import",
            },
        );
        // The menu goes, but the keyboard does not go back to the page: a page of Chrome style is a
        // window of its own over Sid's, and making it the key window just before the picker opens
        // lets it take the front back from the picker.
        self.dismiss_popup();
        self.engine.cancel_page_menu();
        cx.notify();
        let display = window.display(cx).map(|display| display.id());
        if let Err(error) = app::open_picker(mode, self.profile.theme, display, cx) {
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
            self.site_page = SitePage::default();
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

    /// Opens the context menu `popup` where the pointer is now, for a row of a toolbar menu, which
    /// goes. The pointer is asked of the system: the row may be in the menu's panel, outside this
    /// window, which then knows nothing of the pointer.
    pub(crate) fn show_context_at_pointer(
        &mut self,
        popup: Popup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position =
            super::screen::pointer_in_window(window).unwrap_or_else(|| window.mouse_position());
        self.dismiss_popup();
        cx.notify();
        self.show_context(popup, position, window, cx);
    }

    /// Opens the menu of a tab from the row "Tab" of the browser menu, which goes. The menu hangs
    /// from the ⋮ button, its right edge at the button's, where the browser menu hung: a menu
    /// that opens from a row has no pointer of its own to stand at, and the pointer is on a row
    /// of the menu that has just gone.
    pub(crate) fn show_tab_menu_from_browser_menu(
        &mut self,
        id: browser_core::TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pointer =
            super::screen::pointer_in_window(window).unwrap_or_else(|| window.mouse_position());
        let anchor = self
            .popup_openers
            .bounds_at(Popup::More, pointer)
            .map(|button| {
                gpui::point(
                    button.right() - gpui::px(design_tokens::popup::MENU_WIDTH),
                    button.bottom() + gpui::px(design_tokens::popup::GAP),
                )
            });
        self.dismiss_popup();
        cx.notify();
        self.show_context(Popup::Tab(id), anchor.unwrap_or(pointer), window, cx);
    }

    pub(crate) fn close_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_popup();
        // A page menu that is closed without an extension's entry having run leaves nothing
        // waiting in Chromium.
        self.engine.cancel_page_menu();
        self.focus_page(window);
        cx.notify();
    }

    /// Puts away a menu in a panel of its own once the window is left, unless it is the panel
    /// itself that has the keyboard now.
    #[cfg(target_os = "windows")]
    pub(crate) fn dismiss_left_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !window.is_window_active()
            && self.popup.is_some_and(Popup::in_own_window)
            && !self.menu_panel.is_active(cx)
        {
            self.dismiss_own_window_menu(window, cx);
        }
    }

    /// Puts away a menu in a window of its own when the person leaves the browser window: without
    /// giving the page the keys, which would bring this window back, and at once, as the window may
    /// not draw again soon.
    #[cfg(target_os = "windows")]
    pub(crate) fn dismiss_own_window_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup == Some(Popup::Page) {
            self.engine.cancel_page_menu();
        }
        self.dismiss_popup();
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.menu_panel.sync(None, window, cx);
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let _ = window;
        cx.notify();
    }

    pub(crate) fn begin_input(
        &mut self,
        popup: Popup,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The field is the one a name over a workspace's is typed in: that name is kept first.
        self.settle_workspace_name(true, cx);
        self.popup = Some(popup);
        if popup == Popup::TabSearch {
            // The search of tabs hangs from the button that opens it: 6 under it, as the canvas
            // puts its popovers. Opened by a key, it is under the first such button drawn.
            self.tab_search_folded.set(0);
            if let Some(button) = self
                .popup_openers
                .bounds_at(Popup::TabSearch, window.mouse_position())
            {
                self.popup_anchor = Some(gpui::point(
                    button.left(),
                    button.bottom() + gpui::px(design_tokens::popup::GAP),
                ));
            }
        }
        self.engine.focus(false);
        // The one field serves every popup that asks for a line of text; only this one says what
        // it is for.
        let placeholder = match popup {
            Popup::TabSearch => crate::locale::t("Search tabs"),
            Popup::AddFolder(_) => crate::locale::t("Folder name"),
            _ => "",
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
        if self.workspace_edit.is_some() {
            self.finish_workspace_rename(true, window, cx);
            return;
        }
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
            Some(Popup::AddFolder(parent)) => {
                let inside: Vec<usize> = parent.into_iter().collect();
                let bookmarks = &mut self.profile.bookmarks;
                if !browser_core::bookmark_tree::add_folder(bookmarks, &inside, &input)
                    && !browser_core::bookmark_tree::add_folder(bookmarks, &[], &input)
                {
                    return;
                }
            }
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

    /// Shows another page of the site's panel.
    pub(crate) fn show_site_page(&mut self, page: SitePage, cx: &mut Context<Self>) {
        self.site_page = page;
        cx.notify();
    }

    /// Allows or blocks a permission of a site, or, with `None`, goes back to asking for it.
    pub(crate) fn set_site_permission(
        &mut self,
        origin: &str,
        kind: SitePermission,
        choice: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        self.profile
            .site_preferences
            .set_permission(origin, kind, choice);
        self.site_preferences_changed(cx);
    }

    /// Goes back to asking for every permission of a site.
    pub(crate) fn reset_site_permissions(&mut self, origin: &str, cx: &mut Context<Self>) {
        if self.profile.site_preferences.reset_permissions(origin) {
            self.site_preferences_changed(cx);
        }
    }

    /// Keeps the permissions a person allowed when a site asked for them, as Chromium does, so the
    /// site's panel lists them and the person can take them back there.
    pub(crate) fn remember_allowed(
        &mut self,
        origin: &str,
        kinds: &[SitePermission],
        cx: &mut Context<Self>,
    ) {
        for kind in kinds {
            self.profile
                .site_preferences
                .set_permission(origin, *kind, Some(true));
        }
        if !kinds.is_empty() {
            self.site_preferences_changed(cx);
        }
    }

    /// Opens the settings of one site in a tab.
    pub(crate) fn open_site_settings(
        &mut self,
        origin: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("origin", origin)
            .finish();
        self.close_popup(window, cx);
        self.open_builtin(&format!("sid://settings/content/site?{query}"), window, cx);
    }

    /// Lets a site's third-party cookies through, or takes that back.
    pub(crate) fn toggle_cookie_exception(&mut self, origin: String, cx: &mut Context<Self>) {
        let exceptions = &mut self.profile.site_preferences.cookie_exceptions;
        if !exceptions.remove(&origin) {
            exceptions.insert(origin);
        }
        self.site_preferences_changed(cx);
    }

    fn site_preferences_changed(&mut self, cx: &mut Context<Self>) {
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
