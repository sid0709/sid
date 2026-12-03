use browser_core::NavigationCommand;
use gpui::{Context, Div, Stateful, div, prelude::*, px, rgb};

use crate::{
    icons::icon,
    lively::{ACCENT, LIGHT},
    window::BrowserWindow,
};

pub(crate) fn button(
    id: &'static str,
    glyph: &'static str,
    diameter: f32,
    icon_size: f32,
    color: u32,
    enabled: bool,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex_none()
        .size(px(diameter))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .child(icon(glyph, icon_size, color));
    if enabled {
        base.hover(|style| style.bg(rgb(LIGHT.line)))
    } else {
        base
    }
}

pub(crate) fn render(browser: &BrowserWindow, compact: bool, cx: &Context<BrowserWindow>) -> Div {
    let state = browser
        .tabs
        .active()
        .map(|tab| tab.navigation)
        .unwrap_or_default();
    let nav = div()
        .flex()
        .items_center()
        .gap(px(2.))
        .flex_none()
        .w(px(if compact { 106. } else { 161. }))
        .child(
            nav_button("back", state.can_go_back).on_click(cx.listener(move |view, _, _, _| {
                if state.can_go_back {
                    view.command(NavigationCommand::Back);
                }
            })),
        )
        .child(
            nav_button("forward", state.can_go_forward).on_click(cx.listener(
                move |view, _, _, _| {
                    if state.can_go_forward {
                        view.command(NavigationCommand::Forward);
                    }
                },
            )),
        )
        .child(
            button(
                "reload",
                if state.loading { "close" } else { "reload" },
                34.,
                16.,
                LIGHT.ink,
                true,
            )
            .on_click(cx.listener(move |view, _, _, _| {
                view.command(if state.loading {
                    NavigationCommand::Stop
                } else {
                    NavigationCommand::Reload
                })
            })),
        );
    let address = div()
        .flex_1()
        .min_w_0()
        .max_w(px(520.))
        .h(px(44.))
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(5.))
        .pr(px(10.))
        .rounded_full()
        .border_1()
        .border_color(rgb(LIGHT.line))
        .bg(rgb(LIGHT.surface))
        .shadow(LIGHT.address_lift())
        .child(
            div()
                .size(px(32.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(rgb(LIGHT.wash))
                .child(icon("controls", 14., LIGHT.ink)),
        )
        .child(browser.address.clone())
        .child(button("address-link", "link", 30., 16., LIGHT.ink, false))
        .child(button("address-star", "star", 30., 16., LIGHT.ink, false));
    let mut trailing = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(2.))
        .flex_none()
        .w(px(if compact { 34. } else { 161. }));
    if !compact {
        trailing = trailing
            .child(button(
                "extensions",
                "extension",
                34.,
                16.,
                LIGHT.ink,
                false,
            ))
            .child(button("site-shield", "shield", 34., 16., LIGHT.ink, false));
    }
    trailing = trailing.child(
        button(
            "sid-toggle",
            "panel",
            34.,
            22.,
            if browser.sidebar.open {
                ACCENT
            } else {
                LIGHT.muted
            },
            true,
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.sidebar.toggle();
            cx.notify();
        })),
    );
    if !compact {
        trailing = trailing.child(button("chrome-more", "menu", 34., 16., LIGHT.ink, false));
    }
    div()
        .w_full()
        .h(px(56.))
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(if compact { 6. } else { 14. }))
        .pl(px(12.))
        .pr(px(8.))
        .child(nav)
        .child(address)
        .child(trailing)
}

fn nav_button(glyph: &'static str, enabled: bool) -> Stateful<Div> {
    button(
        glyph,
        glyph,
        34.,
        16.,
        if enabled { LIGHT.ink } else { 0xb8b8b8 },
        enabled,
    )
}

pub(crate) fn bookmarks() -> impl IntoElement {
    let shortcuts = [
        ("G", "Google Translate", 0x3c7bea),
        ("▦", "Abliteration Console", 0x222222),
        ("T", "Taxi Driver Game", 0xf5b400),
    ];
    div()
        .id("bookmark-bar")
        .flex_none()
        .h(px(38.))
        .w_full()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .overflow_x_scroll()
        .children(shortcuts.map(|(initial, title, color)| {
            div()
                .h(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(7.))
                .px(px(8.))
                .rounded_full()
                .border_1()
                .border_color(rgb(LIGHT.line))
                .bg(rgb(LIGHT.surface))
                .text_size(px(12.))
                .child(
                    div()
                        .size(px(14.))
                        .rounded(px(4.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(color))
                        .text_color(rgb(0xffffff))
                        .text_size(px(9.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(initial),
                )
                .child(title)
        }))
}
