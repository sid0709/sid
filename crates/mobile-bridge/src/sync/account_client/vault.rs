//! The iPhone vault's passwords and addresses, synced as the Mac syncs its own
//! (`crates/desktop/src/app/account/sync/vault.rs`): a password's record id is keyed on its whole value, so two
//! values of one sign-in are two records and neither is lost; an address's id is keyed on its name, street and
//! postal code. Cards are never synced. The app reads its Keychain items into a snapshot, this syncs the snapshot and
//! answers with the edits that bring the vault level with the account. The app makes an edit only while the record it
//! touches still equals the snapshot: a value changed meanwhile stays, and goes up at the next pass.

#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    fs::File,
    io::{ErrorKind, Read as _},
    mem,
    path::PathBuf,
    sync::Arc,
};

use account::{
    Account, AccountKey, Collection, Error, PlainRecord, SessionState, SyncEngine,
    crypto::{NONCE_LEN, TAG_LEN, b64_decode_fixed},
    schema::{AddressRecord, PasswordRecord, RecordIds, Schema},
    sync::MemoryStore,
};
use profile_sync::web_url;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{files, library::MobileLibrary};

use super::{
    MobileAccount, SyncError,
    library::{fingerprints, next_time},
    now_ms,
};

const CHECKPOINT_LIMIT: usize = 16 * 1024 * 1024;

/// A saved password as the vault keeps it. `id` is the vault's own id of the record; it is empty in a password the
/// account adds, which the vault keeps under a new id.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct MobileVaultLogin {
    pub id: String,
    /// The site as an origin, `https://example.com`: the one a Mac saved it on, or the vault's own site.
    pub origin: String,
    pub username: String,
    pub password: String,
    /// The verification-code setup key a Mac saved with it, kept so that the way back does not lose it.
    pub totp: Option<String>,
}

impl fmt::Debug for MobileVaultLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MobileVaultLogin")
            .field("id", &self.id)
            .field("origin", &self.origin)
            .field("username", &"[redacted]")
            .field("password", &"[redacted]")
            .field("totp", &self.totp.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

/// A saved address. `street` holds every street line, one per line. `id` is as a login's.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileVaultAddress {
    pub id: String,
    pub name: String,
    pub organization: String,
    pub street: String,
    pub city: String,
    pub region: String,
    pub postal: String,
    pub country: String,
    pub tel: String,
    pub email: String,
}

/// Every password and address the vault holds, read in one go while the device is unlocked.
#[derive(Clone, Debug, Default, uniffi::Record)]
pub struct MobileVaultSnapshot {
    pub logins: Vec<MobileVaultLogin>,
    pub addresses: Vec<MobileVaultAddress>,
}

/// Which of the vault's kinds this device syncs.
#[derive(Clone, Copy, Debug, Default, uniffi::Record)]
pub struct MobileVaultSyncChoices {
    pub passwords: bool,
    pub addresses: bool,
}

impl MobileVaultSyncChoices {
    fn collections(self) -> Vec<Collection> {
        [
            (self.passwords, Collection::Passwords),
            (self.addresses, Collection::Autofill),
        ]
        .into_iter()
        .filter_map(|(enabled, collection)| enabled.then_some(collection))
        .collect()
    }
}

/// One change to make in the vault.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileVaultEdit {
    /// A password another device saved: keep it as a new record.
    AddLogin { login: MobileVaultLogin },
    /// An address another device saved (`replacing` is none), or one whose other fields another device changed: write
    /// it over the vault's record `replacing` while that still equals the snapshot.
    SaveAddress {
        replacing: Option<String>,
        address: MobileVaultAddress,
    },
    /// A record deleted elsewhere or replaced by a newer value: remove it while it still equals the snapshot.
    Remove { id: String },
}

#[uniffi::export]
impl MobileAccount {
    /// Syncs the vault's passwords and addresses of the chosen kinds and answers with the edits to make. `snapshot`
    /// must hold every record of those kinds: one missing from it is taken as deleted on this device, so a snapshot
    /// that could not be read whole must not be passed. The checkpoint sits beside `library`'s file. Call off the
    /// UI thread.
    pub fn refresh_vault(
        &self,
        library: Arc<MobileLibrary>,
        snapshot: MobileVaultSnapshot,
        choices: MobileVaultSyncChoices,
    ) -> Result<Vec<MobileVaultEdit>, SyncError> {
        self.ensure_enabled()?;
        let collections = choices.collections();
        if collections.is_empty() {
            return Ok(Vec::new());
        }
        self.operate(|device| refresh(device.sync.account(), &library, &snapshot, &collections))
    }
}

#[derive(Deserialize, Serialize)]
struct State {
    records: MemoryStore,
    /// Fingerprints of the vault as it was last read.
    observed: BTreeMap<Collection, BTreeMap<String, String>>,
}

