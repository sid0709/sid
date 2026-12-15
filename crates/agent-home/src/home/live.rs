mod cards;
mod questions;

use gpui::{Context, EventEmitter};

use super::{AgentHome, view::Pane};
use crate::{data::ResultKind, logic, model::*};

#[derive(Clone)]
pub enum LiveRequest {
    /// A new mission. What earlier missions said is the app's to keep, in the thread of the
    /// mission's chat: the view sends only the request.
    Start {
        goal: String,
    },
    Message(String),
    Answer {
        id: String,
        text: String,
        allow: Option<bool>,
    },
    Continue,
    Stop,
    /// Show the mission's tab in the browser, where its run goes on.
    OpenTab,
    /// The person takes the mission's tab over: its run waits until they give it back.
    TakeOver,
    /// The person gives the tab back to the run.
    GiveBack,
    /// An answer to a question for a detail of the person's, which the app keeps in their vault.
    /// The question stays until the app says it was kept (`message` names its card).
    Detail {
        message: usize,
        id: String,
        about: String,
        question: String,
        text: String,
        private: bool,
    },
    /// The person will not answer a question for a detail of theirs.
    Skip(String),
    /// An answer a run offered, which the person keeps.
    Keep {
        title: String,
        text: String,
    },
    /// The yes or no to a question a run stopped on.
    Fact {
        question: String,
        yes: bool,
    },
    /// What the person did with a line of the Today rail.
    Today {
        source: sid_harness::mission::agenda::Source,
        action: super::TodayAction,
    },
    /// A page of Settings, from the rail: where tasks are scheduled, or a calendar connected.
    Settings(super::SettingsPage),
}

pub enum LiveQuestionKind {
    Reply,
    Permission,
    ToolPermission,
    Private,
    /// A detail of the person's the vault keeps, `about` being what it calls it.
    Detail {
        about: String,
        private: bool,
    },
    /// A yes-or-no question about the person that the run stopped on.
    Fact,
}

pub struct LiveQuestion {
    pub id: String,
    pub text: String,
    /// The answers it offers, the one the run recommends among them.
    pub choices: Vec<crate::CardChoice>,
    /// Why the run asks, or why it recommends the answer it does.
    pub why: String,
    pub kind: LiveQuestionKind,
}

#[derive(Default)]
pub(super) struct Live {
    active: Option<LiveMission>,
    /// The answers offered to be kept, by the card of each: its title and its words.
    offers: Vec<(usize, String, String)>,
    /// The day the Today rail shows.
    pub(super) day: super::Day,
}

struct LiveMission {
    id: usize,
    questions: Vec<(usize, LiveQuestion)>,
    handoff: Option<usize>,
    /// The card whose answer the person types in the prompt, after its row for their own words.
    answering: Option<usize>,
}

impl EventEmitter<LiveRequest> for AgentHome {}

impl AgentHome {
    pub(crate) fn live_mission_id(&self) -> Option<usize> {
        self.live
            .as_ref()?
            .active
            .as_ref()
            .map(|mission| mission.id)
    }

    /// The live mission's tab as its run saw it at its last look, for the mission's card.
    pub fn live_preview(
        &mut self,
        picture: std::sync::Arc<gpui::RenderImage>,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.live_mission_id() else {
            return;
        };
        if let Some(mission) = self.missions.iter_mut().find(|mission| mission.id == id) {
            mission.preview = Some(picture);
            cx.notify();
        }
    }

    /// Whether the person holds the live mission's tab (docs/full-agent-harness.md §11 W4b).
    pub fn live_taken(&mut self, taken: bool, cx: &mut Context<Self>) {
        let Some(id) = self.live_mission_id() else {
            return;
        };
        if let Some(mission) = self.missions.iter_mut().find(|mission| mission.id == id) {
            mission.taken = taken;
            cx.notify();
        }
    }

