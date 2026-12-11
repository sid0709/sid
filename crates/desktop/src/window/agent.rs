use std::sync::mpsc::TryRecvError;

use agent_home::{LiveQuestion, LiveQuestionKind, LiveRequest, ResourceInfo};
use browser_core::NEW_TAB;
use gpui::{Context, Window};
use memory_vault::asks::{self, Answered, Reply};
use sid_harness::resource::{MemoryUse, ResourceKey, ResourceKind};

use crate::{
    agent_settings::AgentHub,
    sidebar::agent::{self, Command, DraftNote, Event, Run},
};

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn refresh_agent_resources(&mut self, cx: &mut Context<Self>) {
        self.refresh_agent_memories(cx);
        if let Some(home) = &self.agent {
            let catalog = agent::resource_catalog(&self.profile.preferences, self.private_store());
            home.update(cx, |home, cx| home.set_resource_catalog(false, catalog, cx));
        }
    }

    pub(super) fn refresh_agent_memories(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.agent.clone() else {
            return;
        };
        let mut catalog = Vec::new();
        if let Some(vault) = self.profile_vault(cx) {
            catalog.extend(
                vault
                    .read(cx)
                    .store()
                    .entries()
                    .iter()
                    .filter(|entry| !entry.private)
                    .map(|entry| {
                        let (id, description) = if entry.is_file() {
                            (format!("file:{}", entry.id), "File in Memory Vault")
                        } else {
                            (MemoryUse::field_id(&entry.id), "Note in Memory Vault")
                        };
                        ResourceInfo {
                            key: ResourceKey {
                                kind: ResourceKind::Memory,
                                id,
                            },
                            title: entry.path.clone(),
                            description: description.into(),
                        }
                    }),
            );
        }
        home.update(cx, |home, cx| home.set_resource_catalog(true, catalog, cx));
    }

    pub(super) fn handle_full_agent(
        &mut self,
        request: &LiveRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing {
            return;
        }
        let command = match request {
            LiveRequest::Start { goal, .. } => {
                if self.full_run.is_some() {
                    return;
                }
                if !self.run_slot_available() {
                    if let Some(home) = &self.agent {
                        let note =
                            crate::locale::t("All background run slots are in use.").to_owned();
                        home.update(cx, |home, cx| home.live_note(note, cx));
                    }
                    return;
                }
                // Start in a blank tab so an unrelated open page is not shared with the model.
                let existing = self
                    .tabs
                    .active()
                    .filter(|tab| {
                        tab.address == NEW_TAB
                            && !self.background_run_owns(tab.id)
                            && !self.sidebar.owns_tab(tab.id)
                    })
                    .map(|tab| tab.id);
                let tab = existing.unwrap_or_else(|| self.tabs.open(NEW_TAB.into()));
                let kit = self.vault_kit(cx);
                match Run::start(
                    tab,
                    goal.clone(),
                    self.full_chat.clone(),
                    cx.global::<AgentHub>(),
                    &self.profile,
                    self.private_store(),
                    kit,
                ) {
                    Ok(mut run) => {
                        run.group_tabs(&mut self.tabs);
                        self.full_run = Some(run);
                        self.selection_changed(window, cx);
                    }
                    Err(error) => {
                        if existing.is_none() {
                            self.change_tabs(|tabs| tabs.close(tab));
                        }
                        self.finish_full_agent(Err(error), window, cx);
                    }
                }
                return;
            }
            LiveRequest::Message(text) => Command::Message(text.clone()),
            LiveRequest::Answer { id, text, allow } => Command::Answer {
                id: id.clone(),
                text: text.clone(),
                allow: *allow,
            },
            LiveRequest::Continue => Command::Continue,
            LiveRequest::Detail {
                message,
                id,
                about,
                question,
                text,
                private,
            } => match self.keep_full_answer(*message, id, about, question, text, *private, cx) {
                Some(command) => command,
                None => return,
            },
            LiveRequest::Skip(id) => Command::Skip(id.clone()),
            LiveRequest::Keep { title, text } => {
                if let Some(vault) = self.profile_vault(cx) {
                    vault.update(cx, |vault, cx| {
                        vault.change(cx, |store| store.add_answer(title, text));
                    });
                }
                return;
            }
            LiveRequest::Fact { question, yes } => {
                Command::Message(self.keep_full_fact(question, *yes, cx))
            }
            LiveRequest::Stop => {
                if self.full_run.is_some() {
                    self.finish_full_agent(Err("Stopped.".into()), window, cx);
                }
                return;
            }
        };
        if let Some(run) = &self.full_run
            && run.send(command).is_err()
        {
            self.finish_full_agent(
                Err("Sid’s connection to the task closed.".into()),
                window,
                cx,
            );
        }
    }

    /// Keeps the answer to a mission's question for a detail in the vault, and says what the run
    /// is told of it; nothing when the question stays open.
    #[allow(clippy::too_many_arguments)]
    fn keep_full_answer(
        &mut self,
        message: usize,
        id: &str,
        about: &str,
        question: &str,
        text: &str,
        private: bool,
        cx: &mut Context<Self>,
    ) -> Option<Command> {
        let home = self.agent.clone()?;
        if !home.read(cx).live_detail_open(message) {
            return None;
        }
        let kept = match self.profile_vault(cx) {
            Some(vault) => vault.update(cx, |vault, cx| {
                vault.change(cx, |store| {
                    store.answer_detail(about, question, text, private)
                })
            }),
            None => asks::answer_unkept(about, question, text, private),
        };
        let Answered { said, reply, .. } = match kept {
            Ok(answered) => answered?,
            Err(note) => {
                home.update(cx, |home, cx| home.live_note(note.into(), cx));
                return None;
            }
        };
        home.update(cx, |home, cx| home.live_detail_answered(message, said, cx));
        let id = id.to_owned();
        Some(match reply {
            Reply::Text(text) => Command::Answer {
                id,
                text,
                allow: None,
            },
            Reply::Private { key, label, value } => Command::Private {
                id,
                key,
                label,
                value,
            },
        })
    }

    /// Keeps a mission's Yes or No, and says what goes on with its task.
    fn keep_full_fact(&mut self, question: &str, yes: bool, cx: &mut Context<Self>) -> String {
        let Some(vault) = self.profile_vault(cx) else {
            return asks::fact_message(question, yes);
        };
        let fact = vault.update(cx, |vault, cx| {
            vault.change(cx, |store| store.answer_fact(question, yes))
        });
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| home.live_note(fact.saved, cx));
        }
        fact.message
    }

    pub(super) fn poll_full_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The mission goes on in its tab when the person goes to another one: it sees its page
        // only while the browser shows it, and leaves the tab in front where it is otherwise.
        let active = self.tabs.active().map(|tab| tab.id);
        let (visible, in_background) = match &self.full_run {
            Some(run) => {
                let front = active == Some(run.tab);
                (!self.full_agent && front, !self.full_agent && !front)
            }
            None => (false, false),
        };
        if let Some(run) = &mut self.full_run {
            run.set_in_background(in_background);
        }
        while let Some(run) = &mut self.full_run {
            let event = match run.events.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.finish_full_agent(
                        Err("Sid’s connection to the task closed.".into()),
                        window,
                        cx,
                    );
                    break;
                }
            };
            let Some(event) = run.dispatch(event, &mut self.engine, &mut self.tabs, visible) else {
                continue;
            };
            match event {
                Event::TabChanged => self.selection_changed(window, cx),
                Event::TabPreload(tab, address) => {
                    self.preload_agent_tab(tab, &address, window, cx)
                }
                Event::ResearchPreload(pages) => {
                    for (tab, address) in pages {
                        self.preload_link(tab, &address, window);
                    }
                }
                Event::Progress(text) | Event::Action(text) => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_progress(text, cx));
                    }
                }
                Event::Note(note) => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_progress(note.text, cx));
                    }
                }
                Event::Draft(DraftNote::Checking { answer, .. }) => {
                    if let Some(home) = &self.agent {
                        let text = format!(
                            "A web search drafted an answer, being checked on the page: {answer}"
                        );
                        home.update(cx, |home, cx| home.live_progress(text, cx));
                    }
                }
                Event::Draft(_) => {}
                Event::Resources(events) => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_resources(events, cx));
                    }
                }
                Event::Plan(plan) => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_plan(plan, cx));
                    }
                }
                Event::Question(question) => {
                    let kind = if question.tool {
                        LiveQuestionKind::ToolPermission
                    } else if question.needs_decision() {
                        LiveQuestionKind::Permission
                    } else if !question.about.is_empty() {
                        LiveQuestionKind::Detail {
                            about: question.about,
                            private: question.private,
                        }
                    } else if question.private {
                        LiveQuestionKind::Private
                    } else {
                        LiveQuestionKind::Reply
                    };
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| {
                            home.live_question(
                                LiveQuestion {
                                    id: question.id,
                                    text: question.text,
                                    choices: question.options,
                                    kind,
                                },
                                cx,
                            )
                        });
                    }
                }
                Event::Paused(message) => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_paused(message, cx));
                    }
                }
                Event::Awaiting(_) => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_awaiting(cx));
                    }
                }
                Event::Resumed => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_resumed(cx));
                    }
                }
                Event::Proposals(proposals) => {
                    if self.keeps_vault()
                        && let Some(home) = &self.agent
                    {
                        let headline = asks::offer(proposals.len());
                        let answers = proposals
                            .into_iter()
                            .map(|proposal| (proposal.title, proposal.text))
                            .collect();
                        home.update(cx, |home, cx| home.live_offer(headline, answers, cx));
                    }
                }
                Event::Fact(question) => {
                    let kept = self.keeps_vault();
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_fact(question, kept, cx));
                    }
                }
                Event::Picture(picture) => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| {
                            home.live_picture(picture.image, picture.path, cx)
                        });
                    }
                }
                Event::Finished(result) => {
                    self.finish_full_agent(result, window, cx);
                    break;
                }
                // A slow model call. The sidebar shows this in its header. The mission
                // already says what it is doing, and this must not abort the app.
                Event::Status(_) => {}
                Event::BrowserData(ask, reply) => self.answer_browser_data(ask, reply),
                // The run answers the browser's requests itself (`Run::dispatch`). An event that
                // nothing here shows yet is logged: it is no reason to take the browser down.
                other => engine_cef::diagnostic(
                    "agent",
                    &format!(
                        "the Full Agent does not show the run event {}",
                        other.name()
                    ),
                ),
            }
        }
    }

    pub(super) fn finish_full_agent(
        &mut self,
        result: Result<String, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(run) = self.full_run.take() {
            let elapsed = run.elapsed();
            let tab = run.tab;
            run.cleanup(&mut self.engine, &mut self.tabs);
            self.engine.release_background(tab);
            let outcome = match &result {
                Ok(_) => browser_core::RunOutcome::Completed,
                Err(reason) if reason == "Stopped." => browser_core::RunOutcome::Stopped,
                Err(_) => browser_core::RunOutcome::Failed,
            };
            self.record_agent_run(true, outcome, elapsed);
        }
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| {
                home.live_finished(result, cx);
                if self.full_agent {
                    home.focus_live_prompt(window, cx);
                }
            });
        }
        cx.notify();
    }
}
