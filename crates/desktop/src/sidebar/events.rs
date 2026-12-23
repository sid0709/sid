use std::sync::mpsc;

use browser_core::TabId;
use gpui::{App, Context, Entity, Window};
use sid_harness::{mission::Change, resource::ResourceStatus};

use super::{Entry, Event, Sidebar, agent::Picture, ask, entry::Work, mission::shown_said, timer};
use crate::{address_bar::AddressBar, locale::t, window::BrowserWindow};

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
    /// place a run of the panel's chats is heard. What the window does for a run (its tabs, its
    /// pages, the person's browser data) is done here; everything else the run says is a change of
    /// the chat's mission, which both views draw (`show_change`).
    fn poll_chat_run(&mut self, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(run) = &mut self.sidebar.run {
            run.set_in_background(!visible);
        }
        let full = self.shows_in_full_agent();
        while let Some(run) = &mut self.sidebar.run {
            let event = match run.events.try_recv() {
                Ok(event) => event,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.stop_agent(t("Sid’s connection to the task closed."), cx);
                    break;
                }
            };
            let front = self.tabs.active().map(|tab| tab.id);
            let Some(event) = run.dispatch(event, &mut self.engine, &mut self.tabs, visible) else {
                continue;
            };
            if let Some(event) = self.answer_run(event, visible, front, window, cx) {
                self.hear(event, full, window, cx);
            }
        }
        self.poll_parts(window, cx);
    }

    /// Hears the parts of the task of the run on screen that are worked on beside each other, each in a tab of its own
    /// (`agent/parts.rs`). They only ask here: what they do and how they end is told by the run that gave them out.
    fn poll_parts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        loop {
            let front = self.tabs.active().map(|tab| tab.id);
            let looked_at = front.filter(|_| !self.full_agent);
            let Some(run) = &mut self.sidebar.run else {
                return;
            };
            let heard = run.hear_parts(looked_at, &mut self.engine, &mut self.tabs);
            let Some((event, visible)) = heard else {
                return;
            };
            self.answer_run(event, visible, front, window, cx);
        }
    }

    /// Does what a run asks of the window for its tabs, its pages and the person's browser data. What the run says instead
    /// is given back. `visible`: its page is the one in front; `front` was in front before it asked.
    fn answer_run(
        &mut self,
        event: Event,
        visible: bool,
        front: Option<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Event> {
        match event {
            Event::TabChanged => self.run_changed_tabs(visible, front, window, cx),
            Event::TabPreload(tab, address) => {
                self.preload_link(tab, &address, window);
                self.run_changed_tabs(visible, front, window, cx);
            }
            Event::ResearchPreload(pages) => {
                for (tab, address) in pages {
                    self.prepare_research_page(tab, &address, window);
                }
            }
            Event::BrowserData(ask, reply) => self.answer_browser_data(ask, reply, cx),
            event => return Some(event),
        }
        None
    }

    /// The tabs of a run are others now. Behind the tab the person looks at, that is seen in the strip alone: nothing they
    /// have open over their page is closed for it.
    fn run_changed_tabs(
        &mut self,
        visible: bool,
        front: Option<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if visible || self.tabs.active().map(|tab| tab.id) != front {
            self.selection_changed(window, cx);
        } else {
            cx.notify();
        }
    }

    /// What the run said, as a change of the chat's mission shown in both views. A finished run
    /// then lets go of its pages.
    fn hear(&mut self, event: Event, full: bool, window: &mut Window, cx: &mut Context<Self>) {
        let finished = matches!(event, Event::Finished(_));
        // The run's tab as its last look saw it: Full Agent's mission card shows it, and nothing
        // records it.
        if let Event::Preview(image) = event {
            if full {
                self.keep_full_preview(image, window);
            }
            return;
        }
        // Where the run moved its cursor on the tab: Full Agent draws it over the tab's picture.
        if let Event::Cursor(point) = event {
            if full {
                self.keep_full_cursor(point);
            }
            return;
        }
        // A picture is shown from the file the change names; its image is kept for the views.
        if let Event::Shown(picture) = &event {
            self.sidebar
                .pictures
                .insert(picture.path.clone(), picture.image.clone());
        }
        // The change has the words of a line alone: what the line is goes beside it.
        self.sidebar.telling = Work::of(&event);
        match self.record_run_event(&event) {
            Some(change) => self.show_change(&change, cx),
            // The run answers the browser's requests itself (`Run::dispatch`). An event that is no
            // change of a mission yet is logged: it is no reason to take the browser down.
            None => engine_cef::diagnostic(
                "agent",
                &format!("no view shows the run event {}", event.name()),
            ),
        }
        self.sidebar.telling = None;
        if finished {
            self.remember_after_run(cx);
            self.sidebar.cleanup(&mut self.engine, &mut self.tabs);
            if full {
                self.focus_full_prompt(window, cx);
            }
        }
    }

    /// Shows a change of the chat's mission in the panel's chat, as the panel has shown a run.
    pub(super) fn show_in_panel(&mut self, change: &Change, cx: &mut Context<Self>) {
        if let Some(field) = self.sidebar.show(change, cx) {
            // Send can be pressed once something is typed.
            cx.observe(&field, |_, _, cx| cx.notify()).detach();
        }
    }
}

