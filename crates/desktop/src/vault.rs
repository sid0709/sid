//! The memory vault in the app: one for each profile, kept in the profile's folder. It is
//! `memory-vault`'s store with what only the app has: the system's credential store for private
//! notes, the way this system reads a file for its memo, and the model that writes the memos.
//! Every window of a profile, and every settings page, shows the same one.

mod analysis;
mod credentials;
mod keys;
mod memories;
mod migration;
mod page;
mod reader;
mod request;
mod run;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};

use gpui::{App, AppContext as _, Context, Entity, Global, Timer};
use memory_vault::Store;

use crate::agent_settings::AgentHub;

pub(crate) use page::{Other, view};
pub(crate) use request::{Asked, Request};
pub(crate) use keys::KeyCredentials;
pub(crate) use run::Kit;

/// How often a working vault is looked at: what an import or Analyze did reaches the pages at
/// most this often.
const PUMP: Duration = Duration::from_millis(120);

pub(crate) struct ProfileVault {
    folder: PathBuf,
    store: Store,
    pumping: bool,
    earlier: Earlier,
}

/// Whether the notes of an earlier Sid have been looked for since this vault was opened.
enum Earlier {
    Unread,
    /// They are being read; the runs waiting for them.
    Reading(Vec<mpsc::Sender<Kit>>),
    Done,
}

#[derive(Default)]
struct Vaults(HashMap<PathBuf, Entity<ProfileVault>>);

impl Global for Vaults {}

/// The vault kept in a profile's folder, opened the first time it is asked for.
pub(crate) fn of(folder: &Path, cx: &mut App) -> Entity<ProfileVault> {
    if let Some(vault) = cx.default_global::<Vaults>().0.get(folder) {
        return vault.clone();
    }
    // The folder names the credentials, so it exists before they are named.
    if let Err(error) = fs::create_dir_all(folder) {
        eprintln!("Sid: could not make the profile folder for its vault: {error}");
    }
    let store = Store::open(folder, Box::new(credentials::Credentials::of(folder))).with_analysis(
        Arc::new(reader::SystemReader),
        Box::new(analysis::DefaultModel(cx.try_global::<AgentHub>().cloned())),
    );
    let vault = cx.new(|_| ProfileVault {
        folder: folder.to_path_buf(),
        store,
        pumping: false,
        earlier: Earlier::Unread,
    });
    cx.default_global::<Vaults>()
        .0
        .insert(folder.to_path_buf(), vault.clone());
    vault
}

/// Writes what was typed in any vault in the last moments, before Sid quits.
pub(crate) fn flush_all(cx: &mut App) {
    let vaults: Vec<_> = cx.default_global::<Vaults>().0.values().cloned().collect();
    for vault in vaults {
        vault.update(cx, |vault, _| vault.store.flush());
    }
}

/// Copies what the vault of another profile has into this one.
pub(crate) fn copy_from(
    vault: &Entity<ProfileVault>,
    source: &Entity<ProfileVault>,
    label: &str,
    cx: &mut App,
) {
    if vault == source {
        return;
    }
    source.update(cx, |source, source_cx| {
        vault.update(source_cx, |vault, cx| {
            vault.change(cx, |store| store.import_vault(&mut source.store, label));
        });
    });
}

impl ProfileVault {
    pub(crate) fn store(&self) -> &Store {
        &self.store
    }

    /// Does something with the vault, and shows what changed.
    pub(crate) fn change<T>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Store) -> T,
    ) -> T {
        let result = change(&mut self.store);
        cx.notify();
        self.pump_while_busy(cx);
        result
    }

    /// Moves the vault's open notes into the Memory Vault (`memories.rs`) and its private notes into the Key Vault
    /// (`keys.rs`), as runs and the page find them.
    pub(crate) fn move_notes(&mut self) {
        let now = sid_harness::diary::millis(crate::window::local_now());
        memories::move_notes(&mut self.store, &self.folder, now);
        keys::move_private_notes(&mut self.store, &self.folder, &KeyCredentials::of(&self.folder), now);
    }

    /// Moves the notes of an earlier Sid into the vault, once for each profile. Reading them
    /// opens the profile's private data, so it waits until the vault is used.
    pub(crate) fn look_back(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.earlier, Earlier::Unread) {
            return;
        }
        if !migration::waiting(&self.folder) {
            self.earlier = Earlier::Done;
            return;
        }
        self.earlier = Earlier::Reading(Vec::new());
        let folder = self.folder.clone();
        let reading = cx.background_spawn(async move { migration::read(&folder) });
        cx.spawn(async move |vault, cx| {
            let earlier = reading.await;
            let _ = vault.update(cx, |vault, cx| {
                let folder = vault.folder.clone();
                vault.change(cx, |store| match earlier {
                    Ok(earlier) => migration::apply(store, &folder, &earlier),
                    Err(error) => store.say(format!(
                        "The notes of your earlier vault could not be read: {error} Sid tries again next time it starts."
                    )),
                });
                if let Earlier::Reading(runs) = std::mem::replace(&mut vault.earlier, Earlier::Done)
                {
                    for run in runs {
                        let _ = run.send(Kit::of(&mut vault.store));
                    }
                }
            });
        })
        .detach();
    }

    fn pump_while_busy(&mut self, cx: &mut Context<Self>) {
        if self.pumping || !self.store.needs_pump() {
            return;
        }
        self.pumping = true;
        cx.spawn(async move |vault, cx| {
            loop {
                Timer::after(PUMP).await;
                let busy = vault.update(cx, |vault, cx| {
                    if vault.store.pump() {
                        cx.notify();
                    }
                    vault.pumping = vault.store.needs_pump();
                    vault.pumping
                });
                if !busy.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }
}
