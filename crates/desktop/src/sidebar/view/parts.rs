//! The pieces of the panel's view that stand alone: the menu of earlier chats, a line of what a run
//! is doing, and the panel's text button.

use design_tokens::{Tokens, agent, menu, radius, shadow};
use gpui::{Context, Div, ElementId, FontWeight, IntoElement, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::KeepsPress,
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
        let tokens = Tokens::of(palette.dark);
        div()
            .id("sid-chat-history")
            .absolute()
            .right(px(8.))
            .top(agent::HEADER_HEIGHT - px(4.))
            .w(px(260.))
            .max_h(menu::LIST_MAX_HEIGHT)
            .overflow_y_scroll()
            .p(menu::LIST_PAD)
            .rounded(radius::FIELD)
            .bg(tokens.card)
            .border_1()
            .border_color(tokens.hairline_card)
            .shadow(shadow(tokens.shadow_pop))
            // It hangs over the foot of the header, which would move the window by a press on it.
            .keeps_press()
            .when(self.history.is_empty(), |menu| {
                menu.child(
                    div()
                        .h(menu::ITEM_HEIGHT)
                        .px(menu::ITEM_PAD_X)
                        .flex()
                        .items_center()
                        .text_color(tokens.ink_secondary)
                        .child(crate::locale::t("No previous chats")),
                )
            })
            .children(self.history.iter().enumerate().map(|(index, chat)| {
                let id = chat.id.clone();
                div()
                    .id(("sid-old-chat", index))
                    .h(menu::ITEM_HEIGHT)
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .pl(menu::ITEM_PAD_X)
                    .pr(px(3.))
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .hover(move |style| style.bg(tokens.fill_hover))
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
        .gap(px(10.))
        .text_size(px(13.))
        .text_color(Tokens::of(palette.dark).ink_secondary)
        .child(
            div()
                .flex_none()
                .pt(px(7.))
                .child(div().size(px(6.)).rounded_full().bg(rgb(ACCENT))),
        )
        .child(div().min_w_0().line_height(px(20.)).child(words))
}

/// A button with words, on the panel's flow: the control's own line, and a wash under the pointer.
pub(in crate::sidebar) fn text_button(
    id: String,
    text: String,
    palette: Palette,
) -> gpui::Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    div()
        .id(gpui::SharedString::from(id))
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(radius::button(30.))
        .border_1()
        .border_color(tokens.hairline_strong)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |style| style.bg(tokens.hover_ghost))
        .child(text)
        .keeps_press()
}

/// A way to begin in an empty chat: a tile with a mark, and the words that go to the field.
pub(super) fn suggestion(
    id: ElementId,
    glyph: &'static str,
    words: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    div()
        .id(id)
        .w_full()
        .min_h(px(52.))
        .px(px(12.))
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(radius::FIELD)
        .border_1()
        .border_color(tokens.hairline_card)
        .cursor_pointer()
        .hover(move |style| style.bg(tokens.hover_ghost))
        .keeps_press()
        .child(
            div()
                .flex_none()
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.))
                .bg(tokens.fill_chip)
                .child(icon(glyph, 16., palette.ink)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .child(words),
        )
}
