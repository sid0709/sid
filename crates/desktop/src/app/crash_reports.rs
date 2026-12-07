//! Crash capture is local. One app-wide queue holds only dumps from known regular launches.
mod dumps;
mod upload;

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gpui::{App, AppContext as _, Global, Timer};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::window::BrowserWindow;
use dumps::Dump;

const CONTENTS: &str = "A report includes a minidump, product version, and system information. The minidump may contain page addresses, text, or other fragments of memory.";
const POLL: Duration = Duration::from_secs(15);
const RETAIN_MILLIS: u64 = 5 * 24 * 60 * 60 * 1000;
const MAX_REPORTS: usize = 20;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) enum Consent {
    #[default]
    Ask,
    Always,
    Never,
}

impl Consent {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "ask" => Some(Self::Ask),
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            _ => None,
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Always => "always",
            Self::Never => "never",
        }
    }
}

pub(crate) enum Action {
    Send,
    Discard,
    Consent(Consent),
    Delete(String),
    Configure {
        address: String,
        key: Zeroizing<String>,
    },
}

#[derive(Clone, Default)]
pub(crate) struct View {
    pub(crate) consent: Consent,
    pub(crate) endpoint: String,
    pub(crate) pending: Vec<Report>,
    pub(crate) sending: bool,
    pub(crate) problem: Option<&'static str>,
}

#[derive(Clone)]
pub(crate) struct Report {
    pub(crate) id: String,
    pub(crate) size: u64,
    pub(crate) time: u64,
}

#[derive(Clone, Deserialize, Serialize)]
struct Pending {
    dump: Dump,
    approved: bool,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Settings {
    consent: Consent,
    endpoint: Option<String>,
    approved_endpoint: Option<String>,
    queue: Vec<Pending>,
}

impl Settings {
    fn add(&mut self, dump: Dump) {
        if !self.queue.iter().any(|report| report.dump == dump) {
            self.queue.push(Pending {
                dump,
                approved: self.consent == Consent::Always,
            });
        }
    }

    fn choose(&mut self, consent: Consent) {
        self.consent = consent;
        self.approved_endpoint = if consent == Consent::Always {
            self.endpoint().map(|url| url.to_string())
        } else {
            None
        };
        for report in &mut self.queue {
            report.approved = consent == Consent::Always;
        }
    }

    fn check_endpoint_consent(&mut self) {
        let destination = self.endpoint().map(|url| url.to_string());
        if self.consent != Consent::Never && self.approved_endpoint != destination {
            self.choose(Consent::Ask);
        }
    }

    fn endpoint(&self) -> Option<url::Url> {
        self.endpoint
            .as_deref()
            .or(option_env!("SID_CRASH_URL"))
            .and_then(upload::endpoint)
    }
}

pub(super) struct CrashStore {
    root: PathBuf,
    buckets: Vec<PathBuf>,
    settings: Settings,
    regular_only: bool,
    asked: bool,
    prompting: bool,
    active: Option<Dump>,
    retry_at: Instant,
    failures: u32,
    problem: Option<&'static str>,
}

impl Global for CrashStore {}

impl CrashStore {
    // Capture from a previous launch only. A process with private browsing can have that
    // content in the browser's or GPU's memory even after every private window closes.
    pub(super) fn begin(root: &Path) -> Self {
        let settings_file = root.join("crash-reports.json");
        let mut settings: Settings = fs::read(&settings_file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        settings.check_endpoint_consent();
        let marker = root.join("crash-regular-launch");
        let previous = fs::read_to_string(&marker)
            .ok()
            .and_then(|text| text.parse::<u64>().ok());
        // A crashpad database is separate from profiles. With a custom Windows data
        // directory, its fixed AppName database may be shared by another Sid process.
        let regular_only =
            !cfg!(target_os = "windows") || std::env::var_os("SID_DATA_DIR").is_none();
        let buckets = if regular_only {
            buckets(root)
        } else {
            Vec::new()
        };
        let discovered = dumps::discover(&buckets);
        let timestamp = now();
        settings
            .queue
            .retain(|entry| discovered.contains(&entry.dump));
        for dump in discovered {
            let eligible =
                previous.is_some_and(|start| dump.time > start && dump.time <= timestamp);
            if timestamp.saturating_sub(dump.time) > RETAIN_MILLIS
                || (eligible && settings.consent == Consent::Never)
            {
                let _ = dump.delete(&buckets);
                settings.queue.retain(|entry| entry.dump != dump);
            } else if eligible {
                settings.add(dump);
            }
        }
        settings
            .queue
            .sort_unstable_by_key(|entry| std::cmp::Reverse(entry.dump.time));
        for overflow in settings
            .queue
            .drain(MAX_REPORTS.min(settings.queue.len())..)
        {
            let _ = overflow.dump.delete(&buckets);
        }
        let persisted = keep(&settings_file, &settings).is_ok();
        let _ = fs::remove_file(&marker);
        let regular_only = regular_only && fs::write(marker, timestamp.to_string()).is_ok();
        if !persisted {
            // An Always choice that could not be read or saved cannot approve current uploads.
            settings.choose(Consent::Ask);
        }
        Self {
            root: root.into(),
            buckets,
            settings,
            regular_only,
            asked: false,
            prompting: false,
            active: None,
            retry_at: Instant::now(),
            failures: 0,
            problem: None,
        }
    }

    fn replace(&mut self, settings: Settings) -> Result<(), &'static str> {
        keep(&self.root.join("crash-reports.json"), &settings)
            .map_err(|_| "Could not save crash report settings.")?;
        self.settings = settings;
        Ok(())
    }

