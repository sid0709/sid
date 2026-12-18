use std::{
    cell::Cell,
    path::PathBuf,
    rc::Rc,
    sync::mpsc::{self, Receiver, Sender},
};

use cef::*;

use super::Engine;
use crate::{DownloadAction, DownloadQuestion, PageReply, PageRequest};

impl Engine {
    pub fn add_dictionary_word(&self, word: &str) -> bool {
        if self.guest {
            return false;
        }
        let Some(host) = self
            .active
            .and_then(|id| self.pages.get(&id))
            .and_then(|page| page.host())
        else {
            return false;
        };
        host.add_word_to_dictionary(Some(&CefString::from(word)));
        true
    }

    pub fn clear_download_history(&self, since: Option<u64>) {
        self.downloads.clear_history(since);
    }

    pub fn download_toolbar_visible(&self) -> bool {
        self.downloads.toolbar_visible()
    }

    /// The downloads under way, added up, for a taskbar button's progress bar.
    pub fn download_progress(&self) -> crate::DownloadProgress {
        self.downloads.progress()
    }

    /// Every download of this session the list keeps (the newest 200), the newest first, for the
    /// page of downloads.
    pub fn session_downloads(&self) -> Vec<crate::Download> {
        self.downloads.snapshot()
    }

    /// The downloads of the last day, the newest first, for the toolbar's list (as Chrome's
    /// bubble): those under way, held or ended within `RECENT` seconds.
    pub fn recent_downloads(&self, limit: usize) -> Vec<crate::Download> {
        const RECENT: u64 = 24 * 60 * 60;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        self.downloads
            .snapshot()
            .into_iter()
            .filter(|download| {
                download
                    .finished_at()
                    .or(download.started_at())
                    .is_none_or(|at| now.saturating_sub(at) <= RECENT)
            })
            .take(limit)
            .collect()
    }

    /// Whether one of this window's pages started a download since this was last asked, once.
    pub fn take_started_downloads(&self) -> bool {
        self.downloads
            .take_started(|id| self.pages.values().any(|page| page.browser_id() == id))
    }

    pub fn take_completed_downloads(&self) -> (bool, Vec<PathBuf>) {
        self.downloads
            .take_completed(|id| self.pages.values().any(|page| page.browser_id() == id))
    }

    /// The downloads of this window's pages held until the person keeps or discards them,
    /// once each.
    pub fn take_download_questions(&self) -> Vec<DownloadQuestion> {
        self.downloads
            .take_questions(|id| self.pages.values().any(|page| page.browser_id() == id))
    }

    /// Keeps a held download, which then goes on, or discards it.
    pub fn answer_download(&self, id: u32, keep: bool) {
        self.downloads.answer(id, keep);
    }

    /// Pauses, resumes or cancels a download under way. False when it is not under way.
    pub fn control_download(&self, id: u32, action: DownloadAction) -> bool {
        self.downloads.control(id, action)
    }

    /// Fetches a download again from where it came from, through a page of this window.
    pub fn retry_download(&self, id: u32) -> bool {
        let Some(address) = self.downloads.address(id) else {
            return false;
        };
        let host = self
            .active
            .and_then(|id| self.pages.get(&id))
            .and_then(|page| page.host())
            .or_else(|| self.pages.values().find_map(|page| page.host()));
        let Some(host) = host else {
            return false;
        };
        host.start_download(Some(&CefString::from(address.as_str())));
        true
    }

    /// Where a finished download is, to open it or show it in its folder.
    pub fn download_path(&self, id: u32) -> Option<PathBuf> {
        self.downloads.finished_path(id)
    }

