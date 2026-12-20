//! The browser menu behind the ⋮ button, drawn as the canvas draws it: the profile on top, then
//! groups of rows with a hairline between them. Every row the menu has had is here; the canvas
//! gives the way they are set out.

use browser_core::NEW_TAB;
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{chrome::popup::look, icons::icon, lively::Palette, window::BrowserWindow};

use super::{
    Popup,
    avatar::profile_avatar,
    page::{layout_row, page_tools, tab_rows, theme_row, zoom_row},
    rows::{actionable, hint, keys, menu_row, popup_row},
};

pub(in crate::chrome::popup) fn browser_menu(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    look::menu_body(palette)
        .child(profile_row(browser, palette, cx))
        .child(look::separator(palette))
        .child(new_rows(palette, cx))
        .child(look::separator(palette))
        .child(place_rows(palette, cx))
        .child(look::separator(palette))
        .child(zoom_row(browser, palette, cx))
        .child(layout_row(browser, palette, cx))
        .children(theme_row(browser, palette, cx))
        .child(look::separator(palette))
        .child(tab_rows(browser, palette, cx))
        .child(look::separator(palette))
        .child(page_tools(browser, palette, cx))
        .child(look::separator(palette))
        .child(browser_rows(palette, cx))
}

/// The profile this window is in, with the state of its sync: a press opens the profile's card.
fn profile_row(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let name = browser.profile_name(cx);
    actionable(
        div()
            .id("profile-row")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(10.))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(profile_avatar(30., 11., browser.profile_id, &name, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(sync_line(browser, palette)),
            )
            .child(
                div()
                    .flex_none()
                    .child(icon("menu-chevron-soft", 14., palette.subtle)),
            ),
        palette,
    )
    .on_click(super::listen(cx, |view, _, window, cx| {
        view.toggle_popup(Popup::Profile, window, cx)
    }))
}

/// What the profile's row says under its name: whether its sync is on, in the green of what is
/// well, or why there is none to say.
fn sync_line(browser: &BrowserWindow, palette: Palette) -> Div {
    let line = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(rgb(palette.subtle));
    if !browser.account_available() {
        return line.child(match browser.profile_id {
            Some(0) => "The agent works in this profile",
            Some(_) => "This window’s profile",
            None => "This session is temporary",
        });
    }
    if browser.signed_in_account().is_none() {
        return line.child("Not signed in");
    }
    if !browser.profile.preferences.account.syncs_anything() {
        return line.child("Sync is off");
    }
    let green = if palette.dark { 0x63D182 } else { 0x0D8626 };
    line.text_color(rgb(green))
        .child(icon("menu-sync-check", 11., green))
        .child("Sync is on")
}

/// A new tab, a new window, a new private window.
fn new_rows(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .child(
            actionable(
                menu_row("new-tab", "menu-new-tab", "New tab", palette)
                    .child(hint(keys("⌘T", "Ctrl+T"), palette)),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.request_new_tab(window, cx)
            })),
        )
        .child(
            actionable(
                menu_row("new-window", "menu-new-window", "New window", palette)
                    .child(hint(keys("⌘N", "Ctrl+N"), palette)),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.open_new_window(view.kind.regular(), window, cx)
            })),
        )
        .child(
            actionable(
                menu_row("incognito", "menu-private", "New private window", palette)
                    .child(hint(keys("⇧⌘N", "Ctrl+Shift+N"), palette)),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.open_new_window(view.kind.incognito(), window, cx)
            })),
        )
}

/// The places the browser keeps what it holds: the start page, the history, the downloads, the
/// bookmarks and the collections, the reading list, and the extensions.
fn place_rows(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .child(
            actionable(
                menu_row("start-page", "menu-home", "Start page", palette),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.open_url(NEW_TAB.into(), false, window, cx)
            })),
        )
        .child(
            builtin_row(
                "history",
                "menu-history",
                "History",
                "sid://settings/history",
                palette,
                cx,
            )
            .child(hint(keys("⌘Y", "Ctrl+Y"), palette)),
        )
        .children(
            [
                (
                    "downloads",
                    "menu-download",
                    "Downloads",
                    "sid://settings/downloads/history",
                ),
                (
                    "bookmarks",
                    "menu-bookmark",
                    "Bookmarks",
                    "sid://settings/bookmarks",
                ),
                (
                    "collections",
                    "menu-collections",
                    "Collections",
                    "sid://settings/collections",
                ),
            ]
            .map(|(id, glyph, label, address)| builtin_row(id, glyph, label, address, palette, cx)),
        )
        .child(popup_row(
            "reading-list",
            "menu-reading",
            "Reading list",
            Popup::ReadingList,
            palette,
            cx,
        ))
        .child(popup_row(
            "extensions",
            "menu-extension",
            "Extensions",
            Popup::Extensions,
            palette,
            cx,
        ))
}

/// Settings, and what the browser says of itself.
fn browser_rows(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .child(
            builtin_row(
                "settings",
                "menu-settings",
                "Settings",
                "sid://settings",
                palette,
                cx,
            )
            .child(hint(keys("⌘,", "Ctrl+,"), palette)),
        )
        .child(builtin_row(
            "about-sid",
            "menu-info",
            "About Sid",
            "sid://settings/help",
            palette,
            cx,
        ))
}

/// A row that opens one of the browser's own pages.
fn builtin_row(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    address: &'static str,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    actionable(menu_row(id, glyph, label, palette), palette)
        .on_click(super::listen(cx, move |view, _, window, cx| {
            view.open_builtin(address, window, cx)
        }))
}
