#[cfg(target_os = "macos")]
mod appkit;
mod fallback;

pub(super) use fallback::render;
mod annotations;
mod bookmarks;
mod collections;
mod extension_items;
mod extension_menu;
mod glyphs;
// The sloth's menu is the system's (macOS and Windows); its entries are tested on every host.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
mod hutchpet;
mod page;
mod send_tabs;
#[cfg(target_os = "windows")]
mod system_menu;
mod tab_groups;
mod tabs;
mod web_app;

use std::borrow::Cow;

use gpui::{Context, Window};

use crate::window::BrowserWindow;

use super::Popup;

/// Says in the diagnostics log that a menu opened, and how it ended, for the first few menus of a
/// run: what a right click led to is told by whether these lines are there, and how long the menu
/// was open.
#[cfg(target_os = "macos")]
fn note(what: &str) {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static LINES: AtomicUsize = AtomicUsize::new(0);
    if LINES.fetch_add(1, Ordering::Relaxed) < 200 {
        engine_cef::diagnostic("menu", what);
    }
}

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
    /// What the row shows in its column of icons when the window draws the menu itself, and
    /// whether it is drawn in red: the system's menus have neither.
    icon: Option<&'static str>,
    danger: bool,
}

#[derive(Default)]
struct Shortcut {
    key: &'static str,
    command: bool,
    shift: bool,
    option: bool,
}

impl Entry {
    fn item(
        title: impl Into<Cow<'static, str>>,
        action: impl FnOnce(&mut BrowserWindow, &mut Window, &mut Context<BrowserWindow>) + 'static,
    ) -> Self {
        Self::new(title, Some(Box::new(action)))
    }

    fn disabled(title: impl Into<Cow<'static, str>>) -> Self {
        Self::new(title, None).enabled(false)
    }

    fn new(title: impl Into<Cow<'static, str>>, action: Option<Action>) -> Self {
        let title = title.into();
        let (icon, danger) = (glyphs::of(&title), glyphs::is_destructive(&title));
        Self::Item(Item {
            title: crate::locale::menu_title(title),
            enabled: action.is_some(),
            action,
            shortcut: Shortcut::default(),
            checked: false,
            icon,
            danger,
        })
    }

    fn enabled(mut self, enabled: bool) -> Self {
        if let Self::Item(item) = &mut self {
            item.enabled = enabled && item.action.is_some();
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
                option: false,
            };
        }
        self
    }

    /// Adds ⌥ to the shortcut on macOS, where the key alone means something else.
    fn option_on_mac(mut self) -> Self {
        if let Self::Item(item) = &mut self {
            item.shortcut.option = cfg!(target_os = "macos");
        }
        self
    }
}

