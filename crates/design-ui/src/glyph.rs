//! The design canvas's own icons, drawn with its stroke: downloads, languages, extensions, about,
//! the shield, the palette, a person, the agent, memory, history, bookmarks, the search, and the
//! chevrons and the check the parts draw. The app serves them, `ui/…` for the parts' own and its
//! own paths for the rest, as SVG GPUI reads.

/// The canvas's icon for `name` as an SVG GPUI reads, when the canvas has one.
pub fn glyph(name: &str) -> Option<String> {
    // The agent's mark and a chosen star are filled; the rest are drawn with a stroke of the
    // canvas's width.
    if name == "star-fill" {
        return Some(svg(
            r#"fill="black""#,
            r#"<path d="M12 3.2l2.6 5.5 6 .8-4.4 4.1 1.1 5.9L12 16.6l-5.3 2.9 1.1-5.9L3.4 9.5l6-.8z"/>"#,
        ));
    }
    if name == "sid-logo" {
        // The product's logo, as the repository keeps it: one shape, drawn in the ink it is given.
        return Some(include_str!("../../../assets/sid-logo.svg").to_owned());
    }
    if name == "sparkle" {
        return Some(svg(
            r#"fill="black""#,
            r#"<path d="M12 2.5l2.2 6.3 6.3 2.2-6.3 2.2L12 19.5l-2.2-6.3L3.5 11l6.3-2.2z"/>"#,
        ));
    }
    let (stroke, body) = match name {
        "download" => (
            "2",
            r#"<path d="M12 4v11"/><path d="M7 10.5l5 5 5-5"/><path d="M5 20h14"/>"#,
        ),
        "translate" => (
            "2",
            r#"<path d="M4 6h9M8.5 4v2M6 6c.5 3 2.5 5.5 5 7M11 6c-.6 3.2-2.8 6-6 7.5"/><path d="M13 20l4-9 4 9M14.5 17h5"/>"#,
        ),
        "puzzle" => (
            "1.9",
            r#"<path d="M9 4.5a2 2 0 1 1 4 0V6h3.5a1.5 1.5 0 0 1 1.5 1.5V11h1.5a2 2 0 1 1 0 4H18v3.5a1.5 1.5 0 0 1-1.5 1.5H13v-1.5a2 2 0 1 0-4 0V20H5.5A1.5 1.5 0 0 1 4 18.5V15h1.5a2 2 0 1 0 0-4H4V7.5A1.5 1.5 0 0 1 5.5 6H9z"/>"#,
        ),
        "info" => (
            "2.2",
            r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.01"/>"#,
        ),
        "shield" => (
            "2",
            r#"<path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/>"#,
        ),
        "palette" => (
            "2",
            r#"<path d="M12 3a9 9 0 1 0 0 18c1.2 0 1.8-.9 1.4-2l-.3-.8c-.4-1.1.4-2.2 1.6-2.2H17a4 4 0 0 0 4-4c0-5-4-9-9-9z"/><circle cx="7.5" cy="11" r="1.2" fill="black"/><circle cx="11" cy="7" r="1.2" fill="black"/><circle cx="15.5" cy="8.5" r="1.2" fill="black"/>"#,
        ),
        "person" => (
            "2",
            r#"<circle cx="12" cy="9" r="3.5"/><path d="M5.5 19.5c1.3-3 3.8-4.5 6.5-4.5s5.2 1.5 6.5 4.5"/>"#,
        ),
        "brain" => (
            "2",
            r#"<path d="M9 4.5a3 3 0 0 0-3 3 3 3 0 0 0-1.5 5.6A3 3 0 0 0 9 18a3 3 0 0 0 3 1.5V4a3 3 0 0 0-3 .5z"/><path d="M15 4.5a3 3 0 0 1 3 3 3 3 0 0 1 1.5 5.6A3 3 0 0 1 15 18a3 3 0 0 1-3 1.5"/>"#,
        ),
        "history" => (
            "2",
            r#"<path d="M3.5 12a8.5 8.5 0 1 0 2.5-6L3.5 8.5"/><path d="M3.5 4v4.5H8"/><path d="M12 8v4.5l3 2"/>"#,
        ),
        "bookmark" => (
            "2",
            r#"<path d="M6 4h10a2 2 0 0 1 2 2v14l-7-4-7 4V6a2 2 0 0 1 2-2z"/>"#,
        ),
        "search" => (
            "2.2",
            r#"<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4-4"/>"#,
        ),
        "chevron-right" => ("2.4", r#"<path d="M9 6l6 6-6 6"/>"#),
        "chevron-down" => ("2.4", r#"<path d="M6 9l6 6 6-6"/>"#),
        "chevron-up" => ("2.4", r#"<path d="M6 15l6-6 6 6"/>"#),
        "check" => ("2.4", r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#),
        "minus" => ("2.4", r#"<path d="M5 12h14"/>"#),
        "star" => (
            "2",
            r#"<path d="M12 3.2l2.6 5.5 6 .8-4.4 4.1 1.1 5.9L12 16.6l-5.3 2.9 1.1-5.9L3.4 9.5l6-.8z"/>"#,
        ),
        "lock" => (
            "2",
            r#"<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>"#,
        ),
        "lock-open" => (
            "2",
            r#"<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 7.6-1.7"/>"#,
        ),
        "plus" => ("2.4", r#"<path d="M12 5v14M5 12h14"/>"#),
        _ => return None,
    };
    Some(svg(
        &format!(
            r#"fill="none" stroke="black" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round""#
        ),
        body,
    ))
}

fn svg(paint: &str, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" {paint}>{body}</svg>"#
    )
}
