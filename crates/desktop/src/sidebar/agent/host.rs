//! The window as a run's platform (`sid_harness::conduct::RunHost`, docs/agent-core.md H2.4.4):
//! the page the person has open, the browser the run works in on Chromium (`browser::tab_browser`,
//! the harness's `Tab`), and the
//! sites a scheduled task's browser is held to.

use std::{
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, Sender},
    },
    time::Duration,
};

use sid_harness::{
    browse::Hand,
    conduct::{Beside, RunBrowser, RunHost},
    mission::PieceId,
    work::Workshop,
};

use super::{
    Event,
    browser::{Gate, tab_browser},
    parts::NewPart,
    tab_state, tools,
    workshop::Desk,
};
use crate::{private_data::Store, vault::Kit};

/// How long the window is given to open a tab for a part of the task.
const OPENING: Duration = Duration::from_secs(10);

/// The window a run answers to: where its tab is asked, and what its browser is given.
pub(super) struct TabHost {
    pub events: Sender<Event>,
    pub cancelled: Arc<AtomicBool>,
    /// What the run was handed of the profile's memory vault, which its browser types from.
    pub kit: Kit,
    pub view: &'static str,
    /// What holds a scheduled run's browser to its sites, and asks the owner first.
    pub gate: Option<Gate>,
    /// The person's hand on the run's tab; a scheduled run's is never taken.
    pub hand: Option<Hand>,
    /// What parts of its task are worked on with at the same time; none for a run that gives out no parts.
    pub parts: Option<Parts>,
    /// The person is shown the run's tab as it looks at it (`Event::Preview`).
    pub looked_at: bool,
}

/// What a run needs to have parts of its task worked on beside each other (`parts.rs`).
pub(super) struct Parts {
    /// Where the apps the person connected are kept, whose tools each part has.
    pub store: Option<Store>,
    /// How many are worked on at the same time.
    pub carried: usize,
}

impl RunHost for TabHost {
    /// The run's tab as Sid's tab strip shows it (`Event::TabState`): nothing is asked of the
    /// page, since Chromium's history went unanswered on web pages.
    fn page_in_view(&self) -> Option<(String, String)> {
        let tab = tab_state(&self.events)?;
        let address = tab["address"].as_str()?;
        let title = tab["title"].as_str().unwrap_or_default();
        Some((address.to_owned(), title.to_owned()))
    }

    fn browser(&self, tabs: bool, read_only: bool) -> Box<dyn RunBrowser> {
        let browser = tab_browser(
            self.events.clone(),
            self.cancelled.clone(),
            self.gate.clone(),
            self.hand.clone(),
        )
        .with_tabs(tabs)
        .with_vault(self.kit.run.clone(), self.kit.secrets.clone())
        .reading_only(read_only)
        .with_view(self.view);
        if self.looked_at {
            return Box::new(browser);
        }
        Box::new(browser.with_previews(None))
    }

    /// By the rule the scheduled run's gate holds its browser to (`browser_core::judge`).
    fn on_sites(&self, sites: &[String], address: &str) -> bool {
        browser_core::address_allowed(sites, address)
    }

    fn workshop(&self) -> Option<Arc<dyn Workshop>> {
        Some(Arc::new(Desk {
            stopped: self.cancelled.clone(),
            events: self.events.clone(),
        }))
    }

    fn carries(&self) -> usize {
        self.parts.as_ref().map_or(0, |parts| parts.carried)
    }

    /// A tab of its own for a part of the task, behind the one in front, with a channel, a stop and a hand of its own.
    fn beside(&self, piece: PieceId, _title: &str) -> Option<Beside> {
        let parts = self.parts.as_ref()?;
        let (events, asked) = mpsc::channel();
        let (tools, _) = tools::of_a_run(parts.store.clone(), &events).ok()?;
        let (hand, stopped) = (Hand::default(), Arc::new(AtomicBool::new(false)));
        let (opened, answer) = mpsc::channel();
        let part = NewPart {
            piece,
            events: asked,
            hand: hand.clone(),
            stopped: stopped.clone(),
            opened,
        };
        self.events.send(Event::Beside(part)).ok()?;
        answer.recv_timeout(OPENING).ok().filter(|opened| *opened)?;
        let host = Self {
            events,
            cancelled: stopped,
            kit: self.kit.clone(),
            view: self.view,
            gate: None,
            hand: Some(hand),
            parts: None,
            looked_at: false,
        };
        Some(Beside {
            host: Box::new(host),
            tools: Box::new(tools),
        })
    }

    fn over(&self, keep: bool) {
        let _ = self.events.send(Event::Over(keep));
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, thread};

    use super::*;

    /// The page the person has open as they ask is the one Sid's tab strip shows, with nothing
    /// asked of the page.
    #[test]
    fn the_page_in_view_is_the_tab_strips() {
        let (events, window) = mpsc::channel();
        let page = thread::spawn(move || {
            let Ok(Event::TabState(reply)) = window.recv() else {
                panic!("the tab as the tab strip shows it")
            };
            let _ = reply.send(Ok(serde_json::json!({
                "address": "https://app.example/p/Notes-12ab?view=1", "title": "Notes | Example",
                "canGoBack": true, "canGoForward": false
            })));
        });
        let host = TabHost {
            events,
            cancelled: Arc::default(),
            kit: Kit::default(),
            view: "sidebar",
            gate: None,
            hand: None,
            parts: None,
            looked_at: true,
        };
        // A run that gives out no parts has no tab for one.
        assert_eq!(host.carries(), 0);
        assert!(host.beside(PieceId::default(), "").is_none());
        let seen = host.page_in_view();
        page.join().unwrap();
        assert_eq!(
            seen,
            Some((
                "https://app.example/p/Notes-12ab?view=1".to_owned(),
                "Notes | Example".to_owned()
            ))
        );
    }
}
