//! Finds the browsers on this computer that Sid can import from.

use super::*;

pub(crate) fn discover() -> Vec<Source> {
    let mut sources = Vec::new();
    #[cfg(target_os = "macos")]
    if let Some(home) = dirs::home_dir() {
        let library = home.join("Library/Application Support");
        sources.extend(chromium(library.join("Google/Chrome"), "Chrome"));
        sources.extend(chromium(library.join("Microsoft Edge"), "Edge"));
        for (dir, name) in [
            ("BraveSoftware/Brave-Browser", "Brave"),
            ("Arc/User Data", "Arc"),
            ("Dia/User Data", "Dia"),
            ("Vivaldi", "Vivaldi"),
            ("Chromium", "Chromium"),
        ] {
            sources.extend(chromium(library.join(dir), name));
        }
        sources.extend(chromium_root(
            library.join("com.operasoftware.Opera"),
            "Opera",
        ));
        sources.extend(arc_sidebar(library.join("Arc")));
        sources.extend(source(
            "Safari".into(),
            Format::Safari,
            home.join("Library/Safari"),
        ));
        sources.extend(firefox(library.join("Firefox/Profiles")));
    }
    #[cfg(target_os = "windows")]
    if let Some(local) = dirs::data_local_dir() {
        sources.extend(chromium(local.join("Google/Chrome/User Data"), "Chrome"));
        sources.extend(chromium(local.join("Microsoft/Edge/User Data"), "Edge"));
        for (dir, name) in [
            ("BraveSoftware/Brave-Browser/User Data", "Brave"),
            ("Dia/User Data", "Dia"),
            ("Vivaldi/User Data", "Vivaldi"),
            ("Chromium/User Data", "Chromium"),
        ] {
            sources.extend(chromium(local.join(dir), name));
        }
        // Arc for Windows is a Store package: its data folder's name ends in a publisher hash.
        for package in fs::read_dir(local.join("Packages"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if package
                .file_name()
                .to_string_lossy()
                .starts_with("TheBrowserCompany.Arc_")
            {
                let arc = package.path().join("LocalCache/Local/Arc");
                sources.extend(chromium(arc.join("User Data"), "Arc"));
                sources.extend(arc_sidebar(arc));
            }
        }
    }
    #[cfg(target_os = "windows")]
    if let Some(roaming) = dirs::config_dir() {
        sources.extend(firefox(roaming.join("Mozilla/Firefox/Profiles")));
        sources.extend(chromium_root(
            roaming.join("Opera Software/Opera Stable"),
            "Opera",
        ));
    }
    #[cfg(target_os = "linux")]
    if let Some(config) = dirs::config_dir() {
        sources.extend(chromium(config.join("google-chrome"), "Chrome"));
        sources.extend(chromium(config.join("chromium"), "Chromium"));
        sources.extend(chromium(config.join("microsoft-edge"), "Edge"));
        sources.extend(chromium(
            config.join("BraveSoftware/Brave-Browser"),
            "Brave",
        ));
        sources.extend(chromium(config.join("vivaldi"), "Vivaldi"));
        sources.extend(chromium_root(config.join("opera"), "Opera"));
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = dirs::home_dir() {
        sources.extend(firefox(home.join(".mozilla/firefox")));
    }
    sources
}

/// Firefox's profiles: folders such as `a1b2c3d4.default-release` holding a places.sqlite.
fn firefox(root: PathBuf) -> Vec<Source> {
    let mut sources: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let places = entry.path().join("places.sqlite");
            if !places.is_file() {
                return None;
            }
            let folder = entry.file_name();
            let label = firefox_label(folder.to_str()?);
            Some(Source {
                name: format!("Firefox · {label}"),
                format: Format::Firefox,
                bookmarks: Some(places.clone()),
                history: Some(places),
            })
        })
        .collect();
    sources.sort_by(|a, b| a.name.cmp(&b.name));
    sources
}

/// The name part of a Firefox profile folder, after its random prefix.
pub(super) fn firefox_label(folder: &str) -> &str {
    folder.split_once('.').map_or(folder, |(_, name)| name)
}

fn chromium(root: PathBuf, name: &str) -> Vec<Source> {
    let state: Value = open_json(&root.join("Local State")).unwrap_or_default();
    let profiles = &state["profile"]["info_cache"];
    let mut sources: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if !entry.file_type().ok()?.is_dir() {
                return None;
            }
            let folder = entry.file_name();
            let folder = folder.to_str()?;
            let label = profiles[folder]["name"].as_str().unwrap_or(folder);
            source(format!("{name} · {label}"), Format::Chromium, entry.path())
        })
        .collect();
    sources.sort_by(|a, b| a.name.cmp(&b.name));
    sources
}

/// One Chromium profile folder, read under `name`; none when it holds neither bookmarks nor
/// history.
pub(crate) fn chromium_profile(name: &str, folder: PathBuf) -> Option<Source> {
    source(name.to_owned(), Format::Chromium, folder)
}

/// A Chromium browser with one profile, kept in the data folder itself (Opera).
fn chromium_root(root: PathBuf, name: &str) -> Vec<Source> {
    source(name.to_owned(), Format::Chromium, root)
        .into_iter()
        .collect()
}

/// Arc's pinned tabs and Favorites, from the sidebar file in its data folder. Its history is read
/// with the Chromium profiles.
fn arc_sidebar(root: PathBuf) -> Vec<Source> {
    source("Arc · Pinned tabs and Favorites".into(), Format::Arc, root)
        .into_iter()
        .collect()
}

fn source(name: String, format: Format, root: PathBuf) -> Option<Source> {
    let (bookmark_name, history_name) = match format {
        Format::Chromium => ("Bookmarks", "History"),
        Format::Safari => ("Bookmarks.plist", "History.db"),
        Format::Firefox => ("places.sqlite", "places.sqlite"),
        // The data folder has no history file, so none is offered.
        Format::Arc => ("StorableSidebar.json", "History"),
    };
    let bookmarks = root.join(bookmark_name);
    let history = root.join(history_name);
    let bookmarks = bookmarks.is_file().then_some(bookmarks);
    let history = history.is_file().then_some(history);
    (bookmarks.is_some() || history.is_some()).then_some(Source {
        name,
        format,
        bookmarks,
        history,
    })
}
