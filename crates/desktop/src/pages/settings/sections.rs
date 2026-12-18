use super::{
    InternalUrl, PageSnapshot, about::about_sid, agent, appearance::appearance, browsing,
    content::site_settings, privacy::privacy, search::search, start_page::start_page, system,
};

pub(super) fn section(id: &str, url: &InternalUrl, snap: &PageSnapshot) -> String {
    match id {
        "agent" => {
            super::ai_features::ai_features(snap)
                + &agent::agent(snap)
                + &super::schedules::page(snap)
                + &super::routines::page(snap)
        }
        "profiles" => super::profiles::page(snap),
        "account" => super::account::page(snap),
        "memory" => super::vault::page(snap),
        "keys" => super::keys::page(snap),
        "sign-in" => super::autofill::sign_in(snap),
        "autofill" => super::autofill::autofill(snap),
        "connected-apps" => super::connections::apps(url, snap),
        "plugins" => super::plugins::page(snap),
        "command-line" => super::command_line::page(snap),
        "lasso" => super::lasso::page(snap),
        "diary" => super::diary::page(snap),
        "appearance" => appearance(snap),
        "search" => search(snap),
        "defaultBrowser" => browsing::default_browser(snap),
        "onStartup" => browsing::startup(snap),
        "start-page" => start_page(snap),
        "webapps" => super::web_apps::page(snap),
        "privacy" => privacy(snap),
        "history" => super::library::history(url, snap),
        "bookmarks" => super::library::bookmarks(url, snap),
        "collections" => super::collections::page(snap),
        "annotations" => super::annotations::page(snap),
        "content" => site_settings(url, snap),
        "performance" => super::performance::page(snap),
        "downloads" => super::downloads::page(snap),
        "languages" => super::languages::page(snap),
        "tor" => super::tor::page(snap),
        "gestures" => super::gestures::page(snap),
        "accessibility" => super::accessibility::page(snap),
        "system" => system::system(snap),
        "reset" => system::reset(),
        "help" => about_sid(snap),
        _ => String::new(),
    }
}
