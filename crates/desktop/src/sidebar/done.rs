mod table;

use gpui::{Context, Div, FontWeight, HighlightStyle, StyledText, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette, window::BrowserWindow};

use super::{Action, Sidebar, components::*, listener};

const SUMMARY: &str =
    "The cheapest nonstop in March leaves on 14 March at 10:35, for ₩612,400 return.";

pub(super) fn render(sidebar: &Sidebar, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(bubble(TASK, palette))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(run_result(palette))
                .child(answer(palette))
                .child(copy_control(palette))
                .child(page_card(palette))
                .child(details(sidebar, palette, cx)),
        )
}

fn run_result(palette: Palette) -> Div {
    div()
        .h(px(15.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.5))
        .child(
            div()
                .size(px(15.))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .size(px(13.))
                        .bg(rgb(palette.mint))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("check", 13., 0xffffff)),
                ),
        )
        .child(div().font_weight(FontWeight::SEMIBOLD).child("Done"))
        .child(
            div()
                .text_color(rgb(palette.muted))
                .child("· 173 s · $0.0238"),
        )
}

fn answer(palette: Palette) -> Div {
    let emphasis = ["14 March at 10:35", "₩612,400"]
        .into_iter()
        .filter_map(|phrase| {
            SUMMARY.find(phrase).map(|start| {
                (
                    start..start + phrase.len(),
                    HighlightStyle {
                        font_weight: Some(FontWeight::BOLD),
                        ..Default::default()
                    },
                )
            })
        });
    let bullets = [
        "Lands in Lisbon at 17:50, after 14 h 15 m",
        "Cabin bag only; a checked bag adds ₩68,000",
        "Two cheaper fares stop once, so they are left out",
    ];
    div()
        .flex()
        .flex_col()
        .text_size(px(14.))
        .line_height(px(21.7))
        .child(StyledText::new(SUMMARY).with_highlights(emphasis))
        .child(
            div()
                .mt(px(8.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .children(bullets.map(|line| {
                    div()
                        .flex()
                        .items_start()
                        .child(div().w(px(18.)).flex_none().pl(px(4.)).child("•"))
                        .child(div().flex_1().min_w_0().child(line))
                })),
        )
        .child(div().mt(px(12.)).child(table::fare_table(palette)))
}

fn copy_control(palette: Palette) -> Div {
    div()
        .h(px(28.))
        .flex()
        .items_center()
        .gap(px(5.))
        .pl(px(8.))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.muted))
        .child(icon("copy", 14., palette.muted))
        .child("Copy")
}

fn page_card(palette: Palette) -> Div {
    palette
        .card()
        .h(px(52.))
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .shadow(palette.tab_lift())
        .child(site_mark("F", 0x3c7bea, 28.))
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
                        .child("Flights · Seoul to Lisbon, March"),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(14.))
                        .text_color(rgb(palette.muted))
                        .child("flights.example · left open in this tab"),
                ),
        )
        .child(icon("external", 13., palette.muted))
}

fn details(sidebar: &Sidebar, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let mut card = palette.card().flex().flex_col().overflow_hidden().child(
        fold(
            "sid-steps",
            "steps",
            "What I did",
            "14 steps",
            sidebar.steps,
            palette,
        )
        .on_click(listener(cx, Action::Steps)),
    );
    if sidebar.steps {
        card = card.child(
            super::running::step_list(palette, false)
                .px(px(12.))
                .pb(px(12.)),
        );
    }
    card = card.child(rule(palette)).child(
        fold(
            "sid-sources",
            "document",
            "Read from the page",
            "4 lines",
            sidebar.sources,
            palette,
        )
        .on_click(listener(cx, Action::Sources)),
    );
    if sidebar.sources {
        card = card.child(
            div()
                .px(px(12.))
                .pb(px(12.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(rgb(palette.muted))
                .children([
                    "Seoul to Lisbon · Nonstop",
                    "14 March · 10:35–17:50",
                    "Return fare · ₩612,400",
                    "Cabin bag included",
                ]),
        );
    }
    card
}
