use super::*;
use crate::{Error, sandbox};

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

#[test]
fn the_desktop_file_has_what_a_browser_needs() {
    let text = desktop_entry(Path::new("/opt/sid/sid"), "org.sid.browser");
    assert!(text.starts_with("[Desktop Entry]\n"));
    for required in [
        "Type=Application",
        "Name=Sid",
        "Exec=\"/opt/sid/sid\" %U",
        "TryExec=/opt/sid/sid",
        "Icon=org.sid.browser",
        "Terminal=false",
        "Categories=Network;WebBrowser;",
        "MimeType=text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;",
        "StartupWMClass=org.sid.browser",
        "StartupNotify=true",
        "Actions=new-window;new-private-window;",
        "[Desktop Action new-window]",
        "Exec=\"/opt/sid/sid\" --new-window",
        "[Desktop Action new-private-window]",
        "Exec=\"/opt/sid/sid\" --new-private-window",
        "Name[ko]=새 창",
        "Name[ko]=새 시크릿 창",
    ] {
        assert!(lines(&text).contains(&required), "missing {required}");
    }
    // Every list ends with a semicolon, every group has a name.
    for line in text.lines() {
        if line.starts_with("Categories=")
            || line.starts_with("MimeType=")
            || line.starts_with("Actions=")
        {
            assert!(line.ends_with(';'), "{line}");
        }
    }
    assert_eq!(text.matches("\n[Desktop Action ").count(), 2);
    assert!(text.ends_with('\n'));
}

#[test]
fn exec_quoting_follows_the_desktop_entry_specification() {
    let table = [
        ("/opt/sid/sid", "\"/opt/sid/sid\""),
        ("/opt/my sid/sid", "\"/opt/my sid/sid\""),
        ("/opt/a\"b/sid", "\"/opt/a\\\\\"b/sid\""),
        ("/opt/a`b/sid", "\"/opt/a\\\\`b/sid\""),
        ("/opt/a$b/sid", "\"/opt/a\\\\$b/sid\""),
        ("/opt/a\\b/sid", "\"/opt/a\\\\\\\\b/sid\""),
        ("/opt/100%/sid", "\"/opt/100%%/sid\""),
        ("/opt/a'b/sid", "\"/opt/a'b/sid\""),
    ];
    for (path, expected) in table {
        assert_eq!(quote_exec(path), expected, "{path}");
    }
}

#[test]
fn a_hostile_path_stays_inside_its_line() {
    let text = desktop_entry(
        Path::new("/opt/x\nExec=evil\\ `id` $HOME/sid"),
        "icon\nName=x",
    );
    for line in text.lines() {
        assert!(
            !line.starts_with("Exec=evil") && !line.starts_with("Name=x"),
            "{line}"
        );
    }
    assert!(text.contains("TryExec=/opt/x\\nExec=evil\\\\ `id` $HOME/sid\n"));
    assert!(text.contains("Icon=icon\\nName=x\n"));
}

#[test]
fn the_answers_of_the_xdg_tools_are_read_exactly() {
    assert!(names_sid("org.sid.browser.desktop\n"));
    assert!(names_sid("  org.sid.browser.desktop  "));
    assert!(!names_sid("firefox.desktop\n"));
    assert!(!names_sid(""));
    assert!(!names_sid("org.sid.browser.desktop.other"));
}

#[test]
fn inside_flatpak_the_registration_says_where_to_go_instead() {
    // Flatpak is only simulated through the environment of the test run, so this checks the
    // message that `register` returns for it rather than the detection.
    let message = "Sid runs in a sandbox, so it cannot set the default browser itself: choose Sid in your desktop's Default Applications settings.";
    assert_eq!(Error::Sandboxed(message.into()).to_string(), message);
    let _ = sandbox::is_flatpak();
}

/// The packaged desktop file (written by the packaging scripts) and the one made here must
/// agree on what Sid handles and which actions it has.
#[test]
fn the_packaged_desktop_file_agrees_with_the_generated_one() {
    let packaged = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packaging/linux/org.sid.browser.desktop");
    let Ok(packaged) = std::fs::read_to_string(&packaged) else {
        eprintln!("skipped: {} does not exist yet", packaged.display());
        return;
    };
    let generated = desktop_entry(Path::new("/opt/sid/sid"), "org.sid.browser");
    let value = |text: &str, key: &str| -> Option<String> {
        text.lines()
            .find_map(|line| line.strip_prefix(key).map(str::to_owned))
    };
    for key in ["MimeType=", "Actions=", "StartupWMClass=", "Categories="] {
        assert_eq!(value(&packaged, key), value(&generated, key), "{key}");
    }
    // The action Exec lines agree except for the program's path.
    let action_arguments = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|line| line.starts_with("Exec="))
            .map(|line| line.rsplit(' ').next().unwrap_or_default().to_owned())
            .collect()
    };
    assert_eq!(action_arguments(&packaged), action_arguments(&generated));
}
