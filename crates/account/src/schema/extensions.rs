//! Extension, reading-list and reserved records.

use super::*;

// ---- extensions --------------------------------------------------------------------------------------------

/// An installed extension, by its store id: which ones to install elsewhere, and whether they are on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionRecord {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// The version installed where the record was written, as Chrome Sync carries it: an install
    /// elsewhere gets the extension's permissions only when it fetches that same version. Empty
    /// in records of an older Sid.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
}

impl Schema for ExtensionRecord {
    const COLLECTION: Collection = Collection::Extensions;

    fn natural_key(&self) -> Option<String> {
        Some(self.id.clone())
    }
}

/// Whether `id` is an extension id of the Chrome kind: 32 letters from `a` to `p`.
pub fn is_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
}

// ---- reading list ------------------------------------------------------------------------------------------

/// A page saved for later (`Profile::reading_list`). One record a page (the id is keyed by the address).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadingListRecord {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub added_at: u64,
    #[serde(default)]
    pub read: bool,
}

impl Schema for ReadingListRecord {
    const COLLECTION: Collection = Collection::ReadingList;

    fn natural_key(&self) -> Option<String> {
        Some(self.url.clone())
    }
}

// ---- reserved ----------------------------------------------------------------------------------------------

/// A tab collection (reserved: the feature does not exist yet). The content is free JSON until it does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollectionRecord(pub BTreeMap<String, Value>);

impl Schema for CollectionRecord {
    const COLLECTION: Collection = Collection::Collections;
}

/// A page annotation (reserved: the feature does not exist yet).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnnotationRecord(pub BTreeMap<String, Value>);

impl Schema for AnnotationRecord {
    const COLLECTION: Collection = Collection::Annotations;
}
