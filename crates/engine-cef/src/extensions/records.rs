//! What Chromium keeps about each installed extension in the profile's preferences
//! (`extensions.settings.<id>`), as a list the toolbar and Settings can show. Chromium has no
//! client API for this (CEF has no extension interface), so the preferences are what is read.
//!
//! Reading is pure: `from_settings` takes the preferences as JSON and says where to find the
//! files an extension keeps, so that it is tested on made-up preferences.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::permissions;

/// One installed extension.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Record {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) description: String,
    pub(crate) enabled: bool,
    pub(crate) pinned: bool,
    /// Where it stands among the pinned ones, which is the order of the toolbar; 0 when it is
    /// not pinned.
    pub(crate) pin_position: usize,
    /// Allowed in private windows, which Chromium keeps off for every extension until asked.
    pub(crate) incognito: bool,
    /// Loaded from a folder on this computer rather than installed from the Web Store.
    pub(crate) unpacked: bool,
    /// What it may do, in plain words (`permissions::describe`).
    pub(crate) permissions: Vec<String>,
    /// It may read and change every site.
    pub(crate) all_sites: bool,
    /// The sites it may read and change, when not every site.
    pub(crate) sites: Vec<String>,
    /// The page its toolbar button opens, relative to the extension's folder.
    pub(crate) popup: Option<String>,
    /// It has a toolbar button (an action).
    pub(crate) has_action: bool,
    /// The file of its icon.
    pub(crate) icon: Option<PathBuf>,
    /// The folder its files are in.
    pub(crate) directory: Option<PathBuf>,
}

/// An extension's own files, as far as reading its preferences needs them.
pub(crate) trait Files {
    /// The text of a file in the extension's folder, `None` when it is not there.
    fn read(&self, directory: &Path, relative: &str) -> Option<String>;
    /// Whether a file is there.
    fn exists(&self, path: &Path) -> bool;
}

/// The disk.
pub(crate) struct Disk;

impl Files for Disk {
    fn read(&self, directory: &Path, relative: &str) -> Option<String> {
        if relative.split('/').any(|part| part == "..") {
            return None;
        }
        std::fs::read_to_string(directory.join(relative)).ok()
    }

    fn exists(&self, path: &Path) -> bool {
        path.is_file()
    }
}

/// Every extension in `settings` (the value of `extensions.settings`), sorted by name, with the
/// pinned ones marked. `roots` are the folders extensions are installed under (a path in the
/// preferences that is not absolute is relative to one of them).
pub(crate) fn from_settings(
    settings: &Value,
    pinned: &[String],
    roots: &[PathBuf],
    files: &dyn Files,
) -> Vec<Record> {
    let Some(entries) = settings.as_object() else {
        return Vec::new();
    };
    let mut records: Vec<Record> = entries
        .iter()
        .filter_map(|(id, entry)| {
            let position = pinned.iter().position(|pinned| pinned == id);
            let mut record = record(id, entry, position.is_some(), roots, files)?;
            record.pin_position = position.unwrap_or(0);
            Some(record)
        })
        .collect();
    records.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    records
}

fn record(
    id: &str,
    entry: &Value,
    pinned: bool,
    roots: &[PathBuf],
    files: &dyn Files,
) -> Option<Record> {
    if !is_extension_id(id) {
        return None;
    }
    let manifest = entry.get("manifest")?;
    let location = entry.get("location").and_then(Value::as_i64).unwrap_or(0);
    // Chromium's own pieces (the PDF viewer, the Web Store app) are components, not extensions
    // anyone installed.
    if matches!(location, 5 | 10) {
        return None;
    }
    let directory = directory(entry, roots, files);
    let text = |key: &str| manifest.get(key).and_then(Value::as_str).unwrap_or("");
    let messages = Messages::of(manifest, directory.as_deref(), files);
    let localized = |value: &str| messages.resolve(value);
    let name = localized(text("name"));
    let state = entry.get("state").and_then(Value::as_i64).unwrap_or(1);
    let disable_reasons = entry
        .get("disable_reasons")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let action = ["action", "browser_action", "page_action"]
        .into_iter()
        .find_map(|key| manifest.get(key));
    let popup = action
        .and_then(|action| action.get("default_popup"))
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty() && !path.contains("..") && !path.starts_with('/'))
        .map(str::to_owned);
    let (hosts, api) = split_permissions(manifest);
    let (all_sites, sites) = site_access(&hosts);
    Some(Record {
        id: id.to_owned(),
        name: if name.is_empty() { id.to_owned() } else { name },
        version: manifest
            .get("version_name")
            .and_then(Value::as_str)
            .unwrap_or_else(|| text("version"))
            .to_owned(),
        description: localized(text("description")),
        enabled: state == 1 && disable_reasons == 0,
        pinned,
        pin_position: 0,
        incognito: entry
            .get("incognito")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        unpacked: matches!(location, 4 | 8),
        permissions: permissions::describe(&api),
        all_sites,
        sites,
        popup,
        has_action: action.is_some(),
        icon: icon(manifest, action, directory.as_deref(), files),
        directory,
    })
}

