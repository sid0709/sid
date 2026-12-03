use browser_core::{EditCommand, NavigationCommand};
use gpui::ClipboardItem;

use crate::{chrome::popup::Popup, window::BrowserWindow};

use super::{Entry, Entry::Separator};

pub(super) fn web_page(browser: &BrowserWindow) -> Vec<Entry> {
    let nav = browser
        .tabs
        .active()
        .map(|tab| tab.navigation)
        .unwrap_or_default();
    let mut entries = contextual_entries(browser);
    entries.extend([
        command("Back", NavigationCommand::Back).enabled(nav.can_go_back),
        command("Forward", NavigationCommand::Forward).enabled(nav.can_go_forward),
        command("Reload", NavigationCommand::Reload).shortcut("r", true, false),
        Separator,
        Entry::item("Ask the Agent About This Page", |view, window, cx| {
            view.close_popup(window, cx);
            if !view.sidebar.open {
                view.toggle_agent(window, cx);
            }
        }),
        Separator,
        Entry::preview("Save As..."),
        command("Print...", NavigationCommand::Print).shortcut("p", true, false),
        Entry::preview("Open in Reading Mode"),
        Separator,
        Entry::preview("Create QR Code for This Page..."),
        Separator,
        Entry::preview("Translate to Korean"),
        Separator,
        Entry::preview("View Page Source").shortcut("u", true, false),
        Entry::preview("Inspect"),
    ]);
    entries
}

fn contextual_entries(browser: &BrowserWindow) -> Vec<Entry> {
    let mut entries = Vec::new();
    if let Some(link) = &browser.page_menu.link {
        let url = link.clone();
        let copy = link.clone();
        entries.extend([
            Entry::item("Open Link in New Tab", move |view, window, cx| {
                view.open_url(url, true, window, cx)
            }),
            Entry::item("Copy Link Address", move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy))
            }),
            Separator,
        ]);
    }
    if browser.page_menu.editable {
        entries.extend([
            command("Cut", NavigationCommand::Edit(EditCommand::Cut)),
            command("Copy", NavigationCommand::Edit(EditCommand::Copy)),
            command("Paste", NavigationCommand::Edit(EditCommand::Paste)),
            command(
                "Select All",
                NavigationCommand::Edit(EditCommand::SelectAll),
            ),
            Separator,
        ]);
    } else if browser.page_menu.has_selection {
        entries.extend([
            command("Copy", NavigationCommand::Edit(EditCommand::Copy)),
            Separator,
        ]);
    }
    entries
}

fn command(label: &'static str, command: NavigationCommand) -> Entry {
    Entry::item(label, move |view, window, cx| {
        view.close_popup(window, cx);
        view.command(command);
    })
}

pub(super) fn address(browser: &BrowserWindow) -> Vec<Entry> {
    vec![
        Entry::item("Copy Link", |view, _, cx| view.copy_address(cx))
            .enabled(!browser.shows_start_page()),
        Entry::item("Edit Address", BrowserWindow::focus_address),
        Separator,
        Entry::item("Always Show Full URLs", BrowserWindow::toggle_full_urls)
            .checked(browser.profile.show_full_urls),
    ]
}

pub(super) fn start_page() -> Vec<Entry> {
    vec![
        Entry::item("New Tab", BrowserWindow::new_tab),
        Entry::item("Customize Start Page", |view, window, cx| {
            view.close_popup(window, cx);
            view.start_customize = true;
            cx.notify();
        }),
        Entry::item("Bookmarks", |view, window, cx| {
            view.toggle_popup(Popup::Bookmarks, window, cx)
        }),
    ]
}
