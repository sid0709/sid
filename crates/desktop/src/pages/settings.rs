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
    let inplace_script = include_str!("settings/inplace.js");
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
    // A page with scripts of its own is entered and left by a real page load; see inplace.js.
    let reload = if !agent_script.is_empty() || !extra_script.is_empty() || carries_script(&pages) {
        " data-reload"
    } else {
        ""
    };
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
<title>{}</title><style>{css}{controls}{agent_css}{find_css}{theme_css}{diagnostic_css}{accent}{canvas}</style></head><body data-section="{path}"{reload}>
<div class="app"><nav class="nav" aria-label="Settings sections">{nav}</nav>
<main><div class="search-bar"><div class="search">{}<input id="find" type="text" placeholder="Search settings" aria-label="Search settings" autocomplete="off" spellcheck="false" value="{}"><button class="erase" type="button" aria-label="Clear the search" hidden>{}</button></div></div>
<div class="scroll"><div class="content" id="sections" data-find="{}">{status}{pages}</div><div class="content" id="matches" aria-live="polite" hidden></div></div>
</main></div>{overlays}<template id="settings-index">{index}</template><script>{script}</script><script>{find_script}</script><script>{theme_script}</script><script>{inplace_script}</script><script>{agent_script}</script><script>{extra_script}</script></body></html>"#,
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

/// Whether content has a script of its own, which only runs as the page loads. A data block is
/// `<script type="...">`; a script of its own has no attributes.
fn carries_script(html: &str) -> bool {
    html.contains("<script>")
}

fn unavailable() -> String {
    panel(
        "Page unavailable",
        "info",
        "",
        r#"<p><a href="sid://settings">Open Settings</a></p>"#,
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

    /// A page with scripts of its own cannot be swapped in: its scripts only run as it loads. It
    /// says so on its body, and the link to it says so too, so that no request is wasted.
    #[test]
    fn a_page_with_scripts_of_its_own_says_so_on_its_body_and_on_the_link_to_it() {
        let mut loaded = Vec::new();
        for (id, path) in pages() {
            let html = render(&path);
            let link = format!(r#"<a class="item" href="sid://settings/{path}""#);
            let page_says = tag(&html, "<body").contains("data-reload");
            assert_eq!(page_says, tag(&html, &link).contains("data-reload"), "{id}");
            if page_says {
                loaded.push(id);
            }
        }
        assert_eq!(loaded, ["agent", "memory"]);
    }

    #[test]
    fn a_diagnostics_page_with_a_script_is_loaded_not_swapped() {
        assert!(tag(&render("system/dino"), "<body").contains("data-reload"));
    }
}
