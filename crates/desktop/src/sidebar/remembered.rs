//! The Memory Vault's writer in the window (the harness's `memories::writer`, docs/diary-memory-keys.md §5.2): after
//! a run of a chat's mission it reads what the person said in that run and keeps what lasts, on a thread of its own;
//! what it changed becomes a line of that mission, in both views, and Undo takes a memory it added back out. A window
//! that keeps nothing (a guest's, a private one) keeps no memory.

use gpui::Context;
use sid_harness::{
    diary,
    memories::{self, By, writer},
    mission::{Change, MemoryLine},
};

use super::{Entry, Sidebar};
use crate::{
    agent_settings::AgentHub,
    window::{BrowserWindow, local_now},
};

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
    /// Has the writer keep the Memory Vault after the run of the chat on screen just ended.
    pub(super) fn remember_after_run(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.keeping_folder() else {
            return;
        };
        let mission = self.sidebar.mission.clone();
        let Some(snapshot) = self.sidebar.missions.snapshot(&mission) else {
            return;
        };
        let said = writer::words_of_run(snapshot);
        if !said.iter().any(|said| said.person) {
            return;
        }
        let Some(hub) = cx.try_global::<AgentHub>().cloned() else {
            return;
        };
        let now = local_now();
        let (sender, receiver) = futures::channel::oneshot::channel();
        let started = std::thread::Builder::new()
            .name("sid-memory".into())
            .spawn(move || {
                // A Memory Vault the person keeps by hand asks no model.
                let remembered = if memories::load(&folder).automatic {
                    crate::window::summary_model(&hub).and_then(|model| {
                        writer::remember(&folder, model.as_ref(), &said, &diary::day_of(now), diary::millis(now))
                    })
                } else {
                    Ok(writer::Outcome::default())
                };
                let _ = sender.send(remembered);
            });
        if started.is_err() {
            return;
        }
        cx.spawn(async move |browser, cx| {
            let remembered = receiver.await.unwrap_or_else(|_| Err("the writer stopped".into()));
            match remembered {
                Ok(outcome) if !outcome.changes.is_empty() => {
                    let change = Change::Remembered { memories: MemoryLine::of(&outcome) };
                    let _ = browser.update(cx, |browser, cx| browser.record_memory_change(&mission, change, cx));
                }
                Ok(_) => {}
                Err(error) => eprintln!("Sid: the Memory Vault was not kept after the run: {error}"),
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
        self.show_vault(cx);
    }

    /// Takes a memory the writer added back out of the Memory Vault, as the person (`Effects::forget`).
    pub(super) fn forget_memory(&mut self, memory: &str, cx: &mut Context<Self>) {
        let Some(folder) = self.keeping_folder() else {
            return;
        };
        if let Err(error) = memories::change(&folder, |kept| kept.remove(memory, By::Person)) {
            eprintln!("Sid: the Memory Vault could not take a memory back: {error}");
        }
        self.show_vault(cx);
    }
}
