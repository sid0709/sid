//! The browser shortcuts the menus show: hard reload, print, page source, bookmarking every
//! tab, the bookmarks bar, the task manager and ⌘1 to ⌘9.

use browser_core::{BookmarkBar, NEW_TAB, NavigationCommand};
use gpui::{Context, Div, InteractiveElement as _, Window};

use super::BrowserWindow;
use crate::keymap::*;

impl BrowserWindow {
    pub(super) fn shortcut_handlers(&self, handlers: Div, cx: &Context<Self>) -> Div {
        // F11, and the key that gives the screen back. A Mac has the system's own.
        #[cfg(not(target_os = "macos"))]
        let handlers = handlers.on_action(cx.listener(|view, _: &ToggleFullScreen, window, _| {
            view.toggle_full_screen(window)
        }));
        handlers
            .on_action(cx.listener(|view, _: &HardReload, _, _| {
                view.command(NavigationCommand::ReloadIgnoringCache)
            }))
            .on_action(
                cx.listener(|view, _: &PrintPage, _, _| view.command(NavigationCommand::Print)),
            )
            .on_action(
                cx.listener(|view, _: &ViewSource, window, cx| view.view_active_source(window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &ToggleDevTools, window, cx| {
                    view.toggle_devtools(window, cx)
                }),
            )
            .on_action(
                cx.listener(|view, _: &ShowConsole, window, cx| view.show_console(window, cx)),
            )
            .on_action(cx.listener(|view, _: &InspectElements, window, cx| {
                view.pick_page_element(window, cx)
            }))
            .on_action(cx.listener(|view, _: &BookmarkAllTabs, window, cx| {
                view.bookmark_all_tabs(window, cx)
            }))
            .on_action(
                cx.listener(|view, _: &ToggleBookmarksBar, _, cx| view.toggle_bookmarks_bar(cx)),
            )
            .on_action(cx.listener(|view, _: &ShowTaskManager, window, cx| {
                view.show_task_manager(window, cx)
            }))
            .on_action(
                cx.listener(|view, _: &SelectTab1, window, cx| view.select_place(1, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &SelectTab2, window, cx| view.select_place(2, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &SelectTab3, window, cx| view.select_place(3, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &SelectTab4, window, cx| view.select_place(4, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &SelectTab5, window, cx| view.select_place(5, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &SelectTab6, window, cx| view.select_place(6, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &SelectTab7, window, cx| view.select_place(7, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &SelectTab8, window, cx| view.select_place(8, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &SelectLastTab, window, cx| view.select_place(9, window, cx)),
            )
    }

    /// The source of the page in front, in a tab of its own.
    pub(crate) fn view_active_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self
            .tabs
            .active()
            .filter(|tab| self.engine.has_page(tab.id))
        else {
            return;
        };
        let (id, address) = (tab.id, tab.address.clone());
        self.show_page_source(id, address, window, cx);
    }

    /// Asks for the name of a folder that will hold a bookmark for every open tab.
    pub(crate) fn bookmark_all_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind.is_private() || self.tabs.iter().all(|tab| tab.address == NEW_TAB) {
            return;
        }
        self.begin_bookmark_tabs(Vec::new(), window, cx);
    }

    /// Shows the bookmarks bar on every page, or hides it.
    pub(crate) fn toggle_bookmarks_bar(&mut self, cx: &mut Context<Self>) {
        self.profile.bookmark_bar = if self.profile.bookmark_bar == BookmarkBar::Always {
            BookmarkBar::Hidden
        } else {
            BookmarkBar::Always
        };
        self.save_profile();
        cx.notify();
    }

    /// ⌘1 to ⌘8 select the tab at that place, ⌘9 the last tab.
    fn select_place(&mut self, place: u8, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.activate_place(place) {
            self.selection_changed(window, cx);
        }
    }
}
