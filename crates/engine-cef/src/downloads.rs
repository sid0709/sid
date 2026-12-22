mod completion;
mod controls;

pub use controls::{DownloadAction, DownloadQuestion};

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use browser_core::{DownloadPreferences, DownloadWarning};
use cef::*;

#[derive(Clone, PartialEq, Eq)]
pub struct Download {
    pub id: u32,
    pub name: String,
    pub path: String,
    /// Where it came from, to fetch it again.
    pub url: String,
    pub state: DownloadState,
    /// Paused by the person; it goes on when resumed.
    pub paused: bool,
    /// Held until the person keeps or discards it, and why.
    pub warning: Option<DownloadWarning>,
    /// Bytes received so far, and in all (-1 or 0 while the size is not known).
    pub received: i64,
    pub total: i64,
    /// Bytes a second now, while it is under way.
    pub speed: i64,
    /// The page it is of, by its browser's id; none while that is not known.
    browser: i32,
    started_at: Option<u64>,
    finished_at: Option<u64>,
}

impl Download {
    /// A download with only what a list of them needs to draw it: for the pages that draw one.
    pub fn new(id: u32, name: &str, path: &str, url: &str, state: DownloadState) -> Self {
        Self {
            id,
            name: name.to_owned(),
            path: path.to_owned(),
            url: url.to_owned(),
            state,
            paused: false,
            warning: None,
            received: 0,
            total: 0,
            speed: 0,
            browser: 0,
            started_at: None,
            finished_at: None,
        }
    }

    /// When it ended (finished, canceled or stopped), in seconds since 1970.
    pub fn finished_at(&self) -> Option<u64> {
        self.finished_at
    }

    /// When it started, in seconds since 1970.
    pub fn started_at(&self) -> Option<u64> {
        self.started_at
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DownloadState {
    Pending,
    Receiving(i32),
    Complete,
    Canceled,
    Interrupted,
}

/// How the downloads under way are doing, for one progress bar on a taskbar button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DownloadProgress {
    /// Downloads receiving data, the paused ones included.
    pub active: u32,
    /// Of those, the ones the person paused.
    pub paused: u32,
    /// Of those, the ones that do not know their size yet.
    pub unknown: u32,
    /// The sum of the percentages (0 to 100 each) of the ones that know theirs.
    pub percent_sum: u32,
}

#[derive(Clone, Default)]
pub(crate) struct Downloads(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    entries: BTreeMap<u32, Download>,
    targets: BTreeMap<u32, PathBuf>,
    preferences: DownloadPreferences,
    completed: completion::Completions,
    /// The addresses about to be downloaded that do not go by the person's preference: whether each is asked where to go.
    prompt_urls: BTreeMap<String, (std::time::Instant, bool)>,
    /// The handles of the downloads under way, to pause, resume or cancel them.
    controls: BTreeMap<u32, DownloadItemCallback>,
    /// The downloads held for an answer.
    held: BTreeMap<u32, controls::Held>,
    /// The pages (browser ids) that started a download since their window last asked, for the
    /// window to show its downloads as Chrome opens its bubble.
    started: Vec<i32>,
}

impl State {
    /// Whether the download of `address` asks where to go: as was said for it (`prompt_for`), or by the person's preference.
    fn asks(&mut self, address: &str) -> bool {
        self.prompt_urls
            .remove(address)
            .filter(|(since, _)| since.elapsed().as_secs() < 30)
            .map_or(self.preferences.prompt, |(_, asks)| asks)
    }
}

impl Downloads {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub(crate) fn set_preferences(&self, preferences: &DownloadPreferences) {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .preferences = preferences.clone();
    }

    pub(crate) fn clear_history(&self, since: Option<u64>) {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        state.entries.retain(|_, entry| {
            matches!(
                entry.state,
                DownloadState::Pending | DownloadState::Receiving(_)
            ) || since.is_some_and(|cutoff| entry.started_at.is_none_or(|time| time < cutoff))
        });
    }

    /// Whether a page that `owns` says is the window's started a download since it last asked.
    pub(crate) fn take_started(&self, owns: impl Fn(i32) -> bool) -> bool {
        let mut state = self.lock();
        let before = state.started.len();
        state.started.retain(|browser| !owns(*browser));
        state.started.len() != before
    }

    pub(crate) fn take_completed(&self, owns: impl Fn(i32) -> bool) -> (bool, Vec<PathBuf>) {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .completed
            .take(owns)
    }

