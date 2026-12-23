//! The pages of the sites a run's skills reach, kept out of sight (`sid_harness::browse::SitePage`):
//! one for each address a skill asks for (a site's origin and path, so that each account's own
//! pages, `/mail/u/1/`, are a page of their own), opened on its first ask in the storage of the
//! run's tab, as a page read out of sight is, and closed with the run. A skill's function runs in
//! them; the person sees no tab. A page of the chat's files that is printed is opened the same way
//! (`workshop/print.rs`), and closed when it is.

use std::sync::mpsc::Sender;

use browser_core::{TabId, Tabs};
use engine_cef::{Engine, PageReply, PageRequest};

use super::Event;

/// What an ask of a site's page that is not open yet answers: the run's page asks again.
pub(super) const OPENING: &str = "The site's page is still opening.";

/// The most pages a run keeps: one opened past these closes the oldest.
const MOST: usize = sid_harness::model::MAX_READ_PAGES;

#[derive(Default)]
pub(super) struct SitePages {
    /// Each page: the address it was opened at, and the tab it is in.
    pages: Vec<(String, TabId)>,
}

impl SitePages {
    pub(super) fn owns(&self, tab: TabId) -> bool {
        self.pages.iter().any(|(_, id)| *id == tab)
    }

    /// Answers `request` on the page of `origin` + `path`, opening it out of sight in the storage
    /// of `run_tab` first. The event the window preloads it with, when it opens one.
    pub(super) fn ask(
        &mut self,
        (origin, path): (String, String),
        request: PageRequest,
        reply: Sender<PageReply>,
        run_tab: TabId,
        engine: &mut Engine,
        tabs: &mut Tabs,
    ) -> Option<Event> {
        let address = format!("{origin}{path}");
        if let Some((_, tab)) = self.pages.iter().find(|(known, _)| *known == address) {
            if engine.has_page(*tab) {
                engine.agent_request(*tab, request, reply);
                return None;
            }
            let _ = reply.send(Err(OPENING.into()));
            return Some(Event::ResearchPreload(vec![(*tab, address)]));
        }
        if self.pages.len() >= MOST {
            let (_, oldest) = self.pages.remove(0);
            close(engine, oldest);
        }
        let container = tabs
            .iter()
            .find(|item| item.id == run_tab)
            .and_then(|item| item.container.clone());
        let tab = tabs.reserve_id();
        engine.set_container(tab, container.as_deref());
        self.pages.push((address.clone(), tab));
        let _ = reply.send(Err(OPENING.into()));
        Some(Event::ResearchPreload(vec![(tab, address)]))
    }

    /// Closes the page opened at `address`: nothing more is asked of it.
    pub(super) fn leave(&mut self, address: &str, engine: &mut Engine) {
        if let Some(index) = self.pages.iter().position(|(known, _)| known == address) {
            let (_, tab) = self.pages.remove(index);
            close(engine, tab);
        }
    }

    pub(super) fn close(&mut self, engine: &mut Engine) {
        for (_, tab) in self.pages.drain(..) {
            close(engine, tab);
        }
    }
}

/// Closes the page of `tab`, and lets go of the container it was kept in.
pub(super) fn close(engine: &mut Engine, tab: TabId) {
    engine.close(tab);
    if !engine.has_page(tab) {
        engine.set_container(tab, None);
    }
}
