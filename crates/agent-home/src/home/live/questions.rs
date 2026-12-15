use gpui::Context;

use super::{AgentHome, LiveQuestion, LiveQuestionKind, LiveRequest};
use crate::model::*;

/// The chips of a question for a detail, after the page's own answers.
const KEPT_PRIVATE: &str = "Keep private: on";
const NOT_KEPT_PRIVATE: &str = "Keep private: off";
const SKIP: &str = "Skip";
const SAVE: &str = "Save";

impl AgentHome {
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
        // A question that offers answers is a card of them, with the one the run recommends first.
        if matches!(question.kind, LiveQuestionKind::Reply) && !question.choices.is_empty() {
            let id = self.live_card(
                question.text.clone(),
                question.why.clone(),
                question.choices.clone(),
            );
            if let Some(mission) = self.live.as_mut().and_then(|live| live.active.as_mut()) {
                mission.questions.push((id, question));
            }
            self.mask_for_question(cx);
            cx.notify();
            return;
        }
        let labels: Vec<String> = question
            .choices
            .iter()
            .map(|choice| choice.label.to_string())
            .collect();
        let (text, choices) = match question.kind {
            LiveQuestionKind::Permission => (
                question.text.clone(),
                vec!["Allow for this task".into(), "Don’t allow".into()],
            ),
            LiveQuestionKind::ToolPermission => (
                question.text.clone(),
                vec!["Allow this call".into(), "Don’t allow".into()],
            ),
            LiveQuestionKind::Reply => (question.text.clone(), labels),
            LiveQuestionKind::Detail { ref about, private } => (
                format!("{about}: {}", question.text),
                detail_choices(&question.choices, private),
            ),
            LiveQuestionKind::Fact => (question.text.clone(), vec!["Yes".into(), "No".into()]),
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
        self.mask_for_question(cx);
        cx.notify();
    }

    /// The run waits for the answer to its question, with nothing else left to do.
    pub fn live_awaiting(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.live_mission_id() else {
            return;
        };
        if let Some(mission) = self.missions.iter_mut().find(|mission| mission.id == id) {
            mission.status = MissionStatus::NeedsYou;
        }
        self.set_sid(
            SidClip::Present,
            "Needs you".into(),
            " · waiting for your answer".into(),
        );
        cx.notify();
    }

    /// The wait for the person is over, and the run goes on.
    pub fn live_resumed(&mut self, cx: &mut Context<Self>) {
        let Some(active) = self.live.as_mut().and_then(|live| live.active.as_mut()) else {
            return;
        };
        let (id, handoff) = (active.id, active.handoff.take());
        if let Some(message) = handoff {
            self.close_prompt(message, None);
        }
        if let Some(mission) = self.missions.iter_mut().find(|mission| mission.id == id)
            && mission.status == MissionStatus::NeedsYou
        {
            mission.status = MissionStatus::Running;
            self.set_sid(SidClip::Think, "Analyzing".into(), " · continuing".into());
        }
        cx.notify();
    }

    /// Offers the answers a run typed that the vault does not have: each is kept only if the
    /// person says so, and may be after the mission ends.
    pub fn live_offer(
        &mut self,
        headline: String,
        answers: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        self.push_sid(None, false, headline, None);
        for (title, text) in answers {
            let prompt = if title.is_empty() {
                text.clone()
            } else {
                format!("{title}\n{text}")
            };
            let message = self.live_prompt(prompt, vec![SAVE.into(), SKIP.into()]);
            if let Some(live) = &mut self.live {
                live.offers.push((message, title, text));
            }
        }
        cx.notify();
    }

