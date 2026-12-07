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

// ---- bookmarks ---------------------------------------------------------------------------------------------

/// A bookmark or a folder. The tree of `browser-core` (`Bookmark::Page`, `Bookmark::Folder`) becomes a flat list
/// with `parent` and `position`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookmarkRecord {
    pub kind: BookmarkKind,
    pub title: String,
    /// The address of a page; absent for a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The record id of the folder it is in; absent at the top level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Order among its siblings. Fractions let a move put an item between two others without rewriting them.
    #[serde(default)]
    pub position: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visited_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookmarkKind {
    Page,
    Folder,
}

impl Schema for BookmarkRecord {
    const COLLECTION: Collection = Collection::Bookmarks;
}

impl BookmarkRecord {
    /// What makes two bookmarks the same item when a device first joins: the address in the same folder, or a
    /// folder's name in the same place. The store uses it to drop duplicates instead of syncing them twice.
    pub fn first_merge_key(&self) -> String {
        let place = self.parent.as_deref().unwrap_or("");
        match (&self.kind, &self.url) {
            (BookmarkKind::Page, Some(url)) => {
                format!("page\u{1f}{}\u{1f}{place}", url.to_lowercase())
            }
            _ => format!("folder\u{1f}{}\u{1f}{place}", self.title.to_lowercase()),
        }
    }
}

// ---- history -----------------------------------------------------------------------------------------------

/// One visited page; one record a page (the id is keyed by the address).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub url: String,
    pub title: String,
    /// The latest visit, Unix milliseconds.
    pub last_visit: u64,
    #[serde(default = "one")]
    pub visits: u32,
}

fn one() -> u32 {
    1
}

impl Schema for HistoryRecord {
    const COLLECTION: Collection = Collection::History;

    fn natural_key(&self) -> Option<String> {
        Some(self.url.clone())
    }
}

impl HistoryRecord {
    /// Both devices' view of a page as one: the latest visit, the larger count and the newer title. A store that
    /// meets a remote version of a page it also visited writes this instead of letting one side win.
    pub fn merged(&self, other: &Self) -> Self {
        let (newer, older) = if other.last_visit > self.last_visit {
            (other, self)
        } else {
            (self, other)
        };
        Self {
            url: newer.url.clone(),
            title: if newer.title.is_empty() {
                older.title.clone()
            } else {
                newer.title.clone()
            },
            last_visit: newer.last_visit,
            visits: self.visits.max(other.visits),
        }
    }
}

// ---- passwords ---------------------------------------------------------------------------------------------

/// A saved sign-in (`Login` of the private data store). Debug never prints the secrets; the memory is wiped on
/// drop.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct PasswordRecord {
    pub origin: String,
    pub username: String,
    pub password: String,
    /// The verification-code setup key or `otpauth://` address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp: Option<String>,
}

impl fmt::Debug for PasswordRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordRecord")
            .field("origin", &self.origin)
            .field("username", &"[redacted]")
            .field("password", &"[redacted]")
            .field("totp", &self.totp.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

impl Schema for PasswordRecord {
    const COLLECTION: Collection = Collection::Passwords;

    fn natural_key(&self) -> Option<String> {
        Some(format!(
            "{}\u{0}{}",
            self.origin.to_lowercase(),
            self.username
        ))
    }
}

// ---- autofill ----------------------------------------------------------------------------------------------

/// A saved address (`Address` of the private data store). Cards are never synced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressRecord {
    pub name: String,
    #[serde(default)]
    pub organization: String,
    pub street: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub postal: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub tel: String,
    #[serde(default)]
    pub email: String,
}

impl Schema for AddressRecord {
    const COLLECTION: Collection = Collection::Autofill;
}

impl AddressRecord {
    /// What makes two addresses the same when a device first joins.
    pub fn first_merge_key(&self) -> String {
        format!(
            "{}\u{1f}{}\u{1f}{}",
            self.name.to_lowercase(),
            self.street.to_lowercase(),
            self.postal.to_lowercase()
        )
    }
}

