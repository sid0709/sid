//! The window as a run's platform (`sid_harness::conduct::RunHost`, docs/agent-core.md H2.4.4):
//! the page the person has open, the browser the run works in on Chromium (`browser::tab_browser`,
//! the harness's `Tab`), and the
//! sites a scheduled task's browser is held to.

use std::sync::{Arc, atomic::AtomicBool, mpsc::Sender};

use sid_harness::{
    browse::Hand,
    conduct::{RunBrowser, RunHost},
};

use super::{
    Event,
    browser::{Gate, tab_browser},
    tab_state,
};
use crate::vault::Kit;

/// The window a run answers to: where its tab is asked, and what its browser is given.
pub(super) struct TabHost {
    pub events: Sender<Event>,
    pub cancelled: Arc<AtomicBool>,
    /// What the run was handed of the profile's memory vault, which its browser types from.
    pub kit: Kit,
    pub store: Option<crate::private_data::Store>,
    pub view: &'static str,
    /// What holds a scheduled run's browser to its sites, and asks the owner first.
    pub gate: Option<Gate>,
    /// The person's hand on the run's tab; a scheduled run's is never taken.
    pub hand: Option<Hand>,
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
        let mut browser = tab_browser(
            self.events.clone(),
            self.cancelled.clone(),
            self.gate.clone(),
            self.hand.clone(),
        )
        .with_tabs(tabs)
        .with_vault(self.kit.run.clone(), self.kit.secrets.clone())
        .reading_only(read_only)
        .with_view(self.view);
        if let Some(store) = self
            .store
            .clone()
            .filter(|_| !read_only && self.gate.is_none())
        {
            browser = browser.with_sheets(Box::new(move |call| {
                crate::services::google::sheets::request(&store, call)
            }));
        }
        Box::new(browser)
    }

    /// By the rule the scheduled run's gate holds its browser to (`browser_core::judge`).
    fn on_sites(&self, sites: &[String], address: &str) -> bool {
        browser_core::address_allowed(sites, address)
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
            store: None,
            view: "sidebar",
            gate: None,
            hand: None,
        };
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
