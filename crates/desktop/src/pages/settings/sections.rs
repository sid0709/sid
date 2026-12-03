use super::{
    InternalUrl, PageSnapshot, about::about_sid, agent, appearance::appearance, browsing,
    content::site_settings, controls::*, privacy::privacy, search::search, start_page::start_page,
    system,
};

pub(super) fn section(id: &str, url: &InternalUrl, snap: &PageSnapshot) -> (&'static str, String) {
    match id {
        "agent" => ("How Sid works for you.", agent::agent(snap)),
        "profiles" => (
            "Each profile keeps its own browsing data and choices.",
            browsing::profiles(snap),
        ),
        "memory" => ("What Sid remembers for future runs.", agent::memory(snap)),
        "sign-in" => (
            "Saved passwords and accounts.",
            capability(
                "Saved passwords",
                "A password store is unavailable in this build.",
            ),
        ),
        "autofill" => (
            "Manage information used in forms.",
            capability(
                "Payment methods and addresses",
                "Storage and autofill for payments and addresses are unavailable in this build.",
            ),
        ),
        "connected-apps" => (
            "Accounts Sid may use for you.",
            capability(
                "Connected accounts",
                "Account connections are unavailable in this build.",
            ),
        ),
        "plugins" => ("Skills and integrations.", agent::plugins(snap)),
        "command-line" => ("Open Sid from a terminal.", command_line()),
        "lasso" => (
            "Select part of a page to ask Sid about it.",
            capability(
                "Lasso",
                "Page selection shortcuts are unavailable in this build.",
            ),
        ),
        "diary" => ("What Sid did, day by day.", super::diary::page(snap)),
        "appearance" => (
            "How Sid looks, from its tabs to its text.",
            appearance(snap),
        ),
        "search" => (
            "Choose an engine and shortcuts for searching sites.",
            search(snap),
        ),
        "defaultBrowser" => (
            "Choose which browser opens links from other apps.",
            browsing::default_browser(),
        ),
        "onStartup" => (
            "Choose what Sid opens when you launch this profile.",
            browsing::startup(snap),
        ),
        "start-page" => (
            "Choose what appears when you open a new tab.",
            start_page(snap),
        ),
        "privacy" => ("Browsing data, cookies and privacy.", privacy(snap)),
        "content" => (
            "What sites may do, and the devices they may use.",
            site_settings(url, snap),
        ),
        "performance" => (
            "Manage preloading and inspect browser performance.",
            system::performance(snap),
        ),
        "downloads" => (
            "Where downloads go, and what happens when they finish.",
            browsing::downloads(snap),
        ),
        "languages" => (
            "Website languages and spell check.",
            system::languages(snap),
        ),
        "accessibility" => (
            "Ways to read and move through pages more easily.",
            system::accessibility(snap),
        ),
        "system" => (
            "System settings, Sid’s folders and engine diagnostics.",
            system::system(snap),
        ),
        "reset" => ("Put Sid’s settings back as they were.", system::reset()),
        "help" => ("Sid’s version and open-source notices.", about_sid()),
        _ => ("", String::new()),
    }
}

fn capability(title: &str, message: &str) -> String {
    card(&row(title, message, ""))
}

fn command_line() -> String {
    let example = if cfg!(target_os = "macos") {
        "open -a SID https://example.com"
    } else {
        "sid https://example.com"
    };
    card(&row(
        "Open a website",
        "Pass the website address when launching Sid.",
        &format!("<code>{example}</code>"),
    ))
}
