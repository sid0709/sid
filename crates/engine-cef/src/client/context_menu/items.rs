//! The entries that extensions add to a page's menu (`chrome.contextMenus`).
//!
//! In pages of Chrome style Chromium builds the menu itself, with the extensions' entries in it, and
//! CEF hands the finished model to `OnBeforeContextMenu` (CEF runs its observer last: see
//! `docs/engine-patches.md`, "Extension fidelity"). Sid draws its own menu, so it keeps only what
//! Sid cannot make: the entries whose command numbers are in the range Chromium gives extensions,
//! read into [`PageMenuItem`]s for Sid's menu. They are run by Chromium: the window's choice goes
//! back through the callback of `RunContextMenu` (`Events::hold_menu`), which makes Chromium run
//! `ExecuteCommand` for that number, as it does for its own menu.
//!
//! [`carry`] is the part that decides, on plain data; [`read`] and [`carry_extension_items`] are
//! the thin layer over CEF's `MenuModel`.

use browser_core::PageMenuItem;
use cef::{CefString, ImplMenuModel as _, MenuItemType, MenuModel};

/// The first command number Chromium gives an entry that an extension added
/// (`IDC_EXTENSIONS_CONTEXT_CUSTOM_FIRST`, `chrome/app/chrome_command_ids.h`) and the last one
/// (that plus `kMaxExtensionCustomCommands`, 1000, in
/// `chrome/browser/extensions/context_menu_matcher.cc`), as at Chromium 158.0.8127.108.
pub(super) const EXTENSION_FIRST: i32 = 49_000;
pub(super) const EXTENSION_LAST: i32 = 50_000;

/// How many levels of submenus are read: an extension's entries sit one level down (under the
/// extension's name), a little more is room for entries that have children of their own.
const MAX_DEPTH: usize = 4;

pub(crate) fn is_extension_command(command: i32) -> bool {
    (EXTENSION_FIRST..=EXTENSION_LAST).contains(&command)
}

/// What kind of entry a Chromium menu has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum RawKind {
    #[default]
    Command,
    Check,
    Radio,
    Separator,
    Submenu,
}

/// One entry of a Chromium menu model, as CEF reports it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Raw {
    pub kind: RawKind,
    pub command: i32,
    pub label: String,
    pub visible: bool,
    pub enabled: bool,
    pub checked: bool,
    /// The entries of a submenu.
    pub children: Vec<Raw>,
}

/// What [`carry`] made of a model's top level.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Carried {
    /// For each top-level entry of the model: whether it stays in Chromium's model (an extension's
    /// entry that is shown). Everything else is taken out, so that what is left is the extensions'
    /// and an empty model means there is nothing for Sid to ask Chromium to run.
    pub keep: Vec<bool>,
    /// What Sid's menu shows, in order.
    pub items: Vec<PageMenuItem>,
}

/// Picks the extensions' entries out of a model's top level. A top-level entry is an extension's
/// when its command number is in the extension range, which is also so for the parent entry of a
/// submenu that Chromium makes for an extension with several entries; the children of such a
/// submenu come along whatever their numbers. Separators between kept entries are kept in what
/// Sid shows (one at most, none at either end); entries that are not visible are left out.
pub(super) fn carry(top: &[Raw]) -> Carried {
    let mut carried = Carried::default();
    let mut separate = false;
    for entry in top {
        let item = match entry.kind {
            RawKind::Separator => {
                // Only a separator that follows something shown can separate it from what comes.
                separate = !carried.items.is_empty();
                carried.keep.push(false);
                continue;
            }
            _ if !is_extension_command(entry.command) => None,
            RawKind::Submenu => submenu(entry),
            RawKind::Command | RawKind::Check | RawKind::Radio => command(entry),
        };
        carried.keep.push(item.is_some());
        if let Some(item) = item {
            if separate {
                carried.items.push(PageMenuItem::Separator);
                separate = false;
            }
            carried.items.push(item);
        }
    }
    carried
}

fn command(entry: &Raw) -> Option<PageMenuItem> {
    let label = entry.label.trim();
    (entry.visible && !label.is_empty()).then(|| PageMenuItem::Command {
        command: entry.command,
        label: label.to_owned(),
        enabled: entry.enabled,
        checked: matches!(entry.kind, RawKind::Check | RawKind::Radio) && entry.checked,
    })
}

fn submenu(entry: &Raw) -> Option<PageMenuItem> {
    let label = entry.label.trim();
    let items = children(&entry.children);
    (entry.visible && !label.is_empty() && !items.is_empty()).then(|| PageMenuItem::Submenu {
        label: label.to_owned(),
        items,
    })
}