impl State {
    fn new(device: &str) -> Self {
        Self {
            records: MemoryStore::new(device),
            observed: BTreeMap::new(),
        }
    }

    /// Takes in what the vault holds now: new and changed records go up, and one that went since the last read
    /// becomes a deletion. A first read keeps its records' first time, so that it does not replace another device's.
    fn observe(
        &mut self,
        collection: Collection,
        records: Vec<PlainRecord>,
        ids: &RecordIds,
        now: u64,
    ) -> bool {
        let next = fingerprints(ids, collection, &records);
        let previous = self.observed.entry(collection).or_default();
        let initial = previous.is_empty() && self.records.is_empty(collection);
        let mut changed = false;
        for mut record in records {
            let kept = self.records.get(collection, &record.id);
            if kept.is_some_and(|old| !old.deleted && old.data == record.data)
                || next.get(&record.id) == previous.get(&record.id)
            {
                continue;
            }
            if !initial {
                record.updated_at = record.updated_at.max(now).max(next_time(kept));
            }
            self.records.put(collection, record);
            changed = true;
        }
        for id in previous.keys().filter(|id| !next.contains_key(*id)) {
            if let Some(kept) = self.records.get(collection, id)
                && !kept.deleted
            {
                self.records
                    .delete(collection, id, now.max(next_time(Some(kept))));
                changed = true;
            }
        }
        if *previous != next {
            *previous = next;
            changed = true;
        }
        changed
    }
}

/// The sync state, sealed with the account key in a file beside the library's: it holds the passwords in the clear
/// once opened, so it is never written unsealed.
struct Checkpoint {
    path: PathBuf,
    scope: String,
    key: AccountKey,
}

impl Checkpoint {
    fn new(
        library: &MobileLibrary,
        session: &SessionState,
        ids: &RecordIds,
    ) -> account::Result<Self> {
        let scope = format!(
            "mobile-vault-v1\0{}\0{}\0{}\0{}",
            session.server,
            session.account_id,
            session.device_id,
            library
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
        );
        let name = ids.keyed(Collection::Settings, &scope);
        let key = Zeroizing::new(b64_decode_fixed::<32>(&session.account_key)?);
        Ok(Self {
            path: files::sibling(&library.path, &format!("mobile-vault-{name}.bin")),
            scope,
            key: AccountKey::from_bytes(*key),
        })
    }

    fn load(&self, device: &str) -> account::Result<State> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(State::new(device)),
            Err(error) => return Err(storage(error)),
        };
        let mut bytes = Vec::new();
        file.take((CHECKPOINT_LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(storage)?;
        if bytes.len() > CHECKPOINT_LIMIT {
            return Err(Error::Store(
                "mobile vault sync checkpoint is too large".into(),
            ));
        }
        let bytes = self.key.open_sync_checkpoint(&self.scope, &bytes)?;
        serde_json::from_slice(&bytes).map_err(storage)
    }

    fn save(&self, state: &State) -> account::Result<()> {
        let bytes = Zeroizing::new(serde_json::to_vec(state).map_err(storage)?);
        if bytes.len() > CHECKPOINT_LIMIT - 1 - NONCE_LEN - TAG_LEN {
            return Err(Error::Store(
                "mobile vault sync checkpoint is too large".into(),
            ));
        }
        let sealed = self.key.seal_sync_checkpoint(&self.scope, &bytes)?;
        files::write_atomic(&self.path, &sealed).map_err(storage)
    }
}

fn storage(_: impl fmt::Display) -> Error {
    Error::Store("could not read or write mobile vault sync data".into())
}

fn refresh(
    account: &Account,
    library: &MobileLibrary,
    snapshot: &MobileVaultSnapshot,
    collections: &[Collection],
) -> account::Result<Vec<MobileVaultEdit>> {
    let session = account.session_state().ok_or(Error::SignedOut)?;
    let ids = account.record_ids();
    let file = Checkpoint::new(library, &session, &ids)?;
    let mut state = file.load(&session.device_id)?;
    let now = now_ms();
    let mut dirty = false;
    for &collection in collections {
        dirty |= state.observe(
            collection,
            local_records(collection, snapshot, &ids),
            &ids,
            now,
        );
    }
    if dirty {
        // Keep the edits and their versions if the process ends during a push.
        file.save(&state)?;
    }
    let mut sync = SyncEngine::new(account.clone(), mem::take(&mut state.records));
    let outcome = collections.iter().try_for_each(|&collection| {
        let report = sync.sync_collection(collection)?;
        // A record the server refused would read as deleted elsewhere: stop before anything is removed here.
        if !report.rejected.is_empty() || report.undecryptable > 0 || report.unsupported > 0 {
            return Err(Error::Protocol("some records could not be synced".into()));
        }
        Ok(())
    });
    state.records = sync.into_store();
    // Pulled versions and acknowledged pushes are kept even when a later collection failed.
    file.save(&state)?;
    outcome?;
    Ok(collections
        .iter()
        .flat_map(|&collection| plan(collection, snapshot, &state.records.live(collection), &ids))
        .collect())
}

