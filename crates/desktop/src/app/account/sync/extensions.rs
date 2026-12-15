//! The profile's extensions as sync carries them: those installed here and those waiting to be
//! installed (brought from Chrome), each with its name and the version installed where it came
//! from, which an install elsewhere asks for (as Chrome Sync's does).

use std::collections::{BTreeMap, HashSet};

use account::{
    Collection, PlainRecord,
    schema::{ExtensionRecord, RecordIds, Schema, is_extension_id},
};
use browser_core::PendingExtension;

/// An extension, as this device has it or as another device synced it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SyncedExtension {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
}

/// The records of the extensions installed here, then of those waiting to be installed.
pub(super) fn capture(
    installed: &[SyncedExtension],
    pending: &BTreeMap<String, PendingExtension>,
    ids: &RecordIds,
) -> Vec<PlainRecord> {
    let waiting = pending.iter().map(|(id, extension)| SyncedExtension {
        id: id.clone(),
        name: extension.name.clone(),
        version: extension.version.clone(),
    });
    let mut seen = HashSet::new();
    installed
        .iter()
        .cloned()
        .chain(waiting)
        .filter(|extension| is_extension_id(&extension.id) && seen.insert(extension.id.clone()))
        .filter_map(|extension| {
            let key = ids.keyed(Collection::Extensions, &extension.id);
            ExtensionRecord {
                id: extension.id,
                name: extension.name,
                enabled: true,
                version: extension.version,
            }
            .to_record(key, 1)
            .ok()
        })
        .collect()
}

/// The synced extensions this device has not installed.
pub(super) fn wanted(records: &[PlainRecord], installed: &[String]) -> Vec<SyncedExtension> {
    let mut seen = HashSet::new();
    records
        .iter()
        .filter_map(|record| ExtensionRecord::from_record(record).ok())
        .filter(|extension| {
            is_extension_id(&extension.id)
                && !installed.contains(&extension.id)
                && seen.insert(extension.id.clone())
        })
        .map(|extension| SyncedExtension {
            id: extension.id,
            name: extension.name,
            version: extension.version,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use account::{Account, AccountConfig, KdfParams, SessionState};

    use super::*;

    fn ids() -> RecordIds {
        let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        let state = SessionState {
            server: "https://sync.example".into(),
            email: String::new(),
            account_id: String::new(),
            device_id: String::new(),
            device_name: String::new(),
            platform: String::new(),
            kdf: KdfParams::standard(),
            account_key: key.into(),
            device_secret: key.into(),
            access_token: String::new(),
            access_expires_at: 0,
            refresh_token: String::new(),
            refresh_expires_at: 0,
            keys_bound_to_account: false,
        };
        let config = AccountConfig::new("https://sync.example", "Sid", "macos");
        Account::resume(config, state).unwrap().record_ids()
    }

    const ONE: &str = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
    const TWO: &str = "nngceckbapebfimnlniiiahkandclblb";

    fn extension(id: &str, version: &str) -> SyncedExtension {
        SyncedExtension {
            id: id.into(),
            name: format!("Name of {id}"),
            version: version.into(),
        }
    }

    #[test]
    fn waiting_extensions_sync_beside_installed_ones_and_other_devices_want_them() {
        let ids = ids();
        let pending = BTreeMap::from([
            (
                ONE.to_owned(),
                PendingExtension {
                    name: "Older name".into(),
                    version: "1.0".into(),
                },
            ),
            (
                TWO.to_owned(),
                PendingExtension {
                    name: "Bitwarden".into(),
                    version: "2024.1.2".into(),
                },
            ),
            ("not an id".to_owned(), PendingExtension::default()),
        ]);
        let records = capture(&[extension(ONE, "1.58.0")], &pending, &ids);
        // The installed one wins over the same one waiting.
        assert_eq!(records.len(), 2);
        let on_another_device = wanted(&records, &[]);
        assert_eq!(
            on_another_device,
            [
                extension(ONE, "1.58.0"),
                SyncedExtension {
                    id: TWO.into(),
                    name: "Bitwarden".into(),
                    version: "2024.1.2".into()
                }
            ]
        );
        // What a device has installed it does not want again.
        assert_eq!(wanted(&records, &[ONE.to_owned()]).len(), 1);
    }
}