    /// Gives a yes-or-no question a run stopped on its two answers; `kept` when they are kept.
    pub fn live_fact(&mut self, question: String, kept: bool, cx: &mut Context<Self>) {
        let Some(active) = self.live.as_mut().and_then(|live| live.active.as_mut()) else {
            return;
        };
        let asked = active.questions.iter_mut().find(|(_, asked)| {
            matches!(asked.kind, LiveQuestionKind::Reply) && asked.text == question
        });
        let note = if kept {
            "\nYour answer is kept in your answers for next time."
        } else {
            ""
        };
        let prompt = format!("{question}{note}");
        let choices = vec!["Yes".to_owned(), "No".to_owned()];
        match asked {
            Some((message, asked)) => {
                asked.kind = LiveQuestionKind::Fact;
                let message = *message;
                self.rewrite_prompt(message, Some(prompt), choices);
            }
            None => {
                let message = self.live_prompt(prompt, choices);
                if let Some(active) = self.live.as_mut().and_then(|live| live.active.as_mut()) {
                    active.questions.push((
                        message,
                        LiveQuestion {
                            id: String::new(),
                            text: question,
                            choices: Vec::new(),
                            why: String::new(),
                            kind: LiveQuestionKind::Fact,
                        },
                    ));
                }
            }
        }
        cx.notify();
    }

    /// Whether the question for a detail on the card `message` still waits for its answer.
    pub fn live_detail_open(&self, message: usize) -> bool {
        self.live
            .as_ref()
            .and_then(|live| live.active.as_ref())
            .is_some_and(|mission| mission.questions.iter().any(|(id, _)| *id == message))
    }

    /// The app kept the answer on the card `message`, which the person is shown to have said.
    pub fn live_detail_answered(&mut self, message: usize, said: String, cx: &mut Context<Self>) {
        let Some(active) = self.live.as_mut().and_then(|live| live.active.as_mut()) else {
            return;
        };
        active.questions.retain(|(id, _)| *id != message);
        let id = active.id;
        self.close_prompt(message, Some(said.clone()));
        self.push_user(said);
        if let Some(mission) = self.missions.iter_mut().find(|mission| mission.id == id) {
            mission.status = MissionStatus::Running;
        }
        self.set_sid(SidClip::Think, "Analyzing".into(), " · continuing".into());
        self.mask_for_question(cx);
        cx.notify();
    }

    /// The question `id` of the mission was answered or skipped in the other view of the same
    /// mission (the panel): its card closes, with what the person is shown to have said when they
    /// answered. Nothing when it is no longer open here, as after an answer given here.
    pub fn live_question_closed(&mut self, id: &str, said: Option<String>, cx: &mut Context<Self>) {
        let Some(active) = self.live.as_mut().and_then(|live| live.active.as_mut()) else {
            return;
        };
        let Some(index) = active
            .questions
            .iter()
            .position(|(_, question)| question.id == id)
        else {
            return;
        };
        let (message, _) = active.questions.remove(index);
        let mission = active.id;
        self.close_prompt(message, said.clone());
        if let Some(said) = said {
            self.push_user(said);
        }
        if let Some(found) = self.missions.iter_mut().find(|found| found.id == mission) {
            found.status = MissionStatus::Running;
        }
        self.set_sid(SidClip::Think, "Analyzing".into(), " · continuing".into());
        self.mask_for_question(cx);
        cx.notify();
    }

    /// What is typed is hidden while it answers a question for a detail kept private.
    pub(super) fn mask_for_question(&mut self, cx: &mut Context<Self>) {
        let private = self
            .live
            .as_ref()
            .and_then(|live| live.active.as_ref())
            .and_then(|mission| mission.questions.first())
            .is_some_and(|(_, question)| {
                matches!(
                    question.kind,
                    LiveQuestionKind::Detail { private: true, .. }
                )
            });
        self.prompt
            .update(cx, |prompt, cx| prompt.set_masked(private, cx));
    }

