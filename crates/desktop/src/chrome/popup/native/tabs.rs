use browser_core::{BookmarkBar, NEW_TAB, NavigationCommand, TabId};
use gpui::Window;

use crate::window::BrowserWindow;

use super::{Entry, Entry::Separator};
use crate::chrome::popup::{Popup, menus::close_related};

pub(super) fn tab(browser: &BrowserWindow, id: TabId, window: &Window) -> Vec<Entry> {
    let Some(tab) = browser.tabs.iter().find(|tab| tab.id == id) else {
        return Vec::new();
    };
    let address = tab.address.clone();
    let workspaces = browser.workspace_names().enumerate().map(|(index, title)| {
        Entry::item(title.to_owned(), move |view, window, cx| {
            if view.tabs.move_to_workspace(id, index) {
                view.selection_changed(window, cx);
            }
            view.close_popup(window, cx);
        })
        .enabled(index != browser.tabs.workspace())
    });
    vec![
        Entry::item("New Tab to the Right", move |view, window, cx| {
            view.new_tab_after(id, window, cx)
        }),
        Entry::preview("Add Tab to New Split View"),
        Entry::item("Add Tab to New Group", move |view, window, cx| {
            view.begin_input(Popup::GroupTab(id), "", window, cx)
        })
        .enabled(!tab.pinned),
        Entry::preview("Move Tab to New Window"),
        Entry::Submenu("Move to Workspace", workspaces.collect()),
        Separator,
        Entry::item("Reload", move |view, window, cx| {
            view.activate(id, window, cx);
            view.command(NavigationCommand::Reload);
        })
        .shortcut("r", true, false)
        .enabled(tab.address != NEW_TAB),
        Entry::item("Duplicate", move |view, window, cx| {
            view.open_url(address, true, window, cx)
        }),
        Entry::item(
            if tab.pinned { "Unpin" } else { "Pin" },
            move |view, window, cx| {
                view.tabs.toggle_pin(id);
                view.close_popup(window, cx);
            },
        ),
        Entry::preview("Mute Tab"),
        Entry::preview("Mute Site"),
        Separator,
        Entry::preview("Add Tab to Reading List"),
        Separator,
        layout(browser, window),
        Separator,
        Entry::item("Close", move |view, window, cx| view.close(id, window, cx))
            .shortcut("w", true, false),
        Entry::item("Close Other Tabs", move |view, window, cx| {
            close_related(view, id, false, window, cx)
        }),
        Entry::item("Close Tabs to the Right", move |view, window, cx| {
            close_related(view, id, true, window, cx)
        }),
        reopen(browser),
    ]
}

pub(super) fn bar(browser: &BrowserWindow, window: &Window) -> Vec<Entry> {
    let shown = browser.profile.bookmark_bar != BookmarkBar::Hidden;
    vec![
        Entry::item("New Tab", BrowserWindow::new_tab).shortcut("t", true, false),
        reopen(browser),
        Entry::item("Search Tabs...", |view, window, cx| {
            view.begin_input(Popup::TabSearch, "", window, cx)
        })
        .shortcut("a", true, true),
        Separator,
        Entry::item("Bookmark All Tabs...", |view, window, cx| {
            view.bookmark_all(cx);
            view.close_popup(window, cx);
        })
        .shortcut("d", true, true),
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
        Entry::preview("Name Window..."),
        Separator,
        layout(browser, window),
        Separator,
        Entry::preview("Task Manager").shortcut("\u{1b}", false, true),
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
