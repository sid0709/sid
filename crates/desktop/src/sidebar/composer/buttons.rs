use browser_core::Tab;
use design_tokens::{Tokens, radius};
use gpui::{Context, Div, FontWeight, Stateful, div, img, prelude::*, px, rgb};

use crate::{
    icons::icon,
    lively::{MEDIUM, Palette},
    locale::{phrase, t},
    window::BrowserWindow,
};

use super::{site_name, tip};

/// Stop: ink, apart from Sid's blue, so that it is never pressed for Send beside it.
pub(super) fn stop_button(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    div()
        .id("sid-stop")
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(32.))
        .bg(rgb(palette.ink))
        .cursor_pointer()
        .child(
            div()
                .size(px(10.))
                .rounded(px(2.5))
                .bg(rgb(palette.surface)),
        )
        .tooltip(tip(t("Stop Sid"), palette))
        .on_click(cx.listener(|browser, _, _, cx| browser.stop_agent(t("Stopped."), cx)))
}

/// Send: ink when there is a task to send; pale until then, so that it never looks pressable.
pub(super) fn send_button(
    palette: Palette,
    ready: bool,
    working: bool,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let help = if working {
        t("Send to Sid while it works")
    } else {
        t("Send")
    };
    div()
        .id("sid-send")
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(32.))
        .child(icon("send", 15., palette.surface))
        .map(|button| {
            if ready {
                button
                    .bg(tokens.primary)
                    .cursor_pointer()
                    .hover(move |style| style.bg(tokens.primary_hover))
                    .on_click(
                        cx.listener(|browser, _, window, cx| browser.submit_agent(window, cx)),
                    )
            } else {
                button.bg(tokens.primary_disabled)
            }
        })
        .tooltip(tip(help, palette))
}

/// The tab a task goes to, by its site; none for a page that is not of the web.
pub(super) fn tab_chip(
    browser: &BrowserWindow,
    tab: &Tab,
    working: bool,
    palette: Palette,
) -> Option<Div> {
    let site = site_name(&tab.address)?;
    let mark = match browser.favicon(tab) {
        Some(image) => img(image)
            .size(px(14.))
            .flex_none()
            .rounded(px(3.))
            .into_any_element(),
        None => div()
            .size(px(14.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(rgb(palette.ink))
            .text_color(rgb(palette.surface))
            .text_size(px(8.))
            .font_weight(FontWeight::EXTRA_BOLD)
            .child(
                site.chars()
                    .next()
                    .map(|first| first.to_uppercase().to_string())
                    .unwrap_or_default(),
            )
            .into_any_element(),
    };
    let help = if tab.title.is_empty() {
        tab.address.clone()
    } else {
        tab.title.clone()
    };
    let label = if working {
        phrase("Working in {}", &[&site])
    } else {
        site
    };
    Some(
        div().flex().child(
            div()
                .id("sid-tab-chip")
                .h(px(24.))
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .pl(px(6.))
                .pr(px(9.))
                .rounded(radius::button(24.))
                .bg(if working {
                    Tokens::of(palette.dark).link_wash
                } else {
                    Tokens::of(palette.dark).fill_chip
                })
                .child(mark)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(MEDIUM)
                        .text_color(rgb(palette.ink))
                        .child(label),
                )
                .tooltip(tip(help, palette)),
        ),
    )
}
