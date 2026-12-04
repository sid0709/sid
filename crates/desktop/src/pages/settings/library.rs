use std::path::Path;

use browser_core::{DownloadPreferences, InternalUrl, automatic_download_type};
use engine_cef::{Download, DownloadState, Extension};

use super::{PageSnapshot, controls::*, esc};

pub(super) fn history(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let mut body = String::new();
    if !snap.history.is_empty() {
        let clear = if url.path == "history/clear" {
            submit("clear-history", "confirm", "history", "Clear history")
        } else {
            confirm(
                "clear-history",
                "confirm",
                "history",
                "Clear history",
                "Remove the browsing history for this profile?",
            )
        };
        body.push_str(&card(&row("Clear browsing history", "", &clear)));
        if url.path == "history/clear" {
            body.push_str(&card(&row_link(
                "Back to History",
                "",
                "sid://settings/history",
            )));
            return body;
        }
    }
    body + &links(url, &snap.history, "History is empty", "Search history")
}

pub(super) fn bookmarks(url: &InternalUrl, snap: &PageSnapshot) -> String {
    links(url, &snap.bookmarks, "No bookmarks yet", "Search bookmarks")
}

pub(super) fn tabs(url: &InternalUrl, snap: &PageSnapshot) -> String {
    links(url, &snap.tabs, "No tabs are open", "Search open tabs")
}

fn links(url: &InternalUrl, entries: &[(String, String)], empty: &str, label: &str) -> String {
    if entries.is_empty() {
        return card(&row(empty, "", ""));
    }
    let query = url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "q")
        .map(|(_, value)| value)
        .unwrap_or_default();
    let filter = format!(
        r#"<input class="field" type="search" placeholder="{label}" aria-label="{label}" value="{}" data-library-filter>"#,
        esc(&query)
    );
    let folded_query = query.trim().to_lowercase();
    let mut visible = false;
    let rows: String = entries
        .iter()
        .filter_map(|(title, address)| {
            let address = browser_core::navigation_address(address)?;
            let title = if title.is_empty() { &address } else { title };
            let text = format!("{} {}", title.to_lowercase(), address.to_lowercase());
            let matched = text.contains(&folded_query);
            visible |= matched;
            let hidden = if matched { "" } else { " hidden" };
            Some(format!(
                r#"<a class="row row-link" href="{}" data-library-entry{hidden}>{}<span class="link-arrow">{}</span></a>"#,
                esc(&address),
                description(title, &address),
                icon("chevron-right", 14),
            ))
        })
        .collect();
    let none = if visible { " hidden" } else { "" };
    format!(
        r#"<section class="section">{filter}<div class="card" id="results">{rows}<p class="row" data-library-empty{none}>No matching pages.</p></div></section>"#
    )
}

pub(super) fn downloads(downloads: &[Download], preferences: &DownloadPreferences) -> String {
    let entries = if downloads.is_empty() {
        row("No downloads yet", "", "")
    } else {
        downloads
            .iter()
            .map(|item| {
                let (name, status) = download_summary(item);
                let action = automatic_open_action(item, preferences);
                row(
                    name,
                    &item.path,
                    &format!(r#"<div class="form-controls"><span class="detail">{status}</span>{action}</div>"#),
                )
            })
            .collect()
    };
    card(&row_link(
        "Download settings",
        "",
        "sid://settings/downloads",
    )) + &group("Downloads this session", "", &entries)
        + &card(&row_link("Refresh", "", "sid://settings/downloads/history"))
}

fn automatic_open_action(item: &Download, preferences: &DownloadPreferences) -> String {
    if item.state == DownloadState::Complete
        && let Some(kind) = automatic_download_type(Path::new(&item.path))
        && !preferences.auto_open_types.contains(kind)
    {
        return confirm(
            "download-auto-open",
            kind,
            "downloads/history",
            "Always open this type",
            "Future downloads of this type will open in the system’s default app.",
        );
    }
    String::new()
}

fn download_summary(item: &Download) -> (&str, String) {
    let status = match item.state {
        DownloadState::Pending => "Waiting".into(),
        DownloadState::Receiving(percent) if percent >= 0 => format!("{percent}% downloaded"),
        DownloadState::Receiving(_) => "Downloading".into(),
        DownloadState::Complete => "Complete".into(),
        DownloadState::Canceled => "Canceled".into(),
        DownloadState::Interrupted => "Interrupted".into(),
    };
    let name = if item.name.is_empty() {
        "File"
    } else {
        &item.name
    };
    (name, status)
}

pub(super) fn extensions(extensions: &[Extension]) -> String {
    if extensions.is_empty() {
        return card(&row("No installed extensions", "", ""));
    }
    let rows: String = extensions
        .iter()
        .map(|extension| {
            row(
                &extension.name,
                &extension.id,
                &format!(r#"<span class="detail">{}</span>"#, esc(&extension.version)),
            )
        })
        .collect();
    group("Installed extensions", "", &rows)
}
