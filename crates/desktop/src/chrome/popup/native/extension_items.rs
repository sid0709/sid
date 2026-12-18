//! The entries extensions added to the page's menu (`chrome.contextMenus`). Chromium makes them
//! and runs them: the engine keeps the entries, Sid draws them in its own menu, and the one the
//! person picks goes back to Chromium by its number (`Engine::run_page_menu_command`). Where the
//! page has no such entries, which is every page on stock CEF without extensions, nothing is added.

use std::{
    borrow::Cow,
    collections::HashSet,
    sync::{Mutex, OnceLock, PoisonError},
};

use browser_core::{PageMenuItem, TabId};

use super::{Entry, Item, Shortcut};

/// How many different submenu titles are remembered for the life of the program (see [`title`]).
const MAX_TITLES: usize = 256;
/// What a submenu is called when its title cannot be kept.
const FALLBACK_TITLE: &str = "Extension";

/// A separator and the entries for `items`, or nothing when there are none.
pub(super) fn entries(items: &[PageMenuItem], tab: TabId) -> Vec<Entry> {
    if items.is_empty() {
        return Vec::new();
    }
    let mut entries = vec![Entry::Separator];
    entries.extend(items.iter().map(|item| entry(item, tab)));
    entries
}

fn entry(item: &PageMenuItem, tab: TabId) -> Entry {
    match item {
        PageMenuItem::Separator => Entry::Separator,
        PageMenuItem::Submenu { label, items } => Entry::Submenu(
            title(label),
            items.iter().map(|item| entry(item, tab)).collect(),
        ),
        PageMenuItem::Command {
            command,
            label,
            enabled,
            checked,
        } => {
            let command = *command;
            // Built by hand, not by `Entry::item`, which would look the title up among Sid's own
            // menu words: what an extension writes is its own and is never translated.
            Entry::Item(Item {
                title: Cow::Owned(label.clone()),
                action: Some(Box::new(move |view, _window, cx| {
                    view.run_page_menu_command(tab, command, cx);
                })),
                shortcut: Shortcut::default(),
                enabled: *enabled,
                checked: *checked,
                icon: None,
                danger: false,
            })
        }
    }
}

/// A submenu's title as the menus take it: for as long as the program runs. A title is an
/// extension's name (or the text of an entry that has entries of its own, which may carry the
/// selected text), so the same few come back; each different one is kept once, up to
/// [`MAX_TITLES`], and later ones are called [`FALLBACK_TITLE`] rather than growing without end.
fn title(label: &str) -> &'static str {
    static KEPT: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut kept = KEPT
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    keep(&mut kept, label, MAX_TITLES)
}

/// `label` among the titles kept, which may hold `limit` of them.
fn keep(kept: &mut HashSet<&'static str>, label: &str, limit: usize) -> &'static str {
    if let Some(known) = kept.get(label) {
        return known;
    }
    if kept.len() >= limit {
        return FALLBACK_TITLE;
    }
    let title: &'static str = Box::leak(label.to_owned().into_boxed_str());
    kept.insert(title);
    title
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::popup::native::Item;

    fn tab() -> TabId {
        browser_core::Tabs::default().open(String::new())
    }

    fn command(number: i32, label: &str) -> PageMenuItem {
        PageMenuItem::Command {
            command: number,
            label: label.into(),
            enabled: true,
            checked: false,
        }
    }

    fn item(entry: &Entry) -> &Item {
        match entry {
            Entry::Item(item) => item,
            _ => panic!("not an item"),
        }
    }

    #[test]
    fn a_page_with_no_extension_entries_gets_nothing_added() {
        assert!(entries(&[], tab()).is_empty());
    }

    #[test]
    fn extension_entries_follow_a_separator_in_the_order_chromium_gave_them() {
        let items = [
            command(49_000, "One"),
            PageMenuItem::Separator,
            PageMenuItem::Command {
                command: 49_001,
                label: "Two".into(),
                enabled: false,
                checked: true,
            },
        ];
        let made = entries(&items, tab());
        assert_eq!(made.len(), 4);
        assert!(matches!(made[0], Entry::Separator));
        assert_eq!(item(&made[1]).title, "One");
        assert!(item(&made[1]).enabled && !item(&made[1]).checked);
        assert!(matches!(made[2], Entry::Separator));
        let two = item(&made[3]);
        assert_eq!(two.title, "Two");
        // A disabled entry has an action but does not run; the tick is Chromium's check state.
        assert!(!two.enabled && two.checked);
    }

    #[test]
    fn an_extension_with_several_entries_is_a_submenu_under_its_name() {
        let items = [PageMenuItem::Submenu {
            label: "Tab Tools".into(),
            items: vec![command(49_001, "Duplicate"), command(49_002, "Pin")],
        }];
        let made = entries(&items, tab());
        let Entry::Submenu(name, children) = &made[1] else {
            panic!("not a submenu");
        };
        assert_eq!(*name, "Tab Tools");
        assert_eq!(children.len(), 2);
        assert_eq!(item(&children[1]).title, "Pin");
        // The same title again is the same string, not another copy.
        assert!(std::ptr::eq(title("Tab Tools"), *name));
    }

    #[test]
    fn titles_are_remembered_up_to_a_limit_and_then_called_by_a_fixed_name() {
        let mut kept = HashSet::new();
        let first = keep(&mut kept, "first", 3);
        assert_eq!(first, "first");
        assert!(
            std::ptr::eq(first, keep(&mut kept, "first", 3)),
            "kept once"
        );
        keep(&mut kept, "second", 3);
        keep(&mut kept, "third", 3);
        assert_eq!(keep(&mut kept, "fourth", 3), FALLBACK_TITLE);
        assert_eq!(kept.len(), 3);
        // One that was kept before is still found when the table is full.
        assert_eq!(keep(&mut kept, "second", 3), "second");
    }
}
