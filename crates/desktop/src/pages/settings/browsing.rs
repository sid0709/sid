use super::{PageSnapshot, controls::*};

pub(super) fn startup(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "Open the start page",
            "Guest tabs are discarded when the window closes.",
            "",
        ));
    }
    let preferences = &snap.preferences;
    let mode = if preferences.open_startup_pages {
        "pages"
    } else if snap.restore_session {
        "resume"
    } else {
        "start"
    };
    let choices = [
        ("start", "Open the start page"),
        ("resume", "Continue where you left off"),
        ("pages", "Open a specific set of pages"),
    ];
    let mode = row(
        "When Sid starts",
        "",
        &form(
            "startup-mode",
            "onStartup",
            &select("value", "When Sid starts", &choices, mode),
            "Save",
        ),
    );
    let mut pages: String = preferences
        .startup_pages
        .iter()
        .map(|address| {
            row(
                address,
                "",
                &submit("startup-remove", address, "onStartup", "Remove"),
            )
        })
        .collect();
    pages.push_str(&row(
        "Add a page",
        "",
        &form(
            "startup-add",
            "onStartup",
            &input("value", "Page address", "", "https://example.com"),
            "Add",
        ),
    ));
    pages.push_str(&row(
        "Use current pages",
        "Replace this list with the websites open in this window.",
        &submit("startup-current", "use", "onStartup", "Use current pages"),
    ));
    let quit = row(
        "Warn before quitting",
        "Ask for confirmation when you quit Sid from this window.",
        &switch(
            "warn-on-quit",
            "onStartup",
            "Warn before quitting",
            preferences.warn_on_quit,
        ),
    );
    card(&(mode + &quit)) + &group("Startup pages", "", &pages)
}

pub(super) fn downloads(snap: &PageSnapshot) -> String {
    let prefs = &snap.preferences.downloads;
    let directory = prefs
        .directory
        .clone()
        .or_else(dirs::download_dir)
        .map_or_else(
            || "Platform default".into(),
            |path| path.display().to_string(),
        );
    let location_controls = [
        submit("downloads-folder", "choose", "downloads", "Change…"),
        if prefs.directory.is_some() {
            submit("download-directory", "default", "downloads", "Use default")
        } else {
            String::new()
        },
    ]
    .concat();
    card(
        &[
            row(
                "Location",
                &directory,
                &format!(r#"<div class="form-controls">{location_controls}</div>"#),
            ),
            row(
                "Ask where to save each file before downloading",
                "",
                &switch(
                    "download-prompt",
                    "downloads",
                    "Ask where to save each file",
                    prefs.prompt,
                ),
            ),
            row(
                "Show downloads when they’re done",
                "Open Downloads after a file finishes in the browser.",
                &switch(
                    "download-completion",
                    "downloads",
                    "Show completed downloads",
                    prefs.show_on_completion,
                ),
            ),
            row(
                "Open the folder",
                "",
                &submit("downloads-folder", "reveal", "downloads", "Show folder"),
            ),
            row_link(
                "Download history",
                "See the files downloaded during this session.",
                "sid://downloads",
            ),
        ]
        .concat(),
    )
}

pub(super) fn default_browser() -> String {
    card(&row(
        "Default web browser",
        "Choose the browser that opens links from other apps.",
        &submit(
            "default-browser",
            "open",
            "defaultBrowser",
            "Open system settings",
        ),
    ))
}

pub(super) fn profiles(snap: &PageSnapshot) -> String {
    let import = if snap.guest {
        String::new()
    } else {
        row(
            "Import browsing data",
            "Bring bookmarks and history from another browser into this profile.",
            &submit("import-profile", "open", "profiles", "Import…"),
        )
    };
    card(
        &[
            row("Current profile", &snap.profile_name, ""),
            row(
                "Manage profiles",
                "Open, add, rename, or remove a local profile.",
                &submit("profiles", "open", "profiles", "Open profiles"),
            ),
            import,
        ]
        .concat(),
    )
}
