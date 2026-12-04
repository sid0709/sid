mod html;

use std::{
    fs,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

use browser_core::Link;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

#[derive(Clone, Copy)]
pub(super) enum Format {
    Chromium,
    Safari,
}

#[derive(Clone)]
pub(super) struct Source {
    pub(super) name: String,
    format: Format,
    pub(super) bookmarks: Option<PathBuf>,
    pub(super) history: Option<PathBuf>,
}

pub(super) struct Imported {
    pub(super) name: String,
    pub(super) bookmarks: Vec<Link>,
    pub(super) history: Vec<Link>,
    pub(super) errors: Vec<String>,
}

pub(super) fn discover() -> Vec<Source> {
    let mut sources = Vec::new();
    #[cfg(target_os = "macos")]
    if let Some(home) = dirs::home_dir() {
        let library = home.join("Library/Application Support");
        sources.extend(chromium(library.join("Google/Chrome"), "Chrome"));
        sources.extend(chromium(library.join("Microsoft Edge"), "Edge"));
        sources.extend(source(
            "Safari".into(),
            Format::Safari,
            home.join("Library/Safari"),
        ));
    }
    #[cfg(target_os = "windows")]
    if let Some(local) = dirs::data_local_dir() {
        sources.extend(chromium(local.join("Google/Chrome/User Data"), "Chrome"));
        sources.extend(chromium(local.join("Microsoft/Edge/User Data"), "Edge"));
    }
    #[cfg(target_os = "linux")]
    if let Some(config) = dirs::config_dir() {
        sources.extend(chromium(config.join("google-chrome"), "Chrome"));
        sources.extend(chromium(config.join("chromium"), "Chromium"));
        sources.extend(chromium(config.join("microsoft-edge"), "Edge"));
    }
    sources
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

fn source(name: String, format: Format, root: PathBuf) -> Option<Source> {
    let (bookmark_name, history_name) = match format {
        Format::Chromium => ("Bookmarks", "History"),
        Format::Safari => ("Bookmarks.plist", "History.db"),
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

impl Source {
    pub(super) fn from_file(path: PathBuf) -> Self {
        let safari = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("plist"));
        let (format, name) = if safari {
            (Format::Safari, "Safari")
        } else if html::is_export(&path) {
            (Format::Chromium, "Imported bookmarks")
        } else {
            (Format::Chromium, "Chrome")
        };
        Self {
            name: name.to_owned(),
            format,
            bookmarks: Some(path),
            history: None,
        }
    }

    pub(super) fn read(self, bookmarks: bool, history: bool) -> Imported {
        let mut errors = Vec::new();
        let bookmarks = self
            .bookmarks
            .as_deref()
            .filter(|_| bookmarks)
            .map(|path| read_bookmarks(path, self.format))
            .unwrap_or_else(|| Ok(Vec::new()))
            .unwrap_or_else(|error| {
                errors.push(format!("Bookmarks: {error}"));
                Vec::new()
            });
        let history = self
            .history
            .as_deref()
            .filter(|_| history)
            .map(|path| read_history(path, self.format))
            .unwrap_or_else(|| Ok(Vec::new()))
            .unwrap_or_else(|error| {
                errors.push(format!("History: {error}"));
                Vec::new()
            });
        Imported {
            name: self.name,
            bookmarks,
            history,
            errors,
        }
    }
}

fn read_bookmarks(path: &Path, format: Format) -> io::Result<Vec<Link>> {
    if html::is_export(path) {
        return html::read(path);
    }
    let mut links = Vec::new();
    match format {
        Format::Chromium => {
            let value: Value = open_json(path)?;
            let roots = value["roots"]
                .as_object()
                .ok_or_else(|| io::Error::other("Choose a Chrome Bookmarks file"))?;
            let mut nodes: Vec<_> = roots.values().collect();
            while let Some(node) = nodes.pop() {
                if let Some(url) = node["url"].as_str() {
                    links.push(Link::new(node["name"].as_str().unwrap_or(url), url));
                }
                if let Some(children) = node["children"].as_array() {
                    nodes.extend(children.iter().rev());
                }
            }
        }
        Format::Safari => {
            let value = plist::Value::from_file(path).map_err(io::Error::other)?;
            let mut nodes = vec![&value];
            while let Some(node) = nodes.pop() {
                let Some(node) = node.as_dictionary() else {
                    continue;
                };
                if let Some(url) = node.get("URLString").and_then(plist::Value::as_string) {
                    let title = node
                        .get("URIDictionary")
                        .and_then(plist::Value::as_dictionary)
                        .and_then(|uri| uri.get("title"))
                        .and_then(plist::Value::as_string);
                    links.push(Link::new(title.unwrap_or(url), url));
                }
                if let Some(children) = node.get("Children").and_then(plist::Value::as_array) {
                    nodes.extend(children.iter().rev());
                }
            }
        }
    }
    Ok(links)
}

fn read_history(path: &Path, format: Format) -> Result<Vec<Link>, rusqlite::Error> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut query = db.prepare(match format {
        Format::Chromium => "SELECT COALESCE(title, ''), url FROM urls ORDER BY last_visit_time DESC LIMIT 1000",
        Format::Safari => "SELECT COALESCE(v.title, ''), i.url FROM history_visits v JOIN history_items i ON v.history_item = i.id ORDER BY v.visit_time DESC LIMIT 1000",
    })?;
    query
        .query_map([], |row| {
            Ok(Link::new(
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
            ))
        })?
        .collect()
}

fn open_json(path: &Path) -> io::Result<Value> {
    serde_json::from_reader(BufReader::new(fs::File::open(path)?)).map_err(Into::into)
}
