//! Settings in Korean. Every page drawn with Sid's screens in Korean has a Korean for each of
//! Sid's words (and none of the person's data is translated); the same pages in English say
//! what they said before.

use browser_core::{Bookmark, InternalUrl, Link, Profile, SecureDns};

use super::{PageSnapshot, navigation::GROUPS, page};
use crate::locale::testing::drawn_in;

pub(super) fn render(snap: &PageSnapshot, address: &str) -> String {
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let url = InternalUrl {
        host: "settings".into(),
        path: path.into(),
        query: query.into(),
        fragment: String::new(),
    };
    let request = engine_cef::InternalRequest {
        url: format!("sid://settings/{address}"),
        form: None,
        form_token: "token".into(),
        downloads: Vec::new(),
        extensions: vec![engine_cef::Extension {
            id: "abcdefghabcdefghabcdefghabcdefgh".into(),
            name: "Dark Reader".into(),
            version: "4.9.1".into(),
            description: "Dark mode for every website".into(),
            enabled: true,
            pinned: true,
            incognito: true,
            unpacked: true,
            has_action: true,
            all_sites: true,
            permissions: engine_cef::extension_permission_texts()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            ..Default::default()
        }],
    };
    page(&url, snap, &request).0
}

/// A profile that has something in every list, and the choices that show more rows.
#[allow(clippy::field_reassign_with_default)]
pub(super) fn busy() -> PageSnapshot {
    let mut profile = Profile::default();
    profile.history = vec![
        Link {
            title: "Example page".into(),
            url: "https://example.com/a".into(),
            visited_at: Some(1_700_000_000),
            clip: None,
        },
        Link {
            title: String::new(),
            url: "https://example.org/b".into(),
            visited_at: None,
            clip: None,
        },
    ];
    profile.bookmarks = vec![
        Bookmark::Page(Link::new("Settings", "https://docs.example.com/")),
        Bookmark::Folder {
            title: "Downloads".into(),
            pages: vec![Link::new("History", "https://board.example.com/")],
            folders: Vec::new(),
        },
    ];
    // A collection with a page, a text and a picture, a highlight with a note, and a web app, so
    // that the pages of those draw every word they have.
    {
        use browser_core::{collections, web_apps};
        collections::create(&mut profile.bookmarks, "Collections", "Reading").unwrap();
        for item in [
            collections::page_item(
                "A page",
                "https://example.com/a",
                "worth a look",
                1_700_000_000,
            ),
            collections::text_item(
                "Source",
                "https://example.com/s",
                "Some words",
                1_700_000_000,
            ),
            collections::image_item(
                "Pic",
                "https://example.com/p",
                "https://img.example/a.png",
                1_700_000_000,
            ),
        ] {
            collections::add(&mut profile.bookmarks, 0, item.unwrap());
        }
        collections::create(&mut profile.bookmarks, "Collections", "Research").unwrap();
        profile.annotations.add(
            "https://example.com/a",
            "A page",
            ("quoted words", "before ", " after"),
            browser_core::HighlightColor::Pink,
            "my note",
            1_700_000_000,
        );
        web_apps::add(&mut profile.web_apps, "Mail", "https://mail.example.com/");
    }
    profile.preferences.startup_pages = vec!["https://example.com/".into()];
    profile.preferences.open_startup_pages = true;
    profile.preferences.performance.pause_after_minutes = 30;
    profile.preferences.performance.network = browser_core::NetworkPreset::Custom;
    profile.preferences.performance.keep_active = ["example.com".to_owned()].into();
    profile.preferences.web.preload_pages = true;
    profile.preferences.home_url = "https://example.com/home".into();
    profile.show_home_button = true;
    let mut snap = super::super::snapshot(&profile, true, "Work", "/Users/me/.sid", false, true);
    snap.status = Some(("Saved.".into(), false));
    snap.tabs = vec![("Tab one".into(), "https://example.com/".into())];
    snap.tasks = vec![
        engine_cef::BrowserTask {
            id: 4,
            title: "Tab: Example".into(),
            cpu: 3.5,
            bytes: 150 * 1_048_576,
            can_end: true,
        },
        engine_cef::BrowserTask {
            id: 1,
            title: "Browser".into(),
            cpu: 0.5,
            bytes: 300 * 1_048_576,
            can_end: false,
        },
    ];
    snap.private_rows = vec![
        private(
            "1",
            crate::private_data::RecordKind::Login,
            "example.com",
            "me@example.com",
            Some("Reused on another site"),
            true,
        ),
        private(
            "2",
            crate::private_data::RecordKind::Card,
            "Visa",
            "•••• 4242",
            None,
            false,
        ),
        private(
            "3",
            crate::private_data::RecordKind::Address,
            "Home",
            "1 Main Street",
            None,
            false,
        ),
        private(
            "4",
            crate::private_data::RecordKind::Google,
            "me@example.com",
            "Gmail, Calendar",
            None,
            false,
        ),
        private(
            "5",
            crate::private_data::RecordKind::Mcp,
            "Files",
            "stdio",
            None,
            false,
        ),
    ];
    snap.private_rows[4].tools = vec!["read".into(), "write".into()];
    snap.control.available = true;
    snap.control.enabled = true;
    snap.control.failure = Some("Address in use".into());
    snap.control.programs = vec![(
        "Claude".into(),
        "/usr/bin/claude".into(),
        "2026-12-01".into(),
    )];
    snap.control.connected = vec!["Claude".into()];
    snap.update.checked = Some(1_700_000_000);
    snap.update.newer = Some(semver::Version::new(9, 0, 0));
    snap.update.previous = Some(semver::Version::new(0, 0, 1));
    snap.secure_dns = Some(SecureDns::Automatic);
    snap.energy_saver = Some(engine_cef::EnergySaver::Always);
    snap.default_browser = Some(false);
    snap.exclude_from_capture = true;
    snap.background_apps = true;
    let today = crate::window::local_now().date().to_string();
    snap.shield_report
        .add(&today, 100, 20, [("ads.example".to_owned(), 5)]);
    snap.shields.status.problem = Some("A list could not be downloaded.".into());
    snap.shields.rules.allowed_sites = ["news.example".to_owned()].into();
    snap
}