fn entries(
    browser: &BrowserWindow,
    popup: Popup,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Option<Vec<Entry>> {
    Some(match popup {
        Popup::Tab(id) => tabs::tab(browser, id, window),
        Popup::GroupMenu(id) => tab_groups::group_menu(browser, id),
        Popup::TabBar => tabs::bar(browser, window),
        Popup::BookmarkItem(index, child) => bookmarks::item(browser, index, child, cx),
        Popup::BookmarkBar => bookmarks::bar(browser, cx),
        Popup::Address => page::address(browser, window, cx),
        Popup::Page => page::web_page(browser),
        Popup::Share => send_tabs::sharing(browser),
        Popup::StartPage => page::start_page(),
        Popup::NavigationHistory(tab) => page::navigation_history(browser, tab),
        Popup::ExtensionMenu(index) => extension_menu::entries(browser, index),
        _ => return None,
    })
}

#[cfg(target_os = "macos")]
pub(crate) fn show(
    browser: &BrowserWindow,
    popup: Popup,
    position: gpui::Point<gpui::Pixels>,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> bool {
    // The menus of the tabs and of the strip are drawn by the window, as the canvas draws them,
    // not by the system.
    if popup.drawn_by_window() {
        return false;
    }
    let Some(entries) = entries(browser, popup, window, cx) else {
        return false;
    };
    let Some(anchor) = appkit::Anchor::new(window, position) else {
        note(&format!(
            "{popup:?}: the window gave no view to hang the menu from"
        ));
        return false;
    };
    note(&format!(
        "{popup:?}: a menu of {} entries opens at {:.0}, {:.0}",
        entries.len(),
        position.x.to_f64(),
        position.y.to_f64()
    ));
    if !entries.is_empty() {
        let bookmark = if let Popup::BookmarkItem(index, _) = popup {
            browser
                .profile
                .bookmarks
                .get(index)
                .cloned()
                .map(|item| (index, item))
        } else {
            None
        };
        let page_menu = popup == Popup::Page;
        // AppKit tracks menus in a nested event loop. Release GPUI's window borrow first.
        cx.spawn_in(window, async move |view, cx| {
            let shown = std::time::Instant::now();
            let chosen = anchor.show(entries);
            note(&format!(
                "{popup:?}: the menu closed after {} ms, an entry was chosen: {}",
                shown.elapsed().as_millis(),
                chosen.is_some()
            ));
            if let Some(action) = chosen {
                let _ = view.update_in(cx, |browser, window, cx| {
                    if browser.full_agent {
                        return;
                    }
                    browser.refresh_shared_profile(cx);
                    if let Some((index, original)) = bookmark
                        && browser.profile.bookmarks.get(index) != Some(&original)
                    {
                        browser.context_error(
                            "The bookmark changed",
                            "Open its menu again.",
                            window,
                            cx,
                        );
                        return;
                    }
                    action(browser, window, cx);
                });
            }
            // Whatever ended the page menu, Chromium is not left waiting on it: an entry of an
            // extension took its callback when it ran, and anything else lets it go here.
            if page_menu {
                let _ = view.update_in(cx, |browser, _window, _cx| {
                    browser.engine.cancel_page_menu();
                });
            }
        })
        .detach();
    }
    true
}

/// The HutchPet's menu (`hutchpet.rs`), drawn by the system at `position` in the sloth's own window, which is too
/// small to hold one; what is chosen runs on `target`, the browser window the sloth speaks for. False when it could
/// not open.
#[cfg(target_os = "macos")]
pub(crate) fn show_pet_menu<V: 'static>(
    target: gpui::WindowHandle<BrowserWindow>,
    position: gpui::Point<gpui::Pixels>,
    window: &Window,
    cx: &mut Context<V>,
) -> bool {
    let Some(pet) = target
        .read(cx)
        .ok()
        .map(|browser| browser.profile.preferences.hutchpet)
    else {
        return false;
    };
    let Some(anchor) = appkit::Anchor::new(window, position) else {
        note("HutchPet: the sloth's window gave no view to hang the menu from");
        return false;
    };
    let entries = hutchpet::entries(pet);
    // AppKit tracks menus in a nested event loop. Release GPUI's window borrow first.
    cx.spawn_in(window, async move |_, cx| {
        if let Some(action) = anchor.show(entries) {
            let _ = target.update(cx, |browser, window, cx| {
                browser.refresh_shared_profile(cx);
                action(browser, window, cx);
            });
        }
    })
    .detach();
    true
}

/// The HutchPet's menu (`hutchpet.rs`), drawn by the system at the pointer for the sloth's window; what is chosen
/// runs on `target`, the browser window the sloth speaks for. False when it could not open.
#[cfg(target_os = "windows")]
pub(crate) fn show_pet_menu<V: 'static>(
    target: gpui::WindowHandle<BrowserWindow>,
    _position: gpui::Point<gpui::Pixels>,
    window: &Window,
    cx: &mut Context<V>,
) -> bool {
    let Some(pet) = target
        .read(cx)
        .ok()
        .map(|browser| browser.profile.preferences.hutchpet)
    else {
        return false;
    };
    let Ok(sloth) = crate::app::hwnd::of(window) else {
        return false;
    };
    let entries = hutchpet::entries(pet);
    // The menu runs the thread's messages until it is closed: release GPUI's window borrow first.
    cx.spawn_in(window, async move |_, cx| {
        if let Some(action) = system_menu::show(sloth, entries) {
            let _ = target.update(cx, |browser, window, cx| {
                browser.refresh_shared_profile(cx);
                action(browser, window, cx);
            });
        }
    })
    .detach();
    true
}
