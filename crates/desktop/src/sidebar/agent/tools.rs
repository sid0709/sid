mod browser_data;
mod site;

use std::{collections::HashMap, sync::mpsc::Sender};

use engine_cef::PageRequest;
use serde_json::Value;
use sid_harness::{conduct::RunTools, ports::ToolPort, resource::ResourceKind, tools::Tool};

use super::Event;
use crate::{
    clock::{self, CurrentTime},
    private_data::{RecordKind, Store},
    services::{Action, Output},
};

pub(super) struct Tools {
    store: Option<Store>,
    targets: HashMap<String, Target>,
    /// When the task these tools are for began, which the clock tool says along with the time.
    began: CurrentTime,
    /// The window, which asks the page in view for the site tools (`site.rs`).
    site: Option<Sender<Event>>,
    /// The window, which answers the browser data tools from the profile (`browser_data.rs`).
    browser: Option<Sender<Event>>,
}

enum Target {
    Google(String, &'static str),
    Mcp(String, String),
    /// The computer's clock (`getCurrentTime`).
    Clock,
    /// The site of the page in view, through its own requests: what its scripts asked of it, a read, a request of the run's own.
    SiteRequests,
    SiteRead,
    SiteCall,
    /// The person's history, their bookmarks, and a bookmark to add (`browser_data.rs`).
    History,
    Bookmarks,
    AddBookmark,
}

/// Whether a run has the tools of a connected app, or of a server the person added. The computer's
/// clock, which every run has, is not one of them: a request that only needs the clock is no
/// request about the person's apps, and has no plan of stages that apps carry out.
pub(super) fn has_connected(tools: &[Tool]) -> bool {
    tools.iter().any(|tool| {
        tool.id != clock::TOOL_ID
            && ![
                site::REQUESTS,
                site::READ,
                site::CALL,
                browser_data::HISTORY,
                browser_data::BOOKMARKS,
                browser_data::ADD_BOOKMARK,
            ]
            .contains(&tool.id.as_str())
    })
}

impl Tools {
    pub(super) fn catalog(store: Option<Store>) -> Result<(Self, Vec<Tool>), String> {
        let mut tools = Self {
            store,
            targets: HashMap::new(),
            began: clock::get_current_time(),
            site: None,
            browser: None,
        };
        let mut catalog = Vec::new();
        let Some(store) = &tools.store else {
            return Ok((tools, catalog));
        };
        for row in store.summaries()? {
            match row.kind {
                RecordKind::Google => {
                    for (scope, service, label, description) in [
                        (
                            "Gmail",
                            "gmail",
                            "Gmail",
                            "Read the recent inbox messages, the newest first, as many as 500: who each is from, when, the subject and the start of what it says. Takes no arguments.",
                        ),
                        (
                            "Calendar",
                            "calendar",
                            "Google Calendar",
                            "Read the upcoming calendar events, the soonest first, as many as 2,500: when each starts and what it is called. Takes no arguments.",
                        ),
                    ] {
                        if row.detail.split(" · ").any(|value| value == scope) {
                            let id = format!("{service}-{}", row.id);
                            let title = format!("{label} · {}", row.title);
                            tools
                                .targets
                                .insert(id.clone(), Target::Google(row.id.clone(), service));
                            catalog.push(Tool {
                                id,
                                title,
                                description: description.into(),
                                kind: ResourceKind::App,
                                reaches: Vec::new(),
                            });
                        }
                    }
                }
                RecordKind::Mcp if row.enabled => {
                    for (index, name) in row.tools.into_iter().enumerate() {
                        let id = format!("mcp-{}-{index}", row.id);
                        let title = format!("{} · {name}", row.title);
                        let mut description = format!("Call {name} with an object of arguments.");
                        if let Some(details) = row.tool_details.get(&name) {
                            if !details.description.is_empty() {
                                description.push_str(&format!(" {}", details.description));
                            }
                            if let Some(schema) = &details.input_schema {
                                description.push_str(&format!(" Input schema: {schema}"));
                            }
                        }
                        tools
                            .targets
                            .insert(id.clone(), Target::Mcp(row.id.clone(), name.clone()));
                        catalog.push(Tool {
                            id,
                            title,
                            description,
                            kind: ResourceKind::Mcp,
                            reaches: Vec::new(),
                        });
                    }
                }
                _ => {}
            }
        }
        Ok((tools, catalog))
    }
}

impl Tools {
    /// The computer's clock as a tool, which every run is given: the date and the time of day, and
    /// how long the task has run. It reads nothing of the person's and changes nothing, so a call
    /// is never put to them to allow.
    pub(super) fn with_clock(&mut self) -> Tool {
        self.targets
            .insert(clock::TOOL_ID.to_owned(), Target::Clock);
        Tool {
            id: clock::TOOL_ID.to_owned(),
            // In English, as the titles of the other tools are: the model reads it. The panel says it
            // in the person's language where it shows what the run did (`events.rs`).
            title: "Current time".to_owned(),
            description: clock::TOOL_DESCRIPTION.to_owned(),
            kind: ResourceKind::App,
            reaches: Vec::new(),
        }
    }
}

impl Tools {
    /// The tools of the site of the page in view, which every run with a browser is given (`site.rs`): `events` reaches the page.
    pub(super) fn with_site(&mut self, events: Sender<Event>) -> Vec<Tool> {
        self.site = Some(events);
        for (id, target) in [
            (site::REQUESTS, Target::SiteRequests),
            (site::READ, Target::SiteRead),
            (site::CALL, Target::SiteCall),
        ] {
            self.targets.insert(id.to_owned(), target);
        }
        site::catalog()
    }
}

impl Tools {
    /// The person's own browser data, which every run of a window that keeps it is given
    /// (`browser_data.rs`): `events` reaches the window. None in a window that keeps nothing.
    pub(super) fn with_browser(&mut self, events: Sender<Event>) -> Vec<Tool> {
        if self.store.is_none() {
            return Vec::new();
        }
        self.browser = Some(events);
        for (id, target) in [
            (browser_data::HISTORY, Target::History),
            (browser_data::BOOKMARKS, Target::Bookmarks),
            (browser_data::ADD_BOOKMARK, Target::AddBookmark),
        ] {
            self.targets.insert(id.to_owned(), target);
        }
        browser_data::catalog()
    }
}

/// What the harness's conductor asks of the tools: which of a run's are a connected app's.
impl RunTools for Tools {
    fn connected(&self, tools: &[Tool]) -> bool {
        has_connected(tools)
    }
}

impl ToolPort for Tools {
    fn approved_read(&self, tool: &Tool) -> bool {
        // The clock and the site's reads read nothing the person has not opened; a request that may change something, or a call of a
        // connected app or server, asks first.
        // The person's history and bookmarks are read without asking too: they asked for the
        // agent to reach them.
        matches!(
            self.targets.get(&tool.id),
            Some(
                Target::Clock
                    | Target::SiteRequests
                    | Target::SiteRead
                    | Target::History
                    | Target::Bookmarks
            )
        )
    }

