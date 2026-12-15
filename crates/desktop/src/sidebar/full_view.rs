//! The Full Agent is a second view of the panel's chats, not a second agent. A mission started
//! there is the chat of a tab of its own, begun as the panel begins a task (`submit.rs`). The
//! panel's pump hears its run (`events.rs`) and shows each event in both views. What the person
//! does in the Full Agent goes through the same rule as what they do in the panel
//! (`mission.rs`, `live_intent`). The views differ only in what they draw and in the default
//! context (docs/full-agent-harness.md §3.0): a mission starts on a blank tab, with no tab given
//! as reference.

use agent_home::{LiveQuestion, LiveQuestionKind, LiveRequest};
use browser_core::NEW_TAB;
use gpui::{Context, Window};
use memory_vault::asks;
use sid_harness::{
    mission::{AskKind, Change, DraftNote, Intent, OfferState},
    run::Question,
};

use super::mission::{live_intent, shown_said};
use crate::{agent_settings::AgentHub, locale::t, window::BrowserWindow};

impl BrowserWindow {
    /// Whether the chat on screen, or the one swapped in for a moment, is the Full Agent's mission.
    pub(super) fn shows_in_full_agent(&self) -> bool {
        self.full_mission == Some(self.sidebar.serial())
    }

    /// The Full Agent mission's tab as its run's last look saw it, for the mission's card.
    pub(super) fn show_preview_in_full_agent(
        &mut self,
        image: std::sync::Arc<gpui::RenderImage>,
        cx: &mut Context<Self>,
    ) {
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| home.live_preview(image, cx));
        }
    }

    /// Shows the Full Agent mission's tab in the browser, where its run goes on.
    fn open_full_mission_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(serial) = self.full_mission else {
            return;
        };
        let tab = self
            .with_chat(serial, |browser| {
                browser.sidebar.run.as_ref().map(|run| run.tab)
            })
            .flatten();
        self.show_browser(window, cx);
        if let Some(tab) = tab {
            self.activate(tab, window, cx);
        }
    }

    /// Does what the person asked in the Full Agent view, as the panel does it.
    pub(crate) fn full_agent_request(
        &mut self,
        request: &LiveRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            LiveRequest::Start { goal } => self.start_full_mission(goal.clone(), window, cx),
            LiveRequest::Keep { title, text } => self.keep_offered_answer(title, text, cx),
            LiveRequest::OpenTab => self.open_full_mission_tab(window, cx),
            LiveRequest::Today { source, action } => {
                self.today_request(source, *action, window, cx);
            }
            LiveRequest::Settings(page) => self.open_settings_page(*page, window, cx),
            request => {
                let Some(serial) = self.full_mission else {
                    return;
                };
                // The person who takes the tab over is shown it, in the browser.
                let take_over = matches!(request, LiveRequest::TakeOver);
                let request = request.clone();
                // The mission's chat may wait out of sight, its run going on: it comes in for this.
                if self
                    .with_chat(serial, |browser| browser.tell_mission(request, cx))
                    .is_none()
                {
                    self.end_full_mission(
                        Err(t("Sid’s connection to the task closed.").into()),
                        cx,
                    );
                }
                if self.full_mission.is_none() {
                    self.focus_full_prompt(window, cx);
                } else if take_over {
                    self.open_full_mission_tab(window, cx);
                }
            }
        }
    }

    /// Begins a mission as the panel begins a task, in a blank tab whose chat is new: nothing the
    /// person has open, and nothing said in another chat, is given to it unasked.
    fn start_full_mission(&mut self, goal: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = cx.global::<AgentHub>().provider() {
            self.end_full_mission(Err(error), cx);
            return;
        }
        self.follow_active_chat(cx);
        let blank = self
            .tabs
            .active()
            .filter(|tab| tab.address == NEW_TAB && !self.background_run_owns(tab.id))
            .map(|tab| tab.id)
            .filter(|_| self.sidebar.is_blank());
        let tab = blank.unwrap_or_else(|| self.tabs.open(NEW_TAB.into()));
        self.follow_active_chat(cx);
        self.selection_changed(window, cx);
        if self.begin_run(tab, goal, false, cx) && self.sidebar.run.is_some() {
            self.full_mission = Some(self.sidebar.serial());
            return;
        }
        // Why it could not begin is the last line of the tab's chat.
        let why = self
            .sidebar
            .last_line()
            .unwrap_or_else(|| t("Stopped.").into());
        if blank.is_none() {
            self.change_tabs(|tabs| tabs.close(tab));
        }
        self.end_full_mission(Err(why), cx);
    }

    /// Tells the mission's run what the person did in the Full Agent, through the one rule of both
    /// views (`mission.rs`). The mission's chat is on screen meanwhile (`with_chat`).
    fn tell_mission(&mut self, request: LiveRequest, cx: &mut Context<Self>) {
        let Some(intent) = live_intent(&request, self.sidebar.leg()) else {
            return;
        };
        let card = match &request {
            LiveRequest::Detail { message, .. } => Some(*message),
            _ => None,
        };
        // A detail's card answered meanwhile takes no second answer.
        if let Some(message) = card
            && !self
                .agent
                .as_ref()
                .is_some_and(|home| home.read(cx).live_detail_open(message))
        {
            return;
        }
        let acted = self.act_on_mission(intent, cx);
        let Some(home) = self.agent.clone() else {
            return;
        };
        // The detail's card closed when its answer was shown (`show_in_full_agent`). When the
        // vault could not keep it, the card stays open and says why.
        if card.is_some()
            && let Some(note) = acted.vault_note
        {
            home.update(cx, |home, cx| home.live_note(t(note).into(), cx));
        }
        // What the vault kept of a Yes or No.
        if let Some(saved) = acted.effects.note.filter(|saved| !saved.is_empty()) {
            home.update(cx, |home, cx| home.live_note(saved, cx));
        }
    }

    /// Keeps an answer a run offered, saved in the Full Agent. While the mission goes on, it is
    /// kept as the panel's card keeps it; after it ended, the vault takes it as it is.
    fn keep_offered_answer(&mut self, title: &str, text: &str, cx: &mut Context<Self>) {
        let mission = self.full_mission;
        let kept = mission
            .and_then(|serial| {
                self.with_chat(serial, |browser| {
                    let offer = browser
                        .sidebar
                        .missions
                        .snapshot(&browser.sidebar.mission)?
                        .offers
                        .iter()
                        .find(|offer| {
                            offer.state == OfferState::Open
                                && offer.proposal.title == title
                                && offer.proposal.text == text
                        })?
                        .id
                        .clone();
                    browser.act_on_mission(Intent::Keep { offer, keep: true }, cx);
                    Some(())
                })
            })
            .flatten()
            .is_some();
        if !kept && let Some(vault) = self.profile_vault(cx) {
            vault.update(cx, |vault, cx| {
                vault.change(cx, |store| store.add_answer(title, text));
            });
        }
    }

    /// The Full Agent's mission is over: its view says how it ended.
    pub(crate) fn end_full_mission(
        &mut self,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        self.full_mission = None;
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| home.live_finished(result, cx));
        }
        cx.notify();
    }

    pub(super) fn focus_full_prompt(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.full_agent
            && let Some(home) = &self.agent
        {
            home.update(cx, |home, cx| home.focus_live_prompt(window, cx));
        }
    }

    /// Ends the Full Agent's mission when its chat's run ended with no word of it to the view: its
    /// tab closed, or every run of the window was stopped at once. A mission always ends in view.
    pub(crate) fn sync_full_mission(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(serial) = self.full_mission
            && !self.sidebar.chat_running(serial)
        {
            self.end_full_mission(Err(t("Stopped.").into()), cx);
            self.focus_full_prompt(window, cx);
        }
    }

    /// Shows a change of its mission in the Full Agent, as the panel shows it in its chat
    /// (`events.rs`): both draw the same changes. The person's own words in the Full Agent are
    /// already on its screen; a question answered or skipped in the panel closes here too.
    pub(super) fn show_in_full_agent(&mut self, change: &Change, cx: &mut Context<Self>) {
        let Some(home) = self.agent.clone() else {
            return;
        };
        match change {
            Change::Step { text } | Change::Note { text, .. } => {
                home.update(cx, |home, cx| home.live_progress(text.clone(), cx));
            }
            Change::Draft {
                note: DraftNote::Checking { answer, .. },
            } => {
                let text =
                    format!("A web search drafted an answer, being checked on the page: {answer}");
                home.update(cx, |home, cx| home.live_progress(text, cx));
            }
            Change::Resources { events } => {
                home.update(cx, |home, cx| home.live_resources(events.clone(), cx));
            }
            Change::Plan { plan } => home.update(cx, |home, cx| home.live_plan(plan.clone(), cx)),
            Change::Asked { question } => {
                let question = live_question(question);
                home.update(cx, |home, cx| home.live_question(question, cx));
            }
            Change::Handoff { message } => {
                home.update(cx, |home, cx| home.live_paused(message.clone(), cx));
            }
            Change::Awaiting { .. } => home.update(cx, |home, cx| home.live_awaiting(cx)),
            Change::Resumed => home.update(cx, |home, cx| home.live_resumed(cx)),
            Change::TakenOver => home.update(cx, |home, cx| home.live_taken(true, cx)),
            Change::GivenBack => home.update(cx, |home, cx| home.live_taken(false, cx)),
            Change::Answered { ask, said, .. } => {
                let said = shown_said(said);
                home.update(cx, |home, cx| {
                    home.live_question_closed(&ask.id, Some(said), cx)
                });
            }
            Change::Skipped { ask } => {
                home.update(cx, |home, cx| home.live_question_closed(&ask.id, None, cx));
            }
            Change::Offered { proposals } => {
                let headline = asks::offer(proposals.len());
                let answers = proposals
                    .iter()
                    .map(|proposal| (proposal.title.clone(), proposal.text.clone()))
                    .collect();
                home.update(cx, |home, cx| home.live_offer(headline, answers, cx));
            }
            Change::Fact { question } => {
                let kept = self.keeps_vault();
                home.update(cx, |home, cx| home.live_fact(question.clone(), kept, cx));
            }
            Change::Picture { path } => {
                if let Some(image) = self.sidebar.pictures.get(path).cloned() {
                    let path = path.clone();
                    home.update(cx, |home, cx| home.live_picture(image, path, cx));
                }
            }
            Change::Finished { answered, text, .. } => {
                let result = if *answered {
                    Ok(text.clone())
                } else {
                    Err(text.clone())
                };
                self.end_full_mission(result, cx);
            }
            // What only the panel draws (a slow call's status, the drafts being written, the
            // sources), what the Full Agent shows as the person does it (a new run, their words,
            // a yes-or-no, a kept answer), and a stop, which `stop_agent` tells it.
            Change::Begun { .. }
            | Change::Said { .. }
            | Change::Status { .. }
            | Change::Draft { .. }
            | Change::Kept { .. }
            | Change::FactAnswered { .. }
            | Change::Stopped { .. } => {}
        }
    }
}

