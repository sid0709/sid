//! Setting records and the allow-list of synced settings.

use super::*;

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
    // The profile itself, as every device of the account shows it: its name, its color, and the picture of the
    // account it signed in with (a small PNG in base64).
    "profile_name",
    "profile_color",
    "profile_picture",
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
