//! A window that hosts a scheduled task's run. The run has a tab of its own, opened behind the
//! tab the person is on and parked out of sight; its page is a map and the run reads, scrolls and
//! follows links by itself. What could change a page waits for the person in Settings, where they
//! can Allow it once, Skip it or Stop the task; a notification says when one waits.
//!
//! A window hosts one scheduled run at a time, only while no Full Agent mission is going and
//! never in a private window. The run stops when it leaves the task's sites, and when it needs the
//! person for anything the approvals do not cover (a captcha, a page that will not load).

use std::{
    collections::HashSet,
    sync::mpsc::{Receiver, Sender, TryRecvError},
};

use browser_core::{
    Approval, Moment, NEW_TAB, RunRecord, RunStatus, Schedule, TabId, address_allowed, web_address,
};
use engine_cef::Viewport;
use gpui::{Context, Window};
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;
use crate::{
    agent_settings::AgentHub,
    locale::t,
    sidebar::agent::{Command, Event, Request, Run, Started},
};

/// Why a window could not start a scheduled run.
pub(crate) enum StartError {
    /// It cannot take one now: the app tries another window, or this one a moment later.
    Busy,
    /// The run cannot start at all (no model key, say): the occurrence is kept as a failure.
    Failed(String),
}

/// How a waiting action is answered.
enum Slot {
    /// An action of the browser thread, which waits on this line.
    Browser(Sender<bool>),
    /// A question of the harness about something that cannot be taken back (`Command::Answer`).
    Question(String),
}

struct Waiting {
    id: String,
    slot: Slot,
}

/// A scheduled run this window hosts.
pub(super) struct Hosted {
    schedule: String,
    title: String,
    sites: Vec<String>,
    /// Names the run in the state file: the task and the occurrence.
    record: String,
    folder: String,
    tab: TabId,
    run: Run,
    asks: Receiver<Request>,
    waiting: Vec<Waiting>,
    /// Questions of the harness already seen, so that each is kept once.
    questions: HashSet<String>,
    steps: Vec<String>,
    counter: u32,
    /// Set when the page could not be parked: the run ends with it.
    failure: Option<String>,
}

pub(super) struct ScheduledRunView<'a> {
    pub(super) tab: TabId,
    pub(super) title: &'a str,
    pub(super) step: &'a str,
    pub(super) waiting: bool,
    pub(super) elapsed: u64,
}

/// What the person is told when a run ends for what the approvals do not cover.
const NEEDS_YOU: &str = "The task needs you";

impl BrowserWindow {
    /// Whether this window can take a scheduled run now.
    pub(crate) fn can_host_scheduled(&self) -> bool {
        !self.closing
            && self.profile_id.is_some()
            && self.uses_ai()
            && self.runs.scheduled.is_none()
            && self.run_slot_available()
            && !self.private_lock.locked()
    }

    /// Starts a scheduled task's run in a tab of its own, behind the one in front.
    pub(crate) fn start_scheduled(
        &mut self,
        task: &Schedule,
        occurrence: Moment,
        now: Moment,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<RunRecord, StartError> {
        if !self.can_host_scheduled() {
            return Err(StartError::Busy);
        }
        let front = self.tabs.active().map(|tab| tab.id);
        let tab = self.tabs.open(NEW_TAB.into());
        if let Some(front) = front {
            self.tabs.activate(front);
        }
        let started = Run::start_unattended(
            tab,
            &task.prompt,
            task.sites.clone(),
            cx.global::<AgentHub>(),
            &self.profile.preferences,
        );
        match started {
            Ok(Started {
                run, asks, folder, ..
            }) => {
                let record = RunRecord::started(&task.id, &task.title(), occurrence, now);
                self.runs.scheduled = Some(Hosted {
                    schedule: task.id.clone(),
                    title: task.title(),
                    sites: task.sites.clone(),
                    record: record.id.clone(),
                    folder,
                    tab,
                    run,
                    asks,
                    waiting: Vec::new(),
                    questions: HashSet::new(),
                    steps: Vec::new(),
                    counter: 0,
                    failure: None,
                });
                cx.notify();
                Ok(record)
            }
            Err(error) => {
                self.tabs.close(tab);
                Err(StartError::Failed(error))
            }
        }
    }

    /// A page the scheduled run's tab opened (a link that opens a tab, a popup): it is followed in
    /// the tab when the run just clicked, and refused otherwise, and never opened beside the tab the
    /// person is looking at. False when the page is not the run's.
    pub(super) fn scheduled_popup(
        &mut self,
        opener: TabId,
        popup: Option<TabId>,
        address: &str,
    ) -> bool {
        let Some(hosted) = &self.runs.scheduled else {
            return false;
        };
        if hosted.tab != opener {
            return false;
        }
        let followed = hosted.run.follows_popup(opener);
        if let Some(popup) = popup {
            self.engine.refuse_popup(popup);
        }
        if followed
            && address_allowed(&hosted.sites, address)
            && let Some(address) = web_address(address)
        {
            self.engine
                .command(opener, browser_core::NavigationCommand::Load(address));
        }
        true
    }

    /// The tab of the scheduled run, which stays loaded while it works.
    pub(super) fn scheduled_tab(&self) -> Option<TabId> {
        self.runs.scheduled.as_ref().map(|hosted| hosted.tab)
    }

    pub(super) fn scheduled_run_view(&self) -> Option<ScheduledRunView<'_>> {
        let run = self.runs.scheduled.as_ref()?;
        Some(ScheduledRunView {
            tab: run.tab,
            title: &run.title,
            step: run.steps.last().map_or("", String::as_str),
            waiting: !run.waiting.is_empty(),
            elapsed: run.run.elapsed(),
        })
    }

