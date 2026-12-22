//! The window's keyboard shortcuts, as actions on the browser.

use browser_core::NavigationCommand;
use gpui::{Context, Div, div, prelude::*};

use crate::{
    address_bar::{NextSuggestion, PreviousSuggestion},
    chrome::popup,
    keymap::*,
};

use super::super::BrowserWindow;

impl BrowserWindow {
    pub(in crate::window) fn key_handlers(&self, cx: &Context<Self>) -> Div {
        div()
            .key_context("Browser")
            .on_action(cx.listener(|view, _: &Back, _, _| view.command(NavigationCommand::Back)))
            .on_action(
                cx.listener(|view, _: &Forward, _, _| view.command(NavigationCommand::Forward)),
            )
            .on_action(cx.listener(|view, _: &Refresh, _, _| view.reload(false)))
            .on_action(
                cx.listener(|view, _: &FocusAddress, window, cx| view.focus_address(window, cx)),
            )
            .on_action(cx.listener(|view, _: &NewTab, window, cx| view.request_new_tab(window, cx)))
            .on_action(cx.listener(|view, _: &NewWindow, window, cx| {
                view.open_new_window(view.kind.regular(), window, cx);
            }))
            .on_action(cx.listener(|view, _: &Incognito, window, cx| {
                view.open_new_window(view.kind.incognito(), window, cx);
            }))
            .on_action(cx.listener(|view, _: &FindPage, window, cx| view.show_find(window, cx)))
            .on_action(cx.listener(|view, _: &ZoomIn, _, cx| view.change_zoom(Some(true), cx)))
            .on_action(cx.listener(|view, _: &ZoomOut, _, cx| view.change_zoom(Some(false), cx)))
            .on_action(cx.listener(|view, _: &ResetZoom, _, cx| view.change_zoom(None, cx)))
            .on_action(
                cx.listener(|view, _: &CloseTab, window, cx| view.close_for_shortcut(window, cx)),
            )
            .on_action(cx.listener(|view, _: &CloseWindow, window, cx| {
                view.prepare_to_close(false, cx);
                window.remove_window();
            }))
            .on_action(cx.listener(|view, _: &ReopenTab, window, cx| view.reopen_tab(window, cx)))
            .on_action(cx.listener(|view, _: &SearchTabs, window, cx| {
                view.begin_input(popup::Popup::TabSearch, "", window, cx);
            }))
            .on_action(cx.listener(|view, _: &ShowTabOverview, window, cx| {
                view.toggle_tab_overview(window, cx);
            }))
            .on_action(cx.listener(|view, _: &NextTab, window, cx| view.cycle(false, window, cx)))
            .on_action(
                cx.listener(|view, _: &PreviousTab, window, cx| view.cycle(true, window, cx)),
            )
            .on_action(
                cx.listener(|view, _: &ToggleSidebar, window, cx| view.toggle_agent(window, cx)),
            )
            .on_action(cx.listener(|view, _: &ToggleTabRail, _, cx| view.toggle_rail(cx)))
            .on_action(cx.listener(|view, _: &BookmarkPage, _, cx| view.toggle_bookmark(cx)))
            .on_action(cx.listener(|view, _: &OpenHistory, window, cx| {
                view.open_builtin("sid://settings/history", window, cx)
            }))
            .on_action(cx.listener(|view, _: &Quit, window, cx| view.request_quit(window, cx)))
            .on_action(cx.listener(|view, _: &LassoPage, window, cx| {
                view.select_for_agent(true, window, cx)
            }))
            .on_action(
                cx.listener(|view, _: &ToggleCaretBrowsing, _, cx| view.toggle_caret_browsing(cx)),
            )
            .on_action(cx.listener(|view, _: &AskSelection, window, cx| {
                view.select_for_agent(false, window, cx)
            }))
            .on_action(cx.listener(|view, _: &FillPage, window, cx| view.fill_page(window, cx)))
            .on_action(cx.listener(|view, _: &OpenSettings, window, cx| {
                view.open_builtin("sid://settings", window, cx);
            }))
            .on_action(cx.listener(|view, _: &CopyAddress, _, cx| view.copy_address(cx)))
            .on_action(cx.listener(|view, _: &SharePage, window, cx| view.share_page(window, cx)))
            .on_action(cx.listener(|view, _: &Dismiss, window, cx| {
                if view.cancel_tab_drag(window, cx) {
                    // The tabs dragged stay where they were, and that was all Escape was for.
                } else if view.popup.is_some() {
                    view.close_popup(window, cx);
                } else if view.sidebar.lists_chats() {
                    // The agent's earlier chats closed, and that was all Escape was for.
                    view.close_more(window, cx);
                } else if view.close_link_preview(window, cx) {
                    // The link's preview closed, and that was all Escape was for.
                } else if view.dismiss_peek(cx) {
                    // The flyout closed, and that was all Escape was for.
                } else if view.hide_find() {
                    view.focus_page(window);
                    cx.notify();
                } else if view.start_customize {
                    view.start_customize = false;
                    cx.notify();
                } else if !view.tabs.selection().is_empty() {
                    view.tabs.clear_selection();
                    cx.notify();
                } else {
                    view.command(NavigationCommand::Stop);
                }
            }))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::site_search_shortcut))
            .on_action(
                cx.listener(|view, _: &NextSuggestion, _, cx| view.select_suggestion(true, cx)),
            )
            .on_action(
                cx.listener(|view, _: &PreviousSuggestion, _, cx| {
                    view.select_suggestion(false, cx)
                }),
            )
            .on_action(cx.listener(Self::cancel_edit))
    }
}
