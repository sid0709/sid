use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

use super::{
    Action, Scene,
    components::{popover, rule},
    listener,
};

pub(super) fn render(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    popover(palette).absolute().top(px(50.)).right(px(10.)).left(px(24.)).p(px(9.))
        .flex().flex_col().gap(px(6.))
        .child(div().h(px(24.)).px(px(6.)).flex().items_center().justify_between()
            .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).child("History"))
            .child(div().text_size(px(12.)).text_color(rgb(palette.muted)).child("5 chats")))
        .child(div().h(px(34.)).px(px(9.)).flex().items_center().gap(px(10.)).rounded(px(10.))
            .border_1().border_color(rgb(ACCENT)).text_size(px(13.)).text_color(rgb(palette.muted))
            .child(icon("search", 14., palette.muted)).child("Search chats"))
        .child(group("Today", palette))
        .child(row("Cheapest nonstop, Seoul to Lisbon", "flights.example · now · 4 messages", palette.mint, true, palette)
            .id("sidebar-first-chat").on_click(listener(cx, Action::Scene(Scene::Done))))
        .child(row("Book the 14 March nonstop", "flights.example · 12 min ago · needs your OK", palette.amber, false, palette)
            .id("sidebar-second-chat").on_click(listener(cx, Action::Scene(Scene::Asking))))
        .child(row("Compare three standing desks", "shop.example · 2 h ago · 8 messages", ACCENT, false, palette)
            .bg(rgb(palette.canvas)).child(icon("trash", 11., palette.muted)))
        .child(group("Yesterday", palette))
        .child(row("Sum up the comments on issue #169", "github.com · yesterday · 3 messages", palette.mint, false, palette))
        .child(row("Fill in the visa form, stop before sending", "visa.example · yesterday · stopped", palette.subtle, false, palette))
        .child(rule(palette))
        .child(div().px(px(8.)).pb(px(3.)).text_size(px(12.)).line_height(px(17.)).text_color(rgb(palette.muted))
            .child("A chat comes back with its answers and the lines they were read from. Its steps are not kept yet."))
}

fn group(label: &'static str, palette: Palette) -> Div {
    div()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_end()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.muted))
        .child(label)
}

fn row(
    title: &'static str,
    detail: &'static str,
    color: u32,
    shown: bool,
    palette: Palette,
) -> Div {
    let row = div()
        .h(px(46.))
        .px(px(8.))
        .rounded(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .child(div().size(px(8.)).flex_none().rounded_full().bg(rgb(color)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(14.))
                        .text_color(rgb(palette.muted))
                        .child(detail),
                ),
        );
    if shown {
        row.bg(rgb(palette.wash)).child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(ACCENT))
                .child("Shown"),
        )
    } else {
        row
    }
}