    /// Parks the run's page out of the window so that it works while another tab is in front.
    /// True when it is parked, so that the background slot is left as it is.
    pub(super) fn park_scheduled(&mut self, window: &mut Window) -> bool {
        let Some(hosted) = &self.runs.scheduled else {
            return false;
        };
        let tab = hosted.tab;
        let Some(item) = self.tabs.iter().find(|item| item.id == tab) else {
            return false;
        };
        // The person went to the tab to watch: it is shown as any tab is.
        if self.tabs.active().is_some_and(|active| active.id == tab) {
            return false;
        }
        if item.address == NEW_TAB && !self.engine.has_page(tab) {
            return true;
        }
        let address = item.address.clone();
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return false;
        };
        let viewport = self.viewport.bounds().unwrap_or_else(|| {
            let size = window.viewport_size();
            Viewport {
                x: 0,
                y: 0,
                width: (size.width.to_f64() as i32).max(1),
                height: (size.height.to_f64() as i32).max(1),
                scale: window.scale_factor(),
            }
        });
        if let Err(error) = self
            .engine
            .prepare_background(tab, &address, parent, viewport)
            && let Some(hosted) = &mut self.runs.scheduled
        {
            hosted.failure = Some(error.to_string());
        }
        true
    }

    /// Carries the run on: what the person decided, what the run asks, what it reports.
    pub(super) fn poll_scheduled(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut hosted) = self.runs.scheduled.take() else {
            return;
        };
        let Some(profile) = self.profile_id else {
            self.runs.scheduled = Some(hosted);
            return;
        };
        if let Some(reason) = hosted.failure.take() {
            self.finish_scheduled(hosted, (RunStatus::Failed, reason), window, cx);
            return;
        }
        if self.closing || !self.uses_ai() || !self.tabs.iter().any(|tab| tab.id == hosted.tab) {
            let reason = t("Stopped by you.").to_owned();
            self.finish_scheduled(hosted, (RunStatus::Stopped, reason), window, cx);
            return;
        }
        if crate::app::schedules::take_stop(cx, profile, &hosted.record) {
            let reason = t("Stopped by you.").to_owned();
            self.finish_scheduled(hosted, (RunStatus::Stopped, reason), window, cx);
            return;
        }
        // The page left the task's sites: the run ends there.
        let outside = self
            .tabs
            .iter()
            .find(|item| item.id == hosted.tab)
            .filter(|item| {
                web_address(&item.address).is_some()
                    && !address_allowed(&hosted.sites, &item.address)
            })
            .map(|item| item.address.clone());
        if let Some(address) = outside {
            let reason = crate::locale::phrase(
                "The task went to a page outside its sites ({}), so it was stopped.",
                &[&address],
            );
            self.finish_scheduled(hosted, (RunStatus::Stopped, reason), window, cx);
            return;
        }
        // What the person decided meanwhile.
        let ids: Vec<String> = hosted
            .waiting
            .iter()
            .map(|waiting| waiting.id.clone())
            .collect();
        if !ids.is_empty() {
            for (id, allow) in crate::app::schedules::take_decisions(cx, profile, &ids) {
                if let Some(at) = hosted.waiting.iter().position(|waiting| waiting.id == id) {
                    let waiting = hosted.waiting.remove(at);
                    match waiting.slot {
                        Slot::Browser(reply) => {
                            let _ = reply.send(allow);
                        }
                        Slot::Question(question) => {
                            let _ = hosted.run.send(Command::Answer {
                                id: question,
                                text: if allow { "Yes" } else { "No" }.into(),
                                allow: Some(allow),
                            });
                        }
                    }
                    crate::app::schedules::answered(cx, profile, &id, &hosted.record);
                }
            }
        }
        // What the run asks of the person.
        loop {
            match hosted.asks.try_recv() {
                Ok(request) => {
                    let id = self.next_approval(&mut hosted);
                    let approval = Approval {
                        id: id.clone(),
                        run: hosted.record.clone(),
                        schedule: hosted.schedule.clone(),
                        title: hosted.title.clone(),
                        what: request.ask.words().into(),
                        detail: request.detail,
                        page: request.page,
                        asked: crate::app::schedules::now(),
                    };
                    if crate::app::schedules::ask(cx, profile, approval) {
                        hosted.waiting.push(Waiting {
                            id,
                            slot: Slot::Browser(request.reply),
                        });
                    } else {
                        // Too many wait already: this one is refused, and the run goes on.
                        let _ = request.reply.send(false);
                    }
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        // What the run reports.
        while let Ok(event) = hosted.run.events.try_recv() {
            let Some(event) = hosted
                .run
                .dispatch(event, &mut self.engine, &mut self.tabs, false)
            else {
                continue;
            };
            match event {
                Event::Progress(text) | Event::Action(text) => note(&mut hosted, &text),
                Event::Note(line) => note(&mut hosted, &line.text),
                Event::Question(question) => {
                    if !hosted.questions.insert(question.id.clone()) {
                        continue;
                    }
                    if question.needs_decision() && !question.tool {
                        let id = self.next_approval(&mut hosted);
                        let approval = Approval {
                            id: id.clone(),
                            run: hosted.record.clone(),
                            schedule: hosted.schedule.clone(),
                            title: hosted.title.clone(),
                            what: "Agree to something that cannot be taken back".into(),
                            detail: question.text.clone(),
                            page: hosted.run.visited().last().cloned().unwrap_or_default(),
                            asked: crate::app::schedules::now(),
                        };
                        if crate::app::schedules::ask(cx, profile, approval) {
                            hosted.waiting.push(Waiting {
                                id,
                                slot: Slot::Question(question.id.clone()),
                            });
                        } else {
                            let _ = hosted.run.send(Command::Answer {
                                id: question.id.clone(),
                                text: "No".into(),
                                allow: Some(false),
                            });
                        }
                    } else {
                        // A question for a detail of the person's: nobody is there to answer it.
                        let _ = hosted.run.send(Command::Skip(question.id.clone()));
                    }
                }
                Event::Paused(message) | Event::Awaiting(message) => {
                    // The run waits for the person to decide something above, or it needs them
                    // for what no approval covers: it ends there.
                    if hosted.waiting.is_empty() {
                        let reason = format!("{}: {message}", t(NEEDS_YOU));
                        self.finish_scheduled(hosted, (RunStatus::Stopped, reason), window, cx);
                        return;
                    }
                }
                Event::Finished(result) => {
                    let ending = match result {
                        Ok(text) => (RunStatus::Completed, text),
                        Err(reason) if reason == "Stopped." => {
                            (RunStatus::Stopped, t("Stopped by you.").to_owned())
                        }
                        Err(reason) => (RunStatus::Failed, reason),
                    };
                    self.finish_scheduled(hosted, ending, window, cx);
                    return;
                }
                _ => {}
            }
        }
        if let Some(item) = self.tabs.iter().find(|item| item.id == hosted.tab) {
            let address = item.address.clone();
            hosted.run.note_visit(hosted.tab, &address);
        }
        self.runs.scheduled = Some(hosted);
    }

    fn next_approval(&self, hosted: &mut Hosted) -> String {
        hosted.counter += 1;
        format!("{}#{}", hosted.record, hosted.counter)
    }

    /// The run is over: its tab goes, and the app keeps what it found and tells the person.
    fn finish_scheduled(
        &mut self,
        hosted: Hosted,
        ending: (RunStatus, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (status, summary) = ending;
        let Hosted {
            tab,
            run,
            record,
            steps,
            folder,
            waiting,
            ..
        } = hosted;
        let links = run.visited().to_vec();
        run.cleanup(&mut self.engine);
        // What waited for a yes gets a no, so that no thread keeps waiting.
        for waiting in waiting {
            if let Slot::Browser(reply) = waiting.slot {
                let _ = reply.send(false);
            }
        }
        self.engine.release_background(tab);
        if let Some(profile) = self.profile_id {
            crate::app::schedules::finished(
                cx, profile, &record, status, &summary, &steps, &links, &folder,
            );
        }
        self.close_tabs(&[tab], window, cx);
        cx.notify();
    }
}

fn note(hosted: &mut Hosted, line: &str) {
    let line = line.trim();
    if !line.is_empty()
        && hosted.steps.last().is_none_or(|last| last != line)
        && hosted.steps.len() < 200
    {
        hosted.steps.push(line.to_owned());
    }
}