    /// The download of `address` that is about to begin asks where to go, or goes to the downloads folder with no question,
    /// whatever the person's preference says.
    pub(crate) fn prompt_for(&self, address: &str, asks: bool) {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        state
            .prompt_urls
            .retain(|_, (since, _)| since.elapsed().as_secs() < 30);
        state
            .prompt_urls
            .insert(address.into(), (std::time::Instant::now(), asks));
    }

    pub(crate) fn clear_prompt(&self, address: &str) {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .prompt_urls
            .remove(address);
    }

    fn destination(&self, id: u32, name: &str, address: &str) -> (Option<CefString>, bool) {
        let mut state = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let Some(directory) = state
            .preferences
            .directory
            .clone()
            .or_else(dirs::download_dir)
        else {
            return (None, true);
        };
        let leaf = name
            .rsplit(['/', '\\'])
            .next()
            .filter(|name| !name.is_empty() && !matches!(*name, "." | "..") && !name.contains(':'))
            .unwrap_or("download");
        let mut target = directory.join(leaf);
        let prompt = state.asks(address) || !directory.is_dir();
        if !prompt {
            let base = Path::new(leaf);
            let stem = base
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or(leaf);
            let extension = base
                .extension()
                .and_then(|ext| ext.to_str())
                .map_or_else(String::new, |ext| format!(".{ext}"));
            for suffix in 1..=1000 {
                if !target.exists() && !state.targets.values().any(|path| path == &target) {
                    let path = target.to_str().map(CefString::from);
                    state.targets.insert(id, target);
                    return (path, false);
                }
                target = directory.join(format!("{stem} ({suffix}){extension}"));
            }
            return (None, true);
        }
        (target.to_str().map(CefString::from), true)
    }

    /// The downloads receiving data now, added up.
    pub(crate) fn progress(&self) -> DownloadProgress {
        let state = self.lock();
        let mut total = DownloadProgress::default();
        for entry in state.entries.values() {
            let DownloadState::Receiving(percent) = entry.state else {
                continue;
            };
            total.active += 1;
            total.paused += u32::from(entry.paused);
            match u32::try_from(percent) {
                Ok(percent) => total.percent_sum += percent.min(100),
                Err(_) => total.unknown += 1,
            }
        }
        total
    }

    pub(crate) fn toolbar_visible(&self) -> bool {
        let cutoff = unix_seconds().unwrap_or(0).saturating_sub(24 * 60 * 60);
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .entries
            .values()
            .any(|entry| {
                matches!(
                    entry.state,
                    DownloadState::Pending | DownloadState::Receiving(_)
                ) || entry.finished_at.is_some_and(|time| time >= cutoff)
            })
    }

    pub(crate) fn snapshot(&self) -> Vec<Download> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .entries
            .values()
            .rev()
            .take(200)
            .cloned()
            .collect()
    }

    /// The downloads of the pages that `owns` names, the oldest first.
    pub(crate) fn of(&self, owns: impl Fn(i32) -> bool) -> Vec<Download> {
        let state = self.lock();
        let of_theirs = state.entries.values().filter(|entry| entry.browser != 0 && owns(entry.browser));
        of_theirs.cloned().collect()
    }

