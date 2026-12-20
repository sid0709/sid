//! The icons of Settings that the design canvas has none of: SVG paths by name, which the app
//! serves to the parts at `settings/<name>` when the canvas's own icon is not there.

pub(crate) fn icon(name: &str, size: u8, weight: f32) -> String {
    let body = match name {
        "gear-fill" => {
            r#"<path fill="currentColor" d="M9.74 4.74L10.2 2.27A9.9 9.9 0 0 1 13.8 2.27L14.26 4.74A7.6 7.6 0 0 1 15.53 5.27L17.61 3.84A9.9 9.9 0 0 1 20.16 6.39L18.73 8.47A7.6 7.6 0 0 1 19.26 9.74L21.73 10.2A9.9 9.9 0 0 1 21.73 13.8L19.26 14.26A7.6 7.6 0 0 1 18.73 15.53L20.16 17.61A9.9 9.9 0 0 1 17.61 20.16L15.53 18.73A7.6 7.6 0 0 1 14.26 19.26L13.8 21.73A9.9 9.9 0 0 1 10.2 21.73L9.74 19.26A7.6 7.6 0 0 1 8.47 18.73L6.39 20.16A9.9 9.9 0 0 1 3.84 17.61L5.27 15.53A7.6 7.6 0 0 1 4.74 14.26L2.27 13.8A9.9 9.9 0 0 1 2.27 10.2L4.74 9.74A7.6 7.6 0 0 1 5.27 8.47L3.84 6.39A9.9 9.9 0 0 1 6.39 3.84L8.47 5.27A7.6 7.6 0 0 1 9.74 4.74ZM12 8.7a3.3 3.3 0 1 0 0 6.6a3.3 3.3 0 1 0 0-6.6z"/>"#
        }
        "hand" => {
            r#"<path d="M5.5 16.9V7.4a1.15 1.15 0 0 1 2.3 0v4.8M7.8 7.4V4.8a1.32 1.32 0 0 1 2.65 0v7.4M10.45 4.8v-.9a1.32 1.32 0 0 1 2.65 0v8.3M13.1 4.9a1.3 1.3 0 0 1 2.6 0v9.5l1.7-2.8c.7-1.1 2.1-1.4 2.6-.5.2.4.1.9-.1 1.5l-2.2 5.8c-.9 2.2-2.9 3.6-5.8 3.6-3.9 0-6.4-2.3-6.4-5.1z"/>"#
        }
        "gear" => {
            r#"<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>"#
        }
        "sparkle" => {
            r#"<path fill="currentColor" stroke-width=".5" d="M13.45 8.3Q14.5 14.65 20.85 15.7Q14.5 16.75 13.45 23.1Q12.4 16.75 6.05 15.7Q12.4 14.65 13.45 8.3zM7 5.7Q7.55 8.75 10.6 9.3Q7.55 9.85 7 12.9Q6.45 9.85 3.4 9.3Q6.45 8.75 7 5.7zM11.6 2.15Q12 4.1 13.95 4.5Q12 4.9 11.6 6.85Q11.2 4.9 9.25 4.5Q11.2 4.1 11.6 2.15z"/>"#
        }
        "person" => {
            r#"<circle cx="12" cy="12" r="9.3"/><ellipse cx="12" cy="10.2" rx="3.2" ry="3.5" fill="currentColor" stroke="none"/><path fill="currentColor" stroke="none" d="M5.2 18.2C6.7 16.5 9.2 15.4 12 15.4s5.3 1.1 6.8 2.8C17.1 20.2 14.7 21.4 12 21.4s-5.1-1.2-6.8-3.2z"/>"#
        }
        "brain" => {
            r#"<path d="M1.1 11.5C1 8.6 3.2 7.1 4 6.4C4.7 4.4 6.3 3.4 8 3.5C9.1 2.7 10.4 2.5 11.7 2.8C13.8 2.4 15.4 2.9 16.4 4C18.4 4.3 19.8 5.6 20 7.5C22 8.2 23.2 9.6 23 11.6C23 14.3 22 15.9 21.5 17C22.2 20 21.2 22 19.4 22.1C17.8 22.1 17.4 20.8 17.3 19.4C15 19.1 14 18.4 13.4 17.5C11.6 17.6 9.5 17.2 8.2 16.7C5.8 16.5 1.2 16.6 1.1 11.5z"/><path d="M8.2 3.6v3M2.9 8c.9.9 2 1.4 3.4 1.3M9.9 9.4c1.3 1 3.8.3 4.2-2.2M11.6 10.1c.4 2.8-.9 4.8-3.2 6.4M19.8 7.6c0 4-5 3.7-5.3 7.6-.2 1.6.2 2.6 1 3.4M19.1 15.7c1.2.3 2.6.1 3.5-.6"/>"#
        }
        "key" => {
            r#"<path d="M9.9 12.1A5.5 5.5 0 1 1 13.3 12.2V13.2L15.9 15.5L13.3 18.1L15.2 20L11.7 23.2L9.9 21.5z"/><circle cx="11.9" cy="5" r="1.35" fill="currentColor" stroke="none"/>"#
        }
        "card" => {
            r#"<rect x="2.1" y="4.8" width="20.5" height="15" rx="2.6"/><path stroke-width="2.1" d="M2.4 9.4h20"/><rect x="4.8" y="13.5" width="4.2" height="3.7" rx=".8" fill="currentColor" stroke="none"/>"#
        }
        "link" => {
            r#"<path d="M9.6 14.4a4.6 4.6 0 0 0 6.5 0l4-4a4.6 4.6 0 0 0-6.5-6.5l-1.2 1.2"/><path d="M14.4 9.6a4.6 4.6 0 0 0-6.5 0l-4 4a4.6 4.6 0 0 0 6.5 6.5l1.2-1.2"/>"#
        }
        "plug" => {
            r#"<path d="M1.8 10H7.6C9.4 10 9.8 6 13.2 6H17c.6 0 1 .4 1 1v10.7c0 .6-.4 1-1 1h-3.8c-3.4 0-3.8-4-5.6-4H1.8c-.5 0-.8-.3-.8-.8v-3.1c0-.5.3-.8.8-.8z"/><path stroke-width="1.9" d="M18.6 9.2h4.4M18.6 15.5h4.4"/>"#
        }
        "terminal" => {
            r#"<rect x="2" y="4.9" width="20" height="15.2" rx="2.3"/><path d="M4.9 7.9l2.8 2-2.8 2.1M9.4 12.2H13"/>"#
        }
        "lasso" => {
            r#"<ellipse cx="11.75" cy="10.4" rx="8.7" ry="6.8"/><path d="M11 17.1c-.1-2 1.2-3.1 3.2-3.1 2.2 0 3.4 1.3 3.4 3.3 0 1.9-.9 3.3-2.4 4"/>"#
        }
        "book" => {
            r#"<path d="M5.5 19.4V6.1a2 2 0 0 1 2-2h9.6a2 2 0 0 1 2 2v9.5a1.9 1.9 0 0 1-1.9 1.9H7.4a1.9 1.9 0 0 0 0 3.8h12"/><path d="M7.5 4.2v13.1M17.9 17.7v3.4"/>"#
        }
        "palette" => {
            r#"<path d="M13.2 3.5c5.2 0 9.2 2.1 9.2 5.8 0 3.1-3 3.6-4.5 4.2-1.4.6-1.5 1.9-.4 2.9 1.4 1.3 1.5 2.6.3 3.6-1 .8-2.7 1-4.6 1C6.9 21 1.7 17.4 1.7 12.35S6.9 3.5 13.2 3.5z"/><g fill="currentColor" stroke="none"><circle cx="5.3" cy="12.4" r="1.45"/><circle cx="8.8" cy="8.8" r="1.7"/><circle cx="13.4" cy="7.8" r="1.5"/><circle cx="17.9" cy="8.8" r="1.15"/></g><circle cx="11.9" cy="15.5" r="2"/>"#
        }
        "search" => {
            r#"<circle cx="10.4" cy="10.7" r="6.8"/><path stroke-width="2.3" d="M15.6 16l4.5 4.6"/>"#
        }
        "globe" => {
            r#"<circle cx="12" cy="12" r="9.2"/><ellipse cx="12" cy="12" rx="4.5" ry="9.2"/><path d="M2.8 12h18.4M12 2.8v18.4M4.5 7.1c4.8 2.4 10.2 2.4 15 0M4.5 16.9c4.8-2.4 10.2-2.4 15 0"/>"#
        }
        "power" => r#"<path d="M12 2.7v9M6.2 5.6a9 9 0 1 0 11.6 0"/>"#,
        "history" => r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3 1.8"/>"#,
        "bookmark" => r#"<path d="M6 5h12v15l-6-4-6 4z"/>"#,
        "home" => {
            r#"<path d="M1.5 11.6L11.9 2.8l10.5 8.9M4.2 10.2v9.2A1.6 1.6 0 0 0 5.8 21H18a1.6 1.6 0 0 0 1.6-1.6v-9.2M19.6 9V4.6h-1.7v2.2"/><path fill="currentColor" stroke="none" d="M9.3 21v-6.2c0-.4.3-.6.6-.6h4.1c.4 0 .6.2.6.6V21z"/>"#
        }
        "shield" => r#"<path d="M12 3l7 3v5.2c0 4.3-2.9 7.9-7 9.8-4.1-1.9-7-5.5-7-9.8V6z"/>"#,
        "sliders" => {
            r#"<path d="M2.8 7h10.4M17.7 7h4.2M2.8 12.6h4M11.4 12.6h10.5M2.8 18.3h10.4M17.7 18.3h4.2"/><ellipse cx="15.45" cy="7" rx="2.25" ry="1.95"/><ellipse cx="9.1" cy="12.6" rx="2.25" ry="1.95"/><ellipse cx="15.45" cy="18.3" rx="2.25" ry="1.95"/>"#
        }
        "gauge" => {
            r#"<circle cx="12" cy="12" r="9.2"/><g fill="currentColor" stroke="none"><circle cx="12" cy="6.9" r=".8"/><circle cx="8.4" cy="8.4" r=".8"/><circle cx="7" cy="12" r=".8"/><circle cx="8.4" cy="15.7" r=".8"/><circle cx="15.7" cy="15.7" r=".8"/><circle cx="17" cy="12" r=".8"/><path d="M10.8 12.1l5.4-3.9-3.6 5.6a1.2 1.2 0 0 1-1.8-1.7z"/></g>"#
        }
        "download" => {
            r#"<circle cx="12" cy="12" r="9.2"/><path d="M12 7.8v8.5M8.4 12.9l3.6 3.6 3.6-3.6"/>"#
        }
        "translate" => {
            r#"<path d="M5.5 3.6h12.7a3 3 0 0 1 3 3v7.7a3 3 0 0 1-3 3h-6.8L7.2 20.9v-3.6H5.5a3 3 0 0 1-3-3V6.6a3 3 0 0 1 3-3z"/><path d="M8.4 14.3l3.35-8 3.35 8M9.6 11.6h4.3"/>"#
        }
        "access" => {
            r#"<circle cx="12" cy="12" r="9.2"/><circle cx="12" cy="7.1" r="1.15" fill="currentColor" stroke="none"/><path stroke-width="1.7" d="M7.9 9.2c2.6.9 5.6.9 8.2 0M12 10v3.2l-1.8 5M12 13.2l1.8 5"/>"#
        }
        "wrench" => {
            r#"<path d="M2.2 6.2l4-3.8c.7-.5 1.5-.3 2 .3L13 8l-4.6 4.2-5.2-4.3c-1.1-.5-1.4-1.1-1-1.7zM12 13.3l7.3 7.7c1.3 1.2 2.3.9 2.9 0s.2-1.5-1-2.2l-7.8-7.3M16.2 11l-9.2 10.1c-1.1 1.2-3 1.3-4.1.1-1.1-1.1-1-3.1.2-4.1l10.1-9c-.6-2.7 1.6-6.1 5.4-5.9l1.5.4-3.2 3.3 1.2 2.6 2.5.9 1.7-2.9c.8 3.3-1.9 5.9-4.6 5.5M5.4 5.6l3.8 3.9M7 4.5l3.2 3.3"/><circle cx="4.9" cy="19.6" r=".9" fill="currentColor" stroke="none"/>"#
        }
        "undo" => r#"<path d="M4.4 14.1a7.6 7.6 0 1 0 7.5-7.6H8.4M12.4 3.1L8.2 7l4.2 4.2"/>"#,
        "info" => {
            r#"<circle cx="12" cy="12" r="9.2"/><path d="M10.2 11.2h1.9v5.7M10.2 16.9H15"/><circle cx="12" cy="7.8" r="1.15" fill="currentColor" stroke="none"/>"#
        }
        "puzzle" => {
            r#"<path d="M1.7 9.2V6.3a2.5 2.5 0 0 1 2.5-2.5h10.3A2.5 2.5 0 0 1 17 6.3v3.3c.6 0 1.4-1 3.2-1 1.7 0 2.9 1.4 2.9 3.4s-1.2 3.4-2.9 3.4c-1.8 0-2.6-.9-3.2-.9v3.3a2.5 2.5 0 0 1-2.5 2.5H4.2a2.5 2.5 0 0 1-2.5-2.5v-3.2c.7 0 1.4.8 3.1.8s2.6-1.4 2.6-3.4-.9-3.4-2.6-3.4-2.4.9-3.1.9z"/>"#
        }
        "arrow-up-right" => r#"<path d="M5 19L19 5M7.5 5H19v11.5"/>"#,
        "warning-fill" => {
            r#"<path fill="currentColor" stroke-width="1.5" d="M12 3.6c.6 0 1.1.3 1.4.8l7.9 13.7c.6 1.1-.2 2.4-1.4 2.4H4.1c-1.2 0-2-1.3-1.4-2.4l7.9-13.7c.3-.5.8-.8 1.4-.8z"/><path stroke="var(--card)" stroke-width="2.2" d="M12 9.4v4.4M12 17.2v.01"/>"#
        }
        "check-circle-fill" => {
            r#"<circle cx="12" cy="12" r="9.6" fill="currentColor" stroke="none"/><path stroke="var(--card)" stroke-width="1.9" d="M7.9 12.4l2.8 2.9 5.4-6"/>"#
        }
        "warning" => r#"<path d="M12 4.2l8.6 15H3.4z"/><path d="M12 10v4.2M12 16.9v.01"/>"#,
        "alert-mark" => {
            r#"<g fill="currentColor" stroke="none"><path d="M10.6 4.5a1.5 1.5 0 0 1 3 0l-.25 9.75a1.25 1.25 0 0 1-2.5 0z"/><circle cx="12.1" cy="19.25" r="1.75"/></g>"#
        }
        "refresh" => r#"<path d="M15.4 6.8h-3.1a6.9 6.9 0 1 0 6.9 6.9M11.4 3.1l4.5 3.8-4.2 4"/>"#,
        "textformat" => {
            r#"<path d="M3 18l4.8-12L12.6 18M4.7 14h6.2"/><path d="M15 11.2c.6-.8 1.5-1.2 2.7-1.2 1.8 0 2.8 1 2.8 2.7V18M20.5 13.8c-.6-.3-1.6-.4-2.5-.4-1.9 0-3.1.8-3.1 2.3 0 1.4 1.1 2.3 2.6 2.3 1.5 0 3-.9 3-2.6"/>"#
        }
        "photo" => {
            r#"<g transform="translate(.66 .66) scale(.945)"><rect x="3" y="5" width="18" height="14" rx="2.2"/><circle cx="8.2" cy="9.7" r="1.55" fill="currentColor" stroke="none"/><path fill="currentColor" stroke="none" d="M3.4 16.6l3.6-3.4c.5-.5 1.2-.5 1.7 0l1.4 1.3 4-3.8c.5-.5 1.3-.5 1.8 0l4.7 4.5v2.4a1.4 1.4 0 0 1-1.4 1.4H4.8a1.4 1.4 0 0 1-1.4-1.4z"/></g>"#
        }
        "doc" => {
            r#"<g transform="translate(1.15 1.2) scale(.9)"><path d="M6 3.5h7.5l5 5V19a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 19V5A1.5 1.5 0 0 1 6 3.5z"/><path d="M13.5 3.7v4.8h4.8"/></g>"#
        }
        "waveform" => r#"<path d="M3.5 10v4M7.5 7v10M12 4v16M16.5 8v8M20.5 10.5v3"/>"#,
        "film" => {
            r#"<rect x="4" y="4" width="16" height="16" rx="2.5"/><path d="M8 4v16M16 4v16M4 9h4M4 15h4M16 9h4M16 15h4M8 12h8"/>"#
        }
        "keyboard" => {
            r#"<rect x="4.6" y="7.6" width="14.8" height="8.8" rx="1.5"/><path fill="currentColor" stroke="none" d="M6.5 9h1v1.5h-1zM8.5 9h1v1.5h-1zM10.5 9h1v1.5h-1zM12.5 9h1v1.5h-1zM14.5 9h1v1.5h-1zM16.5 9h1v1.5h-1zM6.5 11.5h1v1h-1zM8.5 11.5h1v1h-1zM10.5 11.5h1v1h-1zM12.5 11.5h1v1h-1zM14.5 11.5h1v1h-1zM16.5 11.5h1v1h-1zM6.5 13.5h1v1h-1zM8.5 13.5h7v1h-7zM16.5 13.5h1v1h-1z"/>"#
        }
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
