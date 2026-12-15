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
        ("start", "Open the Start Page"),
        ("resume", "Continue where you left off"),
        ("pages", "Open a specific page or set of pages"),
    ];
    let start = row(
        "When Sid starts",
        "Continue where you left off opens the windows and tabs you had open when you quit.",
        &popup(
            "startup-mode",
            "onStartup",
            "When Sid starts",
            &choices,
            mode,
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
    let mut quit = row(
        "Warn before quitting",
        "Ask for confirmation when you quit Sid from this window.",
        &switch(
            "warn-on-quit",
            "onStartup",
            "Warn before quitting",
            preferences.warn_on_quit,
        ),
    );
    if cfg!(target_os = "macos") {
        quit.push_str(&row(
            "Hold ⌘Q to quit",
            "Sid quits only when ⌘Q is held down for a moment, so a stray press does not close every window. Quit Sid in the menu still quits at once.",
            &switch(
                "hold-to-quit",
                "onStartup",
                "Hold ⌘Q to quit",
                !preferences.quit_at_once,
            ),
        ));
    }
    let pages = if mode == "pages" {
        card(&pages)
    } else {
        String::new()
    };
    card(&start) + &pages + &card(&quit)
}

pub(super) fn default_browser(snap: &PageSnapshot) -> String {
    let status = snap.default_browser;
    let heading = match status {
        Some(true) => "Sid is your default browser",
        Some(false) => "Sid isn’t your default browser",
        None => "Default web browser",
    };
    let button = if snap.guest || status == Some(true) {
        String::new()
    } else {
        submit("default-browser", "open", "defaultBrowser", "Make Default")
    };
    let entry = row(
        heading,
        "Choose which browser opens links from other apps.",
        &button,
    );
    if snap.guest || status == Some(true) {
        return card(&entry);
    }
    card(
        &(entry
            + &row(
                "Ask at launch",
                "A bar offers to make Sid the default browser when you open a window.",
                &switch(
                    "default-browser-ask",
                    "defaultBrowser",
                    "Ask at launch",
                    !snap.preferences.default_browser_dismissed,
                ),
            )),
    )
}
