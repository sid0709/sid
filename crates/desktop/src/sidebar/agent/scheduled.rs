//! Starting a scheduled task's run: the run of the agent in its own session, on a tab of its own,
//! held to the task's sites and asking the owner before anything that could change a page.
//! The window that hosts it answers the requests that come on `Started::asks`.

use std::{
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, Receiver},
    },
    thread,
    time::Instant,
};

use browser_core::{BrowserPreferences, TabId};

use super::{
    Chat, Event, Run,
    browser::{Gate, Request},
    conduct,
    event::teller,
    host::TabHost,
    options::{Limits, Unattended, run_options},
};
use crate::{agent_settings::AgentHub, locale::phrase, vault::Kit};

/// A scheduled run that has begun.
pub(crate) struct Started {
    pub run: Run,
    /// The actions of the run that wait for the owner.
    pub asks: Receiver<Request>,
    /// The run's folder among the runs, for its steps and screens.
    pub folder: String,
    pub paused: Arc<AtomicBool>,
}

impl Run {
    /// Starts the run of a scheduled task's `prompt` on `tab`, which may use only `sites`. The
    /// agent has no memory vault, no connected app and no remembered permission, and the person's
    /// settings never hand it the decisions.
    pub(crate) fn start_unattended(
        tab: TabId,
        prompt: &str,
        sites: Vec<String>,
        hub: &AgentHub,
        preferences: &BrowserPreferences,
    ) -> Result<Started, String> {
        Self::start_in_background(tab, prompt, (sites, None), hub, preferences)
    }

    /// Starts a task requested in Runs on the site the person chose.
    pub(crate) fn start_parallel(
        tab: TabId,
        prompt: &str,
        address: String,
        hub: &AgentHub,
        preferences: &BrowserPreferences,
    ) -> Result<Started, String> {
        let host = browser_core::web_host(&address).ok_or_else(|| {
            crate::locale::t("Open a website to start a background run.").to_owned()
        })?;
        Self::start_in_background(tab, prompt, (vec![host], Some(address)), hub, preferences)
    }

    fn start_in_background(
        tab: TabId,
        prompt: &str,
        (sites, start_page): (Vec<String>, Option<String>),
        hub: &AgentHub,
        preferences: &BrowserPreferences,
    ) -> Result<Started, String> {
        let (asks_tx, asks) = mpsc::channel();
        let paused = Arc::new(AtomicBool::new(false));
        let gate = Gate {
            sites: sites.clone(),
            asks: asks_tx,
            paused: paused.clone(),
        };
        let unattended = Unattended {
            sites,
            limits: Limits::default(),
            start_page,
        };
        let kit = Kit::default();
        let mut options = run_options(hub.provider()?, hub.settings(), preferences, &kit.run);
        options.unattended = Some(unattended);
        let (events, events_rx) = mpsc::channel();
        let (tools, catalog) = super::tools::toolbox(None, &events)?;
        let runs = hub.runs_folder();
        let prepared = conduct::prepare_folder(&runs, prompt)?;
        let folder = prepared.1.clone();
        let job = conduct::Job {
            goal: prompt.to_owned(),
            chat: Chat::default(),
            options,
            tools: Box::new(tools),
            catalog,
            runs,
            grants: None,
            files: kit.run.resources.clone(),
        };
        let (commands, commands_rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let lines = conduct::Lines {
            teller: teller(&events),
            commands: commands_rx,
            cancelled: cancelled.clone(),
            host: Box::new(TabHost {
                store: None,
                view: "scheduled",
                events: events.clone(),
                cancelled: cancelled.clone(),
                kit,
                gate: Some(gate),
                hand: None,
            }),
            on_call: Some(crate::agent_settings::stop_calls_with),
        };
        thread::Builder::new()
            .name("sid-scheduled".into())
            .spawn(move || {
                let result = if lines.cancelled.load(std::sync::atomic::Ordering::Acquire) {
                    Err("Stopped.".into())
                } else {
                    super::guard::guarded(|| conduct::conduct_unattended(job, prepared, &lines))
                };
                let _ = events.send(Event::Finished(result));
            })
            .map_err(|err| phrase("Could not start the agent: {}", &[&err]))?;
        let run = Run {
            tab,
            tab_set: None,
            research: Vec::new(),
            site_pages: Default::default(),
            started: Instant::now(),
            cursor_world: None,
            pressed_mouse: None,
            last_input: None,
            load_failure: None,
            navigating: false,
            visited: Vec::new(),
            in_background: true,
            sees_parked: false,
            events: events_rx,
            commands,
            cancelled,
            // A scheduled run's tab is never taken: its browser was given no hand.
            hand: Default::default(),
        };
        Ok(Started {
            run,
            asks,
            folder,
            paused,
        })
    }
}
