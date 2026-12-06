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
