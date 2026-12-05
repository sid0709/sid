mod about;
mod accessibility;
mod agent;
mod ai_features;
mod appearance;
mod autofill;
mod browsing;
mod command_line;
mod connections;
mod content;
mod controls;
mod diagnostics;
mod diary;
mod display;
mod downloads;
mod extensions;
mod find;
mod history_days;
mod icons;
mod languages;
mod lasso;
mod library;
mod navigation;
mod performance;
mod plugins;
mod privacy;
mod profiles;
mod runs;
mod search;
mod sections;
mod shields;
mod start_page;
mod system;
pub(super) mod theme;
mod transfer;
mod vault;

use browser_core::InternalUrl;

use super::{CEF_VERSION, CHROMIUM_VERSION, PageSnapshot, SID_VERSION, frame::esc};
use icons::icon;

pub(super) fn page(
    url: &InternalUrl,
    snap: &PageSnapshot,
    request: &engine_cef::InternalRequest,
) -> (String, i32) {
    let path = match url.path.as_str() {
        "" => "agent",
        "content/all" | "site-settings" => "content",
        "people" => "profiles",
        "vault" => "memory",
        "signin" => "sign-in",
        "apps" => "connected-apps",
        "terminal" => "command-line",
        "startup" => "onStartup",
        "tabs" => "start-page",
        "searchEngines" => "search",
        "clearBrowserData" => "privacy",
        "fonts" => "appearance",
        "passwords" => "sign-in",
        "payments" | "addresses" => "autofill",
        "resetProfileSettings" => "reset",
        path => path.split('/').next().unwrap_or(path),
    };
    let (nav, current) = navigation::navigation(path);
    let (title, pages, response, extra_script) = if url.host != "settings" {
        ("Settings", unavailable(), 404, "")
    } else if let Some(detail) = diagnostics::detail(url, snap) {
        (
            detail.title,
            panel(detail.title, detail.icon, detail.description, &detail.body),
            200,
            detail.script,
        )
    } else if let Some(entry) = current {
        let body = match (path, url.path.as_str()) {
            ("downloads", "downloads/history") => {
                library::downloads(&request.downloads, &snap.preferences.downloads)
            }
            ("extensions", _) => extensions::page(&request.extensions, snap.guest),
            _ => sections::section(path, url, snap),
        };
        (
            crate::locale::t(entry.title),
            panel(
                crate::locale::t(entry.title),
                entry.icon,
                entry.detail,
                &body,
            ),
            200,
            "",
        )
    } else {
        ("Settings", unavailable(), 404, "")
    };
    let query = |name: &str| {
        url::form_urlencoded::parse(url.query.as_bytes())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
            .unwrap_or_default()
    };
    let local_search = matches!(path, "history" | "bookmarks")
        || matches!(url.path.as_str(), "system/inspect" | "system/discards");
    let global_query = if local_search {
        Default::default()
    } else {
        query("q")
    };
    let window_title = match (path, url.path.as_str()) {
        ("extensions", _)
        | ("bookmarks", _)
        | ("history", _)
        | ("downloads", "downloads/history") => title,
        _ => "Settings",
    };
    let theme = if snap.is_light() { "light" } else { "dark" };
    let diagnostic_css = include_str!("settings/diagnostics.css");
    let css = include_str!("settings.css");
    let controls = include_str!("settings/controls.css");
    let find_css = include_str!("settings/find.css");
    let theme_css = include_str!("settings/theme.css");
    let theme_script = include_str!("settings/theme.js");
    let accent = snap.accent.map_or_else(String::new, |color| {
        format!(r#":root[data-theme="light"]{{--tint-base:#f7f7f7}}
:root[data-theme="dark"]{{--tint-base:#161618}}
:root[data-theme]{{--accent:color-mix(in srgb, #{color:06x} 68%, var(--ink));--accent-strong:#{color:06x};--bg:color-mix(in srgb, #{color:06x} 6%, var(--tint-base));}}"#)
    });
    let canvas = theme::canvas(snap)
        .map_or_else(String::new, |canvas| format!(":root{{--canvas:{canvas};}}"));
    let script = include_str!("settings.js");
    let find_script = include_str!("settings/find.js");
    // The key's status in the search's index is the one this page was drawn with.
    let key_status = snap
        .agent
        .as_ref()
        .map(|view| esc(&view.key_status()))
        .unwrap_or_default();
    let index = find::index().replace(agent::KEY_STATUS, &key_status);
    let (overlays, agent_script) = if path == "agent" {
        (agent::overlays(), include_str!("settings/agent.js"))
    } else {
        (String::new(), "")
    };
    let agent_css = include_str!("settings/agent.css");
    let status = snap
        .status
        .as_ref()
        .map_or_else(String::new, |(message, error)| {
            format!(
                r#"<p class="feedback{}" role="status">{}</p>"#,
                if *error { " error" } else { "" },
                esc(message)
            )
        });
    let html = format!(
        r#"<!doctype html><html lang="en" data-theme="{theme}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{}</title><style>{css}{controls}{agent_css}{find_css}{theme_css}{diagnostic_css}{accent}{canvas}</style></head><body data-section="{path}">
<div class="app"><nav class="nav" aria-label="Settings sections">{nav}</nav>
<main><div class="search-bar"><div class="search">{}<input id="find" type="text" placeholder="Search settings" aria-label="Search settings" autocomplete="off" spellcheck="false" value="{}"><button class="erase" type="button" aria-label="Clear the search" hidden>{}</button></div></div>
<div class="scroll"><div class="content" id="sections" data-find="{}">{status}{pages}</div><div class="content" id="matches" aria-live="polite" hidden></div></div>
</main></div>{overlays}<template id="settings-index">{index}</template><script>{script}</script><script>{find_script}</script><script>{theme_script}</script><script>{agent_script}</script><script>{extra_script}</script></body></html>"#,
        esc(window_title),
        icon("search", 19, 2.0),
        esc(&global_query),
        icon("xmark", 9, 3.2),
        esc(&query("find")),
        path = esc(path),
    );
    (html, response)
}

fn panel(title: &str, glyph: &str, detail: &str, body: &str) -> String {
    let description = if detail.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", esc(detail))
    };
    format!(
        r#"<article class="panel"><div class="intro"><span class="badge">{}</span><div><h1>{}</h1>{description}</div></div>{body}</article>"#,
        icon(glyph, 26, 1.7),
        esc(title),
    )
}

fn unavailable() -> String {
    panel(
        "Page unavailable",
        "info",
        "",
        r#"<p><a href="sid://settings">Open Settings</a></p>"#,
    )
}
