use gpui::{Div, FontWeight, div, prelude::*, px, rgb, rgba};

use crate::{
    icons::{icon, mark},
    lively::{ACCENT, Palette},
};

pub(super) fn render(palette: Palette, height: f32) -> Div {
    let suggestions = [
        (
            "star",
            "Find the best-reviewed option on this page and say why",
        ),
        (
            "compose",
            "Fill in this form with placeholder details, and stop before sending it",
        ),
        (
            "document",
            "Collect the key facts on this page into a short list",
        ),
    ];
    let top = ((height - 604.) / 2.).max(0.);
    div().pt(px(top)).flex().flex_col()
        .child(div().flex().flex_col().items_center().text_center()
            .child(div().size(px(52.)).rounded_full().flex().items_center().justify_center()
                .bg(rgba((ACCENT << 8) | 0x13)).child(mark(22.)))
            .child(div().mt(px(14.)).text_size(px(18.)).line_height(px(22.))
                .font_weight(FontWeight::BOLD).child("What should I do on this page?"))
            .child(div().mt(px(10.)).max_w(px(300.)).text_size(px(13.5)).line_height(px(19.6))
                .text_color(rgb(palette.muted))
                .child("I work in this tab, show each step here, and you can stop me at any time.")))
        .child(div().mt(px(22.)).flex().flex_col().gap(px(8.))
            .children(suggestions.into_iter().enumerate().map(|(index, (glyph, text))| {
                palette.card().id(("sidebar-suggestion", index)).min_h(px(60.)).px(px(12.))
                    .py(px(10.)).flex().items_center().gap(px(12.)).shadow(palette.tab_lift())
                    .hover(|style| style.border_color(rgb(palette.outline)).shadow(palette.address_lift()))
                    .child(div().size(px(28.)).flex_none().flex().items_center().justify_center().rounded(px(8.))
                        .bg(rgba((ACCENT << 8) | 0x16)).child(icon(glyph, 14., ACCENT)))
                    .child(div().flex_1().min_w_0().text_size(px(13.)).line_height(px(18.2)).font_weight(FontWeight::MEDIUM).child(text))
            })))
        .child(div().mt(px(12.)).text_center().text_size(px(12.)).line_height(px(14.))
            .text_color(rgb(palette.muted)).child("Tip: paste a task file with url: and done_when: lines."))
}
