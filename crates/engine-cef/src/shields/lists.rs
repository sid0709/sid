//! The lists, kept in the app's `Shields` folder as downloaded, and the engine built from
//! them, which a start loads in milliseconds instead of parsing the lists again.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read as _, Write as _},
    path::Path,
    sync::{Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use adblock::{Engine, FilterSet, lists::ParseOptions};
use serde::{Deserialize, Serialize};

struct List {
    id: &'static str,
    name: &'static str,
    url: &'static str,
}

/// Brave's defaults, EasyList (ads) and EasyPrivacy (trackers), with uBlock Origin's list
/// of exceptions that keep sites working, and its list of cookie notices, whose rules hide
/// the banners that ask for consent and stop the scripts that show them. Downloaded, never
/// shipped in the app.
const LISTS: [List; 4] = [
    List {
        id: "easylist",
        name: "EasyList",
        url: "https://easylist.to/easylist/easylist.txt",
    },
    List {
        id: "easyprivacy",
        name: "EasyPrivacy",
        url: "https://easylist.to/easylist/easyprivacy.txt",
    },
    List {
        id: "unbreak",
        name: "uBlock Origin Unbreak",
        url: "https://ublockorigin.github.io/uAssets/filters/unbreak.txt",
    },
    List {
        id: "cookie-notices",
        name: "uBlock Origin Cookie notices",
        url: "https://ublockorigin.github.io/uAssets/filters/annoyances-cookies.txt",
    },
];

const ENGINE: &str = "engine.dat";
const KEPT: &str = "lists.json";
const UPDATE_EVERY: Duration = Duration::from_secs(86_400);
const LIMIT: u64 = 32 * 1024 * 1024;

/// What is remembered of the lists between launches.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// When the lists were last checked, in seconds since 1970.
    updated: Option<u64>,
    etags: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// An engine is at work: until then, nothing is blocked.
    pub ready: bool,
    pub updating: bool,
    pub updated: Option<SystemTime>,
    /// What went wrong at the last update, in words.
    pub problem: Option<String>,
}

static STATUS: Mutex<Status> = Mutex::new(Status {
    ready: false,
    updating: false,
    updated: None,
    problem: None,
});

fn lock() -> MutexGuard<'static, Status> {
    STATUS.lock().unwrap_or_else(|error| error.into_inner())
}

pub fn status() -> Status {
    lock().clone()
}

/// Loads the engine kept on disk, else builds one from the lists on disk. Takes a few
/// hundred milliseconds when it builds: never on the UI thread.
pub fn load(folder: &Path) {
    let kept = read_kept(folder);
    let ready = load_engine(folder) || build(folder);
    super::tracker_hosts::load(folder);
    let mut status = lock();
    status.updated = kept.updated.map(time);
    status.ready |= ready;
}

/// Updates the lists when there is no engine yet, a day has passed, or a list is missing.
/// Blocks.
pub fn update_if_due(folder: &Path) {
    if due(&status(), folder) {
        update(folder, false);
    }
}

/// Whether to fetch now: no engine yet, a day since the last check, or a list this version
/// knows that is not on disk yet (one that an update of Sid added), which should not wait a day.
fn due(status: &Status, folder: &Path) -> bool {
    !status.ready
        || status
            .updated
            .is_none_or(|at| at.elapsed().is_ok_and(|age| age > UPDATE_EVERY))
        || LISTS
            .iter()
            .any(|list| !folder.join(format!("{}.txt", list.id)).exists())
}

/// Downloads the lists that changed (the server says when nothing did) and puts a new
/// engine to work when one did; `force` downloads them all again. One update at a time.
/// Blocks: never on the UI thread.
pub fn update(folder: &Path, force: bool) {
    {
        let mut status = lock();
        if status.updating {
            return;
        }
        status.updating = true;
        status.problem = None;
    }
    let mut kept = read_kept(folder);
    let mut changed = false;
    let mut failed = Vec::new();
    // A list is tens of thousands of lines: a short answer is an error page, not a list.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into();
    for list in &LISTS {
        let file = folder.join(format!("{}.txt", list.id));
        let tag = (!force && file.exists())
            .then(|| kept.etags.get(list.id))
            .flatten();
        let outcome = fetch(&agent, list.url, tag.map(String::as_str)).and_then(|answer| {
            let Some((text, tag)) = answer else {
                return Ok(false);
            };
            write(folder, &file, &text).map_err(|_| ())?;
            if let Some(tag) = tag {
                kept.etags.insert(list.id.into(), tag);
            }
            Ok(true)
        });
        match outcome {
            Ok(new) => changed |= new,
            Err(()) => failed.push(list.name),
        }
    }
    let ready = status().ready;
    let built = (changed || !ready) && build(folder);
    if changed {
        super::tracker_hosts::load(folder);
    }
    if failed.len() < LISTS.len() {
        kept.updated = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|since| since.as_secs());
    }
    if let Err(error) = serde_json::to_vec(&kept)
        .map_err(io::Error::other)
        .and_then(|bytes| write(folder, &folder.join(KEPT), &bytes))
    {
        eprintln!("Sid: could not remember the filter lists: {error}");
    }
    let mut status = lock();
    status.ready |= built;
    status.updated = kept.updated.map(time);
    status.problem = (!failed.is_empty()).then(|| {
        format!(
            "{} could not be downloaded; the last copy is used.",
            failed.join(", ")
        )
    });
    status.updating = false;
}

