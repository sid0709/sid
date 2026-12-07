//! The settings an archive carries, and how they come back: merged into the settings of the
//! profile they land in, or in their place.
//!
//! The settings are the profile's own file with the library and what the profile records as it
//! is used left out. A field the profile gains is therefore carried without being listed here,
//! and an archive made before a field existed leaves it at its serde default.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::ProfileTransfer;
use crate::{Profile, SiteSearch, valid_time_zone, valid_user_agent, web_address};

/// Profile fields that are not settings: the library, which an archive carries on its own, and
/// what the profile records as it is used.
const NOT_SETTINGS: [&str; 7] = [
    "bookmarks",
    "history",
    "reading_list",
    "shortcuts",
    "diary",
    "saved_groups",
    "recently_closed",
];

/// What an import does with the data in the profile it lands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportMode {
    /// Adds what the profile lacks, and keeps every setting the profile has changed.
    Merge,
    /// Takes the archive's library and settings in place of the profile's.
    Replace,
}

impl ImportMode {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "merge" => Some(Self::Merge),
            "replace" => Some(Self::Replace),
            _ => None,
        }
    }
}

/// What a profile holds of each kind of library data, and how much an archive has of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransferCounts {
    pub bookmarks: usize,
    pub history: usize,
    pub reading_list: usize,
    pub shortcuts: usize,
}

/// The settings of a profile as an archive carries them.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProfileSettings(Map<String, Value>);

impl ProfileSettings {
    pub fn capture(profile: &Profile) -> Self {
        let mut fields = to_fields(profile).unwrap_or_default();
        fields.retain(|name, _| !NOT_SETTINGS.contains(&name.as_str()));
        leave_out_seed(&mut fields);
        if let Some(Value::Object(preferences)) = fields.get_mut("preferences") {
            preferences.remove("account");
        }
        Self(fields)
    }

    /// `profile` with the archive's settings in place of its own. A setting the archive lacks,
    /// because an older Sid made it, takes its default.
    pub fn replaced(&self, profile: &Profile) -> Result<Profile, String> {
        let mut fields = to_fields(profile)?;
        fields.retain(|name, _| NOT_SETTINGS.contains(&name.as_str()));
        for (name, value) in &self.0 {
            if !NOT_SETTINGS.contains(&name.as_str()) {
                fields.insert(name.clone(), value.clone());
            }
        }
        rebuild(fields, profile)
    }

    /// `profile` with what the archive sets added where the profile has not chosen itself: a
    /// setting the profile still has at its default takes the archive's value, a site the
    /// profile has no rule for takes the archive's rule, and every other setting stays.
    pub fn merged(&self, profile: &Profile) -> Result<Profile, String> {
        let mut fields = to_fields(profile)?;
        let defaults = to_fields(&Profile::default())?;
        for (name, incoming) in &self.0 {
            if NOT_SETTINGS.contains(&name.as_str()) {
                continue;
            }
            match (fields.get_mut(name), defaults.get(name)) {
                (Some(local), Some(default)) => fill(local, default, incoming),
                // Not a setting this Sid knows by default: the profile has it, so it stays.
                (Some(_), None) => {}
                (None, _) => {
                    fields.insert(name.clone(), incoming.clone());
                }
            }
        }
        rebuild(fields, profile)
    }
}

/// Puts `incoming` where `local` is still what a new profile has. Settings made of named parts
/// go part by part; a part a map has for one site (a zoom, a rule) is kept when the profile
/// has one for that site.
fn fill(local: &mut Value, default: &Value, incoming: &Value) {
    match (local, default, incoming) {
        (Value::Object(local), Value::Object(default), Value::Object(incoming)) => {
            for (name, value) in incoming {
                match (local.get_mut(name), default.get(name)) {
                    (Some(mine), Some(base)) => fill(mine, base, value),
                    (Some(_), None) => {}
                    (None, _) => {
                        local.insert(name.clone(), value.clone());
                    }
                }
            }
        }
        (local, default, incoming) => {
            if local == default {
                *local = incoming.clone();
            }
        }
    }
}

