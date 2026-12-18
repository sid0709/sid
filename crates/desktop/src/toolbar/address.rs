use browser_core::NEW_TAB;
use design_tokens::{Fills, Layer, Tokens, shadow, toolbar as bar};
use gpui::{
    BoxShadow, Context, Div, Focusable as _, FontWeight, SharedString, Stateful, Window, div,
    point, prelude::*, px, rgb, rgba,
};

use super::{chrome_button, round_button};
use crate::{
    chrome::{self, plain, popup::Popup},
    icons::{icon, site_icon},
    lively::Palette,
    window::BrowserWindow,
};

/// The address, as the canvas draws it: a pill 36 px tall on the toolbar, with the site's icon at
/// its start, the domain and the path, and the star and the link at its end.
pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let (tokens, fills) = (Tokens::of(palette.dark), Fills::of(palette.dark));
    let editing = browser.address.read(cx).focus_handle(cx).is_focused(window);
    let start = browser.shows_start_page();
    let accent = chrome::accent(palette);
    let mut pill = div()
        .id("omnibox")
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::Address, event.position, window, cx);
            }),
        )
        .w(px(width))
        .h(bar::ADDRESS_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(6.))
        .pr(px(6.))
        .rounded_full()
        .text_size(px(14.))
        .line_height(px(20.))
        .when(editing, |pill| {
            pill.bg(tokens.card).shadow(vec![
                BoxShadow {
                    color: rgba((accent << 8) | 0xd0).into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.5),
                },
                BoxShadow {
                    color: rgba((accent << 8) | 0x2e).into(),
                    offset: point(px(0.), px(2.)),
                    blur_radius: px(8.),
                    spread_radius: px(0.),
                },
            ])
        })
        .when(!editing, |pill| {
            pill.bg(fills.field).hover(move |style| {
                style.bg(fills.field_hover).shadow(shadow(&[Layer {
                    y: 0.,
                    blur: 0.,
                    spread: 1.,
                    color: tokens.hairline_control,
                }]))
            })
        })
        .child(if editing {
            div()
                .flex_none()
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .child(icon("search", 16., palette.ink))
                .into_any_element()
        } else {
            site_button(browser, start, palette, cx).into_any_element()
        });
    if editing {
        pill = pill.child(browser.address.clone());
    } else {
        pill = pill.child(
            div()
                .id("edit-address")
                .flex_1()
                .min_w_0()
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
                        round_button("bookmark-page", 28., palette, true)
                            .rounded_full()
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
                    chrome_button("link", 28., palette, true)
                        .rounded_full()
                        .on_click(cx.listener(|view, _, _, cx| view.copy_address(cx))),
                );
        }
    }
    pill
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
    round_button("site-info", 28., palette, true)
        .rounded_full()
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
