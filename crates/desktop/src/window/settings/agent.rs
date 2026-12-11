//! What Settings > You and the Agent asks of its window, and the word the window sends its open
//! settings pages when anything they show changes.

use gpui::{Context, Focusable as _, Window};

use crate::{agent_settings::AgentHub, pages::AgentRequest, window::BrowserWindow};

impl BrowserWindow {
    /// Whether a run is on in this window, in the panel or in the Full Agent.
    pub(crate) fn agent_running(&self) -> bool {
        self.full_run.is_some() || self.sidebar.any_task()
    }

    pub(crate) fn sync_agent_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind.is_private() {
            return;
        }
        for request in self.internal_pages.take_agent_requests() {
            let hub = cx.global::<AgentHub>().clone();
            match request {
                AgentRequest::RevealKey => {
                    let file = hub.env_file();
                    if file.exists() {
                        cx.reveal_path(&file);
                    } else {
                        self.open_agent_folder(hub.root(), cx);
                    }
                }
                AgentRequest::OpenRuns => self.open_agent_folder(&hub.runs_folder(), cx),
                AgentRequest::ShowPanel(open) => {
                    let changed = self.sidebar.open != open;
                    self.sidebar.set_open(open);
                    if changed
                        && !open
                        && self
                            .sidebar
                            .input
                            .read(cx)
                            .focus_handle(cx)
                            .is_focused(window)
                    {
                        self.focus_page(window);
                    }
                    cx.notify();
                }
            }
        }
        let hub = cx.global::<AgentHub>().clone();
        let seen = (hub.revision(), self.agent_running(), self.sidebar.open);
        if self.agent_seen == Some(seen) {
            return;
        }
        // A panel that opens names the driving model's price and what it reads.
        if seen.2 && self.agent_seen.is_none_or(|(_, _, open)| !open) {
            hub.refresh_catalog(false);
        }
        self.agent_seen = Some(seen);
        self.sidebar
            .follow_agent(hub.provider().is_ok(), hub.catalog().models.len(), cx);
        let state = self.internal_pages.agent_state(seen.1, seen.2);
        let script = format!(
            "if (location.protocol === 'sid:' && location.hostname === 'settings') window.dispatchEvent(new CustomEvent('sid-agent-state', {{ detail: {state} }}));"
        );
        for tab in self
            .tabs
            .iter()
            .filter(|tab| tab.address.starts_with("sid://settings"))
        {
            self.engine.run_page_script(tab.id, &script);
        }
        // The panel's composer shows the same choices.
        cx.notify();
    }

    fn open_agent_folder(&mut self, folder: &std::path::Path, cx: &mut Context<Self>) {
        match std::fs::create_dir_all(folder) {
            Ok(()) => cx.open_with_system(folder),
            Err(error) => {
                self.internal_pages
                    .status(format!("Could not open the folder. {error}"), true);
                self.refresh_settings_page();
            }
        }
    }
}
