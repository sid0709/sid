//! The panel's chats as missions of the harness (docs/agent-core.md, H1.3). Each chat has a mission in the window's
//! `MissionHost`. What its run does is recorded there as changes, by one translation (`record_run_event`). What the
//! person does in either view, the panel or the Full Agent, goes through the harness's one rule
//! (`sid_harness::mission::intend`) before the run is told anything (`act_on_mission`). The panel draws the changes
//! as its own lines (`show_in_panel`); the Full Agent draws each mission from its snapshot (`full_view.rs`).

use gpui::{Context, Entity};
use memory_vault::asks::{self, Answered, Reply};
use sid_harness::{
    diary::View,
    mission::{
        AskAnswer, AskId, Change, DetailReply, Effects, Intent, KeptDetail, KeptFact,
        MissionSnapshot, MissionVault, Refusal, Source, intend,
    },
};

use super::{
    Entry,
    agent::{Event, Told},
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

impl Acted {
    /// Why the intent was not carried out, in the person's language, for a view that says it in a line of its own.
    /// Nothing for a question that closed meanwhile: the view shows that it did.
    pub(super) fn refusal(&self) -> Option<String> {
        let refused = self.effects.refused.as_ref()?;
        if let Some(words) = typed_refusal(refused) {
            return Some(words.to_owned());
        }
        match refused {
            Refusal::Busy => {
                Some(t("Sid is still working. Answer once the task waits for you.").to_owned())
            }
            Refusal::Vault { note } => Some(
                self.vault_note
                    .map_or_else(|| note.clone(), |note| t(note).to_owned()),
            ),
            _ => None,
        }
    }
}

/// What the person is told when the words they typed cannot answer what Sid asks.
fn typed_refusal(refused: &Refusal) -> Option<&'static str> {
    match refused {
        Refusal::UseDecision => Some(t("Use the approval buttons to answer Sid’s request.")),
        Refusal::EnterOnPage => Some(t(
            "Enter this private value on the page itself, then choose Continue.",
        )),
        _ => None,
    }
}

impl BrowserWindow {
    /// Records what the run of the chat on screen said as a change of its mission. Requests of the window (tabs,
    /// pages, browser data) are no change of the mission.
    pub(super) fn record_run_event(&mut self, event: &Event) -> Option<Change> {
        let change = self.change_of(event)?;
        self.record_change(change)
    }

    /// Records a change of the mission of the chat on screen, and gives it back to be shown.
    pub(super) fn record_change(&mut self, change: Change) -> Option<Change> {
        let mission = self.sidebar.mission.clone();
        self.sidebar
            .missions
            .record(&mission, change)
            .map(|event| event.change)
    }

    /// Records a change of the mission of the chat on screen and shows it, with the files the person handed over right before
    /// the words they go with.
    pub(super) fn keep_change(&mut self, change: Change, cx: &mut Context<Self>) {
        let given = self.sidebar.given_with(&change);
        for change in given.into_iter().chain([change]) {
            if let Some(change) = self.record_change(change) {
                self.show_change(&change, cx);
            }
        }
    }

    /// Shows a change of the chat's mission in the panel's chat. Every change is shown this way: what the run
    /// said, what the person did in either view, and the beginning of a run. The Full Agent draws the mission from
    /// its snapshot, which the change is in already (`sync_full_missions`).
    pub(super) fn show_change(&mut self, change: &Change, cx: &mut Context<Self>) {
        self.show_in_panel(change, cx);
        cx.notify();
    }