/// The entries of a submenu: the visible ones, with separators between them and not at the ends.
fn children(entries: &[Raw]) -> Vec<PageMenuItem> {
    let mut items = Vec::new();
    let mut separate = false;
    for entry in entries {
        let item = match entry.kind {
            RawKind::Separator => {
                separate = !items.is_empty();
                continue;
            }
            RawKind::Submenu => submenu(entry),
            RawKind::Command | RawKind::Check | RawKind::Radio => command(entry),
        };
        if let Some(item) = item {
            if separate {
                items.push(PageMenuItem::Separator);
                separate = false;
            }
            items.push(item);
        }
    }
    items
}

/// Reads a CEF menu model, `depth` levels of submenus down.
pub(super) fn read(model: &MenuModel, depth: usize) -> Vec<Raw> {
    (0..model.count())
        .map(|index| {
            let kind = model.type_at(index);
            let kind = if kind == MenuItemType::SEPARATOR {
                RawKind::Separator
            } else if kind == MenuItemType::SUBMENU {
                RawKind::Submenu
            } else if kind == MenuItemType::CHECK {
                RawKind::Check
            } else if kind == MenuItemType::RADIO {
                RawKind::Radio
            } else {
                RawKind::Command
            };
            let children = if kind == RawKind::Submenu && depth > 0 {
                model
                    .sub_menu_at(index)
                    .map(|submenu| read(&submenu, depth - 1))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            Raw {
                kind,
                command: model.command_id_at(index),
                label: CefString::from(&model.label_at(index)).to_string(),
                visible: model.is_visible_at(index) != 0,
                enabled: model.is_enabled_at(index) != 0,
                checked: model.is_checked_at(index) != 0,
                children,
            }
        })
        .collect()
}

/// Takes the extensions' entries out of what Chromium made and leaves them (and only them) in the
/// model: with no extension entry the model is emptied, as Sid always did, so that Chromium shows
/// nothing of its own; with some, the model is not empty, so Chromium asks the handler to run the
/// menu (`RunContextMenu`), which keeps the callback that runs the entry the person picks.
pub(super) fn carry_extension_items(model: &MenuModel) -> Vec<PageMenuItem> {
    let carried = carry(&read(model, MAX_DEPTH));
    if carried.items.is_empty() {
        model.clear();
        return Vec::new();
    }
    for (index, keep) in carried.keep.iter().enumerate().rev() {
        if !keep {
            model.remove_at(index);
        }
    }
    carried.items
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: i32 = EXTENSION_FIRST;

    fn item(command: i32, label: &str) -> Raw {
        Raw {
            command,
            label: label.into(),
            visible: true,
            enabled: true,
            ..Raw::default()
        }
    }

    fn separator() -> Raw {
        Raw {
            kind: RawKind::Separator,
            visible: true,
            enabled: true,
            command: -1,
            ..Raw::default()
        }
    }

    fn submenu_of(command: i32, label: &str, children: Vec<Raw>) -> Raw {
        Raw {
            kind: RawKind::Submenu,
            children,
            ..item(command, label)
        }
    }

    fn command_item(command: i32, label: &str) -> PageMenuItem {
        PageMenuItem::Command {
            command,
            label: label.into(),
            enabled: true,
            checked: false,
        }
    }

    #[test]
    fn the_range_is_chromiums_for_extension_entries_and_nothing_around_it() {
        assert!(is_extension_command(49_000));
        assert!(is_extension_command(49_001));
        assert!(is_extension_command(50_000));
        assert!(!is_extension_command(48_999));
        assert!(!is_extension_command(50_001));
        // Chromium's own entries: Back, Reload, Inspect, an entry of the page ("custom content"),
        // a spelling suggestion, a user entry of CEF's.
        for own in [
            33_000, 33_002, 40_300, 50_100, 47_000, 41_000, 26_500, 0, -1,
        ] {
            assert!(!is_extension_command(own), "{own}");
        }
    }

    #[test]
    fn only_the_extensions_entries_are_kept_and_shown() {
        let top = vec![
            item(33_000, "Back"),
            item(33_002, "Reload"),
            separator(),
            item(50_100, "Open link in new tab"),
            separator(),
            item(FIRST, "Bitwarden: Auto-fill"),
            item(FIRST + 1, "Look up \"abc\""),
            separator(),
            item(40_300, "Inspect"),
        ];
        let carried = carry(&top);
        assert_eq!(
            carried.keep,
            [false, false, false, false, false, true, true, false, false]
        );
        assert_eq!(
            carried.items,
            [
                command_item(FIRST, "Bitwarden: Auto-fill"),
                command_item(FIRST + 1, "Look up \"abc\"")
            ]
        );
    }

    #[test]
    fn a_menu_without_extension_entries_carries_nothing() {
        let top = vec![
            item(33_000, "Back"),
            separator(),
            submenu_of(41_000, "Spelling", vec![item(41_001, "word")]),
            item(40_300, "Inspect"),
        ];
        let carried = carry(&top);
        assert!(carried.items.is_empty());
        assert_eq!(carried.keep, [false; 4]);
        assert_eq!(carry(&[]), Carried::default());
    }

    #[test]
    fn extensions_are_separated_from_each_other_by_one_separator_and_not_at_the_ends() {
        let top = vec![
            separator(),
            separator(),
            item(FIRST, "One"),
            separator(),
            separator(),
            item(FIRST + 1, "Two"),
            separator(),
        ];
        let carried = carry(&top);
        assert_eq!(
            carried.items,
            [
                command_item(FIRST, "One"),
                PageMenuItem::Separator,
                command_item(FIRST + 1, "Two")
            ]
        );
        assert_eq!(
            carried.keep,
            [false, false, true, false, false, true, false],
            "separators are never kept in Chromium's model"
        );
    }

    #[test]
    fn an_extension_with_several_entries_is_a_submenu_under_its_name() {
        let top = vec![
            item(33_000, "Back"),
            submenu_of(
                FIRST,
                "  Tab Tools ",
                vec![
                    item(FIRST + 1, "Duplicate"),
                    separator(),
                    separator(),
                    Raw {
                        kind: RawKind::Check,
                        checked: true,
                        ..item(FIRST + 2, "Pinned")
                    },
                    Raw {
                        kind: RawKind::Radio,
                        checked: false,
                        enabled: false,
                        ..item(FIRST + 3, "Mode")
                    },
                    separator(),
                ],
            ),
        ];
        let carried = carry(&top);
        assert_eq!(carried.keep, [false, true]);
        assert_eq!(
            carried.items,
            [PageMenuItem::Submenu {
                label: "Tab Tools".into(),
                items: vec![
                    command_item(FIRST + 1, "Duplicate"),
                    PageMenuItem::Separator,
                    PageMenuItem::Command {
                        command: FIRST + 2,
                        label: "Pinned".into(),
                        enabled: true,
                        checked: true,
                    },
                    PageMenuItem::Command {
                        command: FIRST + 3,
                        label: "Mode".into(),
                        enabled: false,
                        checked: false,
                    },
                ],
            }]
        );
    }

    #[test]
    fn a_plain_entry_is_never_shown_checked_even_if_chromium_says_it_is() {
        let plain = Raw {
            checked: true,
            ..item(FIRST, "Plain")
        };
        let carried = carry(&[plain]);
        assert_eq!(carried.items, [command_item(FIRST, "Plain")]);
    }

    #[test]
    fn what_is_hidden_or_has_no_label_or_no_children_is_left_out_and_out_of_the_model() {
        let top = vec![
            Raw {
                visible: false,
                ..item(FIRST, "Hidden")
            },
            item(FIRST + 1, "   "),
            submenu_of(FIRST + 2, "Empty", vec![separator()]),
            submenu_of(
                FIRST + 3,
                "Hidden children",
                vec![Raw {
                    visible: false,
                    ..item(FIRST + 4, "x")
                }],
            ),
            Raw {
                visible: false,
                ..submenu_of(FIRST + 5, "Hidden menu", vec![item(FIRST + 6, "y")])
            },
            item(FIRST + 7, "Shown"),
        ];
        let carried = carry(&top);
        assert_eq!(carried.keep, [false, false, false, false, false, true]);
        assert_eq!(carried.items, [command_item(FIRST + 7, "Shown")]);
    }

    #[test]
    fn a_submenu_that_is_not_an_extensions_is_not_carried_even_with_extension_looking_children() {
        let top = vec![submenu_of(
            41_000,
            "Spelling",
            vec![item(FIRST, "looks like an extension's")],
        )];
        let carried = carry(&top);
        assert!(carried.items.is_empty());
        assert_eq!(carried.keep, [false]);
    }

    #[test]
    fn submenus_inside_submenus_stay_nested() {
        let top = vec![submenu_of(
            FIRST,
            "Outer",
            vec![
                item(FIRST + 1, "a"),
                submenu_of(FIRST + 2, "Inner", vec![item(FIRST + 3, "b")]),
            ],
        )];
        assert_eq!(
            carry(&top).items,
            [PageMenuItem::Submenu {
                label: "Outer".into(),
                items: vec![
                    command_item(FIRST + 1, "a"),
                    PageMenuItem::Submenu {
                        label: "Inner".into(),
                        items: vec![command_item(FIRST + 3, "b")],
                    },
                ],
            }]
        );
    }
}