/// The seed of a profile's fingerprint protection is its own: it stays out of an archive, so that
/// two profiles (or two people) never get the same noise and cannot be told to be the same.
fn leave_out_seed(fields: &mut Map<String, Value>) {
    if let Some(Value::Object(web)) = fields
        .get_mut("preferences")
        .and_then(|preferences| preferences.get_mut("web"))
    {
        web.remove("fingerprint_seed");
    }
}

fn to_fields(profile: &Profile) -> Result<Map<String, Value>, String> {
    match serde_json::to_value(profile) {
        Ok(Value::Object(fields)) => Ok(fields),
        _ => Err("This profile's settings could not be read.".into()),
    }
}

/// The profile the fields make, with the history `current` has: it is kept beside the
/// settings, and is not among them.
fn rebuild(fields: Map<String, Value>, current: &Profile) -> Result<Profile, String> {
    let mut next: Profile = serde_json::from_value(Value::Object(fields))
        .map_err(|_| "The settings in this archive could not be read.".to_owned())?;
    next.history.clone_from(&current.history);
    sanitize(&mut next, current);
    Ok(next)
}

/// Puts back what `current` had for a setting whose value an archive could not have chosen
/// through the settings pages: it would not reach a header, an address bar or a search.
fn sanitize(next: &mut Profile, current: &Profile) {
    let web = &mut next.preferences.web;
    if !valid_user_agent(&web.user_agent) {
        web.user_agent
            .clone_from(&current.preferences.web.user_agent);
    }
    if !valid_time_zone(&web.time_zone) {
        web.time_zone.clone_from(&current.preferences.web.time_zone);
    }
    // The profile's own seed stays, whatever an archive made by another tool says: the level may
    // travel, the seed never does (a profile that has none makes its own when it needs one).
    web.fingerprint_seed
        .clone_from(&current.preferences.web.fingerprint_seed);
    let preferences = &mut next.preferences;
    // The address and collection consents belong to this device's account session.
    preferences.account.clone_from(&current.preferences.account);
    // A downloads folder of another computer means nothing on this one.
    if preferences
        .downloads
        .directory
        .as_ref()
        .is_some_and(|folder| !folder.is_dir())
    {
        preferences
            .downloads
            .directory
            .clone_from(&current.preferences.downloads.directory);
    }
    for (address, before) in [
        (&mut preferences.home_url, &current.preferences.home_url),
        (
            &mut preferences.new_tab_url,
            &current.preferences.new_tab_url,
        ),
    ] {
        if !address.is_empty() && web_address(address).is_none() {
            address.clone_from(before);
        }
    }
    preferences
        .startup_pages
        .retain(|address| web_address(address).is_some());
    let mut keywords = HashSet::new();
    preferences.site_searches = std::mem::take(&mut preferences.site_searches)
        .into_iter()
        .filter_map(|search| SiteSearch::new(&search.name, &search.keyword, &search.template))
        .filter(|search| keywords.insert(search.keyword.clone()))
        .collect();
}

impl ProfileTransfer {
    /// This transfer with the settings of `profile` and the keys the person gave the browser's
    /// commands, which belong to the app and not to a profile.
    pub fn with_settings(
        mut self,
        profile: &Profile,
        key_shortcuts: std::collections::BTreeMap<String, String>,
    ) -> Self {
        self.settings = Some(ProfileSettings::capture(profile));
        self.key_shortcuts = key_shortcuts;
        self
    }

    pub fn has_settings(&self) -> bool {
        self.settings.is_some()
    }

    /// The person's own keys for the browser's commands, as the archive has them. They are not
    /// checked here: setting a command's keys checks them.
    pub fn key_shortcuts(&self) -> &std::collections::BTreeMap<String, String> {
        &self.key_shortcuts
    }

