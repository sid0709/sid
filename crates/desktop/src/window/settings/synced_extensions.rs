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
        let wanted = self
            .account
            .as_ref()
            .map(|account| account.view().extensions_to_install)
            .unwrap_or_default();
        let engine = self.engine.installs_synced_extensions()
            && self.profile.preferences.account.syncs("extensions");
        let choices = &mut self.profile.preferences.account;
        let before = (
            choices.pending_extensions.len(),
            choices.offered_extensions.len(),
        );
        choices
            .pending_extensions
            .retain(|id, _| !installed.contains(id));
        if engine {
            for extension in wanted {
                if installed.contains(&extension.id)
                    || choices.offered_extensions.contains(&extension.id)
                {
                    continue;
                }
                let outcome = self
                    .engine
                    .install_synced_extension(&extension.id, &extension.version);
                // A failure (no page yet) is asked again after a later sync.
                if outcome != engine_cef::InstallOutcome::Failed {
                    choices.offered_extensions.insert(extension.id);
                }
            }
        }
        let after = (
            choices.pending_extensions.len(),
            choices.offered_extensions.len(),
        );
        if before != after {
            self.save_profile();
            cx.notify();
        }
    }
}
