//! The profile itself, synced with its settings so that every device of the account shows the same profile: its name,
//! its color, and the picture of the account it signed in with (`services::profile_picture`). They live in
//! `profiles.json` beside the other profiles, not in the profile's own file, so they travel as three setting records
//! of their own (`profile_name`, `profile_color`, `profile_picture`), end-to-end encrypted like the rest.
//!
//! A device that has no picture sends none, so it never takes the picture away from the others; a sign-out clears it
//! only on its own device.

use std::collections::BTreeMap;

use account::{
    Collection, PlainRecord,
    schema::{RecordIds, Schema, SettingRecord},
};
use browser_core::ProfileIdentity;
use serde_json::{Value, json};

/// How a profile looks: what syncs of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProfileLook {
    pub(crate) name: String,
    pub(crate) color: Option<u8>,
    pub(crate) picture: Option<String>,
}

impl ProfileLook {
    pub(crate) fn of(profile: &ProfileIdentity) -> Self {
        Self {
            name: profile.name.clone(),
            color: profile.color,
            picture: profile.picture.clone(),
        }
    }
}

pub(super) fn capture(look: &ProfileLook, ids: &RecordIds) -> Vec<PlainRecord> {
    let mut values = vec![
        ("profile_name", json!(look.name)),
        ("profile_color", json!(look.color)),
    ];
    if let Some(picture) = &look.picture {
        values.push(("profile_picture", json!(picture)));
    }
    values
        .into_iter()
        .filter(|(key, value)| valid(key, value))
        .filter_map(|(key, value)| {
            let record = SettingRecord {
                key: key.into(),
                value,
            };
            record
                .to_record(ids.keyed(Collection::Settings, key), 1)
                .ok()
        })
        .collect()
}

/// The look the incoming setting records give: each field takes the synced value unless it changed here while the
/// sync ran (it differs from `base`, the look the sync started from), as the other settings do.
pub(super) fn merge(
    current: &ProfileLook,
    base: &ProfileLook,
    incoming: &[PlainRecord],
) -> ProfileLook {
    let synced: BTreeMap<_, _> = incoming
        .iter()
        .filter_map(|record| SettingRecord::from_record(record).ok())
        .filter(|record| valid(&record.key, &record.value))
        .map(|record| (record.key, record.value))
        .collect();
    let mut look = current.clone();
    if current.name == base.name
        && let Some(name) = synced.get("profile_name").and_then(Value::as_str)
    {
        name.trim().clone_into(&mut look.name);
    }
    if current.color == base.color
        && let Some(color) = synced.get("profile_color")
    {
        look.color = color.as_u64().and_then(|color| u8::try_from(color).ok());
    }
    if current.picture == base.picture
        && let Some(picture) = synced.get("profile_picture").and_then(Value::as_str)
    {
        look.picture = Some(picture.to_owned());
    }
    look
}

fn valid(key: &str, value: &Value) -> bool {
    match key {
        "profile_name" => value.as_str().is_some_and(|name| {
            let name = name.trim();
            !name.is_empty() && name.chars().count() <= 64 && !name.chars().any(char::is_control)
        }),
        "profile_color" => value.is_null() || value.as_u64().is_some_and(|color| color < 256),
        "profile_picture" => value.as_str().is_some_and(browser_core::is_picture),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::account::tests::sample_account;

    fn look(name: &str, color: Option<u8>, picture: Option<&str>) -> ProfileLook {
        ProfileLook {
            name: name.into(),
            color,
            picture: picture.map(str::to_owned),
        }
    }

    #[test]
    fn the_look_goes_out_as_three_settings_and_comes_back() {
        let ids = sample_account().record_ids();
        let mac = look("Robin", Some(3), Some("iVBORw0KGgo="));
        let records = capture(&mac, &ids);
        assert_eq!(records.len(), 3);
        let keys: Vec<_> = records
            .iter()
            .map(|record| SettingRecord::from_record(record).unwrap().key)
            .collect();
        assert_eq!(keys, ["profile_name", "profile_color", "profile_picture"]);
        for key in &keys {
            assert!(account::schema::is_synced_setting(key), "{key}");
        }
        // A new device: its default look takes the account's.
        let phone = look("Personal", None, None);
        assert_eq!(merge(&phone, &phone, &records), mac);
    }

    #[test]
    fn a_device_without_a_picture_sends_none_and_local_edits_win() {
        let ids = sample_account().record_ids();
        let records = capture(&look("Robin", None, None), &ids);
        assert_eq!(records.len(), 2);
        let pictured = look("Work", Some(1), Some("AAAA"));
        // No picture came, so the picture here stays; name and color follow the account.
        assert_eq!(
            merge(&pictured, &pictured, &records),
            look("Robin", None, Some("AAAA"))
        );
        // Renamed here while the sync ran: the new name stays.
        let base = look("Work", Some(1), Some("AAAA"));
        let renamed = look("Home", Some(1), Some("AAAA"));
        assert_eq!(merge(&renamed, &base, &records).name, "Home");
    }

    #[test]
    fn bad_values_are_neither_sent_nor_taken() {
        let ids = sample_account().record_ids();
        assert!(capture(&look("   ", Some(2), Some("<svg>")), &ids).len() == 1);
        let bad = |key: &str, value: Value| {
            SettingRecord {
                key: key.into(),
                value,
            }
            .to_record(ids.keyed(Collection::Settings, key), 1)
            .unwrap()
        };
        let current = look("Robin", Some(2), Some("AAAA"));
        let incoming = [
            bad("profile_name", json!("x".repeat(65))),
            bad("profile_name", json!("a\u{7}b")),
            bad("profile_color", json!(900)),
            bad("profile_picture", json!(null)),
            bad("profile_picture", json!("not a picture!")),
        ];
        assert_eq!(merge(&current, &current, &incoming), current);
    }
}
