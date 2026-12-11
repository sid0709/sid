//! The pieces of the panel's view that stand alone: the menu of earlier chats, a line of what a run
//! is doing, and the panel's two kinds of button.

use gpui::{Context, Div, IntoElement, div, prelude::*, px, rgb};

use crate::{
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

use super::super::{Sidebar, copy::copy_chat_button};

impl Sidebar {
    pub(super) fn history_menu(
        &self,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> impl IntoElement {
        palette
            .card()
            .id("sid-chat-history")
            .absolute()
            .right(px(9.))
            .top(px(45.))
            .w(px(236.))
            .max_h(px(290.))
            .overflow_y_scroll()
            .p(px(6.))
            .shadow(palette.panel_lift())
            .when(self.history.is_empty(), |menu| {
                menu.child(div().p(px(7.)).child(crate::locale::t("No previous chats")))
            })
            .children(self.history.iter().enumerate().map(|(index, chat)| {
                let id = chat.id.clone();
                div()
                    .id(("sid-old-chat", index))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .pl(px(8.))
                    .pr(px(3.))
                    .py(px(4.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(palette.wash)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(chat.title.clone()),
                    )
                    .child(copy_chat_button(
                        index,
                        self.copied_chat(index),
                        palette,
                        cx,
                    ))
                    .on_click(cx.listener(move |browser, _, _, cx| {
                        browser.sidebar.restore_chat(&id);
                        cx.notify();
                    }))
            }))
    }
}

/// A line of what a run is doing, behind a dot. Its words are drawn by the caller, so that they
/// can be selected with the rest of the conversation (`Words::text`).
pub(super) fn activity(palette: Palette, words: Div) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .text_color(rgb(palette.muted))
        .child(
            div()
                .flex_none()
                .pt(px(5.))
                .child(div().size(px(6.)).rounded_full().bg(rgb(ACCENT))),
        )
        .child(div().min_w_0().line_height(px(17.)).child(words))
}

pub(super) fn glyph_button(
    id: &'static str,
    glyph: &'static str,
    palette: Palette,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .size(px(30.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(palette.wash)))
        .child(icon(glyph, 15., palette.muted))
}

pub(in crate::sidebar) fn text_button(
    id: String,
    text: String,
    palette: Palette,
) -> gpui::Stateful<Div> {
    div()
        .id(gpui::SharedString::from(id))
        .px(px(10.))
        .py(px(5.))
        .rounded(px(7.))
        .bg(rgb(palette.canvas))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(palette.wash)))
        .child(text)
}
