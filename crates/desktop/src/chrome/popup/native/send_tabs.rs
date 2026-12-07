use std::borrow::Cow;

use crate::{app::account::sync, window::BrowserWindow};

use super::Entry;

pub(super) fn sharing(browser: &BrowserWindow) -> Vec<Entry> {
    let mut entries = vec![Entry::item(
        "Share via another app…",
        |view, window, cx| {
            view.close_popup(window, cx);
            view.share_page_with_system(window, cx);
        },
    )];
    if let Some(tab) = browser.tabs.active() {
        entries.extend(menu(browser, &tab.address, tab.label()));
    }
    entries
}

pub(super) fn menu(browser: &BrowserWindow, address: &str, title: &str) -> Option<Entry> {
    if !browser.account_available() || !sync::web_url(address) {
        return None;
    }
    let choices: Vec<_> = browser
        .send_tab_devices()
        .into_iter()
        .map(|device| {
            let (address, title) = (address.to_owned(), title.to_owned());
            let mut entry = Entry::item("", move |view, window, cx| {
                view.close_popup(window, cx);
                view.send_account_tab(device.id, address, title, window, cx);
            });
            if let Entry::Item(item) = &mut entry {
                item.title = Cow::Owned(sync::title(&device.name));
            }
            entry
        })
        .collect();
    if choices.is_empty() {
        return Some(Entry::item(
            "Send to device…",
            BrowserWindow::explain_send_tab,
        ));
    }
    Some(Entry::Submenu("Send to device…", choices))
}
