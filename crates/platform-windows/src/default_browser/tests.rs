use std::collections::BTreeSet;

use super::*;

const EXE: &str = r"C:\Users\Ana Kim\AppData\Local\Programs\Sid\SID.exe";

fn find<'a>(values: &'a [RegistryValue], key: &str, name: Option<&str>) -> &'a str {
    values
        .iter()
        .find(|value| value.key == key && value.name.as_deref() == name)
        .map(|value| value.value.as_str())
        .unwrap_or_else(|| panic!("no value {name:?} under {key}"))
}

#[test]
fn the_layout_has_every_value_once() {
    let values = registry_values(EXE);
    // 11 for the class, the client and its capabilities, 2 URL and 5 file associations, the
    // start menu entry, the registered application and 5 "open with" entries.
    assert_eq!(values.len(), 25);
    let unique: BTreeSet<_> = values.iter().map(|v| (&v.key, &v.name)).collect();
    assert_eq!(unique.len(), values.len(), "a value is written twice");
}

#[test]
fn the_class_and_the_client_use_the_agreed_names() {
    let values = registry_values(EXE);
    assert_eq!(
        find(&values, r"Software\Classes\SidHTML", None),
        "Sid HTML Document"
    );
    assert_eq!(
        find(&values, r"Software\Classes\SidHTML", Some("AppUserModelId")),
        crate::APP_USER_MODEL_ID
    );
    assert_eq!(find(&values, CLIENT_KEY, None), "Sid");
    assert_eq!(
        find(&values, r"Software\RegisteredApplications", Some("Sid")),
        r"Software\Clients\StartMenuInternet\Sid\Capabilities"
    );
    for scheme in ["http", "https"] {
        assert_eq!(
            find(
                &values,
                r"Software\Clients\StartMenuInternet\Sid\Capabilities\URLAssociations",
                Some(scheme)
            ),
            "SidHTML"
        );
    }
    for extension in HTML_EXTENSIONS {
        assert_eq!(
            find(
                &values,
                r"Software\Clients\StartMenuInternet\Sid\Capabilities\FileAssociations",
                Some(extension)
            ),
            "SidHTML"
        );
        assert_eq!(
            find(
                &values,
                &format!(r"Software\Classes\{extension}\OpenWithProgids"),
                Some("SidHTML")
            ),
            ""
        );
    }
}

#[test]
fn every_value_that_holds_the_path_quotes_it_except_the_application_icon() {
    let values = registry_values(EXE);
    for value in values.iter().filter(|value| value.value.contains(EXE)) {
        if value.name.as_deref() == Some("ApplicationIcon") {
            // Windows reads this one as `path,index`, without quotes.
            assert_eq!(value.value, format!("{EXE},0"));
        } else {
            assert!(
                value.value.starts_with(&format!("\"{EXE}\"")),
                "{} is not quoted: {}",
                value.key,
                value.value
            );
        }
    }
    assert_eq!(
        find(
            &values,
            r"Software\Classes\SidHTML\shell\open\command",
            None
        ),
        format!("\"{EXE}\" \"%1\"")
    );
    assert_eq!(
        find(
            &values,
            r"Software\Clients\StartMenuInternet\Sid\shell\open\command",
            None
        ),
        format!("\"{EXE}\"")
    );
    assert_eq!(
        find(&values, r"Software\Classes\SidHTML\DefaultIcon", None),
        format!("\"{EXE}\",0")
    );
}

#[test]
fn no_key_is_written_outside_sids_own_places() {
    for value in registry_values(EXE) {
        let allowed = value.key.starts_with(r"Software\Classes\SidHTML")
            || value.key.starts_with(CLIENT_KEY)
            || value.key == r"Software\RegisteredApplications"
            || (value.key.starts_with(r"Software\Classes\.")
                && value.key.ends_with(r"\OpenWithProgids"));
        assert!(allowed, "unexpected key {}", value.key);
        assert!(!value.key.starts_with('\\') && !value.key.contains("HKEY"));
    }
}

#[test]
fn the_user_choice_is_never_written() {
    for value in registry_values(EXE) {
        assert!(!value.key.contains("UserChoice"));
        assert!(!value.key.contains("UrlAssociations\\http"));
    }
}