    fn change_of(&self, event: &Event) -> Option<Change> {
        Some(match event {
            // Nothing is offered to keep: the Memory Vault's writer keeps what lasts after the run
            // (docs/diary-memory-keys.md).
            Event::Told(Told::Proposals(_)) => return None,
            // What the run told is the same change of the mission on every platform.
            Event::Told(told) => told.change(self.sidebar.leg()),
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

    /// What the person did in the panel, decided by the harness's one rule for the chat on screen and carried out.
    /// A run it begins takes the tabs the person gave the panel as reference.
    pub(super) fn act_on_mission(&mut self, intent: Intent, cx: &mut Context<Self>) -> Acted {
        self.act_on_mission_with(intent, true, cx)
    }

    /// What the person did in either view, decided by the harness's one rule for the chat on screen, shown in the
    /// panel's lines and carried out: the run is told, or a run begins or stops. `with_references`: a run that
    /// begins takes the tabs given to the panel as reference; the Full Agent gives none (`begin_run`).
    pub(super) fn act_on_mission_with(
        &mut self,
        intent: Intent,
        with_references: bool,
        cx: &mut Context<Self>,
    ) -> Acted {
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
        let effects = match self.sidebar.missions.snapshot(&mission) {
            Some(snapshot) => intend(snapshot, intent, &mut kept),
            None => Effects::default(),
        };
        let vault_note = kept.note;
        // What the intent came to is the harness's keeper's to keep: the person's order in their diary, a memory they
        // took back. The Full Agent gives no references.
        if let Some(keeper) = self.keeper(false, cx) {
            let view = if with_references {
                View::Panel
            } else {
                View::FullAgent
            };
            keeper.intended(&effects, &mission, view);
        }
        for change in effects.changes.iter().cloned() {
            self.keep_change(change, cx);
        }
        let note = effects.refused.as_ref().and_then(typed_refusal);
        if let Some(note) = note {
            self.sidebar.append(Entry::Activity(note.into()));
        }
        if let (Some(Refusal::Vault { .. }), Some(ask), Some(note)) =
            (&effects.refused, &asked, vault_note)
        {
            self.sidebar.ask_note(ask, note);
        }
        // The person's hand on the run's tab is taken before the run hears anything, and given
        // back once it has heard why (`Effects::taken`).
        if effects.taken == Some(true)
            && let Some(run) = &self.sidebar.run
        {
            run.take();
        }
        for command in effects.commands.iter().cloned() {
            if !self.tell_agent(command, cx) {
                break;
            }
        }
        if effects.taken == Some(false)
            && let Some(run) = &self.sidebar.run
        {
            run.give_back();
        }
        // A run begins in the chat's own tab: the one in front in the panel, the mission's in the Full Agent.
        let began = effects.begin.clone().map(|goal| {
            self.sidebar
                .run_tab(&self.tabs)
                .is_some_and(|tab| self.begin_run(tab, goal, with_references, cx))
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
}

impl BrowserWindow {
    /// The person takes the run's tab over from the panel: the run waits, and its tab comes to
    /// the front for them. One of its tabs that is in front already stays there.
    pub(super) fn take_over(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let front = self.tabs.active().map(|tab| tab.id);
        let run = self.sidebar.run.as_ref();
        let tab = run
            .filter(|run| front.is_none_or(|tab| !run.owns(tab)))
            .map(|run| run.tab);
        self.act_on_mission(Intent::TakeOver, cx);
        if let Some(tab) = tab {
            self.activate(tab, window, cx);
        }
        self.focus_page(window);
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

    /// The profile's Memory Vault keeps what lasts of the person's answers after the run: the harness then sends an
    /// open answer to the run only, and keeps no yes or no here (`intend`).
    fn keeps_memories(&self) -> bool {
        self.vault.is_some()
    }

    fn keep_answer(&mut self, title: &str, text: &str) {
        if let Some(vault) = &self.vault {
            vault.update(self.cx, |vault, cx| {
                vault.change(cx, |store| store.add_answer(title, text));
            });
        }
    }
}

// The intents of the panel's controls. The Full Agent's view sends the harness's intents itself, built from the
// mission's snapshot (`agent_home::LiveRequest::Tell`).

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

impl super::Sidebar {
    /// Every mission of the window's chats, the one on screen and those of its other tabs, for a view of the agent
    /// outside the window (the HutchPet).
    pub(crate) fn missions(&self) -> impl Iterator<Item = (&str, &MissionSnapshot)> {
        self.missions
            .ids()
            .filter_map(|id| Some((id, self.missions.snapshot(id)?)))
    }
}

#[cfg(test)]
#[path = "mission_tests.rs"]
mod tests;
