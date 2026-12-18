use browser_core::NEW_TAB;
use design_tokens::{Fills, Layer, Tokens, rail, shadow, toolbar as bar};
use gpui::{
    BoxShadow, Context, Div, Focusable as _, FontWeight, SharedString, Stateful, Window, div,
    point, prelude::*, px, rgb, rgba,
};

use super::{round_button, round_button_with};
use crate::{
    chrome::{self, plain, popup::Popup},
    icons::{icon, site_icon},
    lively::Palette,
    window::BrowserWindow,
};

/// Where the address is, which decides how it is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// On the plane under the strip of tabs: a field a little darker than the plane, a pill.
    Strip,
    /// On the frame, as the window's top row: a wash of white, a pill.
    Row,
    /// On the frame, in the sidebar: a wash of white, round at the corners rather than a pill,
    /// and the site's name only, as the room is small.
    Rail,
}

/// The address, as the canvas draws it: a pill 36 px tall on the toolbar, with the site's icon at
/// its start, the domain and the path, and the star and the link at its end.
pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    look: Look,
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
        .when(look != Look::Strip, |pill| pill.w(px(width)))
        .h(bar::ADDRESS_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        // The canvas: the site's icon at 12 px, its name at 38 (6 + the 28 px button + 4), and the
        // link 4 px from the end; the sidebar's address keeps its own room.
        .gap(px(if look == Look::Rail { 8. } else { 4. }))
        .pl(px(6.))
        .pr(px(if look == Look::Rail { 6. } else { 4. }))
        .when(look == Look::Rail, |pill| {
            pill.rounded(rail::ADDRESS_RADIUS)
        })
        .when(look != Look::Rail, |pill| pill.rounded(bar::ADDRESS_RADIUS))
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
        .when(!editing && look == Look::Strip, |pill| {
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
        .when(!editing && look != Look::Strip, |pill| {
            pill.bg(fills.tab_wash)
                .hover(move |style| style.bg(fills.field_hover))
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
            site_button(browser, start, look, palette, cx).into_any_element()
        });
    if editing {
        pill = pill.child(browser.address.clone());
    } else {
        pill = pill.child(
            div()
                .id("edit-address")
                .flex_1()
                .min_w_0()
                .when(look != Look::Rail, |text| text.mr(px(6.)))
                .cursor(gpui::CursorStyle::IBeam)
                .flex()
                .items_center()
                .overflow_hidden()
                .on_click(cx.listener(|view, _, window, cx| view.focus_address(window, cx)))
                .children(address_label(browser, palette, look != Look::Rail)),
        );
        if !start && width >= 215. {
            let bookmarked = browser
                .tabs
                .active()
                .is_some_and(|tab| browser.profile.is_bookmarked(&tab.address));
            pill = pill
                .when(!browser.kind.is_private(), |pill| {
                    pill.child(
                        inner_button("bookmark-page", look, palette)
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
                    inner_button("link", look, palette)
                        .when(look != Look::Rail, |button| button.ml(px(-2.)))
                        .child(icon("link", 15., palette.icon))
                        .on_click(cx.listener(|view, _, _, cx| view.copy_address(cx))),
                );
        }
    }
    pill
}

/// A button inside the address, 28 px: the corners of the canvas's (7) in the field under the strip,
/// and the sidebar's (8) in its narrower one.
fn inner_button(id: &'static str, look: Look, palette: Palette) -> Stateful<Div> {
    if look == Look::Rail {
        round_button(id, 28., palette, true)
    } else {
        round_button_with(id, 28., bar::INNER_RADIUS.into(), palette, true)
    }
}

/// The start of the address: the site's icon, which opens what the site is allowed and what the
/// connection is.
fn site_button(
    browser: &BrowserWindow,
    start: bool,
    look: Look,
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
    inner_button("site-info", look, palette)
        .child(glyph)
        .on_click(cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Site, window, cx)))
}

fn address_label(browser: &BrowserWindow, palette: Palette, with_path: bool) -> Vec<Div> {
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
    if let Some(url) = url.filter(|url| with_path && url.path() != "/" && url.scheme() != "about") {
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
