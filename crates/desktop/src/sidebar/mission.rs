//! The panel's chats as missions of the harness (docs/agent-core.md, H1.3). Each chat has a mission in the window's
//! `MissionHost`. What its run does is recorded there as changes, by one translation (`record_run_event`). What the
//! person does in either view, the panel or the Full Agent, goes through the harness's one rule
//! (`sid_harness::mission::intend`) before the run is told anything (`act_on_mission`). Until H1.4 the views still
//! draw their own lines; the changes an intent makes are shown in the panel's here.

use gpui::{Context, Entity};
use memory_vault::asks::{self, Answered, Reply};
use sid_harness::mission::{
    AskAnswer, AskId, Change, DetailReply, DraftNote as Drafting, Effects, Intent, KeptDetail,
    KeptFact, MissionVault, Refusal, RunCommand, Source,
};

use super::{
    Command, Entry,
    agent::{DraftNote, Event},
    sources,
};
use crate::{
    locale::{phrase, t},
    vault::ProfileVault,
    window::BrowserWindow,
};

/// What an intent came to, with what the view needs to say of it.
pub(super) struct Acted {
    pub effects: Effects,
    /// What the vault said when it could not keep an answer, in words the locale knows.
    pub vault_note: Option<&'static str>,
    /// Whether the run the intent began, when it began one, took the task.
    pub began: Option<bool>,
}

impl BrowserWindow {
    /// Records what the run of the chat on screen said as a change of its mission. Requests of the window (tabs,
    /// pages, browser data) are no change of the mission.
    pub(super) fn record_run_event(&mut self, event: &Event) {
        if let Some(change) = self.change_of(event) {
            let mission = self.sidebar.mission.clone();
            self.sidebar.missions.record(&mission, change);
        }
    }

    fn change_of(&self, event: &Event) -> Option<Change> {
        Some(match event {
            Event::Progress(text) | Event::Action(text) => Change::Step { text: text.clone() },
            Event::Note(note) => Change::Note {
                text: note.text.clone(),
                detail: note.detail.clone(),
            },
            Event::Status(status) => Change::Status {
                status: status.clone(),
            },
            Event::Resources(events) => Change::Resources {
                events: events.clone(),
            },
            Event::Plan(plan) => Change::Plan { plan: plan.clone() },
            Event::Question(question) => Change::Asked {
                question: question.clone(),
            },
            Event::Awaiting(id) => Change::Awaiting {
                ask: AskId {
                    leg: self.sidebar.leg(),
                    id: id.clone(),
                },
            },
            Event::Resumed => Change::Resumed,
            Event::Paused(message) => Change::Handoff {
                message: message.clone(),
            },
            // A window with no vault keeps nothing, and is offered nothing to keep.
            Event::Proposals(proposals) if self.keeps_vault() => Change::Offered {
                proposals: proposals.clone(),
            },
            Event::Fact(question) => Change::Fact {
                question: question.clone(),
            },
            Event::Picture(picture) => Change::Picture {
                path: picture.path.clone(),
            },
            Event::Draft(note) => Change::Draft {
                note: drafting(note),
            },
            Event::Finished(result) => {
                let sources = match (result, &self.sidebar.run) {
                    (Ok(_), Some(run)) => sources::labelled(run.visited(), &self.tabs),
                    _ => Vec::new(),
                };
                Change::Finished {
                    answered: result.is_ok(),
                    text: result.clone().unwrap_or_else(|error| error),
                    sources: sources
                        .into_iter()
                        .map(|(label, url)| Source { label, url })
                        .collect(),
                }
            }
            _ => return None,
        })
    }