/// A list as it was downloaded, and the tag the server gave it.
type Fetched = (Vec<u8>, Option<String>);

/// The list at `url`, or None when the server says the tagged copy is current.
fn fetch(agent: &ureq::Agent, url: &str, tag: Option<&str>) -> Result<Option<Fetched>, ()> {
    let mut request = agent.get(url);
    if let Some(tag) = tag {
        request = request.header("If-None-Match", tag);
    }
    let mut response = request.call().map_err(|_| ())?;
    match response.status().as_u16() {
        304 => return Ok(None),
        200 => {}
        _ => return Err(()),
    }
    let tag = response
        .headers()
        .get("etag")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let mut text = Vec::new();
    response
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .reader()
        .read_to_end(&mut text)
        .map_err(|_| ())?;
    if text.len() <= 1_000 {
        return Err(());
    }
    Ok(Some((text, tag)))
}

fn load_engine(folder: &Path) -> bool {
    let Ok(bytes) = fs::read(folder.join(ENGINE)) else {
        return false;
    };
    let mut engine = Engine::default();
    // Bytes written by another version of the library, or damaged ones, do not read.
    if engine.deserialize(&bytes).is_err() {
        return false;
    }
    super::install(engine);
    true
}

/// Builds the engine from the lists on disk, puts it to work and keeps it; false when no
/// list is there yet.
fn build(folder: &Path) -> bool {
    let texts: Vec<String> = LISTS
        .iter()
        .filter_map(|list| fs::read_to_string(folder.join(format!("{}.txt", list.id))).ok())
        .collect();
    if texts.is_empty() {
        return false;
    }
    let mut filters = FilterSet::new(false);
    for text in texts {
        filters.add_filter_list(text, ParseOptions::default());
    }
    let engine = Engine::new_with_filter_set(filters);
    if let Err(error) = write(folder, &folder.join(ENGINE), &engine.serialize()) {
        eprintln!("Sid: could not keep the blocker: {error}");
    }
    super::install(engine);
    true
}

fn read_kept(folder: &Path) -> Kept {
    fs::read(folder.join(KEPT))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes a file of the folder whole or not at all.
fn write(folder: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

fn time(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::{Read as _, Write as _},
        net::TcpListener,
        thread,
    };

    use std::time::SystemTime;

    use super::{LISTS, Status, build, due, fetch, load_engine};

    #[test]
    fn a_list_added_by_an_update_is_fetched_without_waiting_a_day() {
        let folder = tempfile::tempdir().unwrap();
        let fresh = Status {
            ready: true,
            updated: Some(SystemTime::now()),
            ..Status::default()
        };
        assert!(due(&fresh, folder.path()), "no list is on disk yet");
        for list in &LISTS {
            fs::write(folder.path().join(format!("{}.txt", list.id)), "x").unwrap();
        }
        assert!(!due(&fresh, folder.path()), "all lists are here and fresh");
        assert!(due(&Status::default(), folder.path()), "no engine yet");
        let mut ids: Vec<_> = LISTS.iter().map(|list| list.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), LISTS.len(), "every list has a file of its own");
    }

    #[test]
    fn a_list_is_taken_only_whole_and_new() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/list.txt", listener.local_addr().unwrap());
        let answers = thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in [
                format!(
                    "HTTP/1.1 200 OK\r\nETag: \"1\"\r\nContent-Length: 1200\r\nConnection: close\r\n\r\n{}",
                    "a".repeat(1200)
                ),
                "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".into(),
                "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nshort".into(),
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut head = [0; 2048];
                let count = stream.read(&mut head).unwrap();
                asked.push(String::from_utf8_lossy(&head[..count]).to_lowercase());
                stream.write_all(answer.as_bytes()).unwrap();
            }
            asked
        });
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        let (text, tag) = fetch(&agent, &url, None).unwrap().unwrap();
        assert_eq!((text.len(), tag.as_deref()), (1200, Some("\"1\"")));
        assert_eq!(fetch(&agent, &url, Some("\"1\"")), Ok(None));
        assert_eq!(fetch(&agent, &url, None), Err(()));
        assert_eq!(fetch(&agent, &url, None), Err(()));
        let asked = answers.join().unwrap();
        assert!(!asked[0].contains("if-none-match"));
        assert!(asked[1].contains("if-none-match: \"1\""), "{}", asked[1]);
    }

    #[test]
    fn the_engine_is_built_from_the_lists_and_kept() {
        let folder = tempfile::tempdir().unwrap();
        assert!(!load_engine(folder.path()) && !build(folder.path()));
        fs::write(folder.path().join("easylist.txt"), "||ads.example^\n").unwrap();
        assert!(build(folder.path()));
        assert!(load_engine(folder.path()));
    }
}