impl Sidebar {
    /// What a change of the chat's mission leaves in the chat: its lines, its questions, and what it waits for. The box
    /// of a new question for a detail is given back, for the window to watch.
    pub(super) fn show(&mut self, change: &Change, cx: &mut App) -> Option<Entity<AddressBar>> {
        let sidebar = self;
        match change {
            Change::Begun { goal } => sidebar.append(Entry::User(goal.clone())),
            Change::Said { text } => {
                sidebar.append(Entry::User(text.clone()));
                sidebar.told();
            }
            // A line no run told is one of the window's own, as a run begins.
            Change::Step { text } => sidebar.append(Entry::Worked {
                text: text.clone(),
                kind: sidebar.telling.clone().unwrap_or(Work::Start),
            }),
            Change::Note { text, detail } => sidebar.append(Entry::Note {
                text: text.clone(),
                detail: detail.clone(),
            }),
            Change::Status { status } => sidebar.status.clone_from(status),
            Change::Resources { events } => {
                for event in events.iter().filter(|event| event.purpose.is_none()) {
                    let title = if event.id == crate::clock::TOOL_ID {
                        t("Current time").to_owned()
                    } else {
                        event.title.clone()
                    };
                    let status = match event.status {
                        ResourceStatus::Opened => t("Opened"),
                        ResourceStatus::Started => t("Running"),
                        ResourceStatus::Succeeded => t("Succeeded"),
                        ResourceStatus::Failed => t("Failed"),
                    };
                    sidebar.append(Entry::Worked {
                        text: format!("{title} · {status}"),
                        kind: Work::Used {
                            resource: event.kind,
                            title,
                            status: event.status,
                        },
                    });
                }
            }
            Change::Plan { plan } => sidebar.timer.plan(plan),
            Change::Asked { question } if ask::asks_detail(question) => {
                return sidebar.add_ask(question.clone(), cx);
            }
            Change::Asked { question } => {
                if !sidebar.questions.iter().any(|item| item.id == question.id) {
                    sidebar.questions.push(question.clone());
                    sidebar.scroll.to_end();
                }
            }
            Change::Awaiting { ask } => sidebar.await_answer(&ask.id),
            Change::Answered { ask, said, card } => {
                sidebar.questions.retain(|question| question.id != ask.id);
                sidebar.ask_answered(ask, card);
                sidebar.append(Entry::User(shown_said(said)));
                sidebar.told();
            }
            Change::Skipped { ask } => sidebar.ask_skipped(ask),
            Change::Handoff { message } => {
                sidebar.waiting = true;
                sidebar.awaiting = false;
                sidebar.scroll.to_end();
                if !message.is_empty() {
                    sidebar.append(Entry::Reply(message.clone()));
                }
            }
            Change::Resumed => sidebar.told(),
            Change::Remembered { memories } => sidebar.append(Entry::Remembered(memories.clone())),
            Change::Forgotten { memory } => sidebar.forgotten(memory),
            Change::TakenOver => sidebar.append(Entry::Activity(
                t("You have the tab. Sid waits until you give it back.").into(),
            )),
            Change::GivenBack => {
                sidebar.append(Entry::Activity(t("You gave the tab back to Sid.").into()));
            }
            Change::Offered { proposals } => sidebar.add_offer(proposals.clone()),
            Change::Kept { offer, kept } => sidebar.offer_kept(offer, *kept),
            Change::Fact { question } => sidebar.add_fact(question.clone()),
            Change::FactAnswered {
                question, saved, ..
            } => sidebar.fact_pressed(question, saved),
            Change::Picture { path } => {
                if let Some(image) = sidebar.pictures.get(path).cloned() {
                    let path = path.clone();
                    sidebar.append(Entry::Picture(Picture { image, path }));
                }
            }
            Change::Crew { crew } => sidebar.append(Entry::Crew {
                crew: crew.clone(),
                open: false,
            }),
            Change::Piece { id, piece } => sidebar.piece(*id, piece),
            Change::Given { files, alone } => sidebar.append(Entry::Given {
                files: files.clone(),
                alone: *alone,
            }),
            Change::File { file } => sidebar.file_made(file),
            Change::Draft { note } => sidebar.show_draft(note),
            Change::Finished {
                answered,
                text,
                sources,
            } => {
                let confirmed = sidebar.confirmed.take().filter(|_| *answered);
                sidebar.end_run();
                if confirmed.is_some_and(|index| sidebar.confirm_draft(index, text)) {
                    // The page holds the answer already shown: it is not told again.
                } else if !matches!(sidebar.transcript.last(), Some(Entry::Reply(previous) | Entry::Activity(previous) | Entry::Worked { text: previous, .. }) if previous == text)
                {
                    sidebar.append(Entry::Reply(text.clone()));
                }
                if !sources.is_empty() {
                    let sources = sources
                        .iter()
                        .map(|source| (source.label.clone(), source.url.clone()))
                        .collect();
                    sidebar.append(Entry::Sources(sources));
                }
                sidebar.files_under(text);
                sidebar.end_task(if *answered {
                    timer::How::Done
                } else {
                    timer::How::Failed
                });
                // The run's lines are in the chat's thread now, whether or not an answer was
                // added above.
                sidebar.keep();
            }
            // A stop says so itself, where it stops the run (`Sidebar::stop`).
            Change::Stopped { .. } => {}
        }
        None
    }
}
