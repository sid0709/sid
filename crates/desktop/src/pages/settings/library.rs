use std::path::Path;

use browser_core::{DownloadPreferences, InternalUrl, automatic_download_type};
use engine_cef::{Download, DownloadState};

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
    if !snap.guest {
        body.push_str(&history_index(snap));
    }
    if !snap.preferences.ai_off && !snap.guest && !snap.history.is_empty() {
        let detail = if snap.preferences.history_text.enabled {
            "When you ask, Sid shares matching excerpts and visit details with your selected AI model."
        } else {
            "Describe a page you saw before. Sid looks at the titles, addresses and days of your history, never at the pages themselves."
        };
        body.push_str(&card(&row(
            "Ask Sid about your history",
            detail,
            &form(
                "history-ask",
                "history",
                &input(
                    "value",
                    "Question",
                    "",
                    "The article about … I read last week",
                ),
                "Ask",
            ),
        )));
    }
    body + &super::history_days::render(url, &snap.history)
}

fn history_index(snap: &PageSnapshot) -> String {
    let settings = &snap.preferences.history_text;
    let action = if settings.enabled {
        "Pause indexing"
    } else if snap.history_index_bytes > 0 {
        "Resume indexing"
    } else {
        "Turn on"
    };
    let mut rows = row(
        "Let Sid search the text of pages I visit",
        "Sid keeps readable page text on this device for 30 days. Private and guest visits are excluded.",
        &submit("history-text", on(!settings.enabled), "history", action),
    );
    rows.push_str(&row(
        "Sites to exclude from page text search",
        "Separate sites with a comma. Sid also excludes their subdomains.",
        &form(
            "history-text-exclude",
            "history",
            &input(
                "value",
                "Excluded sites",
                &settings.excluded_hosts.join(", "),
                "example.com",
            ),
            "Save",
        ),
    ));
    rows.push_str(&row(
        "Page text index",
        phrase(
            "{} KB on this device",
            &[&snap.history_index_bytes.div_ceil(1024)],
        ),
        &confirm(
            "history-text-clear",
            "confirm",
            "history",
            "Clear index",
            "Delete all saved page text for this profile?",
        ),
    ));
    card(&rows)
}

pub(super) fn bookmarks(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let export = if snap.guest || snap.bookmarks.is_empty() {
        String::new()
    } else {
        card(&row(
            "Export bookmarks",
            "An HTML file other browsers import.",
            &submit("bookmarks-export", "export", "bookmarks", "Export…"),
        ))
    };
    let manage = if snap.guest {
        String::new()
    } else {
        folders(&snap.bookmark_tree)
    };
    export + &manage + &links(url, &snap.bookmarks, "No bookmarks yet", "Search bookmarks")
}

/// The folders, folders inside folders shown in full, with what can be done to each, and a
/// form that moves a bookmark into another folder.
fn folders(tree: &[browser_core::Bookmark]) -> String {
    use browser_core::{Bookmark, bookmark_tree};
    let paths = bookmark_tree::folder_paths(tree);
    let disclosure = |label: &'static str, control: &str| {
        format!(
            r#"<details class="confirm"><summary class="button">{}</summary><div>{control}</div></details>"#,
            esc(crate::locale::t(label))
        )
    };
    let name_field = |value: &str| input("title", "Folder name", value, "Folder name");
    let mut rows = row(
        "New folder",
        "At the top of the bookmarks.",
        &disclosure(
            "New Folder",
            &form(
                "bookmark-folder-add",
                "bookmarks",
                &(hidden("parent", "") + &name_field("")),
                "Create",
            ),
        ),
    );
    for (path, name) in &paths {
        let Some(Bookmark::Folder { title, pages, .. }) = bookmark_tree::folder(tree, path) else {
            continue;
        };
        let at = bookmark_tree::path_text(path);
        let count = pages.len();
        let controls = disclosure(
            "New Folder Inside",
            &form(
                "bookmark-folder-add",
                "bookmarks",
                &(hidden("parent", &at) + &name_field("")),
                "Create",
            ),
        ) + &disclosure(
            "Rename",
            &form(
                "bookmark-folder-rename",
                "bookmarks",
                &(hidden("path", &at) + &name_field(title)),
                "Save",
            ),
        ) + &confirm(
            "bookmark-folder-delete",
            &at,
            "bookmarks",
            "Delete",
            "Delete this folder, the folders inside it and their bookmarks?",
        );
        rows.push_str(&row(
            name,
            phrase(
                if count == 1 {
                    "{} bookmark"
                } else {
                    "{} bookmarks"
                },
                &[&count],
            ),
            &controls,
        ));
    }
    // Every bookmark, where it is, and every folder it can go to.
    let mut places: Vec<(String, String)> = tree
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| match entry {
            Bookmark::Page(page) => Some((format!("t:{index}"), page.title.clone())),
            Bookmark::Folder { .. } => None,
        })
        .collect();
    for (path, name) in &paths {
        if let Some(Bookmark::Folder { pages, .. }) = bookmark_tree::folder(tree, path) {
            places.extend(pages.iter().enumerate().map(|(index, page)| {
                (
                    format!("f:{}:{index}", bookmark_tree::path_text(path)),
                    format!("{name} / {}", page.title),
                )
            }));
        }
    }
    if !places.is_empty() {
        let pages: Vec<(&str, Text)> = places
            .iter()
            .map(|(value, label)| (value.as_str(), data(label)))
            .collect();
        let path_texts: Vec<String> = paths
            .iter()
            .map(|(path, _)| bookmark_tree::path_text(path))
            .collect();
        let mut targets: Vec<(&str, Text)> = vec![("", Text::Words("The top of the bookmarks"))];
        targets.extend(
            path_texts
                .iter()
                .zip(&paths)
                .map(|(value, (_, name))| (value.as_str(), data(name))),
        );
        rows.push_str(&row(
            "Edit a bookmark",
            "A new name and address for a bookmark in any folder.",
            &form(
                "bookmark-edit",
                "bookmarks",
                &(select("page", "Bookmark", &pages, "")
                    + &input("title", "Name", "", "Name")
                    + &input("url", "Address", "", "https://example.com")),
                "Save",
            ),
        ));
        rows.push_str(&row(
            "Move a bookmark",
            "Into another folder, or to the top.",
            &form(
                "bookmark-move",
                "bookmarks",
                &(select("page", "Bookmark", &pages, "") + &select("to", "Folder", &targets, "")),
                "Move",
            ),
        ));
    }
    group("Folders", "", &rows)
}