    fn update(&self, browser: i32, item: &DownloadItem, suggested: Option<&CefString>) {
        if item.is_valid() == 0 {
            return;
        }
        let state = if item.is_complete() != 0 {
            DownloadState::Complete
        } else if item.is_canceled() != 0 {
            DownloadState::Canceled
        } else if item.is_interrupted() != 0 {
            DownloadState::Interrupted
        } else if item.is_in_progress() != 0 {
            DownloadState::Receiving(item.percent_complete())
        } else {
            DownloadState::Pending
        };
        let path = CefString::from(&item.full_path()).to_string();
        let url = CefString::from(&item.original_url()).to_string();
        let mut records = self.0.lock().unwrap_or_else(|error| error.into_inner());
        if !records.entries.contains_key(&item.id()) && browser != 0 {
            records.started.push(browser);
            if records.started.len() > 64 {
                records.started.remove(0);
            }
        }
        let entry = records
            .entries
            .entry(item.id())
            .or_insert_with(|| Download {
                id: item.id(),
                name: String::new(),
                path: String::new(),
                url: String::new(),
                state: DownloadState::Pending,
                paused: false,
                warning: None,
                received: 0,
                total: 0,
                speed: 0,
                browser,
                started_at: unix_seconds(),
                finished_at: None,
            });
        if entry.browser == 0 {
            entry.browser = browser;
        }
        entry.received = item.received_bytes();
        entry.total = item.total_bytes();
        entry.speed = if state == DownloadState::Complete {
            0
        } else {
            item.current_speed()
        };
        if !url.is_empty() {
            entry.url = url;
        }
        entry.paused = item.is_paused() != 0;
        let name = suggested.map(ToString::to_string).or_else(|| {
            let name = CefString::from(&item.suggested_file_name()).to_string();
            (!name.is_empty()).then_some(name)
        });
        if let Some(name) = name {
            entry.name = name;
        }
        if !path.is_empty() {
            entry.path = path;
        }
        let completed = (state == DownloadState::Complete
            && entry.state != DownloadState::Complete)
            .then(|| PathBuf::from(&entry.path));
        if entry.state != state
            && matches!(
                state,
                DownloadState::Complete | DownloadState::Canceled | DownloadState::Interrupted
            )
        {
            entry.finished_at = unix_seconds();
        }
        entry.state = state;
        if matches!(
            state,
            DownloadState::Complete | DownloadState::Canceled | DownloadState::Interrupted
        ) {
            records.targets.remove(&item.id());
            records.controls.remove(&item.id());
            records.held.remove(&item.id());
            if let Some(entry) = records.entries.get_mut(&item.id()) {
                entry.warning = None;
                entry.paused = false;
            }
        }
        if let Some(path) = completed {
            let settings = records.preferences.clone();
            records.completed.push(browser, path, &settings);
        }
        while records.entries.len() > 200 {
            records.entries.pop_first();
        }
    }
}

/// Whether `address` is where the Web Store has Chromium fetch an extension it installs (Chrome's
/// update service, `extension_urls::GetWebstoreUpdateUrl`).
fn is_store_install(address: &str) -> bool {
    url::Url::parse(address).is_ok_and(|url| {
        url.scheme() == "https"
            && matches!(
                url.host_str(),
                Some("clients2.google.com" | "update.googleapis.com")
            )
            && url.path() == "/service/update2/crx"
    })
}

fn unix_seconds() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|elapsed| elapsed.as_secs())
}

pub(crate) fn handler(downloads: Downloads) -> DownloadHandler {
    Handler::new(downloads)
}

wrap_download_handler! {
    struct Handler { downloads: Downloads }
    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _method: Option<&CefString>,
        ) -> i32 {
            1
        }

        fn on_before_download(
            &self,
            browser: Option<&mut Browser>,
            item: Option<&mut DownloadItem>,
            name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> i32 {
            if let (Some(item), Some(callback)) = (item, callback) {
                let browser = browser.map_or(0, |browser| browser.identifier());
                self.downloads.update(browser, item, name);
                // An extension the Web Store installs: Chromium fetches its file into its own
                // folder and installs it from there, so the place is left to it (unanswered, CEF
                // lets Chrome decide), and Sid only shows the download, as Chrome's bubble does.
                // Answered with Sid's own folder, the file went to Downloads, or to a save dialog
                // when Sid asks where to save.
                if is_store_install(&CefString::from(&item.original_url()).to_string()) {
                    let _ = callback;
                    return 0;
                }
                let name = name
                    .map(ToString::to_string)
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| CefString::from(&item.suggested_file_name()).to_string());
                let address = CefString::from(&item.original_url()).to_string();
                let (path, prompt) = self.downloads.destination(item.id(), &name, &address);
                let url = CefString::from(&item.url()).to_string();
                // Programs and plain-HTTP files wait for the person to keep them.
                match browser_core::download_warning(&name, &url) {
                    Some(warning) => self.downloads.hold(
                        browser,
                        item.id(),
                        warning,
                        callback.clone(),
                        path.map(|path| path.to_string()),
                        prompt,
                    ),
                    None => callback.cont(path.as_ref(), i32::from(prompt)),
                }
            }
            1
        }

        fn on_download_updated(
            &self,
            browser: Option<&mut Browser>,
            item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            if let Some(item) = item {
                if let Some(callback) = callback
                    && item.is_in_progress() != 0
                {
                    self.downloads.keep_control(item.id(), callback);
                }
                self.downloads.update(browser.map_or(0, |browser| browser.identifier()), item, None);
            }
        }
    }
}

#[cfg(test)]
mod tests;
