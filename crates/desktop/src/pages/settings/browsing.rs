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
    let pages = if mode == "pages" {
        card(&pages)
    } else {
        String::new()
    };
    card(&start) + &pages + &card(&quit)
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
