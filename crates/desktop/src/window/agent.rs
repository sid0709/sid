use std::sync::mpsc::TryRecvError;

use agent_home::{LiveQuestion, LiveQuestionKind, LiveRequest};
use browser_core::NEW_TAB;
use gpui::{Context, Window};

use crate::{
    app,
    sidebar::agent::{Command, Event, Run},
};

use super::BrowserWindow;

impl BrowserWindow {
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
            LiveRequest::Start { goal, conversation } => {
                if self.full_run.is_some() {
                    return;
                }
                // Start in a blank tab so an unrelated open page is not shared with the model.
                let existing = self
                    .tabs
                    .active()
                    .filter(|tab| tab.address == NEW_TAB)
                    .map(|tab| tab.id);
                let tab = existing.unwrap_or_else(|| self.tabs.open(NEW_TAB.into()));
                match Run::start(
                    tab,
                    goal.clone(),
                    conversation.clone(),
                    &app::agent_config_path(cx),
                ) {
                    Ok(run) => {
                        self.full_run = Some(run);
                        self.selection_changed(window, cx);
                    }
                    Err(error) => {
                        if existing.is_none() {
                            self.tabs.close(tab);
                        }
                        self.finish_full_agent(Err(error), cx);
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
            LiveRequest::Stop => {
                if self.full_run.is_some() {
                    self.finish_full_agent(Err("Stopped.".into()), cx);
                }
                return;
            }
        };
        if let Some(run) = &self.full_run
            && run.send(command).is_err()
        {
            self.finish_full_agent(Err("Sid’s connection to the task closed.".into()), cx);
        }
    }

    pub(super) fn poll_full_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(run) = &mut self.full_run {
            if self.tabs.active().is_none_or(|tab| tab.id != run.tab) {
                self.finish_full_agent(
                    Err("The mission stopped when the active tab changed.".into()),
                    cx,
                );
                break;
            }
            let event = match run.events.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.finish_full_agent(Err("Sid’s connection to the task closed.".into()), cx);
                    break;
                }
            };
            let Some(event) =
                run.dispatch(event, &mut self.engine, &mut self.tabs, !self.full_agent)
            else {
                continue;
            };
            match event {
                Event::TabChanged => self.selection_changed(window, cx),
                Event::Progress(text) | Event::Action(text) => {
                    if let Some(home) = &self.agent {
                        home.update(cx, |home, cx| home.live_progress(text, cx));
                    }
                }
                Event::Question(question) => {
                    let kind = if question.allows.is_some() || question.vault.is_some() {
                        LiveQuestionKind::Permission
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
                Event::Finished(result) => {
                    self.finish_full_agent(result, cx);
                    break;
                }
                _ => unreachable!("browser events are handled by the run"),
            }
        }
    }

    pub(super) fn finish_full_agent(
        &mut self,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(run) = self.full_run.take() {
            run.cleanup(&mut self.engine);
        }
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| home.live_finished(result, cx));
        }
        cx.notify();
    }
}
