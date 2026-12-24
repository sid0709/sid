//! The panel's own ways for a benchmark's task (`app/bench.rs`): the task typed as a person would type it, how the run
//! stands, and what an absent person answers.

use gpui::Context;
use sid_harness::mission::{AskState, Intent};

use crate::{app::bench::Standing, window::BrowserWindow};

impl BrowserWindow {
    /// Types `task` into the panel of the tab in front, which begins a run.
    pub(crate) fn bench_begin(
        &mut self,
        task: String,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if !self.uses_ai() {
            return Err("The agent cannot run here: Sid has no model to use.".into());
        }
        self.sidebar.set_open(true);
        self.follow_active_chat(cx);
        let acted = self.act_on_mission(Intent::Type { text: task }, cx);
        if acted.effects.refused.is_some() {
            return Err(acted
                .refusal()
                .unwrap_or_else(|| "The agent refused the task.".into()));
        }
        if acted.began == Some(false) {
            return Err("The agent did not begin a run.".into());
        }
        cx.notify();
        Ok(())
    }

    /// What the person could do in the panel, done for them.
    pub(crate) fn bench_intent(&mut self, intent: Intent, cx: &mut Context<Self>) {
        self.follow_active_chat(cx);
        self.act_on_mission(intent, cx);
        cx.notify();
    }

    /// The same for the chat on screen as it is, without following the tab in front: for a chat brought in for it.
    pub(crate) fn bench_tell(&mut self, intent: Intent, cx: &mut Context<Self>) {
        self.act_on_mission(intent, cx);
        cx.notify();
    }

    /// The number of the chat on screen, and the name its files are kept under.
    pub(crate) fn bench_serial(&self) -> u64 {
        self.sidebar.serial
    }

    pub(crate) fn bench_chat(&self) -> Option<String> {
        self.sidebar.chat_id.clone()
    }

    pub(crate) fn bench_standing(&self) -> Standing {
        let mission = self.sidebar.missions.snapshot(&self.sidebar.mission);
        Standing {
            run: mission
                .map(|mission| mission.run.clone())
                .unwrap_or_default(),
            ended: mission
                .and_then(|mission| mission.ended.as_ref())
                .map(|ending| (ending.how, ending.text.clone())),
            asks: mission
                .into_iter()
                .flat_map(|mission| &mission.asks)
                .filter(|ask| ask.state == AskState::Open)
                .map(|ask| (ask.id.clone(), ask.question.needs_decision()))
                .collect(),
            cost: super::timer::run_cost(&self.sidebar.chat.snapshot(), 0),
        }
    }
}
