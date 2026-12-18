//! Settings > Appearance > Theme in GPUI: the presets as swatches, the pad where the tint's colours
//! are placed, and the system's, light or dark. Its words and changes are the page's
//! (`pages/settings/theme.rs`): a preset is `theme-preset`, the pad's colours `theme-tint`, the
//! mode `theme`.

use browser_core::TintColor;
use design_tokens::tint;
use design_ui::{Choice, Hue, Swatch, TintPad, hue_color};
use gpui::{AnyElement, Context, div, prelude::*};

use super::{
    Look,
    choices::chips,
    parts::{button, card, plain, row},
    wire::set,
};
use crate::{locale::t, pages::PageSnapshot, window::BrowserWindow};

const PRESETS: &[(&str, &str, &[TintColor])] = &[
    ("sid", "Sid", &[(620, 300)]),
    ("sunset", "Sunset", &[(39, 850), (911, 700), (700, 650)]),
    ("chestnut", "Chestnut", &[(78, 550)]),
    ("mist", "Mist", &[(569, 600)]),
    ("sage", "Sage", &[(306, 300)]),
    ("lilac", "Lilac", &[(750, 500)]),
    ("rose", "Rose", &[(958, 600)]),
    ("graphite", "Graphite", &[(611, 80)]),
    ("midnight", "Midnight", &[(639, 600), (728, 500)]),
];

/// The preset's colours as its swatch draws them: dark presets darker and less saturated.
fn fill(id: &str, colors: &[Hue]) -> Vec<gpui::Hsla> {
    let (scale, lightness) = if matches!(id, "graphite" | "midnight") {
        (0.45, 25.)
    } else {
        (0.55, 77.)
    };
    colors
        .iter()
        .map(|&color| hue_color(color, scale, lightness))
        .collect()
}

pub(super) fn card_for(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let colors = snap
        .preferences
        .theme_tint
        .as_ref()
        .map(|tint| tint.colors());
    // A profile's own accent sets the tint aside: no preset is the one chosen then.
    let active = if snap.accent.is_some() {
        None
    } else {
        Some(colors)
    };
    let current: Vec<Hue> = colors
        .filter(|colors| !colors.is_empty())
        .unwrap_or(PRESETS[0].2)
        .to_vec();
    let swatches = PRESETS.iter().enumerate().map(|(index, &(id, _, points))| {
        let chosen = active.is_some_and(|colors| {
            colors.map_or(id == "sid", |colors| id != "sid" && colors == points)
        });
        Swatch::new(plain(tk), ("theme-swatch", index), fill(id, points))
            .chosen(chosen)
            .on_click(set(cx, "theme-preset", id))
    });
    let reset = (active != Some(None)).then(|| {
        button(
            tk,
            medium,
            "theme-reset",
            t("Reset to default"),
            set(cx, "theme-preset", "sid"),
        )
        .into_any_element()
    });
    let head = row(
        tk,
        medium,
        t("Theme"),
        Some(
            t("A tint for every window, and light or dark. Changes show as you make them.").into(),
        ),
        reset.into_iter().collect(),
    );
    let pad = TintPad::new(plain(tk), "theme-tint", current).on_change(cx.listener(
        |view, colors: &[Hue], window, cx| {
            let value = serde_json::to_string(colors).unwrap_or_default();
            view.change_setting("theme-tint", &value, window, cx);
        },
    ));
    let mode = snap.theme.key();
    let modes = [("system", "System"), ("light", "Light"), ("dark", "Dark")]
        .into_iter()
        .map(|(value, name)| Choice {
            label: t(name).into(),
            chosen: value == mode,
            press: set(cx, "theme", value),
        })
        .collect();
    let body = div()
        .flex()
        .flex_col()
        .items_center()
        .px(tint::BODY_PAD_X)
        .pt(tint::BODY_PAD_TOP)
        .pb(tint::BODY_PAD_BOTTOM)
        .child(
            div()
                .w_full()
                .max_w(tint::BODY_MAX_WIDTH)
                .flex()
                .flex_col()
                .items_center()
                .gap(tint::BODY_GAP)
                .child(div().w_full().flex().justify_between().children(swatches))
                .child(pad)
                .child(chips(tk, medium, "theme".into(), modes, false)),
        );
    // The title and the editor are one place of the card, with no hairline between them.
    card(
        tk,
        vec![
            div()
                .flex()
                .flex_col()
                .child(head)
                .child(body)
                .into_any_element(),
        ],
    )
    .into_any_element()
}
