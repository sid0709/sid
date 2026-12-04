pub(super) fn icon(name: &str, size: u8, weight: f32) -> String {
    let body = match name {
        "gear" => {
            r#"<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>"#
        }
        "sparkle" => {
            r#"<path d="M12 3.5l1.9 5.1 5.1 1.9-5.1 1.9L12 17.5l-1.9-5.1-5.1-1.9 5.1-1.9z"/>"#
        }
        "person" => {
            r#"<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="10" r="2.8"/><path d="M6.8 17.6c1.2-2.1 3.1-3.2 5.2-3.2s4 1.1 5.2 3.2"/>"#
        }
        "brain" => {
            r#"<path d="M12 5.5v13"/><path d="M12 7.5c0-1.7-1.3-3-3-3S6 5.8 6 7.5c-1.7.3-3 1.7-3 3.4 0 1 .5 1.9 1.3 2.5-.2 1.9 1.2 3.6 3.1 3.6.3 1.2 1.4 2 2.6 2H12"/><path d="M12 7.5c0-1.7 1.3-3 3-3s3 1.3 3 3c1.7.3 3 1.7 3 3.4 0 1-.5 1.9-1.3 2.5.2 1.9-1.2 3.6-3.1 3.6-.3 1.2-1.4 2-2.6 2H12"/>"#
        }
        "key" => r#"<circle cx="8" cy="12" r="3.5"/><path d="M11.5 12H20M17 12v3M20 12v2.5"/>"#,
        "card" => {
            r#"<rect x="3.5" y="6" width="17" height="12" rx="2.5"/><path d="M3.5 10.5h17M7 14.5h3"/>"#
        }
        "link" => {
            r#"<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>"#
        }
        "plug" => {
            r#"<path d="M9 3.5v4M15 3.5v4"/><path d="M6.5 7.5h11V11a5.5 5.5 0 0 1-11 0z"/><path d="M12 16.5v4"/>"#
        }
        "terminal" => {
            r#"<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M7.5 10l3 2.5-3 2.5M13 15h4"/>"#
        }
        "lasso" => {
            r#"<ellipse cx="11.5" cy="9.5" rx="7.5" ry="5"/><path d="M8.2 13.6c-.9 1.7-.5 3.6 1 4.4 1.4.7 3 .1 3.5-1.2"/>"#
        }
        "book" => {
            r#"<path d="M6.5 4.5h11.5v14H6.5a1.5 1.5 0 0 0-1.5 1.5V6a1.5 1.5 0 0 1 1.5-1.5z"/><path d="M5 20a1.5 1.5 0 0 0 1.5 1h11.5"/>"#
        }
        "palette" => {
            r#"<path d="M12 4a8 8 0 1 0 0 16c1.2 0 1.8-.8 1.5-1.8-.4-1.3.3-2.7 1.8-2.7H17a3 3 0 0 0 3-3C20 7.1 16.4 4 12 4z"/><path d="M8 11v.01M10.5 7.8v.01M14.5 8v.01"/>"#
        }
        "search" => r#"<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.6-4.6"/>"#,
        "globe" => {
            r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.4 2.3 3.6 5.1 3.6 8.5s-1.2 6.2-3.6 8.5c-2.4-2.3-3.6-5.1-3.6-8.5s1.2-6.2 3.6-8.5z"/>"#
        }
        "power" => r#"<path d="M12 4v8"/><path d="M16.9 7.1a7.5 7.5 0 1 1-9.8 0"/>"#,
        "history" => r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3 1.8"/>"#,
        "bookmark" => r#"<path d="M6 5h12v15l-6-4-6 4z"/>"#,
        "home" => {
            r#"<path d="M4.5 11.5L12 5l7.5 6.5"/><path d="M6.5 10v9h11v-9"/><path d="M10 19v-5h4v5"/>"#
        }
        "shield" => r#"<path d="M12 3l7 3v5.2c0 4.3-2.9 7.9-7 9.8-4.1-1.9-7-5.5-7-9.8V6z"/>"#,
        "sliders" => {
            r#"<path d="M4.5 7h5M14.5 7h5M4.5 12h9M18.5 12h1M4.5 17h2M11.5 17h8"/><circle cx="12" cy="7" r="2.3"/><circle cx="16" cy="12" r="2.3"/><circle cx="9" cy="17" r="2.3"/>"#
        }
        "gauge" => {
            r#"<path d="M5 17.5a8.5 8.5 0 1 1 14 0"/><path d="M12 14l3.5-4.5"/><circle cx="12" cy="14.5" r="1.1"/>"#
        }
        "download" => r#"<path d="M12 4.5v10.5M7.5 10.5l4.5 4.5 4.5-4.5M5.5 19.5h13"/>"#,
        "translate" => {
            r#"<path d="M5 6.5C5 5.1 6.1 4 7.5 4h9C17.9 4 19 5.1 19 6.5v6c0 1.4-1.1 2.5-2.5 2.5H11l-4.5 3.8V15H7.5C6.1 15 5 13.9 5 12.5z"/><path d="M9.3 12.6L12 6.8l2.7 5.8M10.3 10.7h3.4"/>"#
        }
        "access" => {
            r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 8.1v.01"/><path d="M8 10.6l4 .9 4-.9M12 11.5v3.1M10.2 18l1.8-3.4 1.8 3.4"/>"#
        }
        "wrench" => {
            r#"<path d="M14.6 6.3a4 4 0 0 0-5.1 5.1L4.9 16a1.9 1.9 0 0 0 2.7 2.7l4.6-4.6a4 4 0 0 0 5.1-5.1l-2.4 2.4-2.2-.6-.6-2.2z"/>"#
        }
        "undo" => r#"<path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3"/><path d="M4.5 4.5V9H9"/>"#,
        "info" => {
            r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5.5"/><path d="M12 7.7v.01"/>"#
        }
        "puzzle" => {
            r#"<path d="M9.5 4.5h4v2a1.5 1.5 0 0 0 3 0v-2h3v6h-2a1.5 1.5 0 0 0 0 3h2v6h-6v-2a1.5 1.5 0 0 0-3 0v2h-6v-6h2a1.5 1.5 0 0 0 0-3h-2v-6z"/>"#
        }
        "arrow-up-right" => r#"<path d="M8 16L16 8M9.5 8H16v6.5"/>"#,
        "xmark" => r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>"#,
        "check" => r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#,
        "chevron-down" => r#"<path d="M6 9l6 6 6-6"/>"#,
        "chevron-right" => r#"<path d="M9 6l6 6-6 6"/>"#,
        "plus" => r#"<path d="M12 5v14M5 12h14"/>"#,
        "ellipsis" => r#"<path d="M5 12h.1M12 12h.1M19 12h.1"/>"#,
        "minus" => r#"<path d="M5 12h14"/>"#,
        "pencil" => {
            r#"<path d="M5 19l1-4.2L15.6 5.2a1.8 1.8 0 0 1 2.6 0l.6.6a1.8 1.8 0 0 1 0 2.6L9.2 18 5 19z"/>"#
        }
        "trash" => r#"<path d="M5 7h14M10 7V5h4v2M7 7l.8 12h8.4L17 7"/>"#,
        _ => return crate::icons::web_icon(name, size),
    };
    format!(
        r#"<svg viewBox="0 0 24 24" width="{size}" height="{size}" fill="none" stroke="currentColor" stroke-width="{weight}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{body}</svg>"#
    )
}