    pub fn live_paused(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(active) = self.live.as_ref().and_then(|live| live.active.as_ref()) else {
            return;
        };
        let id = active.id;
        let can_continue = active.handoff.is_none()
            && active.questions.iter().all(|(_, question)| {
                matches!(
                    question.kind,
                    LiveQuestionKind::Private | LiveQuestionKind::Detail { .. }
                )
            });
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

    pub(in crate::home) fn answer_live(
        &mut self,
        message: usize,
        choice: String,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.answer_offer(message, &choice, cx) || self.answer_detail(message, &choice, cx) {
            return true;
        }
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
            let yes = match question.kind {
                LiveQuestionKind::Fact if choice == "Yes" => Some(true),
                LiveQuestionKind::Fact if choice == "No" => Some(false),
                _ => None,
            };
            let allow = match question.kind {
                LiveQuestionKind::Permission if choice == "Allow for this task" => Some(true),
                LiveQuestionKind::ToolPermission if choice == "Allow this call" => Some(true),
                LiveQuestionKind::Permission | LiveQuestionKind::ToolPermission
                    if choice == "Don’t allow" =>
                {
                    Some(false)
                }
                LiveQuestionKind::Reply | LiveQuestionKind::Fact => None,
                _ => return true,
            };
            let (_, question) = mission.questions.remove(index);
            match yes {
                Some(yes) => LiveRequest::Fact {
                    question: question.text,
                    yes,
                },
                None => LiveRequest::Answer {
                    id: question.id,
                    text: choice.clone(),
                    allow,
                },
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
        self.mask_for_question(cx);
        cx.notify();
        true
    }

    /// Save or Skip on an answer offered. Whether `message` is one.
    fn answer_offer(&mut self, message: usize, choice: &str, cx: &mut Context<Self>) -> bool {
        let Some(live) = &mut self.live else {
            return false;
        };
        let Some(at) = live.offers.iter().position(|(id, _, _)| *id == message) else {
            return false;
        };
        let (_, title, text) = live.offers.remove(at);
        if choice == SAVE {
            cx.emit(LiveRequest::Keep { title, text });
        }
        self.close_prompt(message, Some(choice.to_owned()));
        cx.notify();
        true
    }

    /// A chip pressed, or words typed, for a question for a detail. Whether `message` is one.
    fn answer_detail(&mut self, message: usize, choice: &str, cx: &mut Context<Self>) -> bool {
        let Some(mission) = self.live.as_mut().and_then(|live| live.active.as_mut()) else {
            return false;
        };
        let Some(index) = mission.questions.iter().position(|(id, question)| {
            *id == message && matches!(question.kind, LiveQuestionKind::Detail { .. })
        }) else {
            return false;
        };
        let question = &mut mission.questions[index].1;
        let LiveQuestionKind::Detail {
            ref about,
            ref mut private,
        } = question.kind
        else {
            return false;
        };
        if choice == KEPT_PRIVATE || choice == NOT_KEPT_PRIVATE {
            *private = !*private;
            let choices = detail_choices(&question.choices, *private);
            self.rewrite_prompt(message, None, choices);
            self.mask_for_question(cx);
        } else if choice == SKIP {
            let (_, question) = mission.questions.remove(index);
            self.close_prompt(message, Some(choice.to_owned()));
            self.mask_for_question(cx);
            cx.emit(LiveRequest::Skip(question.id));
        } else {
            cx.emit(LiveRequest::Detail {
                message,
                id: question.id.clone(),
                about: about.clone(),
                question: question.text.clone(),
                text: choice.to_owned(),
                private: *private,
            });
        }
        cx.notify();
        true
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
                why: String::new(),
                cards: Vec::new(),
            },
        });
        id
    }

    /// Draws a card anew with other chips, and other words when they changed.
    fn rewrite_prompt(&mut self, id: usize, words: Option<String>, chips: Vec<String>) {
        if let Some(message) = self.messages.iter_mut().find(|message| message.id == id)
            && let ChatKind::Question {
                prompt, choices, ..
            } = &mut message.kind
        {
            *choices = chips;
            if let Some(words) = words {
                *prompt = words;
            }
        }
    }

    pub(super) fn close_prompt(&mut self, id: usize, choice: Option<String>) {
        if let Some(message) = self.messages.iter_mut().find(|message| message.id == id)
            && let ChatKind::Question {
                active, selected, ..
            } = &mut message.kind
        {
            *active = false;
            *selected = choice;
        }
    }
}

/// The chips of a question for a detail: the page's answers, whether it is kept private, and Skip.
fn detail_choices(options: &[crate::CardChoice], private: bool) -> Vec<String> {
    let keep = if private {
        KEPT_PRIVATE
    } else {
        NOT_KEPT_PRIVATE
    };
    options
        .iter()
        .map(|option| option.label.to_string())
        .chain([keep.to_owned(), SKIP.to_owned()])
        .collect()
}
