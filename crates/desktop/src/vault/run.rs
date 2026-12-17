//! What a run takes of the profile's vault as it starts.

use std::sync::mpsc;

use gpui::Context;
use memory_vault::{
    Store,
    agent::{RunVault, Secrets},
};

use super::ProfileVault;

/// The vault as a run is handed it: the notes and files as the harness reads them, and the words of
/// the private notes, which only the run's browser holds.
#[derive(Clone, Default)]
pub(crate) struct Kit {
    pub run: RunVault,
    pub secrets: Secrets,
}

impl Kit {
    pub(super) fn of(store: &mut Store) -> Self {
        // The run reads the file, so what was typed in the last moments is written first.
        store.flush();
        let secrets = Secrets::default();
        secrets.set(store.allowed_secrets());
        let mut run = memory_vault::agent::read(store.directory());
        // The person's memories go with the vault (`sid_harness::memories`), read whole.
        run.vault.memories = sid_harness::memories::load(store.directory()).memories;
        Self { run, secrets }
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
