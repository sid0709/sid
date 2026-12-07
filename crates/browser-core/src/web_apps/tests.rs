//! Tests of the apps.

use super::*;

fn apps() -> Vec<WebApp> {
    let mut apps = Vec::new();
    add(&mut apps, "Mail", "https://mail.example.com/inbox").unwrap();
    add(&mut apps, "", "https://www.docs.example.org/").unwrap();
    apps
}

#[test]
fn an_app_is_made_of_a_web_address_and_kept_once() {
    let mut apps = apps();
    assert_eq!(apps[0].name, "Mail");
    assert_eq!(
        apps[1].name, "docs.example.org",
        "no name: the site's host without www."
    );
    assert_eq!(
        add(&mut apps, "Again", "https://mail.example.com/inbox"),
        Some(0)
    );
    assert_eq!(apps.len(), 2);
    for refused in [
        "javascript:alert(1)",
        "about:blank",
        "sid://settings",
        "file:///etc/passwd",
        "not an address",
        "",
    ] {
        assert_eq!(add(&mut apps, "x", refused), None, "{refused}");
    }
    assert_eq!(apps.len(), 2);
    // A name is one line and not longer than it may be.
    let long = format!("  a\n\tb {} ", "c".repeat(300));
    let at = add(&mut apps, &long, "https://long.example/").unwrap();
    assert!(apps[at].name.starts_with("a b c"));
    assert_eq!(apps[at].name.chars().count(), LONGEST_NAME);
}

#[test]
fn the_name_of_an_app_follows_its_address_and_there_are_never_too_many() {
    assert_eq!(app_id("https://a.example/"), app_id("https://a.example/"));
    assert_ne!(app_id("https://a.example/"), app_id("https://b.example/"));
    assert_eq!(app_id("https://a.example/").len(), 10);
    let mut apps = Vec::new();
    for number in 0..MAX_APPS {
        assert!(add(&mut apps, "", &format!("https://site{number}.example/")).is_some());
    }
    assert_eq!(add(&mut apps, "", "https://one-more.example/"), None);
}

#[test]
fn apps_are_renamed_removed_and_remember_where_their_window_was() {
    let mut apps = apps();
    let id = apps[0].id.clone();
    assert!(rename(&mut apps, &id, "  Work   mail "));
    assert_eq!(apps[0].name, "Work mail");
    assert!(rename(&mut apps, &id, ""));
    assert_eq!(apps[0].name, "mail.example.com");
    assert!(!rename(&mut apps, "nope", "x"));
    let bounds = AppBounds {
        x: 10,
        y: 20,
        width: 100,
        height: 50_000,
    };
    assert!(set_bounds(&mut apps, &id, bounds));
    let kept = apps[0].bounds.unwrap();
    assert_eq!(
        (kept.x, kept.y, kept.width, kept.height),
        (10, 20, 320, 6144)
    );
    // The same place again is no change.
    assert!(!set_bounds(&mut apps, &id, bounds));
    assert!(!set_bounds(&mut apps, "nope", bounds));
    assert_eq!(
        remove(&mut apps, &id).map(|app| app.url),
        Some("https://mail.example.com/inbox".into())
    );
    assert!(remove(&mut apps, &id).is_none());
    assert_eq!(apps.len(), 1);
}

#[test]
fn a_link_leaves_the_app_when_it_is_another_origin() {
    let scope = origin_of("https://mail.example.com/inbox").unwrap();
    assert_eq!(scope, "https://mail.example.com");
    assert!(!leaves(&scope, "https://mail.example.com/other?x=1#y"));
    assert!(leaves(&scope, "https://example.com/"));
    assert!(leaves(&scope, "https://accounts.example.com/login"));
    assert!(
        leaves(&scope, "http://mail.example.com/"),
        "another scheme is another origin"
    );
    assert!(leaves(&scope, "https://mail.example.com:8443/"));
    // What is not a web address is never a link away: it stays with the page that asked.
    assert!(!leaves(&scope, "about:blank"));
    assert!(!leaves(&scope, "sid://settings"));
    assert!(!leaves(&scope, "not an address"));
    assert_eq!(origin_of("file:///tmp/x"), None);
}

