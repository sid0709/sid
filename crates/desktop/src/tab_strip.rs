use gpui::{Context, Div, FontWeight, SharedString, WindowControlArea, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::LIGHT, toolbar, window::BrowserWindow};

pub(crate) fn render(browser: &BrowserWindow, cx: &Context<BrowserWindow>) -> Div {
    let active = browser.tabs.active().map(|tab| tab.id);
    let tabs = browser.tabs.iter().enumerate().map(|(index, tab)| {
        let id = tab.id;
        let is_active = Some(id) == active;
        let title = tab.label();
        let initial = title
            .chars()
            .next()
            .unwrap_or('S')
            .to_uppercase()
            .collect::<String>();
        let colors = [0x3c7bea, 0x1f2328, 0xf5b400];
        let mut control = div()
            .id(("tab", index))
            .flex_none()
            .w(px(210.))
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(12.))
            .text_size(px(13.))
            .text_color(rgb(if is_active { LIGHT.ink } else { LIGHT.muted }))
            .hover(|style| style.bg(rgb(if is_active { LIGHT.surface } else { LIGHT.wash })))
            .on_click(cx.listener(move |view, _, window, cx| view.activate(id, window, cx)))
            .child(
                div()
                    .size(px(16.))
                    .flex_none()
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xffffff))
                    .bg(rgb(colors[index % colors.len()]))
                    .child(SharedString::from(initial)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(SharedString::from(title.to_owned())),
            );
        if is_active {
            control = control.bg(rgb(LIGHT.surface)).shadow(LIGHT.tab_lift());
        }
        let close = toolbar::button("close-tab", "close", 20., 10., LIGHT.ink, true).on_click(
            cx.listener(move |view, _, window, cx| {
                cx.stop_propagation();
                view.close(id, window, cx);
            }),
        );
        control.child(if is_active { close } else { close.opacity(0.) })
    });
    let tabs = div()
        .id("live-tabs")
        .flex()
        .items_center()
        .gap(px(5.))
        .h_full()
        .min_w_0()
        .overflow_x_scroll()
        .pl(px(3.))
        .pr(px(4.))
        .children(tabs);
    let drag_area = div()
        .id("window-drag")
        .min_w(px(16.))
        .flex_1()
        .h_full()
        .window_control_area(WindowControlArea::Drag);
    let reserved = if cfg!(target_os = "macos") { 86. } else { 8. };
    div()
        .w_full()
        .h(px(44.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(5.))
        .pl(px(reserved))
        .pr(px(8.))
        .child(
            div()
                .id("home-tab")
                .size(px(30.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .hover(|s| s.bg(rgb(LIGHT.line)))
                .on_click(cx.listener(|view, _, window, cx| view.new_tab(window, cx)))
                .child(
                    div()
                        .size(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .bg(rgb(0x7a5af8))
                        .child(icon("home", 10., 0xffffff)),
                ),
        )
        .child(tabs)
        .child(
            toolbar::button("new-tab", "plus", 30., 14., LIGHT.ink, true)
                .on_click(cx.listener(|view, _, window, cx| view.new_tab(window, cx))),
        )
        .child(drag_area)
}
