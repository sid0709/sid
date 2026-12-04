use browser_core::NEW_TAB;
use gpui::{
    Context, Div, Focusable as _, FontWeight, SharedString, Stateful, Window, div, prelude::*, px,
    rgb,
};

use super::{chrome_button, round_button};
use crate::{
    chrome::{self, popup::Popup},
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let editing = browser.address.read(cx).focus_handle(cx).is_focused(window);
    let start = browser.shows_start_page();
    let accent = chrome::accent(palette);
    let ask_reveal = if browser.kind.is_private() {
        0.
    } else {
        1. - browser.sidebar.motion().0
    };
    let mut pill = div()
        .id("omnibox")
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::Address, event.position, window, cx);
            }),
        )
        .w(px(width))
        .h(px(44.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(6.))
        .pr(px(if width < 250. {
            9.
        } else {
            9. - 4. * ask_reveal
        }))
        .rounded_full()
        .border_1()
        .border_color(rgb(if editing { accent } else { palette.outline }))
        .bg(rgb(if editing {
            palette.surface
        } else {
            palette.plate
        }))
        .text_size(px(14.))
        .line_height(px(17.))
        .shadow(if editing {
            vec![chrome::shadow(0., 0., 0x8faaff38)]
        } else {
            palette.address_lift()
        })
        .child(if editing {
            round_button("address-search-icon", 32., palette, false).child(icon(
                "search",
                14.,
                palette.ink,
            ))
        } else {
            let glyph = if start {
                "home"
            } else if browser
                .tabs
                .active()
                .is_some_and(|tab| tab.address.starts_with("sid://settings"))
            {
                "gear"
            } else {
                "controls"
            };
            chrome_button(glyph, 32., palette, true).on_click(
                cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Site, window, cx)),
            )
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
                .gap(px(6.))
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
                .child(
                    chrome_button("link", 30., palette, true)
                        .on_click(cx.listener(|view, _, _, cx| view.copy_address(cx))),
                )
                .when(!browser.kind.is_private(), |pill| {
                    pill.child(
                        round_button("bookmark-page", 30., palette, true)
                            .child(icon(
                                if bookmarked { "star-fill" } else { "star" },
                                14.,
                                if bookmarked { accent } else { palette.ink },
                            ))
                            .on_click(cx.listener(|view, _, _, cx| view.toggle_bookmark(cx))),
                    )
                });
        }
    }
    if ask_reveal > 0. && width >= 250. {
        let button_width = if cfg!(target_os = "macos") { 98. } else { 112. };
        pill = pill.child(
            div()
                .h(px(34.))
                .w(px(button_width * ask_reveal))
                .flex_none()
                .when(ask_reveal < 1., |clip| {
                    clip.overflow_hidden().opacity(ask_reveal)
                })
                .child(ask(button_width, palette, cx)),
        );
    }
    pill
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
                .font_weight(FontWeight::SEMIBOLD)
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
            .font_weight(FontWeight::SEMIBOLD)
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

fn ask(width: f32, palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    div()
        .id("ask-sid")
        .w(px(width))
        .h(px(34.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(7.))
        .pl(px(10.))
        .pr(px(13.))
        .rounded_full()
        .bg(rgb(ACCENT))
        .text_color(rgb(0xffffff))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(if palette.dark { 0x385fdf } else { 0x365fdf })))
        .child(icon("sid-mark", 18., 0xffffff))
        .child("Ask")
        .child(
            div()
                .text_size(px(11.5))
                .opacity(0.9)
                .child(if cfg!(target_os = "macos") {
                    "⌘K"
                } else {
                    "Ctrl K"
                }),
        )
        .on_click(cx.listener(|browser, _, window, cx| browser.ask_from_toolbar(window, cx)))
}
