use browser_core::{BookmarkBar, NEW_TAB, NavigationCommand, TabId, web_address};
use gpui::Window;

use crate::{
    app::WindowProfile,
    window::{BrowserWindow, context_tabs::site},
};

use super::{Entry, Entry::Separator};
use crate::chrome::popup::{Popup, menus::close_related};

pub(super) fn tab(browser: &BrowserWindow, id: TabId, window: &Window) -> Vec<Entry> {
    let Some(tab) = browser.tabs.iter().find(|tab| tab.id == id) else {
        return Vec::new();
    };
    let host = site(&tab.address);
    let web = tab.address != NEW_TAB && web_address(&tab.address).is_some();
    let paired = browser.tabs.split_partner(id).is_some();
    let can_read = web
        && !matches!(browser.kind, WindowProfile::Incognito)
        && !browser
            .profile
            .reading_list
            .iter()
            .any(|page| page.url == tab.address);
    let workspaces = browser.workspace_names().enumerate().map(|(index, title)| {
        Entry::item(title.to_owned(), move |view, window, cx| {
            if view.tabs.move_to_workspace(id, index) {
                view.selection_changed(window, cx);
            }
            view.close_popup(window, cx);
        })
        .enabled(!tab.pinned && index != tab.workspace)
    });
    vec![
        Entry::item("New Tab to the Right", move |view, window, cx| {
            view.new_tab_after(id, window, cx)
        }),
        if paired {
            Entry::item("Separate Split View", move |view, window, cx| {
                view.separate_split(id, window, cx)
            })
        } else {
            Entry::item("Add Tab to New Split View", move |view, window, cx| {
                view.dismiss_popup();
                view.toggle_popup(Popup::SplitPicker(id), window, cx);
            })
            .enabled(!tab.pinned)
        },
        Entry::item("Add Tab to New Group", move |view, window, cx| {
            view.begin_input(Popup::GroupTab(id), "", window, cx)
        })
        .enabled(!tab.pinned),
        Entry::item("Move Tab to New Window", move |view, window, cx| {
            view.move_tab_to_window(id, window, cx);
        }),
        Entry::Submenu("Move to Workspace", workspaces.collect()),
        Separator,
        Entry::item("Reload", move |view, window, cx| {
            if !view.engine.command(id, NavigationCommand::Reload) {
                view.activate(id, window, cx);
            } else {
                view.close_popup(window, cx);
            }
        })
        .shortcut("r", true, false)
        .enabled(tab.address != NEW_TAB),
        Entry::item("Duplicate", move |view, window, cx| {
            if view.tabs.duplicate(id).is_some() {
                view.selection_changed(window, cx);
            }
            view.close_popup(window, cx);
        }),
        Entry::item(
            if tab.pinned { "Unpin" } else { "Pin" },
            move |view, window, cx| {
                view.tabs.toggle_pin(id);
                view.close_popup(window, cx);
            },
        ),
        Entry::item(
            if tab.muted { "Unmute Tab" } else { "Mute Tab" },
            move |view, window, cx| {
                view.toggle_tab_mute(id, window, cx);
            },
        )
        .enabled(tab.address != NEW_TAB),
        match host {
            Some(host) => Entry::item(
                if browser.profile.muted_sites.contains(&host) {
                    "Unmute Site"
                } else {
                    "Mute Site"
                },
                move |view, window, cx| view.toggle_site_mute(host, window, cx),
            ),
            None => Entry::disabled("Mute Site"),
        },
        Separator,
        Entry::item("Add Tab to Reading List", move |view, window, cx| {
            view.add_to_reading_list(id, window, cx);
        })
        .enabled(can_read),
        Separator,
        layout(browser, window),
        Separator,
        Entry::item("Close", move |view, window, cx| view.close(id, window, cx))
            .shortcut("w", true, false),
        Entry::item("Close Other Tabs", move |view, window, cx| {
            close_related(view, id, false, window, cx)
        })
        .enabled(!browser.tabs.related_to_close(id, false).is_empty()),
        Entry::item("Close Tabs to the Right", move |view, window, cx| {
            close_related(view, id, true, window, cx)
        })
        .enabled(!browser.tabs.related_to_close(id, true).is_empty()),
        reopen(browser),
    ]
}

pub(super) fn bar(browser: &BrowserWindow, window: &Window) -> Vec<Entry> {
    let shown = browser.profile.bookmark_bar == BookmarkBar::Always;
    vec![
        Entry::item("New Tab", BrowserWindow::new_tab).shortcut("t", true, false),
        reopen(browser),
        Entry::item("Search Tabs...", |view, window, cx| {
            view.begin_input(Popup::TabSearch, "", window, cx)
        })
        .shortcut("a", true, true),
        Separator,
        Entry::item("Bookmark All Tabs...", |view, window, cx| {
            view.begin_input(Popup::BookmarkTabs, "Bookmarked Tabs", window, cx);
        })
        .shortcut("d", true, true)
        .enabled(
            !matches!(browser.kind, WindowProfile::Incognito)
                && browser.tabs.iter().any(|tab| tab.address != NEW_TAB),
        ),
        Entry::item(
            if shown {
                "Hide Bookmarks Bar"
            } else {
                "Show Bookmarks Bar"
            },
            move |view, window, cx| {
                view.profile.bookmark_bar = if shown {
                    BookmarkBar::Hidden
                } else {
                    BookmarkBar::Always
                };
                view.save_profile();
                view.close_popup(window, cx);
            },
        )
        .shortcut("b", true, true),
        Entry::item("Name Window...", |view, window, cx| {
            let name = view.tabs.window_name().to_owned();
            view.begin_input(Popup::NameWindow, &name, window, cx);
        }),
        Separator,
        layout(browser, window),
        Separator,
        Entry::item("Task Manager", BrowserWindow::show_task_manager)
            .shortcut("\u{1b}", false, true),
    ]
}

fn reopen(browser: &BrowserWindow) -> Entry {
    Entry::item("Reopen Closed Tab", BrowserWindow::reopen_tab)
        .shortcut("t", true, true)
        .enabled(browser.tabs.can_reopen())
}

fn layout(browser: &BrowserWindow, window: &Window) -> Entry {
    let width = window.viewport_size().width.to_f64() as f32;
    let horizontal = browser.uses_horizontal_tabs(width);
    let label = if horizontal {
        "Show Tabs Vertically"
    } else {
        "Show Tabs Horizontally"
    };
    Entry::item(label, move |view, window, cx| {
        view.profile.horizontal_tabs = !horizontal;
        view.profile.hide_tabs = false;
        view.save_profile();
        view.close_popup(window, cx);
    })
}
