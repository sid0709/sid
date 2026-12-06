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
    /// What went wrong at the last update, in words.
    pub problem: Option<String>,
}

static STATUS: Mutex<Status> = Mutex::new(Status {
    ready: false,
    updating: false,
    updated: None,
    entries: 0,
    problem: None,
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
        status.problem = None;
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
    status.problem = refreshed.problem(&FEEDS, folder);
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
    failed: Vec<(&'static str, String)>,
    /// When the feeds were last checked, in seconds since 1970.
    updated: Option<u64>,
}

impl Refreshed {
    fn problem(&self, feeds: &[Feed], folder: &Path) -> Option<String> {
        if self.failed.is_empty() {
            return None;
        }
        let names: Vec<String> = self
            .failed
            .iter()
            .map(|(name, why)| format!("{name} ({why})"))
            .collect();
        let copies = feeds
            .iter()
            .filter(|feed| self.failed.iter().any(|(name, _)| *name == feed.name))
            .all(|feed| folder.join(file(feed)).exists());
        Some(format!(
            "{} could not be downloaded; {}.",
            names.join(", "),
            if copies {
                "the last copy is used"
            } else {
                "it is not checked until then"
            }
        ))
    }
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
            write(folder, &path, &text).map_err(|error| format!("not kept: {error}"))?;
            match tag {
                Some(tag) => kept.etags.insert(feed.id.into(), tag),
                None => kept.etags.remove(feed.id),
            };
            Ok(true)
        });
        match outcome {
            Ok(new) => changed |= new,
            Err(why) => failed.push((feed.name, why)),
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

/// The feed, or None when the server says the tagged copy is current. Err says why not, in a
/// few words.
fn fetch(agent: &ureq::Agent, feed: &Feed, tag: Option<&str>) -> Result<Option<Fetched>, String> {
    let mut request = agent.get(feed.url);
    if let Some(tag) = tag {
        request = request.header("If-None-Match", tag);
    }
    let mut response = request.call().map_err(|_| "not reachable".to_owned())?;
    match response.status().as_u16() {
        304 => return Ok(None),
        200 => {}
        code => return Err(format!("answered {code}")),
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
        .map_err(|_| "too big or cut short".to_owned())?;
    if text.len() <= SHORTEST {
        return Err("too short to be a feed".into());
    }
    // An error page that is long, a page to sign in on: it would replace a good copy.
    let addresses = ThreatList::from_feeds([(&*String::from_utf8_lossy(&text), feed.threat)]);
    if addresses.is_empty() {
        return Err("no addresses in it".into());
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
mod tests {
    use std::{
        fs,
        io::{Read as _, Write as _},
        net::TcpListener,
        thread,
    };

    use browser_core::Threat;

    use super::{FEEDS, Status};
    use super::{Feed, Refreshed, SystemTime, agent, due, fetch, read_kept, read_list, refresh};

    /// A server on this computer that gives each connection the next answer of `answers`, and
    /// the heads of the requests it got.
    fn serve(answers: Vec<String>) -> (String, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let thread = thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut head = [0; 2048];
                let count = stream.read(&mut head).unwrap();
                asked.push(String::from_utf8_lossy(&head[..count]).to_lowercase());
                stream.write_all(answer.as_bytes()).unwrap();
            }
            asked
        });
        (base, thread)
    }

    fn feed(url: String, id: &'static str, threat: Threat) -> Feed {
        Feed {
            id,
            name: id,
            url: Box::leak(url.into_boxed_str()),
            threat,
        }
    }

    fn answer(body: &str, etag: Option<&str>) -> String {
        let tag = etag.map_or_else(String::new, |tag| format!("ETag: {tag}\r\n"));
        format!(
            "HTTP/1.1 200 OK\r\n{tag}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn feed_text(host: &str, count: usize) -> String {
        let mut text = String::from("# a feed\n");
        for index in 0..count {
            text.push_str(&format!("http://{host}{index}.example/file{index}.bin\n"));
        }
        text
    }

    #[test]
    fn a_feed_is_taken_only_whole_and_new() {
        let text = feed_text("bad", 60);
        let (base, asked) = serve(vec![
            answer(&text, Some("\"1\"")),
            "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".into(),
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nshort".into(),
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            answer(&"<p>Sign in to the network</p>\n".repeat(60), None),
        ]);
        let feed = feed(format!("{base}/feed.txt"), "stub", Threat::Malware);
        let agent = agent();
        let (body, tag) = fetch(&agent, &feed, None).unwrap().unwrap();
        assert_eq!((body.len(), tag.as_deref()), (text.len(), Some("\"1\"")));
        assert_eq!(fetch(&agent, &feed, Some("\"1\"")), Ok(None));
        assert_eq!(
            fetch(&agent, &feed, None),
            Err("too short to be a feed".to_owned())
        );
        assert_eq!(fetch(&agent, &feed, None), Err("answered 404".to_owned()));
        assert_eq!(
            fetch(&agent, &feed, None),
            Err("no addresses in it".to_owned())
        );
        let asked = asked.join().unwrap();
        assert!(!asked[0].contains("if-none-match"));
        assert!(asked[1].contains("if-none-match: \"1\""), "{}", asked[1]);
    }

    #[test]
    fn an_unreachable_server_is_a_problem_in_words() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/feed.txt", listener.local_addr().unwrap());
        drop(listener);
        let feed = feed(url, "gone", Threat::Phishing);
        assert_eq!(
            fetch(&agent(), &feed, None),
            Err("not reachable".to_owned())
        );
    }

    #[test]
    fn the_feeds_are_kept_checked_again_and_made_into_a_list() {
        let folder = tempfile::tempdir().unwrap();
        let bad = feed_text("bad", 60);
        let phish = feed_text("phish", 50);
        let (base, asked) = serve(vec![
            // First start: both are new.
            answer(&bad, Some("\"b1\"")),
            answer(&phish, Some("\"p1\"")),
            // The next day: neither changed.
            "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".into(),
            "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".into(),
            // Then one is gone from its server.
            "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".into(),
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
        ]);
        let feeds = [
            feed(format!("{base}/bad.txt"), "bad", Threat::Malware),
            feed(format!("{base}/phish.txt"), "phish", Threat::Phishing),
        ];
        let agent = agent();

        assert!(read_list(&feeds, folder.path()).is_none());
        let first = refresh(&agent, &feeds, folder.path(), false);
        assert!(first.changed && first.failed.is_empty() && first.updated.is_some());
        assert_eq!(first.problem(&feeds, folder.path()), None);
        let list = read_list(&feeds, folder.path()).unwrap();
        assert_eq!(list.len(), 110);
        assert_eq!(
            list.lookup("http://bad3.example/file3.bin"),
            Some(Threat::Malware)
        );
        assert_eq!(
            list.lookup("http://phish49.example/file49.bin"),
            Some(Threat::Phishing)
        );
        assert_eq!(list.lookup("http://bad3.example/other.bin"), None);
        let kept = read_kept(folder.path());
        assert_eq!(kept.etags["bad"], "\"b1\"");

        let second = refresh(&agent, &feeds, folder.path(), false);
        assert!(!second.changed && second.failed.is_empty());

        let third = refresh(&agent, &feeds, folder.path(), false);
        assert!(!third.changed);
        assert_eq!(third.failed, [("phish", "answered 403".to_owned())]);
        assert_eq!(
            third.problem(&feeds, folder.path()).as_deref(),
            Some("phish (answered 403) could not be downloaded; the last copy is used.")
        );
        // The copy kept is still there to build from.
        assert_eq!(read_list(&feeds, folder.path()).unwrap().len(), 110);

        let asked = asked.join().unwrap();
        assert!(!asked[0].contains("if-none-match"));
        assert!(asked[2].contains("if-none-match: \"b1\""), "{}", asked[2]);
        assert!(asked[3].contains("if-none-match: \"p1\""), "{}", asked[3]);
    }

    #[test]
    fn a_feed_that_never_came_says_it_is_not_checked() {
        let folder = tempfile::tempdir().unwrap();
        let feeds = [feed("http://localhost/x".into(), "x", Threat::Malware)];
        let refreshed = Refreshed {
            changed: false,
            failed: vec![("x", "not reachable".into())],
            updated: None,
        };
        assert_eq!(
            refreshed.problem(&feeds, folder.path()).as_deref(),
            Some("x (not reachable) could not be downloaded; it is not checked until then.")
        );
    }

    #[test]
    fn a_feed_added_by_an_update_is_fetched_without_waiting_a_day() {
        let folder = tempfile::tempdir().unwrap();
        let fresh = Status {
            ready: true,
            updated: Some(SystemTime::now()),
            ..Status::default()
        };
        assert!(due(&fresh, &FEEDS, folder.path()), "no feed is on disk yet");
        for feed in &FEEDS {
            fs::write(folder.path().join(format!("{}.txt", feed.id)), "x").unwrap();
        }
        assert!(
            !due(&fresh, &FEEDS, folder.path()),
            "all feeds are here and fresh"
        );
        assert!(
            due(&Status::default(), &FEEDS, folder.path()),
            "no list yet"
        );
        let old = Status {
            ready: true,
            updated: Some(SystemTime::now() - std::time::Duration::from_secs(90_000)),
            ..Status::default()
        };
        assert!(due(&old, &FEEDS, folder.path()), "a day has passed");
        let mut ids: Vec<_> = FEEDS.iter().map(|feed| feed.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), FEEDS.len(), "every feed has a file of its own");
        assert!(
            FEEDS.iter().all(|feed| feed.url.starts_with("https://")),
            "feeds are fetched over HTTPS"
        );
    }
}
