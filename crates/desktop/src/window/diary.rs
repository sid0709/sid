use browser_core::{DiaryEntry, RunOutcome};

use crate::window::{BrowserWindow, local_now};

impl BrowserWindow {
    pub(crate) fn record_agent_run(&mut self, full_agent: bool, outcome: RunOutcome, elapsed: u64) {
        if self.profile_id.is_none() {
            return;
        }
        let now = local_now();
        self.profile.diary.push(DiaryEntry {
            day: now.date().to_string(),
            time: format!("{:02}:{:02}", now.hour(), now.minute()),
            outcome,
            elapsed_seconds: elapsed,
            full_agent,
        });
        let excess = self.profile.diary.len().saturating_sub(200);
        self.profile.diary.drain(..excess);
        self.save_profile();
    }
}
