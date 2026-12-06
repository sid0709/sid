use browser_core::Tab;
use gpui::{Context, Div, FontWeight, Stateful, div, img, prelude::*, px, rgb};

use crate::{
    icons::icon,
    lively::{ACCENT, MEDIUM, Palette},
    locale::{phrase, t},
    window::BrowserWindow,
};

use super::{HELD, site_name, tip};

/// Stop: ink, apart from Sid's blue, so that it is never pressed for Send beside it.
pub(super) fn stop_button(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    div()
        .id("sid-stop")
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(palette.ink))
        .shadow(palette.button_lift(0x000000, 0.18))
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

/// Send: Sid's blue on its own shadow when there is a task to send; flat grey until then, so it
/// never looks pressable.
pub(super) fn send_button(
    palette: Palette,
    ready: bool,
    working: bool,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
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
        .rounded_full()
        .map(|button| {
            if ready {
                button
                    .bg(rgb(ACCENT))
                    .shadow(palette.button_lift(ACCENT, 0.30))
                    .cursor_pointer()
                    .child(icon("send", 15., 0xffffff))
                    .on_click(
                        cx.listener(|browser, _, window, cx| browser.submit_agent(window, cx)),
                    )
            } else {
                button
                    .bg(rgb(palette.hover()))
                    .opacity(HELD)
                    .child(icon("send", 15., palette.tertiary()).opacity(0.7))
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
                .rounded_full()
                .bg(if working {
                    palette.tint(0.10)
                } else {
                    rgb(palette.wash)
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
