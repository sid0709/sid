use super::{
    InternalUrl, PageSnapshot, about::about_sid, agent, appearance::appearance, browsing,
    content::site_settings, privacy::privacy, search::search, start_page::start_page, system,
};

pub(super) fn section(id: &str, url: &InternalUrl, snap: &PageSnapshot) -> (&'static str, String) {
    match id {
        "agent" => ("How Sid works for you.", agent::agent(snap)),
        "profiles" => (
            "Each profile keeps its own browsing data and choices.",
            browsing::profiles(snap) + &super::transfer::page(snap),
        ),
        "memory" => (
            "What Sid remembers for future runs.",
            super::vault::page(snap),
        ),
        "sign-in" => (
            "Saved passwords and accounts.",
            super::autofill::sign_in(snap),
        ),
        "autofill" => (
            "Manage information used in forms.",
            super::autofill::autofill(snap),
        ),
        "connected-apps" => (
            "Accounts Sid may use for you.",
            super::connections::apps(snap),
        ),
        "plugins" => (
            "Skills and integrations.",
            agent::plugins(snap) + &super::connections::mcp(snap),
        ),
        "command-line" => ("Open Sid from a terminal.", super::command_line::page()),
        "lasso" => (
            "Select part of a page to ask Sid about it.",
            super::lasso::page(snap),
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
