mod about;
mod accessibility;
mod account;
mod account_google;
mod account_sign_in;
mod agent;
mod ai_features;
mod annotations;
mod appearance;
mod autofill;
mod browsing;
mod collections;
mod command_line;
mod connected_apps;
mod connections;
mod content;
mod controls;
mod diagnostics;
mod diary;
mod display;
mod downloads;
mod extensions;
mod find;
mod fingerprint;
mod gestures;
mod history_days;
mod icons;
mod keys;
mod languages;
mod lasso;
mod library;
mod limits;
mod memories;
mod navigation;
mod performance;
mod plugins;
mod privacy;
mod profiles;
mod routines;
mod runs;
mod safety_check;
mod schedules;
mod search;
mod sections;
mod shields;
mod shortcuts;
mod start_page;
mod system;
mod tasks;
mod text;
pub(super) mod theme;
mod tor;
mod transfer;
mod vault;
mod web_apps;

#[cfg(test)]
mod korean;

use std::fmt::Write as _;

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
    let t = crate::locale::t;
    let (title, pages, response, extra_script) = if url.host != "settings" {
        (t("Settings"), unavailable(), 404, "")
    } else if let Some(detail) = diagnostics::detail(url, snap) {
        (
            t(detail.title),
            panel(
                t(detail.title),
                detail.icon,
                t(detail.description),
                &detail.body,
            ),
            200,
            detail.script,
        )
    } else if let Some(entry) = current {
        let body = match (path, url.path.as_str()) {
            ("downloads", "downloads/history") => {
                library::downloads(&request.downloads, &snap.preferences.downloads)
            }
            ("extensions", _) => extensions::page(&request.extensions, snap),
            _ => sections::section(path, url, snap),
        };
        (
            crate::locale::t(entry.title),
            panel(t(entry.title), entry.icon, t(entry.detail), &body),
            200,
            "",
        )
    } else {
        (t("Settings"), unavailable(), 404, "")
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
        | ("collections", _)
        | ("annotations", _)
        | ("history", _)
        | ("downloads", "downloads/history") => title,
        _ => t("Settings"),
    };
    let theme = if snap.is_light() { "light" } else { "dark" };
    let diagnostic_css = include_str!("settings/diagnostics.css");
    let tokens = include_str!("tokens.css");
    let css = include_str!("settings.css");
    let controls = include_str!("settings/controls.css");
    let find_css = include_str!("settings/find.css");
    let theme_css = include_str!("settings/theme.css");
    let theme_script = crate::locale::script(include_str!("settings/theme.js"));
    // A colour the person chose stands for the accent, which is otherwise ink, and tints the page.
    let accent = snap.accent.map_or_else(String::new, |color| {
        format!(r#":root[data-theme]{{--accent:color-mix(in srgb, #{color:06x} 68%, var(--ink));--accent-strong:#{color:06x};--accent-hover:#{color:06x};--on-accent:#fff;--bg:color-mix(in srgb, #{color:06x} 6%, var(--sid-panel));}}"#)
    });
    let canvas = theme::canvas(snap)
        .map_or_else(String::new, |canvas| format!(":root{{--canvas:{canvas};}}"));
    let script = crate::locale::script(include_str!("settings.js"));
    let find_script = crate::locale::script(include_str!("settings/find.js"));
    let inplace_script = crate::locale::script(include_str!("settings/inplace.js"));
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
    let vault_script = if path == "memory" { vault::SCRIPT } else { "" };
    let collections_script = if path == "collections" && !snap.guest {
        collections::SCRIPT
    } else {
        ""
    };
    let agent_css = include_str!("settings/agent.css");
    // The scripts of a page that has some of its own come after those of Settings. They draw into
    // the page, so inplace.js runs them again when the page is shown in place, and ends them when
    // another page is.
    let mut page_scripts = String::new();
    for script in
        [agent_script, vault_script, collections_script, extra_script].map(crate::locale::script)
    {
        if !script.is_empty() {
            write!(page_scripts, "<script data-page>{script}</script>").unwrap();
        }
    }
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
        r#"<!doctype html><html lang="{lang}" data-theme="{theme}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{}</title><style>{tokens}{css}{controls}{agent_css}{find_css}{theme_css}{diagnostic_css}{accent}{canvas}</style></head><body data-section="{path}">
<div class="app"><div class="side"><div class="side-head"><div class="brand">{settings_title}</div><div class="search">{}<input id="find" type="text" placeholder="{search_label}" aria-label="{search_label}" autocomplete="off" spellcheck="false" value="{}"><button class="erase" type="button" aria-label="{clear_label}" hidden>{}</button></div></div>
<nav class="nav" aria-label="{sections_label}">{nav}</nav></div>
<main><div class="scroll"><div class="content" id="sections" data-find="{}">{status}{pages}</div><div class="content" id="matches" aria-live="polite" hidden></div></div>
</main></div><div id="overlays">{overlays}</div><template id="settings-index">{index}</template><script>{script}</script><script>{find_script}</script><script>{theme_script}</script><script>{inplace_script}</script>{page_scripts}</body></html>"#,
        esc(window_title),
        icon("search", 15, 2.2),
        esc(&global_query),
        icon("xmark", 9, 3.2),
        esc(&query("find")),
        path = esc(path),
        lang = crate::locale::html_lang(),
        settings_title = esc(t("Settings")),
        sections_label = esc(t("Settings sections")),
        search_label = esc(t("Search settings")),
        clear_label = esc(t("Clear the search")),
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
    let t = crate::locale::t;
    panel(
        t("Page unavailable"),
        "info",
        "",
        &format!(
            r#"<p><a href="sid://settings">{}</a></p>"#,
            esc(t("Open Settings"))
        ),
    )
}

