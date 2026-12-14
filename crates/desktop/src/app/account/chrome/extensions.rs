//! The Chrome Web Store extensions a Chrome profile has, from its preferences
//! (`extensions.settings`): those the person installed from the Store and kept on, as Chrome Sync
//! would carry them. Chrome's own pieces, extensions that came with Chrome or the computer,
//! unpacked or policy extensions, themes and switched-off extensions stay behind.

use std::path::Path;

use serde_json::{Map, Value};

/// Chromium's `Extension::InitFromValueFlags`, kept with each extension as `creation_flags`.
const FROM_WEBSTORE: i64 = 1 << 3;
const WAS_INSTALLED_BY_DEFAULT: i64 = 1 << 7;
const WAS_INSTALLED_BY_OEM: i64 = 1 << 10;
/// `ManifestLocation::kInternal`: installed from the Store (or a CRX) by the person.
const INTERNAL: i64 = 1;

pub(super) fn installed(profile: &Path) -> Vec<String> {
    let read = |name: &str| {
        crate::profile_picker::import::sources::open_json(&profile.join(name)).unwrap_or_default()
    };
    // Chrome keeps the settings in Secure Preferences on macOS and Windows, and in Preferences
    // elsewhere; an entry may have parts in both.
    from_preferences(&[read("Preferences"), read("Secure Preferences")])
}

/// The ids to bring, sorted, from preference files read in order (a later file's value of a key
/// wins).
pub(super) fn from_preferences(files: &[Value]) -> Vec<String> {
    let mut entries: Map<String, Value> = Map::new();
    for file in files {
        for (id, entry) in file["extensions"]["settings"].as_object().into_iter().flatten() {
            let Some(entry) = entry.as_object() else {
                continue;
            };
            let merged = entries
                .entry(id.clone())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(merged) = merged.as_object_mut() {
                merged.extend(entry.clone());
            }
        }
    }
    let mut ids: Vec<String> = entries
        .into_iter()
        .filter(|(id, entry)| account::schema::is_extension_id(id) && brought(entry))
        .map(|(id, _)| id)
        .collect();
    ids.sort();
    ids
}

fn brought(entry: &Value) -> bool {
    let number = |key: &str| entry.get(key).and_then(Value::as_i64).unwrap_or(0);
    let flag = |key: &str| entry.get(key).and_then(Value::as_bool).unwrap_or(false);
    let flags = number("creation_flags");
    let from_store = flag("from_webstore") || flags & FROM_WEBSTORE != 0;
    let came_with_chrome = flag("was_installed_by_default")
        || flag("was_installed_by_oem")
        || flags & (WAS_INSTALLED_BY_DEFAULT | WAS_INSTALLED_BY_OEM) != 0;
    // Older Chrome keeps `state` (1 on); every Chrome keeps the reasons it is off, as a number
    // or, lately, a list.
    let off = entry
        .get("state")
        .and_then(Value::as_i64)
        .is_some_and(|state| state != 1)
        || match entry.get("disable_reasons") {
            Some(Value::Number(reasons)) => reasons.as_i64() != Some(0),
            Some(Value::Array(reasons)) => !reasons.is_empty(),
            _ => false,
        };
    let blocked = number("blacklist_state") != 0 || number("blocklist_state") != 0;
    let theme = entry.pointer("/manifest/theme").is_some();
    number("location") == INTERNAL && from_store && !came_with_chrome && !off && !blocked && !theme
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const KEPT: &str = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
    const FLAGGED: &str = "nngceckbapebfimnlniiiahkandclblb";

    #[test]
    fn only_store_extensions_the_person_installed_and_kept_on_are_brought() {
        let a = |letter: char| letter.to_string().repeat(32);
        let preferences = json!({ "extensions": { "settings": {
            KEPT: { "location": 1, "from_webstore": true, "state": 1 },
            // Only its creation flags say it came from the Store.
            FLAGGED: { "location": 1, "creation_flags": 9 },
            a('a'): { "location": 5, "from_webstore": true },
            a('b'): { "location": 1, "from_webstore": true, "was_installed_by_default": true },
            a('c'): { "location": 4 },
            a('d'): { "location": 1, "from_webstore": true, "disable_reasons": 1 },
            a('e'): { "location": 1, "from_webstore": true, "disable_reasons": [1] },
            a('f'): { "location": 1, "from_webstore": true, "manifest": { "theme": {} } },
            a('g'): { "location": 1, "from_webstore": false },
            a('h'): { "location": 1, "creation_flags": 8 | 128 },
            a('i'): { "location": 1, "from_webstore": true, "blacklist_state": 1 },
            a('j'): { "location": 1, "from_webstore": true, "state": 0 },
            a('k'): { "location": 1, "from_webstore": true, "disable_reasons": [] },
            "not an id": { "location": 1, "from_webstore": true }
        }}});
        assert_eq!(
            from_preferences(&[preferences]),
            [KEPT.to_owned(), a('k'), FLAGGED.to_owned()]
        );
    }

    #[test]
    fn an_entry_split_over_both_files_is_read_whole() {
        let plain = json!({ "extensions": { "settings": {
            KEPT: { "location": 1, "from_webstore": true }
        }}});
        let secure = json!({ "extensions": { "settings": {
            KEPT: { "disable_reasons": [2] },
            FLAGGED: { "location": 1, "from_webstore": true }
        }}});
        assert_eq!(
            from_preferences(&[plain, secure]),
            [FLAGGED.to_owned()]
        );
    }
}
