use browser_core::TabId;

use crate::window::BrowserWindow;

use super::Entry;

/// What a tab's menu offers for split views: to start one with the tab, which is done at once, with
/// the page in front when that can be shown beside it and with a new tab otherwise, or, when the
/// tab is in one, to separate its two tabs or to trade the sides they are on.
pub(super) fn split_entries(id: TabId, paired: bool, pinned: bool) -> Vec<Entry> {
    if paired {
        vec![
            Entry::item("Separate Split View", move |view, window, cx| {
                view.separate_split(id, window, cx)
            }),
            Entry::item("Swap Split View Sides", move |view, window, cx| {
                view.swap_split_sides(id, window, cx)
            }),
        ]
    } else {
        vec![
            Entry::item("Add Tab to New Split View", move |view, window, cx| {
                view.start_split(id, window, cx)
            })
            .enabled(!pinned),
        ]
    }
}

/// The menu of a split view, from the split view's button in the toolbar.
pub(in crate::chrome::popup::native) fn split_view(
    browser: &BrowserWindow,
    id: TabId,
) -> Vec<Entry> {
    let pinned = browser
        .tabs
        .iter()
        .find(|tab| tab.id == id)
        .is_none_or(|tab| tab.pinned);
    split_entries(id, browser.tabs.split_partner(id).is_some(), pinned)
}

/// What the menu of two picked tabs offers: to show the two together, the one that is first in the
/// strip on the left. It is there for exactly two tabs, and can be chosen when neither is pinned or
/// in a split view.
pub(super) fn picked_entries(browser: &BrowserWindow, ids: &[TabId]) -> Option<Entry> {
    let &[left, right] = ids else {
        return None;
    };
    Some(
        Entry::item("Add Tabs to New Split View", move |view, window, cx| {
            view.split_picked(left, right, window, cx)
        })
        .enabled(browser.tabs.can_pair(left, right)),
    )
}