// ---- settings ----------------------------------------------------------------------------------------------

/// One setting. Each setting is its own record (the id is keyed by the name), so two devices changing different
/// settings never overwrite each other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettingRecord {
    pub key: String,
    pub value: Value,
}

impl Schema for SettingRecord {
    const COLLECTION: Collection = Collection::Settings;

    fn natural_key(&self) -> Option<String> {
        Some(self.key.clone())
    }
}

/// The settings that are the same on every device: looks and layout, start page, search and session choices.
/// Anything not listed stays on the device (paths, proxies, keys, agent credentials, site permissions).
pub const SYNCED_SETTINGS: &[&str] = &[
    "theme",
    "accent",
    "bookmark_bar",
    "horizontal_tabs",
    "show_full_urls",
    "hide_tabs",
    "collapse_tabs",
    "auto_expand_tabs",
    "show_home_button",
    "show_download_button",
    "agent_panel_left",
    "start_color",
    "start_clock",
    "start_greeting",
    "start_shortcuts",
    "two_shortcut_rows",
    "start_motion",
    "toolbar_buttons",
    "search_engine",
    "private_search_engine",
    "search_suggestions",
    "restore_session",
    "home_url",
    "ui_language",
    "translation_language",
];

/// Words that keep a setting off the wire whatever the list says: a guard for the day someone adds a key by
/// mistake.
const NEVER_SYNCED: &[&str] = &[
    "proxy",
    "password",
    "secret",
    "token",
    "key",
    "credential",
    "api",
    "path",
    "folder",
    "dir",
    "permission",
    "cookie",
];

/// Whether a setting may be synced.
pub fn is_synced_setting(key: &str) -> bool {
    SYNCED_SETTINGS.contains(&key)
        && !NEVER_SYNCED
            .iter()
            .any(|word| key.to_ascii_lowercase().contains(word))
}

// ---- tabs --------------------------------------------------------------------------------------------------