    fn writes(&self, tool: &Tool) -> bool {
        // A request of the run's own may change the site: it is the one the request is asked about once, at the start, when it writes.
        // A bookmark changes the person's bookmarks, and is asked about too.
        matches!(
            self.targets.get(&tool.id),
            Some(Target::SiteCall | Target::AddBookmark)
        )
    }

    fn refusal(&self, tool: &Tool, arguments: &Value) -> Option<String> {
        // A request of the run's own to another site than the page in view's is refused by the page: the run is told so before the
        // person is asked to allow it, not after.
        let events = self.site.as_ref()?;
        matches!(
            self.targets.get(&tool.id),
            Some(Target::SiteRead | Target::SiteCall)
        )
        .then(|| site::refusal(events, arguments))
        .flatten()
    }

    fn call(&self, tool: &Tool, arguments: Value) -> Result<String, String> {
        if let Some(Target::Clock) = self.targets.get(&tool.id) {
            // It takes no arguments, and whatever the model sends with the call is left unread.
            return Ok(clock::tool_answer(Some(&self.began)));
        }
        if let Some(target @ (Target::SiteRequests | Target::SiteRead | Target::SiteCall)) =
            self.targets.get(&tool.id)
        {
            let events = self
                .site
                .as_ref()
                .ok_or("The page in view is unavailable to this run.")?;
            return match target {
                Target::SiteRequests => {
                    let id = arguments["id"].as_str().map(str::to_owned);
                    let listed = site::ask(events, PageRequest::Traffic(id))?;
                    serde_json::to_string_pretty(&listed).map_err(|error| error.to_string())
                }
                target => {
                    let spec = site::spec(&arguments, matches!(target, Target::SiteRead))?;
                    site::present_call(&site::ask(events, PageRequest::SiteCall(spec))?)
                }
            };
        }
        if let Some(Target::History | Target::Bookmarks | Target::AddBookmark) =
            self.targets.get(&tool.id)
        {
            let events = self
                .browser
                .as_ref()
                .ok_or("The browser is unavailable to this run.")?;
            return browser_data::ask(events, browser_data::request(&tool.id, &arguments)?);
        }
        let store = self
            .store
            .as_ref()
            .ok_or("There is no connected profile.")?;
        let action = match self.targets.get(&tool.id) {
            Some(Target::Google(id, service)) => {
                if !arguments.as_object().is_some_and(|data| data.is_empty()) {
                    return Err("This Google tool takes no arguments.".into());
                }
                Action::GoogleData {
                    id: id.clone(),
                    service: (*service).into(),
                }
            }
            Some(Target::Mcp(id, name)) => Action::CallMcp {
                id: id.clone(),
                tool: name.clone(),
                arguments,
            },
            Some(
                Target::Clock
                | Target::SiteRequests
                | Target::SiteRead
                | Target::SiteCall
                | Target::History
                | Target::Bookmarks
                | Target::AddBookmark,
            )
            | None => {
                return Err("The tool is unavailable in this run.".into());
            }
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
