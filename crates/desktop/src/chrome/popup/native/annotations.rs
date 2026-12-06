//! "Highlight Selection" in the page menu, for text selected on a page: a colour to highlight it
//! with, a note to write with it, and a way to the page of highlights. A private window keeps no
//! highlights, so its menu has none.

use browser_core::{HighlightColor, annotation_key};

use crate::window::BrowserWindow;

use super::Entry;

pub(super) fn entries(browser: &BrowserWindow) -> Vec<Entry> {
    let selection = browser.page_menu.selection.trim();
    let on_a_page = browser
        .tabs
        .active()
        .is_some_and(|tab| annotation_key(&tab.address).is_some());
    if browser.kind.is_private() || selection.is_empty() || !on_a_page {
        return Vec::new();
    }
    let mut children: Vec<Entry> = HighlightColor::OPTIONS
        .iter()
        .map(|(color, _, label)| {
            let (color, text) = (*color, selection.to_owned());
            Entry::item(*label, move |view, window, cx| {
                view.close_popup(window, cx);
                view.highlight_selection(color, false, text, window, cx);
            })
        })
        .collect();
    let text = selection.to_owned();
    children.extend([
        Entry::Separator,
        Entry::item("Highlight with a Note…", move |view, window, cx| {
            view.close_popup(window, cx);
            view.highlight_selection(HighlightColor::Yellow, true, text, window, cx);
        }),
        Entry::item("Show Highlights", |view, window, cx| {
            view.open_builtin("sid://settings/annotations", window, cx);
        }),
    ]);
    vec![Entry::Submenu("Highlight Selection", children)]
}
