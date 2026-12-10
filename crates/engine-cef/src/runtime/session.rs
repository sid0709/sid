//! A tab's storage used without a page: whether it holds a session of a site, and the requests
//! a session script sends with that session.

use std::sync::mpsc::Sender;

use browser_core::TabId;

use super::Engine;
use crate::{PageReply, SessionRequest};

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

    /// Sends a session script's request with the storage of tab `id`: its cookies and its proxy,
    /// with no page (`session_fetch`). The tab needs no page: its container is enough, and the
    /// profile's own storage when it has none. Answers `reply` with the status and the text.
    pub fn session_fetch(&mut self, id: TabId, request: SessionRequest, reply: Sender<PageReply>) {
        match self.page_context(id) {
            Ok(Some((mut context, _))) => crate::session_fetch::send(&mut context, &request, reply),
            Ok(None) => {
                let _ = reply.send(Err("The browser is still starting.".into()));
            }
            Err(error) => {
                let _ = reply.send(Err(format!("The tab's storage is not reachable. {error}")));
            }
        }
    }
}
