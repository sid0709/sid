//! "Add to Collection" in the page menu: one submenu for what the menu was opened on (the text
//! selected, a link, a picture, or else the page), naming the collections, making a new one and
//! opening the Collections page. A private window keeps nothing, so its menu has none.

use std::borrow::Cow;

use browser_core::{NEW_TAB, web_address};

use crate::window::{BrowserWindow, Clipping};

use super::{Entry, Entry::Separator, Item, Shortcut};

/// The most collections a submenu names; the Collections page lists the rest.
const NAMED: usize = 12;

pub(super) fn entries(browser: &BrowserWindow) -> Vec<Entry> {
    if browser.kind.is_private() {
        return Vec::new();
    }
    let on_the_web = browser
        .tabs
        .active()
        .is_some_and(|tab| tab.address != NEW_TAB && web_address(&tab.address).is_some());
    if !on_the_web {
        return Vec::new();
    }
    let menu = &browser.page_menu;
    let mut entries = Vec::new();
    if menu.has_selection && !menu.editable && !menu.selection.trim().is_empty() {
        let text = menu.selection.clone();
        entries.push(submenu("Add Selection to Collection", browser, move || {
            Clipping::Selection(text.clone())
        }));
    }
    if let Some(link) = menu.link.clone().filter(|link| web_address(link).is_some()) {
        entries.push(submenu("Add Link to Collection", browser, move || {
            Clipping::Link(link.clone())
        }));
    }
    if let Some(image) = menu
        .image
        .clone()
        .filter(|image| web_address(image).is_some())
    {
        entries.push(submenu("Add Image to Collection", browser, move || {
            Clipping::Image(image.clone())
        }));
    }
    if entries.is_empty() && !menu.editable {
        entries.push(submenu("Add Page to Collection", browser, || {
            Clipping::Page
        }));
    }
    if !entries.is_empty() {
        entries.push(Separator);
    }
    entries
}

/// An item whose title is a collection's name: the person's own words, which the menu's
/// translation must not touch.
fn named(
    title: String,
    action: impl FnOnce(&mut BrowserWindow, &mut gpui::Window, &mut gpui::Context<BrowserWindow>)
    + 'static,
) -> Entry {
    Entry::Item(Item {
        title: Cow::Owned(title),
        action: Some(Box::new(action)),
        shortcut: Shortcut::default(),
        enabled: true,
        checked: false,
        icon: None,
        danger: false,
    })
}

fn submenu(title: &'static str, browser: &BrowserWindow, clipping: impl Fn() -> Clipping) -> Entry {
    let mut children = Vec::new();
    for (index, name) in browser.collection_names().into_iter().take(NAMED) {
        let clipping = clipping();
        children.push(named(name, move |view, window, cx| {
            view.close_popup(window, cx);
            view.clip_to_collection(clipping, Some(index), cx);
        }));
    }
    if !children.is_empty() {
        children.push(Separator);
    }
    let clipping = clipping();
    children.push(Entry::item("New Collection", move |view, window, cx| {
        view.close_popup(window, cx);
        view.clip_to_collection(clipping, None, cx);
    }));
    children.push(Entry::item("Show Collections", |view, window, cx| {
        view.open_builtin("sid://settings/collections", window, cx);
    }));
    Entry::Submenu(title, children)
}
