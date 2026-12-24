//! The end of the chat while a task is on that has no card (`run_card.rs`), as a question about words the person picked:
//! what it has come to so far, and the buttons that go on with a run or hand its tab over.

use gpui::{Context, Div, prelude::*};

use super::{
    super::{Sidebar, timer::live_row},
    parts::text_button,
};
use crate::{lively::Palette, window::BrowserWindow};

impl Sidebar {
    pub(super) fn run_controls(
        &self,
        mut flow: Div,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        if let Some(count) = self.count() {
            flow = flow.child(live_row(palette, count));
        }
        if self.waiting && !self.awaiting && self.questions.is_empty() {
            flow = flow.child(
                text_button(
                    "sid-resume".into(),
                    crate::locale::t("Continue").into(),
                    palette,
                )
                .on_click(cx.listener(|browser, _, _, cx| {
                    browser.act_on_mission(sid_harness::mission::Intent::Continue, cx);
                })),
            );
        }
        // The person's hand on the run's tab (docs/full-agent-harness.md): they take it
        // over while the run works, and give it back once they are done with the page.
        let mission = self.missions.snapshot(&self.mission);
        if mission.is_some_and(|mission| mission.taken) {
            flow = flow.child(
                text_button(
                    "sid-give-back".into(),
                    crate::locale::t("Give back to Sid").into(),
                    palette,
                )
                .on_click(cx.listener(|browser, _, _, cx| {
                    browser.act_on_mission(sid_harness::mission::Intent::GiveBack, cx);
                })),
            );
        } else if self.run.is_some() && mission.is_some_and(|mission| mission.can_take_over()) {
            flow = flow.child(
                text_button(
                    "sid-take-over".into(),
                    crate::locale::t("Take over").into(),
                    palette,
                )
                .on_click(cx.listener(|browser, _, window, cx| browser.take_over(window, cx))),
            );
        }
        flow
    }

    /// Under a chat whose last task did not come to its end, the button that takes it up again, told where it stood.
    pub(super) fn offer_continue(
        &self,
        flow: Div,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        if self.has_run() || self.selection.is_some() || !self.chat.unfinished() {
            return flow;
        }
        flow.child(
            text_button(
                "sid-continue-task".into(),
                crate::locale::t("Continue this task").into(),
                palette,
            )
            .debug_selector(|| "continue task".into())
            .on_click(cx.listener(|browser, _, window, cx| browser.continue_task(window, cx))),
        )
    }
}
