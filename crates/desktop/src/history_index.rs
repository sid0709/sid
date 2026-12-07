use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use browser_core::HistoryTextPreferences;
use rusqlite::{Connection, OpenFlags, params};

pub(crate) const FILE_NAME: &str = "history-text.sqlite3";
const MAX_PAGE_BYTES: usize = 50 * 1024;
const MAX_TEXT_BYTES: usize = 12 * 1024 * 1024;
const RETENTION: u64 = 30 * 24 * 60 * 60;
const MATCHES: usize = 6;

#[derive(Clone)]
pub(crate) struct HistoryIndex(Arc<IndexFile>);

struct IndexFile {
    path: PathBuf,
    generation: AtomicU64,
    stored_bytes: AtomicU64,
    pruned_at: AtomicU64,
    database: Mutex<()>,
}

pub(crate) struct VisitText {
    pub(crate) address: String,
    pub(crate) title: String,
    pub(crate) text: String,
    pub(crate) at: u64,
}

pub(crate) struct Snippet {
    pub(crate) title: String,
    pub(crate) address: String,
    pub(crate) text: String,
}

impl HistoryIndex {
    pub(crate) fn new(profile: &Path) -> Self {
        let path = profile.join(FILE_NAME);
        Self(Arc::new(IndexFile {
            stored_bytes: AtomicU64::new(file_bytes(&path)),
            path,
            generation: AtomicU64::new(0),
            pruned_at: AtomicU64::new(0),
            database: Mutex::new(()),
        }))
    }

    pub(crate) fn size(&self) -> u64 {
        self.0.stored_bytes.load(Ordering::Relaxed)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.0.generation.load(Ordering::Acquire)
    }

    pub(crate) fn cancel_pending(&self) {
        self.0.generation.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn needs_retention_cleanup(&self, now: u64) -> bool {
        self.size() > 0
            && self
                .0
                .pruned_at
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |previous| {
                    (now.saturating_sub(previous) >= 24 * 60 * 60).then_some(now)
                })
                .is_ok()
    }

    pub(crate) fn insert(
        &self,
        mut visit: VisitText,
        preferences: &HistoryTextPreferences,
        generation: u64,
    ) -> rusqlite::Result<()> {
        let Some(host) = eligible_host(&visit.address, preferences) else {
            return Ok(());
        };
        truncate(&mut visit.text, MAX_PAGE_BYTES);
        truncate(&mut visit.title, 512);
        if visit.text.trim().is_empty() {
            return Ok(());
        }
        let _database = self
            .0
            .database
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if self.generation() != generation {
            return Ok(());
        }
        let mut connection = self.open(true)?;
        let tx = connection.transaction()?;
        tx.execute(
            "DELETE FROM visits WHERE address = ?1 OR visited_at < ?2",
            params![visit.address, visit.at.saturating_sub(RETENTION)],
        )?;
        tx.execute(
            "INSERT INTO visits(address, title, body, host, visited_at, bytes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                visit.address,
                visit.title,
                visit.text,
                host,
                visit.at,
                visit.text.len()
            ],
        )?;
        tx.execute(
            "DELETE FROM visits WHERE rowid IN (
               SELECT rowid FROM (
                 SELECT rowid, row_number() OVER kept AS item,
                        sum(bytes) OVER kept AS retained
                 FROM visits WINDOW kept AS (ORDER BY visited_at DESC, rowid DESC)
               ) WHERE retained > ?1 OR item > 2000
             )",
            [MAX_TEXT_BYTES],
        )?;
        if self.generation() == generation {
            tx.commit()?;
        }
        self.update_size();
        Ok(())
    }

    pub(crate) fn search(
        &self,
        question: &str,
        preferences: &HistoryTextPreferences,
        now: u64,
    ) -> rusqlite::Result<Vec<Snippet>> {
        let query = search_query(question);
        if query.is_empty() || !preferences.enabled {
            return Ok(Vec::new());
        }
        let _database = self
            .0
            .database
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if !self.0.path.exists() {
            return Ok(Vec::new());
        }
        let connection =
            Connection::open_with_flags(&self.0.path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut statement = connection.prepare(
            "SELECT title, address, snippet(visits, 2, '', '', '…', 24)
             FROM visits WHERE visits MATCH ?1 AND visited_at >= ?2
             AND NOT EXISTS (
               SELECT 1 FROM json_each(?3)
               WHERE host = value OR substr(host, -length(value)-1) = '.' || value
             )
             ORDER BY bm25(visits, 0, 2, 1), visited_at DESC LIMIT ?4",
        )?;
        let excluded = serde_json::to_string(&preferences.excluded_hosts).unwrap_or_default();
        statement
            .query_map(
                params![query, now.saturating_sub(RETENTION), excluded, MATCHES],
                |row| {
                    let mut text: String = row.get(2)?;
                    truncate(&mut text, 640);
                    Ok(Snippet {
                        title: row.get(0)?,
                        address: row.get(1)?,
                        text,
                    })
                },
            )?
            .collect()
    }

    pub(crate) fn clean(
        &self,
        since: Option<u64>,
        excluded_hosts: Option<&[String]>,
        now: u64,
    ) -> rusqlite::Result<()> {
        let _database = self
            .0
            .database
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        if !self.0.path.exists() {
            return Ok(());
        }
        let connection = self.open(false)?;
        let removed = if let Some(hosts) = excluded_hosts {
            let excluded = serde_json::to_string(hosts).unwrap_or_default();
            connection.execute(
                "DELETE FROM visits WHERE visited_at < ?1 OR EXISTS (
                   SELECT 1 FROM json_each(?2)
                   WHERE host = value OR substr(host, -length(value)-1) = '.' || value
                 )",
                params![now.saturating_sub(RETENTION), excluded],
            )?
        } else {
            connection.execute(
                "DELETE FROM visits WHERE visited_at >= ?1",
                [since.unwrap_or(0)],
            )?
        };
        if removed > 0 {
            connection.execute_batch("VACUUM")?;
        }
        self.update_size();
        Ok(())
    }

    fn open(&self, create: bool) -> rusqlite::Result<Connection> {
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
        if create {
            #[cfg(unix)]
            if !self.0.path.exists() {
                use std::os::unix::fs::OpenOptionsExt as _;
                if let Err(error) = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&self.0.path)
                    && error.kind() != std::io::ErrorKind::AlreadyExists
                {
                    return Err(rusqlite::Error::SqliteFailure(
                        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                        None,
                    ));
                }
            }
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let connection = Connection::open_with_flags(&self.0.path, flags)?;
        connection.busy_timeout(Duration::from_secs(2))?;
        connection.execute_batch(
            "PRAGMA secure_delete = ON;
             PRAGMA max_page_count = 16384;
             CREATE VIRTUAL TABLE IF NOT EXISTS visits USING fts5(
               address UNINDEXED, title, body, host UNINDEXED, visited_at UNINDEXED, bytes UNINDEXED
             );
             INSERT INTO visits(visits, rank) VALUES('secure-delete', 1);",
        )?;
        Ok(connection)
    }

    fn update_size(&self) {
        self.0
            .stored_bytes
            .store(file_bytes(&self.0.path), Ordering::Relaxed);
    }
}