    fn apply(&mut self, action: Action) -> Result<(), &'static str> {
        let mut next = self.settings.clone();
        let mut delete = Vec::new();
        match action {
            Action::Send => {
                let endpoint = next.endpoint();
                if next.consent == Consent::Never || endpoint.is_none() {
                    return Err("Set up a crash report server and allow reporting first.");
                }
                next.approved_endpoint = endpoint.map(|url| url.to_string());
                for report in &mut next.queue {
                    report.approved = true;
                }
            }
            Action::Consent(consent) => {
                if consent == Consent::Always && next.endpoint().is_none() {
                    return Err("Set up a crash report server and allow reporting first.");
                }
                next.choose(consent);
                if consent == Consent::Never {
                    delete.extend(next.queue.drain(..).map(|entry| entry.dump));
                }
            }
            Action::Discard => delete.extend(next.queue.drain(..).map(|entry| entry.dump)),
            Action::Delete(id) => next.queue.retain(|entry| {
                if entry.dump.id() == id {
                    delete.push(entry.dump.clone());
                    false
                } else {
                    true
                }
            }),
            Action::Configure { address, key } => {
                let address = if address.trim().is_empty() {
                    None
                } else {
                    Some(
                        upload::endpoint(&address)
                            .ok_or("Enter an HTTPS crash report server address.")?
                            .to_string(),
                    )
                };
                if !key.is_empty() {
                    if !upload::valid_key(&key) {
                        return Err("Enter a valid crash report ingest key.");
                    }
                    crate::private_data::set_crash_key(&self.root, &key)
                        .map_err(|_| "Could not store the crash report key securely.")?;
                }
                next.endpoint = address;
                if next.consent != Consent::Never {
                    next.choose(Consent::Ask);
                }
            }
        }
        if next.consent == Consent::Never {
            // A request already running may finish. Disabling immediately revokes every
            // queued approval, and the running request's local copy is removed on completion.
            delete.retain(|dump| self.active.as_ref() != Some(dump));
        } else if delete.iter().any(|dump| self.active.as_ref() == Some(dump)) {
            return Err("Wait for the current crash report upload to finish.");
        }
        self.replace(next)?;
        for dump in delete {
            dump.delete(&self.buckets)
                .map_err(|_| "Could not delete the local crash report.")?;
        }
        self.retry_at = Instant::now();
        self.failures = 0;
        self.problem = None;
        Ok(())
    }
}

pub(super) fn start(store: CrashStore, cx: &mut App) {
    cx.set_global(store);
    cx.spawn(async move |cx| {
        Timer::after(Duration::from_secs(2)).await;
        while cx.update(tick).is_ok() {
            Timer::after(POLL).await;
        }
    })
    .detach();
}

pub(super) fn mark_private(cx: &mut App) {
    let Some(store) = cx.try_global::<CrashStore>() else {
        return;
    };
    if !store.regular_only {
        return;
    }
    let marker = store.root.join("crash-regular-launch");
    if fs::remove_file(&marker).is_err() {
        let _ = fs::write(marker, b"private");
    }
    cx.global_mut::<CrashStore>().regular_only = false;
}

