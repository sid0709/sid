//! The agent's run history for the page of runs (`sid://settings/system/runs`): the runs folder is
//! read away from the window's thread when the page is shown, and what was read is kept while the
//! page stays shown. Leaving the page drops it, with the pictures it drew, so that the page reads
//! the folder again the next time it is shown.

mod read;

use std::{path::PathBuf, sync::Arc};

use browser_core::Route;
use gpui::{App, AppContext as _, Context, Window};

use super::BrowserWindow;
use crate::agent_settings::AgentHub;

pub(crate) use read::{List, Run, View};

/// The page, as its address is written.
const PAGE: &str = "sid://settings/system/runs";

/// What the page asks the folder for: the runs, or one of them by its folder's name.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub folder: PathBuf,
    pub run: Option<String>,
}

pub(crate) struct History {
    asked: Asked,
    /// None while the folder is being read.
    view: Option<Arc<View>>,
}

impl BrowserWindow {
    /// What the page of runs asks for, when the page is the one in front and the window keeps
    /// runs: a private window keeps none.
    fn runs_asked(&self, cx: &App) -> Option<Asked> {
        if self.kind.is_private() {
            return None;
        }
        let tab = self.tabs.active()?;
        if !tab.address.starts_with(PAGE) {
            return None;
        }
        let Route::Page(url) = browser_core::route(&tab.address)? else {
            return None;
        };
        if url.path != "system/runs" {
            return None;
        }
        let run = url::form_urlencoded::parse(url.query.as_bytes())
            .find(|(key, _)| key == "run")
            .map(|(_, value)| value.into_owned());
        let folder = cx.try_global::<AgentHub>()?.runs_folder();
        Some(Asked { folder, run })
    }

    /// What the page of runs in front shows: none for a window that keeps no runs, and none of its
    /// view while the folder is being read.
    pub(crate) fn run_history(&self, cx: &App) -> Option<Option<Arc<View>>> {
        let asked = self.runs_asked(cx)?;
        Some(
            self.run_history
                .as_ref()
                .filter(|history| history.asked == asked)
                .and_then(|history| history.view.clone()),
        )
    }

    /// Reads the folder when the page asks for something it has not read, and lets go of what it
    /// read when the page is left.
    pub(super) fn watch_run_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.runs_asked(cx);
        if self.run_history.as_ref().map(|history| &history.asked) == asked.as_ref() {
            return;
        }
        if let Some(History {
            view: Some(view), ..
        }) = self.run_history.take()
            && let View::Run(run) = &*view
        {
            for picture in run.pictures() {
                let _ = window.drop_image(picture.clone());
            }
        }
        let Some(asked) = asked else {
            return;
        };
        self.run_history = Some(History {
            asked: asked.clone(),
            view: None,
        });
        let wanted = asked.clone();
        let work =
            cx.background_spawn(async move { read::read(&wanted.folder, wanted.run.as_deref()) });
        cx.spawn(async move |browser, cx| {
            let view = work.await;
            let _ = browser.update(cx, |browser, cx| {
                if let Some(history) = browser
                    .run_history
                    .as_mut()
                    .filter(|history| history.asked == asked)
                {
                    history.view = Some(Arc::new(view));
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
