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
mod parts;
mod pictures;
mod scheduled;
mod sight;
mod site_pages;
mod tabs;
mod talk;
#[cfg(test)]
mod tests;
mod tools;
mod workshop;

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
    time::{Duration, Instant},
};

use browser_core::{BrowserPreferences, TabId, Tabs};
use engine_cef::{Engine, PageReply, PageRequest};
use serde_json::{Value, json};
use sid_harness::{browse::Hand, mission::PieceId};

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
    /// The parts of its task at work beside each other, each in a tab of its own (`parts.rs`).
    parts: Vec<parts::Part>,
    /// The tabs parts left open for the person, each with the piece of the task it is of.
    kept: Vec<(PieceId, TabId)>,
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
        workshop::get_ready();
        thread::Builder::new()
            .name("sid-agent".into())
            .spawn(move || {
                // A window with no vault, or one that closed meanwhile, hands out nothing.
                let kit = kit.recv().unwrap_or_default();
                let parts = Some(host::Parts {
                    store: store.clone(),
                    carried: parts::carried(),
                });
                let result = if stop.load(Ordering::Acquire) {
                    Err("Stopped.".into())
                } else {
                    guard::guarded(|| {
                        let job = job(&hub, goal, chat, &preferences, store, &kit, &events)?;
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
                                parts,
                                looked_at: true,
                            }),
                            on_call: Some(crate::agent_settings::stop_calls_with),
                        };
                        conduct::conduct(job, &lines)
                    })
                };
                let _ = events.send(Event::Finished(result));
            })
            .map_err(|err| crate::locale::phrase("Could not start the agent: {}", &[&err]))?;
        Ok(Self::on(tab, events_rx, commands, cancelled, hand))
    }

    /// A run that works in `tab` and in tabs it opens: heard on `events`, told through `commands`, stopped by `cancelled`,
    /// and held while the person has it in `hand`.
    pub(super) fn on(
        tab: TabId,
        events: Receiver<Event>,
        commands: Sender<RunCommand>,
        cancelled: Arc<AtomicBool>,
        hand: Hand,
    ) -> Self {
        Self {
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
            events,
            commands,
            cancelled,
            hand,
            parts: Vec::new(),
            kept: Vec::new(),
        }
    }

    /// The person takes the run's tabs, those of its parts as well: it waits in each until they give them back.
    pub(crate) fn take(&self) {
        self.hand.take();
        self.part_runs().for_each(Self::take);
    }

    pub(crate) fn give_back(&self) {
        self.hand.give_back();
        self.part_runs().for_each(Self::give_back);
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
        self.acted_on(source, Duration::from_millis(650))
    }

    fn acted_on(&self, page: TabId, within: Duration) -> bool {
        page == self.tab && self.last_input.is_some_and(|at| at.elapsed() < within)
    }

    /// Whether what the run did on the page of `source` made it open a window of its own, which the run then goes to
    /// (`goes_to_window`): the page may have asked its server first.
    pub(crate) fn opened_window(&self, source: TabId) -> bool {
        self.tab_set.is_some() && self.acted_on(source, Duration::from_secs(5))
    }

    /// Whether a part of its task just made the page of `source` open a popup.
    pub(crate) fn part_follows_popup(&self, source: TabId) -> bool {
        self.part_runs().any(|run| run.follows_popup(source))
    }

    /// Ends the run's hold on its pages. Tabs the run opened and never typed into are closed; the
    /// original tab, and any tab with input in it, stay open for the person. The tabs its parts left
    /// open are given back.
    pub(crate) fn cleanup(mut self, engine: &mut Engine, tabs: &mut Tabs) -> Vec<(PieceId, TabId)> {
        self.let_go(engine);
        self.stop_parts(engine, tabs);
        let kept = std::mem::take(&mut self.kept);
        let Some(mut set) = self.tab_set.take() else {
            return kept;
        };
        // The run's tabs leave its group, back to the groups they were in.
        set.release_group(tabs);
        let closing = set.drain_temporary();
        if tabs.active().is_some_and(|tab| closing.contains(&tab.id)) {
            tabs.activate_any(set.root());
        }
        for id in closing {
            tabs.detach(id);
            site_pages::close(engine, id);
        }
        kept
    }

    /// Stops the run, and lets go of the pages it holds, the pointer and what it held open.
    fn let_go(&mut self, engine: &mut Engine) {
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
    }

    pub(crate) fn report_load_failure(&mut self, tab: TabId, reason: &str) {
        if self.tab == tab {
            self.load_failure = Some(reason.to_owned());
        }
        for part in self.part_runs_mut() {
            part.report_load_failure(tab, reason);
        }
    }

    /// Keeps a web page the run went to, itself or in a part of its task.
    pub(crate) fn note_visit(&mut self, tab: TabId, address: &str) {
        if self.owns(tab) {
            super::sources::remember(&mut self.visited, address);
        }
    }

    /// Whether the run itself works in `tab`, not a part of its task.
    fn works_in(&self, tab: TabId) -> bool {
        self.tab == tab || self.tab_set.as_ref().is_some_and(|set| set.contains(tab))
    }

    /// Whether `tab` is the run's: one it works in, one a part of its task works in, or one a part left open.
    pub(crate) fn owns(&self, tab: TabId) -> bool {
        self.works_in(tab)
            || self.part_runs().any(|run| run.owns(tab))
            || self.kept.iter().any(|(_, kept)| *kept == tab)
    }

    /// The page the run works on, and the one of each part of its task.
    pub(crate) fn pages(&self) -> impl Iterator<Item = TabId> {
        std::iter::once(self.tab).chain(self.part_runs().map(|run| run.tab))
    }

    pub(crate) fn research_owns(&self, tab: TabId) -> bool {
        self.research.iter().any(|(id, _)| *id == tab)
            || self.site_pages.owns(tab)
            || self.part_runs().any(|run| run.research_owns(tab))
    }

    fn close_research(&mut self, engine: &mut Engine) {
        for (tab, _) in self.research.drain(..) {
            site_pages::close(engine, tab);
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
    let (tools, catalog) = tools::of_a_run(store, events)?;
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
