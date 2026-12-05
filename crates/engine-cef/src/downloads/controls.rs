//! What the person does with a download: keep or discard one held for an answer, and pause,
//! resume or cancel one under way. CEF's callbacks are called with the lock released, since they
//! report back through `on_download_updated` at once.

use browser_core::DownloadWarning;
use cef::{
    BeforeDownloadCallback, CefString, DownloadItemCallback, ImplBeforeDownloadCallback as _,
    ImplDownloadItemCallback as _,
};

use super::Downloads;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadAction {
    Pause,
    Resume,
    Cancel,
}

/// A download held until the person keeps or discards it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadQuestion {
    pub id: u32,
    pub name: String,
    pub warning: DownloadWarning,
}

/// A download held for an answer: where it would go and how to let it go on.
pub(super) struct Held {
    callback: BeforeDownloadCallback,
    path: Option<String>,
    prompt: bool,
    /// The page that started it, whose window asks.
    browser: i32,
    asked: bool,
}

impl Downloads {
    /// Holds a download that is asked about before it is kept.
    pub(super) fn hold(
        &self,
        browser: i32,
        id: u32,
        warning: DownloadWarning,
        callback: BeforeDownloadCallback,
        path: Option<String>,
        prompt: bool,
    ) {
        let mut state = self.lock();
        if let Some(entry) = state.entries.get_mut(&id) {
            entry.warning = Some(warning);
        }
        state.held.insert(
            id,
            Held {
                callback,
                path,
                prompt,
                browser,
                asked: false,
            },
        );
    }

    /// The held downloads a window of these pages has not asked about yet.
    pub(crate) fn take_questions(&self, owns: impl Fn(i32) -> bool) -> Vec<DownloadQuestion> {
        let mut state = self.lock();
        let ids: Vec<u32> = state
            .held
            .iter_mut()
            .filter(|(_, held)| !held.asked && owns(held.browser))
            .map(|(id, held)| {
                held.asked = true;
                *id
            })
            .collect();
        ids.into_iter()
            .filter_map(|id| {
                let entry = state.entries.get(&id)?;
                Some(DownloadQuestion {
                    id,
                    name: entry.name.clone(),
                    warning: entry.warning?,
                })
            })
            .collect()
    }

    /// Keeps a held download, which then goes on, or discards it.
    pub(crate) fn answer(&self, id: u32, keep: bool) {
        let held = {
            let mut state = self.lock();
            if let Some(entry) = state.entries.get_mut(&id) {
                entry.warning = None;
            }
            state.held.remove(&id)
        };
        // A callback let go of without going on cancels the download.
        if let Some(held) = held
            && keep
        {
            let path = held.path.as_deref().map(CefString::from);
            held.callback.cont(path.as_ref(), i32::from(held.prompt));
        }
    }

    /// Pauses, resumes or cancels a download under way. False when it is not.
    pub(crate) fn control(&self, id: u32, action: DownloadAction) -> bool {
        let Some(callback) = self.lock().controls.get(&id).cloned() else {
            return false;
        };
        match action {
            DownloadAction::Pause => callback.pause(),
            DownloadAction::Resume => callback.resume(),
            DownloadAction::Cancel => callback.cancel(),
        }
        true
    }

    /// Keeps the handle CEF gives a download under way.
    pub(super) fn keep_control(&self, id: u32, callback: &DownloadItemCallback) {
        self.lock().controls.insert(id, callback.clone());
    }

    /// Where a download came from, to fetch it again.
    pub(crate) fn address(&self, id: u32) -> Option<String> {
        self.lock()
            .entries
            .get(&id)
            .map(|entry| entry.url.clone())
            .filter(|address| !address.is_empty())
    }

    /// Where a finished download is.
    pub(crate) fn finished_path(&self, id: u32) -> Option<std::path::PathBuf> {
        self.lock()
            .entries
            .get(&id)
            .filter(|entry| entry.state == super::DownloadState::Complete)
            .map(|entry| std::path::PathBuf::from(&entry.path))
            .filter(|path| path.is_absolute())
    }
}