fn local_records(
    collection: Collection,
    snapshot: &MobileVaultSnapshot,
    ids: &RecordIds,
) -> Vec<PlainRecord> {
    match collection {
        Collection::Passwords => snapshot
            .logins
            .iter()
            .filter_map(|login| encode_login(login, ids))
            .collect(),
        Collection::Autofill => snapshot
            .addresses
            .iter()
            .filter_map(|address| encode_address(address, ids))
            .collect(),
        _ => Vec::new(),
    }
}

/// The edits that make the snapshot's records of `collection` the account's `live` ones.
fn plan(
    collection: Collection,
    snapshot: &MobileVaultSnapshot,
    live: &[&PlainRecord],
    ids: &RecordIds,
) -> Vec<MobileVaultEdit> {
    let remote: BTreeMap<&str, &PlainRecord> = live
        .iter()
        .map(|record| (record.id.as_str(), *record))
        .collect();
    let mut found = BTreeSet::new();
    let mut edits = Vec::new();
    match collection {
        Collection::Passwords => {
            for login in &snapshot.logins {
                // A password that is not the account's to sync (no web site, no password) is left alone.
                let Some(encoded) = encode_login(login, ids) else {
                    continue;
                };
                if remote.contains_key(encoded.id.as_str()) {
                    found.insert(encoded.id);
                } else {
                    edits.push(MobileVaultEdit::Remove {
                        id: login.id.clone(),
                    });
                }
            }
            for (id, record) in &remote {
                if !found.contains(*id)
                    && let Some(login) = decode_login(record)
                {
                    edits.push(MobileVaultEdit::AddLogin { login });
                }
            }
        }
        Collection::Autofill => {
            for address in &snapshot.addresses {
                let Some(encoded) = encode_address(address, ids) else {
                    continue;
                };
                match remote.get(encoded.id.as_str()) {
                    Some(winner) => {
                        if winner.data != encoded.data
                            && let Some(mut next) = decode_address(winner)
                        {
                            next.id = address.id.clone();
                            edits.push(MobileVaultEdit::SaveAddress {
                                replacing: Some(address.id.clone()),
                                address: next,
                            });
                        }
                        found.insert(encoded.id);
                    }
                    None => edits.push(MobileVaultEdit::Remove {
                        id: address.id.clone(),
                    }),
                }
            }
            for (id, record) in &remote {
                if !found.contains(*id)
                    && let Some(address) = decode_address(record)
                {
                    edits.push(MobileVaultEdit::SaveAddress {
                        replacing: None,
                        address,
                    });
                }
            }
        }
        _ => {}
    }
    edits
}

fn encode_login(login: &MobileVaultLogin, ids: &RecordIds) -> Option<PlainRecord> {
    if !web_url(&login.origin) || login.password.is_empty() {
        return None;
    }
    let record = PasswordRecord {
        origin: login.origin.clone(),
        username: login.username.clone(),
        password: login.password.clone(),
        totp: login.totp.clone(),
    };
    // Keyed on the whole value, as the Mac keys it: the same password has the same id on every device.
    let version = Zeroizing::new(serde_json::to_string(&record).ok()?);
    record
        .to_record(ids.keyed(Collection::Passwords, &version), 1)
        .ok()
}

fn decode_login(plain: &PlainRecord) -> Option<MobileVaultLogin> {
    let record = PasswordRecord::from_record(plain).ok()?;
    if !web_url(&record.origin) || record.password.is_empty() {
        return None;
    }
    Some(MobileVaultLogin {
        id: String::new(),
        origin: record.origin.clone(),
        username: record.username.clone(),
        password: record.password.clone(),
        totp: record.totp.clone(),
    })
}

fn encode_address(address: &MobileVaultAddress, ids: &RecordIds) -> Option<PlainRecord> {
    let record = AddressRecord {
        name: address.name.clone(),
        organization: address.organization.clone(),
        street: address.street.clone(),
        city: address.city.clone(),
        region: address.region.clone(),
        postal: address.postal.clone(),
        country: address.country.clone(),
        tel: address.tel.clone(),
        email: address.email.clone(),
    };
    record
        .to_record(
            ids.keyed(Collection::Autofill, &record.first_merge_key()),
            1,
        )
        .ok()
}

fn decode_address(plain: &PlainRecord) -> Option<MobileVaultAddress> {
    let record = AddressRecord::from_record(plain).ok()?;
    Some(MobileVaultAddress {
        id: String::new(),
        name: record.name,
        organization: record.organization,
        street: record.street,
        city: record.city,
        region: record.region,
        postal: record.postal,
        country: record.country,
        tel: record.tel,
        email: record.email,
    })
}
