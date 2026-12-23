//! What the person says and does in the Full Agent: a mission begins, or one there is hears it (`mission.rs`). Files that go
//! with the words stand in the view's composer, on their way, until the mission's chat has its copies and the words were
//! taken (`files/handing.rs`); else they are back there, and the words with them.

use browser_core::{NEW_TAB, TabId};
use gpui::{Context, Window};
use sid_harness::{
    mission::{AskAnswer, Intent, MissionSnapshot},
    work::Handed,
};

use crate::{
    agent_settings::AgentHub,
    locale::t,
    sidebar::files::{Back, Message, send},
    window::BrowserWindow,
};

/// Why what the person did in a mission was not done.
enum Untold {
    /// Its next run could not begin.
    NotBegun(String),
    /// It cannot be done as things are. Nothing to say when the view shows that already, as with a question that closed.
    Refused(Option<String>),
}

impl Untold {
    fn why(self) -> Option<String> {
        match self {
            Self::NotBegun(why) => Some(why),
            Self::Refused(why) => why,
        }
    }
}

impl BrowserWindow {
    /// Begins a mission as the panel begins a task, in a blank tab whose chat is new: nothing the person has open,
    /// and nothing said in another chat, is given to it unasked. It runs beside the missions there are, and begins
    /// once its chat has the files that go with the words.
    pub(super) fn start_full_mission(
        &mut self,
        goal: String,
        files: Vec<Handed>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = cx.global::<AgentHub>().provider() {
            if let Some(home) = self.agent.as_ref().filter(|_| !files.is_empty()) {
                home.update(cx, |home, cx| home.files_came_back(None, cx));
            }
            self.full_agent_could_not_begin(goal, error, cx);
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
        let serial = self.sidebar.serial();
        // A tab that was opened for the mission goes when that does not begin.
        let undo = move |browser: &mut Self| {
            if blank.is_none() {
                browser.change_tabs(|tabs| tabs.close(tab));
            }
        };
        if files.is_empty() {
            if let Err(why) = self.begin_full_mission(serial, tab, goal.clone(), cx) {
                undo(self);
                self.full_agent_could_not_begin(goal, why, cx);
            }
            return;
        }
        let message = Message {
            chat: serial,
            words: goal.clone(),
            files,
        };
        send(
            self,
            message,
            window,
            cx,
            move |browser, goal, _, cx| match browser.begin_full_mission(serial, tab, goal, cx) {
                Ok(()) => true,
                Err(why) => {
                    browser.say_in_full_agent(why, cx);
                    false
                }
            },
            move |browser, went, _, cx| {
                if went.is_err() {
                    undo(browser);
                }
                browser.full_message_went(serial, goal, went, cx);
            },
        );
    }

    /// Begins the mission of the chat numbered `serial` in its tab. Why it could not begin, when it did not.
    fn begin_full_mission(
        &mut self,
        serial: u64,
        tab: TabId,
        goal: String,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let why = self.with_chat(serial, |browser| {
            let began = browser.begin_run(tab, goal, false, cx) && browser.sidebar.run.is_some();
            // Why it could not begin is the last line of the tab's chat.
            (!began)
                .then(|| browser.sidebar.last_line())
                .map(Option::unwrap_or_default)
        });
        match why {
            Some(None) => {
                self.full.serials.retain(|known| *known != serial);
                self.full.serials.insert(0, serial);
                Ok(())
            }
            Some(Some(why)) if !why.is_empty() => Err(why),
            _ => Err(t("Stopped.").into()),
        }
    }

    /// What the person did in a mission of the Full Agent, through the one rule of both views (`mission.rs`). The
    /// mission's chat may wait out of sight, its run going on: it comes in for this. What was not done is said in
    /// the view, and the person who takes the tab over is shown it, in the browser.
    pub(super) fn tell_full_mission(
        &mut self,
        serial: u64,
        intent: Intent,
        files: Vec<Handed>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !files.is_empty() {
            self.tell_full_mission_with(serial, intent, files, window, cx);
            return;
        }
        let typed = match &intent {
            Intent::Type { text } => Some(text.clone()),
            _ => None,
        };
        let Err(untold) = self.tell_mission(serial, intent, window, cx) else {
            return;
        };
        match (untold, typed) {
            (Untold::NotBegun(why), Some(words)) => self.full_agent_could_not_begin(words, why, cx),
            (untold, _) => {
                if let Some(why) = untold.why() {
                    self.say_in_full_agent(why, cx);
                }
            }
        }
    }

    /// Carries out what the person did in a mission. Why it was not done, when it was not.
    fn tell_mission(
        &mut self,
        serial: u64,
        intent: Intent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Untold> {
        if !self.sidebar.chat_running(serial) {
            // Words that begin the mission's next run need a model to call, as a new mission does.
            if matches!(intent, Intent::Type { .. }) {
                let provider = cx.global::<AgentHub>().provider();
                provider.map_err(Untold::NotBegun)?;
            }
            self.front_full_mission_tab(serial, window, cx);
        }
        let acted = self.with_chat(serial, |browser| {
            let acted = browser.act_on_mission_with(intent, false, cx);
            // Why a run could not begin is the last line of the mission's chat.
            let why = (acted.began == Some(false))
                .then(|| browser.sidebar.last_line())
                .flatten();
            (acted, why)
        });
        let Some((acted, why)) = acted else {
            let gone = t("That mission is no longer open.").into();
            return Err(Untold::Refused(Some(gone)));
        };
        if acted.began == Some(false) {
            let why = why.unwrap_or_else(|| t("Stopped.").into());
            return Err(Untold::NotBegun(why));
        }
        if acted.effects.refused.is_some() {
            return Err(Untold::Refused(acted.refusal()));
        }
        if acted.effects.begin.is_some()
            && !self.sidebar.chat_running(serial)
            && let Err(error) = cx.global::<AgentHub>().provider()
        {
            // The task waits in the mission's chat for a model to call.
            self.say_in_full_agent(error, cx);
        }
        if acted.effects.taken == Some(true) {
            // The person is shown the tab they took, with its chat beside it: that is where they give it back.
            self.open_full_mission_tab(serial, window, cx);
            self.sidebar.set_open(true);
            window.refresh();
        }
        Ok(())
    }

    /// Says the words of `intent` in a mission, once its chat has its copies of the files that go with them.
    fn tell_full_mission_with(
        &mut self,
        serial: u64,
        intent: Intent,
        files: Vec<Handed>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let words = words_of(&intent).to_owned();
        let message = Message {
            chat: serial,
            words: words.clone(),
            files,
        };
        send(
            self,
            message,
            window,
            cx,
            move |browser, words, window, cx| {
                let intent = with_words(intent, words, browser.sidebar.snapshot_of(serial));
                match browser.tell_mission(serial, intent, window, cx) {
                    Ok(()) => true,
                    Err(untold) => {
                        if let Some(why) = untold.why() {
                            browser.say_in_full_agent(why, cx);
                        }
                        false
                    }
                }
            },
            move |browser, went, _, cx| browser.full_message_went(serial, words, went, cx),
        );
    }

    /// Brings the tab of a mission with no run going on to the front, in the browser behind the view: what the
    /// person does next may begin its next run, and a run begins in the tab in front, as a new mission's does.
    fn front_full_mission_tab(&mut self, serial: u64, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self
            .with_chat(serial, |browser| browser.sidebar.shown_tab())
            .flatten();
        let front = self.tabs.active().map(|tab| tab.id);
        if let Some(tab) = tab.filter(|tab| Some(*tab) != front)
            && self.tabs.activate(tab)
        {
            self.dismiss_popup();
            self.selection_changed(window, cx);
        }
    }

    /// How it went with a message that files go with: they leave the composer, or all of it is there again.
    fn full_message_went(
        &mut self,
        serial: u64,
        words: String,
        went: Result<(), Back>,
        cx: &mut Context<Self>,
    ) {
        let Some(home) = self.agent.clone() else {
            return;
        };
        // A mission that was stopped meanwhile says so itself.
        let gone = went == Err(Back::CalledOff) && self.sidebar.snapshot_of(serial).is_none();
        home.update(cx, |home, cx| match went {
            Ok(()) => home.files_went(cx),
            Err(back) => {
                home.files_came_back(back.unfit(), cx);
                home.words_came_back(words, cx);
            }
        });
        if gone {
            self.say_in_full_agent(t("That mission is no longer open.").into(), cx);
        }
        self.sync_full_missions(cx);
    }
}

/// The person's own words in what they did, which are none when they handed over files alone.
fn words_of(intent: &Intent) -> &str {
    match intent {
        Intent::Type { text }
        | Intent::Answer {
            answer: AskAnswer::Text { text },
            ..
        } => text,
        _ => "",
    }
}

/// The intent with these words. An answer to a question that closed while its files were on their way is said like any other
/// words.
fn with_words(intent: Intent, text: String, mission: Option<&MissionSnapshot>) -> Intent {
    let open = |ask| mission.is_some_and(|mission| mission.open_ask(ask).is_some());
    match intent {
        Intent::Answer { ask, .. } if open(&ask) => Intent::Answer {
            ask,
            answer: AskAnswer::Text { text },
        },
        _ => Intent::Type { text },
    }
}

#[cfg(test)]
mod tests {
    use sid_harness::{
        mission::{AskId, Change, MissionHost},
        run::Question,
    };

    use super::*;

    #[test]
    fn an_answer_whose_question_closed_meanwhile_is_said_like_other_words() {
        let mut host = MissionHost::new(None);
        let mission = host.open();
        host.record(
            &mission,
            Change::Begun {
                goal: "Find a lamp".into(),
            },
        );
        let question = Question {
            id: "q1".into(),
            text: "Which of the two?".into(),
            ..Question::default()
        };
        host.record(&mission, Change::Asked { question });
        let ask = AskId {
            leg: 1,
            id: "q1".into(),
        };
        let text = |text: &str| AskAnswer::Text { text: text.into() };
        let answer = Intent::Answer {
            ask: ask.clone(),
            answer: text(""),
        };
        let said = |host: &MissionHost, intent: &Intent| {
            with_words(intent.clone(), "a.pdf".into(), host.snapshot(&mission))
        };
        // Files alone answer with their names.
        let named = Intent::Answer {
            ask: ask.clone(),
            answer: text("a.pdf"),
        };
        assert_eq!(said(&host, &answer), named);
        let words = Intent::Type {
            text: "a.pdf".into(),
        };
        assert_eq!(
            said(
                &host,
                &Intent::Type {
                    text: String::new()
                }
            ),
            words
        );
        let (said_, card) = ("The second".to_owned(), "The second".to_owned());
        host.record(
            &mission,
            Change::Answered {
                ask,
                said: said_,
                card,
            },
        );
        assert_eq!(said(&host, &answer), words);
        assert_eq!(with_words(answer, "a.pdf".into(), None), words);
    }
}
