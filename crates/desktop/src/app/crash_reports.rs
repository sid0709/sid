//! Crash capture is local. One app-wide queue holds only dumps from known regular launches.
mod dumps;
mod run;
mod store;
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

use run::{publish, tick};
pub(super) use store::CrashStore;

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

pub(crate) fn prompted(action: Option<Action>, cx: &mut App) -> Result<(), &'static str> {
    cx.global_mut::<CrashStore>().prompting = false;
    if let Some(action) = action {
        operate(action, cx)?;
    }
    publish(cx);
    Ok(())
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
mod tests;
