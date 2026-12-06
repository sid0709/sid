//! A synced record: its plaintext, and how it is sealed and opened (protocol 3.5, 7.2).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::{
    crypto::{self, AccountKey, b64_decode, b64_encode},
    error::{Error, Result},
    protocol::{Collection, WireRecord},
};

/// The most bytes a record's payload may have (protocol 10).
pub const MAX_PAYLOAD: usize = 256 * 1024;
/// Plaintexts are padded to a multiple of this many bytes.
const PAD_BLOCK: usize = 64;

/// A record with its content in the clear: what the store and the screens work with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlainRecord {
    /// Sixteen bytes, base64url (22 characters).
    pub id: String,
    /// When it was last changed, in Unix milliseconds on the changing device's clock.
    pub updated_at: u64,
    /// The device that wrote this version (empty for a record not yet pushed).
    pub device: String,
    /// A tombstone: the record was deleted. `data` is `Null`.
    pub deleted: bool,
    /// The schema number of `data` (see `schema`).
    pub schema: u16,
    /// The content, one of the typed records of `schema` as JSON.
    pub data: Value,
}

impl PlainRecord {
    /// A live record.
    pub fn new(id: impl Into<String>, updated_at: u64, schema: u16, data: Value) -> Self {
        Self {
            id: id.into(),
            updated_at,
            device: String::new(),
            deleted: false,
            schema,
            data,
        }
    }

    /// A tombstone.
    pub fn tombstone(id: impl Into<String>, updated_at: u64, schema: u16) -> Self {
        Self {
            id: id.into(),
            updated_at,
            device: String::new(),
            deleted: true,
            schema,
            data: Value::Null,
        }
    }
}

/// Whether `(updated_at, device)` of a remote version beats a local one: the protocol's last-writer-wins order
/// (protocol 7.3). Equal versions do not beat each other.
pub fn is_newer(remote: (u64, &str), local: (u64, &str)) -> bool {
    remote > local
}

/// A valid record id: 16 bytes in base64url.
pub fn is_valid_id(id: &str) -> bool {
    id.len() == 22 && b64_decode(id).is_ok_and(|bytes| bytes.len() == 16)
}

/// A fresh random record id.
pub fn random_id() -> String {
    b64_encode(crypto::random_bytes::<16>())
}

/// What a record's ciphertext is bound to (protocol 3.5): where it lives, which schema it has, when it was written
/// and whether it is a deletion. The server cannot move a record, relabel it, give an old version a new time, or
/// turn a record into a deletion (or the reverse) without the ciphertext failing to open.
fn aad(
    account_id: &str,
    collection: Collection,
    record_id: &str,
    schema: u16,
    updated_at: u64,
    deleted: bool,
) -> Vec<u8> {
    let mut aad = b"sid-rec-v2".to_vec();
    for part in [account_id, collection.name(), record_id] {
        aad.extend_from_slice(&(part.len() as u16).to_be_bytes());
        aad.extend_from_slice(part.as_bytes());
    }
    aad.extend_from_slice(&schema.to_be_bytes());
    aad.extend_from_slice(&updated_at.to_be_bytes());
    aad.push(u8::from(deleted));
    aad
}

fn pad(json: &[u8]) -> Vec<u8> {
    let mut padded = Vec::with_capacity(json.len() + PAD_BLOCK);
    padded.extend_from_slice(json);
    padded.push(0x80);
    while !padded.len().is_multiple_of(PAD_BLOCK) {
        padded.push(0);
    }
    padded
}

fn unpad(padded: &[u8]) -> Result<&[u8]> {
    let end = padded
        .iter()
        .rposition(|byte| *byte != 0)
        .ok_or(Error::Crypto("bad padding"))?;
    if padded[end] != 0x80 {
        return Err(Error::Crypto("bad padding"));
    }
    Ok(&padded[..end])
}

