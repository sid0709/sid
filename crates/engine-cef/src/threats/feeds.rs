//! The feeds, kept in the app's `SafeBrowsing` folder as downloaded, and the list built from
//! them, which a start reads in milliseconds. Fetched again once a day, when the server says
//! they changed.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read as _, Write as _},
    path::Path,
    sync::{Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use browser_core::{Threat, ThreatList};
use serde::{Deserialize, Serialize};

pub(super) struct Feed {
    /// Names the file the feed is kept in.
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    pub(super) url: &'static str,
    /// What its addresses are.
    pub(super) threat: Threat,
}

/// Free feeds of addresses that are online now: abuse.ch's URLhaus (malware) and OpenPhish's
/// community feed (phishing). One address a line, `#` for comments. Downloaded, never shipped
/// in the app. To use others, change this list: a feed is taken as it comes, nothing else.
pub(super) const FEEDS: [Feed; 2] = [
    Feed {
        id: "urlhaus",
        name: "URLhaus",
        url: "https://urlhaus.abuse.ch/downloads/text_online/",
        threat: Threat::Malware,
    },
    Feed {
        id: "openphish",
        name: "OpenPhish",
        url: "https://openphish.com/feed.txt",
        threat: Threat::Phishing,
    },
];

const KEPT: &str = "lists.json";
const UPDATE_EVERY: Duration = Duration::from_secs(86_400);
const LIMIT: u64 = 32 * 1024 * 1024;
/// A feed is thousands of lines: a shorter answer is an error page, not a feed.
const SHORTEST: usize = 1_000;

/// What is remembered of the feeds between launches.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// When the feeds were last checked, in seconds since 1970.
    updated: Option<u64>,
    etags: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// A list is at work: until then, no page is warned about.
    pub ready: bool,
    pub updating: bool,
    pub updated: Option<SystemTime>,
    /// How many addresses the list at work holds.
    pub entries: usize,
    /// Problems at the last update, in feed order.
    pub problems: Vec<FeedProblem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedProblem {
    pub name: &'static str,
    pub kind: FeedError,
    pub has_cached_copy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedError {
    Unreachable,
    Http(u16),
    Incomplete,
    TooShort,
    NoAddresses,
    CouldNotSave,
}

static STATUS: Mutex<Status> = Mutex::new(Status {
    ready: false,
    updating: false,
    updated: None,
    entries: 0,
    problems: Vec::new(),
});

fn lock() -> MutexGuard<'static, Status> {
    STATUS.lock().unwrap_or_else(|error| error.into_inner())
}

pub fn status() -> Status {
    lock().clone()
}

/// The names of the feeds the list is made of.
pub fn sources() -> Vec<&'static str> {
    FEEDS.iter().map(|feed| feed.name).collect()
}

/// Puts to work the list the feeds on disk make. Takes a moment: never on the UI thread.
pub fn load(folder: &Path) {
    let kept = read_kept(folder);
    let entries = build(&FEEDS, folder);
    let mut status = lock();
    status.updated = kept.updated.map(time);
    if let Some(entries) = entries {
        status.ready = true;
        status.entries = entries;
    }
}

/// Updates the feeds when there is no list yet, a day has passed, or a feed is missing.
/// Blocks.
pub fn update_if_due(folder: &Path) {
    if due(&status(), &FEEDS, folder) {
        update(folder, false);
    }
}

/// Whether to fetch now: no list yet, a day since the last check, or a feed this version
/// knows that is not on disk yet.
fn due(status: &Status, feeds: &[Feed], folder: &Path) -> bool {
    !status.ready
        || status
            .updated
            .is_none_or(|at| at.elapsed().is_ok_and(|age| age > UPDATE_EVERY))
        || feeds.iter().any(|feed| !folder.join(file(feed)).exists())
}

