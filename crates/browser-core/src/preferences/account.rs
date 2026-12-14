//! Nonsecret choices for the profile's account and encrypted sync.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountPreferences {
    /// An empty address uses the build's default, if the build has one.
    pub server: String,
    /// An empty address uses the build's alias endpoint if configured.
    pub alias_server: String,
    /// Chrome's "Sync everything": every collection syncs, those a later Sid adds too. "Yes, I'm
    /// in" after a sign-in turns it on; "Customize sync" turns it off and leaves the choice to
    /// `sync`.
    pub sync_everything: bool,
    /// The collections that sync while `sync_everything` is off. Nothing syncs until the profile
    /// signs in.
    pub sync: BTreeSet<String>,
    /// Chrome on this computer is brought along once the first sync after "Yes, I'm in" is done,
    /// so that what other devices already synced is not brought twice.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bring_chrome: bool,
    /// Chrome Web Store extensions this profile should have and does not have yet: brought from
    /// Chrome or synced from another device. They sync as the profile's extensions and leave the
    /// list once installed.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub pending_extensions: BTreeSet<String>,
}

impl AccountPreferences {
    /// Whether the collection with this name syncs.
    pub fn syncs(&self, collection: &str) -> bool {
        self.sync_everything || self.sync.contains(collection)
    }

    /// Whether any collection syncs.
    pub fn syncs_anything(&self) -> bool {
        self.sync_everything || !self.sync.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::AccountPreferences;

    #[test]
    fn sync_everything_covers_collections_the_list_does_not_name() {
        let mut choices = AccountPreferences::default();
        assert!(!choices.syncs_anything() && !choices.syncs("bookmarks"));
        choices.sync.insert("bookmarks".into());
        assert!(choices.syncs_anything() && choices.syncs("bookmarks"));
        assert!(!choices.syncs("history"));
        choices.sync_everything = true;
        assert!(choices.syncs("history") && choices.syncs("a-collection-from-later"));
        // Profiles saved before the choice existed keep their own list.
        let older: AccountPreferences = serde_json::from_str(r#"{"sync":["tabs"]}"#).unwrap();
        assert!(!older.sync_everything && older.syncs("tabs") && !older.syncs("history"));
        assert!(!older.bring_chrome && older.pending_extensions.is_empty());
        // Nothing new is written while it is unused, so an older Sid reads the same file.
        let written = serde_json::to_string(&AccountPreferences::default()).unwrap();
        assert!(!written.contains("bring_chrome") && !written.contains("pending_extensions"));
    }
}