/// The open tabs of one device, replaced as a whole each time. The record id is the device's own id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabsRecord {
    pub device_name: String,
    #[serde(default)]
    pub platform: String,
    pub tabs: Vec<RemoteTab>,
    /// Counts of consecutive tabs for each window. Older clients read the same flat tab list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<RemoteTabWindow>,
    /// When the list was taken, Unix milliseconds.
    #[serde(default)]
    pub captured_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTabWindow {
    pub name: String,
    pub tab_count: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTab {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub pinned: bool,
    /// When the tab was last in front, Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// The most tabs a device shares.
pub const MAX_SHARED_TABS: usize = 100;

impl Schema for TabsRecord {
    const COLLECTION: Collection = Collection::Tabs;
}

impl TabsRecord {
    /// The record of a device's open pages: web pages only, at most [`MAX_SHARED_TABS`].
    pub fn of(device_name: &str, platform: &str, tabs: Vec<RemoteTab>, captured_at: u64) -> Self {
        Self {
            device_name: device_name.to_owned(),
            platform: platform.to_owned(),
            tabs: tabs
                .into_iter()
                .filter(|tab| is_web_url(&tab.url))
                .take(MAX_SHARED_TABS)
                .collect(),
            captured_at,
            windows: Vec::new(),
        }
    }
}

/// Another device and the pages it has open, for "Tabs from your other devices".
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteDevice {
    pub device_id: String,
    /// The name in the device list (what the person called the device), not what the device wrote about itself.
    pub name: String,
    pub platform: String,
    pub tabs: Vec<RemoteTab>,
    /// When the device took the list, Unix milliseconds.
    pub captured_at: u64,
}

/// The open tabs of the account's other devices: the `tabs` records of the store joined with the device list.
/// A record of a device that is no longer in the list, of this device itself, or that cannot be read is left out;
/// the newest list comes first.
pub fn remote_devices<'a>(
    tabs_records: impl IntoIterator<Item = &'a PlainRecord>,
    own_device_id: &str,
    devices: &[DeviceEntry],
) -> Vec<RemoteDevice> {
    let mut out: Vec<RemoteDevice> = tabs_records
        .into_iter()
        .filter(|record| !record.deleted && record.id != own_device_id)
        .filter_map(|record| {
            let device = devices.iter().find(|device| device.id == record.id)?;
            let tabs = TabsRecord::from_record(record).ok()?;
            Some(RemoteDevice {
                device_id: device.id.clone(),
                name: device.name.clone(),
                platform: device.platform.clone(),
                tabs: tabs.tabs,
                captured_at: tabs.captured_at,
            })
        })
        .collect();
    out.sort_by_key(|device| std::cmp::Reverse(device.captured_at));
    out
}

// ---- extensions --------------------------------------------------------------------------------------------

/// An installed extension, by its store id: which ones to install elsewhere, and whether they are on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionRecord {
    pub id: String,
    pub name: String,
    pub enabled: bool,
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids() -> RecordIds {
        RecordIds::new(AccountKey::from_bytes([3; 32]))
    }

    #[test]
    fn a_bookmark_round_trips_through_a_record() {
        let folder_id = ids().random();
        let bookmark = BookmarkRecord {
            kind: BookmarkKind::Page,
            title: "Rust".into(),
            url: Some("https://www.rust-lang.org/".into()),
            parent: Some(folder_id),
            position: 1.5,
            added_at: Some(10),
            visited_at: None,
        };
        let record = bookmark.to_record(ids().random(), 99).unwrap();
        assert_eq!(record.schema, 1);
        assert_eq!(record.data["kind"], "page");
        assert!(record.data.get("visited_at").is_none());
        assert_eq!(BookmarkRecord::from_record(&record).unwrap(), bookmark);
    }

    #[test]
    fn a_record_of_a_newer_schema_or_a_tombstone_is_not_read() {
        let bookmark = BookmarkRecord {
            kind: BookmarkKind::Folder,
            title: "Work".into(),
            url: None,
            parent: None,
            position: 0.0,
            added_at: None,
            visited_at: None,
        };
        let mut record = bookmark.to_record(ids().random(), 1).unwrap();
        record.schema = 2;
        assert!(BookmarkRecord::from_record(&record).is_err());
        let tombstone = PlainRecord::tombstone(ids().random(), 2, 1);
        assert!(BookmarkRecord::from_record(&tombstone).is_err());
        assert!(
            HistoryRecord::from_record(&PlainRecord::new(ids().random(), 1, 1, json!({"x": 1})))
                .is_err()
        );
    }

    #[test]
    fn items_with_a_natural_key_get_the_same_id_on_every_device() {
        let page = HistoryRecord {
            url: "https://example.com/a".into(),
            title: "A".into(),
            last_visit: 5,
            visits: 1,
        };
        let id = ids().keyed(HistoryRecord::COLLECTION, &page.natural_key().unwrap());
        let other_device = RecordIds::new(AccountKey::from_bytes([3; 32]));
        assert_eq!(
            id,
            other_device.keyed(Collection::History, "https://example.com/a")
        );
        let login = PasswordRecord {
            origin: "https://Mail.Example".into(),
            username: "kim".into(),
            password: "pw".into(),
            totp: None,
        };
        assert_eq!(login.natural_key().unwrap(), "https://mail.example\u{0}kim");
        assert!(
            BookmarkRecord::first_merge_key(&BookmarkRecord {
                kind: BookmarkKind::Page,
                title: String::new(),
                url: Some("HTTPS://A.example/".into()),
                parent: None,
                position: 0.0,
                added_at: None,
                visited_at: None,
            })
            .contains("https://a.example/")
        );
    }

    #[test]
    fn two_views_of_a_page_merge() {
        let here = HistoryRecord {
            url: "https://a.example/".into(),
            title: String::new(),
            last_visit: 100,
            visits: 3,
        };
        let there = HistoryRecord {
            url: "https://a.example/".into(),
            title: "A".into(),
            last_visit: 50,
            visits: 7,
        };
        let merged = here.merged(&there);
        assert_eq!(merged.last_visit, 100);
        assert_eq!(merged.visits, 7);
        assert_eq!(merged.title, "A");
        assert_eq!(merged, there.merged(&here));
    }

    #[test]
    fn secrets_do_not_print() {
        let login = PasswordRecord {
            origin: "https://a.example".into(),
            username: "kim".into(),
            password: "hunter2".into(),
            totp: Some("JBSWY3DPEHPK3PXP".into()),
        };
        let text = format!("{login:?}");
        assert!(!text.contains("hunter2") && !text.contains("kim") && !text.contains("JBSW"));
        assert!(text.contains("https://a.example"));
    }

    #[test]
    fn only_listed_settings_sync_and_never_ones_that_look_secret() {
        assert!(is_synced_setting("theme"));
        assert!(is_synced_setting("search_engine"));
        for key in [
            "proxy_password",
            "api_key",
            "download_folder",
            "agent_token",
            "cookie_exceptions",
            "unknown",
        ] {
            assert!(!is_synced_setting(key), "{key}");
        }
        for key in SYNCED_SETTINGS {
            assert!(
                is_synced_setting(key),
                "{key} is listed but blocked by the guard"
            );
        }
    }

    #[test]
    fn shared_tabs_are_web_pages_and_limited() {
        let tabs: Vec<RemoteTab> = (0..150)
            .map(|index| RemoteTab {
                title: format!("t{index}"),
                url: if index % 10 == 0 {
                    "sid://settings".into()
                } else {
                    format!("https://a.example/{index}")
                },
                pinned: false,
                last_used: None,
                group: None,
            })
            .collect();
        let record = TabsRecord::of("MacBook", "macos", tabs, 1);
        assert_eq!(record.tabs.len(), MAX_SHARED_TABS);
        assert!(record.tabs.iter().all(|tab| is_web_url(&tab.url)));
        assert!(!is_web_url("javascript:alert(1)"));
        assert!(!is_web_url("https://a.example/a b"));
        assert!(is_web_url("HTTP://a.example/"));
    }

    #[test]
    fn other_devices_tabs_are_joined_with_the_device_list() {
        let entry = |id: &str, name: &str| DeviceEntry {
            id: id.into(),
            name: name.into(),
            platform: "ios".into(),
            public_key: [0; 32],
            created_at: 0,
            last_seen_at: 0,
            current: false,
            verified: true,
        };
        let page = |url: &str| RemoteTab {
            title: "t".into(),
            url: url.into(),
            pinned: false,
            last_used: None,
            group: None,
        };
        let record = |id: &str, at: u64, tabs: Vec<RemoteTab>| {
            TabsRecord::of("what it calls itself", "ios", tabs, at)
                .to_record(id, at)
                .unwrap()
        };
        let own = record("own", 5, vec![page("https://own.example/")]);
        let phone = record("phone", 20, vec![page("https://phone.example/")]);
        let ipad = record("ipad", 30, vec![page("https://ipad.example/")]);
        let gone = record("gone", 40, vec![page("https://gone.example/")]);
        let deleted = PlainRecord::tombstone("deleted", 50, 1);
        let junk = PlainRecord::new("junk", 60, 1, json!({"not": "tabs"}));
        let devices = [
            entry("own", "This Mac"),
            entry("phone", "Kim's iPhone"),
            entry("ipad", "Kim's iPad"),
            entry("deleted", "Old"),
            entry("junk", "Broken"),
        ];
        let found = remote_devices(
            [&own, &phone, &ipad, &gone, &deleted, &junk],
            "own",
            &devices,
        );
        assert_eq!(
            found.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
            ["Kim's iPad", "Kim's iPhone"],
            "newest first; this device, removed, deleted and unreadable ones left out"
        );
        assert_eq!(found[1].tabs[0].url, "https://phone.example/");
    }

    #[test]
    fn extension_ids_have_the_chrome_shape() {
        assert!(is_extension_id("cjpalhdlnbpafiamejdnhcphjbkeiagm"));
        assert!(!is_extension_id("cjpalhdlnbpafiamejdnhcphjbkeiagz"));
        assert!(!is_extension_id("short"));
    }
}