#[test]
fn a_launcher_hands_over_the_address_of_its_app_and_nothing_else() {
    let address = "https://mail.example.com/inbox?a=1&b=two words#frag";
    let launch = launch_address(address, 3);
    assert!(launch.starts_with("https://sid-app.invalid/open?url="));
    assert!(launch.ends_with("&profile=3"));
    assert_eq!(
        from_launch_address(&launch),
        app_address(address).map(|address| (address, 3))
    );
    // One that names no profile is the first one's.
    assert_eq!(
        from_launch_address("https://sid-app.invalid/open?url=https%3A%2F%2Fa.example%2F"),
        Some(("https://a.example/".into(), 0))
    );
    // Only the address that names Sid's own host, and a web address in it, are taken.
    assert_eq!(
        from_launch_address("https://example.com/open?url=https%3A%2F%2Fa.example%2F"),
        None
    );
    assert_eq!(
        from_launch_address("https://sid-app.invalid/other?url=https%3A%2F%2Fa.example%2F"),
        None
    );
    assert_eq!(
        from_launch_address("https://sid-app.invalid/open?url=javascript%3Aalert%281%29"),
        None
    );
    assert_eq!(from_launch_address("https://sid-app.invalid/open"), None);
    assert_eq!(from_launch_address("nonsense"), None);
}

#[test]
fn the_launcher_script_quotes_what_the_shell_would_otherwise_read() {
    let script = launcher_script(
        "/Applications/Sid's Browser.app",
        "https://a.example/?q=$(whoami)&b=`x`",
        2,
    );
    assert!(script.starts_with("#!/bin/sh\nexec /usr/bin/open -a '/Applications/Sid'\\''s Browser.app' 'https://sid-app.invalid/open?url="));
    // The address is percent-encoded, so `$`, backticks and quotes are not in it at all.
    let line = script.lines().nth(1).unwrap();
    let address = line.rsplit(" '").next().unwrap();
    assert!(!address.contains('$') && !address.contains('`') && !address.contains('('));
    assert!(script.ends_with("'\n"));
}

#[test]
fn the_plist_names_the_launcher_and_escapes_what_it_holds() {
    let plist = launcher_plist("Tom & <Jerry>", "org.sid.webapp.abc", Some("icon.icns"));
    assert!(plist.contains("<string>Tom &amp; &lt;Jerry&gt;</string>"));
    assert!(plist.contains("<key>LSUIElement</key>\n\t<true/>"));
    assert!(plist.contains("<key>CFBundleIconFile</key>\n\t<string>icon.icns</string>"));
    assert!(plist.contains("<string>org.sid.webapp.abc</string>"));
    assert!(!launcher_plist("x", "y", None).contains("CFBundleIconFile"));
}

#[test]
fn the_desktop_file_starts_sid_with_the_app_and_quotes_as_the_specification_asks() {
    let entry = desktop_entry(
        "Mail\nExec=evil",
        "/opt/Sid Browser/sid",
        "https://a.example/?x=100%&y=$HOME",
        2,
        "org.sid.browser",
        "org.sid.browser.webapp.abc",
    );
    assert!(entry.starts_with("[Desktop Entry]\nType=Application\n"));
    assert!(
        entry.contains("Name=Mail Exec=evil\n"),
        "a newline in a name stays inside it"
    );
    assert_eq!(entry.matches("\nExec=").count(), 1);
    assert!(entry.contains(
        "Exec=\"/opt/Sid Browser/sid\" \"--app=https://a.example/?x=100%%&y=\\\\$HOME\" --app-profile=2\n"
    ));
    assert!(entry.contains("StartupWMClass=org.sid.browser.webapp.abc\n"));
    assert!(entry.contains("Terminal=false\n"));
}

#[test]
fn a_file_is_named_from_the_app_without_anything_a_system_refuses() {
    assert_eq!(file_stem("Mail"), "Mail");
    assert_eq!(file_stem("a/b\\c:d*e?f\"g<h>i|j"), "a_b_c_d_e_f_g_h_i_j");
    assert_eq!(file_stem(" .. "), "Sid app");
    assert_eq!(file_stem(&"x".repeat(200)).chars().count(), 60);
}

#[test]
fn a_profile_without_apps_saves_as_it_did_and_the_list_round_trips() {
    let apps = apps();
    let text = serde_json::to_string(&apps).unwrap();
    assert!(!text.contains("bounds"), "{text}");
    let back: Vec<WebApp> = serde_json::from_str(&text).unwrap();
    assert_eq!(back, apps);
}
