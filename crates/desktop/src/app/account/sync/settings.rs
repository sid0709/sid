//! The only profile settings whose values are eligible for sync. The same list is used to
//! extract records, validate incoming keys, and apply individually uncontested changes.

use std::collections::BTreeMap;

use account::{
    Collection, PlainRecord,
    schema::{RecordIds, Schema, SettingRecord},
};
use browser_core::Profile;
use serde_json::Value;

macro_rules! choices {
    ($handle:ident) => {
        $handle! {
            "theme" => theme,
            "accent" => accent,
            "bookmark_bar" => bookmark_bar,
            "horizontal_tabs" => horizontal_tabs,
            "show_full_urls" => show_full_urls,
            "hide_tabs" => hide_tabs,
            "collapse_tabs" => collapse_tabs,
            "auto_expand_tabs" => auto_expand_tabs,
            "show_home_button" => show_home_button,
            "show_download_button" => show_download_button,
            "agent_panel_left" => agent_panel_left,
            "start_color" => start_color,
            "start_clock" => start_clock,
            "start_greeting" => start_greeting,
            "start_shortcuts" => start_shortcuts,
            "two_shortcut_rows" => preferences.two_shortcut_rows,
            "start_motion" => preferences.start_motion,
            "toolbar_buttons" => preferences.toolbar,
            "search_engine" => search_engine,
            "private_search_engine" => preferences.private_search_engine,
            "search_suggestions" => preferences.search_suggestions,
            "restore_session" => restore_session,
            "home_url" => preferences.home_url,
            "translation_language" => preferences.web.translation_target,
        }
    };
}

pub(super) fn capture(profile: &Profile, ids: &RecordIds) -> Vec<PlainRecord> {
    let mut records = Vec::new();
    macro_rules! capture {
        ($($key:literal => $($field:ident).+,)*) => {$(
            if let Ok(value) = serde_json::to_value(&profile.$($field).+)
                && valid($key, &value)
            {
                let record = SettingRecord { key: $key.into(), value };
                if let Ok(record) = record.to_record(ids.keyed(Collection::Settings, $key), 1) {
                    records.push(record);
                }
            }
        )*}
    }
    choices!(capture);
    records
}

pub(super) fn apply(profile: &mut Profile, base: &Profile, incoming: &[PlainRecord]) {
    let settings: BTreeMap<_, _> = incoming
        .iter()
        .filter_map(|record| SettingRecord::from_record(record).ok())
        .filter(|record| valid(&record.key, &record.value))
        .map(|record| (record.key, record.value))
        .collect();
    macro_rules! apply {
        ($($key:literal => $($field:ident).+,)*) => {$(
            if profile.$($field).+ == base.$($field).+
                && let Some(value) = settings.get($key)
                && let Ok(value) = serde_json::from_value(value.clone())
            {
                profile.$($field).+ = value;
            }
        )*}
    }
    choices!(apply);
}

fn valid(key: &str, value: &Value) -> bool {
    if !account::schema::is_synced_setting(key) {
        return false;
    }
    match key {
        "home_url" => value
            .as_str()
            .is_some_and(|address| address.is_empty() || super::web_url(address)),
        "start_color" => value.as_u64().is_some_and(|color| color < 256),
        "accent" => value.is_null() || value.as_u64().is_some_and(|color| color <= 0xffffff),
        "translation_language" => value
            .as_str()
            .is_some_and(|language| browser_core::translation_language(language).is_some()),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use account::{Account, AccountConfig, KdfParams, SessionState};

    fn ids() -> RecordIds {
        let config = AccountConfig::new("https://sync.example", "Sid", "macos");
        Account::resume(
            config,
            SessionState {
                server: "https://sync.example".into(),
                email: String::new(),
                account_id: String::new(),
                device_id: String::new(),
                device_name: String::new(),
                platform: String::new(),
                kdf: KdfParams::standard(),
                account_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
                device_secret: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
                access_token: String::new(),
                access_expires_at: 0,
                refresh_token: String::new(),
                refresh_expires_at: 0,
                keys_bound_to_account: false,
            },
        )
        .unwrap()
        .record_ids()
    }

    #[test]
    fn chosen_fields_round_trip_without_carrying_account_paths_or_new_fields() {
        let mut profile = Profile::default();
        profile.preferences.account.server = "https://private.example".into();
        profile.preferences.downloads.directory = Some("/private/path".into());
        profile.preferences.ai_off = true;
        profile.show_home_button = !profile.show_home_button;
        let tabs = capture(&profile, &ids());
        let encoded = serde_json::to_string(&tabs).unwrap();
        for secret in [
            "private.example",
            "/private/path",
            "ai_off",
            "account",
            "proxy",
        ] {
            assert!(!encoded.contains(secret));
        }
        let base = Profile::default();
        let mut target = base.clone();
        apply(&mut target, &base, &tabs);
        assert_eq!(target.show_home_button, profile.show_home_button);
        assert!(target.preferences.account.server.is_empty());
        assert!(!target.preferences.ai_off);
    }
}
