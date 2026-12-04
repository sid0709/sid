use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};

use cef::{CefString, ImplBrowserHost};

use super::Engine;
use crate::{PageReply, PageRequest};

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

    pub fn take_completed_downloads(&self) -> (bool, Vec<PathBuf>) {
        self.downloads
            .take_completed(|id| self.pages.values().any(|page| page.browser_id() == id))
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
