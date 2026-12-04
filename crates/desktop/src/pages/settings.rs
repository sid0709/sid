mod about;
mod agent;
mod appearance;
mod autofill;
mod browsing;
mod command_line;
mod connections;
mod content;
mod controls;
mod diary;
mod display;
mod lasso;
mod navigation;
mod performance;
mod privacy;
mod search;
mod sections;
mod start_page;
mod system;
mod transfer;
mod vault;

use browser_core::InternalUrl;

use super::{CEF_VERSION, CHROMIUM_VERSION, PageSnapshot, SID_VERSION, frame::esc};
use controls::icon;

pub(super) fn page(url: &InternalUrl, snap: &PageSnapshot) -> (String, i32) {
    let path = match url.path.as_str() {
        "" | "content/all" | "site-settings" => "content",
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
    let (title, pages, response) = if let Some((label, glyph)) = current {
        let (description, body) = sections::section(path, url, snap);
        let page = format!(
            r#"<article class="panel"><div class="intro"><span class="badge">{}</span><div><h1>{}</h1><p>{}</p></div></div>{body}</article>"#,
            icon(glyph, 23),
            esc(label),
            esc(description),
        );
        (label, page, 200)
    } else {
        ("Settings", r#"<article class="panel"><div class="intro"><div><h1>Setting unavailable</h1><p><a href="sid://settings">Open Settings</a></p></div></div></article>"#.into(), 404)
    };
    let query = url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "q")
        .map(|(_, value)| value)
        .unwrap_or_default();
    let theme = if snap.light { "light" } else { "dark" };
    let css = include_str!("settings.css");
    let accent = snap.accent.map_or_else(String::new, |color| {
        format!(":root[data-theme] {{--accent:#{color:06x};--accent-strong:#{color:06x};--accent-wash:color-mix(in srgb,var(--accent) 17%,var(--bg));}}")
    });
    let script = include_str!("settings.js");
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
<title>{} · Settings</title><style>{css}{accent}</style></head><body>
<div class="app"><nav class="nav" aria-label="Settings sections">{nav}</nav>
<main><div class="search-bar"><label class="search">{}<input id="find" type="search" placeholder="Search settings" aria-label="Search settings" autocomplete="off" value="{}"></label></div>
<div class="content" id="sections">{status}{pages}</div><div class="content" id="matches" aria-live="polite" hidden></div>
</main></div><script>{script}</script></body></html>"#,
        esc(title),
        icon("search", 16),
        esc(&query)
    );
    (html, response)
}
