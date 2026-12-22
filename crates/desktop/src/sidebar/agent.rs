mod answers;
mod browser;
mod chat;
mod conduct;
mod decisions;
mod event;
mod execution;
mod guard;
mod host;
pub(crate) mod input;
mod options;
mod pictures;
mod scheduled;
mod sight;
mod site_pages;
mod tabs;
mod talk;
#[cfg(test)]
mod tests;
mod tools;

pub(crate) use browser::Request;
pub(crate) use chat::Chat;
pub(crate) use event::{DataAsk, Event, tab_state, teller};
pub(crate) use options::{keeping_clients, on_by_default, skills_on};
pub(crate) use pictures::{Picture, Preview, preview};
pub(crate) use scheduled::Started;
pub(crate) use sid_harness::mission::{RunCommand, Told};
pub(crate) use talk::Picked;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SendError, Sender},
    },
    thread,
    time::Instant,
};

use browser_core::{BrowserPreferences, TabId, Tabs};
use engine_cef::{Engine, PageReply, PageRequest};
use serde_json::{Value, json};
use sid_harness::browse::Hand;

use crate::{agent_settings::AgentHub, vault::Kit};

/// A question about something picked on a page, answered with no page opened.
pub(crate) fn ask_picked(
    hub: &AgentHub,
    chat: &Chat,
    picked: &Picked,
    prompt: &str,
    language: &str,
) -> Result<String, String> {
    conduct::ask_picked(hub, chat, picked, prompt, language)
}

pub(crate) struct Run {
    pub tab: TabId,
    tab_set: Option<tabs::RunTabs>,
    research: Vec<(TabId, String)>,
    /// The pages of the sites its skills reach, out of sight (`site_pages.rs`).
    site_pages: site_pages::SitePages,
    started: Instant,
    cursor_world: Option<i64>,
    pressed_mouse: Option<Value>,
    last_input: Option<Instant>,
    load_failure: Option<String>,
    navigating: bool,
    /// The web pages the run's tab went to, oldest first, for the answer's sources.
    visited: Vec<String>,
    /// The person is not looking at the run's page: what it does with its tabs leaves the tab in
    /// front where it is.
    in_background: bool,
    /// The run pictures its page while it is parked out of sight (`sight.rs`).
    sees_parked: bool,
    pub events: Receiver<Event>,
    commands: Sender<RunCommand>,
    cancelled: Arc<AtomicBool>,
    /// The person's hand on the run's tab: the run waits while they have it.
    hand: Hand,
}