#[cfg(test)]
mod tests {
    use browser_core::{InternalUrl, Profile};

    use super::{navigation::GROUPS, page};

    fn render(path: &str) -> String {
        let snap = super::super::snapshot(&Profile::default(), false, "", "", false, true);
        let url = InternalUrl {
            host: "settings".into(),
            path: path.into(),
            query: String::new(),
            fragment: String::new(),
        };
        let request = engine_cef::InternalRequest {
            url: format!("sid://settings/{path}"),
            form: None,
            form_token: "token".into(),
            downloads: Vec::new(),
            extensions: Vec::new(),
        };
        page(&url, &snap, &request).0
    }

    /// The tag that starts with `marker`, as far as its closing bracket.
    fn tag<'a>(html: &'a str, marker: &str) -> &'a str {
        let start = html
            .find(marker)
            .unwrap_or_else(|| panic!("no {marker} in the page"));
        &html[start..start + html[start..].find('>').unwrap()]
    }

    fn pages() -> impl Iterator<Item = (&'static str, String)> {
        GROUPS
            .iter()
            .flat_map(|(_, entries)| *entries)
            .map(|entry| {
                let path = entry
                    .href()
                    .strip_prefix("sid://settings/")
                    .unwrap()
                    .to_owned();
                (entry.id, path)
            })
    }

    /// inplace.js puts the content of a page into the page that is open, and looks at the rest
    /// of the page it came with: these are the parts it relies on.
    #[test]
    fn every_page_has_the_parts_the_in_place_script_swaps() {
        for (id, path) in pages() {
            let html = render(&path);
            for part in [
                r#"id="sections""#,
                r#"id="overlays""#,
                r#"<nav class="nav""#,
                r#"id="find""#,
                "<title>",
                "<style>",
            ] {
                assert!(html.contains(part), "{id}: no {part}");
            }
            assert!(tag(&html, "<body").contains("data-section="), "{id}");
            // The section being shown is marked once in the list of sections. (The scripts name
            // the mark too, so count it as an attribute.)
            assert_eq!(html.matches(r#"" aria-current="page""#).count(), 1, "{id}");
        }
    }

    /// The scripts of Settings come first and run once. The scripts of a page that has some of its
    /// own are marked, come after them, and are run again by inplace.js each time the page is
    /// shown in place and ended when another is. Nothing else in a page can run once it is shown
    /// in place, so nothing in the content may be a script.
    #[test]
    fn a_page_with_scripts_of_its_own_marks_them_and_has_no_others() {
        let mut marked = Vec::new();
        for (id, path) in pages() {
            let html = render(&path);
            assert!(!html.contains("data-reload"), "{id}");
            let index = html.find(r#"<template id="settings-index">"#).unwrap();
            let (content, scripts) = html.split_at(index);
            assert!(
                !content.contains("<script>"),
                "{id}: a script in the content"
            );
            assert!(
                !content.contains("<script data-page"),
                "{id}: a script in the content"
            );
            assert_eq!(
                scripts.matches("<script>").count(),
                4,
                "{id}: the scripts of Settings"
            );
            if scripts.contains("<script data-page>") {
                marked.push(id);
            }
        }
        assert_eq!(marked, ["agent", "memory"]);
    }

    /// The page takes Sid's design tokens before its own style, which names them. Its title and
    /// search are drawn outside the list of sections, which inplace.js may swap whole.
    #[test]
    fn a_page_stands_on_the_design_tokens_with_its_search_outside_the_list() {
        let html = render("appearance");
        let style = &html[html.find("<style>").unwrap()..html.find("</style>").unwrap()];
        let tokens = style.find("--sid-ink:").expect("the design tokens");
        let names = style
            .find("--ink: var(--sid-ink)")
            .expect("Settings' own names");
        assert!(tokens < names);
        let nav = &html[html.find(r#"<nav class="nav""#).unwrap()..];
        let nav = &nav[..nav.find("</nav>").unwrap()];
        assert!(!nav.contains(r#"id="find""#) && !nav.contains(r#"class="brand""#));
        assert!(html.find(r#"class="brand""#).unwrap() < html.find(r#"id="find""#).unwrap());
    }

    #[test]
    fn a_diagnostics_page_with_a_script_marks_it_too() {
        let html = render("system/dino");
        assert!(html.contains("<script data-page>"));
        assert!(!html.contains("data-reload"));
    }
}
