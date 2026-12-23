//! The context menus the window draws itself, as the canvas draws its menus (`.pop`): rows 34 high
//! with an icon in a column of 16, the label, and at the end the keys that do the same; a hairline
//! between groups; what ends something for good in red. The menus of the tabs and of the strip are
//! drawn here on every system, the others where the system has no menu of its own to give.

use std::{cell::RefCell, rc::Rc};

use design_tokens::{Tokens, popup as measure};
use gpui::{AnyElement, Context, Div, SharedString, Window, div, prelude::*, px, rgb};

use super::{Entry, Item, Popup, Shortcut, entries};
#[cfg(target_os = "windows")]
use crate::chrome::popup::toolbar::InBrowserWindow;
use crate::chrome::popup::{look, menu_body, separator};
use crate::{icons::icon, lively::Palette, window::BrowserWindow};

pub(in crate::chrome::popup) fn render(
    browser: &BrowserWindow,
    popup: Popup,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Option<Div> {
    let entries = entries(browser, popup, window, cx)?;
    Some(
        menu_body(palette)
            .children(heading(browser, popup).map(|text| look::title(text, palette)))
            .children(rows(entries, browser.context_submenu, palette, cx)),
    )
}

/// What a menu is about, over its rows, as the canvas names the tab a menu is of: the tab's name,
/// or the group's.
fn heading(browser: &BrowserWindow, popup: Popup) -> Option<String> {
    let tab = |id| browser.tabs.iter().find(|tab| tab.id == id);
    match popup {
        Popup::Tab(id) => tab(id).map(|tab| tab.label().to_owned()),
        Popup::GroupMenu(id) => tab(id).and_then(|tab| tab.group.clone()),
        _ => None,
    }
}

fn rows(
    entries: Vec<Entry>,
    submenu: Option<&'static str>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    // Windows: these menus stand in panels of their own too, and their rows act on the browser window.
    #[cfg(target_os = "windows")]
    let cx = &InBrowserWindow(cx);
    entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            Entry::Separator => separator(palette).into_any_element(),
            Entry::Submenu(title, children) => {
                let expanded = submenu == Some(title);
                div()
                    .child(
                        look::actionable(look::frame(("context-row", index)), palette)
                            .child(column(super::glyphs::of(title), false, palette))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(crate::locale::t(title)),
                            )
                            .child(icon(
                                if expanded {
                                    "menu-chevron-down"
                                } else {
                                    "menu-chevron"
                                },
                                12.,
                                palette.subtle,
                            ))
                            .on_click(cx.listener(move |browser, _, _, cx| {
                                browser.context_submenu = (!expanded).then_some(title);
                                cx.notify();
                            })),
                    )
                    .when(expanded, |row| {
                        row.child(
                            div()
                                .ml(px(26.))
                                .children(rows(children, None, palette, cx)),
                        )
                    })
                    .into_any_element()
            }
            Entry::Item(item) => item_row(index, item, palette, cx),
        })
        .collect()
}

/// A row that does something, or would if it could: its icon (a tick when it is chosen), its
/// words, and the keys that do the same.
fn item_row(index: usize, item: Item, palette: Palette, cx: &Context<BrowserWindow>) -> AnyElement {
    #[cfg(target_os = "windows")]
    let cx = &InBrowserWindow(cx);
    let tokens = Tokens::of(palette.dark);
    let glyph = if item.checked {
        Some("menu-check")
    } else {
        item.icon
    };
    let keys = keys_of(&item.shortcut);
    let row = look::frame(("context-row", index))
        .child(column(glyph, item.danger, palette))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(item.title.into_owned())),
        )
        .children(keys.map(|keys| {
            div()
                .flex_none()
                .text_size(px(12.))
                .text_color(rgb(palette.subtle))
                .child(keys)
        }))
        .when(item.danger, |row| row.text_color(tokens.error));
    if !item.enabled {
        return row.opacity(0.48).into_any_element();
    }
    let action = Rc::new(RefCell::new(item.action));
    look::actionable(row, palette)
        .on_click(cx.listener(move |browser, _, window, cx| {
            let action = action.borrow_mut().take();
            if let Some(action) = action {
                browser.dismiss_popup();
                action(browser, window, cx);
                cx.notify();
            }
        }))
        .into_any_element()
}

/// The column of 16 that a row keeps for its icon, which is empty when it has none, so that the
/// words of the rows line up.
fn column(glyph: Option<&'static str>, danger: bool, palette: Palette) -> Div {
    let ink = if danger {
        crate::chrome::plain(Tokens::of(palette.dark).error)
    } else {
        palette.icon
    };
    let column = div()
        .flex_none()
        .w(measure::ICON_COLUMN)
        .flex()
        .items_center()
        .justify_center();
    match glyph {
        Some(name) => column.child(icon(name, measure::ICON, ink)),
        None => column,
    }
}

/// The keys of a row as the Mac names them, in the order it does: ⌥ ⇧ ⌘ and the key. None for a
/// row without keys, or whose key is not a letter or a digit.
fn keys_of(shortcut: &Shortcut) -> Option<String> {
    let mut chars = shortcut.key.chars();
    let key = chars.next().filter(char::is_ascii_alphanumeric)?;
    if chars.next().is_some() {
        return None;
    }
    let mut keys = String::new();
    if shortcut.option {
        keys.push('⌥');
    }
    if shortcut.shift {
        keys.push('⇧');
    }
    if shortcut.command {
        keys.push('⌘');
    }
    keys.push(key.to_ascii_uppercase());
    Some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_of_a_row_are_written_as_the_mac_writes_them() {
        let shortcut = |key, command, shift, option| Shortcut {
            key,
            command,
            shift,
            option,
        };
        assert_eq!(
            keys_of(&shortcut("t", true, false, false)).as_deref(),
            Some("⌘T")
        );
        assert_eq!(
            keys_of(&shortcut("n", true, true, false)).as_deref(),
            Some("⇧⌘N")
        );
        assert_eq!(
            keys_of(&shortcut("l", true, false, true)).as_deref(),
            Some("⌥⌘L")
        );
        // No key, or one that is not a letter or a digit, is not written.
        assert_eq!(keys_of(&Shortcut::default()), None);
        assert_eq!(keys_of(&shortcut("\u{8}", true, false, false)), None);
    }
}
