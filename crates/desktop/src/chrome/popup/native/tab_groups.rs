//! The menus of a tab group: the one of its label in the strip of tabs, and the Tab Group submenu of a
//! tab in a group.

use browser_core::{GroupColor, TabId};

use super::{Entry, Entry::Separator};
use crate::{chrome::popup::Popup, window::BrowserWindow};

/// The menu of the group the tab is in, from the group's label in the strip of tabs: a new tab in
/// the group, collapsing it, and what the group's submenu of a tab has.
pub(super) fn group_menu(browser: &BrowserWindow, id: TabId) -> Vec<Entry> {
    let Some(group) = browser
        .tabs
        .iter()
        .find(|tab| tab.id == id)
        .and_then(|tab| tab.group.clone())
    else {
        return Vec::new();
    };
    let last = browser.tabs.group_ids(&group).last().copied().unwrap_or(id);
    let collapsed = browser.tabs.group_collapsed(&group);
    let toggled = group.clone();
    let mut entries = vec![
        Entry::item("New Tab in Group", move |view, window, cx| {
            view.new_tab_after(last, window, cx)
        }),
        Entry::item(
            if collapsed {
                "Expand Group"
            } else {
                "Collapse Group"
            },
            move |view, window, cx| {
                view.tabs.toggle_group(&toggled);
                view.close_popup(window, cx);
            },
        ),
        Separator,
    ];
    entries.extend(group_entries(browser, &group));
    entries
}

pub(super) fn group_entries(browser: &BrowserWindow, group: &str) -> Vec<Entry> {
    let current = browser.tabs.group_color(group).unwrap_or_default();
    let colors = GroupColor::ALL.into_iter().map(|color| {
        let title = group.to_owned();
        Entry::item(color.name(), move |view, window, cx| {
            view.set_group_color(&title, color, window, cx)
        })
        .checked(color == current)
    });
    let (close, save, ungroup) = (group.to_owned(), group.to_owned(), group.to_owned());
    let (rename, first) = (
        group.to_owned(),
        browser.tabs.group_ids(group).first().copied(),
    );
    let private = browser.kind.is_private();
    vec![
        Entry::Submenu("Color", colors.collect()),
        Entry::item("Rename Group...", move |view, window, cx| {
            if let Some(first) = first {
                view.begin_input(Popup::RenameGroup(first), &rename, window, cx);
            }
        }),
        Separator,
        Entry::item("Close Group", move |view, window, cx| {
            view.close_group(&close, false, window, cx)
        }),
        Entry::item("Save and Close Group", move |view, window, cx| {
            view.close_group(&save, true, window, cx)
        })
        .enabled(!private),
        Entry::item("Ungroup", move |view, window, cx| {
            let ids = view.tabs.group_ids(&ungroup);
            view.ungroup_tabs(&ids, window, cx)
        }),
    ]
}
