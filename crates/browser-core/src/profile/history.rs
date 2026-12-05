//! Visit history, kept in a file of its own beside the profile (`history.jsonl` next to
//! `browser.json`): one visit a line, oldest first. A visit adds a line, so remembering many
//! pages costs little on each page load. The file is written whole only when history is cleared,
//! edited or merged, or once it holds twice the limit. A profile saved before this kept its
//! history in `browser.json`; that history is read until the file exists.

use std::{
    collections::HashSet,
    fs,
    io::{self, BufRead as _, BufReader, Write as _},
    path::{Path, PathBuf},
};

use super::Link;

/// How many pages history remembers, one entry a page.
pub const HISTORY_LIMIT: usize = 10_000;

/// The most visits one save adds at the end of the file; more are written whole.
const APPENDED: usize = 64;

/// The history file beside a profile's file.
pub(super) fn path_for(profile: &Path) -> PathBuf {
    profile.with_file_name("history.jsonl")
}

/// The history in a file, newest first, one entry a page. None when there is no file; lines
/// that cannot be read are left out.
pub(super) fn read(path: &Path) -> io::Result<Option<Vec<Link>>> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut visits = Vec::new();
    for line in BufReader::new(file).lines() {
        if let Ok(visit) = serde_json::from_str::<Link>(&line?) {
            visits.push(visit);
        }
    }
    let mut seen = HashSet::new();
    Ok(Some(
        visits
            .into_iter()
            .rev()
            .filter(|visit| seen.insert(visit.url.clone()))
            .take(HISTORY_LIMIT)
            .collect(),
    ))
}

/// A history file and what was written to it, so that a save adds only the visits made since.
#[derive(Default)]
pub struct HistoryFile {
    written: Option<Vec<Link>>,
    lines: usize,
}

impl HistoryFile {
    pub(super) fn save(&mut self, path: &Path, history: &[Link]) -> io::Result<()> {
        let added = self
            .written
            .as_deref()
            .filter(|_| self.lines < 2 * HISTORY_LIMIT)
            .and_then(|written| visits_since(written, history));
        match added {
            Some([]) => return Ok(()),
            Some(added) => {
                append(path, added)?;
                self.lines += added.len();
            }
            None => {
                rewrite(path, history)?;
                self.lines = history.len();
            }
        }
        self.written = Some(history.to_vec());
        Ok(())
    }
}

/// The visits at the head of `now` when it is `before` with them recorded, newest first, as
/// `Profile::record_visit` makes it; None for any other change.
fn visits_since<'a>(before: &[Link], now: &'a [Link]) -> Option<&'a [Link]> {
    (0..=now.len().min(APPENDED)).find_map(|count| {
        let (added, rest) = now.split_at(count);
        let urls: HashSet<&str> = added.iter().map(|visit| visit.url.as_str()).collect();
        if urls.len() != count {
            return None;
        }
        let mut kept = before
            .iter()
            .filter(|visit| !urls.contains(visit.url.as_str()));
        let same = rest.iter().all(|visit| kept.next() == Some(visit));
        // Only the oldest pages may have been let go, to stay within the limit.
        (same && (kept.next().is_none() || now.len() == HISTORY_LIMIT)).then_some(added)
    })
}

fn line(visit: &Link) -> io::Result<String> {
    serde_json::to_string(visit)
        .map(|text| text + "\n")
        .map_err(io::Error::other)
}

