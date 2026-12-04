use std::collections::VecDeque;

use gpui::{Context, EventEmitter};

use super::{AgentHome, view::Pane};
use crate::{data::ResultKind, logic, model::*};

#[derive(Clone)]
pub enum LiveRequest {
    Start {
        goal: String,
        conversation: String,
    },
    Message(String),
    Answer {
        id: String,
        text: String,
        allow: Option<bool>,
    },
    Continue,
    Stop,
}

pub enum LiveQuestionKind {
    Reply,
    Permission,
    ToolPermission,
    Private,
}

pub struct LiveQuestion {
    pub id: String,
    pub text: String,
    pub choices: Vec<String>,
    pub kind: LiveQuestionKind,
}

#[derive(Default)]
pub(super) struct Live {
    active: Option<LiveMission>,
    history: VecDeque<String>,
}

struct LiveMission {
    id: usize,
    questions: Vec<(usize, LiveQuestion)>,
    handoff: Option<usize>,
}

impl EventEmitter<LiveRequest> for AgentHome {}

impl AgentHome {
    pub(super) fn live_mission_id(&self) -> Option<usize> {
        self.live
            .as_ref()?
            .active
            .as_ref()
            .map(|mission| mission.id)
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
            if let Some((message, question)) = mission.questions.first() {
                match question.kind {
                    LiveQuestionKind::Reply => {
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

        let conversation = live.history.iter().cloned().collect::<Vec<_>>().join("\n");
        self.remember_live("Person", &text);
        self.cues.clear();
        self.nodes.clear();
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
        self.resource_mission = Some(mission);
        if let Some(live) = &mut self.live {
            live.active = Some(LiveMission {
                id: mission,
                questions: Vec::new(),
                handoff: None,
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
        cx.emit(LiveRequest::Start {
            goal: text,
            conversation,
        });
        cx.notify();
    }

    pub fn live_progress(&mut self, text: String, cx: &mut Context<Self>) {
        if !self.record_step(text) {
            return;
        }
        self.set_sid(SidClip::Work, "Working".into(), " · on your mission".into());
        cx.notify();
    }

    pub fn live_question(&mut self, question: LiveQuestion, cx: &mut Context<Self>) {
        let Some(mission) = self.live.as_ref().and_then(|live| live.active.as_ref()) else {
            return;
        };
        if mission
            .questions
            .iter()
            .any(|(_, old)| old.id == question.id)
        {
            return;
        }
        let (text, choices) = match question.kind {
            LiveQuestionKind::Permission => (
                question.text.clone(),
                vec!["Allow for this task".into(), "Don’t allow".into()],
            ),
            LiveQuestionKind::ToolPermission => (
                question.text.clone(),
                vec!["Allow this call".into(), "Don’t allow".into()],
            ),
            LiveQuestionKind::Reply => (question.text.clone(), question.choices.clone()),
            LiveQuestionKind::Private => (
                format!(
                    "{} Open Browser to enter this directly on the page.",
                    question.text
                ),
                Vec::new(),
            ),
        };
        let id = self.live_prompt(text, choices);
        if let Some(mission) = self.live.as_mut().and_then(|live| live.active.as_mut()) {
            mission.questions.push((id, question));
        }
        cx.notify();
    }

    pub fn live_paused(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(active) = self.live.as_ref().and_then(|live| live.active.as_ref()) else {
            return;
        };
        let id = active.id;
        let can_continue = active.handoff.is_none()
            && active
                .questions
                .iter()
                .all(|(_, question)| matches!(question.kind, LiveQuestionKind::Private));
        if can_continue {
            let label = if text.trim().is_empty() {
                "Use Browser to take over the mission tab, then come back and continue.".into()
            } else {
                format!(
                    "{text} Use Browser if you need to interact with the page, then come back and continue."
                )
            };
            let message = self.live_prompt(label, vec!["Continue".into()]);
            if let Some(active) = self.live.as_mut().and_then(|live| live.active.as_mut()) {
                active.handoff = Some(message);
            }
        } else if !text.trim().is_empty() {
            self.push_sid(None, false, text, None);
        }
        if let Some(mission) = self.missions.iter_mut().find(|mission| mission.id == id) {
            mission.status = MissionStatus::NeedsYou;
        }
        self.set_sid(
            SidClip::Present,
            "Needs you".into(),
            " · waiting for input".into(),
        );
        cx.notify();
    }

    pub(super) fn answer_live(
        &mut self,
        message: usize,
        choice: String,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(mission) = self.live.as_mut().and_then(|live| live.active.as_mut()) else {
            return false;
        };
        let mut closed_private = Vec::new();
        let request = if mission.handoff == Some(message) {
            mission.handoff = None;
            mission.questions.retain(|(id, question)| {
                if matches!(question.kind, LiveQuestionKind::Private) {
                    closed_private.push(*id);
                    false
                } else {
                    true
                }
            });
            LiveRequest::Continue
        } else if let Some(index) = mission.questions.iter().position(|(id, _)| *id == message) {
            let question = &mission.questions[index].1;
            let allow = match question.kind {
                LiveQuestionKind::Permission if choice == "Allow for this task" => Some(true),
                LiveQuestionKind::ToolPermission if choice == "Allow this call" => Some(true),
                LiveQuestionKind::Permission | LiveQuestionKind::ToolPermission
                    if choice == "Don’t allow" =>
                {
                    Some(false)
                }
                LiveQuestionKind::Reply => None,
                _ => return true,
            };
            let (_, question) = mission.questions.remove(index);
            LiveRequest::Answer {
                id: question.id,
                text: choice.clone(),
                allow,
            }
        } else {
            return false;
        };
        let mission_id = mission.id;
        for id in closed_private {
            self.close_prompt(id, None);
        }
        self.close_prompt(message, Some(choice.clone()));
        self.push_user(choice);
        if let Some(mission) = self
            .missions
            .iter_mut()
            .find(|mission| mission.id == mission_id)
        {
            mission.status = MissionStatus::Running;
        }
        self.set_sid(SidClip::Think, "Analyzing".into(), " · continuing".into());
        cx.emit(request);
        cx.notify();
        true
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
            self.remember_live("Sid", &text);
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

    fn remember_live(&mut self, role: &str, text: &str) {
        if let Some(live) = &mut self.live {
            live.history.push_back(format!(
                "{role}: {}",
                text.chars().take(2000).collect::<String>()
            ));
            if live.history.len() > 8 {
                live.history.pop_front();
            }
        }
    }

    fn live_prompt(&mut self, prompt: String, choices: Vec<String>) -> usize {
        let id = self.fresh_id();
        self.messages.push(ChatMessage {
            id,
            born_ms: self.now_ms(),
            kind: ChatKind::Question {
                num: "",
                prompt,
                choices,
                active: true,
                selected: None,
            },
        });
        id
    }

    fn close_prompt(&mut self, id: usize, choice: Option<String>) {
        if let Some(message) = self.messages.iter_mut().find(|message| message.id == id)
            && let ChatKind::Question {
                active, selected, ..
            } = &mut message.kind
        {
            *active = false;
            *selected = choice;
        }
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
