//! The agent requests of the window: sending a task, answering a question, stopping a run.

use super::*;

impl BrowserWindow {
    pub(crate) fn open_agent_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_builtin("sid://settings/agent", window, cx);
    }

    pub(crate) fn submit_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What is sent goes to the chat of the tab in front.
        self.follow_active_chat(cx);
        let text = self.sidebar.input.read(cx).text().trim().to_owned();
        if text.is_empty() || self.sidebar.selection.is_some() || !self.uses_ai() {
            return;
        }
        self.sidebar.composer.cancel_voice();
        // A question about the browsing history, asked as the History page asks it: never a run,
        // and the model is told the history only because the person asked so here.
        if let Some(question) = history_question(&text) {
            if question.is_empty() {
                self.sidebar.say(crate::locale::t(
                    "Write what you remember after @history, for example: @history the recipe I saw last week",
                ));
            } else {
                self.sidebar
                    .input
                    .update(cx, |input, cx| input.set_text("", cx));
                self.ask_about_history(question.chars().take(300).collect(), window, cx);
            }
            cx.notify();
            return;
        }
        // The words the person chose to give a question's card, in place of its answers.
        if let Some(id) = self.sidebar.answering.take()
            && self
                .sidebar
                .questions
                .iter()
                .any(|question| question.id == id)
        {
            self.answer_agent(&id, text, None, cx);
            self.sidebar
                .input
                .update(cx, |input, cx| input.set_text("", cx));
            window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
            cx.notify();
            return;
        }
        // The words go through the one rule of both views (`mission.rs`): with no run going on they begin one;
        // otherwise they answer the run's first plain question, or the run goes on with them.
        let acted = self.act_on_mission(sid_harness::mission::Intent::Type { text }, cx);
        if acted.effects.refused.is_some() || acted.began == Some(false) {
            // The words stay in the field, and the chat says why.
            return;
        }
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text("", cx));
        window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
        cx.notify();
    }

    /// Sends a task that waited for a model key.
    pub(super) fn start_waiting_task(
        &mut self,
        task: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.follow_active_chat(cx);
        if self.sidebar.has_run() {
            return;
        }
        if let Some(tab) = self.tabs.active().map(|tab| tab.id)
            && self.begin_agent_run(tab, task, cx)
        {
            window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
            cx.notify();
        }
    }

    /// Begins a run of `text` in the tab, with the tabs the person gave the panel as reference, or
    /// says in the chat why it cannot. Whether the chat took the task.
    pub(super) fn begin_agent_run(
        &mut self,
        tab: TabId,
        text: String,
        cx: &mut Context<Self>,
    ) -> bool {
        self.begin_run(tab, text, true, cx)
    }

    /// Begins a run of `text` in the tab's chat, or says there why it cannot: the one way a task
    /// begins, in the panel and in the Full Agent alike. `with_references`: the tabs the person
    /// gave the panel as reference go with it; the Full Agent gives none (its default context,
    /// docs/full-agent-harness.md §3.0). Whether the chat took the task.
    pub(super) fn begin_run(
        &mut self,
        tab: TabId,
        text: String,
        with_references: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.dismiss_popup();
        self.sidebar.history_open = false;
        let occupied = self.background_run_owns(tab);
        if occupied || !self.run_slot_available() {
            self.sidebar.append(Entry::Activity(
                crate::locale::t(if occupied {
                    "This tab already has an agent task."
                } else {
                    "All background run slots are in use."
                })
                .into(),
            ));
            cx.notify();
            return false;
        }
        if cx.global::<AgentHub>().provider().is_err() {
            self.sidebar.has_key = false;
            self.sidebar.append(Entry::User(text.clone()));
            self.sidebar.append(Entry::NeedsKey { task: text });
            return true;
        }
        let kit = self.vault_kit(cx);
        let context = with_references
            .then(|| self.sidebar.tab_context.take())
            .flatten();
        let goal = match &context {
            Some(context) => format!(
                "{text}\n\nThe person gave these open tabs to read as reference; use what they say, and say which tab a fact comes from:\n\n{}",
                context.text
            ),
            None => text.clone(),
        };
        match Run::start(
            tab,
            goal,
            self.sidebar.chat.clone(),
            cx.global::<AgentHub>(),
            &self.profile,
            self.private_store(),
            kit,
        ) {
            Ok(mut run) => {
                // The tabs the run works in show as a group of their own while it works.
                run.group_tabs(&mut self.tabs);
                let mut changes = vec![sid_harness::mission::Change::Begun { goal: text }];
                if let Some(context) = context {
                    let text = crate::locale::phrase(
                        if context.count == 1 {
                            "Reading {} tab given as reference"
                        } else {
                            "Reading {} tabs given as reference"
                        },
                        &[&context.count],
                    );
                    changes.push(sid_harness::mission::Change::Step { text });
                }
                let text = crate::locale::t("Looking at the current tab").to_owned();
                changes.push(sid_harness::mission::Change::Step { text });
                self.sidebar.runs += 1;
                self.sidebar.run = Some(run);
                self.sidebar.begin_task();
                // The run begins in the chat's mission, with the person's words and its first
                // lines, and both views show it from there (`show_change`).
                for change in changes {
                    if let Some(change) = self.record_change(change) {
                        self.show_change(&change, cx);
                    }
                }
                true
            }
            Err(error) => {
                if !matches!(self.sidebar.transcript.last(), Some(Entry::Reply(previous)) if previous == &error)
                {
                    self.sidebar.append(Entry::Reply(error));
                }
                cx.notify();
                false
            }
        }
    }

    /// The person answers a question's card in their own words: the field takes them, for that question.
    pub(super) fn answer_in_own_words(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sidebar.answering = Some(id.to_owned());
        window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
        cx.notify();
    }

    /// A question's button or option, through the one rule of both views (`mission.rs`).
    pub(super) fn answer_agent(
        &mut self,
        id: &str,
        text: String,
        allow: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        let intent = super::mission::answer_intent(self.sidebar.leg(), id, text, allow);
        self.act_on_mission(intent, cx);
    }

    /// Sends the run a command. Whether it took it.
    pub(super) fn tell_agent(&mut self, command: RunCommand, cx: &mut Context<Self>) -> bool {
        let Some(run) = &self.sidebar.run else {
            return false;
        };
        if run.send(command).is_err() {
            self.stop_agent(crate::locale::t("Sid’s connection to the task closed."), cx);
            return false;
        }
        cx.notify();
        true
    }

    pub(crate) fn stop_agent(&mut self, message: &str, cx: &mut Context<Self>) {
        let elapsed = self.sidebar.run.as_ref().map(Run::elapsed);
        let full = self.shows_in_full_agent();
        self.sidebar.stop(&mut self.engine, &mut self.tabs, message);
        if let Some(elapsed) = elapsed {
            self.record_agent_run(full, browser_core::RunOutcome::Stopped, elapsed);
        }
        // The Full Agent, when this chat is its mission, says it stopped too.
        if full {
            self.end_full_mission(Err(message.to_owned()), cx);
        }
        cx.notify();
    }
}

/// The question of a message that begins with `@history`, which goes to the browsing history:
/// empty when nothing follows the word. None for any other message.
fn history_question(text: &str) -> Option<&str> {
    const WORD: &str = "@history";
    let head = text.get(..WORD.len())?;
    let rest = &text[WORD.len()..];
    (head.eq_ignore_ascii_case(WORD) && (rest.is_empty() || rest.starts_with(char::is_whitespace)))
        .then(|| rest.trim())
}

#[cfg(test)]
mod history_tests {
    use super::history_question;

    #[test]
    fn a_message_that_begins_with_at_history_asks_the_browsing_history() {
        assert_eq!(
            history_question("@history the recipe I saw last week"),
            Some("the recipe I saw last week")
        );
        assert_eq!(
            history_question("@History  지난주에 본 글"),
            Some("지난주에 본 글")
        );
        assert_eq!(history_question("@history"), Some(""));
        assert_eq!(history_question("@historyless claim"), None);
        assert_eq!(history_question("Tell me the history of Rome"), None);
        assert_eq!(history_question("@hist"), None);
        assert_eq!(history_question("@기록 무엇"), None);
    }
}
