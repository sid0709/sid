//! The typed plaintext of each synced collection (protocol 7.1). Each type mirrors what `browser-core`, the
//! password store and the Memory Vault hold today, as flat JSON records the server never sees.
//!
//! Rules every schema follows:
//!
//! - A record is a flat JSON object. Adding an optional field does not change the schema number; removing or
//!   re-meaning one does, and then [`current_version`] is raised. A client that meets a record with a higher number
//!   than it knows leaves it alone (the engine reports it as unsupported).
//! - Items with a natural key (a page address, an origin and user name, a setting) get a **keyed** record id,
//!   [`RecordIds::keyed`], so two devices that never met agree on it. Items without one get a random id.
//! - Nothing that reveals a secret of the device leaves it: [`is_synced_setting`] is an allow-list, not a deny-list.

mod bookmarks;
mod credentials;
mod extensions;
mod icons;
mod settings;
mod tabs;
#[cfg(test)]
mod tests;

pub use bookmarks::{BookmarkKind, BookmarkRecord, HistoryRecord};
pub use credentials::{AddressRecord, PasswordRecord};
pub use icons::SiteIconRecord;
pub use extensions::{
    AnnotationRecord, CollectionRecord, ExtensionRecord, ExtensionSettingRecord, ReadingListRecord,
    is_extension_id,
};
pub use settings::{SYNCED_SETTINGS, SettingRecord, is_synced_setting};
pub use tabs::{
    MAX_SHARED_TABS, RemoteDevice, RemoteTab, RemoteTabWindow, TabsRecord, remote_devices,
};

use std::{collections::BTreeMap, fmt};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{
    client::DeviceEntry,
    crypto::{AccountKey, record_id_for},
    error::{Error, Result},
    protocol::Collection,
    record::{PlainRecord, random_id},
};

/// The schema number this build writes and understands for a collection.
pub fn current_version(_collection: Collection) -> u16 {
    1
}

/// Makes record ids: keyed for items with a natural key, random otherwise. Cheap to clone out of an
/// [`Account`](crate::Account).
#[derive(Clone)]
pub struct RecordIds {
    key: AccountKey,
}

impl RecordIds {
    pub(crate) fn new(key: AccountKey) -> Self {
        Self { key }
    }

    /// The id every device derives for `natural_key` in `collection`.
    pub fn keyed(&self, collection: Collection, natural_key: &str) -> String {
        record_id_for(&self.key, collection.name(), natural_key)
    }

    /// A new random id.
    pub fn random(&self) -> String {
        random_id()
    }
}

/// A typed record of one collection.
pub trait Schema: Serialize + DeserializeOwned {
    /// The collection the record belongs to.
    const COLLECTION: Collection;

    /// The natural key its id is derived from, when it has one.
    fn natural_key(&self) -> Option<String> {
        None
    }

    /// The record in the form the engine moves.
    fn to_record(&self, id: impl Into<String>, updated_at: u64) -> Result<PlainRecord> {
        let data = serde_json::to_value(self).map_err(|_| Error::Invalid("record content"))?;
        Ok(PlainRecord::new(
            id,
            updated_at,
            current_version(Self::COLLECTION),
            data,
        ))
    }

    /// The typed record in `record`, or an error when it is a tombstone or of a shape this build does not know.
    fn from_record(record: &PlainRecord) -> Result<Self> {
        if record.deleted {
            return Err(Error::Invalid("a deleted record has no content"));
        }
        if record.schema > current_version(Self::COLLECTION) {
            return Err(Error::Invalid("record of a newer schema"));
        }
        serde_json::from_value(record.data.clone()).map_err(|_| Error::Invalid("record content"))
    }
}

/// Whether `url` may be synced or sent: web pages only.
pub fn is_web_url(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && !lower.contains(char::is_whitespace)
}
