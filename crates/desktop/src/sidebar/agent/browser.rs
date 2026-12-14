mod actions;
mod cef_page;
mod profile;
mod research;
mod run_port;
mod unattended;
mod vault;

pub(crate) use unattended::{Gate, Request};

use cef_page::CefPage;
// The Markdown a paste carries is written by the harness (docs/agent-core.md H3.4).
use sid_harness::browse::markdown;

#[cfg(test)]
use std::sync::mpsc;
use std::{
    sync::{Arc, atomic::AtomicBool, mpsc::Sender},
    thread,
    time::{Duration, Instant},
};

use browser_core::{NEW_TAB, web_address};
#[cfg(test)]
use engine_cef::PageRequest;
use serde_json::{Value, json};
use sid_harness::{
    action::{Action, Kind},
    browse::{Input, Look, MouseButton, MouseEvent, Navigation, Page, PageId},
    observe::{ActionResult, Observation, Opened, Viewport},
    ports::{Browser, Error, ErrorKind},
};

use super::{Event, Told, input, search};
use crate::{locale::t, vault::Kit};

pub(super) struct TabBrowser {
    events: Sender<Event>,
    /// The run's tab as the harness's page port has it (`cef_page.rs`).
    port: CefPage,
    /// What the run knows of its page from its last look: the look is the harness's
    /// (`sid_harness::browse::Look`, docs/agent-core.md H3.3).
    look: Look,
    tabs: bool,
    pages_read: Vec<sid_harness::observe::ReadPage>,
    /// What the run was handed of the person's vault.
    kit: Kit,
    /// Whether the page's file pickers are held back.
    holding: bool,
    /// The person chose Read only: actions that would change a page are not run.
    read_only: bool,
    /// A scheduled task's run is held to a gate: what it may do alone, and what waits for the owner.
    gate: Option<Gate>,
}

impl TabBrowser {
    pub(super) fn new(events: Sender<Event>, cancelled: Arc<AtomicBool>) -> Self {
        Self {
            port: CefPage::new(events.clone(), cancelled),
            events,
            look: Look::new(),
            tabs: false,
            pages_read: Vec::new(),
            kit: Kit::default(),
            holding: false,
            read_only: false,
            gate: None,
        }
    }

    pub(super) fn with_tabs(mut self, tabs: bool) -> Self {
        self.tabs = tabs;
        self
    }

    /// Runs only actions that read: no click, typing, key, choice, drag or upload.
    pub(super) fn reading_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub(super) fn event(&self, event: Event) {
        let _ = self.events.send(event);
    }

    pub(super) fn check(&self) -> Result<(), String> {
        self.port.pace().check()
    }

    pub(super) fn wait(&self, duration: Duration) -> Result<(), String> {
        self.port.pace().wait(duration)
    }

    /// Opens `url` in the run's tab.
    pub(super) fn open(&mut self, url: &str) -> Result<(), Error> {
        let action = Action::new(
            "open",
            Kind::Navigate {
                url: url.to_owned(),
            },
        );
        match self.act(std::slice::from_ref(&action))?.first() {
            Some(result) if !result.ok => Err(Error::new(ErrorKind::Browser, result.error.clone())),
            _ => Ok(()),
        }
    }

    /// Whether the run's tab already shows `url`.
    pub(super) fn shows(&self, url: &str) -> bool {
        self.port
            .frame(PageId::Run)
            .is_ok_and(|frame| search::same_page(&frame.url, url))
    }

    pub(super) fn hide_cursor(&self) {
        self.look.hide_cursor(&self.port);
    }

    fn move_cursor(&mut self, x: f64, y: f64, click: bool) {
        self.look.move_cursor(&self.port, x, y, click);
    }

    fn measured(&self) -> Result<Value, String> {
        self.look.measured(&self.port)
    }
}
