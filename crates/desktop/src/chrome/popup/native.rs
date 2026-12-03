mod appkit;
mod bookmarks;
mod page;
mod tabs;

use std::borrow::Cow;

use gpui::{Context, Pixels, Point, Window};

use crate::window::BrowserWindow;

use super::Popup;

type Action = Box<dyn FnOnce(&mut BrowserWindow, &mut Window, &mut Context<BrowserWindow>)>;

enum Entry {
    Item(Item),
    Separator,
    Submenu(&'static str, Vec<Entry>),
}

struct Item {
    title: Cow<'static, str>,
    action: Option<Action>,
    shortcut: Shortcut,
    enabled: bool,
    checked: bool,
}

#[derive(Default)]
struct Shortcut {
    key: &'static str,
    command: bool,
    shift: bool,
}

impl Entry {
    fn item(
        title: impl Into<Cow<'static, str>>,
        action: impl FnOnce(&mut BrowserWindow, &mut Window, &mut Context<BrowserWindow>) + 'static,
    ) -> Self {
        Self::new(title, Some(Box::new(action)))
    }

    fn preview(title: impl Into<Cow<'static, str>>) -> Self {
        Self::new(title, None)
    }

    fn new(title: impl Into<Cow<'static, str>>, action: Option<Action>) -> Self {
        Self::Item(Item {
            title: title.into(),
            action,
            shortcut: Shortcut::default(),
            enabled: true,
            checked: false,
        })
    }

    fn enabled(mut self, enabled: bool) -> Self {
        if let Self::Item(item) = &mut self {
            item.enabled = enabled;
        }
        self
    }

    fn checked(mut self, checked: bool) -> Self {
        if let Self::Item(item) = &mut self {
            item.checked = checked;
        }
        self
    }

    fn shortcut(mut self, key: &'static str, command: bool, shift: bool) -> Self {
        if let Self::Item(item) = &mut self {
            item.shortcut = Shortcut {
                key,
                command,
                shift,
            };
        }
        self
    }
}

pub(crate) fn show(
    browser: &BrowserWindow,
    popup: Popup,
    position: Point<Pixels>,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> bool {
    let entries = match popup {
        Popup::Tab(id) => tabs::tab(browser, id, window),
        Popup::TabBar => tabs::bar(browser, window),
        Popup::BookmarkItem(index, child) => bookmarks::item(browser, index, child),
        Popup::BookmarkBar => bookmarks::bar(browser),
        Popup::Address => page::address(browser),
        Popup::Page => page::web_page(browser),
        Popup::StartPage => page::start_page(),
        _ => return false,
    };
    let Some(anchor) = appkit::Anchor::new(window, position) else {
        return false;
    };
    if !entries.is_empty() {
        // AppKit tracks menus in a nested event loop. Release GPUI's window borrow first.
        cx.spawn_in(window, async move |view, cx| {
            if let Some(action) = anchor.show(entries) {
                let _ = view.update_in(cx, |browser, window, cx| {
                    if !browser.full_agent {
                        action(browser, window, cx);
                    }
                });
            }
        })
        .detach();
    }
    true
}