/// A run's question as the Full Agent asks it.
fn live_question(question: &Question) -> LiveQuestion {
    LiveQuestion {
        id: question.id.clone(),
        text: question.text.clone(),
        choices: super::view::choice::card_choices(&question.options),
        why: question.why.clone(),
        kind: live_kind(question),
    }
}

/// The kind of a run's question in the Full Agent: the harness's (`AskKind::of`), which the panel
/// goes by too, so that a question has the same kind and its answer goes the same way in both.
fn live_kind(question: &Question) -> LiveQuestionKind {
    match AskKind::of(question) {
        AskKind::ToolPermission => LiveQuestionKind::ToolPermission,
        AskKind::Permission => LiveQuestionKind::Permission,
        AskKind::Detail { about, private } => LiveQuestionKind::Detail { about, private },
        AskKind::Private => LiveQuestionKind::Private,
        AskKind::Reply => LiveQuestionKind::Reply,
    }
}

#[cfg(test)]
mod tests {
    use super::{super::ask::asks_detail, *};

    fn question(about: &str, private: bool, tool: bool, vault: bool) -> Question {
        Question {
            id: "q1".into(),
            text: "Which one?".into(),
            about: about.into(),
            private,
            tool,
            vault: vault.then(|| "card".into()),
            ..Question::default()
        }
    }

    #[test]
    fn a_question_is_a_detail_in_the_full_agent_when_the_panel_gives_it_a_detail_card() {
        let questions = [
            question("", false, false, false),
            question("", true, false, false),
            question("Mobile phone number", false, false, false),
            question("Passport number", true, false, false),
            question("Card number", false, false, true),
            question("", false, true, false),
        ];
        for question in &questions {
            assert_eq!(
                matches!(live_kind(question), LiveQuestionKind::Detail { .. }),
                asks_detail(question),
                "{question:?}"
            );
        }
    }

    #[test]
    fn a_question_that_needs_a_decision_asks_for_one_in_both_views() {
        let tool = question("", false, true, false);
        let vault = question("Card number", false, false, true);
        assert!(tool.needs_decision() && vault.needs_decision());
        assert!(matches!(live_kind(&tool), LiveQuestionKind::ToolPermission));
        assert!(matches!(live_kind(&vault), LiveQuestionKind::Permission));
    }
}