/// A record sealed for the server. The device field is left empty: the server fills it from the token.
pub fn seal_record(
    key: &AccountKey,
    account_id: &str,
    collection: Collection,
    record: &PlainRecord,
) -> Result<WireRecord> {
    if !is_valid_id(&record.id) {
        return Err(Error::Invalid("record id"));
    }
    // A deletion is sealed too (an empty content), so that only a holder of the account key can make one.
    let json = if record.deleted {
        Zeroizing::new(Vec::new())
    } else {
        Zeroizing::new(
            serde_json::to_vec(&record.data).map_err(|_| Error::Invalid("record content"))?,
        )
    };
    let padded = Zeroizing::new(pad(&json));
    let sealed = crypto::seal(
        key.collection_key(collection.name()).as_bytes(),
        &aad(
            account_id,
            collection,
            &record.id,
            record.schema,
            record.updated_at,
            record.deleted,
        ),
        &padded,
    )?;
    if sealed.len() > MAX_PAYLOAD {
        return Err(Error::Invalid("record too large"));
    }
    let payload = b64_encode(sealed);
    Ok(WireRecord {
        id: record.id.clone(),
        updated_at: record.updated_at,
        device: String::new(),
        deleted: record.deleted,
        schema: record.schema,
        payload,
        seq: None,
    })
}

