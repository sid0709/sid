use browser_core::NEW_TAB;
use design_tokens::{Fills, Layer, Tokens, shadow, toolbar as bar};
use gpui::{Context, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px, rgb};

use super::round_button_with;
use crate::{
    chrome::{plain, popup::Popup},
    icons::{icon, site_icon},
    lively::Palette,
    window::BrowserWindow,
};

/// Where the address is, which decides how it is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// On the plane under the strip of tabs: a field a little darker than the plane, a pill.
    Strip,
    /// On the frame, as the window's top row: a wash of white, a pill, of the width it is given.
    Row,
    /// On the frame beside the expanded sidebar: the wash of the row's, but filling the room the
    /// buttons leave, as the strip's does.
    Side,
}

/// The address, as the canvas draws it: a pill 36 px tall on the toolbar, with the site's icon at
/// its start, the domain and the path, and the star and the link at its end. It is not a field:
/// pressed, it opens the command bar, which has the field (`chrome/popup/command_bar.rs`).
pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    look: Look,
    palette: Palette,
    _window: &Window,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let (tokens, fills) = (Tokens::of(palette.dark), Fills::of(palette.dark));
    let start = browser.shows_start_page();
    let mut pill = div()
        .id("omnibox")
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::Address, event.position, window, cx);
            }),
        )
        .when(look == Look::Row, |pill| pill.w(px(width)))
        .h(bar::ADDRESS_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        // The canvas: the site's icon at 12 px, its name at 38 (6 + the 28 px button + 4), and the
        // link 4 px from the end.
        .gap(px(4.))
        .pl(px(6.))
        .pr(px(4.))
        .rounded(bar::ADDRESS_RADIUS)
        .text_size(px(14.))
        .line_height(px(20.))
        .when(look == Look::Strip, |pill| {
            pill.bg(fills.field).hover(move |style| {
                style.bg(fills.field_hover).shadow(shadow(&[Layer {
                    y: 0.,
                    blur: 0.,
                    spread: 1.,
                    color: tokens.hairline_control,
                }]))
            })
        })
        // On the frame the address is a wash of white, which only gets whiter under the pointer.
        .when(look != Look::Strip, |pill| {
            pill.bg(fills.tab_wash)
                .hover(move |style| style.bg(fills.field_hover))
        })
        .child(browser.popup_openers.mark(Popup::CommandBar))
        .child(site_button(browser, start, palette, cx))
        .child(
            div()
                .id("edit-address")
                .flex_1()
                .min_w_0()
                .mr(px(6.))
                .cursor(gpui::CursorStyle::IBeam)
                .flex()
                .items_center()
                .overflow_hidden()
                .on_click(cx.listener(|view, _, window, cx| view.focus_address(window, cx)))
                .children(address_label(browser, palette)),
        );
    if !start && width >= 215. {
        let bookmarked = browser
            .tabs
            .active()
            .is_some_and(|tab| browser.profile.is_bookmarked(&tab.address));
        pill = pill
            .when(!browser.kind.is_private(), |pill| {
                pill.child(
                    inner_button("bookmark-page", palette)
                        .child(icon(
                            if bookmarked { "star-fill" } else { "star" },
                            16.,
                            if bookmarked {
                                plain(tokens.waiting_dot)
                            } else {
                                palette.icon
                            },
                        ))
                        .on_click(cx.listener(|view, _, _, cx| view.toggle_bookmark(cx))),
                )
            })
            .child(
                inner_button("link", palette)
                    .ml(px(-2.))
                    .child(icon("link", 15., palette.icon))
                    .on_click(cx.listener(|view, _, _, cx| view.copy_address(cx))),
            );
    }
    pill
}

/// A button inside the address, 28 px, with the corners of the canvas's (7).
fn inner_button(id: &'static str, palette: Palette) -> Stateful<Div> {
    round_button_with(id, 28., bar::INNER_RADIUS.into(), palette, true)
}

/// The start of the address: the site's icon, which opens what the site is allowed and what the
/// connection is.
fn site_button(
    browser: &BrowserWindow,
    start: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tab = browser.tabs.active();
    let glyph = if start {
        icon("home", 16., palette.icon).into_any_element()
    } else if tab.is_some_and(|tab| tab.address.starts_with("sid://settings")) {
        icon("gear", 16., palette.icon).into_any_element()
    } else {
        match tab.and_then(|tab| browser.favicon(tab)) {
            Some(image) => gpui::img(image)
                .size(px(16.))
                .rounded(px(4.))
                .into_any_element(),
            None => site_icon(
                tab.map_or(NEW_TAB, |tab| tab.address.as_str()),
                16.,
                palette.icon,
                palette.dark,
            ),
        }
    };
    inner_button("site-info", palette)
        .child(glyph)
        .on_click(cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Site, window, cx)))
}

fn address_label(browser: &BrowserWindow, palette: Palette) -> Vec<Div> {
    let address = browser
        .tabs
        .active()
        .map_or(NEW_TAB, |tab| tab.address.as_str());
    if !browser.profile.show_full_urls
        && let Some(browser_core::Route::Page(page)) = browser_core::route(address)
        && page.host == "settings"
    {
        let label = match page.path.as_str() {
            "extensions" => "Extensions",
            "downloads/history" => "Downloads",
            "bookmarks" => "Bookmarks",
            "history" => "History",
            _ => "Settings",
        };
        return vec![
            div()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        ];
    }
    if address.starts_with("sid://") || (browser.profile.show_full_urls && address != NEW_TAB) {
        return vec![div().min_w_0().truncate().child(address.to_owned())];
    }
    let url = url::Url::parse(address).ok();
    let host = url.as_ref().and_then(url::Url::host_str);
    let mut labels = vec![
        div()
            .font_weight(FontWeight::MEDIUM)
            .truncate()
            .child(SharedString::from(
                host.unwrap_or("Start Page")
                    .trim_start_matches("www.")
                    .to_owned(),
            )),
    ];
    if let Some(url) = url.filter(|url| url.path() != "/" && url.scheme() != "about") {
        labels.push(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(rgb(palette.muted))
                .child(SharedString::from(url.path().to_owned())),
        );
    }
    labels
}
