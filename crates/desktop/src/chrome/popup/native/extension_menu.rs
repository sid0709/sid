//! The menu of an extension in the puzzle piece's menu (its ⋮), as Chrome's: its name, its pin,
//! its options page, and Chromium's own page for it, where it is turned off, given site access or
//! removed.

use engine_cef::ExtensionsPage;

use crate::window::BrowserWindow;

use super::{Entry, Entry::Separator};

pub(super) fn entries(browser: &BrowserWindow, index: usize) -> Vec<Entry> {
    let Some(extension) = browser.extension_bar.all().get(index) else {
        return Vec::new();
    };
    let id = extension.id.clone();
    let mut entries = vec![Entry::disabled(extension.name.clone()), Separator];
    if crate::chrome::popup::toolbar::can_pin(browser, extension) {
        let pinned = extension.pinned;
        let pin_id = id.clone();
        entries.push(Entry::item(
            if pinned {
                "Unpin from Toolbar"
            } else {
                "Pin to Toolbar"
            },
            move |view, window, cx| {
                view.engine.set_extension_pinned(&pin_id, !pinned);
                view.refresh_extensions(true);
                view.close_popup(window, cx);
            },
        ));
    }
    if let Some(page) = extension
        .options
        .as_deref()
        .and_then(|page| engine_cef::extension_page(&id, page))
    {
        entries.push(Entry::item("Options", move |view, window, cx| {
            view.close_popup(window, cx);
            view.tabs.open(page.clone());
            view.selection_changed(window, cx);
        }));
    }
    let details = id.clone();
    entries.extend([
        Separator,
        Entry::item("Manage Extension", move |view, window, cx| {
            view.open_extensions(ExtensionsPage::Details(details.clone()), window, cx)
        }),
    ]);
    entries
}
