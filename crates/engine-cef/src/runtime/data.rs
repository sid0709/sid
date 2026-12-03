use std::sync::mpsc::{self, Receiver};

use super::Engine;
use crate::{PageReply, PageRequest};

impl Engine {
    pub fn clear_download_history(&self) {
        self.downloads.clear_history();
    }

    pub fn take_completed_downloads(&self) -> bool {
        self.downloads.take_completed()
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