    /// How much of each kind of library data this transfer holds. A bookmark is a page, in a
    /// folder or not.
    pub fn counts(&self) -> TransferCounts {
        fn pages(bookmarks: &[crate::Bookmark]) -> usize {
            bookmarks
                .iter()
                .map(|bookmark| match bookmark {
                    crate::Bookmark::Page(_) => 1,
                    crate::Bookmark::Folder {
                        pages: links,
                        folders,
                        ..
                    } => links.len() + pages(folders),
                })
                .sum()
        }
        TransferCounts {
            bookmarks: pages(&self.bookmarks),
            history: self.history.len(),
            reading_list: self.reading_list.len(),
            shortcuts: self.shortcuts.len(),
        }
    }

    /// Brings this transfer into `profile`. The profile changes only when all of it can: an
    /// archive whose settings do not fit leaves the profile as it was.
    pub fn import(&self, profile: &mut Profile, mode: ImportMode) -> Result<(), String> {
        let mut next = match (&self.settings, mode) {
            (Some(settings), ImportMode::Merge) => settings.merged(profile)?,
            (Some(settings), ImportMode::Replace) => settings.replaced(profile)?,
            (None, _) => profile.clone(),
        };
        if mode == ImportMode::Replace {
            next.bookmarks.clear();
            next.history.clear();
            next.reading_list.clear();
            next.shortcuts.clear();
        }
        // Merged into what is left, the archive's library is checked the way a sync's is.
        self.apply(&mut next);
        *profile = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{Bookmark, Link, SearchEngine, SitePermission, SiteRule, Theme, ToolbarButtons};

    /// A profile with choices in every part of its settings.
    fn chosen() -> Profile {
        let mut profile = Profile {
            theme: Theme::Dark,
            accent: Some(0x3366cc),
            search_engine: SearchEngine::Kagi,
            start_clock: false,
            start_color: 4,
            horizontal_tabs: true,
            muted_sites: vec!["https://loud.example".into()],
            bookmarks: vec![Bookmark::Page(Link::new("Kept", "https://kept.example/"))],
            history: vec![Link::new("Seen", "https://seen.example/")],
            ..Profile::default()
        };
        profile.preferences.web.zoom = 125;
        profile
            .preferences
            .web
            .site_zoom
            .insert("https://zoomed.example".into(), 150);
        profile.preferences.toolbar = ToolbarButtons {
            history: true,
            ..ToolbarButtons::default()
        };
        profile.preferences.downloads.prompt = true;
        profile.preferences.new_tab_search = true;
        profile.preferences.site_searches_initialized = true;
        profile.preferences.site_searches =
            vec![SiteSearch::new("Docs", "docs", "https://docs.example/find?q=%s").unwrap()];
        profile.site_preferences.javascript = false;
        profile
            .site_preferences
            .rules
            .entry("https://cam.example".into())
            .or_default()
            .permissions
            .insert(SitePermission::Camera, true);
        profile
    }

    fn page(title: &str, url: &str) -> Link {
        Link::new(title, url)
    }

    #[test]
    fn archive_transfer_never_changes_account_consent() {
        let mut source = Profile::default();
        source.preferences.account.server = "https://account.example".into();
        source.preferences.account.sync.insert("passwords".into());
        let mut target = Profile::default();
        target.preferences.account.server = "https://local.example".into();
        target.preferences.account.sync.insert("bookmarks".into());

        let archive = ProfileSettings::capture(&source);
        assert!(
            !serde_json::to_string(&archive)
                .unwrap()
                .contains("account.example")
        );
        let older = serde_json::json!({ "preferences": { "account": {
            "server": "https://archive.example", "sync": ["history"]
        }}});
        let archive: ProfileSettings = serde_json::from_value(older).unwrap();
        assert_eq!(
            archive.replaced(&target).unwrap().preferences.account,
            target.preferences.account
        );
        assert_eq!(
            archive.merged(&target).unwrap().preferences.account,
            target.preferences.account
        );
    }

    #[test]
    fn a_profile_comes_back_whole_from_its_archive() {
        let source = chosen();
        let keys = BTreeMap::from([("new-tab".to_owned(), "cmd-shift-y".to_owned())]);
        let archive = ProfileTransfer::capture(&source).with_settings(&source, keys.clone());
        // Through the bytes an archive is made of.
        let archive: ProfileTransfer =
            serde_json::from_slice(&serde_json::to_vec(&archive).unwrap()).unwrap();

        let mut target = Profile::default();
        archive.import(&mut target, ImportMode::Replace).unwrap();
        assert!(target.theme == Theme::Dark && target.accent == Some(0x3366cc));
        assert_eq!(target.search_engine, SearchEngine::Kagi);
        assert!(!target.start_clock && target.start_color == 4 && target.horizontal_tabs);
        assert_eq!(target.muted_sites, source.muted_sites);
        assert_eq!(target.preferences.web.zoom, 125);
        assert_eq!(
            target.preferences.web.site_zoom,
            source.preferences.web.site_zoom
        );
        assert!(target.preferences.toolbar.history && target.preferences.downloads.prompt);
        assert!(target.preferences.new_tab_search);
        assert_eq!(
            target.preferences.site_searches,
            source.preferences.site_searches
        );
        assert!(!target.site_preferences.javascript);
        assert_eq!(target.site_preferences.rules, source.site_preferences.rules);
        assert_eq!(target.bookmarks, source.bookmarks);
        assert_eq!(target.history, source.history);
        assert_eq!(archive.key_shortcuts(), &keys);
        assert_eq!(archive.counts().bookmarks, 1);
    }

    #[test]
    fn a_merge_keeps_what_the_profile_chose_and_fills_in_what_it_did_not() {
        let archive = ProfileTransfer::capture(&chosen()).with_settings(&chosen(), BTreeMap::new());
        let mut target = Profile {
            theme: Theme::Light,
            bookmarks: vec![Bookmark::Page(Link::new("Mine", "https://mine.example/"))],
            ..Profile::default()
        };
        target.preferences.web.zoom = 90;
        target.site_preferences.rules.insert(
            "https://cam.example".into(),
            SiteRule {
                javascript: Some(true),
                ..SiteRule::default()
            },
        );
        archive.import(&mut target, ImportMode::Merge).unwrap();
        // Chosen here, so kept.
        assert!(target.theme == Theme::Light);
        assert_eq!(target.preferences.web.zoom, 90);
        assert_eq!(
            target.site_preferences.rules["https://cam.example"].javascript,
            Some(true),
            "a site the profile has a rule for keeps it"
        );
        // Not chosen here, so the archive's.
        assert_eq!(target.search_engine, SearchEngine::Kagi);
        assert_eq!(
            target.preferences.web.site_zoom["https://zoomed.example"],
            150
        );
        assert!(target.preferences.toolbar.history && !target.site_preferences.javascript);
        assert_eq!(target.preferences.site_searches.len(), 1);
        // The library adds up.
        assert_eq!(target.bookmarks.len(), 2);
        assert_eq!(target.history.len(), 1);
    }

    #[test]
    fn a_replace_takes_the_library_too_and_a_merge_never_drops_any() {
        let archive = ProfileTransfer::capture(&Profile {
            bookmarks: vec![Bookmark::Page(page("Theirs", "https://theirs.example/"))],
            ..Profile::default()
        });
        let mut target = chosen();
        archive.import(&mut target, ImportMode::Merge).unwrap();
        assert_eq!(target.bookmarks.len(), 2);
        assert_eq!(target.history.len(), 1);
        archive.import(&mut target, ImportMode::Replace).unwrap();
        assert_eq!(
            target.bookmarks,
            vec![Bookmark::Page(page("Theirs", "https://theirs.example/"))]
        );
        assert!(target.history.is_empty());
        // An archive with no settings leaves the profile's settings alone, whatever the mode.
        assert!(!archive.has_settings());
        assert!(target.theme == Theme::Dark && target.preferences.web.zoom == 125);
    }

    #[test]
    fn an_older_archive_leaves_what_it_lacks_at_its_default() {
        // Made before the toolbar, the start clock and the web choices existed.
        let older: ProfileTransfer = serde_json::from_str(
            r#"{"bookmarks":[],"settings":{"theme":"light","preferences":{"home_url":"https://home.example/","web":{"zoom":110}},"future_field":{"x":1}}}"#,
        )
        .unwrap();
        let mut target = chosen();
        older.import(&mut target, ImportMode::Replace).unwrap();
        assert!(target.theme == Theme::Light);
        assert_eq!(target.preferences.home_url, "https://home.example/");
        assert_eq!(target.preferences.web.zoom, 110);
        let fresh = Profile::default();
        assert_eq!(target.start_clock, fresh.start_clock);
        assert_eq!(target.start_color, fresh.start_color);
        assert_eq!(target.preferences.toolbar, fresh.preferences.toolbar);
        assert!(target.preferences.toolbar.forward);
        assert_eq!(
            target.preferences.web.spellcheck,
            fresh.preferences.web.spellcheck
        );
        assert_eq!(target.search_engine, fresh.search_engine);
        assert_eq!(target.site_preferences, fresh.site_preferences);
        // A replace takes its library as well, which here has no history.
        assert!(target.history.is_empty());
        // A merge does not touch the history the settings do not hold.
        let mut merged = chosen();
        older.import(&mut merged, ImportMode::Merge).unwrap();
        assert_eq!(merged.history, chosen().history);
    }

    #[test]
    fn a_setting_that_would_not_pass_its_page_is_not_taken() {
        let archive: ProfileTransfer = serde_json::from_str(
            r#"{"settings":{"preferences":{
                "web":{"user_agent":"Mozilla\r\nCookie: x","time_zone":"Europe/Paris; rm"},
                "home_url":"javascript:alert(1)",
                "startup_pages":["https://ok.example/","file:///etc/passwd"],
                "site_searches":[
                    {"name":"Fine","keyword":"fine","template":"https://fine.example/?q=%s"},
                    {"name":"Same","keyword":"fine","template":"https://other.example/?q=%s"},
                    {"name":"Bad","keyword":"bad","template":"https://%s.example/"}
                ],
                "downloads":{"directory":"/definitely/not/a/folder/here"}
            }}}"#,
        )
        .unwrap();
        let mut target = Profile::default();
        target.preferences.home_url = "https://mine.example/".into();
        archive.import(&mut target, ImportMode::Replace).unwrap();
        let preferences = &target.preferences;
        assert!(preferences.web.user_agent.is_empty() && preferences.web.time_zone.is_empty());
        assert_eq!(preferences.home_url, "https://mine.example/");
        assert_eq!(preferences.startup_pages, ["https://ok.example/"]);
        assert_eq!(preferences.site_searches.len(), 1);
        assert_eq!(preferences.site_searches[0].keyword, "fine");
        assert_eq!(preferences.downloads.directory, None);
    }

    #[test]
    fn settings_that_do_not_fit_change_nothing() {
        let archive: ProfileTransfer =
            serde_json::from_str(r#"{"bookmarks":[],"settings":{"theme":42}}"#).unwrap();
        let mut target = chosen();
        let before = target.clone();
        assert!(archive.import(&mut target, ImportMode::Replace).is_err());
        assert!(target == before, "not even its library was replaced");
    }

    /// The paths of the scalar settings of a profile, as JSON pointers.
    fn scalar_settings(value: &Value, path: &str, found: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                for (name, field) in fields {
                    if path.is_empty() && NOT_SETTINGS.contains(&name.as_str()) {
                        continue;
                    }
                    scalar_settings(field, &format!("{path}/{name}"), found);
                }
            }
            Value::Bool(_) | Value::Number(_) | Value::String(_) => found.push(path.to_owned()),
            _ => {}
        }
    }

    /// An import goes in through the same commit as a change made in the settings pages, so a
    /// setting that commit leaves out would come back from an archive and be lost at the next
    /// save. Each scalar setting is changed in turn, and a window must commit it.
    #[test]
    fn every_scalar_setting_an_archive_carries_is_one_a_window_commits() {
        let base = Profile::default();
        let whole = serde_json::to_value(&base).unwrap();
        let mut paths = Vec::new();
        scalar_settings(&whole, "", &mut paths);
        assert!(paths.len() > 60, "the walk found {} settings", paths.len());
        let mut lost = Vec::new();
        for path in paths {
            let mut changed = whole.clone();
            let leaf = changed.pointer_mut(&path).unwrap();
            *leaf = match leaf {
                Value::Bool(on) => Value::Bool(!*on),
                Value::Number(number) => Value::from(number.as_u64().unwrap_or(0) + 1),
                _ => Value::from("changed"),
            };
            // A setting of a kind with fixed choices does not take just any value.
            let Ok(edited) = serde_json::from_value::<Profile>(changed) else {
                continue;
            };
            if edited == base {
                continue;
            }
            if !base.clone().apply_changes(&base, &edited) {
                lost.push(path);
            }
        }
        assert!(
            lost.is_empty(),
            "settings that profile/changes.rs does not commit: {lost:?}"
        );
    }

    #[test]
    fn an_archive_without_settings_stays_what_a_sync_writes() {
        // The archive of a sync has no settings key, so an older Sid reads it as it did.
        let sync = ProfileTransfer::capture(&chosen());
        let text = serde_json::to_string(&sync).unwrap();
        assert!(!text.contains("settings") && !text.contains("key_shortcuts"));
        assert!(!sync.has_settings());
    }

    #[test]
    fn the_fingerprint_seed_is_never_exported_and_never_replaces_the_profiles_own() {
        use crate::FingerprintLevel;

        let mut source = chosen();
        source.preferences.web.fingerprint = FingerprintLevel::Strong;
        source.preferences.web.fingerprint_seed = "0123456789abcdef".into();
        // Taken from the profile, the settings have the level and not the seed.
        let captured = serde_json::to_value(ProfileSettings::capture(&source)).unwrap();
        assert_eq!(captured["preferences"]["web"]["fingerprint"], "strong");
        assert!(
            captured["preferences"]["web"]
                .get("fingerprint_seed")
                .is_none()
        );
        assert_eq!(captured["preferences"]["web"]["zoom"], 125);

        // Nor does the seed reach the archive's bytes, whatever carries it.
        let archive = ProfileTransfer::capture(&source).with_settings(&source, BTreeMap::new());
        let text = serde_json::to_string(&archive).unwrap();
        assert!(!text.contains("fingerprint_seed"), "{text}");
        assert!(!text.contains("0123456789abcdef"), "{text}");
        assert!(text.contains(r#""fingerprint":"strong""#), "{text}");
        let archive: ProfileTransfer = serde_json::from_str(&text).unwrap();

        // A profile that has a seed of its own keeps it, whichever way the archive comes in.
        for mode in [ImportMode::Replace, ImportMode::Merge] {
            let mut target = Profile::default();
            target.preferences.web.fingerprint_seed = "fedcba9876543210".into();
            archive.import(&mut target, mode).unwrap();
            let web = &target.preferences.web;
            assert_eq!(web.fingerprint, FingerprintLevel::Strong, "{mode:?}");
            assert_eq!(web.fingerprint_seed, "fedcba9876543210", "{mode:?}");
        }
        // One that has none still has none: it makes its own when it needs one.
        let mut fresh = Profile::default();
        archive.import(&mut fresh, ImportMode::Replace).unwrap();
        assert!(fresh.preferences.web.fingerprint_seed.is_empty());

        // An archive made by another tool with a seed in it does not bring that seed in either.
        let foreign: ProfileTransfer = serde_json::from_str(
            r#"{"settings":{"preferences":{"web":{"fingerprint":"standard","fingerprint_seed":"aaaaaaaaaaaaaaaa"}}}}"#,
        )
        .unwrap();
        for mode in [ImportMode::Replace, ImportMode::Merge] {
            let mut own = Profile::default();
            foreign.import(&mut own, mode).unwrap();
            assert_eq!(own.preferences.web.fingerprint, FingerprintLevel::Standard);
            assert!(own.preferences.web.fingerprint_seed.is_empty(), "{mode:?}");
            own.preferences.web.fingerprint_seed = "fedcba9876543210".into();
            foreign.import(&mut own, mode).unwrap();
            assert_eq!(
                own.preferences.web.fingerprint_seed, "fedcba9876543210",
                "{mode:?}"
            );
        }
    }
}
