//! The hidden page the calls are made from: a tab of the run's own container (so of the profile's own
//! session), made out of sight like the pages `read_pages` reads, kept for the run, and closed with it.
//! It is never added to the tabs the person sees, never selected, and never given the focus.

use std::sync::mpsc::Sender;

use browser_core::{TabId, Tabs};
use engine_cef::{Engine, PageReply, PageRequest, SessionCall};

use super::{
    super::{Event, Run},
    channel::OPENING,
};

/// The hidden page of one site.
pub(in super::super) struct Hidden {
    pub(in super::super) tab: TabId,
    origin: String,
    /// The small page of the site the tab is made at.
    document: String,
}

/// What a call needs of the hidden page before it can be made.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Need {
    /// There is none for this site: make one, and wait for it.
    Make,
    /// It is made but its page is not up yet: wait.
    Wait,
    Ready,
}

impl Hidden {
    #[cfg(test)]
    pub(super) fn held_for_test(origin: &str) -> Self {
        Self {
            tab: Tabs::default().reserve_id(),
            origin: origin.to_owned(),
            document: format!("{origin}/robots.txt"),
        }
    }

    /// What a call to `origin` needs, given the page held (if any) and whether its page is up.
    pub(super) fn need(held: Option<&Hidden>, origin: &str, page_up: bool) -> Need {
        match held {
            Some(hidden) if hidden.origin == origin => {
                if page_up {
                    Need::Ready
                } else {
                    Need::Wait
                }
            }
            _ => Need::Make,
        }
    }
}

impl Run {
    /// Makes a call from the hidden page, making the page first when the run has none for the site.
    /// The call is answered "still opening" until the page is up; the caller asks again.
    pub(in super::super) fn session_call(
        &mut self,
        call: SessionCall,
        reply: Sender<PageReply>,
        engine: &mut Engine,
        tabs: &mut Tabs,
    ) -> Option<Event> {
        let page_up = self
            .session
            .as_ref()
            .is_some_and(|hidden| engine.has_page(hidden.tab));
        match Hidden::need(self.session.as_ref(), call.origin(), page_up) {
            Need::Make => {
                self.close_session(engine);
                let tab = tabs.reserve_id();
                let container = tabs
                    .iter()
                    .find(|item| item.id == self.tab)
                    .and_then(|item| item.container.clone());
                engine.set_container(tab, container.as_deref());
                let document = call.document();
                self.session = Some(Hidden {
                    tab,
                    origin: call.origin().to_owned(),
                    document: document.clone(),
                });
                let _ = reply.send(Err(OPENING.into()));
                Some(Event::ResearchPreload(vec![(tab, document)]))
            }
            Need::Wait => {
                let _ = reply.send(Err(OPENING.into()));
                self.session.as_ref().map(|hidden| {
                    Event::ResearchPreload(vec![(hidden.tab, hidden.document.clone())])
                })
            }
            Need::Ready => {
                if let Some(hidden) = &self.session {
                    engine.agent_request(hidden.tab, PageRequest::Session(call), reply);
                }
                None
            }
        }
    }

    /// Closes the hidden page, when the run made one.
    pub(in super::super) fn close_session(&mut self, engine: &mut Engine) {
        if let Some(hidden) = self.session.take() {
            engine.close(hidden.tab);
            if !engine.has_page(hidden.tab) {
                engine.set_container(hidden.tab, None);
            }
        }
    }
}
