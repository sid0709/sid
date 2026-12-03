use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    let web = &snap.preferences.web;
    let page = card(
        &[
            number("Page zoom", "", "zoom", web.zoom, "100"),
            number(
                "Font size",
                "Default size in pixels for new pages.",
                "font-size",
                web.font_size.into(),
                "16",
            ),
            number(
                "Minimum font size",
                "Use 0 for Chromium’s default.",
                "minimum-font-size",
                web.minimum_font_size.into(),
                "0",
            ),
        ]
        .concat(),
    );
    let fonts: String = [
        ("Standard font", "standard-font", web.standard_font.as_str()),
        ("Serif font", "serif-font", web.serif_font.as_str()),
        (
            "Sans-serif font",
            "sans-serif-font",
            web.sans_serif_font.as_str(),
        ),
        ("Fixed-width font", "fixed-font", web.fixed_font.as_str()),
    ]
    .into_iter()
    .map(|(label, key, value)| {
        row(
            label,
            "",
            &form(
                key,
                "appearance",
                &input("value", label, value, "Chromium default"),
                "Save",
            ),
        )
    })
    .collect();
    format!(
        r#"<section id="page-display" class="section">{page}{}</section>"#,
        group(
            "Customize fonts",
            "Typeface changes apply to newly opened tabs.",
            &fonts,
        )
    )
}

fn number(title: &str, detail: &str, key: &str, current: u16, placeholder: &str) -> String {
    row(
        title,
        detail,
        &form(
            key,
            "appearance",
            &input("value", title, &current.to_string(), placeholder),
            "Save",
        ),
    )
}
