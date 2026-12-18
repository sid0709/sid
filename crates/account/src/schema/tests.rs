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

#[test]
fn an_extension_carries_its_version_and_older_records_still_read() {
    let extension = ExtensionRecord {
        id: "cjpalhdlnbpafiamejdnhcphjbkeiagm".into(),
        name: "uBlock Origin".into(),
        enabled: true,
        version: "1.58.0".into(),
    };
    let record = extension.to_record(ids().random(), 1).unwrap();
    assert_eq!(record.data["version"], "1.58.0");
    assert_eq!(ExtensionRecord::from_record(&record).unwrap(), extension);
    let mut older = record.clone();
    older.data = json!({ "id": extension.id, "name": "", "enabled": true });
    assert_eq!(ExtensionRecord::from_record(&older).unwrap().version, "");
}

#[test]
fn an_extension_setting_and_an_extension_never_read_as_each_other() {
    let setting = ExtensionSettingRecord {
        extension: "bhghoamapcdpbohphigoooaddinpkbai".into(),
        key: "UserSettings".into(),
        value: json!({ "storageLocation": "sync" }),
    };
    let record = setting.to_record(ids().random(), 1).unwrap();
    assert_eq!(
        ExtensionSettingRecord::from_record(&record).unwrap(),
        setting
    );
    // What an older Sid does with the extensions collection: no extension to install here.
    assert!(ExtensionRecord::from_record(&record).is_err());
    let extension = ExtensionRecord {
        id: "cjpalhdlnbpafiamejdnhcphjbkeiagm".into(),
        name: "uBlock Origin".into(),
        enabled: true,
        version: String::new(),
    };
    let record = extension.to_record(ids().random(), 1).unwrap();
    assert!(ExtensionSettingRecord::from_record(&record).is_err());
    let key = setting.natural_key().unwrap();
    assert_eq!(
        key,
        "storage.sync/bhghoamapcdpbohphigoooaddinpkbai/UserSettings"
    );
    assert!(!is_extension_id(&key));
    assert_ne!(
        ids().keyed(Collection::Extensions, &key),
        ids().keyed(Collection::Extensions, &extension.id)
    );
}