#[test]
fn paths_are_checked_before_they_reach_a_command_line() {
    assert_eq!(registrable_path(EXE).as_deref(), Some(EXE));
    assert_eq!(
        registrable_path(r"\\?\C:\Sid\SID.exe").as_deref(),
        Some(r"C:\Sid\SID.exe")
    );
    assert_eq!(
        registrable_path(r"\\?\UNC\server\share\SID.exe").as_deref(),
        Some(r"\\server\share\SID.exe")
    );
    assert_eq!(
        registrable_path(r"D:/Sid/SID.exe").as_deref(),
        Some("D:/Sid/SID.exe")
    );
    // A quote would end the quoting, a percent sign can start a shell placeholder.
    assert_eq!(registrable_path(r#"C:\Sid "x"\SID.exe"#), None);
    assert_eq!(registrable_path(r"C:\100%1\SID.exe"), None);
    assert_eq!(registrable_path("C:\\Sid\n\\SID.exe"), None);
    // Not absolute.
    assert_eq!(registrable_path(r"SID.exe"), None);
    assert_eq!(registrable_path(r"\SID.exe"), None);
    assert_eq!(registrable_path(r"C:SID.exe"), None);
    assert_eq!(registrable_path(""), None);
}

#[test]
fn register_refuses_a_path_it_cannot_write_safely() {
    let error = register(Path::new(r"C:\50%1\SID.exe")).unwrap_err();
    assert!(matches!(error, Error::Invalid(_)));
    let error = register(Path::new("relative.exe")).unwrap_err();
    assert!(matches!(error, Error::Invalid(_)));
}

#[cfg(not(windows))]
#[test]
fn other_systems_are_unsupported() {
    assert_eq!(register(Path::new(EXE)), Err(Error::Unsupported));
    assert_eq!(is_default(), Err(Error::Unsupported));
    assert_eq!(open_default_apps_settings(), Err(Error::Unsupported));
}

/// The text of the installer's source, when it is in this checkout.
fn installer() -> Option<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let wxs = manifest.join("../../packaging/windows/Sid.wxs");
    match std::fs::read_to_string(&wxs) {
        Ok(text) => Some(text),
        Err(_) => {
            eprintln!("skipped: {} is not there", wxs.display());
            None
        }
    }
}

/// The text without its `<!-- ... -->` comments.
fn without_comments(text: &str) -> String {
    let mut rest = text;
    let mut kept = String::new();
    while let Some(start) = rest.find("<!--") {
        kept.push_str(&rest[..start]);
        let Some(length) = rest[start..].find("-->") else {
            return kept;
        };
        rest = &rest[start + length + 3..];
    }
    kept.push_str(rest);
    kept
}

/// The value of an attribute of one element, without entities.
fn attribute(element: &str, name: &str) -> Option<String> {
    let marker = format!(" {name}=\"");
    let start = element.find(&marker)? + marker.len();
    let length = element[start..].find('"')?;
    Some(
        element[start..start + length]
            .replace("&quot;", "\"")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&apos;", "'")
            .replace("&amp;", "&"),
    )
}

/// The installer must write the very values the app writes: same keys, names and data, with
/// the installer's own name for the executable standing in for its path.
#[test]
fn the_installer_writes_the_same_values() {
    let Some(text) = installer() else {
        return;
    };
    let text = without_comments(&text);
    let mut written = BTreeSet::new();
    for chunk in text.split("<RegistryValue").skip(1) {
        let element = &chunk[..chunk.find("/>").unwrap_or(chunk.len())];
        // The package's own bookkeeping, which is not part of the registration.
        if element.contains("KeyPath=\"yes\"") {
            continue;
        }
        let key = attribute(element, "Key").expect("a registry value has a key");
        let value = attribute(element, "Value").unwrap_or_default();
        written.insert((key, attribute(element, "Name"), value));
    }
    let ours: BTreeSet<_> = registry_values("[#SidExe]")
        .into_iter()
        .map(|entry| (entry.key, entry.name, entry.value))
        .collect();
    assert_eq!(ours, written);
}
