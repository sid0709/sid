//! The icons of the strip of tabs and of the toolbar that the canvas draws and the rest of the app
//! does not: the chevron of the tab actions, the glyphs of the spaces, and the tools that tidy and
//! clear the day's tabs.

pub(super) const SHAPES: &[(&str, (f32, &str))] = &[
    // The × of a tab, which is drawn small and heavy.
    ("tab-close", (2.8, r#"<path d="M6 6l12 12M18 6L6 18"/>"#)),
    ("tab-actions", (2.4, r#"<path d="M6 9l6 6 6-6"/>"#)),
    // The folder at the start of a group's label in the strip, drawn a little heavier than the
    // folders of the sidebar.
    (
        "group-folder",
        (
            2.2,
            r#"<path d="M3.5 7.5a2 2 0 0 1 2-2h3.6l2 2.2h7.4a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>"#,
        ),
    ),
    // The agent's panel made as big as the window, and made small again.
    (
        "expand",
        (
            2.,
            r#"<path d="M14 4h6v6M10 20H4v-6M20 4l-6.5 6.5M4 20l6.5-6.5"/>"#,
        ),
    ),
    (
        "shrink",
        (
            2.,
            r#"<path d="M4 14h6v6M20 10h-6V4M14 10l6.5-6.5M10 14l-6.5 6.5"/>"#,
        ),
    ),
    // A group of the sidebar, open and shut.
    (
        "folder-open",
        (
            2.,
            r#"<path d="M3.5 17.5V7.5a2 2 0 0 1 2-2h3.6l2 2.2h6.4a2 2 0 0 1 2 2v1.3"/><path d="M3.5 17.5l2.4-5.6a2 2 0 0 1 1.8-1.2h12.8l-2.6 6.4a2 2 0 0 1-1.9 1.4z"/>"#,
        ),
    ),
    (
        "folder-closed",
        (
            2.,
            r#"<path d="M3.5 7.5a2 2 0 0 1 2-2h3.6l2 2.2h7.4a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>"#,
        ),
    ),
    // The tools of the agent's panel, beside the clock of the history.
    (
        "tab-chat",
        (
            2.2,
            r#"<path d="M20 12a8 8 0 0 1-11.8 7L4 20l1.1-4A8 8 0 1 1 20 12z"/>"#,
        ),
    ),
    (
        "tab-runs",
        (
            2.2,
            r#"<path d="M20 11a8 8 0 0 0-14.6-4.5M4 4v3h3M4 13a8 8 0 0 0 14.6 4.5M20 20v-3h-3"/>"#,
        ),
    ),
    // What plays in the sidebar's card: the two bars and the triangle, filled.
    (
        "media-pause",
        (
            0.,
            r#"<g fill="black"><rect x="6.5" y="5" width="4" height="14" rx="1.2"/><rect x="13.5" y="5" width="4" height="14" rx="1.2"/></g>"#,
        ),
    ),
    (
        "media-play",
        (0., r#"<path fill="black" d="M8 5.5v13l10.5-6.5z"/>"#),
    ),
    (
        "space-sun",
        (
            2.2,
            r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.8v2.2M12 19v2.2M2.8 12H5M19 12h2.2M5.5 5.5l1.6 1.6M16.9 16.9l1.6 1.6M5.5 18.5l1.6-1.6M16.9 7.1l1.6-1.6"/>"#,
        ),
    ),
    (
        "space-shapes",
        (
            2.2,
            r#"<path d="M12 3.5l4 6.5H8z"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/><circle cx="7.5" cy="17" r="3.5"/>"#,
        ),
    ),
    (
        "space-plane",
        (
            2.,
            r#"<path d="M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z"/>"#,
        ),
    ),
    (
        "broom",
        (
            2.,
            r#"<path d="M16 22l-1-4"/><path d="M19 14a1 1 0 0 0 1-1v-1a2 2 0 0 0-2-2h-3a1 1 0 0 1-1-1V4a2 2 0 0 0-4 0v5a1 1 0 0 1-1 1H6a2 2 0 0 0-2 2v1a1 1 0 0 0 1 1"/><path d="M5 14h14l1.97 6.77A1 1 0 0 1 20 22H4a1 1 0 0 1-.97-1.23z"/><path d="M8 22l1-4"/>"#,
        ),
    ),
];
