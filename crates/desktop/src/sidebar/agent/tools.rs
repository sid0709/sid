//! The run's tools are the harness's (`sid_harness::conduct::toolbox`, docs/agent-core.md H2.5.1):
//! what they are, which read without asking and which write, how a call's arguments are checked
//! and what the model reads of an answer. What stays here is the window's: the apps and servers
//! of the profile's store, and the four things the tools ask of it (the page in view, a request
//! made through it, the profile's browser data, and a connected app's call).

use std::{
    sync::mpsc::{self, Sender},
    time::Duration,
};

use engine_cef::PageRequest;
use serde_json::Value;
use sid_harness::{
    conduct::toolbox::{self, AppCall, Connected, DataAsk, ServerTool, SiteAsk, ToolHost, Toolbox},
    tools::Tool,
};

use super::{Event, tab_state};
use crate::{
    private_data::{RecordKind, Store},
    services::{Action, Output},
};

/// How long a request is waited for: the page's own limit for it, and the way there and back.
const SITE_WAIT: Duration = Duration::from_secs(45);

/// How long the window is given to answer for the browser's own data.
const DATA_WAIT: Duration = Duration::from_secs(10);

/// The tools of a run: the harness's, answered by the window through the run's channel and the
/// profile's store (none for a window that keeps nothing).
pub(super) fn toolbox(
    store: Option<Store>,
    events: &Sender<Event>,
) -> Result<(Toolbox, Vec<Tool>), String> {
    let connected = store.as_ref().map(connected).transpose()?;
    let host = WindowTools {
        events: events.clone(),
        store,
    };
    Ok(Toolbox::new(connected, Box::new(host)))
}

/// The tools of a run the person watches, which each part of its task has as well.
pub(super) fn of_a_run(
    store: Option<Store>,
    events: &Sender<Event>,
) -> Result<(Toolbox, Vec<Tool>), String> {
    let (mut tools, mut catalog) = toolbox(store, events)?;
    // The computer's clock is a tool of every run: the date and the time of day are read from it,
    // not guessed.
    catalog.push(tools.with_clock());
    // The site of the page in view, through its own requests, whatever the site (`tools::site`).
    catalog.extend(tools.with_site());
    // The person's history and bookmarks, from the window (`tools::browser_data`).
    catalog.extend(tools.with_browser());
    Ok((tools, catalog))
}

/// What the apps and servers of the profile's store offer a run, as the panel lists them.
pub(super) fn catalog(store: Option<Store>) -> Result<Vec<Tool>, String> {
    match store {
        Some(store) => Ok(toolbox::catalog(connected(&store)?)),
        None => Ok(Vec::new()),
    }
}

/// The apps and servers of the profile's store: the Google accounts with the scopes they were
/// given, and the servers the person added and turned on, with their tools.
fn connected(store: &Store) -> Result<Vec<Connected>, String> {
    let mut connected = Vec::new();
    for row in store.summaries()? {
        match row.kind {
            RecordKind::Mcp if row.enabled => connected.push(Connected::Server {
                tools: row
                    .tools
                    .into_iter()
                    .map(|name| {
                        let details = row.tool_details.get(&name);
                        ServerTool {
                            description: details
                                .map(|details| details.description.clone())
                                .unwrap_or_default(),
                            input_schema: details.and_then(|details| details.input_schema.clone()),
                            read_only: details.and_then(|details| details.read_only),
                            destructive: details.and_then(|details| details.destructive),
                            name,
                        }
                    })
                    .collect(),
                id: row.id,
                title: row.title,
                // Its address says whether it is a catalog app's, whose hints the harness weighs.
                address: row.endpoint,
            }),
            _ => {}
        }
    }
    Ok(connected)
}

/// The window as the run's tools reach it: the page in view through the run's channel, the
/// profile's browser data, and the apps and servers of its store.
struct WindowTools {
    events: Sender<Event>,
    store: Option<Store>,
}

impl ToolHost for WindowTools {
    /// The page in view as Sid's tab strip shows it (`Event::TabState`).
    fn page_address(&self) -> Option<String> {
        let tab = tab_state(&self.events)?;
        tab["address"].as_str().map(str::to_owned)
    }

    /// Asks the page in view, and waits for its answer.
    fn site(&self, ask: SiteAsk) -> Result<Value, String> {
        let request = match ask {
            SiteAsk::Traffic(id) => PageRequest::Traffic(id),
            SiteAsk::Call(spec) => PageRequest::SiteCall(spec),
        };
        let (reply, answer) = mpsc::channel();
        self.events
            .send(Event::Page(request, reply))
            .map_err(|_| "The browser window closed.".to_owned())?;
        answer
            .recv_timeout(SITE_WAIT)
            .map_err(|_| "The page did not answer in time.".to_owned())?
    }

    /// Asks the window, which answers from the profile.
    fn browser_data(&self, ask: DataAsk) -> Result<Value, String> {
        let (send, receive) = mpsc::channel();
        self.events
            .send(Event::BrowserData(ask, send))
            .map_err(|_| "The browser is unavailable to this run.".to_owned())?;
        receive
            .recv_timeout(DATA_WAIT)
            .map_err(|_| "The browser did not answer.".to_owned())?
    }

    fn app(&self, call: AppCall) -> Result<String, String> {
        let store = self
            .store
            .as_ref()
            .ok_or("There is no connected profile.")?;
        let action = match call {
            AppCall::Server {
                id,
                tool,
                arguments,
            } => Action::CallMcp {
                id,
                tool,
                arguments,
            },
        };
        match action.perform(store)? {
            Output::Data { text, .. } => Ok(text),
            Output::Rows(_) => Err("The tool returned no data.".into()),
        }
    }
}

#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod tests;