/// Downloads the feeds that changed (the server says when nothing did) and puts a new list to
/// work when one did; `force` downloads them all again. One update at a time. Blocks: never on
/// the UI thread.
pub fn update(folder: &Path, force: bool) {
    {
        let mut status = lock();
        if status.updating {
            return;
        }
        status.updating = true;
        status.problems.clear();
    }
    let refreshed = refresh(&agent(), &FEEDS, folder, force);
    let ready = status().ready;
    let built = (refreshed.changed || !ready)
        .then(|| build(&FEEDS, folder))
        .flatten();
    let mut status = lock();
    if let Some(entries) = built {
        status.ready = true;
        status.entries = entries;
    }
    status.updated = refreshed.updated.map(time);
    status.problems = refreshed.failed;
    status.updating = false;
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// What an update did.
struct Refreshed {
    /// A feed on disk is new.
    changed: bool,
    /// The feeds that could not be had, and why.
    failed: Vec<FeedProblem>,
    /// When the feeds were last checked, in seconds since 1970.
    updated: Option<u64>,
}

/// Fetches each feed that may have changed and keeps it, and what the servers said of it.
fn refresh(agent: &ureq::Agent, feeds: &[Feed], folder: &Path, force: bool) -> Refreshed {
    let mut kept = read_kept(folder);
    let mut changed = false;
    let mut failed = Vec::new();
    for feed in feeds {
        let path = folder.join(file(feed));
        let tag = (!force && path.exists())
            .then(|| kept.etags.get(feed.id))
            .flatten();
        let outcome = fetch(agent, feed, tag.map(String::as_str)).and_then(|answer| {
            let Some((text, tag)) = answer else {
                return Ok(false);
            };
            write(folder, &path, &text).map_err(|_| FeedError::CouldNotSave)?;
            match tag {
                Some(tag) => kept.etags.insert(feed.id.into(), tag),
                None => kept.etags.remove(feed.id),
            };
            Ok(true)
        });
        match outcome {
            Ok(new) => changed |= new,
            Err(kind) => failed.push(FeedProblem {
                name: feed.name,
                kind,
                has_cached_copy: path.is_file(),
            }),
        }
    }
    if failed.len() < feeds.len() {
        kept.updated = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|since| since.as_secs());
    }
    if let Err(error) = serde_json::to_vec(&kept)
        .map_err(io::Error::other)
        .and_then(|bytes| write(folder, &folder.join(KEPT), &bytes))
    {
        eprintln!("Sid: could not remember the dangerous-site feeds: {error}");
    }
    Refreshed {
        changed,
        failed,
        updated: kept.updated,
    }
}

/// A feed as it was downloaded, and the tag the server gave it.
type Fetched = (Vec<u8>, Option<String>);

/// The feed, or None when the server says the tagged copy is current.
fn fetch(
    agent: &ureq::Agent,
    feed: &Feed,
    tag: Option<&str>,
) -> Result<Option<Fetched>, FeedError> {
    let mut request = agent.get(feed.url);
    if let Some(tag) = tag {
        request = request.header("If-None-Match", tag);
    }
    let mut response = request.call().map_err(|_| FeedError::Unreachable)?;
    match response.status().as_u16() {
        304 => return Ok(None),
        200 => {}
        code => return Err(FeedError::Http(code)),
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
        .map_err(|_| FeedError::Incomplete)?;
    if text.len() <= SHORTEST {
        return Err(FeedError::TooShort);
    }
    // An error page that is long, a page to sign in on: it would replace a good copy.
    let addresses = ThreatList::from_feeds([(&*String::from_utf8_lossy(&text), feed.threat)]);
    if addresses.is_empty() {
        return Err(FeedError::NoAddresses);
    }
    Ok(Some((text, tag)))
}

/// Builds the list from the feeds on disk, puts it to work and says how many addresses it
/// holds; None when no feed is there yet.
fn build(feeds: &[Feed], folder: &Path) -> Option<usize> {
    let list = read_list(feeds, folder)?;
    let entries = list.len();
    super::install(list);
    Some(entries)
}

/// The list the feeds on disk make; None when no feed is there yet.
fn read_list(feeds: &[Feed], folder: &Path) -> Option<ThreatList> {
    let texts: Vec<(String, Threat)> = feeds
        .iter()
        .filter_map(|feed| {
            let bytes = fs::read(folder.join(file(feed))).ok()?;
            Some((String::from_utf8_lossy(&bytes).into_owned(), feed.threat))
        })
        .collect();
    if texts.is_empty() {
        return None;
    }
    Some(ThreatList::from_feeds(
        texts.iter().map(|(text, threat)| (text.as_str(), *threat)),
    ))
}

fn file(feed: &Feed) -> String {
    format!("{}.txt", feed.id)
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
mod tests;