/// The same with the other choices.
fn busy_other() -> PageSnapshot {
    let mut snap = busy();
    snap.google_pending = true;
    snap.default_browser = Some(true);
    snap.energy_saver = Some(engine_cef::EnergySaver::Unplugged);
    snap.horizontal_tabs = true;
    snap.preferences.performance.pause_after_minutes = 0;
    snap.preferences.performance.network = browser_core::NetworkPreset::Off;
    snap.preferences.web.preload_pages = false;
    snap.preferences.home_url.clear();
    snap.preferences.open_startup_pages = false;
    snap.restore_session = true;
    snap.status = Some(("Check the values and try again.".into(), true));
    snap.update.newer = None;
    snap.update.previous = None;
    snap.shields.status.updating = true;
    snap.control.failure = None;
    snap.control.connected.clear();
    snap
}

fn private(
    id: &str,
    kind: crate::private_data::RecordKind,
    title: &str,
    detail: &str,
    warning: Option<&str>,
    code: bool,
) -> crate::private_data::Summary {
    crate::private_data::Summary {
        id: id.into(),
        kind,
        title: title.into(),
        detail: detail.into(),
        tools: Vec::new(),
        tool_details: Default::default(),
        enabled: true,
        address: None,
        warning: warning.map(str::to_owned),
        older_sync_version: false,
        code,
        endpoint: None,
    }
}

/// Every page there is to open from Settings, and the pages inside them.
pub(super) fn addresses() -> Vec<String> {
    let mut addresses: Vec<String> = GROUPS
        .iter()
        .flat_map(|(_, entries)| *entries)
        .map(|entry| {
            entry
                .href()
                .strip_prefix("sid://settings/")
                .unwrap()
                .to_owned()
        })
        .collect();
    addresses.extend(
        [
            "history",
            "history/clear",
            "bookmarks",
            "downloads/history",
            "system/information",
            "system/components",
            "system/sandbox",
            "system/profile-internals",
            "system/gpu",
            "system/codecs",
            "system/inspect",
            "system/prefs-internals",
            "system/dino",
            "system/policy",
            "system/tasks",
            "system/blocked?address=https%3A%2F%2Fx.example%2F",
            "system/runs",
            "system/net-internals",
            "system/crashes",
            "help/credits",
            "content/site?origin=https%3A%2F%2Fexample.com",
            "extensions",
            "apps",
            "plugins",
            "collections",
            "annotations",
            "nothing-here",
        ]
        .map(str::to_owned),
    );
    addresses
}

