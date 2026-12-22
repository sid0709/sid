//! An empty chat: what the panel is for, and ways to begin (`sent.rs` has what a press on one puts in the field).

use design_tokens::Tokens;
use gpui::{Context, Div, Focusable as _, FontWeight, div, prelude::*, px};

use super::{
    super::{Sidebar, sent},
    parts::suggestion,
};
use crate::{chrome::KeepsPress, lively::Palette, window::BrowserWindow};

impl Sidebar {
    pub(super) fn empty_chat(
        &self,
        flow: Div,
        browser: &BrowserWindow,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let tokens = Tokens::of(palette.dark);
        flow.child(
            div()
                .keeps_press()
                .flex()
                .flex_col()
                .gap(px(6.))
                .px(px(2.))
                .pt(px(6.))
                .pb(px(2.))
                .child(
                    div()
                        .text_size(px(20.))
                        .line_height(px(28.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(crate::locale::t("What should I do in this tab?")),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(tokens.ink_secondary)
                        .child(crate::locale::t(
                            "Watch Sid work on the page and stop it anytime.",
                        )),
                ),
        )
        .child(
            div().flex().flex_col().gap(px(6.)).children(
                sent::suggestions(browser.kind.is_private())
                    .into_iter()
                    .enumerate()
                    .map(|(index, way)| {
                        suggestion(
                            ("sid-suggestion", index).into(),
                            way.glyph,
                            way.words,
                            palette,
                        )
                        .on_click(cx.listener(
                            move |browser, _, window, cx| {
                                browser
                                    .sidebar
                                    .input
                                    .update(cx, |input, cx| input.set_text(way.fills, cx));
                                window.focus(&browser.sidebar.input.read(cx).focus_handle(cx));
                            },
                        ))
                    }),
            ),
        )
    }
}
