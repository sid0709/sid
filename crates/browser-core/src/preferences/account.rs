//! Nonsecret choices for the profile's account and encrypted sync.

use std::collections::{BTreeMap, BTreeSet};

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
    /// Chrome Web Store extensions this profile should have and does not have yet, by id: those
    /// brought from Chrome. They sync as the profile's extensions and leave the list once
    /// installed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pending_extensions: BTreeMap<String, PendingExtension>,
    /// Synced extensions this device already asked its engine to install. Each is asked for once,
    /// so that one the person removes here does not come back by itself.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub offered_extensions: BTreeSet<String>,
    /// Extensions whose `chrome.storage` was brought from Chrome on this computer into their copy
    /// here. The first bringing puts in all of Chrome's items; later ones (each "Sync now") add
    /// only the keys the extension here does not have, so that what it changed here stays.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub brought_extension_data: BTreeSet<String>,
}

/// An extension waiting to be installed, as it was where it came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PendingExtension {
    pub name: String,
    /// The version installed there, which the install asks for (empty when unknown).
    pub version: String,
}

/// Account servers that moved, by their old address and their new one: a profile that saved the
/// old address follows the move (Sid's hosted server left browser.acornapply.com for helpmesid.com
/// on 2026-12-15).
const MOVED_SERVERS: &[(&str, &str)] =
    &[("https://browser.acornapply.com", "https://helpmesid.com")];

impl AccountPreferences {
    /// Points a saved account server that moved at its new address.
    pub fn follow_moved_server(&mut self) {
        let saved = self.server.trim().trim_end_matches('/');
        if let Some((_, to)) = MOVED_SERVERS
            .iter()
            .find(|(from, _)| saved.eq_ignore_ascii_case(from))
        {
            self.server = (*to).to_string();
        }
    }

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
    fn a_saved_server_that_moved_follows_the_move() {
        for old in [
            "https://browser.acornapply.com",
            "https://browser.acornapply.com/",
            " HTTPS://Browser.AcornApply.com ",
        ] {
            let mut choices = AccountPreferences {
                server: old.into(),
                ..Default::default()
            };
            choices.follow_moved_server();
            assert_eq!(choices.server, "https://helpmesid.com");
        }
        for other in [
            "",
            "https://own.example.org",
            "https://browser.acornapply.com.example",
        ] {
            let mut choices = AccountPreferences {
                server: other.into(),
                ..Default::default()
            };
            choices.follow_moved_server();
            assert_eq!(choices.server, other);
        }
    }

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
        assert_eq!(
            written,
            r#"{"server":"","alias_server":"","sync_everything":false,"sync":[]}"#
        );
    }
}