    pub(crate) fn live_running(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.active.is_some())
    }

    pub(super) fn live_answering(&self) -> bool {
        self.live
            .as_ref()
            .and_then(|live| live.active.as_ref())
            .is_some_and(|mission| !mission.questions.is_empty() || mission.handoff.is_some())
    }

    pub(crate) fn stop_live(&mut self, cx: &mut Context<Self>) {
        if self.live_running() {
            cx.emit(LiveRequest::Stop);
        }
    }

    pub(super) fn submit_live(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(live) = self.live.as_ref() else {
            return;
        };
        if let Some(mission) = &live.active {
            // The card the person chose to answer in their own words, else the first that asks.
            let asked = mission
                .answering
                .and_then(|card| {
                    mission
                        .questions
                        .iter()
                        .find(|(message, _)| *message == card)
                })
                .or_else(|| mission.questions.first());
            if let Some((message, question)) = asked {
                match question.kind {
                    LiveQuestionKind::Reply
                    | LiveQuestionKind::Detail { .. }
                    | LiveQuestionKind::Fact => {
                        self.answer_live(*message, text, cx);
                    }
                    LiveQuestionKind::Permission | LiveQuestionKind::ToolPermission => self.push_sid(None, false, "Choose Allow for this task or Don’t allow in the chat.".into(), None),
                    LiveQuestionKind::Private => self.push_sid(None, false, "Enter private information directly in the Browser tab, then choose Continue.".into(), None),
                }
            } else {
                self.push_user(text.clone());
                cx.emit(LiveRequest::Message(text));
            }
            cx.notify();
            return;
        }

        self.cues.clear();
        self.pulses.clear();
        self.hovered_node = None;
        self.pinned_tip_until = 0.0;
        self.has_live_plan = false;
        self.compact_pane = Pane::Chat;
        self.push_user(text.clone());
        self.busy = true;
        let headline = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut letters = headline.chars();
        let mut title: String = letters.by_ref().take(100).collect();
        if letters.next().is_some() {
            title.push('…');
        }
        let sub = "Browser mission".to_owned();
        let mission = self.spawn_mission(
            MissionSpec {
                title: title.clone(),
                sub: sub.clone(),
                icon: "browser",
                steps: vec![StepSpec {
                    text: "Getting started".into(),
                    node: None,
                    dur_ms: 0.0,
                }],
                options: None,
                post: Vec::new(),
                result_kind: ResultKind::Generic,
            },
            true,
            true,
        );
        if let Some(live) = &mut self.live {
            live.active = Some(LiveMission {
                id: mission,
                questions: Vec::new(),
                handoff: None,
                answering: None,
            });
        }
        let id = self.fresh_id();
        self.messages.push(ChatMessage {
            id,
            born_ms: self.now_ms(),
            kind: ChatKind::MissionCard {
                mission_id: mission,
                icon: "browser",
                title,
                sub,
                others_count: self.missions.len().saturating_sub(1),
            },
        });
        self.pulse(
            PulseEndpoint::Sid,
            PulseEndpoint::Mission(mission),
            false,
            900.0,
        );
        self.set_sid(
            SidClip::Think,
            "Analyzing".into(),
            " · getting started".into(),
        );
        cx.emit(LiveRequest::Start { goal: text });
        cx.notify();
    }

    pub fn live_progress(&mut self, text: String, cx: &mut Context<Self>) {
        if !self.record_step(text) {
            return;
        }
        self.set_sid(SidClip::Work, "Working".into(), " · on your mission".into());
        cx.notify();
    }

    /// Says something about what the person did, such as why an answer could not be kept.
    pub fn live_note(&mut self, text: String, cx: &mut Context<Self>) {
        self.push_sid(None, false, text, None);
        cx.notify();
    }

    pub fn live_picture(
        &mut self,
        image: std::sync::Arc<gpui::RenderImage>,
        path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) {
        if self.live.as_ref().is_some_and(|live| live.active.is_some()) {
            let id = self.fresh_id();
            self.messages.push(ChatMessage {
                id,
                born_ms: self.now_ms(),
                kind: ChatKind::Picture(image, path),
            });
            cx.notify();
        }
    }

    pub fn live_finished(&mut self, result: Result<String, String>, cx: &mut Context<Self>) {
        let Some(active) = self.live.as_mut().and_then(|live| live.active.take()) else {
            return;
        };
        let complete = result.is_ok();
        let text = result.unwrap_or_else(|error| error);
        for message in active
            .questions
            .into_iter()
            .map(|(id, _)| id)
            .chain(active.handoff)
        {
            self.close_prompt(message, None);
        }
        self.mask_for_question(cx);
        let clock = logic::format_clock(self.now_minutes());
        if let Some(mission) = self
            .missions
            .iter_mut()
            .find(|mission| mission.id == active.id)
        {
            mission.status = if complete {
                MissionStatus::Done
            } else {
                MissionStatus::Stopped
            };
            if !self.has_live_plan
                && let Some(step) = mission.steps.last_mut()
            {
                if complete {
                    step.state = StepState::Done;
                    step.at = Some(clock);
                } else {
                    step.state = StepState::Pending;
                }
            }
            mission.result_text = Some(text.clone());
        }
        self.busy = false;
        if complete {
            self.set_sid(SidClip::Done, "Mission complete".into(), String::new());
            self.cue_sid(2200.0, SidClip::Idle, "Idle", " · ready when you are");
        } else {
            self.set_sid(SidClip::Idle, "Mission stopped".into(), String::new());
        }
        self.push_sid(
            Some(
                if complete {
                    "Mission complete"
                } else {
                    "Mission stopped"
                }
                .into(),
            ),
            true,
            text,
            None,
        );
        cx.notify();
    }

    fn record_step(&mut self, text: String) -> bool {
        let Some(id) = self
            .live
            .as_ref()
            .and_then(|live| live.active.as_ref())
            .map(|mission| mission.id)
        else {
            return false;
        };
        let now = logic::format_clock(self.now_minutes());
        let Some(mission) = self.missions.iter_mut().find(|mission| mission.id == id) else {
            return false;
        };
        if text.trim().is_empty() {
            return false;
        }
        let was_paused = mission.status == MissionStatus::NeedsYou;
        mission.status = MissionStatus::Running;
        if self.has_live_plan {
            return true;
        }
        if mission.steps.last().is_some_and(|step| step.text == text) {
            return was_paused;
        }
        if let Some(previous) = mission.steps.last_mut() {
            previous.state = StepState::Done;
            previous.at = Some(now);
        }
        mission.step_index = mission.steps.len();
        mission.steps.push(MissionStep {
            text,
            node: None,
            dur_ms: 0.0,
            state: StepState::Active,
            at: None,
        });
        true
    }
}
