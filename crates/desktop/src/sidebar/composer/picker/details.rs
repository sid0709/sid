use gpui::{Div, FontWeight, SharedString, Window, div, prelude::*, px, rgb};

use crate::{
    agent_settings::{CatalogModel, Subscription},
    icons::icon,
    lively::Palette,
    locale::{phrase, t},
};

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

/// Everything known about one model: what it reads and writes, its size, and each price. On a plan the efforts are those
/// the plan's program takes (not those the provider lists for the model), and there is no price per token.
pub(super) fn facts(
    model: &CatalogModel,
    plan: Option<Subscription>,
    palette: Palette,
    window: &Window,
) -> Div {
    let yes = |on: bool| if on { t("yes") } else { t("no") };
    let inputs = model.inputs.join(", ");
    let outputs = model.outputs.join(", ");
    let context = fact_value(&model.context);
    let max_output = fact_value(&model.max_output);
    let reasoning = match plan {
        Some(plan) => plan.efforts().join(", "),
        None => fact_value(&model.reasoning),
    };
    let rows = [
        (t("Reads"), inputs.as_str()),
        (t("Writes"), outputs.as_str()),
        (t("Context"), context.as_str()),
        (t("Max output"), max_output.as_str()),
        (t("Reasoning"), reasoning.as_str()),
        (t("Tools"), yes(model.tools)),
        (t("JSON output"), yes(model.json)),
    ];
    let priced = |prices: &[(&'static str, String)]| {
        let prices: Vec<_> = prices
            .iter()
            .map(|(label, price)| (t(label), fact_value(price)))
            .collect();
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
                        caption(t(BLIND), palette)
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(palette.amber)),
                    ),
            )
        })
        .child(grid(&rows, palette, window));
    if let Some(plan) = plan {
        detail = detail.child(caption(plan.price_note(), palette));
    } else {
        detail = detail
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .child(t("Price")),
            )
            .child(priced(&model.prices));
        for (threshold, prices) in &model.tiers {
            detail = detail
                .child(caption(threshold_words(threshold), palette).font_weight(FontWeight::BOLD))
                .child(priced(prices));
        }
    }
    detail.when(!model.summary.is_empty(), |detail| {
        detail.child(caption(model.summary.clone(), palette))
    })
}

/// A value of the model's facts. The catalog writes its few words in English ("unknown", "yes",
/// "free", "12K tokens"): they are told again in the language of the screens, and the numbers and
/// what the provider says stay.
fn fact_value(text: &str) -> String {
    match text {
        "yes" => t("yes").to_owned(),
        "no" => t("no").to_owned(),
        "unknown" => t("unknown").to_owned(),
        "free" => t("free").to_owned(),
        "varies" => t("varies").to_owned(),
        _ => match text.strip_suffix(" tokens") {
            Some(count) => phrase("{} tokens", &[&count]),
            None => text.to_owned(),
        },
    }
}

/// "Above 272K prompt tokens", where the catalog starts the dearer prices of a model.
fn threshold_words(text: &str) -> String {
    match text
        .strip_prefix("Above ")
        .and_then(|rest| rest.strip_suffix(" prompt tokens"))
    {
        Some(count) => phrase("Above {} prompt tokens", &[&count]),
        None => text.to_owned(),
    }
}

pub(super) fn unlisted(id: &str, palette: Palette) -> Div {
    detail().child(headline(id, t(UNLISTED), 4., palette))
}

/// What a plan runs while the model the settings name is of another company, as the picker says it under the list.
pub(super) fn plan_runs(plan: Subscription, palette: Palette) -> Div {
    detail().child(caption(plan.standard_note(), palette))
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

#[cfg(test)]
mod tests {
    use crate::locale::testing::drawn_in;

    use super::*;

    #[test]
    fn the_catalogs_words_read_as_it_wrote_them_in_english() {
        for text in [
            "yes",
            "no",
            "unknown",
            "free",
            "varies",
            "200K tokens",
            "$1.00 / 1M",
            "low, medium, high",
        ] {
            assert_eq!(fact_value(text), text);
        }
        assert_eq!(
            threshold_words("Above 272K prompt tokens"),
            "Above 272K prompt tokens"
        );
        assert_eq!(threshold_words("From 272K"), "From 272K");
    }

    #[test]
    fn the_catalogs_words_and_labels_are_told_in_korean() {
        let (said, missing) = drawn_in(true, || {
            let values = ["yes", "no", "unknown", "free", "varies", "64K tokens"]
                .map(fact_value)
                .join("|");
            let labels = [
                "Reads",
                "Writes",
                "Context",
                "Max output",
                "Reasoning",
                "Tools",
                "JSON output",
                "Price",
                UNLISTED,
                BLIND,
            ]
            .map(t)
            .join("|");
            (values, labels, threshold_words("Above 272K prompt tokens"))
        });
        assert!(missing.is_empty(), "no Korean for {missing:?}");
        assert_eq!(said.0, "예|아니요|알 수 없음|무료|변동|64K 토큰");
        assert!(said.2.contains("272K"));
    }
}