/// An extension ID: 32 letters from `a` to `p`.
pub fn is_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
}

/// The folder an extension's files are in: an unpacked one by the path it was loaded from, an
/// installed one by the path under the profile's `Extensions` folder.
fn directory(entry: &Value, roots: &[PathBuf], files: &dyn Files) -> Option<PathBuf> {
    let path = entry.get("path").and_then(Value::as_str)?;
    let path = Path::new(path);
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    roots
        .iter()
        .map(|root| root.join(path))
        .find(|candidate| files.exists(&candidate.join("manifest.json")))
        .or_else(|| roots.first().map(|root| root.join(path)))
}

/// The host patterns and the API permissions of a manifest. A Manifest V2 extension lists hosts
/// among its permissions; a V3 one in `host_permissions` and, for its content scripts, in their
/// `matches`.
fn split_permissions(manifest: &Value) -> (Vec<String>, Vec<String>) {
    let strings = |key: &str| -> Vec<String> {
        manifest
            .get(key)
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut hosts = strings("host_permissions");
    let mut api = Vec::new();
    for permission in strings("permissions") {
        if is_host_pattern(&permission) {
            hosts.push(permission);
        } else {
            api.push(permission);
        }
    }
    if let Some(scripts) = manifest.get("content_scripts").and_then(Value::as_array) {
        for script in scripts {
            if let Some(matches) = script.get("matches").and_then(Value::as_array) {
                hosts.extend(matches.iter().filter_map(Value::as_str).map(str::to_owned));
            }
        }
    }
    hosts.sort();
    hosts.dedup();
    (hosts, api)
}

fn is_host_pattern(permission: &str) -> bool {
    permission == "<all_urls>" || permission.contains("://")
}

/// Whether the patterns reach every site, and the sites they name when they do not.
fn site_access(hosts: &[String]) -> (bool, Vec<String>) {
    let everywhere = |pattern: &str| {
        matches!(
            pattern,
            "<all_urls>" | "*://*/*" | "http://*/*" | "https://*/*" | "*://*/"
        )
    };
    if hosts.iter().any(|pattern| everywhere(pattern)) {
        return (true, Vec::new());
    }
    let sites = hosts
        .iter()
        .filter_map(|pattern| {
            let rest = pattern.split_once("://")?.1;
            let host = rest.split('/').next().unwrap_or(rest);
            (!host.is_empty()).then(|| host.to_owned())
        })
        .collect::<HashSet<_>>();
    let mut sites: Vec<String> = sites.into_iter().collect();
    sites.sort();
    (false, sites)
}

/// The icon file of an extension: the toolbar button's own, else the extension's. A size near
/// 32 pixels is the one to draw a button of 16 points on a screen of twice the pixels.
fn icon(
    manifest: &Value,
    action: Option<&Value>,
    directory: Option<&Path>,
    files: &dyn Files,
) -> Option<PathBuf> {
    let directory = directory?;
    let chosen = action
        .and_then(|action| action.get("default_icon"))
        .and_then(choose_icon)
        .or_else(|| manifest.get("icons").and_then(choose_icon))?;
    if chosen.contains("..") || chosen.starts_with('/') {
        return None;
    }
    let path = directory.join(chosen.trim_start_matches("./"));
    files.exists(&path).then_some(path)
}

/// An icon path from a manifest's `icons` or `default_icon`: a string, or sizes to paths. The
/// smallest size of 32 or more, else the largest.
fn choose_icon(value: &Value) -> Option<String> {
    if let Some(path) = value.as_str() {
        return Some(path.to_owned());
    }
    let sizes = value.as_object()?;
    let mut by_size: Vec<(u32, &str)> = sizes
        .iter()
        .filter_map(|(size, path)| Some((size.parse().ok()?, path.as_str()?)))
        .collect();
    by_size.sort_unstable();
    by_size
        .iter()
        .find(|(size, _)| *size >= 32)
        .or_else(|| by_size.last())
        .map(|(_, path)| (*path).to_owned())
}

/// The words of an extension's own languages (`_locales/<language>/messages.json`), for a name or
/// a description that says `__MSG_name__`.
struct Messages {
    table: Option<Value>,
}

impl Messages {
    fn of(manifest: &Value, directory: Option<&Path>, files: &dyn Files) -> Self {
        let table = directory.and_then(|directory| {
            let default = manifest
                .get("default_locale")
                .and_then(Value::as_str)
                .filter(|locale| {
                    locale
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
                })?;
            // The person's language first when the extension has it, else its default.
            [default]
                .into_iter()
                .find_map(|locale| {
                    files.read(directory, &format!("_locales/{locale}/messages.json"))
                })
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        });
        Self { table }
    }

    /// `__MSG_name__` as the extension's own word for it; any other text as it is.
    fn resolve(&self, value: &str) -> String {
        let Some(key) = value
            .strip_prefix("__MSG_")
            .and_then(|rest| rest.strip_suffix("__"))
        else {
            return value.to_owned();
        };
        let message = self.table.as_ref().and_then(|table| {
            // Message names are not case sensitive.
            table.as_object()?.iter().find_map(|(name, entry)| {
                name.eq_ignore_ascii_case(key)
                    .then(|| entry.get("message")?.as_str())
                    .flatten()
            })
        });
        message.map_or_else(String::new, str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::*;

    #[derive(Default)]
    struct Fake(HashMap<PathBuf, String>);

    impl Files for Fake {
        fn read(&self, directory: &Path, relative: &str) -> Option<String> {
            self.0.get(&directory.join(relative)).cloned()
        }
        fn exists(&self, path: &Path) -> bool {
            self.0.contains_key(path)
        }
    }

    const ID: &str = "nngceckbapebfimnlniiiahkandclblb";
    const OTHER: &str = "ddkjiahejlhfcafbddmgiahcphecmpfh";

    fn roots() -> Vec<PathBuf> {
        vec![PathBuf::from("/profile/Extensions")]
    }

    #[test]
    fn an_id_is_32_letters_from_a_to_p() {
        assert!(is_extension_id(ID));
        assert!(!is_extension_id("nngceckbapebfimnlniiiahkandclblq"));
        assert!(!is_extension_id("short"));
        assert!(!is_extension_id(&ID.to_uppercase()));
        assert!(!is_extension_id(&format!("{ID}a")));
    }

    #[test]
    fn a_store_extension_is_read_from_its_preferences() {
        let settings = json!({
            ID: {
                "state": 1,
                "location": 1,
                "path": format!("{ID}/2026.11.0_0"),
                "incognito": true,
                "manifest": {
                    "name": "__MSG_extName__",
                    "version": "2026.11.0",
                    "description": "__MSG_extDescription__",
                    "default_locale": "en",
                    "permissions": ["storage", "tabs", "contextMenus", "https://*.example.org/*"],
                    "host_permissions": ["https://vault.example.org/*"],
                    "action": { "default_popup": "popup/index.html", "default_icon": { "16": "i16.png", "48": "i48.png" } },
                    "icons": { "128": "icon128.png" }
                }
            },
            OTHER: {
                "state": 0,
                "disable_reasons": 1,
                "location": 4,
                "path": "/home/me/dev/ext",
                "manifest": { "name": "Beta", "version": "1.0", "permissions": ["<all_urls>"] }
            }
        });
        let directory = PathBuf::from(format!("/profile/Extensions/{ID}/2026.11.0_0"));
        let mut disk = Fake::default();
        disk.0.insert(directory.join("manifest.json"), "{}".into());
        disk.0.insert(directory.join("i48.png"), String::new());
        disk.0.insert(
            directory.join("_locales/en/messages.json"),
            r#"{"extName":{"message":"Vault"},"EXTDESCRIPTION":{"message":"Keeps your logins"}}"#
                .into(),
        );
        let records = from_settings(&settings, &[ID.to_owned()], &roots(), &disk);
        assert_eq!(records.len(), 2);
        // Sorted by name: Beta before Vault.
        assert_eq!(records[0].name, "Beta");
        assert!(!records[0].enabled);
        assert!(records[0].unpacked);
        assert!(records[0].all_sites);
        assert!(!records[0].pinned);
        let vault = &records[1];
        assert_eq!(vault.id, ID);
        assert_eq!(vault.name, "Vault");
        assert_eq!(vault.description, "Keeps your logins");
        assert_eq!(vault.version, "2026.11.0");
        assert!(vault.enabled && vault.pinned && vault.incognito && !vault.unpacked);
        assert_eq!(vault.pin_position, 0);
        assert_eq!(vault.popup.as_deref(), Some("popup/index.html"));
        assert!(vault.has_action);
        assert_eq!(vault.icon, Some(directory.join("i48.png")));
        assert_eq!(vault.directory, Some(directory));
        assert!(!vault.all_sites);
        assert_eq!(vault.sites, ["*.example.org", "vault.example.org"]);
        assert!(
            vault
                .permissions
                .iter()
                .any(|text| text.contains("pages you have open"))
        );
    }

    #[test]
    fn components_and_odd_keys_are_left_out() {
        let settings = json!({
            ID: { "location": 5, "manifest": { "name": "PDF" } },
            "not an id": { "manifest": { "name": "Odd" } },
            OTHER: { "location": 1 }
        });
        assert!(from_settings(&settings, &[], &roots(), &Fake::default()).is_empty());
        assert!(from_settings(&json!([]), &[], &roots(), &Fake::default()).is_empty());
    }

    #[test]
    fn a_name_in_a_language_the_extension_lacks_falls_back_to_its_id() {
        let settings = json!({
            ID: { "state": 1, "location": 1, "manifest": { "name": "__MSG_gone__", "version": "1" } }
        });
        let records = from_settings(&settings, &[], &roots(), &Fake::default());
        assert_eq!(records[0].name, ID);
    }

    #[test]
    fn the_icon_is_the_smallest_of_32_pixels_or_more() {
        let sizes = json!({ "16": "a.png", "19": "b.png", "48": "c.png", "128": "d.png" });
        assert_eq!(choose_icon(&sizes).as_deref(), Some("c.png"));
        let small = json!({ "16": "a.png", "24": "b.png" });
        assert_eq!(choose_icon(&small).as_deref(), Some("b.png"));
        assert_eq!(choose_icon(&json!("one.png")).as_deref(), Some("one.png"));
        assert_eq!(choose_icon(&json!(3)), None);
    }

    #[test]
    fn an_icon_or_popup_cannot_leave_the_extensions_folder() {
        let settings = json!({
            ID: { "state": 1, "location": 1, "path": "x", "manifest": {
                "name": "N", "version": "1",
                "action": { "default_popup": "../../etc/passwd", "default_icon": "../../secret.png" } } }
        });
        let records = from_settings(&settings, &[], &roots(), &Fake::default());
        assert_eq!(records[0].popup, None);
        assert_eq!(records[0].icon, None);
    }

    #[test]
    fn sites_come_from_hosts_and_content_scripts() {
        let manifest = json!({
            "host_permissions": ["https://a.example/*"],
            "permissions": ["activeTab", "http://b.example/path/*"],
            "content_scripts": [{ "matches": ["https://c.example/*", "https://a.example/*"] }]
        });
        let (hosts, api) = split_permissions(&manifest);
        assert_eq!(api, ["activeTab"]);
        let (all, sites) = site_access(&hosts);
        assert!(!all);
        assert_eq!(sites, ["a.example", "b.example", "c.example"]);
        let (all, sites) = site_access(&["*://*/*".to_owned(), "https://a.example/*".to_owned()]);
        assert!(all && sites.is_empty());
    }
}
