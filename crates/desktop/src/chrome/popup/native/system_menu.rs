//! A menu of these entries drawn by Windows, for a window too small to draw one of its own (the
//! sloth's), as AppKit draws it there on macOS (`appkit.rs`).

use platform_windows::popup_menu::{self, Item as Row};

use super::{Action, Entry};

/// Shows `entries` at the pointer for `window`, and answers what the chosen one does. It returns
/// when the menu is gone.
pub(super) fn show(window: isize, entries: Vec<Entry>) -> Option<Action> {
    let mut actions = Vec::new();
    let rows = rows(entries, &mut actions);
    match popup_menu::show(window, &rows) {
        Ok(chosen) => chosen.and_then(|index| actions.into_iter().nth(index).flatten()),
        Err(error) => {
            engine_cef::diagnostic("menu", &format!("system menu: {error}"));
            None
        }
    }
}

/// The rows of the system's menu; `actions` gets what each command does, in the order the menu
/// counts them.
fn rows(entries: Vec<Entry>, actions: &mut Vec<Option<Action>>) -> Vec<Row> {
    entries
        .into_iter()
        .map(|entry| match entry {
            Entry::Separator => Row::Separator,
            Entry::Submenu(title, children) => Row::Submenu {
                title: crate::locale::t(title).to_string(),
                items: rows(children, actions),
            },
            Entry::Item(item) => {
                actions.push(item.action);
                Row::Command {
                    title: item.title.into_owned(),
                    enabled: item.enabled,
                    checked: item.checked,
                }
            }
        })
        .collect()
}