impl Run {
    pub(crate) fn start(
        tab: TabId,
        goal: String,
        chat: Chat,
        hub: &AgentHub,
        profile: &browser_core::Profile,
        store: Option<crate::private_data::Store>,
        kit: Receiver<Kit>,
        full: bool,
    ) -> Result<Self, String> {
        let hub = hub.clone();
        let preferences = profile.preferences.clone();
        let (events, events_rx) = mpsc::channel();
        let (commands, commands_rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let hand = Hand::default();
        let browser_hand = hand.clone();
        thread::Builder::new()
            .name("sid-agent".into())
            .spawn(move || {
                // A window with no vault, or one that closed meanwhile, hands out nothing.
                let kit = kit.recv().unwrap_or_default();
                let result = if stop.load(Ordering::Acquire) {
                    Err("Stopped.".into())
                } else {
                    guard::guarded(|| {
                        let job = job(&hub, goal, chat, &preferences, store.clone(), &kit, &events)?;
                        let lines = conduct::Lines {
                            teller: teller(&events),
                            commands: commands_rx,
                            cancelled: stop.clone(),
                            host: Box::new(host::TabHost {
                                events: events.clone(),
                                cancelled: stop.clone(),
                                kit,
                                gate: None,
                                view: if full { "full" } else { "sidebar" },
                                hand: Some(browser_hand),
                            }),
                            on_call: Some(crate::agent_settings::stop_calls_with),
                        };
                        conduct::conduct(job, &lines)
                    })
                };
                let _ = events.send(Event::Finished(result));
            })
            .map_err(|err| crate::locale::phrase("Could not start the agent: {}", &[&err]))?;
        Ok(Self {
            tab,
            tab_set: Some(tabs::RunTabs::new(tab)),
            research: Vec::new(),
            site_pages: site_pages::SitePages::default(),
            started: Instant::now(),
            cursor_world: None,
            pressed_mouse: None,
            last_input: None,
            load_failure: None,
            navigating: false,
            visited: Vec::new(),
            in_background: false,
            sees_parked: true,
            events: events_rx,
            commands,
            cancelled,
            hand,
        })
    }

    pub(crate) fn hand(&self) -> &Hand {
        &self.hand
    }

    /// Puts the tabs the run works in into a tab group of its own while it works (`tabs.rs`).
    pub(crate) fn group_tabs(&mut self, tabs: &mut Tabs) {
        if let Some(set) = &mut self.tab_set {
            set.start_group(tabs);
        }
    }

    /// Whether the person is looking at another page than the run's, as the window last saw.
    pub(crate) fn set_in_background(&mut self, in_background: bool) {
        self.in_background = in_background;
    }

    pub(crate) fn elapsed(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    pub(crate) fn send(&self, command: RunCommand) -> Result<(), SendError<RunCommand>> {
        self.commands.send(command)
    }

    pub(crate) fn follows_popup(&self, source: TabId) -> bool {
        source == self.tab
            && self
                .last_input
                .is_some_and(|at| at.elapsed().as_millis() < 650)
    }

    /// Ends the run's hold on its pages. Tabs the run opened and never typed into are closed; the
    /// original tab, and any tab with input in it, stay open for the person.
    pub(crate) fn cleanup(mut self, engine: &mut Engine, tabs: &mut Tabs) {
        self.cancelled.store(true, Ordering::Release);
        self.close_research(engine);
        self.site_pages.close(engine);
        if let Some(mut mouse) = self.pressed_mouse.take() {
            mouse["type"] = json!("mouseReleased");
            mouse["buttons"] = json!(0);
            engine.agent_request(self.tab, PageRequest::Mouse(mouse), mpsc::channel().0);
        }
        if let Some(world) = self.cursor_world {
            engine.agent_request(
                self.tab,
                PageRequest::Cursor(world, None),
                mpsc::channel().0,
            );
            // The page's file pickers open again for the person.
            engine.agent_request(
                self.tab,
                PageRequest::InterceptFiles(false),
                mpsc::channel().0,
            );
        }
        let Some(mut set) = self.tab_set.take() else {
            return;
        };
        // The run's tabs leave its group, back to the groups they were in.
        set.release_group(tabs);
        let closing = set.drain_temporary();
        if closing.is_empty() {
            return;
        }
        if tabs.active().is_some_and(|tab| closing.contains(&tab.id)) {
            tabs.activate_any(set.root());
        }
        for id in closing {
            tabs.detach(id);
            engine.close(id);
            if !engine.has_page(id) {
                engine.set_container(id, None);
            }
        }
    }

    pub(crate) fn report_load_failure(&mut self, tab: TabId, reason: &str) {
        if self.tab == tab {
            self.load_failure = Some(reason.to_owned());
        }
    }

    /// Keeps a web page the run's tab went to.
    pub(crate) fn note_visit(&mut self, tab: TabId, address: &str) {
        if self.owns(tab) {
            super::sources::remember(&mut self.visited, address);
        }
    }

    pub(crate) fn owns(&self, tab: TabId) -> bool {
        self.tab == tab || self.tab_set.as_ref().is_some_and(|set| set.contains(tab))
    }

    pub(crate) fn research_owns(&self, tab: TabId) -> bool {
        self.research.iter().any(|(id, _)| *id == tab) || self.site_pages.owns(tab)
    }

    fn close_research(&mut self, engine: &mut Engine) {
        for (tab, _) in self.research.drain(..) {
            engine.close(tab);
            if !engine.has_page(tab) {
                engine.set_container(tab, None);
            }
        }
    }

    pub(crate) fn visited(&self) -> &[String] {
        &self.visited
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

/// The same enabled skills and connection metadata that a mission is offered.
pub(crate) fn resource_catalog(
    preferences: &BrowserPreferences,
    store: Option<crate::private_data::Store>,
) -> Vec<agent_home::ResourceInfo> {
    use sid_harness::resource::{ResourceKey, ResourceKind};

    let tools = tools::catalog(store).unwrap_or_default();
    let tools = tools.into_iter().map(|tool| agent_home::ResourceInfo {
        key: ResourceKey {
            kind: tool.kind,
            id: tool.id,
        },
        title: tool.title,
        description: tool
            .description
            .split(" Input schema:")
            .next()
            .unwrap_or_default()
            .to_owned(),
    });
    let skills = options::enabled_skills(preferences).map(|skill| agent_home::ResourceInfo {
        title: sid_harness::skill::title(&skill.name),
        key: ResourceKey {
            kind: ResourceKind::Skill,
            id: skill.name,
        },
        description: skill.description,
    });
    tools.chain(skills).collect()
}

/// What a run is begun with: the key, the person's choices and what their profile lets Sid use.
fn job(
    hub: &AgentHub,
    goal: String,
    chat: Chat,
    preferences: &BrowserPreferences,
    store: Option<crate::private_data::Store>,
    kit: &Kit,
    events: &Sender<Event>,
) -> Result<conduct::Job, String> {
    let mut options = options::run_options(hub.provider()?, hub.settings(), preferences, &kit.run);
    options::keep_in(&mut options, kit);
    // A window that keeps nothing keeps no yes either.
    let grants = store.is_some().then(|| hub.root().join("grants.json"));
    let (mut tools, mut catalog) = tools::toolbox(store, events)?;
    // The computer's clock is a tool of every run: the date and the time of day are read from it,
    // not guessed.
    let clock = tools.with_clock();
    catalog.push(clock);
    // The site of the page in view, through its own requests, whatever the site (`tools::site`).
    catalog.extend(tools.with_site());
    // The person's history and bookmarks, from the window (`tools::browser_data`).
    catalog.extend(tools.with_browser());
    Ok(conduct::Job {
        goal,
        chat,
        options,
        tools: Box::new(tools),
        catalog,
        runs: hub.runs_folder(),
        grants,
        files: kit.run.resources.clone(),
    })
}
