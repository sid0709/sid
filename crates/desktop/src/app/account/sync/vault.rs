use std::collections::{BTreeMap, BTreeSet, HashMap};

use account::{
    Collection, Error, PlainRecord,
    schema::{AddressRecord, PasswordRecord, RecordIds, Schema},
};
use zeroize::Zeroizing;

use crate::private_data::{Address, Login, Record, RecordKind, Store, VaultSyncEdit};

pub(super) struct Observed {
    rows: BTreeMap<String, PlainRecord>,
}

impl Observed {
    pub(super) fn read(
        store: &Store,
        collection: Collection,
        ids: &RecordIds,
    ) -> account::Result<Self> {
        let rows = store.sync_records(kind(collection)).map_err(Error::Store)?;
        Ok(Self {
            rows: rows
                .into_iter()
                .filter_map(|(id, record)| Some((id, encode(&record, ids)?)))
                .collect(),
        })
    }

    pub(super) fn records(&self) -> Vec<PlainRecord> {
        self.rows.values().cloned().collect()
    }

    pub(super) fn apply(
        &self,
        store: &Store,
        collection: Collection,
        incoming: &[PlainRecord],
        ids: &RecordIds,
    ) -> account::Result<()> {
        let remote: BTreeMap<_, _> = incoming
            .iter()
            .filter_map(|record| Some((record.id.as_str(), (record, decode(collection, record)?))))
            .collect();
        let latest = latest_password_versions(incoming);
        store
            .apply_sync(kind(collection), |rows| {
                let mut changes = Vec::new();
                let mut found = BTreeSet::new();
                for (local_id, record) in rows {
                    let Some(encoded) = encode(&record, ids) else {
                        continue;
                    };
                    let current = encoded.id.as_str();
                    let base = self.rows.get(&local_id);
                    let untouched = base.is_some_and(|base| base.data == encoded.data);
                    if let Some((winner, incoming)) = remote.get(current) {
                        found.insert(current.to_owned());
                        if untouched
                            && needs_update(&record, incoming, winner, &encoded, &latest)
                            && let Some(record) = decode_marked(collection, winner, &latest)
                        {
                            changes.push(VaultSyncEdit::Save(Some(local_id), Box::new(record)));
                        }
                    } else if untouched {
                        changes.push(VaultSyncEdit::Remove(local_id));
                    } else if let Some(base) = base {
                        // A value changed while the network request was in flight. Preserve it.
                        // An incoming address whose identity is unchanged must wait for the next cycle.
                        if collection == Collection::Autofill {
                            found.insert(base.id.clone());
                        }
                    }
                }
                for (id, (winner, _)) in remote {
                    if !found.contains(id)
                        && let Some(record) = decode_marked(collection, winner, &latest)
                    {
                        changes.push(VaultSyncEdit::Save(None, Box::new(record)));
                    }
                }
                changes
            })
            .map_err(Error::Store)
    }
}

fn kind(collection: Collection) -> RecordKind {
    if collection == Collection::Passwords {
        RecordKind::Login
    } else {
        RecordKind::Address
    }
}

fn encode(record: &Record, ids: &RecordIds) -> Option<PlainRecord> {
    match record {
        Record::Login(login) if super::web_url(&login.origin) => {
            let record = PasswordRecord {
                origin: login.origin.clone(),
                username: login.username.clone(),
                password: login.password.clone(),
                totp: login.totp.clone(),
            };
            // Different password or verification-code values have separate keyed identifiers.
            // Concurrent edits can therefore coexist even if both replace the same old value.
            let version = Zeroizing::new(serde_json::to_string(&record).ok()?);
            record
                .to_record(ids.keyed(Collection::Passwords, &version), 1)
                .ok()
        }
        Record::Address(address) => {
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
        _ => None,
    }
}

fn decode(collection: Collection, plain: &PlainRecord) -> Option<Record> {
    match collection {
        Collection::Passwords => {
            let record = PasswordRecord::from_record(plain).ok()?;
            if !super::web_url(&record.origin) || record.password.is_empty() {
                return None;
            }
            Some(Record::Login(Login {
                origin: record.origin.clone(),
                username: record.username.clone(),
                password: record.password.clone(),
                totp: record.totp.clone(),
                older_sync_version: false,
            }))
        }
        Collection::Autofill => {
            let record = AddressRecord::from_record(plain).ok()?;
            Some(Record::Address(Address {
                name: record.name,
                organization: record.organization,
                street: record.street,
                city: record.city,
                region: record.region,
                postal: record.postal,
                country: record.country,
                tel: record.tel,
                email: record.email,
            }))
        }
        _ => None,
    }
}

fn decode_marked(
    collection: Collection,
    plain: &PlainRecord,
    latest: &HashMap<(String, String), (u64, String)>,
) -> Option<Record> {
    let mut record = decode(collection, plain)?;
    if let Record::Login(login) = &mut record {
        login.older_sync_version = older(login, plain, latest);
    }
    Some(record)
}

fn latest_password_versions(incoming: &[PlainRecord]) -> HashMap<(String, String), (u64, String)> {
    let mut latest = HashMap::new();
    for plain in incoming {
        let Ok(password) = PasswordRecord::from_record(plain) else {
            continue;
        };
        let key = (
            password.origin.to_ascii_lowercase(),
            password.username.clone(),
        );
        let time = (plain.updated_at, plain.id.clone());
        let kept = latest.entry(key).or_insert_with(|| time.clone());
        if time > *kept {
            *kept = time;
        }
    }
    latest
}

fn older(
    login: &Login,
    record: &PlainRecord,
    latest: &HashMap<(String, String), (u64, String)>,
) -> bool {
    let key = (login.origin.to_ascii_lowercase(), login.username.clone());
    latest
        .get(&key)
        .is_some_and(|(time, id)| (*time, id.as_str()) > (record.updated_at, record.id.as_str()))
}

fn needs_update(
    current: &Record,
    incoming: &Record,
    winner: &PlainRecord,
    encoded: &PlainRecord,
    latest: &HashMap<(String, String), (u64, String)>,
) -> bool {
    if let (Record::Login(login), Record::Login(_)) = (current, incoming) {
        return login.older_sync_version != older(login, winner, latest);
    }
    winner.data != encoded.data
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::account::tests::sample_account;

    #[test]
    fn concurrent_password_values_for_one_login_have_distinct_versions_and_mark_the_older() {
        let account = sample_account();
        let ids = account.record_ids();
        let password = |secret: &str| {
            Record::Login(Login {
                origin: "https://example.org".into(),
                username: "test-account".into(),
                password: secret.into(),
                totp: None,
                older_sync_version: false,
            })
        };
        let mut first = encode(&password("generated-first-test-password"), &ids).unwrap();
        let mut second = encode(&password("generated-second-test-password"), &ids).unwrap();
        assert_ne!(first.id, second.id);
        first.updated_at = 101;
        second.updated_at = 102;
        let incoming = vec![first, second];
        let latest = latest_password_versions(&incoming);
        for (position, plain) in incoming.iter().enumerate() {
            let Some(Record::Login(login)) = decode_marked(Collection::Passwords, plain, &latest)
            else {
                panic!("the password record must decode");
            };
            assert_eq!(login.older_sync_version, position == 0);
        }
    }
}
