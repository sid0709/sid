//! The `chrome.storage.sync` of the profile's Chrome Web Store extensions, as sync carries it
//! (`app::account::sync::extension_settings`): read through Sid's engine and kept here, read again
//! when the engine says an extension changed its sync area, handed to each sync, and written into
//! the extensions with what the account's other devices have.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
    time::{Duration, Instant},
};

use engine_cef::{Engine, ExtensionStorageArea};

use crate::{
    app::account::sync::extension_settings::{Areas, Change, Items},
    window::BrowserWindow,
};

/// How long a failed read waits before it is tried again.
const RETRY: Duration = Duration::from_secs(30);

/// One profile's extensions' sync areas.
#[derive(Default)]
struct Mirror {
    /// By extension id: the area as last read, or None while it is being read or waits to be.
    areas: BTreeMap<String, Option<Items>>,
    /// Being read now.
    reading: BTreeSet<String>,
    /// Changed while being read: read again once that read is over.
    again: BTreeSet<String>,
    /// A read that failed, and when.
    failed: BTreeMap<String, Instant>,
    /// The engine's change number last seen for this profile.
    serial: i32,
}

/// By profile. The engine answers reads on the UI thread, outside any window's update, so the
/// answers land here rather than in a window.
static MIRRORS: Mutex<BTreeMap<u64, Mirror>> = Mutex::new(BTreeMap::new());

fn mirrors() -> std::sync::MutexGuard<'static, BTreeMap<u64, Mirror>> {
    MIRRORS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl BrowserWindow {
    /// The Chrome Web Store extensions installed here, by id.
    fn synced_extension_ids(&self) -> Vec<String> {
        self.extension_bar
            .all()
            .iter()
            .filter(|extension| !extension.unpacked)
            .map(|extension| extension.id.clone())
            .collect()
    }

    fn carries_extension_settings(&self) -> bool {
        !self.kind.is_private()
            && self.profile.preferences.account.syncs("extensions")
            && self.signed_in_account().is_some()
            && self.engine.reaches_extension_storage()
    }

    /// On the window's tick: reads the sync area of each extension not read yet and of those the
    /// engine says changed, and forgets the extensions that are gone.
    pub(in crate::window) fn watch_extension_settings(&mut self) {
        let Some(profile) = self.profile_id else {
            return;
        };
        if !self.carries_extension_settings() {
            return;
        }
        let installed = self.synced_extension_ids();
        let serial = Engine::extension_storage_serial();
        let changed = {
            let mirrors = mirrors();
            let moved = mirrors
                .get(&profile)
                .is_none_or(|mirror| mirror.serial != serial);
            drop(mirrors);
            if moved {
                self.engine.changed_extension_storage().unwrap_or_default()
            } else {
                Vec::new()
            }
        };
        let to_read: Vec<String> = {
            let mut mirrors = mirrors();
            let mirror = mirrors.entry(profile).or_default();
            mirror.serial = serial;
            mirror.areas.retain(|id, _| installed.contains(id));
            for id in changed {
                if mirror.reading.contains(&id) {
                    mirror.again.insert(id);
                } else if mirror.areas.contains_key(&id) {
                    mirror.areas.insert(id, None);
                }
            }
            let now = Instant::now();
            mirror
                .failed
                .retain(|_, at| now.duration_since(*at) < RETRY);
            installed
                .iter()
                .filter(|id| {
                    !mirror.reading.contains(*id)
                        && !mirror.failed.contains_key(*id)
                        && mirror.areas.get(*id).is_none_or(Option::is_none)
                })
                .cloned()
                .collect()
        };
        for id in to_read {
            let answer_id = id.clone();
            let started =
                self.engine
                    .read_extension_storage(&id, ExtensionStorageArea::Sync, move |items| {
                        let mut mirrors = mirrors();
                        let mirror = mirrors.entry(profile).or_default();
                        mirror.reading.remove(&answer_id);
                        if mirror.again.remove(&answer_id) {
                            // Changed while it was read: this answer may be old.
                            mirror.areas.insert(answer_id, None);
                        } else if let Some(items) = items {
                            mirror.areas.insert(answer_id, Some(items));
                        } else {
                            mirror.failed.insert(answer_id.clone(), Instant::now());
                            mirror.areas.insert(answer_id, None);
                        }
                    });
            let mut mirrors = mirrors();
            let mirror = mirrors.entry(profile).or_default();
            if started {
                mirror.reading.insert(id.clone());
                mirror.areas.entry(id).or_insert(None);
            } else {
                mirror.failed.insert(id, Instant::now());
            }
        }
    }

    /// The extensions' sync areas for a sync: each installed extension, with its area when it has
    /// been read. Empty when the profile does not carry them.
    pub(in crate::window) fn extension_settings_for_sync(&self) -> Areas {
        let Some(profile) = self.profile_id else {
            return Areas::new();
        };
        if !self.carries_extension_settings() {
            return Areas::new();
        }
        let installed = self.synced_extension_ids();
        let mirrors = mirrors();
        let mirror = mirrors.get(&profile);
        installed
            .into_iter()
            .map(|id| {
                let area = mirror.and_then(|mirror| mirror.areas.get(&id).cloned().flatten());
                (id, area)
            })
            .collect()
    }

    /// Writes what a sync brought into the extensions here: the account's items, and the removal
    /// of those removed elsewhere. Each extension is read again once the engine says it changed.
    pub(in crate::window) fn write_synced_extension_settings(
        &mut self,
        changes: BTreeMap<String, Change>,
    ) {
        if changes.is_empty() || !self.carries_extension_settings() {
            return;
        }
        let installed = self.synced_extension_ids();
        for (id, change) in changes {
            if !installed.contains(&id) {
                continue;
            }
            let label = id.clone();
            let (set, remove) = (change.set.len(), change.remove.len());
            let started = self.engine.write_extension_storage(
                &id,
                ExtensionStorageArea::Sync,
                &change.set,
                &change.remove,
                move |written| {
                    engine_cef::diagnostic(
                        "extensions",
                        &format!(
                            "synced settings of {label}: {set} set, {remove} removed, written {written}"
                        ),
                    );
                },
            );
            if !started {
                engine_cef::diagnostic(
                    "extensions",
                    &format!("synced settings of {id} could not be written now"),
                );
            }
        }
    }
}
