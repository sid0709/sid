//! The harness's keeper of the person's diary and Memory Vault, as a window hands it what it needs
//! (`sid_harness::mission::Keeper`, docs/diary-memory-keys.md §3): the profile's folder, the
//! language answers are written in, and the person's provider with the models they chose. The
//! keeper decides what is kept, by which model and when; the window only tells it what happened and
//! draws what it hands back. A window that keeps nothing (a guest's, a private one) has none.

use std::path::PathBuf;

use gpui::{App, Context};
use sid_harness::mission::{Keeper, keeper};

use crate::{agent_settings::AgentHub, window::BrowserWindow};

impl BrowserWindow {
    /// The folder of the window's profile, which keeps its diary and its Memory Vault; none for a
    /// window that keeps nothing.
    pub(crate) fn keeping_folder(&self) -> Option<PathBuf> {
        if self.kind.is_private() {
            return None;
        }
        self.profile_id?;
        Some(self.session_file.as_ref()?.parent()?.to_path_buf())
    }

    /// The keeper of the window's profile: with the person's provider and models when `models`
    /// (what a model writes asks for them, which reads the provider's settings), else without.
    pub(crate) fn keeper(&self, models: bool, cx: &App) -> Option<Keeper> {
        let folder = self.keeping_folder()?;
        let language =
            browser_core::translation_language(&self.profile.preferences.agent.answer_language)
                .map(|(_, name)| name.to_owned())
                .unwrap_or_default();
        let keeper = Keeper::new(folder, language);
        if !models {
            return Some(keeper);
        }
        let hub = cx.try_global::<AgentHub>()?;
        match crate::sidebar::agent::keeping_clients(hub) {
            Ok((clients, models)) => Some(keeper.with_models(clients, models)),
            // No provider: nothing a model writes can be kept.
            Err(_) => None,
        }
    }

    /// Hands the keeper the diary's summaries when they are due: the past days once a day as Sid
    /// runs, and today when the Diary page is opened. The page is drawn again when one was written.
    pub(crate) fn watch_diary(&mut self, cx: &mut Context<Self>) {
        let opened = self.internal_pages.take_diary_opened();
        let Some(folder) = self.keeping_folder() else {
            return;
        };
        if !opened && !keeper::wants_summaries(&folder) {
            return;
        }
        // With no provider the keeper still takes its turn, once a day, and says it has no model.
        let Some(keeper) = self.keeper(true, cx).or_else(|| self.keeper(false, cx)) else {
            return;
        };
        let (written, heard) = futures::channel::mpsc::unbounded::<Vec<String>>();
        keeper.summarize(opened, move |days| {
            let _ = written.unbounded_send(days);
        });
        cx.spawn(async move |browser, cx| {
            use futures::StreamExt as _;
            let mut heard = heard;
            while heard.next().await.is_some() {
                if browser
                    .update(cx, |browser, _| browser.refresh_diary_page())
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    /// Draws the Diary page again where it is open.
    fn refresh_diary_page(&self) {
        if self
            .tabs
            .active()
            .is_some_and(|tab| tab.address.starts_with("sid://settings/diary"))
        {
            self.command(browser_core::NavigationCommand::Reload);
        }
    }
}
