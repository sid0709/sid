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

#[test]
fn site_access_held_for_a_click_and_the_sites_let_in_are_read() {
    let entry = json!({
        "withholding_permissions": true,
        "runtime_granted_permissions": {
            "explicit_host": ["https://mail.example.org/*"],
            "scriptable_host": ["https://*.docs.example/*"]
        }
    });
    assert_eq!(
        granted_sites(&entry),
        ["*.docs.example", "mail.example.org"]
    );
    let everywhere = json!({ "runtime_granted_permissions": { "explicit_host": ["<all_urls>"] } });
    assert_eq!(granted_sites(&everywhere), ["*"]);
    assert!(granted_sites(&json!({})).is_empty());
}

#[test]
fn the_side_panel_page_is_read_from_the_manifest() {
    let settings = json!({
        ID: {
            "state": 1,
            "location": 1,
            "path": format!("{ID}/2.2.0_0"),
            "open_side_panel_on_icon_click": true,
            "manifest": {
                "name": "Acorn",
                "version": "2.2.0",
                "permissions": ["sidePanel", "activeTab"],
                "action": {},
                "side_panel": { "default_path": "sidepanel.html" }
            }
        },
        OTHER: {
            "state": 1,
            "location": 1,
            "path": format!("{OTHER}/1.0_0"),
            "manifest": {
                "name": "Escape",
                "version": "1.0",
                "side_panel": { "default_path": "../outside.html" }
            }
        }
    });
    let records = from_settings(&settings, &[], &roots(), &Fake::default());
    let acorn = records.iter().find(|record| record.id == ID).unwrap();
    assert_eq!(acorn.side_panel.as_deref(), Some("sidepanel.html"));
    assert!(acorn.panel_on_click, "its button opens the panel");
    assert!(acorn.has_action && acorn.popup.is_none());
    let escape = records.iter().find(|record| record.id == OTHER).unwrap();
    assert_eq!(
        escape.side_panel, None,
        "a path that leaves the folder is not kept"
    );
    assert!(!escape.panel_on_click);
}

#[test]
fn an_extension_with_reasons_listed_is_off() {
    let entry = |reasons| {
        json!({
            "location": 1,
            "disable_reasons": reasons,
            "manifest": { "name": "Vault", "version": "2.1", "version_name": "2.1 beta" }
        })
    };
    let read = |reasons| {
        let settings = json!({ ID: entry(reasons) });
        from_settings(&settings, &[], &roots(), &Fake::default()).remove(0)
    };
    // As Chromium writes them now, and as a bit mask, as it did before.
    assert!(!read(json!([1])).enabled);
    assert!(!read(json!(1)).enabled);
    let on = read(json!([]));
    assert!(on.enabled);
    // What is shown, and what the Web Store is asked for.
    assert_eq!(on.version, "2.1 beta");
    assert_eq!(on.install_version, "2.1");
}
