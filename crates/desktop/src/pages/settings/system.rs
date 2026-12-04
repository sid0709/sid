use super::{PageSnapshot, controls::*};

pub(super) fn languages(snap: &PageSnapshot) -> String {
    let web = &snap.preferences.web;
    card(&[
        row(
            "Your languages",
            "Websites receive this ordered list. Use comma-separated language tags, such as en-US, ko. Leave it empty to use Chromium’s default.",
            &form("languages", "languages", &input("value", "Website languages", &web.languages.join(", "), "Chromium default"), "Save"),
        ),
        row(
            "Use Google Translate",
            "Enable the Translate command. It sends page text to Google when you use it.",
            &switch("page-translation", "languages", "Use Google Translate", web.page_translation),
        ),
        row("Spell check", "Check spelling as you type in web pages.", &switch("spellcheck", "languages", "Spell check", web.spellcheck)),
    ].concat())
}

pub(super) fn accessibility(snap: &PageSnapshot) -> String {
    card(
        &[
            row(
                "Navigate pages with a text cursor",
                "Move through web pages using the keyboard.",
                &switch(
                    "caret",
                    "accessibility",
                    "Caret browsing",
                    snap.preferences.web.caret_browsing,
                ),
            ),
            row_link(
                "Font size and page zoom",
                "",
                "sid://settings/appearance#page-display",
            ),
        ]
        .concat(),
    )
}

pub(super) fn performance(snap: &PageSnapshot) -> String {
    super::performance::pause(snap)
        + &card(
            &[
                row(
                    "Preload pages",
                    "Let Chromium predict and load pages you may visit next.",
                    &switch(
                        "preload",
                        "performance",
                        "Preload pages",
                        snap.preferences.web.preload_pages,
                    ),
                ),
                row_link(
                    "Graphics",
                    "View Chromium’s rendering information.",
                    "sid://gpu",
                ),
                row_link("Tab lifecycle", "View tab diagnostics.", "sid://discards"),
            ]
            .concat(),
        )
}

pub(super) fn system(snap: &PageSnapshot) -> String {
    let folder = if snap.guest {
        String::new()
    } else {
        row(
            "Sid’s folder",
            &snap.profile_path,
            &submit("reveal-profile", "open", "system", "Show folder"),
        )
    };
    let graphics = if snap.guest {
        String::new()
    } else {
        let (enabled, requires_restart) = snap.graphics;
        row(
            "Use graphics acceleration when available",
            if requires_restart {
                "Restart Sid to apply this change."
            } else {
                "Applies to Chromium across all profiles."
            },
            &switch(
                "graphics-acceleration",
                "system",
                "Graphics acceleration",
                enabled,
            ),
        )
    };
    card(
        &[
            graphics,
            row(
                "Open your computer’s proxy settings",
                "",
                &submit("network-settings", "open", "system", "Open system settings"),
            ),
            folder,
            row_link(
                "System information",
                "View this build and profile.",
                "sid://system",
            ),
            row_link("Graphics", "View rendering information.", "sid://gpu"),
            row_link(
                "Sandbox",
                "View process isolation information.",
                "sid://sandbox",
            ),
        ]
        .concat(),
    )
}

pub(super) fn reset() -> String {
    card(&row(
        "Restore settings to their original defaults",
        "Restore appearance, search, startup, downloads and site permissions. Bookmarks and history are kept.",
        &confirm(
            "reset",
            "confirm",
            "reset",
            "Reset settings",
            "Restore the browser preferences for this profile?",
        ),
    ))
}
