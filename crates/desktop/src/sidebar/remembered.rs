//! The Memory Vault's lines in the panel's chat (docs/diary-memory-keys.md §5.2): what the harness's keeper changed
//! after a run of a chat's mission is a change of that mission, shown in both views, and Undo takes a memory it added
//! back out (`Intent::Forget`, kept by the keeper). A window that keeps nothing (a guest's, a private one) keeps no
//! memory.

use gpui::Context;
use sid_harness::mission::{Change, MemoryLine};

use super::{Entry, Sidebar};
use crate::window::BrowserWindow;

impl Sidebar {
    /// Marks a memory of the chat's lines as taken back.
    pub(super) fn forgotten(&mut self, memory: &str) {
        for entry in &mut self.transcript {
            if let Entry::Remembered(memories) = entry {
                for line in memories.iter_mut().filter(|line| line.id == memory) {
                    line.undone = true;
                }
            }
        }
    }
}

/// The changes as the chat's log writes them.
pub(super) fn log_text(memories: &[MemoryLine]) -> String {
    let texts: Vec<&str> = memories.iter().map(|line| line.text.as_str()).collect();
    format!("Memory: {}", texts.join(" · "))
}

impl BrowserWindow {
    /// Tells the harness's keeper that the run of the chat on screen ended: its Memory Vault's writer keeps what lasts
    /// of what the person said in it, and what it changed comes back as a change of that mission.
    pub(super) fn remember_after_run(&mut self, cx: &mut Context<Self>) {
        let Some(keeper) = self.keeper(true, cx) else {
            return;
        };
        let mission = self.sidebar.mission.clone();
        let Some(snapshot) = self.sidebar.missions.snapshot(&mission) else {
            return;
        };
        let (sender, receiver) = futures::channel::oneshot::channel();
        keeper.run_ended(snapshot, move |change| {
            let _ = sender.send(change);
        });
        cx.spawn(async move |browser, cx| {
            if let Ok(change) = receiver.await {
                let _ = browser.update(cx, |browser, cx| browser.record_memory_change(&mission, change, cx));
            }
        })
        .detach();
    }

    /// Records a change of the Memory Vault in the mission that ran, and shows it when its chat is on screen.
    fn record_memory_change(&mut self, mission: &str, change: Change, cx: &mut Context<Self>) {
        let recorded = self.sidebar.missions.record(mission, change).map(|event| event.change);
        if let Some(change) = recorded
            && self.sidebar.mission == mission
        {
            self.show_change(&change, cx);
        }
    }
}
