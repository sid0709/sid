//! Extensions the profile should have and does not: brought from Chrome on this computer or synced
//! from the account's other devices (`sync::SyncedExtension`). On Sid's own engine they are
//! installed as Chrome Sync installs them, without a prompt; elsewhere Settings > Sid Account lists
//! them, each with the Chrome Web Store page that adds it.

use gpui::Context;

use crate::window::BrowserWindow;

impl BrowserWindow {
    /// After a sync: what came off the waiting list, and what to ask the engine for.
    pub(in crate::window) fn install_synced_extensions(&mut self, cx: &mut Context<Self>) {
        let installed: Vec<String> = self
            .extension_bar
            .all()
            .iter()
            .map(|extension| extension.id.clone())
            .collect();
        let pending = &mut self.profile.preferences.account.pending_extensions;
        let waiting = pending.len();
        pending.retain(|id, _| !installed.contains(id));
        if pending.len() != waiting {
            self.save_profile();
            cx.notify();
        }
        let Some(account) = &self.account else {
            return;
        };
        if !self.engine.installs_synced_extensions()
            || !self.profile.preferences.account.syncs("extensions")
        {
            return;
        }
        for extension in account.view().extensions_to_install {
            if installed.contains(&extension.id) || account.extension_asked(&extension.id) {
                continue;
            }
            let outcome = self
                .engine
                .install_synced_extension(&extension.id, &extension.version);
            // A failure (no page yet) is asked again after the next part of a sync.
            if outcome != engine_cef::InstallOutcome::Failed {
                account.mark_extension_asked(extension.id);
            }
        }
    }
}
