mod arc;
mod html;

use std::{
    fs,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

use browser_core::{Bookmark, Link};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

#[derive(Clone, Copy)]
pub(super) enum Format {
    Chromium,
    Safari,
    /// Bookmarks and history both live in the profile's places.sqlite.
    Firefox,
    /// Arc's pinned tabs and Favorites, from `StorableSidebar.json`; it holds no history.
    Arc,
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
    /// The bookmarks with their folders.
    pub(super) bookmarks: Vec<Bookmark>,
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
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("StorableSidebar.json"))
        {
            return Self {
                name: "Arc".into(),
                format: Format::Arc,
                bookmarks: Some(path),
                history: None,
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

fn read_bookmarks(path: &Path, format: Format) -> io::Result<Vec<Bookmark>> {
    if html::is_export(path) {
        return html::read(path);
    }
    match format {
        Format::Arc => arc::read(path),
        Format::Firefox => {
            let copy = snapshot(path)?;
            firefox_bookmarks(&copy.1).map_err(io::Error::other)
        }
        Format::Chromium => {
            let value: Value = open_json(path)?;
            let roots = value["roots"]
                .as_object()
                .ok_or_else(|| io::Error::other("Choose a Chrome Bookmarks file"))?;
            // The bar's bookmarks at the top; the other roots as folders of their own.
            let mut entries = roots
                .get("bookmark_bar")
                .map(|bar| chromium_children(bar, 0))
                .unwrap_or_default();
            for (key, title) in [("other", "Other Bookmarks"), ("synced", "Mobile Bookmarks")] {
                if let Some(root) = roots.get(key) {
                    entries.extend(folder(title, chromium_children(root, 0)));
                }
            }
            Ok(entries)
        }
        Format::Safari => {
            let value = plist::Value::from_file(path).map_err(io::Error::other)?;
            let mut entries = Vec::new();
            for child in value
                .as_dictionary()
                .and_then(|root| root.get("Children"))
                .and_then(plist::Value::as_array)
                .into_iter()
                .flatten()
            {
                let Some(node) = child.as_dictionary() else {
                    continue;
                };
                let title = node.get("Title").and_then(plist::Value::as_string);
                match title {
                    // The reading list is not bookmarks.
                    Some("com.apple.ReadingList") => {}
                    Some("BookmarksBar") => entries.extend(safari_children(node, 0)),
                    Some("BookmarksMenu") => {
                        entries.extend(folder("Bookmarks Menu", safari_children(node, 0)))
                    }
                    _ => entries.extend(safari_entry(child, 0)),
                }
            }
            Ok(entries)
        }
    }
}

/// Folders as deep as this are read; deeper ones are left out.
const DEEPEST: usize = 12;

/// A folder of `entries`, when it holds any.
fn folder(title: &str, entries: Vec<Bookmark>) -> Option<Bookmark> {
    let (pages, folders): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .partition(|entry| matches!(entry, Bookmark::Page(_)));
    let pages: Vec<Link> = pages
        .into_iter()
        .filter_map(|entry| match entry {
            Bookmark::Page(page) => Some(page),
            Bookmark::Folder { .. } => None,
        })
        .collect();
    (!pages.is_empty() || !folders.is_empty()).then(|| Bookmark::Folder {
        title: title.to_owned(),
        pages,
        folders,
    })
}

fn chromium_children(node: &Value, depth: usize) -> Vec<Bookmark> {
    if depth >= DEEPEST {
        return Vec::new();
    }
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|child| {
            if let Some(url) = child["url"].as_str() {
                return Some(Bookmark::Page(Link::new(
                    child["name"].as_str().unwrap_or(url),
                    url,
                )));
            }
            let title = child["name"].as_str().unwrap_or("Folder");
            folder(title, chromium_children(child, depth + 1))
        })
        .collect()
}

fn safari_children(node: &plist::Dictionary, depth: usize) -> Vec<Bookmark> {
    if depth >= DEEPEST {
        return Vec::new();
    }
    node.get("Children")
        .and_then(plist::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|child| safari_entry(child, depth + 1))
        .collect()
}

fn safari_entry(value: &plist::Value, depth: usize) -> Option<Bookmark> {
    let node = value.as_dictionary()?;
    if let Some(url) = node.get("URLString").and_then(plist::Value::as_string) {
        let title = node
            .get("URIDictionary")
            .and_then(plist::Value::as_dictionary)
            .and_then(|uri| uri.get("title"))
            .and_then(plist::Value::as_string);
        return Some(Bookmark::Page(Link::new(title.unwrap_or(url), url)));
    }
    let title = node
        .get("Title")
        .and_then(plist::Value::as_string)
        .unwrap_or("Folder");
    folder(title, safari_children(node, depth))
}

fn read_history(path: &Path, format: Format) -> io::Result<Vec<Link>> {
    // The browser may hold its database open and locked: read a copy.
    let copy = snapshot(path)?;
    links(&copy.1, match format {
        Format::Chromium => "SELECT COALESCE(title, ''), url FROM urls ORDER BY last_visit_time DESC LIMIT 1000",
        Format::Safari => "SELECT COALESCE(v.title, ''), i.url FROM history_visits v JOIN history_items i ON v.history_item = i.id ORDER BY v.visit_time DESC LIMIT 1000",
        Format::Firefox => "SELECT COALESCE(title, ''), url FROM moz_places WHERE last_visit_date IS NOT NULL AND hidden = 0 ORDER BY last_visit_date DESC LIMIT 1000",
        // Arc's sidebar file holds no history; its visits are in its Chromium profile.
        Format::Arc => return Ok(Vec::new()),
    })
    .map_err(io::Error::other)
}

/// A row of Firefox's bookmarks: id, kind (1 page, 2 folder), parent, title, address.
type PlaceRow = (i64, i64, i64, String, Option<String>);
type Children<'a> = std::collections::HashMap<i64, Vec<&'a PlaceRow>>;

/// Firefox's bookmarks with their folders, in its order: the toolbar's at the top, its menu
/// and other bookmarks as folders, without tags or smart folders (`place:` queries).
fn firefox_bookmarks(path: &Path) -> Result<Vec<Bookmark>, rusqlite::Error> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mut query = db.prepare(
        "SELECT b.id, b.type, b.parent, COALESCE(b.title, p.title, ''), p.url FROM moz_bookmarks b LEFT JOIN moz_places p ON b.fk = p.id WHERE b.type IN (1, 2) ORDER BY b.parent, b.position",
    )?;
    let rows: Vec<PlaceRow> = query
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut children: Children<'_> = std::collections::HashMap::new();
    for row in &rows {
        children.entry(row.2).or_default().push(row);
    }
    fn under(parent: i64, children: &Children<'_>, depth: usize) -> Vec<Bookmark> {
        if depth >= DEEPEST {
            return Vec::new();
        }
        children
            .get(&parent)
            .into_iter()
            .flatten()
            .filter_map(|(id, kind, _, title, url)| match (kind, url) {
                (1, Some(url)) if !url.starts_with("place:") => {
                    Some(Bookmark::Page(Link::new(title.clone(), url.clone())))
                }
                (2, _) => folder(title, under(*id, children, depth + 1)),
                _ => None,
            })
            .collect()
    }
    // Firefox's fixed folders, by the GUIDs it gives them.
    let root_of = |guid: &str| -> Option<i64> {
        db.query_row(
            "SELECT id FROM moz_bookmarks WHERE guid = ?1",
            [guid],
            |row| row.get(0),
        )
        .ok()
    };
    let toolbar = root_of("toolbar_____");
    let menu = root_of("menu________");
    let unfiled = root_of("unfiled_____");
    let mobile = root_of("mobile______");
    if toolbar.is_none() && menu.is_none() && unfiled.is_none() {
        // Not Firefox's layout: every folder with no known parent stands at the top.
        let known: std::collections::HashSet<i64> = rows.iter().map(|row| row.0).collect();
        let mut entries = Vec::new();
        let mut parents: Vec<i64> = rows
            .iter()
            .map(|row| row.2)
            .filter(|parent| !known.contains(parent))
            .collect();
        parents.sort_unstable();
        parents.dedup();
        for parent in parents {
            entries.extend(under(parent, &children, 0));
        }
        return Ok(entries);
    }
    let mut entries = toolbar
        .map(|id| under(id, &children, 0))
        .unwrap_or_default();
    for (root, title) in [
        (menu, "Bookmarks Menu"),
        (unfiled, "Other Bookmarks"),
        (mobile, "Mobile Bookmarks"),
    ] {
        if let Some(id) = root {
            entries.extend(folder(title, under(id, &children, 0)));
        }
    }
    Ok(entries)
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
        // A database without Firefox's fixed folders: its folders stand at the top.
        let [Bookmark::Folder { title, pages, .. }] = imported.bookmarks.as_slice() else {
            panic!("one folder");
        };
        assert_eq!(title, "Toolbar");
        assert_eq!(
            pairs(pages),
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