pub(super) fn scenarios() -> Vec<(&'static str, PageSnapshot)> {
    vec![
        (
            "plain",
            super::super::snapshot(&Profile::default(), false, "", "", false, true),
        ),
        (
            "guest",
            super::super::snapshot(&Profile::default(), false, "Guest", "", true, true),
        ),
        ("busy", busy()),
        ("busy-other", busy_other()),
    ]
}

#[test]
fn korean_settings_pages_have_a_korean_for_every_word() {
    let mut missing: Vec<(&str, String, &str)> = Vec::new();
    for (name, snap) in scenarios() {
        for address in addresses() {
            let (_, words) = drawn_in(true, || render(&snap, &address));
            for word in words {
                if !missing.iter().any(|(_, _, seen)| *seen == word) {
                    missing.push((name, address.clone(), word));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "{} words of Settings have no Korean:\n{}",
        missing.len(),
        missing
            .iter()
            .map(|(name, address, word)| format!("  [{name} {address}] {word:?}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn a_page_is_in_the_language_of_the_screens() {
    let snap = super::super::snapshot(&Profile::default(), false, "", "", false, true);
    let (english, _) = drawn_in(false, || render(&snap, "accessibility"));
    let (korean, _) = drawn_in(true, || render(&snap, "accessibility"));
    assert!(english.contains(r#"<html lang="en""#));
    assert!(english.contains("<strong>Reduce motion</strong>"));
    assert!(english.contains("<h1>Accessibility</h1>"));
    assert!(korean.contains(r#"<html lang="ko""#));
    assert!(korean.contains("<strong>동작 줄이기</strong>"));
    assert!(korean.contains("<h1>접근성</h1>"));
    assert!(!korean.contains("<strong>Reduce motion</strong>"));
}

#[test]
fn history_text_settings_follow_consent_and_language() {
    let mut snap = busy();
    snap.preferences.history_text.enabled = true;
    snap.history_index_bytes = 20_000;
    let (english, _) = drawn_in(false, || render(&snap, "history"));
    let (korean, missing) = drawn_in(true, || render(&snap, "history"));
    assert!(english.contains("Pause indexing"));
    assert!(korean.contains("색인 일시중지"));
    assert!(korean.contains("이 기기에 20KB 저장됨"));
    assert!(missing.is_empty(), "Missing translations: {missing:?}");
    snap.guest = true;
    let (guest, _) = drawn_in(false, || render(&snap, "history"));
    assert!(!guest.contains("history-text-clear"));
}

#[test]
fn the_scripts_of_a_page_write_the_language_of_the_screens_too() {
    let snap = super::super::snapshot(&Profile::default(), false, "", "", false, true);
    let (english, _) = drawn_in(false, || render(&snap, "agent"));
    let (korean, _) = drawn_in(true, || render(&snap, "agent"));
    assert!(english.contains("'Could not load the models: '"));
    assert!(!english.contains("모델을 불러오지 못했습니다"));
    assert!(korean.contains("'모델을 불러오지 못했습니다: '"));
    assert!(!korean.contains("'Could not load the models: '"));
}

#[test]
fn what_a_person_wrote_is_never_translated() {
    // A bookmark and a folder named like pages of Settings stay as they were written; Sid's own
    // words around them do not.
    let snap = busy();
    let (korean, _) = drawn_in(true, || render(&snap, "bookmarks"));
    assert!(korean.contains("<strong>Downloads</strong>"));
    assert!(korean.contains("Settings / ") || korean.contains("Downloads / History"));
    let sections = korean
        .split("<template id=\"settings-index\">")
        .next()
        .unwrap();
    assert!(!sections.contains("<strong>다운로드</strong>"));
    // The same words as Sid's own are translated where Sid wrote them.
    let (korean, _) = drawn_in(true, || render(&snap, "system"));
    assert!(korean.contains("<strong>그래픽</strong>"));
}

#[test]
fn sentences_with_parts_are_told_with_the_parts_in_place() {
    let snap = busy();
    let (english, _) = drawn_in(false, || render(&snap, "sign-in"));
    let (korean, _) = drawn_in(true, || render(&snap, "sign-in"));
    assert!(english.contains("1 password to change"));
    assert!(korean.contains("비밀번호 1개 변경 필요"));
    // The reason a password is flagged is data of the saved sign-in: it is drawn as it came.
    assert!(korean.contains("Reused on another site"));
}
