//! What a run takes of the profile's vault as it starts.

use std::sync::mpsc;

use gpui::Context;
use memory_vault::{
    Store,
    agent::{RunVault, Secrets},
};

use super::ProfileVault;

/// The vault as a run is handed it: the notes and files as the harness reads them, the words of
/// the private notes, which only the run's browser holds, and the profile's folder, where the
/// harness keeps the person's memories and diary.
#[derive(Clone, Default)]
pub(crate) struct Kit {
    pub run: RunVault,
    pub secrets: Secrets,
    pub keeping: Option<std::path::PathBuf>,
}

impl Kit {
    pub(super) fn of(store: &mut Store) -> Self {
        // The run reads the file, so what was typed in the last moments is written first.
        store.flush();
        // A value of the Key Vault is read from the system's store when the run types it.
        let secrets = Secrets::with_keys(std::sync::Arc::new(super::KeyCredentials::for_runs(
            store.directory(),
        )));
        secrets.set(store.allowed_secrets());
        Self {
            run: memory_vault::agent::read(store.directory()),
            secrets,
            keeping: Some(store.directory().to_path_buf()),
        }
    }
}

impl ProfileVault {
    /// Sends a run its kit, once the notes of an earlier Sid are in the vault.
    pub(crate) fn hand_out(&mut self, run: mpsc::Sender<Kit>, cx: &mut Context<Self>) {
        self.look_back(cx);
        self.move_notes();
        match &mut self.earlier {
            super::Earlier::Reading(waiting) => waiting.push(run),
            _ => {
                let _ = run.send(Kit::of(&mut self.store));
            }
        }
    }
}
