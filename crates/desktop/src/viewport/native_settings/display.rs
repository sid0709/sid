//! Settings > Appearance, its sizes and fonts in GPUI: the font size, the smallest text, the zoom
//! of pages, and the four fonts a page uses where it names none, each with a line in it. Its words
//! and changes are the page's (`pages/settings/display.rs`).

use design_tokens::row as spacing;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::{
    Look,
    parts::{card, row},
    wire::{form_row, menu_for},
};
use crate::{locale::t, pages::PageSnapshot, window::BrowserWindow};

/// A menu of sizes for `key`: the named ones, the rest as their number with `unit`, and the one
/// set now when it is not among them.
fn sizes(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (label, detail, key): (&'static str, &'static str, &'static str),
    current: u16,
    options: &[(u16, &'static str)],
    unit: &str,
) -> AnyElement {
    let mut choices: Vec<(SharedString, SharedString)> = options
        .iter()
        .map(|&(value, name)| {
            let shown: SharedString = if name.is_empty() {
                format!("{value}{unit}").into()
            } else {
                t(name).into()
            };
            (value.to_string().into(), shown)
        })
        .collect();
    if !options.iter().any(|&(value, _)| value == current) {
        choices.push((
            current.to_string().into(),
            format!("{current}{unit}").into(),
        ));
    }
    let menu = menu_for(
        look,
        cx,
        (key.into(), key),
        Vec::new(),
        &choices,
        &current.to_string(),
    );
    row(
        look.tk,
        look.medium,
        t(label),
        (!detail.is_empty()).then(|| t(detail).into()),
        vec![menu.into_any_element()],
    )
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let web = &snap.preferences.web;
    let sizes_card = card(
        look.tk,
        vec![
            sizes(
                look,
                cx,
                ("Font size", "For pages in new tabs.", "font-size"),
                web.font_size.into(),
                &[
                    (9, "Very small"),
                    (12, "Small"),
                    (16, "Medium (recommended)"),
                    (20, "Large"),
                    (24, "Very large"),
                ],
                "",
            ),
            sizes(
                look,
                cx,
                (
                    "Minimum font size",
                    "No text in a page is drawn smaller.",
                    "minimum-font-size",
                ),
                web.minimum_font_size.into(),
                &[
                    (0, "None"),
                    (6, ""),
                    (8, ""),
                    (10, ""),
                    (12, ""),
                    (14, ""),
                    (16, ""),
                    (18, ""),
                    (20, ""),
                    (24, ""),
                ],
                " px",
            ),
            sizes(
                look,
                cx,
                (
                    "Page zoom",
                    "For sites you have not zoomed. A site you zoom keeps its own.",
                    "zoom",
                ),
                web.zoom,
                &[
                    (25, ""),
                    (33, ""),
                    (50, ""),
                    (67, ""),
                    (75, ""),
                    (80, ""),
                    (90, ""),
                    (100, ""),
                    (110, ""),
                    (125, ""),
                    (150, ""),
                    (175, ""),
                    (200, ""),
                    (250, ""),
                    (300, ""),
                    (400, ""),
                    (500, ""),
                ],
                "%",
            ),
        ],
    );
    vec![
        sizes_card.into_any_element(),
        fonts(snap, look, cx).into_any_element(),
    ]
}

/// The four fonts, each a field with Save, and a line drawn in it at the size pages use.
fn fonts(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let web = &snap.preferences.web;
    let mut rows = vec![row(
        look.tk,
        look.medium,
        t("Customize fonts"),
        Some(t("For pages in new tabs, where a page names no font of its own.").into()),
        Vec::new(),
    )];
    for (label, key, value, fallback) in [
        (
            "Standard font",
            "standard-font",
            &web.standard_font,
            "Times New Roman",
        ),
        (
            "Serif font",
            "serif-font",
            &web.serif_font,
            "Times New Roman",
        ),
        (
            "Sans-serif font",
            "sans-serif-font",
            &web.sans_serif_font,
            "Helvetica",
        ),
        ("Fixed-width font", "fixed-font", &web.fixed_font, "Menlo"),
    ] {
        let form = crate::window::SettingsForm {
            id: key.into(),
            key,
            fixed: Vec::new(),
            fields: vec![("value", SharedString::from(value.clone()))],
        };
        let field = form_row(
            look,
            cx,
            (label, None),
            &form,
            &[("value", t("Chromium default"), px(220.))],
            "Save",
        );
        let size = u16::from(if key == "fixed-font" {
            web.font_size.saturating_sub(3)
        } else {
            web.font_size
        });
        let family: SharedString = if value.is_empty() {
            fallback.into()
        } else {
            value.clone().into()
        };
        let sample = div()
            .px(spacing::PAD_X)
            .pb(spacing::PAD_Y)
            .font_family(family)
            .text_size(px(f32::from(size)))
            .text_color(look.tk.ink_secondary)
            .truncate()
            .child(format!(
                "{size}: {}",
                t("The quick brown fox jumps over the lazy dog")
            ));
        // The field and its line are one place of the card, the hairline under the line.
        rows.push(
            div()
                .flex()
                .flex_col()
                .child(field)
                .child(sample)
                .into_any_element(),
        );
    }
    card(look.tk, rows).into_any_element()
}
