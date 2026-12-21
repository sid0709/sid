//! What a program does with the agent through the control socket in debug mode (`app/control/agent.rs`, `sid agent`):
//! the panel's own ways, with the program's words in place of the person's typing, so that a task that failed can be
//! run again as the person ran it and its logs read (docs/debug-relay.md). The chat says when a run came this way.

use std::path::PathBuf;

use gpui::{AppContext as _, Context, Window};
use serde_json::{Value, json};
use sid_harness::mission::Intent;

use super::Entry;
use crate::{agent_settings::AgentHub, window::BrowserWindow};

/// How a program is answered: once, when the work is done.
pub(crate) type Reply = Box<dyn FnOnce(Result<Value, String>) + Send>;

impl BrowserWindow {
    /// Starts the agent with `text`, as if typed into the panel of the tab in front, after opening `url` in a new tab
    /// when it is given. The panel opens, and the chat says the run came from the command line.
    pub(crate) fn relay_run(
        &mut self,
        text: String,
        url: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value, String> {
        if !self.uses_ai() {
            return Err("The agent cannot run here: Sid has no model to use.".into());
        }
        if let Some(url) = url {
            self.open_for_program(url, window, cx)
                .ok_or("The page could not be opened.")?;
        }
        self.sidebar.set_open(true);
        self.follow_active_chat(cx);
        self.sidebar.append(Entry::Activity(
            crate::locale::t("Started from the command line in debug mode").into(),
        ));
        let acted = self.act_on_mission(Intent::Type { text }, cx);
        if acted.effects.refused.is_some() {
            return Err(refused(&acted));
        }
        if acted.began == Some(false) {
            return Err("The agent did not begin a run.".into());
        }
        cx.notify();
        Ok(json!({ "began": acted.began, "state": self.relay_state(cx) }))
    }

    /// How the agent of the chat on screen stands: whether a run goes on, the harness's mission (its run state, its
    /// lines, its questions with their ids, how it ended), the folders its runs keep, and the chat in words.
    pub(crate) fn relay_state(&self, cx: &gpui::App) -> Value {
        let runs = cx.global::<AgentHub>().runs_folder();
        let mission = self
            .sidebar
            .missions
            .snapshot(&self.sidebar.mission)
            .and_then(|snapshot| serde_json::to_value(snapshot).ok())
            .unwrap_or(Value::Null);
        let folders: Vec<String> = self
            .sidebar
            .run_names()
            .into_iter()
            .map(|name| runs.join(name).display().to_string())
            .collect();
        json!({
            "running": self.sidebar.has_run(),
            "mission": mission,
            "runs": folders,
            "runs_folder": runs.display().to_string(),
            "conversation": self.sidebar.conversation_text(),
        })
    }

    /// What the person could do in the panel, done for the program: words that answer or go on, a question's answer,
    /// a question skipped, Continue, Stop. How the agent stands after it.
    pub(crate) fn relay_intent(
        &mut self,
        intent: Intent,
        cx: &mut Context<Self>,
    ) -> Result<Value, String> {
        self.follow_active_chat(cx);
        let acted = self.act_on_mission(intent, cx);
        if acted.effects.refused.is_some() {
            return Err(refused(&acted));
        }
        cx.notify();
        Ok(self.relay_state(cx))
    }

    /// Writes the log of the chat on screen to a folder made in `out` (Downloads when none), as the panel's own
    /// button writes it, and answers with where. Nothing is shown in Finder.
    pub(crate) fn relay_logs(
        &mut self,
        out: Option<PathBuf>,
        reply: Reply,
        cx: &mut Context<Self>,
    ) {
        let parent = out.unwrap_or_else(|| {
            dirs::download_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_else(|| PathBuf::from("."))
        });
        let export = self.agent_log_export(parent, cx);
        cx.background_spawn(async move {
            reply(
                super::logs::write(&export)
                    .map(|folder| json!({ "folder": folder.display().to_string() }))
                    .map_err(|error| format!("The logs could not be saved: {error}")),
            );
        })
        .detach();
    }
}

/// Why the harness did not carry out what was asked, in the panel's words, or its own name for it.
fn refused(acted: &super::mission::Acted) -> String {
    acted
        .refusal()
        .unwrap_or_else(|| format!("Not done: {:?}.", acted.effects.refused))
}
