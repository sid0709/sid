use account::{Account, AccountConfig, KdfParams, SessionState, sync::SyncStore};
use serde_json::json;

use super::*;

const AUTHENTICATOR: &str = "bhghoamapcdpbohphigoooaddinpkbai";

fn ids() -> RecordIds {
    let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    let state = SessionState {
        server: "https://sync.example".into(),
        email: String::new(),
        account_id: String::new(),
        device_id: String::new(),
        device_name: String::new(),
        platform: String::new(),
        kdf: KdfParams::standard(),
        account_key: key.into(),
        device_secret: key.into(),
        access_token: String::new(),
        access_expires_at: 0,
        refresh_token: String::new(),
        refresh_expires_at: 0,
        keys_bound_to_account: false,
    };
    let config = AccountConfig::new("https://sync.example", "Sid", "macos");
    Account::resume(config, state).unwrap().record_ids()
}

fn items(value: serde_json::Value) -> Items {
    value.as_object().unwrap().clone()
}

/// A record of the item `key` as another device pushed it, applied to `store` as a pull does.
fn from_elsewhere(store: &mut Store, ids: &RecordIds, key: &str, value: serde_json::Value) {
    let id = ids.keyed(
        Collection::Extensions,
        &ExtensionSettingRecord::key_of(AUTHENTICATOR, key),
    );
    let record = ExtensionSettingRecord {
        extension: AUTHENTICATOR.into(),
        key: key.into(),
        value,
    }
    .to_record(id, 100)
    .unwrap();
    store.apply(Collection::Extensions, vec![record]).unwrap();
}

#[test]
fn a_new_install_takes_the_accounts_items_before_its_own_defaults() {
    let ids = ids();
    let mut store = Store::default();
    from_elsewhere(&mut store, &ids, "UserSettings", json!({"theme": "dark"}));
    from_elsewhere(&mut store, &ids, "account-1", json!({"secret": "S1"}));
    let areas = Areas::from([(
        AUTHENTICATOR.to_owned(),
        Some(items(
            json!({"UserSettings": {"theme": "light"}, "here-only": 1}),
        )),
    )]);

    let captured = capture(&areas, &ids, &store);
    let keys: Vec<_> = captured
        .iter()
        .map(|record| ExtensionSettingRecord::from_record(record).unwrap().key)
        .collect();
    assert_eq!(
        keys,
        ["here-only"],
        "the default does not replace the account's item"
    );

    let changes = changes(&areas, &ids, &store);
    let change = &changes[AUTHENTICATOR];
    assert_eq!(change.set["UserSettings"], json!({"theme": "dark"}));
    assert_eq!(change.set["account-1"], json!({"secret": "S1"}));
    assert!(change.remove.is_empty());
}

#[test]
fn an_extension_not_read_yet_keeps_only_what_this_device_captured() {
    let ids = ids();
    let mut store = Store::default();
    let here = Areas::from([(AUTHENTICATOR.to_owned(), Some(items(json!({"mine": 1}))))]);
    let captured = capture(&here, &ids, &store);
    store.observe(Collection::Extensions, captured, 10);
    from_elsewhere(&mut store, &ids, "theirs", json!(2));

    let not_read = Areas::from([(AUTHENTICATOR.to_owned(), None)]);
    let kept = capture(&not_read, &ids, &store);
    assert_eq!(kept.len(), 1);
    assert_eq!(
        ExtensionSettingRecord::from_record(&kept[0]).unwrap().key,
        "mine"
    );
    // Observed again as it was, nothing reads as removed.
    store.observe(Collection::Extensions, kept, 20);
    let mine = ids.keyed(
        Collection::Extensions,
        &ExtensionSettingRecord::key_of(AUTHENTICATOR, "mine"),
    );
    assert!(!store.removed(Collection::Extensions, &mine));
    assert!(changes(&not_read, &ids, &store).is_empty());
}

#[test]
fn an_item_removed_elsewhere_is_removed_here_and_one_removed_here_goes_out() {
    let ids = ids();
    let mut store = Store::default();
    let both = Areas::from([(
        AUTHENTICATOR.to_owned(),
        Some(items(json!({"a": 1, "b": 2}))),
    )]);
    let captured = capture(&both, &ids, &store);
    store.observe(Collection::Extensions, captured, 10);

    let b = ids.keyed(
        Collection::Extensions,
        &ExtensionSettingRecord::key_of(AUTHENTICATOR, "b"),
    );
    store
        .apply(
            Collection::Extensions,
            vec![PlainRecord::tombstone(&b, 50, 1)],
        )
        .unwrap();
    let change = &changes(&both, &ids, &store)[AUTHENTICATOR];
    assert_eq!(change.remove, ["b"]);
    assert!(change.set.is_empty());

    // The person removes "a" here: the next capture leaves it out and the store writes a tombstone.
    let only_b = Areas::from([(AUTHENTICATOR.to_owned(), Some(items(json!({"b": 2}))))]);
    store.observe(Collection::Extensions, capture(&only_b, &ids, &store), 60);
    let a = ids.keyed(
        Collection::Extensions,
        &ExtensionSettingRecord::key_of(AUTHENTICATOR, "a"),
    );
    assert!(store.removed(Collection::Extensions, &a));
}
