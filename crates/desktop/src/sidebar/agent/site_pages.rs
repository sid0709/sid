//! The pages of the sites a run's skills reach, kept out of sight (`sid_harness::browse::SitePage`):
//! one for each site, opened on its first ask in the storage of the run's tab, as a page read out of
//! sight is, and closed with the run. A skill's function runs in them; the person sees no tab.

use std::sync::mpsc::Sender;

use browser_core::{TabId, Tabs};
use engine_cef::{Engine, PageReply, PageRequest};

use super::Event;

/// What an ask of a site's page that is not open yet answers: the run's page asks again.
pub(super) const OPENING: &str = "The site's page is still opening.";

/// The most sites a run keeps a page of: one opened past these closes the oldest.
const MOST: usize = 6;

#[derive(Default)]
pub(super) struct SitePages {
    /// Each site's page: its origin, the tab it is in, and the address it was opened at.
    pages: Vec<(String, TabId, String)>,
}

impl SitePages {
    pub(super) fn owns(&self, tab: TabId) -> bool {
        self.pages.iter().any(|(_, id, _)| *id == tab)
    }

    /// Answers `request` on the page of `origin`, opening `origin` + `path` out of sight in the
    /// storage of `run_tab` first. The event the window preloads it with, when it opens one.
    pub(super) fn ask(
        &mut self,
        (origin, path): (String, String),
        request: PageRequest,
        reply: Sender<PageReply>,
        run_tab: TabId,
        engine: &mut Engine,
        tabs: &mut Tabs,
    ) -> Option<Event> {
        if let Some((_, tab, address)) = self.pages.iter().find(|(known, _, _)| *known == origin) {
            if engine.has_page(*tab) {
                engine.agent_request(*tab, request, reply);
                return None;
            }
            let _ = reply.send(Err(OPENING.into()));
            return Some(Event::ResearchPreload(vec![(*tab, address.clone())]));
        }
        if self.pages.len() >= MOST {
            let (_, oldest, _) = self.pages.remove(0);
            close(engine, oldest);
        }
        let container = tabs
            .iter()
            .find(|item| item.id == run_tab)
            .and_then(|item| item.container.clone());
        let tab = tabs.reserve_id();
        engine.set_container(tab, container.as_deref());
        let address = format!("{origin}{path}");
        self.pages.push((origin, tab, address.clone()));
        let _ = reply.send(Err(OPENING.into()));
        Some(Event::ResearchPreload(vec![(tab, address)]))
    }

    pub(super) fn close(&mut self, engine: &mut Engine) {
        for (_, tab, _) in self.pages.drain(..) {
            close(engine, tab);
        }
    }
}

fn close(engine: &mut Engine, tab: TabId) {
    engine.close(tab);
    if !engine.has_page(tab) {
        engine.set_container(tab, None);
    }
}
