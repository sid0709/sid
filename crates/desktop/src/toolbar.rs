use browser_core::NavigationCommand;
use gpui::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::window::BrowserWindow;

pub(crate) fn button(id: &'static str, label: &'static str, enabled: bool) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(32.))
        .rounded(px(6.))
        .text_size(px(18.))
        .child(label)
        .text_color(rgb(if enabled { 0xe5ebf5 } else { 0x697989 }));
    if enabled {
        base.hover(|style| style.bg(rgb(0x39465a)))
    } else {
        base
    }
}

pub(crate) fn render(browser: &BrowserWindow, cx: &Context<BrowserWindow>) -> impl IntoElement {
    let state = browser
        .tabs
        .active()
        .map(|tab| tab.navigation)
        .unwrap_or_default();
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .px(px(8.))
        .h(px(46.))
        .bg(rgb(0x293446))
        .border_b_1()
        .border_color(rgb(0x3a4659))
        .child(button("back", "‹", state.can_go_back).on_click(cx.listener(
            move |view, _, _, _| {
                if state.can_go_back {
                    view.command(NavigationCommand::Back);
                }
            },
        )))
        .child(
            button("forward", "›", state.can_go_forward).on_click(cx.listener(
                move |view, _, _, _| {
                    if state.can_go_forward {
                        view.command(NavigationCommand::Forward);
                    }
                },
            )),
        )
        .child(
            button("reload", if state.loading { "×" } else { "↻" }, true).on_click(cx.listener(
                move |view, _, _, _| {
                    view.command(if state.loading {
                        NavigationCommand::Stop
                    } else {
                        NavigationCommand::Reload
                    });
                },
            )),
        )
        .child(browser.address.clone())
}
