use std::sync::mpsc;

use gpui::{Context, Window};

use super::{Entry, Event, ask, sources};
use crate::window::BrowserWindow;

impl BrowserWindow {
    /// Hears the runs of the window's chats. The panel shows the chat of the tab in front; its run
    /// sees its page when that page is in front. The runs of other tabs' chats go on out of sight,
    /// whatever tab the person goes to, and their chats hear them.
    pub(crate) fn poll_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_active_chat(cx);
        if let Some(tab_id) = self.sidebar.run.as_ref().map(|run| run.tab) {
            let visible =
                !self.full_agent && self.tabs.active().is_some_and(|tab| tab.id == tab_id);
            self.poll_chat_run(visible, window, cx);
        }
        for serial in self.sidebar.parked_runs() {
            self.with_chat(serial, |browser| browser.poll_chat_run(false, window, cx));
        }
    }

    /// Hears the run of the chat on screen, whose page is in front when `visible`. This is the one
    /// place a run of the panel's chats is heard: when the chat is the Full Agent's mission, the
    /// Full Agent is shown each event too (`full_view.rs`).
    fn poll_chat_run(&mut self, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(run) = &mut self.sidebar.run {
            run.set_in_background(!visible);
        }
        let full = self.shows_in_full_agent();
        let mut updated = false;
        while let Some(run) = &mut self.sidebar.run {
            let event = match run.events.try_recv() {
                Ok(event) => event,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.stop_agent(crate::locale::t("Sid’s connection to the task closed."), cx);
                    break;
                }
            };
            let Some(event) = run.dispatch(event, &mut self.engine, &mut self.tabs, visible) else {
                continue;
            };
            // What the run said is a change of the chat's mission first (`mission.rs`).
            self.record_run_event(&event);
            if full {
                self.show_in_full_agent(&event, window, cx);
            }
            match event {
                Event::TabChanged => self.selection_changed(window, cx),
                Event::TabPreload(tab, address) => {
                    self.preload_agent_tab(tab, &address, window, cx);
                }
                Event::ResearchPreload(pages) => {
                    for (tab, address) in pages {
                        self.preload_link(tab, &address, window);
                    }
                }
                Event::Progress(message) | Event::Action(message) => {
                    self.sidebar.append(Entry::Activity(message));
                    updated = true;
                }
                Event::Resources(events) => {
                    for event in events.into_iter().filter(|event| event.purpose.is_none()) {
                        let title = if event.id == crate::clock::TOOL_ID {
                            crate::locale::t("Current time").to_owned()
                        } else {
                            event.title.clone()
                        };
                        self.sidebar.append(Entry::Activity(format!(
                            "{} · {}",
                            title,
                            match event.status {
                                sid_harness::resource::ResourceStatus::Opened =>
                                    crate::locale::t("Opened"),
                                sid_harness::resource::ResourceStatus::Started =>
                                    crate::locale::t("Running"),
                                sid_harness::resource::ResourceStatus::Succeeded =>
                                    crate::locale::t("Succeeded"),
                                sid_harness::resource::ResourceStatus::Failed =>
                                    crate::locale::t("Failed"),
                            }
                        )));
                        updated = true;
                    }
                }
                Event::Plan(_) => {}
                Event::Status(status) => {
                    if self.sidebar.status != status {
                        self.sidebar.status = status;
                        updated = true;
                    }
                }
                Event::Question(question) if ask::asks_detail(&question) => {
                    updated |= self.sidebar.add_ask(question, cx);
                }
                Event::Question(question) => {
                    if !self
                        .sidebar
                        .questions
                        .iter()
                        .any(|item| item.id == question.id)
                    {
                        self.sidebar.questions.push(question);
                        self.sidebar.scroll.scroll_to_bottom();
                        updated = true;
                    }
                }
                Event::Awaiting(question) => {
                    self.sidebar.await_answer(&question);
                    updated = true;
                }
                Event::Resumed => {
                    self.sidebar.waiting = false;
                    self.sidebar.awaiting = false;
                    updated = true;
                }
                Event::Proposals(proposals) => {
                    // A window with no vault keeps nothing, and is offered nothing to keep.
                    if self.keeps_vault() {
                        self.sidebar.add_offer(proposals);
                        updated = true;
                    }
                }
                Event::Fact(question) => {
                    self.sidebar.add_fact(question);
                    updated = true;
                }
                Event::Paused(message) => {
                    self.sidebar.waiting = true;
                    self.sidebar.awaiting = false;
                    if !message.is_empty() {
                        self.sidebar.append(Entry::Reply(message));
                    }
                    updated = true;
                }
                Event::Picture(picture) => {
                    self.sidebar.append(Entry::Picture(picture));
                    updated = true;
                }
                Event::Note(note) => {
                    self.sidebar.append(Entry::Note {
                        text: note.text,
                        detail: note.detail,
                    });
                    updated = true;
                }
                Event::Draft(note) => {
                    self.sidebar.show_draft(note);
                    updated = true;
                }
                Event::Finished(result) => {
                    let sources = self
                        .sidebar
                        .run
                        .as_ref()
                        .filter(|_| result.is_ok())
                        .map(|run| sources::labelled(run.visited(), &self.tabs))
                        .unwrap_or_default();
                    if let Some(run) = &self.sidebar.run {
                        let outcome = if result.is_ok() {
                            browser_core::RunOutcome::Completed
                        } else {
                            browser_core::RunOutcome::Failed
                        };
                        self.record_agent_run(full, outcome, run.elapsed());
                    }
                    let done = result.is_ok();
                    let message = result.unwrap_or_else(|error| error);
                    let confirmed = self.sidebar.confirmed.take().filter(|_| done);
                    self.sidebar.cleanup(&mut self.engine, &mut self.tabs);
                    if confirmed.is_some_and(|index| self.sidebar.confirm_draft(index, &message)) {
                        // The page holds the answer already shown: it is not told again.
                    } else if !matches!(self.sidebar.transcript.last(), Some(Entry::Reply(previous) | Entry::Activity(previous)) if previous == &message)
                    {
                        self.sidebar.append(Entry::Reply(message));
                    }
                    if !sources.is_empty() {
                        self.sidebar.append(Entry::Sources(sources));
                    }
                    self.sidebar.end_task(if done {
                        super::timer::How::Done
                    } else {
                        super::timer::How::Failed
                    });
                    // The run's lines are in the chat's thread now, whether or not an answer
                    // was added above.
                    self.sidebar.keep();
                    updated = true;
                }
                Event::BrowserData(ask, reply) => self.answer_browser_data(ask, reply),
                // The run answers the browser's requests itself (`Run::dispatch`). An event that
                // nothing here shows yet is logged: it is no reason to take the browser down.
                other => engine_cef::diagnostic(
                    "agent",
                    &format!(
                        "the agent panel does not show the run event {}",
                        other.name()
                    ),
                ),
            }
        }
        if updated {
            cx.notify();
        }
    }
}
