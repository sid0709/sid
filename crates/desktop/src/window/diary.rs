//! The person's diary in the window (the harness's `person::diary`, docs/diary-memory-keys.md §4): each order the
//! person gives the agent, in the panel or in Full Agent, is kept off the window's thread, and the days that are due
//! are summarized in the background: a past day once Sid runs on a later one, today when the Diary page is opened. A
//! window that keeps nothing (a guest's, a private one) keeps no order and has no diary.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use gpui::{AppContext as _, Context, Global};
use sid_harness::{
    diary::{self, NewOrder, View},
    ports::Model,
    secrets::Secrets,
};

use crate::{
    agent_settings::AgentHub,
    window::{BrowserWindow, local_now},
};

/// The diaries being summarized now, and the day each was last looked at, by the profile's folder: one summary at a
/// time for a profile, whichever of its windows asks, and its past days looked at once a day.
#[derive(Clone, Default)]
struct Summaries(Arc<Mutex<HashMap<PathBuf, Looked>>>);

#[derive(Default)]
struct Looked {
    running: bool,
    day: String,
    /// Today was asked for while a summary ran: it is looked at again once that one ends.
    again: bool,
}

impl Global for Summaries {}

impl Summaries {
    /// Takes the profile's turn to summarize, when it is free and, unless `with_today`, not yet looked at today.
    fn begin(&self, folder: &PathBuf, today: &str, with_today: bool) -> bool {
        let mut looked = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let state = looked.entry(folder.clone()).or_default();
        if state.running {
            state.again |= with_today;
            return false;
        }
        if !with_today && state.day == today {
            return false;
        }
        state.running = true;
        state.day = today.to_owned();
        true
    }

    /// Ends the profile's turn. Whether today was asked for meanwhile.
    fn end(&self, folder: &PathBuf) -> bool {
        let mut looked = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        looked.get_mut(folder).is_some_and(|state| {
            state.running = false;
            std::mem::take(&mut state.again)
        })
    }
}

impl BrowserWindow {
    /// The folder of the window's profile, which keeps its diary and its Memory Vault; none for a window that keeps
    /// nothing.
    pub(crate) fn keeping_folder(&self) -> Option<PathBuf> {
        if self.kind.is_private() {
            return None;
        }
        self.profile_id?;
        Some(self.session_file.as_ref()?.parent()?.to_path_buf())
    }

    /// Keeps an order the person gave the agent (`Effects::order`) in `mission`, in the panel or, `full`, in Full
    /// Agent.
    pub(crate) fn record_order(&mut self, text: &str, mission: &str, full: bool, cx: &mut Context<Self>) {
        let Some(folder) = self.keeping_folder() else {
            return;
        };
        let text = text.to_owned();
        let mission = mission.to_owned();
        let view = if full { View::FullAgent } else { View::Panel };
        let at = local_now();
        cx.background_spawn(async move {
            let order = NewOrder { text: &text, view, mission: &mission, at };
            if let Err(error) = diary::record(&folder, order, &Secrets::default()) {
                eprintln!("Sid: the diary could not keep an order: {error}");
            }
        })
        .detach();
    }

    /// Looks at the diary's past days once a day, as Sid runs, and has the summary of each one due written.
    pub(crate) fn watch_diary(&mut self, cx: &mut Context<Self>) {
        if self.internal_pages.take_diary_opened() {
            self.summarize_diary(true, cx);
        } else {
            self.summarize_diary(false, cx);
        }
    }

    /// Has the summary model (else the driving model) write the summaries due in the profile's diary, on a thread of
    /// its own: the past days, and today as well when `with_today`. The Diary page is drawn again when one was written.
    fn summarize_diary(&mut self, with_today: bool, cx: &mut Context<Self>) {
        let Some(folder) = self.keeping_folder() else {
            return;
        };
        let now = local_now();
        let today = diary::day_of(now);
        let summaries = cx.default_global::<Summaries>().clone();
        let Some(hub) = cx.try_global::<AgentHub>().cloned() else {
            return;
        };
        if !summaries.begin(&folder, &today, with_today) {
            return;
        }
        let language = browser_core::translation_language(&self.profile.preferences.agent.answer_language)
            .map(|(_, name)| name.to_owned())
            .unwrap_or_default();
        let (sender, receiver) = futures::channel::oneshot::channel();
        let working = folder.clone();
        let started = std::thread::Builder::new()
            .name("sid-diary".into())
            .spawn(move || {
                // A diary with nothing due asks for no model, so a profile with no key says nothing.
                let summarized = if diary::load(&working).due(&today, with_today).is_empty() {
                    Ok(Vec::new())
                } else {
                    summary_model(&hub).and_then(|model| {
                        diary::summarize_due(&working, model.as_ref(), &language, &today, with_today, diary::millis(now))
                    })
                };
                let _ = sender.send(summarized);
            });
        if started.is_err() {
            summaries.end(&folder);
            return;
        }
        cx.spawn(async move |browser, cx| {
            let summarized = receiver.await.unwrap_or_else(|_| Err("the summary stopped".into()));
            let again = summaries.end(&folder);
            if let Err(error) = &summarized {
                eprintln!("Sid: the diary's summary was not written: {error}");
            }
            let written = summarized.is_ok_and(|days| !days.is_empty());
            let _ = browser.update(cx, |browser, cx| {
                if written {
                    browser.refresh_diary_page();
                }
                if again {
                    browser.summarize_diary(true, cx);
                }
            });
        })
        .detach();
    }

    /// Draws the Diary page again where it is open.
    fn refresh_diary_page(&self) {
        if self.tabs.active().is_some_and(|tab| tab.address.starts_with("sid://settings/diary")) {
            self.command(browser_core::NavigationCommand::Reload);
        }
    }
}

/// The model the person chose to summarize with, else the one that drives the page, on their provider.
pub(crate) fn summary_model(hub: &AgentHub) -> Result<Box<dyn Model + Send + Sync>, String> {
    let settings = hub.settings();
    let model = browser_core::model_id(&settings.summary).unwrap_or(settings.driving_model()).to_owned();
    Ok(Box::new(hub.provider()?.model(&model)))
}
