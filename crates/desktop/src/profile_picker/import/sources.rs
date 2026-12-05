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
    /// Bookmarks and history both live in the profile's places.sqlite.
    Firefox,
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
        sources.extend(firefox(library.join("Firefox/Profiles")));
    }
    #[cfg(target_os = "windows")]
    if let Some(local) = dirs::data_local_dir() {
        sources.extend(chromium(local.join("Google/Chrome/User Data"), "Chrome"));
        sources.extend(chromium(local.join("Microsoft/Edge/User Data"), "Edge"));
    }
    #[cfg(target_os = "windows")]
    if let Some(roaming) = dirs::config_dir() {
        sources.extend(firefox(roaming.join("Mozilla/Firefox/Profiles")));
    }
    #[cfg(target_os = "linux")]
    if let Some(config) = dirs::config_dir() {
        sources.extend(chromium(config.join("google-chrome"), "Chrome"));
        sources.extend(chromium(config.join("chromium"), "Chromium"));
        sources.extend(chromium(config.join("microsoft-edge"), "Edge"));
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
fn firefox_label(folder: &str) -> &str {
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

fn source(name: String, format: Format, root: PathBuf) -> Option<Source> {
    let (bookmark_name, history_name) = match format {
        Format::Chromium => ("Bookmarks", "History"),
        Format::Safari => ("Bookmarks.plist", "History.db"),
        Format::Firefox => ("places.sqlite", "places.sqlite"),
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
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("places.sqlite"))
        {
            return Self {
                name: "Firefox".into(),
                format: Format::Firefox,
                bookmarks: Some(path.clone()),
                history: Some(path),
            };
        }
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
        Format::Firefox => {
            let copy = snapshot(path)?;
            return firefox_bookmarks(&copy.1).map_err(io::Error::other);
        }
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

fn read_history(path: &Path, format: Format) -> io::Result<Vec<Link>> {
    // The browser may hold its database open and locked: read a copy.
    let copy = snapshot(path)?;
    links(&copy.1, match format {
        Format::Chromium => "SELECT COALESCE(title, ''), url FROM urls ORDER BY last_visit_time DESC LIMIT 1000",
        Format::Safari => "SELECT COALESCE(v.title, ''), i.url FROM history_visits v JOIN history_items i ON v.history_item = i.id ORDER BY v.visit_time DESC LIMIT 1000",
        Format::Firefox => "SELECT COALESCE(title, ''), url FROM moz_places WHERE last_visit_date IS NOT NULL AND hidden = 0 ORDER BY last_visit_date DESC LIMIT 1000",
    })
    .map_err(io::Error::other)
}

/// Firefox's bookmarks in its folders' order, without its smart folders (`place:` queries).
fn firefox_bookmarks(path: &Path) -> Result<Vec<Link>, rusqlite::Error> {
    links(
        path,
        "SELECT COALESCE(b.title, p.title, ''), p.url FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND p.url NOT LIKE 'place:%' ORDER BY b.parent, b.position",
    )
}

/// A copy of a browser's database and its write-ahead log in a folder of its own, which goes
/// with it: Firefox and Chrome keep theirs locked while they run.
fn snapshot(path: &Path) -> io::Result<(tempfile::TempDir, PathBuf)> {
    let folder = tempfile::tempdir()?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("Choose a database file"))?;
    let copy = folder.path().join(name);
    fs::copy(path, &copy)?;
    let mut log = name.to_owned();
    log.push("-wal");
    let wal = path.with_file_name(&log);
    if wal.is_file() {
        fs::copy(&wal, folder.path().join(&log))?;
    }
    Ok((folder, copy))
}

fn links(path: &Path, sql: &str) -> Result<Vec<Link>, rusqlite::Error> {
    // The copy is opened for writing so that SQLite can replay its log.
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mut query = db.prepare(sql)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn places(folder: &Path) -> PathBuf {
        let path = folder.join("places.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT, title TEXT, last_visit_date INTEGER, hidden INTEGER DEFAULT 0);
             CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER, position INTEGER, title TEXT);
             INSERT INTO moz_places VALUES (1, 'https://a.example/', 'A page', 200, 0);
             INSERT INTO moz_places VALUES (2, 'https://b.example/', 'B page', 100, 0);
             INSERT INTO moz_places VALUES (3, 'place:sort=8', 'Recent', NULL, 0);
             INSERT INTO moz_places VALUES (4, 'https://never.example/', 'Never visited', NULL, 0);
             INSERT INTO moz_places VALUES (5, 'https://hidden.example/', 'Frame', 300, 1);
             INSERT INTO moz_bookmarks VALUES (10, 2, NULL, 1, 0, 'Toolbar');
             INSERT INTO moz_bookmarks VALUES (11, 1, 2, 10, 1, NULL);
             INSERT INTO moz_bookmarks VALUES (12, 1, 1, 10, 0, 'Renamed A');
             INSERT INTO moz_bookmarks VALUES (13, 1, 3, 10, 2, 'Smart');",
        )
        .unwrap();
        path
    }

    fn pairs(links: &[Link]) -> Vec<(String, String)> {
        links
            .iter()
            .map(|link| (link.title.clone(), link.url.clone()))
            .collect()
    }

    #[test]
    fn firefox_bookmarks_and_history_come_from_places() {
        let folder = tempfile::tempdir().unwrap();
        let path = places(folder.path());
        let source = Source::from_file(path);
        let imported = source.read(true, true);
        assert!(imported.errors.is_empty(), "{:?}", imported.errors);
        assert_eq!(
            pairs(&imported.bookmarks),
            [
                ("Renamed A".to_owned(), "https://a.example/".to_owned()),
                ("B page".into(), "https://b.example/".into()),
            ]
        );
        assert_eq!(
            pairs(&imported.history),
            [
                ("A page".to_owned(), "https://a.example/".to_owned()),
                ("B page".into(), "https://b.example/".into()),
            ]
        );
    }

    #[test]
    fn a_database_another_program_locks_is_still_read() {
        let folder = tempfile::tempdir().unwrap();
        let path = places(folder.path());
        let holder = Connection::open(&path).unwrap();
        holder
            .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE;")
            .unwrap();
        let history = read_history(&path, Format::Firefox).unwrap();
        assert_eq!(history.len(), 2);
        drop(holder);
    }

    #[test]
    fn firefox_profiles_are_named_after_their_folder() {
        assert_eq!(firefox_label("a1b2c3d4.default-release"), "default-release");
        assert_eq!(firefox_label("plain"), "plain");
    }
}
