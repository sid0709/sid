pub(super) fn document(light: bool, title: &str, main: &str) -> String {
    let theme = if light { "light" } else { "dark" };
    let css = include_str!("settings.css");
    format!(
        r#"<!doctype html><html lang="{}" data-theme="{theme}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{}</title><style>{css} body {{ padding:24px; overflow-wrap:anywhere; }}</style></head>
<body>{main}</body></html>"#,
        crate::locale::html_lang(),
        esc(title)
    )
}

pub(super) fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}