    /// What the person did in either view, decided by the harness's one rule for the chat on screen, shown in the
    /// panel's lines and carried out: the run is told, or a run begins or stops.
    pub(super) fn act_on_mission(&mut self, intent: Intent, cx: &mut Context<Self>) -> Acted {
        let asked = match &intent {
            Intent::Answer { ask, .. } => Some(ask.clone()),
            _ => None,
        };
        let vault = self.profile_vault(cx);
        let mut kept = Kept {
            vault,
            cx,
            note: None,
        };
        let mission = self.sidebar.mission.clone();
        let effects = self
            .sidebar
            .missions
            .intend(&mission, intent, &mut kept)
            .unwrap_or_default();
        let vault_note = kept.note;
        self.show_effects(&effects, cx);
        if let (Some(Refusal::Vault { .. }), Some(ask), Some(note)) =
            (&effects.refused, &asked, vault_note)
        {
            self.sidebar.ask_note(ask, note);
        }
        for command in effects.commands.iter().cloned() {
            if !self.tell_agent(command_of(command), cx) {
                break;
            }
        }
        let began = effects.begin.clone().map(|goal| {
            self.tabs
                .active()
                .map(|tab| tab.id)
                .is_some_and(|tab| self.begin_agent_run(tab, goal, cx))
        });
        if effects.stop {
            self.stop_agent(t("Stopped."), cx);
        }
        cx.notify();
        Acted {
            effects,
            vault_note,
            began,
        }
    }

    /// Shows in the panel's lines and cards what an intent changed, as the panel showed it before.
    fn show_effects(&mut self, effects: &Effects, cx: &mut Context<Self>) {
        for change in &effects.changes {
            match change {
                Change::Said { text } => {
                    self.sidebar.append(Entry::User(text.clone()));
                    self.sidebar.told();
                }
                Change::Answered { ask, said, card } => {
                    self.sidebar
                        .questions
                        .retain(|question| question.id != ask.id);
                    self.sidebar.ask_answered(ask, card);
                    self.sidebar.append(Entry::User(shown_said(said)));
                    self.sidebar.told();
                }
                Change::Skipped { ask } => self.sidebar.ask_skipped(ask),
                Change::FactAnswered {
                    question, saved, ..
                } => self.sidebar.fact_pressed(question, saved),
                Change::Kept { offer, kept } => self.sidebar.offer_kept(offer, *kept),
                Change::Resumed => self.sidebar.told(),
                _ => {}
            }
        }
        let note = match &effects.refused {
            Some(Refusal::UseDecision) => {
                Some(t("Use the approval buttons to answer Sid’s request."))
            }
            Some(Refusal::EnterOnPage) => Some(t(
                "Enter this private value on the page itself, then choose Continue.",
            )),
            _ => None,
        };
        if let Some(note) = note {
            self.sidebar.append(Entry::Activity(note.into()));
        }
        cx.notify();
    }
}

/// What the person said, as the chat shows it. What the vault says of an answer given privately names its title:
/// Sid's words are the rest, in the person's language.
pub(super) fn shown_said(said: &str) -> String {
    match said.strip_suffix(": given privately") {
        Some(title) => phrase("{}: given privately", &[&title]),
        None => said.to_owned(),
    }
}

/// The run's command for the harness's.
fn command_of(command: RunCommand) -> Command {
    match command {
        RunCommand::Message { text } => Command::Message(text),
        RunCommand::Answer { id, text, allow } => Command::Answer { id, text, allow },
        RunCommand::Skip { id } => Command::Skip(id),
        RunCommand::Private {
            id,
            key,
            label,
            value,
        } => Command::Private {
            id,
            key,
            label,
            value,
        },
        RunCommand::Continue => Command::Continue,
    }
}

fn drafting(note: &DraftNote) -> Drafting {
    match note {
        DraftNote::Writing(answer) => Drafting::Writing {
            answer: answer.clone(),
        },
        DraftNote::Withdrawn => Drafting::Withdrawn,
        DraftNote::Checking { answer, url, title } => Drafting::Checking {
            answer: answer.clone(),
            url: url.clone(),
            title: title.clone(),
        },
        DraftNote::Settled { checked } => Drafting::Settled { checked: *checked },
    }
}

