use agent_home::{LiveRequest, ResourceInfo};
use gpui::{Context, Window};
use sid_harness::resource::{MemoryUse, ResourceKey, ResourceKind};

use crate::sidebar::agent;

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn refresh_agent_resources(&mut self, cx: &mut Context<Self>) {
        self.refresh_agent_memories(cx);
        if let Some(home) = &self.agent {
            let catalog = agent::resource_catalog(&self.profile.preferences, self.private_store());
            home.update(cx, |home, cx| home.set_resource_catalog(false, catalog, cx));
        }
    }

    pub(super) fn refresh_agent_memories(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.agent.clone() else {
            return;
        };
        let mut catalog = Vec::new();
        if let Some(vault) = self.profile_vault(cx) {
            catalog.extend(
                vault
                    .read(cx)
                    .store()
                    .entries()
                    .iter()
                    .filter(|entry| !entry.private)
                    .map(|entry| {
                        let (id, description) = if entry.is_file() {
                            (format!("file:{}", entry.id), "File in Memory Vault")
                        } else {
                            (MemoryUse::field_id(&entry.id), "Note in Memory Vault")
                        };
                        ResourceInfo {
                            key: ResourceKey {
                                kind: ResourceKind::Memory,
                                id,
                            },
                            title: entry.path.clone(),
                            description: description.into(),
                        }
                    }),
            );
        }
        home.update(cx, |home, cx| home.set_resource_catalog(true, catalog, cx));
    }

    /// What the person asked in the Full Agent view. The Full Agent is a view of the panel's
    /// chats, so the panel's code does it (`sidebar/full_view.rs`).
    pub(super) fn handle_full_agent(
        &mut self,
        request: &LiveRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing {
            return;
        }
        self.full_agent_request(request, window, cx);
    }
}
