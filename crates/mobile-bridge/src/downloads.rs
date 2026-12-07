//! The list of downloads: what was asked for, where it came from, and how it went. The
//! platform does the transfer (WKDownload on iOS, DownloadManager on Android) and tells this
//! list; the files are in a folder only the platform knows, so a record keeps just the file's
//! name, and a platform finds it again under that name.

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use browser_core::{DownloadWarning, download_warning as core_warning};
use serde::{Deserialize, Serialize};

use crate::files;

/// How many records the list keeps.
const KEPT: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum MobileDownloadState {
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MobileDownload {
    pub id: String,
    /// The file's name in the downloads folder.
    pub file_name: String,
    /// Where it came from.
    pub address: String,
    pub state: MobileDownloadState,
    /// Bytes received so far.
    pub bytes: u64,
    /// Bytes in all, when the server said.
    pub total: Option<u64>,
    /// Seconds since the Unix epoch.
    pub started_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileDownloadWarning {
    /// A program, installer, script or disk image.
    Dangerous,
    /// Fetched over plain HTTP from another computer.
    Insecure,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    items: Vec<MobileDownload>,
    counter: u64,
}

#[derive(uniffi::Object)]
pub struct MobileDownloads {
    path: PathBuf,
    saved: Mutex<Saved>,
}

impl MobileDownloads {
    fn saved(&self) -> MutexGuard<'_, Saved> {
        self.saved.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn keep(&self, saved: &Saved) {
        if let Err(error) = files::save_json(&self.path, saved) {
            eprintln!("Sid: could not save the downloads: {error}");
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[uniffi::export]
impl MobileDownloads {
    /// Reads the list from `path`. A download that was running when the app ended did not finish.
    #[uniffi::constructor]
    pub fn new(path: String) -> Self {
        let path = PathBuf::from(path);
        let mut saved: Saved = files::load_json(&path);
        for item in &mut saved.items {
            if item.state == MobileDownloadState::Running {
                item.state = MobileDownloadState::Failed;
            }
        }
        Self {
            path,
            saved: Mutex::new(saved),
        }
    }

    /// The downloads, newest first.
    pub fn list(&self) -> Vec<MobileDownload> {
        self.saved().items.clone()
    }

    pub fn find(&self, id: String) -> Option<MobileDownload> {
        self.saved()
            .items
            .iter()
            .find(|item| item.id == id)
            .cloned()
    }

    /// Adds a download that has started, and returns its id.
    pub fn start(&self, file_name: String, address: String) -> String {
        let mut saved = self.saved();
        saved.counter += 1;
        let started_at = now();
        let id = format!("{started_at:x}-{:x}", saved.counter);
        saved.items.insert(
            0,
            MobileDownload {
                id: id.clone(),
                file_name,
                address,
                state: MobileDownloadState::Running,
                bytes: 0,
                total: None,
                started_at,
            },
        );
        saved.items.truncate(KEPT);
        self.keep(&saved);
        id
    }

    /// Notes how far a running download is. The list is not saved for this: a download that
    /// the app's end interrupts is failed when the list is read again.
    pub fn progress(&self, id: String, bytes: u64, total: Option<u64>) {
        if let Some(item) = self.saved().items.iter_mut().find(|item| item.id == id) {
            item.bytes = bytes;
            item.total = total.filter(|total| *total > 0).or(item.total);
        }
    }

    /// Says how a download ended. A finished one has all its bytes.
    pub fn finish(&self, id: String, state: MobileDownloadState) {
        let mut saved = self.saved();
        if let Some(item) = saved.items.iter_mut().find(|item| item.id == id) {
            item.state = state;
            if state == MobileDownloadState::Done {
                item.total = item.total.or(Some(item.bytes)).filter(|total| *total > 0);
                if let Some(total) = item.total {
                    item.bytes = total.max(item.bytes);
                }
            }
        }
        self.keep(&saved);
    }

    /// Removes a download from the list. The platform deletes the file itself.
    pub fn remove(&self, id: String) -> bool {
        let mut saved = self.saved();
        let before = saved.items.len();
        saved.items.retain(|item| item.id != id);
        let removed = saved.items.len() != before;
        if removed {
            self.keep(&saved);
        }
        removed
    }

    /// Removes the downloads that are no longer running from the list.
    pub fn clear_finished(&self) {
        let mut saved = self.saved();
        saved
            .items
            .retain(|item| item.state == MobileDownloadState::Running);
        self.keep(&saved);
    }
}

/// A name for a downloaded file that is safe to create: only the last part of what the server
/// suggested, with nothing that a file system refuses, and one that the folder does not have
/// yet (`name (1).ext`, `name (2).ext`). `taken` holds the names the folder has.
#[uniffi::export]
pub fn unique_file_name(suggested: String, taken: Vec<String>) -> String {
    let base: String = suggested
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .map(|character| {
            if character.is_control() || ":*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let base = base.trim().trim_start_matches('.').trim();
    let base: String = base.chars().take(120).collect();
    let base = if base.is_empty() {
        "download".to_owned()
    } else {
        base
    };
    let taken = |name: &str| taken.iter().any(|other| other.eq_ignore_ascii_case(name));
    if !taken(&base) {
        return base;
    }
    let (stem, extension) = match base.rfind('.') {
        Some(dot) if dot > 0 => (&base[..dot], &base[dot..]),
        _ => (base.as_str(), ""),
    };
    (1..)
        .map(|number| format!("{stem} ({number}){extension}"))
        .find(|name| !taken(name))
        .unwrap_or(base)
}

/// Whether a download is asked about before it is kept, the same rule as on desktop.
#[uniffi::export]
pub fn download_warning(file_name: String, address: String) -> Option<MobileDownloadWarning> {
    core_warning(&file_name, &address).map(|warning| match warning {
        DownloadWarning::Dangerous => MobileDownloadWarning::Dangerous,
        DownloadWarning::Insecure => MobileDownloadWarning::Insecure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn downloads_in(folder: &std::path::Path) -> MobileDownloads {
        MobileDownloads::new(folder.join("downloads.json").to_string_lossy().into_owned())
    }

    #[test]
    fn a_download_is_listed_newest_first_and_remembers_how_it_ended() {
        let folder = tempfile::tempdir().unwrap();
        let downloads = downloads_in(folder.path());
        let first = downloads.start("a.pdf".into(), "https://a.example/a.pdf".into());
        let second = downloads.start("b.zip".into(), "https://b.example/b.zip".into());
        assert_ne!(first, second);
        assert_eq!(downloads.list()[0].file_name, "b.zip");

        downloads.progress(first.clone(), 500, Some(1000));
        let item = downloads.find(first.clone()).unwrap();
        assert_eq!(
            (item.bytes, item.total, item.state),
            (500, Some(1000), MobileDownloadState::Running)
        );
        downloads.finish(first.clone(), MobileDownloadState::Done);
        let item = downloads.find(first.clone()).unwrap();
        assert_eq!((item.bytes, item.total), (1000, Some(1000)));

        // The second one was running when the app ended.
        let reopened = downloads_in(folder.path());
        assert_eq!(
            reopened.find(second.clone()).unwrap().state,
            MobileDownloadState::Failed
        );
        assert_eq!(
            reopened.find(first.clone()).unwrap().state,
            MobileDownloadState::Done
        );

        assert!(reopened.remove(second));
        assert!(!reopened.remove("nothing".into()));
        reopened.clear_finished();
        assert!(downloads_in(folder.path()).list().is_empty());
    }

    #[test]
    fn a_download_with_an_unknown_size_takes_the_size_it_got() {
        let folder = tempfile::tempdir().unwrap();
        let downloads = downloads_in(folder.path());
        let id = downloads.start("x.bin".into(), "https://x.example/x".into());
        downloads.progress(id.clone(), 300, None);
        downloads.progress(id.clone(), 700, Some(0));
        downloads.finish(id.clone(), MobileDownloadState::Done);
        let item = downloads.find(id).unwrap();
        assert_eq!((item.bytes, item.total), (700, Some(700)));
    }

    #[test]
    fn file_names_are_safe_and_do_not_replace_a_file_that_is_there() {
        let none = Vec::new;
        assert_eq!(unique_file_name("report.pdf".into(), none()), "report.pdf");
        assert_eq!(
            unique_file_name("../../etc/passwd".into(), none()),
            "passwd"
        );
        assert_eq!(unique_file_name("a\\b\\c.txt".into(), none()), "c.txt");
        assert_eq!(
            unique_file_name("we:ird*na?me.txt".into(), none()),
            "we_ird_na_me.txt"
        );
        assert_eq!(unique_file_name("..hidden".into(), none()), "hidden");
        assert_eq!(unique_file_name("   ".into(), none()), "download");
        assert_eq!(unique_file_name("/".into(), none()), "download");
        assert_eq!(unique_file_name("보고서.pdf".into(), none()), "보고서.pdf");
        let taken = vec![
            "report.pdf".to_owned(),
            "REPORT (1).pdf".to_owned(),
            "notes".to_owned(),
        ];
        assert_eq!(
            unique_file_name("report.pdf".into(), taken.clone()),
            "report (2).pdf"
        );
        assert_eq!(unique_file_name("notes".into(), taken.clone()), "notes (1)");
        assert_eq!(unique_file_name("fresh.txt".into(), taken), "fresh.txt");
        assert_eq!(unique_file_name("x".repeat(500), none()).len(), 120);
    }

    #[test]
    fn dangerous_and_insecure_downloads_are_asked_about() {
        assert_eq!(
            download_warning("setup.apk".into(), "https://a.example/setup.apk".into()),
            Some(MobileDownloadWarning::Dangerous)
        );
        assert_eq!(
            download_warning("a.pdf".into(), "http://a.example/a.pdf".into()),
            Some(MobileDownloadWarning::Insecure)
        );
        assert_eq!(
            download_warning("a.pdf".into(), "https://a.example/a.pdf".into()),
            None
        );
    }
}
