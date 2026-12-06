//! Temporary (Korean interface work): writes the settings pages to $SID_DUMP_DIR so that the
//! English pages of two builds can be compared byte for byte. Does nothing without the variable.

use browser_core::{Bookmark, InternalUrl, Link, Profile};

use super::{PageSnapshot, navigation::GROUPS, page};

fn render(snap: &PageSnapshot, address: &str) -> String {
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
            id: "abcdefgh".into(),
            name: "Dark Reader".into(),
            version: "4.9.1".into(),
        }],
    };
    page(&url, snap, &request).0
}

fn busy() -> PageSnapshot {
    let mut profile = Profile::default();
    profile.history = vec![
        Link {
            title: "Example page".into(),
            url: "https://example.com/a".into(),
            visited_at: Some(1_700_000_000),
        },
        Link {
            title: String::new(),
            url: "https://example.org/b".into(),
            visited_at: None,
        },
    ];
    profile.bookmarks = vec![
        Bookmark::Page(Link::new("Docs", "https://docs.example.com/")),
        Bookmark::Folder {
            title: "Work".into(),
            pages: vec![Link::new("Board", "https://board.example.com/")],
            folders: Vec::new(),
        },
    ];
    profile.preferences.startup_pages = vec!["https://example.com/".into()];
    profile.preferences.open_startup_pages = true;
    let mut snap = super::super::snapshot(&profile, true, "Work", "/Users/me/.sid", false, true);
    snap.status = Some(("Saved.".into(), false));
    snap.tabs = vec![("Tab one".into(), "https://example.com/".into())];
    snap.private_rows = vec![
        crate::private_data::Summary {
            id: "1".into(),
            kind: crate::private_data::RecordKind::Login,
            title: "example.com".into(),
            detail: "me@example.com".into(),
            tools: Vec::new(),
            tool_details: Default::default(),
            enabled: true,
            address: None,
            warning: Some("Reused on another site".into()),
            code: true,
        },
        crate::private_data::Summary {
            id: "2".into(),
            kind: crate::private_data::RecordKind::Card,
            title: "Visa".into(),
            detail: "•••• 4242".into(),
            tools: Vec::new(),
            tool_details: Default::default(),
            enabled: true,
            address: None,
            warning: None,
            code: false,
        },
        crate::private_data::Summary {
            id: "3".into(),
            kind: crate::private_data::RecordKind::Mcp,
            title: "Files".into(),
            detail: "stdio".into(),
            tools: vec!["read".into(), "write".into()],
            tool_details: Default::default(),
            enabled: true,
            address: None,
            warning: None,
            code: false,
        },
    ];
    snap.control.available = true;
    snap.control.enabled = true;
    snap.control.programs = vec![("Claude".into(), "/usr/bin/claude".into(), "2026-12-01".into())];
    snap.control.connected = vec!["Claude".into()];
    snap.update.checked = Some(1_700_000_000);
    snap
}

#[test]
fn dump_settings_pages() {
    let Ok(dir) = std::env::var("SID_DUMP_DIR") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let plain = super::super::snapshot(&Profile::default(), false, "", "", false, true);
    let guest = super::super::snapshot(&Profile::default(), false, "Guest", "", true, true);
    let busy = busy();
    let mut addresses: Vec<String> = GROUPS
        .iter()
        .flat_map(|(_, entries)| *entries)
        .map(|entry| entry.href().strip_prefix("sid://settings/").unwrap().to_owned())
        .collect();
    for extra in [
        "history",
        "history/clear",
        "bookmarks",
        "downloads/history",
        "system/information",
        "system/components",
        "system/sandbox",
        "system/profile-internals",
        "system/gpu",
        "system/inspect",
        "system/prefs-internals",
        "system/dino",
        "system/policy",
        "system/blocked?address=https%3A%2F%2Fx.example%2F",
        "system/runs",
        "help/credits",
        "content/site?origin=https%3A%2F%2Fexample.com",
        "extensions",
        "apps",
        "plugins",
        "nothing-here",
    ] {
        addresses.push(extra.to_owned());
    }
    for (name, snap) in [("plain", &plain), ("guest", &guest), ("busy", &busy)] {
        for address in &addresses {
            let file = address.replace(['/', '?', '&', '=', '%'], "_");
            let html = render(snap, address);
            std::fs::write(format!("{dir}/{name}--{file}.html"), html).unwrap();
        }
    }
}
