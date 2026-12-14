//! Reads the history, and the bookmarks of Firefox, from the databases the browsers keep.

use super::*;

pub(super) fn read_history(path: &Path, format: Format) -> io::Result<Vec<Link>> {
    // The browser may hold its database open and locked: read a copy.
    let copy = snapshot(path)?;
    // Each query gives a title, an address and the last visit in the browser's own clock, which
    // `visit_seconds` turns into seconds since 1970.
    let sql = match format {
        Format::Chromium => "SELECT COALESCE(title, ''), url, last_visit_time FROM urls WHERE hidden = 0 ORDER BY last_visit_time DESC LIMIT ?1",
        Format::Safari => "SELECT COALESCE(v.title, ''), i.url, CAST(v.visit_time AS INTEGER) FROM history_visits v JOIN history_items i ON v.history_item = i.id ORDER BY v.visit_time DESC LIMIT ?1",
        Format::Firefox => "SELECT COALESCE(title, ''), url, last_visit_date FROM moz_places WHERE last_visit_date IS NOT NULL AND hidden = 0 ORDER BY last_visit_date DESC LIMIT ?1",
        // Arc's sidebar file holds no history; its visits are in its Chromium profile.
        Format::Arc => return Ok(Vec::new()),
    };
    links(&copy.1, sql, format).map_err(io::Error::other)
}

/// Seconds between 1601, where Chromium's clock starts, and 1970.
const CHROMIUM_EPOCH: i64 = 11_644_473_600;
/// Seconds between 1970 and 2001, where Safari's clock starts.
const SAFARI_EPOCH: i64 = 978_307_200;

/// A visit time in the browser's clock as seconds since 1970; none when it is not a time.
pub(super) fn visit_seconds(format: Format, time: i64) -> Option<u64> {
    let seconds = match format {
        Format::Chromium => (time / 1_000_000).checked_sub(CHROMIUM_EPOCH)?,
        Format::Firefox => time / 1_000_000,
        Format::Safari => time.checked_add(SAFARI_EPOCH)?,
        Format::Arc => return None,
    };
    u64::try_from(seconds).ok().filter(|seconds| *seconds > 0)
}

/// A row of Firefox's bookmarks: id, kind (1 page, 2 folder), parent, title, address.
type PlaceRow = (i64, i64, i64, String, Option<String>);
type Children<'a> = std::collections::HashMap<i64, Vec<&'a PlaceRow>>;

/// Firefox's bookmarks with their folders, in its order: the toolbar's at the top, its menu
/// and other bookmarks as folders, without tags or smart folders (`place:` queries).
pub(super) fn firefox_bookmarks(path: &Path) -> Result<Vec<Bookmark>, rusqlite::Error> {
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
pub(crate) fn snapshot(path: &Path) -> io::Result<(tempfile::TempDir, PathBuf)> {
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

fn links(path: &Path, sql: &str, format: Format) -> Result<Vec<Link>, rusqlite::Error> {
    // The copy is opened for writing so that SQLite can replay its log.
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mut query = db.prepare(sql)?;
    let limit = i64::try_from(browser_core::HISTORY_LIMIT).unwrap_or(i64::MAX);
    query
        .query_map([limit], |row| {
            let mut link = Link::new(row.get::<_, String>(0)?, row.get::<_, String>(1)?);
            link.visited_at = row
                .get::<_, Option<i64>>(2)?
                .and_then(|time| visit_seconds(format, time));
            Ok(link)
        })?
        .collect()
}

pub(crate) fn open_json(path: &Path) -> io::Result<Value> {
    serde_json::from_reader(BufReader::new(fs::File::open(path)?)).map_err(Into::into)
}
