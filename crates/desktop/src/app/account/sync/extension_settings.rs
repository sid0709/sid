//! Extensions' `chrome.storage.sync` as sync carries it, the way Chrome Sync's extension settings
//! do: an item a record (`ExtensionSettingRecord`, in the extensions collection), so that an
//! authenticator's accounts or a highlighter's lists reach the account's other devices. The window
//! reads each installed extension's sync area through Sid's engine (`window/extension_settings.rs`)
//! and hands it in; after the sync the items the account has and this device does not are written
//! into the extension here, and the items removed elsewhere are removed.

use std::collections::BTreeMap;

use account::{
    Collection, PlainRecord,
    schema::{ExtensionSettingRecord, RecordIds, Schema},
};
use serde_json::{Map, Value};

use super::store::Store;

/// An area's items, as the extension set them.
pub(crate) type Items = Map<String, Value>;

/// The sync area of each Chrome Web Store extension installed here, by id: as the engine read it,
/// or None while it has not been read (its records are then kept as they are).
pub(crate) type Areas = BTreeMap<String, Option<Items>>;

/// What to write into an extension here after a sync.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Change {
    /// Items the account has and the extension here has not, or has with another value.
    pub(crate) set: Items,
    /// Items another device removed.
    pub(crate) remove: Vec<String>,
}

/// The items' records the store has, by id.
fn stored(store: &Store) -> BTreeMap<String, ExtensionSettingRecord> {
    store
        .live(Collection::Extensions)
        .filter_map(|record| {
            ExtensionSettingRecord::from_record(record)
                .ok()
                .map(|setting| (record.id.clone(), setting))
        })
        .collect()
}

/// The records of the extensions' items, to capture beside the extensions' own records.
///
/// An item the account already has and this device never captured is left out this time: the
/// account's value is written into the extension after the sync, and captured from then on, so a
/// new install's defaults do not replace what the person had elsewhere. An extension not read yet
/// keeps the records this device captured of it, so that none of its items reads as removed.
pub(super) fn capture(areas: &Areas, ids: &RecordIds, store: &Store) -> Vec<PlainRecord> {
    let stored = stored(store);
    let mut records = Vec::new();
    for (extension, area) in areas {
        let Some(items) = area else {
            records.extend(
                stored
                    .iter()
                    .filter(|(id, setting)| {
                        &setting.extension == extension
                            && store.observed(Collection::Extensions, id)
                    })
                    .filter_map(|(id, setting)| setting.to_record(id.clone(), 1).ok()),
            );
            continue;
        };
        for (key, value) in items {
            let id = ids.keyed(
                Collection::Extensions,
                &ExtensionSettingRecord::key_of(extension, key),
            );
            if stored.contains_key(&id) && !store.observed(Collection::Extensions, &id) {
                continue;
            }
            let setting = ExtensionSettingRecord {
                extension: extension.clone(),
                key: key.clone(),
                value: value.clone(),
            };
            if let Ok(record) = setting.to_record(id, 1) {
                records.push(record);
            }
        }
    }
    records
}

/// What to write into each extension read here, after the sync.
pub(super) fn changes(areas: &Areas, ids: &RecordIds, store: &Store) -> BTreeMap<String, Change> {
    let stored = stored(store);
    let mut changes = BTreeMap::new();
    for (extension, area) in areas {
        let Some(items) = area else {
            continue;
        };
        let mut change = Change::default();
        for setting in stored
            .values()
            .filter(|setting| &setting.extension == extension)
        {
            if items.get(&setting.key) != Some(&setting.value) {
                change
                    .set
                    .insert(setting.key.clone(), setting.value.clone());
            }
        }
        for key in items.keys() {
            let id = ids.keyed(
                Collection::Extensions,
                &ExtensionSettingRecord::key_of(extension, key),
            );
            if store.removed(Collection::Extensions, &id) {
                change.remove.push(key.clone());
            }
        }
        if !change.set.is_empty() || !change.remove.is_empty() {
            changes.insert(extension.clone(), change);
        }
    }
    changes
}

#[cfg(test)]
#[path = "extension_settings_tests.rs"]
mod tests;
