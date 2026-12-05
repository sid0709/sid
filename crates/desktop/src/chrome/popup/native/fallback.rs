use std::{cell::RefCell, rc::Rc};

use gpui::{AnyElement, Context, Div, Window, div, prelude::*, px, rgb};

use crate::{lively::Palette, window::BrowserWindow};

use super::{Entry, Popup, entries};
use crate::chrome::popup::{menu_body, separator};

pub(in crate::chrome::popup) fn render(
    browser: &BrowserWindow,
    popup: Popup,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Option<Div> {
    let entries = entries(browser, popup, window, cx)?;
    Some(menu_body(palette).children(rows(entries, browser.context_submenu, palette, cx)))
}

fn rows(
    entries: Vec<Entry>,
    submenu: Option<&'static str>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            Entry::Separator => separator(palette).into_any_element(),
            Entry::Submenu(title, children) => {
                let expanded = submenu == Some(title);
                div()
                    .child(
                        label(
                            index,
                            format!(
                                "{} {}",
                                if expanded { "▾" } else { "▸" },
                                crate::locale::t(title)
                            ),
                            palette,
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(move |browser, _, _, cx| {
                            browser.context_submenu = (!expanded).then_some(title);
                            cx.notify();
                        })),
                    )
                    .when(expanded, |row| {
                        row.child(
                            div()
                                .ml(px(10.))
                                .children(rows(children, None, palette, cx)),
                        )
                    })
                    .into_any_element()
            }
            Entry::Item(item) => {
                let title = if item.checked {
                    format!("✓ {}", item.title)
                } else {
                    item.title.into_owned()
                };
                label(index, title, palette)
                    .when(!item.enabled, |row| row.opacity(0.4))
                    .when(item.enabled, |row| {
                        let action = Rc::new(RefCell::new(item.action));
                        row.cursor_pointer()
                            .on_click(cx.listener(move |browser, _, window, cx| {
                                let action = action.borrow_mut().take();
                                if let Some(action) = action {
                                    browser.dismiss_popup();
                                    action(browser, window, cx);
                                    cx.notify();
                                }
                            }))
                    })
                    .into_any_element()
            }
        })
        .collect()
}

fn label(index: usize, title: String, palette: Palette) -> gpui::Stateful<Div> {
    div()
        .id(("context-row", index))
        .flex()
        .items_center()
        .min_h(px(26.))
        .px(px(10.))
        .rounded(px(6.))
        .hover(move |style| style.bg(rgb(palette.wash)))
        .child(title)
}