fn append(path: &Path, added: &[Link]) -> io::Result<()> {
    let mut text = String::new();
    for visit in added.iter().rev() {
        text.push_str(&line(visit)?);
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_data()
}

fn rewrite(path: &Path, history: &[Link]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    let mut text = String::new();
    for visit in history.iter().rev() {
        text.push_str(&line(visit)?);
    }
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Profile;

    fn visit(profile: &mut Profile, url: &str, at: u64) {
        assert!(profile.record_visit(url, url));
        profile.history[0].visited_at = Some(at);
    }

    fn line_count(path: &Path) -> usize {
        fs::read_to_string(path).unwrap().lines().count()
    }

    #[test]
    fn visits_are_added_at_the_end_and_read_back_newest_first() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("history.jsonl");
        let mut profile = Profile::default();
        let mut file = HistoryFile::default();
        visit(&mut profile, "https://a.example/", 1);
        visit(&mut profile, "https://b.example/", 2);
        file.save(&path, &profile.history).unwrap();
        assert_eq!(line_count(&path), 2);

        visit(&mut profile, "https://c.example/", 3);
        visit(&mut profile, "https://a.example/", 4);
        file.save(&path, &profile.history).unwrap();
        assert_eq!(line_count(&path), 4, "two lines added, nothing rewritten");
        file.save(&path, &profile.history).unwrap();
        assert_eq!(line_count(&path), 4, "an unchanged history writes nothing");

        let read = read(&path).unwrap().unwrap();
        assert_eq!(read, profile.history);
        assert_eq!(read[0].url, "https://a.example/");
        assert_eq!(read.len(), 3);
    }

    #[test]
    fn clearing_or_editing_rewrites_the_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("history.jsonl");
        let mut profile = Profile::default();
        let mut file = HistoryFile::default();
        for (at, url) in [
            "https://a.example/",
            "https://b.example/",
            "https://c.example/",
        ]
        .into_iter()
        .enumerate()
        {
            visit(&mut profile, url, at as u64);
            file.save(&path, &profile.history).unwrap();
        }
        assert_eq!(line_count(&path), 3);
        profile.history.remove(1);
        file.save(&path, &profile.history).unwrap();
        assert_eq!(read(&path).unwrap().unwrap(), profile.history);
        profile.clear_history(None);
        file.save(&path, &profile.history).unwrap();
        assert_eq!(read(&path).unwrap().unwrap(), Vec::<Link>::new());
    }

    #[test]
    fn history_keeps_ten_thousand_pages() {
        let mut profile = Profile::default();
        for index in 0..HISTORY_LIMIT + 5 {
            profile.record_visit("", &format!("https://example.org/{index}"));
        }
        assert_eq!(profile.history.len(), HISTORY_LIMIT);
        assert_eq!(
            profile.history[0].url,
            format!("https://example.org/{}", HISTORY_LIMIT + 4)
        );
        let mut before = profile.history.clone();
        profile.record_visit("", "https://example.org/new");
        assert_eq!(
            visits_since(&before, &profile.history).map(<[Link]>::len),
            Some(1),
            "the page let go at the limit still counts as a visit"
        );
        // Recent pages in another order read as visits to them, which give the same history.
        before.swap(3, 4);
        let added = visits_since(&before, &profile.history).unwrap();
        let urls: HashSet<&str> = added.iter().map(|visit| visit.url.as_str()).collect();
        let replayed: Vec<Link> = added
            .iter()
            .chain(
                before
                    .iter()
                    .filter(|visit| !urls.contains(visit.url.as_str())),
            )
            .take(HISTORY_LIMIT)
            .cloned()
            .collect();
        assert_eq!(replayed, profile.history);
        // Older pages in another order are no visits: the file is written whole.
        before.swap(100, 101);
        assert_eq!(visits_since(&before, &profile.history), None);
    }

    #[test]
    fn a_profile_moves_its_history_out_of_its_settings() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("browser.json");
        // A profile saved before keeps its history in its settings file.
        fs::write(
            &settings,
            r#"{"history":[{"title":"Old","url":"https://old.example/"}]}"#,
        )
        .unwrap();
        let mut profile = Profile::load(&settings).unwrap().unwrap();
        assert_eq!(profile.history.len(), 1);
        profile.record_visit("New", "https://new.example/");
        profile.save(&settings).unwrap();
        assert!(
            !fs::read_to_string(&settings)
                .unwrap()
                .contains("old.example")
        );
        let loaded = Profile::load(&settings).unwrap().unwrap();
        assert_eq!(loaded.history, profile.history);
    }
}
