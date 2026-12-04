use gpui::{Div, FontWeight, SharedString, Window, div, prelude::*, px, rgb};

use crate::{agent_settings::CatalogModel, icons::icon, lively::Palette};

use super::{BLIND, text_width};

const UNLISTED: &str = "Not in OpenRouter's list as loaded, so nothing is known about it. It is passed to OpenRouter as typed.";

/// Small symbols for what a model reads, each in the room its Mac symbol takes.
pub(super) fn modalities(inputs: &[String], palette: Palette) -> Div {
    let kinds = [
        ("text", "textformat", 12.),
        ("image", "photo", 12.),
        ("file", "doc-blank", 8.5),
        ("audio", "waveform", 11.),
        ("video", "film", 11.),
    ];
    div().h(px(12.)).flex().items_center().gap(px(5.)).children(
        kinds
            .into_iter()
            .filter(|(kind, ..)| inputs.iter().any(|input| input == kind))
            .map(|(_, symbol, width)| {
                div()
                    .w(px(width))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(symbol, 15., palette.muted))
            }),
    )
}

/// Everything known about one model: what it reads and writes, its size, and each price.
pub(super) fn facts(model: &CatalogModel, palette: Palette, window: &Window) -> Div {
    let yes = |on: bool| if on { "yes" } else { "no" };
    let inputs = model.inputs.join(", ");
    let outputs = model.outputs.join(", ");
    let rows = [
        ("Reads", inputs.as_str()),
        ("Writes", outputs.as_str()),
        ("Context", model.context.as_str()),
        ("Max output", model.max_output.as_str()),
        ("Reasoning", model.reasoning.as_str()),
        ("Tools", yes(model.tools)),
        ("JSON output", yes(model.json)),
    ];
    let priced = |prices: &[(&'static str, String)]| {
        let rows: Vec<_> = prices
            .iter()
            .map(|(label, price)| (*label, price.as_str()))
            .collect();
        grid(&rows, palette, window)
    };
    let mut detail = detail()
        .child(headline(&model.name, &model.id, 2., palette))
        .when(!model.sees_images(), |detail| {
            detail.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(icon("warning", 11., palette.amber))
                    .child(
                        caption(BLIND, palette)
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(palette.amber)),
                    ),
            )
        })
        .child(grid(&rows, palette, window))
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(14.))
                .font_weight(FontWeight::BOLD)
                .child("Price"),
        )
        .child(priced(&model.prices));
    for (threshold, prices) in &model.tiers {
        detail = detail
            .child(caption(threshold.clone(), palette).font_weight(FontWeight::BOLD))
            .child(priced(prices));
    }
    detail.when(!model.summary.is_empty(), |detail| {
        detail.child(caption(model.summary.clone(), palette))
    })
}

pub(super) fn unlisted(id: &str, palette: Palette) -> Div {
    detail().child(headline(id, UNLISTED, 4., palette))
}

fn detail() -> Div {
    div().flex().flex_col().gap(px(10.)).p(px(12.))
}

fn headline(name: &str, under: &str, gap: f32, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(gap))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::BOLD)
                .child(name.to_owned()),
        )
        .child(caption(under.to_owned(), palette))
}

pub(super) fn caption(text: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .text_size(px(10.))
        .line_height(px(13.))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

/// Labels and values, the values in line after the widest label.
fn grid(rows: &[(&str, &str)], palette: Palette, window: &Window) -> Div {
    let column = rows
        .iter()
        .map(|(label, _)| text_width(window, label, 10., FontWeight::NORMAL))
        .fold(0., f32::max)
        .ceil();
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .text_size(px(10.))
        .line_height(px(13.))
        .children(rows.iter().map(|(label, value)| {
            div()
                .flex()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(column))
                        .flex_none()
                        .text_color(rgb(palette.muted))
                        .child(label.to_string()),
                )
                .child(div().flex_1().min_w_0().child(value.to_string()))
        }))
}
