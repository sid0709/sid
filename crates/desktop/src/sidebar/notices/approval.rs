use gpui::{Div, FontWeight, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette};

use super::super::components::{site_mark, status};
use super::{badge, notice, pill, primary};

pub(super) fn approval(palette: Palette) -> Div {
    let target = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(11.))
        .rounded(px(12.))
        .bg(rgb(palette.canvas))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(rgb(palette.muted))
                .child(site_mark("F", 0x3c7bea, 16.))
                .child("flights.example › Checkout"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.5))
                .child(icon("external", 15., palette.ink))
                .child("Press")
                .child(pill("Confirm booking", 26., palette)),
        );
    notice(palette)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(badge("shield", palette))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(14.))
                        .font_weight(FontWeight::BOLD)
                        .child("Allow this step?"),
                )
                .child(status("Paused", "pause", palette.wash, 0x484848)),
        )
        .child(target)
        .child(
            div()
                .text_size(px(13.5))
                .line_height(px(19.6))
                .child("This sends the booking with your saved passenger details."),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(primary("Allow").flex_1())
                .child(pill("Don't allow", 40., palette).flex_1()),
        )
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(6.))
                .text_size(px(12.))
                .line_height(px(16.8))
                .text_color(rgb(palette.muted))
                .child(icon("shield", 13., palette.muted))
                .child("Once allowed, flights.example stays allowed while Ask first is on."),
        )
}

pub(super) fn question(palette: Palette) -> Div {
    notice(palette)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.))
                .child(icon("question", 15., palette.amber))
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("A question for you"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(palette.muted))
                        .child("The run waits"),
                ),
        )
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(20.3))
                .child("Which phone number should the booking use?"),
        )
        .child(
            div()
                .flex()
                .gap(px(6.))
                .child(pill("Work phone", 30., palette))
                .child(pill("Mobile", 30., palette)),
        )
        .child(
            div()
                .flex()
                .gap(px(6.))
                .items_center()
                .text_size(px(13.))
                .child(
                    div()
                        .flex_1()
                        .h(px(34.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(palette.outline))
                        .text_color(rgb(palette.muted))
                        .child("Or type your answer"),
                )
                .child(
                    div()
                        .h(px(34.))
                        .w(px(60.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(palette.line))
                        .text_color(rgb(0x9e9e9e))
                        .child("Send"),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.5))
                .child(
                    div()
                        .size(px(13.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(rgb(palette.outline)),
                )
                .child(div().flex_1().child("Keep private"))
                .child(div().text_color(rgb(palette.muted)).child("Skip")),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(14.))
                .text_color(rgb(palette.muted))
                .child("Your answer is kept in your vault, so you are not asked again."),
        )
}
