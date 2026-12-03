use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::{toolbar, window::BrowserWindow};

pub(crate) fn render(browser: &BrowserWindow, cx: &Context<BrowserWindow>) -> impl IntoElement {
    let active = browser.tabs.active().map(|tab| tab.id);
    let tabs = browser.tabs.iter().enumerate().map(|(index, tab)| {
        let id = tab.id;
        let selected = Some(id) == active;
        div()
            .id(("tab", index))
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(31.))
            .flex_none()
            .w(px(163.))
            .px(px(9.))
            .rounded(px(7.))
            .bg(rgb(if selected { 0x344257 } else { 0x212a36 }))
            .text_color(rgb(if selected { 0xf2f5f9 } else { 0xb1bed0 }))
            .hover(|style| style.bg(rgb(0x3a495e)))
            .on_click(cx.listener(move |view, _, window, cx| view.activate(id, window, cx)))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .child(SharedString::from(tab.label().to_owned())),
            )
            .child(
                div()
                    .id(("close-tab", index))
                    .w(px(20.))
                    .h(px(20.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(15.))
                    .hover(|style| style.bg(rgb(0x526178)))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        cx.stop_propagation();
                        view.close(id, window, cx);
                    }))
                    .child("×"),
            )
    });
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(8.))
        .h(px(43.))
        .child(
            div()
                .id("tabs")
                .flex()
                .items_center()
                .gap(px(5.))
                .overflow_x_scroll()
                .flex_1()
                .children(tabs),
        )
        .child(
            toolbar::button("new-tab", "+", true)
                .on_click(cx.listener(|view, _, window, cx| view.new_tab(window, cx))),
        )
}