/// The record a wire record holds. Fails when the payload was changed, moved to another place, or made with
/// another key.
pub fn open_record(
    key: &AccountKey,
    account_id: &str,
    collection: Collection,
    wire: &WireRecord,
) -> Result<PlainRecord> {
    let sealed = b64_decode(&wire.payload)?;
    let padded = crypto::open(
        key.collection_key(collection.name()).as_bytes(),
        &aad(
            account_id,
            collection,
            &wire.id,
            wire.schema,
            wire.updated_at,
            wire.deleted,
        ),
        &sealed,
    )?;
    let json = unpad(&padded)?;
    if wire.deleted {
        return if json.is_empty() {
            Ok(PlainRecord {
                id: wire.id.clone(),
                updated_at: wire.updated_at,
                device: wire.device.clone(),
                deleted: true,
                schema: wire.schema,
                data: Value::Null,
            })
        } else {
            Err(Error::Crypto("a deletion with content"))
        };
    }
    let data: Value =
        serde_json::from_slice(json).map_err(|_| Error::Crypto("record content is not JSON"))?;
    Ok(PlainRecord {
        id: wire.id.clone(),
        updated_at: wire.updated_at,
        device: wire.device.clone(),
        deleted: false,
        schema: wire.schema,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key() -> AccountKey {
        AccountKey::from_bytes([5; 32])
    }

    fn record() -> PlainRecord {
        PlainRecord::new(
            random_id(),
            1_800_000_000_000,
            1,
            json!({"title": "A page", "url": "https://example.com/"}),
        )
    }

    #[test]
    fn a_record_round_trips() {
        let plain = record();
        let wire = seal_record(&key(), "acct", Collection::Bookmarks, &plain).unwrap();
        assert!(!wire.deleted);
        assert!(!wire.payload.contains("example.com"));
        assert_eq!(wire.id, plain.id);
        let opened = open_record(&key(), "acct", Collection::Bookmarks, &wire).unwrap();
        assert_eq!(opened.data, plain.data);
        assert_eq!(opened.updated_at, plain.updated_at);
    }

    #[test]
    fn the_server_cannot_move_a_record() {
        let wire = seal_record(&key(), "acct", Collection::Bookmarks, &record()).unwrap();
        // Another collection, another account, another id, another schema: none opens.
        assert!(open_record(&key(), "acct", Collection::History, &wire).is_err());
        assert!(open_record(&key(), "other", Collection::Bookmarks, &wire).is_err());
        let mut moved = wire.clone();
        moved.id = random_id();
        assert!(open_record(&key(), "acct", Collection::Bookmarks, &moved).is_err());
        let mut relabeled = wire.clone();
        relabeled.schema = 2;
        assert!(open_record(&key(), "acct", Collection::Bookmarks, &relabeled).is_err());
        assert!(
            open_record(
                &AccountKey::from_bytes([6; 32]),
                "acct",
                Collection::Bookmarks,
                &wire
            )
            .is_err()
        );
        // And a flipped bit anywhere in the payload.
        let mut raw = b64_decode(&wire.payload).unwrap();
        for index in [0, 1, 30, raw.len() - 1] {
            raw[index] ^= 1;
            let mut changed = wire.clone();
            changed.payload = b64_encode(&raw);
            assert!(open_record(&key(), "acct", Collection::Bookmarks, &changed).is_err());
            raw[index] ^= 1;
        }
    }

    #[test]
    fn plaintexts_are_padded_to_blocks_of_64_bytes() {
        let sizes: Vec<usize> = ["a", "aaaaaaaaaaaaaaaaaaaaaaaa", &"b".repeat(100)]
            .iter()
            .map(|text| {
                let plain = PlainRecord::new(random_id(), 1, 1, json!({ "t": text }));
                let wire = seal_record(&key(), "acct", Collection::Bookmarks, &plain).unwrap();
                b64_decode(&wire.payload).unwrap().len()
            })
            .collect();
        for size in &sizes {
            assert_eq!((size - 1 - 24 - 16) % 64, 0);
        }
        assert_eq!(sizes[0], sizes[1]);
        assert!(sizes[2] > sizes[0]);
        assert_eq!(unpad(&pad(b"{}")).unwrap(), b"{}");
        assert_eq!(unpad(&pad(b"")).unwrap(), b"");
        assert!(unpad(&[0u8; 64]).is_err());
        assert!(unpad(b"abc").is_err());
    }

    #[test]
    fn a_deletion_is_sealed_too_so_the_server_cannot_make_one() {
        let plain = PlainRecord::tombstone(random_id(), 5, 1);
        let wire = seal_record(&key(), "acct", Collection::History, &plain).unwrap();
        assert!(wire.deleted);
        assert!(!wire.payload.is_empty());
        let opened = open_record(&key(), "acct", Collection::History, &wire).unwrap();
        assert!(opened.deleted);
        assert_eq!(opened.data, Value::Null);
        // Without the key a deletion does not open: a server cannot invent one...
        assert!(
            open_record(
                &AccountKey::from_bytes([9; 32]),
                "acct",
                Collection::History,
                &wire
            )
            .is_err()
        );
        // ...or make a live record into one, or the reverse, or change when it happened.
        let mut forged = wire.clone();
        forged.payload = String::new();
        assert!(open_record(&key(), "acct", Collection::History, &forged).is_err());
        let live = seal_record(&key(), "acct", Collection::History, &record()).unwrap();
        let mut turned = live.clone();
        turned.deleted = true;
        assert!(open_record(&key(), "acct", Collection::History, &turned).is_err());
        let mut revived = wire.clone();
        revived.deleted = false;
        assert!(open_record(&key(), "acct", Collection::History, &revived).is_err());
        let mut later = wire.clone();
        later.updated_at += 1;
        assert!(open_record(&key(), "acct", Collection::History, &later).is_err());
    }

    #[test]
    fn an_old_version_cannot_be_given_a_newer_time() {
        let wire = seal_record(&key(), "acct", Collection::Bookmarks, &record()).unwrap();
        let mut replay = wire.clone();
        replay.updated_at = wire.updated_at + 60_000;
        assert!(open_record(&key(), "acct", Collection::Bookmarks, &replay).is_err());
        assert!(open_record(&key(), "acct", Collection::Bookmarks, &wire).is_ok());
    }

    #[test]
    fn ids_are_validated_and_random() {
        assert!(is_valid_id(&random_id()));
        assert_ne!(random_id(), random_id());
        for bad in ["", "short", &"a".repeat(23), "!!!!!!!!!!!!!!!!!!!!!!"] {
            assert!(!is_valid_id(bad), "{bad}");
        }
        let mut plain = record();
        plain.id = "bad".into();
        assert!(seal_record(&key(), "acct", Collection::Bookmarks, &plain).is_err());
    }

    #[test]
    fn the_last_writer_wins_with_the_device_breaking_ties() {
        assert!(is_newer((2, "a"), (1, "z")));
        assert!(!is_newer((1, "z"), (2, "a")));
        assert!(is_newer((1, "b"), (1, "a")));
        assert!(!is_newer((1, "a"), (1, "a")));
    }

    #[test]
    fn too_large_a_record_is_refused() {
        let plain = PlainRecord::new(random_id(), 1, 1, json!({ "t": "x".repeat(MAX_PAYLOAD) }));
        assert!(seal_record(&key(), "acct", Collection::Bookmarks, &plain).is_err());
    }
}
