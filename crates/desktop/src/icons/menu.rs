//! The glyphs the canvas draws in its menus, panels and rows, with the artwork and the stroke it
//! gives them: the browser menu, the extensions' panel, the tab actions, and the foot of the sidebar.

pub(super) const SHAPES: &[(&str, (f32, &str))] = &[
    (
        "menu-new-tab",
        (
            2.,
            r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M12 9v6M9 12h6"/>"#,
        ),
    ),
    (
        "menu-new-window",
        (
            2.,
            r#"<rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M3 9h18"/>"#,
        ),
    ),
    (
        "menu-private",
        (
            2.,
            r#"<path d="M3 11c3-1 6-1.5 9-1.5S18 10 21 11"/><path d="M6 10l1.5-5h9L18 10"/><circle cx="8" cy="16" r="2.6"/><circle cx="16" cy="16" r="2.6"/><path d="M10.6 16h2.8"/>"#,
        ),
    ),
    (
        "menu-history",
        (
            2.,
            r#"<path d="M3.5 12a8.5 8.5 0 1 0 2.5-6L3.5 8.5"/><path d="M3.5 4v4.5H8"/><path d="M12 8v4.5l3 2"/>"#,
        ),
    ),
    (
        "menu-download",
        (
            2.,
            r#"<path d="M12 4v11"/><path d="M7 10.5l5 5 5-5"/><path d="M5 20h14"/>"#,
        ),
    ),
    (
        "menu-bookmark",
        (
            2.,
            r#"<path d="M6 4h10a2 2 0 0 1 2 2v14l-7-4-7 4V6a2 2 0 0 1 2-2z"/>"#,
        ),
    ),
    (
        "menu-extension",
        (
            1.9,
            r#"<path d="M9 4.5a2 2 0 1 1 4 0V6h3.5a1.5 1.5 0 0 1 1.5 1.5V11h1.5a2 2 0 1 1 0 4H18v3.5a1.5 1.5 0 0 1-1.5 1.5H13v-1.5a2 2 0 1 0-4 0V20H5.5A1.5 1.5 0 0 1 4 18.5V15h1.5a2 2 0 1 0 0-4H4V7.5A1.5 1.5 0 0 1 5.5 6H9z"/>"#,
        ),
    ),
    (
        "menu-agent",
        (
            0.,
            r#"<path fill="black" d="M12 2.5l2.2 6.3 6.3 2.2-6.3 2.2L12 19.5l-2.2-6.3L3.5 11l6.3-2.2z"/>"#,
        ),
    ),
    (
        "menu-print",
        (
            2.,
            r#"<path d="M7 9V4h10v5"/><rect x="4" y="9" width="16" height="8" rx="2"/><path d="M7 14h10v6H7z"/>"#,
        ),
    ),
    (
        "menu-translate",
        (
            2.,
            r#"<path d="M4 6h9M8.5 4v2M6 6c.5 3 2.5 5.5 5 7M11 6c-.6 3.2-2.8 6-6 7.5"/><path d="M13 20l4-9 4 9M14.5 17h5"/>"#,
        ),
    ),
    (
        "menu-find",
        (
            2.2,
            r#"<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4-4"/>"#,
        ),
    ),
    (
        "menu-settings",
        (
            2.,
            r#"<circle cx="12" cy="12" r="3"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>"#,
        ),
    ),
    (
        "menu-help",
        (
            2.,
            r#"<circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.6 2.6 0 0 1 5 1c0 1.8-2.5 2.2-2.5 3.8M12 17.5v.01"/>"#,
        ),
    ),
    (
        "menu-zoom",
        (
            2.,
            r#"<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4-4M8.5 11h5M11 8.5v5"/>"#,
        ),
    ),
    ("menu-minus", (2.6, r#"<path d="M5 12h14"/>"#)),
    ("menu-plus", (2.6, r#"<path d="M12 5v14M5 12h14"/>"#)),
    // The plus of the button that makes a space, which is thinner than the zoom's.
    ("menu-add", (2.2, r#"<path d="M12 5v14M5 12h14"/>"#)),
    (
        "menu-layout",
        (
            2.,
            r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9.5 4v16"/>"#,
        ),
    ),
    (
        "menu-vertical",
        (
            2.,
            r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9.5 4v16"/><path d="M5.8 8.5h1M5.8 12h1"/>"#,
        ),
    ),
    (
        "menu-horizontal",
        (
            2.,
            r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 9.5h18"/><path d="M9.5 4v5.5"/>"#,
        ),
    ),
    (
        "menu-moon",
        (
            2.,
            r#"<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>"#,
        ),
    ),
    (
        "menu-sun",
        (
            2.,
            r#"<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4"/>"#,
        ),
    ),
    ("menu-chevron", (2.6, r#"<path d="M9 6l6 6-6 6"/>"#)),
    ("menu-chevron-soft", (2.2, r#"<path d="M9 6l6 6-6 6"/>"#)),
    ("menu-check", (2.8, r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#)),
    (
        "menu-sync-check",
        (3., r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#),
    ),
    (
        "menu-store",
        (
            2.,
            r#"<path d="M4 9l1.5-5h13L20 9"/><path d="M4 9h16v10a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1z"/><path d="M9 13h6"/>"#,
        ),
    ),
    (
        "menu-organize",
        (
            2.,
            r#"<rect x="3" y="5" width="13" height="14" rx="2.5"/><path d="M19 3.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z"/><path d="M7 10h5M7 14h3"/>"#,
        ),
    ),
    (
        "menu-spaces",
        (
            2.,
            r#"<rect x="3" y="6" width="12" height="13" rx="2.5"/><path d="M7 6V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-4"/>"#,
        ),
    ),
    (
        "menu-archive",
        (
            2.,
            r#"<rect x="3" y="4" width="18" height="5" rx="1.5"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9"/><path d="M10 13h4"/>"#,
        ),
    ),
    (
        "menu-pin",
        (
            2.,
            r#"<path d="M9 4h6l-1 5 3 3v2H7v-2l3-3z"/><path d="M12 14v6"/>"#,
        ),
    ),
    (
        "menu-pin-filled",
        (
            2.,
            r#"<path fill="black" d="M9 4h6l-1 5 3 3v2H7v-2l3-3z"/><path d="M12 14v6"/>"#,
        ),
    ),
    (
        "menu-gear",
        (
            2.,
            r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>"#,
        ),
    ),
    (
        "menu-shield",
        (
            2.2,
            r#"<path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/><path d="M9 12l2 2 4-4"/>"#,
        ),
    ),
    (
        "menu-puzzle",
        (
            1.9,
            r#"<path d="M9 4.5a2 2 0 1 1 4 0V6h3.5a1.5 1.5 0 0 1 1.5 1.5V11h1.5a2 2 0 1 1 0 4H18v3.5a1.5 1.5 0 0 1-1.5 1.5H13v-1.5a2 2 0 1 0-4 0V20H5.5A1.5 1.5 0 0 1 4 18.5V15h1.5a2 2 0 1 0 0-4H4V7.5A1.5 1.5 0 0 1 5.5 6H9z"/>"#,
        ),
    ),
    (
        "menu-dots",
        (
            0.,
            r#"<g fill="black"><circle cx="12" cy="5.5" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="12" cy="18.5" r="1.8"/></g>"#,
        ),
    ),
    ("menu-close", (2.4, r#"<path d="M6 6l12 12M18 6L6 18"/>"#)),
    ("menu-chevron-down", (2.4, r#"<path d="M6 9l6 6 6-6"/>"#)),
    ("menu-chevron-up", (2.4, r#"<path d="M6 15l6-6 6 6"/>"#)),
    (
        "menu-key",
        (
            2.,
            r#"<circle cx="8" cy="15" r="4"/><path d="M11 12l8-8M16 7l2.5 2.5M14 9l2 2"/>"#,
        ),
    ),
    (
        "menu-place",
        (
            2.,
            r#"<path d="M12 21s-6-5.4-6-10a6 6 0 0 1 12 0c0 4.6-6 10-6 10z"/><circle cx="12" cy="11" r="2.2"/>"#,
        ),
    ),
    (
        "menu-card",
        (
            2.,
            r#"<rect x="3" y="6" width="18" height="13" rx="2.5"/><path d="M3 10.5h18M7 15h3"/>"#,
        ),
    ),
    ("menu-person-add", (2.4, r#"<path d="M12 5v14M5 12h14"/>"#)),
    (
        "menu-guest",
        (
            2.2,
            r#"<circle cx="12" cy="9" r="3.5"/><path d="M5.5 19.5c1.3-3 3.8-4.5 6.5-4.5s5.2 1.5 6.5 4.5"/>"#,
        ),
    ),
    (
        "menu-sync",
        (
            2.6,
            r#"<path d="M20 11a8 8 0 0 0-14.6-4.5M4 4v3h3M4 13a8 8 0 0 0 14.6 4.5M20 20v-3h-3"/>"#,
        ),
    ),
    (
        "menu-home",
        (
            2.,
            r#"<path d="M3.5 11.5L12 4l8.5 7.5"/><path d="M5.5 10v9.5h13V10"/><path d="M10 19.5v-5h4v5"/>"#,
        ),
    ),
    (
        "menu-collections",
        (
            2.,
            r#"<rect x="3.5" y="8" width="13" height="12" rx="2.5"/><path d="M7.5 8V6.5A2.5 2.5 0 0 1 10 4h8.5A2.5 2.5 0 0 1 21 6.5V14a2.5 2.5 0 0 1-2.5 2.5H16.5"/>"#,
        ),
    ),
    (
        "menu-reading",
        (
            2.,
            r#"<path d="M12 7.5C10.5 6 8 5.5 4 5.5v12c4 0 6.5.5 8 2 1.5-1.5 4-2 8-2v-12c-4 0-6.5.5-8 2z"/><path d="M12 7.5v12"/>"#,
        ),
    ),
    (
        "menu-tab",
        (
            2.,
            r#"<rect x="8" y="8" width="12" height="12" rx="2.5"/><path d="M16 8V6.5A2.5 2.5 0 0 0 13.5 4h-7A2.5 2.5 0 0 0 4 6.5v7A2.5 2.5 0 0 0 6.5 16H8"/>"#,
        ),
    ),
    (
        "menu-split",
        (
            2.,
            r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M12 4v16"/>"#,
        ),
    ),
    (
        "menu-link",
        (
            2.,
            r#"<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>"#,
        ),
    ),
    (
        "menu-fullscreen",
        (
            2.,
            r#"<path d="M4 9V5h4"/><path d="M16 5h4v4"/><path d="M20 15v4h-4"/><path d="M8 19H4v-4"/>"#,
        ),
    ),
    (
        "menu-star",
        (
            2.,
            r#"<path d="M12 4.2l2.4 4.9 5.4.8-3.9 3.8.9 5.4-4.8-2.5-4.8 2.5.9-5.4-3.9-3.8 5.4-.8z"/>"#,
        ),
    ),
    (
        "menu-star-filled",
        (
            2.,
            r#"<path fill="black" d="M12 4.2l2.4 4.9 5.4.8-3.9 3.8.9 5.4-4.8-2.5-4.8 2.5.9-5.4-3.9-3.8 5.4-.8z"/>"#,
        ),
    ),
    (
        "menu-globe",
        (
            2.,
            r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17"/><path d="M12 3.5c2.4 2.4 3.4 5.2 3.4 8.5s-1 6.1-3.4 8.5c-2.4-2.4-3.4-5.2-3.4-8.5s1-6.1 3.4-8.5z"/>"#,
        ),
    ),
    (
        "menu-info",
        (
            2.,
            r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5"/><path d="M12 8h.01"/>"#,
        ),
    ),
    (
        "menu-people",
        (
            2.,
            r#"<circle cx="9" cy="9" r="3.2"/><path d="M3.5 19c1-3.2 3.1-4.8 5.5-4.8s4.5 1.6 5.5 4.8"/><path d="M15.5 6.2a3.2 3.2 0 0 1 0 5.6"/><path d="M17.5 14.6c1.6.7 2.6 2.1 3 4.4"/>"#,
        ),
    ),
    (
        "menu-send",
        (
            2.,
            r#"<path d="M20.5 4L3.5 11l6.5 2.5L12.5 20z"/><path d="M10 13.5L20.5 4"/>"#,
        ),
    ),
    (
        "menu-pencil",
        (
            2.,
            r#"<path d="M4.5 19.5l1-4.2L16 4.8a2 2 0 0 1 2.8 0l.4.4a2 2 0 0 1 0 2.8L8.7 18.5z"/><path d="M14 7l3 3"/>"#,
        ),
    ),
];
