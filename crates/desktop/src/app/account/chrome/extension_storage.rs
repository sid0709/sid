//! What the extensions brought from Chrome keep in `chrome.storage`: Chrome holds each extension's
//! `chrome.storage.sync` in `Sync Extension Settings/<id>` and its `chrome.storage.local` in
//! `Local Extension Settings/<id>`, each a LevelDB whose keys are the items' keys and whose values
//! are the items' values as JSON text. Chrome Sync carries the sync area to the account's other
//! computers (an authenticator's accounts, a highlighter's word lists); the local area stays on
//! this one (a tab saver's lists), and Chrome on this computer is where both are found.
//!
//! Chrome may be running and holds the databases open, so each is copied first (without its lock)
//! and the copy is read.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use rusty_leveldb::{DB, LdbIterator, Options};
use serde_json::{Map, Value};

/// An area's items, as the extension set them.
pub(crate) type Items = Map<String, Value>;

/// One extension's two areas in Chrome.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExtensionData {
    /// `chrome.storage.sync`.
    pub(crate) sync: Items,
    /// `chrome.storage.local`.
    pub(crate) local: Items,
}

impl ExtensionData {
    pub(crate) fn is_empty(&self) -> bool {
        self.sync.is_empty() && self.local.is_empty()
    }
}

/// The most of an area's files copied and read. Chrome lets a local area grow to 10 MB, or without
/// limit with `unlimitedStorage`; past this an area is left behind rather than read into memory.
const LARGEST_AREA: u64 = 64 << 20;

/// The `chrome.storage` of the extensions `ids` in the Chrome profile folder `profile`, for those
/// that have any, and what could not be read.
pub(super) fn read(
    profile: &Path,
    ids: &[String],
) -> (BTreeMap<String, ExtensionData>, Vec<String>) {
    let mut found = BTreeMap::new();
    let mut errors = Vec::new();
    for id in ids {
        if !is_extension_id(id) {
            continue;
        }
        let mut data = ExtensionData::default();
        for (folder, items) in [
            ("Sync Extension Settings", &mut data.sync),
            ("Local Extension Settings", &mut data.local),
        ] {
            match area(&profile.join(folder).join(id)) {
                Ok(read) => *items = read,
                Err(error) => errors.push(format!("Extension data ({id}): {error}")),
            }
        }
        if !data.is_empty() {
            found.insert(id.clone(), data);
        }
    }
    (found, errors)
}

/// An extension id of Chrome's kind: 32 letters from a to p. Anything else never names a folder.
fn is_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|letter| (b'a'..=b'p').contains(&letter))
}

/// The items of the area in the LevelDB `folder`; none when there is no such folder.
pub(super) fn area(folder: &Path) -> Result<Items, String> {
    if !folder.is_dir() {
        return Ok(Items::new());
    }
    let copy = tempfile::tempdir().map_err(|error| error.to_string())?;
    copy_database(folder, copy.path())?;
    let options = Options {
        create_if_missing: false,
        ..Options::default()
    };
    let mut database = DB::open(copy.path(), options).map_err(|error| error.to_string())?;
    let mut entries = database.new_iter().map_err(|error| error.to_string())?;
    let mut items = Items::new();
    while let Some((key, value)) = LdbIterator::next(&mut entries) {
        let (Ok(key), Ok(value)) = (String::from_utf8(key), std::str::from_utf8(&value)) else {
            continue;
        };
        // Chrome writes each value as JSON text; one that is not is left out.
        if let Ok(value) = serde_json::from_str::<Value>(value) {
            items.insert(key, value);
        }
    }
    Ok(items)
}

/// Copies the files of a LevelDB (not its lock, which Chrome holds while it runs) into `to`.
fn copy_database(from: &Path, to: &Path) -> Result<(), String> {
    let mut total = 0;
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(from).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let metadata = entry.metadata().map_err(|error| error.to_string())?;
        if !metadata.is_file() || entry.file_name() == "LOCK" {
            continue;
        }
        total += metadata.len();
        if total > LARGEST_AREA {
            return Err("too large to bring".to_owned());
        }
        files.push(entry.path());
    }
    for file in files {
        let Some(name) = file.file_name() else {
            continue;
        };
        std::fs::copy(&file, to.join(name)).map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rusty_leveldb::CompressorId;

    use super::*;

    const AUTHENTICATOR: &str = "bhghoamapcdpbohphigoooaddinpkbai";

    /// A LevelDB as Chrome's value store writes it: item keys, JSON values, Snappy-compressed
    /// tables once flushed.
    fn database(folder: &Path, items: &[(&str, &str)], flush: bool) {
        std::fs::create_dir_all(folder).unwrap();
        let options = Options {
            compressor: rusty_leveldb::compressor::SnappyCompressor::ID,
            ..Options::default()
        };
        let mut database = DB::open(folder, options).unwrap();
        for (key, value) in items {
            database.put(key.as_bytes(), value.as_bytes()).unwrap();
        }
        if flush {
            database.compact_range(b"", b"\xff").unwrap();
        }
        database.flush().unwrap();
    }

    #[test]
    fn both_areas_of_an_extension_are_read_from_copies() {
        let profile = tempfile::tempdir().unwrap();
        let sync = profile
            .path()
            .join("Sync Extension Settings")
            .join(AUTHENTICATOR);
        database(
            &sync,
            &[
                ("UserSettings", r#"{"storageLocation":"sync"}"#),
                (
                    "a1b2",
                    r#"{"account":"me@example.com","secret":"JBSWY3DPEHPK3PXP"}"#,
                ),
            ],
            true,
        );
        let local = profile
            .path()
            .join("Local Extension Settings")
            .join(AUTHENTICATOR);
        database(
            &local,
            &[("state", r#"[1,2,3]"#), ("broken", "not json")],
            false,
        );
        // Chrome's lock is there while it runs; reading does not need it.
        std::fs::write(sync.join("LOCK"), b"").unwrap();

        let (found, errors) = read(
            profile.path(),
            &[
                AUTHENTICATOR.to_owned(),
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned(),
            ],
        );
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(found.len(), 1, "an extension with no data is left out");
        let data = &found[AUTHENTICATOR];
        assert_eq!(data.sync["UserSettings"]["storageLocation"], "sync");
        assert_eq!(data.sync["a1b2"]["account"], "me@example.com");
        assert_eq!(data.local["state"], serde_json::json!([1, 2, 3]));
        assert!(!data.local.contains_key("broken"));
        // The original is read, not changed: no files of a reader's were added to it.
        assert!(sync.join("LOCK").is_file());
    }

    #[test]
    fn no_folder_is_no_items_and_odd_ids_are_never_looked_up() {
        let profile = tempfile::tempdir().unwrap();
        assert_eq!(area(&profile.path().join("nothing")).unwrap(), Items::new());
        let (found, errors) = read(profile.path(), &["../../etc".to_owned()]);
        assert!(found.is_empty() && errors.is_empty());
        assert!(!is_extension_id("BHGHOAMAPCDPBOHPHIGOOOADDINPKBAI"));
        assert!(is_extension_id(AUTHENTICATOR));
    }
}
