//! The Chrome Web Store extensions a Chrome profile has, from its preferences
//! (`extensions.settings`): those the person installed from the Store and kept on, as Chrome Sync
//! would carry them. Chrome's own pieces, extensions that came with Chrome or the computer,
//! unpacked or policy extensions, themes and switched-off extensions stay behind.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::profile_picker::import::sources::open_json;

/// Chromium's `Extension::InitFromValueFlags`, kept with each extension as `creation_flags`.
const FROM_WEBSTORE: i64 = 1 << 3;
const WAS_INSTALLED_BY_DEFAULT: i64 = 1 << 7;
const WAS_INSTALLED_BY_OEM: i64 = 1 << 10;
/// `ManifestLocation::kInternal`: installed from the Store (or a CRX) by the person.
const INTERNAL: i64 = 1;
/// The longest name kept.
const LONGEST_NAME: usize = 200;

/// An extension to bring: its id, and its name and version as Chrome has them (empty when they
/// cannot be read).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Extension {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
}

pub(super) fn installed(profile: &Path) -> Vec<Extension> {
    let read = |name: &str| open_json(&profile.join(name)).unwrap_or_default();
    // Chrome keeps the settings in Secure Preferences on macOS and Windows, and in Preferences
    // elsewhere; an entry may have parts in both.
    from_preferences(
        &[read("Preferences"), read("Secure Preferences")],
        &profile.join("Extensions"),
    )
}

/// The extensions to bring, by id, from preference files read in order (a later file's value of a
/// key wins). An extension's manifest comes from its entry, or else from its folder under
/// `folders` (Chrome's `Extensions`).
pub(super) fn from_preferences(files: &[Value], folders: &Path) -> Vec<Extension> {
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
    let mut extensions: Vec<Extension> = entries
        .into_iter()
        .filter(|(id, entry)| account::schema::is_extension_id(id) && brought(entry))
        .map(|(id, entry)| {
            let folder = folder(&entry, folders);
            let manifest = entry
                .get("manifest")
                .cloned()
                .or_else(|| open_json(&folder.as_ref()?.join("manifest.json")).ok())
                .unwrap_or_default();
            let version = manifest["version"].as_str().unwrap_or_default().to_owned();
            let name = name(&manifest, folder.as_deref());
            Extension { id, name, version }
        })
        .collect();
    extensions.sort_by(|a, b| a.id.cmp(&b.id));
    extensions
}

/// The extension's folder: `path` in its entry is relative to Chrome's `Extensions`.
fn folder(entry: &Value, folders: &Path) -> Option<PathBuf> {
    let path = entry.get("path")?.as_str()?;
    let plain = !path.is_empty()
        && !path.starts_with('/')
        && Path::new(path)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
    plain.then(|| folders.join(path))
}

/// The manifest's name, in the extension's default language when it names a message.
fn name(manifest: &Value, folder: Option<&Path>) -> String {
    let name = manifest["name"].as_str().unwrap_or_default().trim();
    let message = name
        .strip_prefix("__MSG_")
        .and_then(|rest| rest.strip_suffix("__"));
    let name = match message {
        Some(key) => {
            let language = manifest["default_locale"].as_str().unwrap_or("en");
            folder
                .filter(|_| !language.contains(['/', '\\', '.']))
                .and_then(|folder| {
                    open_json(&folder.join("_locales").join(language).join("messages.json")).ok()
                })
                .and_then(|messages| {
                    messages.as_object()?.iter().find_map(|(found, entry)| {
                        found
                            .eq_ignore_ascii_case(key)
                            .then(|| entry["message"].as_str().map(str::to_owned))?
                    })
                })
                .unwrap_or_default()
        }
        None => name.to_owned(),
    };
    name.trim().chars().take(LONGEST_NAME).collect()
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

    fn ids(extensions: &[Extension]) -> Vec<&str> {
        extensions.iter().map(|extension| extension.id.as_str()).collect()
    }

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
        let found = from_preferences(&[preferences], Path::new("/nowhere"));
        assert_eq!(ids(&found), [KEPT, a('k').as_str(), FLAGGED]);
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
        let found = from_preferences(&[plain, secure], Path::new("/nowhere"));
        assert_eq!(ids(&found), [FLAGGED]);
    }

    #[test]
    fn names_and_versions_come_from_the_manifest_in_the_entry_or_the_folder() {
        let folders = tempfile::tempdir().unwrap();
        let version = folders.path().join(FLAGGED).join("2024.1.2_0");
        std::fs::create_dir_all(version.join("_locales/ko")).unwrap();
        std::fs::write(
            version.join("manifest.json"),
            json!({ "name": "__MSG_appName__", "version": "2024.1.2", "default_locale": "ko" })
                .to_string(),
        )
        .unwrap();
        std::fs::write(
            version.join("_locales/ko/messages.json"),
            json!({ "APPNAME": { "message": "비트워든" } }).to_string(),
        )
        .unwrap();
        let preferences = json!({ "extensions": { "settings": {
            KEPT: { "location": 1, "from_webstore": true,
                    "manifest": { "name": "uBlock Origin", "version": "1.58.0" } },
            FLAGGED: { "location": 1, "from_webstore": true, "path": format!("{FLAGGED}/2024.1.2_0") }
        }}});
        let found = from_preferences(&[preferences], folders.path());
        assert_eq!(
            found,
            [
                Extension {
                    id: KEPT.into(),
                    name: "uBlock Origin".into(),
                    version: "1.58.0".into()
                },
                Extension {
                    id: FLAGGED.into(),
                    name: "비트워든".into(),
                    version: "2024.1.2".into()
                },
            ]
        );
        // A path that leaves Chrome's folder is not read.
        let escape = json!({ "extensions": { "settings": {
            KEPT: { "location": 1, "from_webstore": true, "path": "../../etc" }
        }}});
        assert_eq!(from_preferences(&[escape], folders.path())[0].version, "");
    }
}
