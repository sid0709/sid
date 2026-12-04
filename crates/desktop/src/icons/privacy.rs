//! The marks of the blocker and of a profile's proxy.

pub(super) const SHAPES: &[(&str, (f32, &str))] = &[
    (
        "checkmark-shield",
        (
            1.8,
            r#"<path d="M12 2.8 19.5 5.6v5.6c0 4.9-3.1 8.4-7.5 10-4.4-1.6-7.5-5.1-7.5-10V5.6z"/><path d="m8.6 11.9 2.4 2.4 4.5-4.8"/>"#,
        ),
    ),
    (
        "shield-slash",
        (
            1.8,
            r#"<path d="M8.3 4.2 12 2.8l7.5 2.8v5.6c0 1.5-.3 2.9-.8 4.1M16.6 18.1c-1.2 1.4-2.8 2.4-4.6 3.1-4.4-1.6-7.5-5.1-7.5-10V6.4M3.8 3.4l16.4 17.2"/>"#,
        ),
    ),
    (
        "shield-lefthalf",
        (
            1.8,
            r#"<path d="M12 2.8 19.5 5.6v5.6c0 4.9-3.1 8.4-7.5 10-4.4-1.6-7.5-5.1-7.5-10V5.6z"/><path d="M12 2.8 4.5 5.6v5.6c0 4.9 3.1 8.4 7.5 10z" fill="black"/>"#,
        ),
    ),
    (
        "network",
        (
            1.6,
            r#"<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4.2" ry="9"/><path d="M3.7 8.8h16.6M3.7 15.2h16.6"/>"#,
        ),
    ),
    (
        "warning-fill",
        (
            0.,
            r#"<path fill="black" fill-rule="evenodd" d="M10.3 3.9a2 2 0 0 1 3.4 0l8.1 13.9a2 2 0 0 1-1.7 3H3.9a2 2 0 0 1-1.7-3zM11 8.7v6h2v-6zm1 7.5a1.3 1.3 0 1 0 0 2.6 1.3 1.3 0 0 0 0-2.6z"/>"#,
        ),
    ),
    (
        "check-circle-fill",
        (
            0.,
            r#"<path fill="black" fill-rule="evenodd" d="M12 2.5a9.5 9.5 0 1 1 0 19 9.5 9.5 0 0 1 0-19zM6.8 12.3l1.6-1.6 2.4 2.4 4.8-5 1.6 1.6-6.4 6.6z"/>"#,
        ),
    ),
];