pub(crate) fn view(cx: &App) -> View {
    let Some(store) = cx.try_global::<CrashStore>() else {
        return View::default();
    };
    View {
        consent: store.settings.consent,
        endpoint: store
            .settings
            .endpoint()
            .map_or_else(String::new, |url| url.to_string()),
        pending: store
            .settings
            .queue
            .iter()
            .map(|entry| Report {
                id: entry.dump.id(),
                size: entry.dump.size,
                time: entry.dump.time / 1000,
            })
            .collect(),
        sending: store.active.is_some(),
        problem: store.problem,
    }
}

pub(crate) fn operate(action: Action, cx: &mut App) -> Result<(), &'static str> {
    cx.global_mut::<CrashStore>().apply(action)?;
    cx.defer(tick);
    Ok(())
}

pub(crate) const fn contents() -> &'static str {
    CONTENTS
}

fn tick(cx: &mut App) {
    let front = cx.active_window();
    let Some(window) = cx.windows().into_iter().find_map(|window| {
        (Some(window) == front)
            .then(|| window.downcast::<BrowserWindow>())
            .flatten()
            .filter(|window| {
                window
                    .read(cx)
                    .is_ok_and(|browser| !browser.kind.is_private())
            })
    }) else {
        return;
    };
    let store = cx.global_mut::<CrashStore>();
    let Some(url) = store.settings.endpoint() else {
        return;
    };
    if store.prompting || store.active.is_some() {
        return;
    }
    if store.settings.consent == Consent::Ask
        && !store.asked
        && store.settings.queue.iter().any(|entry| !entry.approved)
    {
        store.prompting = true;
        store.asked = true;
        let opened = window.update(cx, |browser, window, cx| {
            browser.offer_crash_report(window, cx)
        });
        if opened.is_err() {
            cx.global_mut::<CrashStore>().prompting = false;
        }
        return;
    }
    if store.settings.consent == Consent::Never || Instant::now() < store.retry_at {
        return;
    }
    let Some(report) = store.settings.queue.iter().find(|entry| entry.approved) else {
        return;
    };
    let dump = report.dump.clone();
    store.active = Some(dump.clone());
    let (root, buckets) = (store.root.clone(), store.buckets.clone());
    let sent = cx.background_spawn(async move {
        let key = crate::private_data::crash_key(&root)
            .ok()
            .flatten()
            .or_else(|| option_env!("SID_CRASH_KEY").map(|key| Zeroizing::new(key.to_owned())))
            .filter(|key| upload::valid_key(key))
            .ok_or(Failure::Key)?;
        let bytes = Zeroizing::new(dump.read(&buckets).map_err(|_| Failure::Read)?);
        upload::send(&url, &key, &bytes).map_err(Failure::Upload)
    });
    publish(cx);
    cx.spawn(async move |cx| {
        let result = sent.await;
        let _ = cx.update(|cx| finish(result, cx));
    })
    .detach();
}

enum Failure {
    Key,
    Read,
    Upload(upload::Error),
}

fn finish(result: Result<(), Failure>, cx: &mut App) {
    let store = cx.global_mut::<CrashStore>();
    let Some(dump) = store.active.take() else {
        return;
    };
    if store.settings.consent == Consent::Never {
        if dump.delete(&store.buckets).is_err() {
            store.problem = Some("Could not delete the local crash report.");
        }
        publish(cx);
        return;
    }
    store.problem = match result {
        Ok(()) => {
            let mut next = store.settings.clone();
            next.queue.retain(|entry| entry.dump != dump);
            let removed = dump.delete(&store.buckets);
            if store.replace(next).is_err() || removed.is_err() {
                // Avoid submitting this copy again in this process if the disk is unwritable.
                store.settings.queue.retain(|entry| entry.dump != dump);
                Some("The crash report was sent, but Sid could not remove the local copy.")
            } else {
                store.failures = 0;
                store.retry_at = Instant::now();
                None
            }
        }
        Err(Failure::Upload(upload::Error::Retry(delay))) => {
            store.failures = store.failures.saturating_add(1);
            store.retry_at = Instant::now() + delay.max(retry_delay(store.failures));
            Some("Could not send the crash report. Sid will try again later.")
        }
        Err(error) => {
            let mut next = store.settings.clone();
            if let Some(pending) = next.queue.iter_mut().find(|entry| entry.dump == dump) {
                pending.approved = false;
            }
            if store.replace(next).is_err() {
                store.retry_at = Instant::now() + Duration::from_secs(3600);
            }
            Some(match error {
                Failure::Key => "Set a crash report ingest key in Settings.",
                Failure::Read => "Sid could not read the local crash report.",
                Failure::Upload(_) => "The crash report server did not accept the report.",
            })
        }
    };
    publish(cx);
}

