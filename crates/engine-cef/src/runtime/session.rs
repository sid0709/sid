//! Whether a tab's storage holds a session of a site, asked without a page.

use std::sync::mpsc::Sender;

use browser_core::TabId;

use super::Engine;
use crate::PageReply;

impl Engine {
    /// Answers `reply` with the names and domains (never the values) of the cookies the storage of
    /// tab `id` would send to each of `urls`. The tab needs no page: its container is enough, and
    /// the profile's own storage when it has none.
    pub fn cookie_names(&mut self, id: TabId, urls: &[String], reply: Sender<PageReply>) {
        match self.page_context(id) {
            Ok(Some((context, _))) => crate::cookies::names(&context, urls, reply),
            Ok(None) => {
                let _ = reply.send(Err("The browser is still starting.".into()));
            }
            Err(error) => {
                let _ = reply.send(Err(format!("The tab's storage is not reachable. {error}")));
            }
        }
    }

    /// The profile's cookies for a session script, values included. The tab needs no page: its
    /// container is enough, and the profile's own storage when it has none.
    pub fn session_cookies(&mut self, id: TabId, reply: Sender<PageReply>) {
        match self.page_context(id) {
            Ok(Some((context, _))) => crate::cookies::session(&context, reply),
            Ok(None) => {
                let _ = reply.send(Err("The browser is still starting.".into()));
            }
            Err(error) => {
                let _ = reply.send(Err(format!(
                    "The profile's cookie store is not reachable. {error}"
                )));
            }
        }
    }
}