pub(crate) fn eligible_host(address: &str, preferences: &HistoryTextPreferences) -> Option<String> {
    if !preferences.enabled || address.len() > 2048 {
        return None;
    }
    let url = url::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.');
    (!preferences.excludes(host)).then(|| host.to_owned())
}

fn file_bytes(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |metadata| metadata.len())
}

fn truncate(value: &mut String, limit: usize) {
    if value.len() > limit {
        value.truncate(value.floor_char_boundary(limit));
    }
}

fn search_query(question: &str) -> String {
    question
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| (2..=64).contains(&word.len()))
        .take(10)
        .map(|word| format!("\"{word}\""))
        .collect::<Vec<_>>()
        .join(" OR ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(host: &str, text: &str, at: u64) -> VisitText {
        VisitText {
            address: format!("https://{host}/"),
            title: host.into(),
            text: text.into(),
            at,
        }
    }

    #[test]
    fn ranks_matches_and_removes_old_or_excluded_text() {
        let dir = tempfile::tempdir().unwrap();
        let index = HistoryIndex::new(dir.path());
        let mut settings = HistoryTextPreferences {
            enabled: true,
            ..Default::default()
        };
        let now = 90 * 24 * 60 * 60;
        for visit in [
            visit("better.example", "coral reef coral coral", now),
            visit(
                "other.example",
                "this was a long article on a coral reef",
                now,
            ),
            visit("old.example", "coral in old history", now - RETENTION - 1),
        ] {
            index.insert(visit, &settings, index.generation()).unwrap();
        }
        let results = index.search("coral", &settings, now).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].title, "better.example");
        assert!(results[0].text.contains("coral reef"));
        settings.set_exclusions("better.example");
        assert_eq!(index.search("coral", &settings, now).unwrap().len(), 1);
        index
            .clean(None, Some(&settings.excluded_hosts), now)
            .unwrap();
        settings.excluded_hosts.clear();
        assert_eq!(index.search("coral", &settings, now).unwrap().len(), 1);
        index.clean(Some(now), None, now).unwrap();
        assert!(index.search("coral", &settings, now).unwrap().is_empty());
    }

    #[test]
    fn disabled_and_cancelled_captures_do_not_create_the_database() {
        let dir = tempfile::tempdir().unwrap();
        let index = HistoryIndex::new(dir.path());
        let mut settings = HistoryTextPreferences::default();
        index
            .insert(
                visit("example.com", "a page", 0),
                &settings,
                index.generation(),
            )
            .unwrap();
        assert!(!index.0.path.exists());
        settings.enabled = true;
        let old_generation = index.generation();
        index.cancel_pending();
        index
            .insert(visit("example.com", "a page", 0), &settings, old_generation)
            .unwrap();
        assert!(!index.0.path.exists());
        assert_eq!(
            eligible_host("https://me:secret@example.com", &settings),
            None
        );
        assert_eq!(eligible_host("sid://settings/", &settings), None);
    }
}
