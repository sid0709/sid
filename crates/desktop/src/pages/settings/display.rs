use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    let web = &snap.preferences.web;
    let page = card(
        &[
            choice(
                "Font size",
                "For pages in new tabs.",
                "font-size",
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
            choice(
                "Minimum font size",
                "No text in a page is drawn smaller.",
                "minimum-font-size",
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
            choice(
                "Page zoom",
                "For sites you have not zoomed. A site you zoom keeps its own.",
                "zoom",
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
        ]
        .concat(),
    );
    format!(
        r#"<section id="page-display" class="section">{page}{}</section>"#,
        card(&font_rows(snap)),
    )
}

fn choice(
    title: &'static str,
    detail: &'static str,
    key: &str,
    current: u16,
    options: &[(u16, &'static str)],
    unit: &str,
) -> String {
    let mut choices: Vec<_> = options
        .iter()
        .map(|(value, label)| {
            let description = if label.is_empty() {
                Text::Data(format!("{value}{unit}").into())
            } else {
                Text::Words(label)
            };
            (value.to_string(), description)
        })
        .collect();
    if !options.iter().any(|(value, _)| *value == current) {
        choices.push((
            current.to_string(),
            Text::Data(format!("{current}{unit}").into()),
        ));
    }
    let choices: Vec<_> = choices
        .iter()
        .map(|(value, label)| (value.as_str(), label.clone()))
        .collect();
    row(
        title,
        detail,
        &popup(key, "appearance", title, &choices, &current.to_string()),
    )
}

fn font_rows(snap: &PageSnapshot) -> String {
    let web = &snap.preferences.web;
    let mut rows = row(
        "Customize fonts",
        "For pages in new tabs, where a page names no font of its own.",
        "",
    );
    for (label, key, value, fallback) in [
        (
            "Standard font",
            "standard-font",
            &web.standard_font,
            "serif",
        ),
        ("Serif font", "serif-font", &web.serif_font, "serif"),
        (
            "Sans-serif font",
            "sans-serif-font",
            &web.sans_serif_font,
            "sans-serif",
        ),
        (
            "Fixed-width font",
            "fixed-font",
            &web.fixed_font,
            "monospace",
        ),
    ] {
        rows.push_str(&row(
            label,
            "",
            &form(
                key,
                "appearance",
                &input("value", label, value, "Chromium default"),
                "Save",
            ),
        ));
        let mut family = String::new();
        for character in value.chars() {
            use std::fmt::Write as _;
            write!(family, "\\{:x} ", u32::from(character)).unwrap();
        }
        let size = if fallback == "monospace" {
            web.font_size.saturating_sub(3)
        } else {
            web.font_size
        };
        rows.push_str(&format!(
            r#"<div class="font-sample" style="font-family:'{family}',{fallback};font-size:{size}px">{size}: {}</div>"#,
            super::esc(crate::locale::t("The quick brown fox jumps over the lazy dog")),
        ));
    }
    rows
}