pub(crate) fn prompted(action: Option<Action>, cx: &mut App) -> Result<(), &'static str> {
    cx.global_mut::<CrashStore>().prompting = false;
    if let Some(action) = action {
        operate(action, cx)?;
    }
    publish(cx);
    Ok(())
}

fn publish(cx: &mut App) {
    for window in cx
        .windows()
        .into_iter()
        .filter_map(|window| window.downcast::<BrowserWindow>())
    {
        let _ = window.update(cx, |browser, _, cx| browser.publish_crash_reports(cx));
    }
}

fn buckets(root: &Path) -> Vec<PathBuf> {
    let chromium = root.join("chromium");
    let mut roots = vec![chromium.join("Crash Reports"), chromium.join("Crashpad")];
    if cfg!(target_os = "windows")
        && let Some(folder) = std::env::var_os("LOCALAPPDATA")
    {
        let data = PathBuf::from(folder).join("Sid").join("User Data");
        roots.extend([data.join("Crash Reports"), data.join("Crashpad")]);
    }
    // Crashpad queues reports in pending. Breakpad on Linux writes to the dump directory itself.
    roots
        .into_iter()
        .flat_map(|root| [root.join("pending"), root])
        .collect()
}

fn keep(path: &Path, settings: &Settings) -> io::Result<()> {
    use io::Write as _;

    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(file.as_file_mut(), settings)?;
    file.flush()?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| u64::try_from(duration.as_millis()).ok())
        .unwrap_or_default()
}

fn retry_delay(failures: u32) -> Duration {
    Duration::from_secs((30 * 2_u64.pow(failures.saturating_sub(1).min(10))).min(86_400))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consent_defaults_to_ask_and_disabling_revokes_approval() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = CrashStore::begin(folder.path());
        let path = folder.path().join("chromium/Crash Reports/pending");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("first.dmp"), [0; 64]).unwrap();
        store
            .settings
            .add(dumps::discover(&store.buckets).remove(0));
        assert_eq!(store.settings.consent, Consent::Ask);
        assert!(!store.settings.queue[0].approved);
        store.settings.endpoint = Some("https://crash.example.com/submit".into());
        store.apply(Action::Send).unwrap();
        assert!(store.settings.queue[0].approved);
        store.apply(Action::Consent(Consent::Never)).unwrap();
        assert!(!path.join("first.dmp").exists());
        assert!(store.settings.queue.is_empty());
        assert!(store.apply(Action::Send).is_err());
    }

    #[test]
    fn a_private_or_unknown_launch_cannot_contribute_dumps() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("chromium/Crash Reports/pending");
        fs::create_dir_all(&path).unwrap();
        let marker = folder.path().join("crash-regular-launch");
        fs::write(path.join("old.dmp"), [0; 64]).unwrap();
        let first = CrashStore::begin(folder.path());
        assert!(first.settings.queue.is_empty());
        fs::write(marker, b"private").unwrap();
        fs::write(path.join("private.dmp"), [0; 64]).unwrap();
        let second = CrashStore::begin(folder.path());
        assert!(second.settings.queue.is_empty());
    }

    #[test]
    fn a_known_regular_launch_queues_dumps_with_approval_bound_to_the_endpoint() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("crash-regular-launch"), b"1").unwrap();
        let path = folder.path().join("chromium/Crash Reports/pending");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("eligible.dmp"), [0; 64]).unwrap();
        let mut store = CrashStore::begin(folder.path());
        assert_eq!(store.settings.queue.len(), 1);
        assert!(!store.settings.queue[0].approved);
        store.settings.endpoint = Some("https://example.test/submit".into());
        store.apply(Action::Consent(Consent::Always)).unwrap();
        assert!(store.settings.queue[0].approved);
        store.settings.endpoint = Some("https://different.test/submit".into());
        store.settings.check_endpoint_consent();
        assert_eq!(store.settings.consent, Consent::Ask);
        assert!(!store.settings.queue[0].approved);
    }

    #[test]
    fn retries_have_exponential_backoff_with_a_cap() {
        assert_eq!(retry_delay(1), Duration::from_secs(30));
        assert_eq!(retry_delay(3), Duration::from_secs(120));
        assert!(retry_delay(u32::MAX) <= Duration::from_secs(86_400));
    }
}