    /// Returns a regular finished file recorded by this context and requested by the Downloads page.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn download_drag_path(&self, id: u32) -> Option<PathBuf> {
        let page = self.pages.get(&self.active?)?;
        if crate::scheme::internal_address(&page.address()) != "sid://settings/downloads/history" {
            return None;
        }
        finished_drag_path(self.download_path(id)?)
    }

    /// A finished download's file, when it is a regular file that may be dragged out of Sid: for
    /// the list of downloads that Settings draws itself, which has no page of its own to be
    /// asked from (`download_drag_path`).
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn download_drag_file(&self, id: u32) -> Option<PathBuf> {
        finished_drag_path(self.download_path(id)?)
    }

    /// Starts the drag of a finished download out of the window `parent` is the view of.
    #[cfg(target_os = "macos")]
    pub fn begin_download_drag_from(
        &self,
        id: u32,
        parent: raw_window_handle::WindowHandle<'_>,
    ) -> bool {
        self.download_drag_file(id)
            .is_some_and(|path| crate::host::macos::begin_file_drag(parent, &path))
    }

    #[cfg(target_os = "macos")]
    pub fn begin_download_drag(&self, id: u32) -> bool {
        self.download_drag_path(id).is_some_and(|path| {
            self.active
                .and_then(|id| self.pages.get(&id))
                .is_some_and(|page| page.begin_download_drag(&path))
        })
    }

    /// Deletes the cookies created since `since`, in seconds since 1970, from this profile and
    /// from each of its containers. The receiver is answered with how many were deleted once
    /// Chromium has been through them all; DevTools cannot clear by time, so this goes through
    /// the cookie manager instead of `clear_web_data`.
    pub fn clear_cookies_since(&self, since: u64) -> Receiver<PageReply> {
        let mut contexts = Vec::new();
        match self.group.acquire() {
            Ok(context) => contexts.push(context),
            Err(error) => {
                let (sender, receiver) = mpsc::channel();
                let _ = sender.send(Err(format!(
                    "The profile's cookies are not reachable. {error}"
                )));
                return receiver;
            }
        }
        contexts.extend(
            self.group
                .configured_containers()
                .into_iter()
                .map(|(_, context)| context),
        );
        crate::cookies::clear_since(&contexts, since)
    }

    /// Clears the selected profile's HTTP caches without going through any renderer or tab.
    pub fn clear_http_cache(&self) -> Receiver<PageReply> {
        let (answer, receiver) = mpsc::channel();
        let contexts = match self.group.cache_contexts() {
            Ok(contexts) => contexts,
            Err(_) => {
                let _ = answer.send(Err("The profile's cache is not reachable.".into()));
                return receiver;
            }
        };
        let pending = Rc::new(Cell::new(contexts.len()));
        for context in contexts {
            let mut callback = CacheCleared::new(pending.clone(), answer.clone());
            context.clear_http_cache(Some(&mut callback));
        }
        receiver
    }

    pub fn clear_web_data(&mut self, request: PageRequest) -> Receiver<PageReply> {
        let (sender, receiver) = mpsc::channel();
        if let Some(page) = self.active.and_then(|id| self.pages.get_mut(&id)) {
            page.agent_request(request, sender);
        } else {
            let _ = sender.send(Err(
                "There is no browser tab available to clear data.".into()
            ));
        }
        receiver
    }
}

wrap_completion_callback! {
    struct CacheCleared { pending: Rc<Cell<usize>>, answer: Sender<PageReply> }
    impl CompletionCallback {
        fn on_complete(&self) {
            // CEF calls each completion on its UI thread.
            let remaining = self.pending.get() - 1;
            self.pending.set(remaining);
            if remaining == 0 {
                let _ = self.answer.send(Ok(serde_json::Value::Null));
            }
        }
    }
}

#[cfg(any(test, target_os = "macos", target_os = "windows"))]
fn finished_drag_path(path: PathBuf) -> Option<PathBuf> {
    // Reject folders, stale downloads, and files that have been replaced by links.
    (path.is_absolute() && path.symlink_metadata().is_ok_and(|entry| entry.is_file()))
        .then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_uses_only_an_existing_regular_download() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.txt");
        assert!(finished_drag_path(path.clone()).is_none());
        assert!(finished_drag_path(dir.path().to_owned()).is_none());
        assert!(finished_drag_path(PathBuf::from("relative.txt")).is_none());
        std::fs::write(&path, "file").unwrap();
        assert_eq!(finished_drag_path(path.clone()), Some(path.clone()));
        #[cfg(unix)]
        {
            let link = dir.path().join("link.txt");
            std::os::unix::fs::symlink(path, &link).unwrap();
            assert!(finished_drag_path(link).is_none());
        }
    }
}