pub(super) fn tabs(url: &InternalUrl, snap: &PageSnapshot) -> String {
    links(url, &snap.tabs, "No tabs are open", "Search open tabs")
}

fn links(
    url: &InternalUrl,
    entries: &[(String, String)],
    empty: &'static str,
    label: &'static str,
) -> String {
    if entries.is_empty() {
        return card(&row(empty, "", ""));
    }
    let label = esc(crate::locale::t(label));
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
        r#"<section class="section">{filter}<div class="card" id="results">{rows}<p class="row" data-library-empty{none}>{}</p></div></section>"#,
        esc(crate::locale::t("No matching pages."))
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
                let status = status.html();
                let action = download_buttons(item) + &automatic_open_action(item, preferences);
                let detail = match item.warning {
                    Some(warning) => Text::Words(warning.reason()),
                    None => data(&item.path),
                };
                let controls = format!(
                    r#"<div class="form-controls"><span class="detail">{status}</span>{action}</div>"#
                );
                if cfg!(any(target_os = "macos", target_os = "windows"))
                    && item.state == DownloadState::Complete
                    && item.warning.is_none()
                    && Path::new(&item.path).is_absolute()
                {
                    let id = item.id;
                    let text = description(name, detail);
                    let help = esc(crate::locale::t("Drag this file to another app"));
                    format!(
                        r#"<div class="row"><div class="download-drag" draggable="true" data-download-drag="{id}" title="{help}">{text}</div>{controls}</div>"#
                    )
                } else {
                    row(name, detail, &controls)
                }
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

/// The buttons a download has for its state: keep or discard one held for an answer, pause or
/// resume and cancel one under way, retry a failed one, open or show a finished one.
fn download_buttons(item: &Download) -> String {
    let back = "downloads/history";
    let button = |verb: &str, label: &'static str| {
        submit("download", &format!("{verb}:{}", item.id), back, label)
    };
    if item.warning.is_some() {
        return button("discard", "Discard") + &button("keep", "Keep");
    }
    match item.state {
        DownloadState::Pending | DownloadState::Receiving(_) => {
            let pause = if item.paused {
                button("resume", "Resume")
            } else {
                button("pause", "Pause")
            };
            pause + &button("cancel", "Cancel")
        }
        DownloadState::Canceled | DownloadState::Interrupted if !item.url.is_empty() => {
            button("retry", "Retry")
        }
        DownloadState::Complete => button("open", "Open") + &button("reveal", REVEAL),
        _ => String::new(),
    }
}

/// What the system calls showing a file in its folder.
const REVEAL: &str = if cfg!(target_os = "macos") {
    "Show in Finder"
} else {
    "Show in Folder"
};

fn download_summary(item: &Download) -> (Text<'_>, Text<'static>) {
    let status = match item.state {
        _ if item.warning.is_some() => Text::Words("Waiting for your answer"),
        DownloadState::Pending | DownloadState::Receiving(_) if item.paused => {
            Text::Words("Paused")
        }
        DownloadState::Pending => Text::Words("Waiting"),
        DownloadState::Receiving(percent) if percent >= 0 => phrase("{}% downloaded", &[&percent]),
        DownloadState::Receiving(_) => Text::Words("Downloading"),
        DownloadState::Complete => Text::Words("Complete"),
        DownloadState::Canceled => Text::Words("Canceled"),
        DownloadState::Interrupted => Text::Words("Interrupted"),
    };
    let name = if item.name.is_empty() {
        Text::Words("File")
    } else {
        data(&item.name)
    };
    (name, status)
}