/// The person's vault as a mission needs it: the profile's, or none, which keeps nothing.
struct Kept<'a, 'b> {
    vault: Option<Entity<ProfileVault>>,
    cx: &'a mut Context<'b, BrowserWindow>,
    /// What the vault last said when it could not keep an answer.
    note: Option<&'static str>,
}

impl MissionVault for Kept<'_, '_> {
    fn answer_detail(
        &mut self,
        about: &str,
        question: &str,
        text: &str,
        private: bool,
    ) -> Result<Option<KeptDetail>, String> {
        let kept = match &self.vault {
            Some(vault) => vault.update(self.cx, |vault, cx| {
                vault.change(cx, |store| {
                    store.answer_detail(about, question, text, private)
                })
            }),
            None => asks::answer_unkept(about, question, text, private),
        };
        match kept {
            Ok(Some(Answered {
                card,
                said,
                reply,
                follow_up,
            })) => {
                let reply = match reply {
                    Reply::Text(text) => DetailReply::Text { text },
                    Reply::Private { key, label, value } => {
                        DetailReply::Private { key, label, value }
                    }
                };
                Ok(Some(KeptDetail {
                    card,
                    said,
                    reply,
                    follow_up,
                }))
            }
            Ok(None) => Ok(None),
            Err(note) => {
                self.note = Some(note);
                Err(note.to_owned())
            }
        }
    }

    fn answer_fact(&mut self, question: &str, yes: bool) -> KeptFact {
        match &self.vault {
            Some(vault) => {
                let fact = vault.update(self.cx, |vault, cx| {
                    vault.change(cx, |store| store.answer_fact(question, yes))
                });
                KeptFact {
                    saved: fact.saved,
                    message: fact.message,
                }
            }
            None => KeptFact {
                saved: String::new(),
                message: asks::fact_message(question, yes),
            },
        }
    }

    fn keep_answer(&mut self, title: &str, text: &str) {
        if let Some(vault) = &self.vault {
            vault.update(self.cx, |vault, cx| {
                vault.change(cx, |store| store.add_answer(title, text));
            });
        }
    }
}

// The intents of each view's controls. Both views build theirs here, so that the same action is the same intent.

/// A question's button or option: allowed or not for a decision, its words otherwise.
pub(super) fn answer_intent(leg: u32, id: &str, text: String, allow: Option<bool>) -> Intent {
    let answer = match allow {
        Some(allow) => AskAnswer::Decision { allow, said: text },
        None => AskAnswer::Text { text },
    };
    Intent::Answer {
        ask: AskId {
            leg,
            id: id.to_owned(),
        },
        answer,
    }
}

/// The answer to a question for a detail, from the field of its card.
pub(super) fn detail_intent(leg: u32, id: &str, text: String, private: bool) -> Intent {
    Intent::Answer {
        ask: AskId {
            leg,
            id: id.to_owned(),
        },
        answer: AskAnswer::Detail { text, private },
    }
}

/// What the Full Agent asks, as an intent of the mission it shows (its questions are those of its run, `leg`).
/// None for what is no intent of a mission's: a new mission, and an offered answer kept after its mission ended.
pub(super) fn live_intent(request: &agent_home::LiveRequest, leg: u32) -> Option<Intent> {
    use agent_home::LiveRequest;
    Some(match request {
        LiveRequest::Message(text) => Intent::Type { text: text.clone() },
        LiveRequest::Answer { id, text, allow } => answer_intent(leg, id, text.clone(), *allow),
        LiveRequest::Detail {
            id, text, private, ..
        } => detail_intent(leg, id, text.clone(), *private),
        LiveRequest::Skip(id) => Intent::Skip {
            ask: AskId {
                leg,
                id: id.clone(),
            },
        },
        LiveRequest::Fact { question, yes } => Intent::Fact {
            question: question.clone(),
            yes: *yes,
        },
        LiveRequest::Continue => Intent::Continue,
        LiveRequest::Stop => Intent::Stop,
        LiveRequest::Start { .. } | LiveRequest::Keep { .. } => return None,
    })
}

#[cfg(test)]
#[path = "mission_tests.rs"]
mod tests;
